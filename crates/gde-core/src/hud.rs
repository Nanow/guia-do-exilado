//! O retrato do HUD: tudo o que o overlay mostra, numa estrutura só.
//!
//! Porte de `src/app/core/hud-sync.service.ts`. No app em Electron a janela principal é a dona do estado
//! e publica um "snapshot" para a janela do HUD, que só desenha e manda comandos de volta. O mesmo
//! desenho vale aqui, e cai bem na regra do porte: **montar o retrato é conta**, então o retrato
//! inteiro do HUD se testa com `cargo test`, sem abrir janela.
//!
//! O overlay não chama o núcleo: recebe [`HudSnapshot`] e devolve [`HudCommand`].

use serde::{Deserialize, Serialize};

use crate::config::AppConfig;
use crate::data::{GameView, StepKind};
use crate::guide_engine::Pages;
use crate::i18n::Dictionary;
use crate::level::{self, LevelCheck, LevelState};
use crate::rewards::{self, OptionalText, RewardGroup};
use crate::timer::{self, Timer, TimerEnv, TimerStatus};

/// Dica do vendedor, que aparece quando o jogador está na cidade e tem buscas favoritas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VendorTip {
    /// Quantas buscas favoritas existem.
    pub count: usize,
    /// A tecla do menu rápido de regex, como está nas Configurações.
    pub key: String,
}

/// O cronômetro, como o HUD mostra.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudTimer {
    /// O cronômetro está ligado **e** o HUD está configurado para mostrá-lo.
    pub enabled: bool,
    pub total: String,
    pub act: String,
    pub status: TimerStatus,
    /// Por que está pausado, já traduzido. Vazio quando está contando.
    pub reason: String,
}

/// O nível, como o HUD mostra.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudLevel {
    pub char_level: Option<u32>,
    pub area_level: Option<u32>,
    /// A diferença em texto (`+2`, `-3`), já pronta.
    pub diff: String,
    pub state: LevelState,
    /// Faixa recomendada da área (`16–18`), vazia quando desconhecida.
    pub recommended: String,
}

/// Um alarme ligado, no rodapé do HUD.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudAlarm {
    pub label: String,
    pub time: String,
    pub ringing: bool,
    pub paused: bool,
}

/// Tudo o que o HUD mostra.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HudSnapshot {
    pub act_label: String,
    pub area_name: String,
    pub step_title: String,
    pub step_kind: StepKind,
    pub step_notes: Vec<String>,
    pub optionals: Vec<OptionalText>,
    pub rewards: Vec<RewardGroup>,
    /// Para onde o passo leva, quando leva.
    pub destination: String,
    /// O HUD está mostrando um opcional, porque o jogador entrou na área dele.
    pub optional_focus: bool,
    pub vendor_tip: Option<VendorTip>,
    /// `Passo 12 de 180`, já traduzido.
    pub progress: String,
    pub has_prev: bool,
    pub has_next: bool,
    /// As teclas de voltar e de avançar a etapa, como estão nas Configurações. Vazias = sem atalho (o
    /// padrão). Em tela cheia o clique não chega ao HUD, e as setas mostram estas teclas no lugar.
    #[serde(default)]
    pub prev_key: String,
    #[serde(default)]
    pub next_key: String,
    pub timer: HudTimer,
    pub level: HudLevel,
    pub alarms: Vec<HudAlarm>,
    pub opacity: f64,
    /// O jogo está num modo em que o clique não chega ao HUD (tela cheia, no Linux): ele avisa em vez
    /// de deixar o jogador achar que o botão está quebrado. Quem sabe disso é a camada de sistema —
    /// o retrato nasce com `false` e quem monta a janela do HUD preenche.
    pub clicks_blocked: bool,
}

/// O que o jogador pede pelo HUD. Quem age é a janela principal, como hoje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HudCommand {
    Prev,
    Next,
    /// Pausa ou retoma o cronômetro.
    Pause,
    /// Abre a rota do passo na janela principal.
    OpenRoute,
    /// Fecha o HUD (desliga `hud.enabled`).
    Close,
}

/// Esta área é da campanha? Porte do `isCampaignArea()` do `main.cjs`, que era `/^(g[1-4]|p[1-3])_/` (os quatro atos e
/// os três interlúdios da 0.5); desde a 1.0 são os seis atos. Fora dela (atlas, hideout) a rota não tem o que dizer.
pub fn is_campaign_area(id: &str) -> bool {
    match id.as_bytes() {
        [b'g', act, b'_', ..] => (b'1'..=b'6').contains(act),
        _ => false,
    }
}

/// O que decide se o HUD aparece. Porte da conta do fim do `pollEnv()` do `main.cjs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HudGate<'a> {
    pub enabled: bool,
    pub only_with_game: bool,
    pub hide_outside_campaign: bool,
    /// Onde o personagem está. `None` = o log não contou, ou não deu para ler.
    pub area_id: Option<&'a str>,
    /// Na tela de login ou de escolha de personagem.
    pub at_login: bool,
    /// O sistema sabe dizer quem está em foco. Se não sabe, o HUD aparece: esconder para sempre seria pior.
    pub focus_available: bool,
    pub game_focused: bool,
}

impl HudGate<'_> {
    pub fn visible(self) -> bool {
        let area = self.area_id.filter(|id| !id.is_empty());
        let in_game = !self.at_login
            && area.is_some_and(|id| !self.hide_outside_campaign || is_campaign_area(id));
        let focus = !self.only_with_game || !self.focus_available || self.game_focused;
        self.enabled && in_game && focus
    }
}

/// O que o retrato precisa saber. Espelha as dependências do serviço do app em Electron.
pub struct HudInput<'a> {
    pub view: GameView<'a>,
    pub dict: Dictionary,
    pub cfg: &'a AppConfig,
    pub pages: &'a Pages<'a>,
    pub timer: &'a Timer,
    pub timer_env: &'a TimerEnv,
    pub level: LevelCheck,
    /// Onde o jogador está agora, lido do `Client.txt`.
    pub area_id: Option<&'a str>,
    /// Alarmes ligados (aba Ferramentas). Chega vazio até as Ferramentas serem portadas.
    pub alarms: Vec<HudAlarm>,
}

/// Monta o retrato. Porte linha a linha do `snapshot()` do app em Electron.
pub fn snapshot(input: HudInput<'_>) -> HudSnapshot {
    let HudInput { view, dict, cfg, pages, timer, timer_env, level, area_id, alarms } = input;
    let data = view.data;
    let passo = pages.current();
    let aqui = area_id.filter(|id| !id.is_empty());

    // Entrou na área de um opcional do passo (ex.: Mud Burrow): ele vira o objetivo até sair de lá.
    let foco = match (cfg.guide.show_optionals, aqui, passo) {
        (true, Some(id), Some(passo)) => {
            passo.step.optionals.iter().find(|o| o.area.as_deref() == Some(id))
        }
        _ => None,
    };
    let foco_texto = foco.map(|o| rewards::optional(view, &dict, o));

    // Cidade: o passo é de cidade (ou a área tem "town" no id) e não há opcional em foco.
    let cidade = passo.is_some_and(|p| {
        p.step.kind == StepKind::Town || p.step.area.to_lowercase().contains("town")
    }) && foco.is_none();

    let favoritas = cfg
        .regex
        .saved
        .iter()
        .filter(|busca| busca.fav == Some(true) && !busca.variants.is_empty())
        .count();

    let area_do_log = aqui.and_then(|id| data.area(id));

    HudSnapshot {
        act_label: passo.map_or_else(String::new, |p| dict.act_label(p.act as u8)),
        area_name: match (foco.is_some(), aqui, passo) {
            (true, Some(id), _) => view.area_name(id),
            (_, _, Some(p)) => view.area_name(&p.step.area),
            _ => dict.t("hud.waiting"),
        },
        step_title: match (&foco_texto, passo) {
            (Some(texto), _) => texto.text.clone(),
            (None, Some(p)) => view.localize(&p.step.title),
            (None, None) => String::new(),
        },
        // Sem passo o app em Electron mostra o ícone de missão, não o neutro.
        step_kind: match (foco.is_some(), passo) {
            (true, _) => StepKind::Optional,
            (false, Some(p)) => p.step.kind,
            (false, None) => StepKind::Quest,
        },
        step_notes: match (foco.is_some(), passo) {
            (false, Some(p)) => p.step.notes.clone(),
            _ => Vec::new(),
        },
        optionals: match (foco.is_some() || !cfg.guide.show_optionals, passo) {
            (false, Some(p)) => {
                p.step.optionals.iter().map(|o| rewards::optional(view, &dict, o)).collect()
            }
            _ => Vec::new(),
        },
        rewards: match (&foco_texto, passo) {
            // Com opcional em foco, a recompensa dele é a única que aparece.
            (Some(texto), _) if texto.reward.is_empty() => Vec::new(),
            (Some(texto), _) => vec![RewardGroup { from: None, items: texto.reward.clone() }],
            (None, Some(p)) => p
                .step
                .rewards
                .iter()
                .map(|r| rewards::for_reward(view, &dict, r))
                .filter(|grupo| !grupo.items.is_empty())
                .collect(),
            (None, None) => Vec::new(),
        },
        destination: match (foco.is_some(), passo.and_then(|p| p.step.target.as_deref())) {
            (false, Some(destino)) => view.area_name(destino),
            _ => String::new(),
        },
        optional_focus: foco.is_some(),
        vendor_tip: (cidade && favoritas > 0).then(|| VendorTip {
            count: favoritas,
            key: cfg.hotkeys.regex_menu.clone(),
        }),
        progress: dict.tp(
            "campaign.step",
            &[
                ("n", &(pages.index.map_or(0, |i| i + 1)).to_string()),
                ("total", &pages.visible.len().to_string()),
            ],
        ),
        has_prev: pages.has_prev(),
        has_next: pages.has_next(),
        prev_key: cfg.hotkeys.prev.clone(),
        next_key: cfg.hotkeys.next.clone(),
        timer: HudTimer {
            enabled: cfg.timer.enabled && cfg.hud.show_timers,
            total: timer::format_seconds(timer.total_seconds()),
            act: timer::format_seconds(timer.act_seconds()),
            status: timer.status(&cfg.timer, timer_env, data),
            reason: match timer.pause_reason(&cfg.timer, timer_env, data).key() {
                "" => String::new(),
                chave => dict.t(chave),
            },
        },
        level: HudLevel {
            char_level: level.char_level,
            area_level: level.area_level,
            diff: level.diff_label(),
            state: level.state(),
            recommended: level::recommended(area_do_log),
        },
        alarms,
        opacity: cfg.hud.opacity,
        clicks_blocked: false,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::config;
    use crate::data::GameData;
    use crate::guide_engine::GuideEngine;
    use crate::state::PersistedState;
    use crate::UiLang;

    /// Jogando na campanha, com o jogo na frente e os ajustes de fábrica.
    const JOGANDO: HudGate<'static> = HudGate {
        enabled: true,
        only_with_game: true,
        hide_outside_campaign: true,
        area_id: Some("g1_2"),
        at_login: false,
        focus_available: true,
        game_focused: true,
    };

    #[test]
    fn o_hud_aparece_jogando_a_campanha_e_so() {
        assert!(JOGANDO.visible());
        assert!(!HudGate { enabled: false, ..JOGANDO }.visible(), "desligado");
        assert!(!HudGate { at_login: true, ..JOGANDO }.visible(), "tela de login");
        assert!(!HudGate { area_id: None, ..JOGANDO }.visible(), "o log não contou onde está");
        assert!(!HudGate { area_id: Some(""), ..JOGANDO }.visible());
        assert!(!HudGate { area_id: Some("MapSwamp"), ..JOGANDO }.visible(), "atlas");
        assert!(!HudGate { game_focused: false, ..JOGANDO }.visible(), "outra janela na frente");
    }

    #[test]
    fn os_ajustes_do_jogador_afrouxam_a_regra() {
        let atlas = HudGate { area_id: Some("MapSwamp"), ..JOGANDO };
        assert!(HudGate { hide_outside_campaign: false, ..atlas }.visible());
        let fora = HudGate { game_focused: false, ..JOGANDO };
        assert!(HudGate { only_with_game: false, ..fora }.visible());
        assert!(HudGate { focus_available: false, ..fora }.visible(), "sem detecção, aparece");
        // Mas nenhum deles mostra o HUD na tela de login.
        let solto = HudGate { only_with_game: false, hide_outside_campaign: false, ..JOGANDO };
        assert!(!HudGate { at_login: true, ..solto }.visible());
    }

    #[test]
    fn as_areas_da_campanha_sao_as_do_app_atual() {
        for id in ["g1_1", "g4_town", "g5_1", "g6_town", "g6_6_2"] {
            assert!(is_campaign_area(id), "{id}");
        }
        // Os interlúdios (`p1_…`) saíram na 1.0.
        for id in ["", "g", "g1", "g0_1", "g7_1", "p1_1", "p4_1", "G1_1", "hideoutg1_1", "MapSwamp", "é"] {
            assert!(!is_campaign_area(id), "{id}");
        }
        // Todas as áreas por onde o guia passa contam como campanha: senão o HUD sumiria no meio dele.
        let data = GameData::load().unwrap();
        let cfg = config::prepare(None, UiLang::PtBr).config;
        let view = data.view(UiLang::PtBr, cfg.ui.game_names);
        for passo in view.all_steps() {
            assert!(is_campaign_area(&passo.step.area), "{} em {}", passo.step.id, passo.step.area);
        }
    }

    struct Mesa {
        data: GameData,
        cfg: AppConfig,
        guide: GuideEngine,
        timer: Timer,
        env: TimerEnv,
    }

    fn mesa() -> Mesa {
        let data = GameData::load().expect("os dados embutidos abrem");
        let cfg = config::prepare(None, UiLang::PtBr).config;
        let estado = PersistedState::default();
        Mesa {
            data,
            cfg,
            guide: GuideEngine::from_state(&estado),
            timer: Timer::from_state(&estado),
            env: TimerEnv::default(),
        }
    }

    impl Mesa {
        fn view(&self) -> GameView<'_> {
            GameView { data: &self.data, lang: self.cfg.ui.lang, names: self.cfg.ui.game_names }
        }

        fn retrato(&self, area: Option<&str>) -> HudSnapshot {
            let view = self.view();
            let pages = self.guide.pages(view, &self.cfg.guide);
            snapshot(HudInput {
                view,
                dict: Dictionary::new(self.cfg.ui.lang),
                cfg: &self.cfg,
                pages: &pages,
                timer: &self.timer,
                timer_env: &self.env,
                level: LevelCheck { char_level: Some(20), area_level: Some(18) },
                area_id: area,
                alarms: Vec::new(),
            })
        }
    }

    /// As teclas de etapa vão no retrato, para o HUD em tela cheia dizer quais são. Vêm vazias de fábrica.
    #[test]
    fn o_retrato_leva_as_teclas_de_etapa() {
        let mut mesa = mesa();
        let vazio = mesa.retrato(None);
        assert!(vazio.prev_key.is_empty() && vazio.next_key.is_empty());
        mesa.cfg.hotkeys.prev = "F7".into();
        mesa.cfg.hotkeys.next = "F8".into();
        let com = mesa.retrato(None);
        assert_eq!((com.prev_key.as_str(), com.next_key.as_str()), ("F7", "F8"));
    }

    #[test]
    fn o_retrato_do_primeiro_passo_vem_preenchido() {
        let mesa = mesa();
        let r = mesa.retrato(None);
        assert!(!r.act_label.is_empty(), "o ato tem de ter nome");
        assert!(!r.area_name.is_empty(), "a área tem de ter nome");
        assert!(!r.step_title.is_empty(), "o passo tem de ter título");
        assert!(!r.progress.is_empty());
        assert!(!r.has_prev, "no primeiro passo não há anterior");
        assert!(r.has_next);
        assert!(!r.optional_focus);
        assert!((r.opacity - mesa.cfg.hud.opacity).abs() < 1e-9);
    }

    #[test]
    fn o_progresso_conta_do_um_e_usa_os_passos_visiveis() {
        let mesa = mesa();
        let view = mesa.view();
        let pages = mesa.guide.pages(view, &mesa.cfg.guide);
        let total = pages.visible.len();
        let r = mesa.retrato(None);
        assert!(r.progress.contains('1'), "{}", r.progress);
        assert!(r.progress.contains(&total.to_string()), "{} (total {total})", r.progress);
    }

    /// Sem passo nenhum o HUD diz que está esperando, e o ícone é o de missão (não o neutro).
    #[test]
    fn sem_passo_o_hud_espera() {
        let mesa = mesa();
        let view = mesa.view();
        let pages = Pages { visible: Vec::new(), all: Vec::new(), index: None };
        let r = snapshot(HudInput {
            view,
            dict: Dictionary::new(UiLang::PtBr),
            cfg: &mesa.cfg,
            pages: &pages,
            timer: &mesa.timer,
            timer_env: &mesa.env,
            level: LevelCheck { char_level: None, area_level: None },
            area_id: None,
            alarms: Vec::new(),
        });
        assert_eq!(r.area_name, Dictionary::new(UiLang::PtBr).t("hud.waiting"));
        assert_eq!(r.step_kind, StepKind::Quest);
        assert!(r.act_label.is_empty());
        assert!(!r.has_prev && !r.has_next);
    }

    /// Entrar na área de um opcional do passo troca o objetivo do HUD.
    #[test]
    fn entrar_na_area_de_um_opcional_troca_o_foco() {
        let mut mesa = mesa();
        // Acha um passo que tenha opcional com área própria.
        let (id_passo, area) = {
            let view = mesa.view();
            let passos = view.all_steps();
            let achado = passos.iter().find_map(|p| {
                p.step
                    .optionals
                    .iter()
                    .find_map(|o| o.area.clone())
                    .map(|area| (p.step.id.clone(), area))
            });
            achado.expect("o guia embutido tem opcional com área")
        };

        let view = GameView { data: &mesa.data, lang: mesa.cfg.ui.lang, names: mesa.cfg.ui.game_names };
        let pages = mesa.guide.pages(view, &mesa.cfg.guide);
        assert!(mesa.guide.go_to(&pages, &id_passo, 0), "ir para o passo do opcional");

        let fora = mesa.retrato(None);
        assert!(!fora.optional_focus, "fora da área, o passo normal");

        let dentro = mesa.retrato(Some(&area));
        assert!(dentro.optional_focus, "dentro da área, o opcional vira o objetivo");
        assert_eq!(dentro.step_kind, StepKind::Optional);
        assert!(dentro.step_notes.is_empty(), "as notas do passo saem de cena");
        assert!(dentro.optionals.is_empty(), "o opcional em foco não se repete na lista");
        assert!(dentro.destination.is_empty(), "e não há destino a seguir");
        assert_ne!(dentro.step_title, fora.step_title);
    }

    /// Desligar os opcionais nas Configurações esvazia a lista e desliga o foco.
    #[test]
    fn opcionais_desligados_nao_aparecem() {
        let mut mesa = mesa();
        mesa.cfg.guide.show_optionals = false;
        let r = mesa.retrato(None);
        assert!(r.optionals.is_empty());
        assert!(!r.optional_focus);
    }

    /// A dica do vendedor só aparece na cidade, e só com busca favorita.
    #[test]
    fn a_dica_do_vendedor_depende_da_cidade_e_das_favoritas() {
        let mut mesa = mesa();
        let sem_favorita = mesa.retrato(None);
        assert!(sem_favorita.vendor_tip.is_none(), "sem favorita, sem dica");

        // Marca uma busca como favorita.
        let tem_variantes = mesa
            .cfg
            .regex
            .saved
            .iter_mut()
            .find(|b| !b.variants.is_empty())
            .map(|b| {
                b.fav = Some(true);
            })
            .is_some();
        assert!(tem_variantes, "a config padrão tem busca com variantes");

        // Vai para um passo de cidade. No guia embutido nenhum passo usa `kind: "town"`: a
        // cidade é reconhecida pelo id da área (`g1_town`, `g5_town`…), que é exatamente o
        // segundo lado do `ou` da regra de produção.
        let id_cidade = {
            let view = mesa.view();
            let passos = view.all_steps();
            passos
                .iter()
                .find(|p| {
                    p.step.kind == StepKind::Town || p.step.area.to_lowercase().contains("town")
                })
                .map(|p| p.step.id.clone())
                .expect("o guia embutido tem passo de cidade")
        };
        let view = GameView { data: &mesa.data, lang: mesa.cfg.ui.lang, names: mesa.cfg.ui.game_names };
        let pages = mesa.guide.pages(view, &mesa.cfg.guide);
        assert!(mesa.guide.go_to(&pages, &id_cidade, 0));

        let dica = mesa.retrato(None).vendor_tip.expect("na cidade com favorita, tem dica");
        assert_eq!(dica.count, 1);
        assert_eq!(dica.key, mesa.cfg.hotkeys.regex_menu);
    }

    #[test]
    fn o_cronometro_segue_as_configuracoes() {
        let mut mesa = mesa();
        mesa.cfg.timer.enabled = true;
        mesa.cfg.hud.show_timers = true;
        assert!(mesa.retrato(None).timer.enabled);

        // Desligar o cronômetro **ou** esconder os tempos no HUD apaga os dois.
        mesa.cfg.hud.show_timers = false;
        assert!(!mesa.retrato(None).timer.enabled);
        mesa.cfg.hud.show_timers = true;
        mesa.cfg.timer.enabled = false;
        assert!(!mesa.retrato(None).timer.enabled);
    }

    /// Pausado à mão, o HUD diz o motivo traduzido — nos dois idiomas.
    #[test]
    fn o_motivo_da_pausa_vem_traduzido() {
        for lang in UiLang::ALL {
            let mut mesa = mesa();
            mesa.cfg.ui.lang = lang;
            mesa.timer.start(
                &mesa.env,
                &mesa.data,
                crate::timer::NewRun { id: "x".into(), ..Default::default() },
            );
            mesa.timer.toggle_pause(
                &mesa.env,
                &mesa.data,
                crate::timer::NewRun { id: "x".into(), ..Default::default() },
            );
            let r = mesa.retrato(None);
            assert_eq!(r.timer.status, TimerStatus::Paused, "em {}", lang.tag());
            assert!(!r.timer.reason.is_empty(), "motivo vazio em {}", lang.tag());
            assert_ne!(r.timer.reason, "timer.reason.manual", "chave crua em {}", lang.tag());
        }
    }

    #[test]
    fn o_nivel_vem_com_diferenca_e_faixa_recomendada() {
        let mesa = mesa();
        // Uma área conhecida do guia, para a faixa recomendada existir.
        let area = {
            let view = mesa.view();
            view.data
                .areas
                .iter()
                .find(|a| a.level_min.is_some())
                .map(|a| a.id.clone())
                .expect("areas.json tem área com nível")
        };
        let r = mesa.retrato(Some(&area));
        assert_eq!(r.level.char_level, Some(20));
        assert!(!r.level.diff.is_empty(), "a diferença tem de ter texto");
        assert!(!r.level.recommended.is_empty(), "a faixa da área {area} tem de aparecer");
    }

    /// Todo texto que o HUD monta existe nos dois idiomas.
    #[test]
    fn o_hud_tem_texto_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["hud.waiting", "campaign.step"] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
