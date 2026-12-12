//! As contas das abas Recompensas e Desempenho — porte de `pages/campaign/campaign.component.ts`.
//!
//! Nada aqui guarda estado: tudo sai de onde o jogador está no guia e do cronômetro.

use crate::data::{BonusCat, CampaignBonus, FlatStep, GameView};
use crate::guide_engine::Pages;
use crate::state::TimerRun;
use crate::timer::{format_seconds, is_legacy, Timer, TIMER_ACTS};

// ───────────────────────── recompensas permanentes ─────────────────────────

/// As categorias, na ordem em que aparecem.
pub const CATEGORIES: [BonusCat; 6] = [
    BonusCat::Passive,
    BonusCat::Spirit,
    BonusCat::Resist,
    BonusCat::Vitals,
    BonusCat::Choice,
    BonusCat::Other,
];

/// O nome de uma categoria no dicionário (`camp.cat.<id>` e `camp.cat.<id>Sub`).
pub const fn category_id(cat: BonusCat) -> &'static str {
    match cat {
        BonusCat::Passive => "passive",
        BonusCat::Spirit => "spirit",
        BonusCat::Resist => "resist",
        BonusCat::Vitals => "vitals",
        BonusCat::Choice => "choice",
        BonusCat::Other => "other",
    }
}

/// Um bônus permanente e se o jogador já passou por ele.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reward<'a> {
    pub bonus: &'a CampaignBonus,
    pub done: bool,
    /// A etapa do guia em que ele é obtido.
    pub step: &'a str,
}

/// Uma soma: o que já foi ganho e o que a campanha inteira dá.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Points {
    pub got: f64,
    pub total: f64,
}

/// Os bônus permanentes da campanha, por categoria.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Permanent<'a> {
    /// Só as categorias que têm alguma coisa, na ordem de [`CATEGORIES`].
    pub groups: Vec<(BonusCat, Vec<Reward<'a>>)>,
    pub got: usize,
    pub total: usize,
    pub passive: Points,
    pub spirit: Points,
}

/// Em que posição do guia o bônus é obtido: a primeira etapa da área dele no ato. O que só vem no fim do ato
/// fica na última; sem área conhecida, também.
fn position(all: &[FlatStep<'_>], bonus: &CampaignBonus) -> usize {
    let last_of_act = || all.iter().rposition(|step| step.act == bonus.act);
    let here = |step: &FlatStep<'_>| {
        let area = bonus.area.as_deref();
        step.act == bonus.act
            && area.is_some_and(|area| step.step.area == area || step.step.target.as_deref() == Some(area))
    };
    let found = match (bonus.at_end, last_of_act()) {
        (true, Some(last)) => Some(last),
        (_, last) => all.iter().position(here).or(last),
    };
    found.unwrap_or(0)
}

/// Os bônus da campanha, marcados pelo ponto do guia em que o jogador está.
///
/// O guia inteiro conta, e não só o que os ajustes deixam ver: esconder as etapas opcionais não muda o lugar
/// das outras.
pub fn permanent<'a>(view: GameView<'a>, current: Option<&str>) -> Permanent<'a> {
    let all = view.all_steps();
    let here = current.and_then(|id| all.iter().position(|step| step.step.id == id));
    let rewards: Vec<Reward<'a>> = view
        .bonuses()
        .iter()
        .map(|bonus| {
            let at = position(&all, bonus);
            Reward {
                bonus,
                done: here.is_some_and(|here| at < here),
                step: all.get(at).map_or("", |step| step.step.id.as_str()),
            }
        })
        .collect();

    let of = |cat: BonusCat| rewards.iter().filter(move |reward| reward.bonus.cat == cat).copied();
    let points = |cat: BonusCat| {
        let sum = |list: &mut dyn Iterator<Item = Reward<'a>>| {
            list.map(|reward| reward.bonus.value.unwrap_or(0.0)).sum()
        };
        Points { got: sum(&mut of(cat).filter(|reward| reward.done)), total: sum(&mut of(cat)) }
    };
    Permanent {
        groups: CATEGORIES
            .into_iter()
            .map(|cat| (cat, of(cat).collect::<Vec<_>>()))
            .filter(|(_, list)| !list.is_empty())
            .collect(),
        got: rewards.iter().filter(|reward| reward.done).count(),
        total: rewards.len(),
        passive: points(BonusCat::Passive),
        spirit: points(BonusCat::Spirit),
    }
}

// ───────────────────────── desempenho ─────────────────────────

/// Um ato na tabela: quanto do guia já foi, o tempo de agora e o da melhor campanha (0 = sem tempo).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ActRow {
    pub act: u32,
    pub done: usize,
    pub total: usize,
    pub current: bool,
    pub secs: f64,
    pub record: f64,
}

impl ActRow {
    /// Quanto do ato ficou para trás, de 0 a 1.
    pub fn progress(&self) -> f32 {
        if self.total == 0 { 0.0 } else { self.done as f32 / self.total as f32 }
    }

    /// A diferença para o recorde. Só com os dois tempos há o que comparar.
    pub fn diff(&self) -> Option<f64> {
        (self.secs > 0.0 && self.record > 0.0).then_some(self.secs - self.record)
    }
}

/// O desempenho da campanha de agora contra a melhor.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Performance {
    pub acts: Vec<ActRow>,
    /// O tempo total da melhor campanha concluída.
    pub best: Option<f64>,
    /// A diferença somada dos atos que têm os dois tempos.
    pub overall: Option<f64>,
    /// Quanto do guia já foi, de 0 a 1.
    pub progress: f32,
}

impl Performance {
    /// O maior tempo que aparece no gráfico, para dar a escala. Nunca zero.
    pub fn scale(&self) -> f64 {
        self.acts.iter().flat_map(|row| [row.secs, row.record]).fold(1.0, f64::max)
    }
}

fn total(run: &TimerRun) -> f64 {
    run.acts.iter().sum()
}

/// A melhor campanha concluída: a de menor tempo. No empate fica a mais recente, que vem antes na lista.
///
/// Só entram as campanhas de agora. A de antes da 1.0 do jogo tinha os Interlúdios no lugar dos Atos 5 e 6: o tempo
/// dela não se compara com o de uma campanha de seis atos, e o recorde recomeça.
pub fn best(history: &[TimerRun]) -> Option<&TimerRun> {
    history
        .iter()
        .filter(|run| run.finished && !is_legacy(run))
        .reduce(|best, run| if total(best) <= total(run) { best } else { run })
}

pub fn performance(pages: &Pages<'_>, timer: &Timer) -> Performance {
    let best = best(&timer.history);
    let current = pages.index.unwrap_or(0);
    let seconds = |run: Option<&TimerRun>, act: u32| {
        let slot = (act as usize).checked_sub(1).filter(|slot| *slot < TIMER_ACTS);
        slot.and_then(|slot| run?.acts.get(slot).copied()).unwrap_or(0.0)
    };
    let acts: Vec<ActRow> = pages
        .acts()
        .into_iter()
        .map(|act| {
            let of_act = || pages.visible.iter().enumerate().filter(move |(_, step)| step.act == act);
            ActRow {
                act,
                done: of_act().filter(|(index, _)| *index < current).count(),
                total: of_act().count(),
                current: pages.current_act() == act,
                secs: seconds(timer.run.as_ref(), act),
                record: seconds(best, act),
            }
        })
        .collect();
    let diffs: Vec<f64> = acts.iter().filter_map(ActRow::diff).collect();
    let steps = pages.visible.len();
    Performance {
        overall: (!diffs.is_empty()).then(|| diffs.iter().sum()),
        best: best.map(total),
        progress: if steps == 0 { 0.0 } else { (current + 1) as f32 / steps as f32 },
        acts,
    }
}

/// Uma diferença de tempo com sinal: `−02:10` é mais rápido que o recorde.
pub fn signed(secs: f64) -> String {
    format!("{}{}", if secs < 0.0 { '−' } else { '+' }, format_seconds(secs.abs()))
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::config::{self, GameNames};
    use crate::guide_engine::GuideEngine;
    use crate::state::PersistedState;
    use crate::{GameData, UiLang};

    fn dados() -> GameData {
        GameData::load().unwrap()
    }

    fn vista(data: &GameData) -> GameView<'_> {
        data.view(UiLang::PtBr, GameNames::Pt)
    }

    fn run(id: &str, finished: bool, acts: [f64; TIMER_ACTS]) -> TimerRun {
        TimerRun { id: id.into(), finished, acts: acts.to_vec(), ..TimerRun::default() }
    }

    #[test]
    fn no_comeco_nada_foi_coletado_e_a_soma_bate_com_o_arquivo() {
        let data = dados();
        let view = vista(&data);
        let primeiro = view.all_steps()[0].step.id.clone();
        let perm = permanent(view, Some(&primeiro));
        assert_eq!((perm.got, perm.total), (0, view.bonuses().len()));
        assert_eq!(perm.passive.got, 0.0);
        // O texto da categoria promete 24 pontos de passiva e 100 de Spirit.
        assert_eq!((perm.passive.total, perm.spirit.total), (24.0, 100.0));
        assert_eq!(perm.groups.iter().map(|(_, list)| list.len()).sum::<usize>(), perm.total);
        assert_eq!(perm.groups[0].0, BonusCat::Passive, "na ordem da tela");
    }

    #[test]
    fn no_fim_da_campanha_tudo_menos_o_do_ultimo_passo() {
        let data = dados();
        let view = vista(&data);
        let todos = view.all_steps();
        let ultimo = todos.last().unwrap().step.id.clone();
        let perm = permanent(view, Some(&ultimo));
        let no_ultimo = perm.groups.iter().flat_map(|(_, l)| l).filter(|r| r.step == ultimo).count();
        assert_eq!(perm.got, perm.total - no_ultimo);
    }

    #[test]
    fn cada_bonus_cai_numa_etapa_do_seu_ato() {
        let data = dados();
        let view = vista(&data);
        let todos = view.all_steps();
        for (_, lista) in permanent(view, None).groups {
            for item in lista {
                let etapa = todos.iter().find(|s| s.step.id == item.step).expect("a etapa existe");
                assert_eq!(etapa.act, item.bonus.act, "{}", item.bonus.title);
                assert!(!item.done, "sem etapa atual nada está feito");
            }
        }
    }

    /// Esconder as opcionais não muda o que já foi coletado.
    #[test]
    fn o_lugar_do_bonus_e_o_do_guia_inteiro() {
        let data = dados();
        let view = vista(&data);
        let todos = view.all_steps();
        let meio = todos[todos.len() / 2].step.id.clone();
        let perm = permanent(view, Some(&meio));
        let posicao = |id: &str| todos.iter().position(|s| s.step.id == id).unwrap();
        for item in perm.groups.iter().flat_map(|(_, lista)| lista) {
            assert_eq!(item.done, posicao(item.step) < posicao(&meio), "{}", item.bonus.title);
        }
        assert!(perm.got > 0 && perm.got < perm.total);
    }

    #[test]
    fn a_melhor_campanha_e_a_concluida_de_menor_tempo() {
        let a = run("a", true, [100.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let b = run("b", true, [60.0, 30.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        let abandonada = run("c", false, [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(best(&[a.clone(), abandonada.clone(), b.clone()]).unwrap().id, "b");
        assert!(best(&[abandonada]).is_none(), "a que não terminou não é recorde");
        let empate = run("d", true, [90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(best(&[empate, b.clone()]).unwrap().id, "d", "no empate, a primeira da lista");
        // A campanha de antes da 1.0 do jogo (com tempo no Interlúdio 3, a sétima posição) não é recorde: eram outros
        // atos. O recorde recomeça.
        let antiga = run("e", true, [10.0, 10.0, 10.0, 10.0, 5.0, 5.0, 5.0]);
        assert_eq!(best(&[antiga.clone(), b]).unwrap().id, "b");
        assert!(best(&[antiga]).is_none());
    }

    #[test]
    fn a_tabela_compara_ato_por_ato() {
        let data = dados();
        let cfg = config::Guide::default();
        let guide = GuideEngine::from_state(&PersistedState::default());
        let pages = guide.pages(vista(&data), &cfg);
        let timer = Timer {
            run: Some(run("agora", false, [50.0, 80.0, 0.0, 0.0, 0.0, 0.0, 0.0])),
            current_act: 2,
            manual_pause: false,
            history: vec![run("recorde", true, [60.0, 70.0, 90.0, 10.0, 10.0, 20.0, 0.0])],
            ..Timer::default()
        };
        let perf = performance(&pages, &timer);
        let [um, dois, tres] = [perf.acts[0], perf.acts[1], perf.acts[2]];
        assert_eq!((um.diff(), dois.diff(), tres.diff()), (Some(-10.0), Some(10.0), None));
        assert_eq!(perf.overall, Some(0.0));
        assert_eq!(perf.best, Some(260.0));
        assert_eq!(perf.scale(), 90.0);
        assert!(um.current && !dois.current);
        assert_eq!((um.done, um.progress()), (0, 0.0));
        assert!(perf.progress > 0.0 && perf.progress < 0.02, "a primeira etapa já conta como uma");
    }

    #[test]
    fn sem_cronometro_a_tabela_fica_vazia_de_tempos_e_nao_quebra() {
        let data = dados();
        let guide = GuideEngine::from_state(&PersistedState::default());
        let pages = guide.pages(vista(&data), &config::Guide::default());
        let perf = performance(&pages, &Timer::default());
        assert!(perf.acts.iter().all(|row| row.secs == 0.0 && row.record == 0.0 && row.diff().is_none()));
        assert_eq!((perf.best, perf.overall, perf.scale()), (None, None, 1.0));
    }

    #[test]
    fn o_sinal_da_diferenca() {
        assert_eq!(signed(-130.0), "−02:10");
        assert_eq!(signed(65.9), "+01:05");
        assert_eq!(signed(0.0), "+00:00");
        assert_eq!(signed(-3661.0), "−1:01:01");
    }
}
