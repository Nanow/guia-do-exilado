//! Qual etapa vale para o nível do personagem, o que mudou de uma etapa para a outra e o que avisar ao entrar numa nova.
//!
//! Porte do `follow-stage.ts` e do `follow-card-view.ts` do `upstream` (MIT). A mesma conta serve à aba, ao card do jogo
//! (Alt+B) e ao aviso de etapa nova, então os três sempre concordam.

use std::collections::{BTreeMap, BTreeSet};

use super::Stage;

/// O nível em que cada ato começa: o menor nível de área dele (o Ato 1 começa no 1). Ato sem nível de área fica de fora.
pub fn act_starts(areas: impl IntoIterator<Item = (u32, Option<f64>)>) -> BTreeMap<u32, u32> {
    let mut out: BTreeMap<u32, u32> = BTreeMap::new();
    for (act, level) in areas {
        let Some(level) = level.filter(|l| l.is_finite()) else { continue };
        let level = level.floor().max(1.0) as u32;
        out.entry(act).and_modify(|cur| *cur = (*cur).min(level)).or_insert(level);
    }
    if let Some(first) = out.get_mut(&1) {
        *first = 1;
    }
    out
}

/// O nível em que a etapa começa: o escolhido pelo jogador, o da fonte ou do título, ou o começo do ato.
pub fn stage_start(stage: &Stage, acts: &BTreeMap<u32, u32>) -> Option<u32> {
    stage.user_level.or(stage.level).or_else(|| stage.act.and_then(|act| acts.get(&act).copied()))
}

/// A etapa antes de `index` que o jogador não pulou (com quem a etapa se compara).
pub fn previous_stage(stages: &[Stage], index: usize) -> Option<&Stage> {
    stages[..index.min(stages.len())].iter().rev().find(|stage| !stage.skipped)
}

/// A etapa de maior nível de início que o personagem já alcançou. Etapa pulada ou sem nível nunca é escolhida sozinha; sem
/// nenhuma alcançada, a primeira não pulada. `None` só sem etapas.
pub fn current_stage_index(stages: &[Stage], level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Option<usize> {
    if stages.is_empty() {
        return None;
    }
    let starts: Vec<Option<u32>> =
        stages.iter().map(|stage| if stage.skipped { None } else { stage_start(stage, acts) }).collect();
    let mut best: Option<(usize, u32)> = None;
    if let Some(level) = level {
        for (index, start) in starts.iter().enumerate() {
            let Some(start) = *start else { continue };
            if start <= level && best.is_none_or(|(_, top)| start >= top) {
                best = Some((index, start));
            }
        }
    }
    best.map(|(index, _)| index).or_else(|| stages.iter().position(|stage| !stage.skipped)).or(Some(0))
}

/// O nível da próxima etapa acima do nível atual ("próxima etapa no nível N").
pub fn next_stage_start(stages: &[Stage], level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Option<u32> {
    let level = level?;
    stages
        .iter()
        .filter(|stage| !stage.skipped)
        .filter_map(|stage| stage_start(stage, acts))
        .filter(|start| *start > level)
        .min()
}

/// A subida de nível que leva o personagem a outra etapa (só então o aviso aparece no jogo). Nível que desce (outro
/// personagem) ou o primeiro nível lido não avisam.
pub fn entered_stage(stages: &[Stage], from: Option<u32>, to: u32, acts: &BTreeMap<u32, u32>) -> Option<usize> {
    let from = from.filter(|from| to > *from)?;
    let before = current_stage_index(stages, Some(from), acts);
    let after = current_stage_index(stages, Some(to), acts)?;
    (Some(after) != before && stage_start(&stages[after], acts).is_some()).then_some(after)
}

/// Uma habilidade no aviso de etapa nova.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoticeGroup {
    pub skill: String,
    /// A etapa anterior não usava esta habilidade: tudo nela é novo.
    pub is_new: bool,
    /// Os suportes que não estavam ligados a ela antes.
    pub supports: Vec<String>,
}

/// Os grupos que o personagem usa: os desligados no PoB2 são alternativas, nunca entram nem saem.
fn used_groups(stage: Option<&Stage>) -> impl Iterator<Item = &super::Group> {
    stage.into_iter().flat_map(|stage| stage.groups.iter()).filter(|group| group.enabled)
}

/// Os suportes de cada habilidade, somando todos os grupos dela (a mesma habilidade pode estar em dois). Na ordem em que
/// as habilidades aparecem.
fn supports_by_skill(stage: &Stage) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for group in used_groups(Some(stage)) {
        let supports: Vec<&str> = group.gems.iter().filter(|gem| gem.support).map(|gem| gem.name.as_str()).collect();
        for skill in group.gems.iter().filter(|gem| !gem.support) {
            let at = match out.iter().position(|(name, _)| *name == skill.name) {
                Some(at) => at,
                None => {
                    out.push((skill.name.clone(), Vec::new()));
                    out.len() - 1
                }
            };
            for support in &supports {
                if !out[at].1.iter().any(|known| known == support) {
                    out[at].1.push((*support).to_owned());
                }
            }
        }
    }
    out
}

/// O que o aviso mostra ao entrar numa etapa: por habilidade, as novas e os suportes que ela ganhou. As novas primeiro,
/// depois as que ganham mais suportes; a habilidade sem mudança fica de fora. Sem etapa anterior, nada.
pub fn notice_groups(previous: Option<&Stage>, current: &Stage) -> Vec<NoticeGroup> {
    let Some(previous) = previous else { return Vec::new() };
    let before = supports_by_skill(previous);
    let mut out: Vec<NoticeGroup> = supports_by_skill(current)
        .into_iter()
        .filter_map(|(skill, supports)| {
            let had = before.iter().find(|(name, _)| *name == skill).map(|(_, had)| had);
            let supports: Vec<String> = match had {
                Some(had) => supports.into_iter().filter(|support| !had.contains(support)).collect(),
                None => supports,
            };
            (had.is_none() || !supports.is_empty()).then_some(NoticeGroup { skill, is_new: had.is_none(), supports })
        })
        .collect();
    // Estável, como o `sort` do JavaScript: empate fica na ordem das habilidades.
    out.sort_by(|a, b| b.is_new.cmp(&a.is_new).then(b.supports.len().cmp(&a.supports.len())));
    out
}

/// O que mudou da etapa anterior.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageDiff {
    /// Gemas que entram, na ordem da etapa.
    pub added_gems: Vec<String>,
    /// Gemas que saem, na ordem da etapa anterior.
    pub removed_gems: Vec<String>,
    /// Pontos de passiva a mais.
    pub added_nodes: usize,
}

/// As gemas que entram e saem e os pontos de passiva a mais. A primeira etapa não tem diferença.
pub fn diff_stages(previous: Option<&Stage>, current: &Stage) -> StageDiff {
    let Some(prev) = previous else { return StageDiff::default() };
    let names = |stage: &Stage| -> Vec<String> {
        let mut seen = BTreeSet::new();
        used_groups(Some(stage))
            .flat_map(|group| group.gems.iter())
            .filter(|gem| seen.insert(gem.name.clone()))
            .map(|gem| gem.name.clone())
            .collect()
    };
    let (a, b) = (names(prev), names(current));
    let added_nodes = match (&prev.tree, &current.tree) {
        (Some(before), Some(now)) => {
            let known: BTreeSet<u32> = before.nodes.iter().copied().collect();
            now.nodes.iter().filter(|node| !known.contains(node)).count()
        }
        _ => 0,
    };
    StageDiff {
        added_gems: b.iter().filter(|name| !a.contains(name)).cloned().collect(),
        removed_gems: a.iter().filter(|name| !b.contains(name)).cloned().collect(),
        added_nodes,
    }
}

/// De 0 a 1, onde o personagem está entre o começo desta etapa e o da próxima; `None` quando um dos dois falta.
pub fn stage_progress(start: Option<u32>, next: Option<u32>, level: Option<u32>) -> Option<f64> {
    let (start, next, level) = (start?, next?, level?);
    (next > start).then(|| ((f64::from(level) - f64::from(start)) / f64::from(next - start)).clamp(0.0, 1.0))
}

/// O primeiro nível de etapa acima do começo desta (as etapas podem estar fora de ordem).
pub fn next_start(starts: &[Option<u32>], index: usize) -> Option<u32> {
    let own = (*starts.get(index)?)?;
    starts.iter().flatten().copied().filter(|start| *start > own).min()
}

/// O que a próxima etapa traz: a primeira habilidade nova, quantas outras gemas e quantos pontos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NextSummary {
    /// Vazia quando só entram suportes.
    pub skill: String,
    pub other_gems: usize,
    pub points: usize,
}

/// O resumo da etapa depois de `index`, entre as etapas dadas (já sem as puladas, como o card as recebe).
pub fn next_summary(stages: &[&Stage], index: usize, is_support: impl Fn(&str) -> bool) -> Option<NextSummary> {
    let (current, next) = (stages.get(index)?, stages.get(index + 1)?);
    let diff = diff_stages(Some(current), next);
    let skill = diff.added_gems.iter().find(|name| !is_support(name)).cloned().unwrap_or_default();
    let other_gems = diff.added_gems.len() - usize::from(!skill.is_empty());
    Some(NextSummary { skill, other_gems, points: diff.added_nodes })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::follow::{make_stage, Gem, Group, Tree};

    fn acts() -> BTreeMap<u32, u32> {
        BTreeMap::from([(1, 1), (2, 13), (3, 28), (4, 41)])
    }

    fn mk(title: &str) -> Stage {
        let gem = Gem { name: title.to_owned(), support: false, level: Some(1), game_id: String::new() };
        make_stage(String::new(), title, None, vec![Group { label: String::new(), enabled: true, gems: vec![gem] }], None, Vec::new(), "")
    }

    fn gem(name: &str, support: bool) -> Gem {
        Gem { name: name.to_owned(), support, level: None, game_id: String::new() }
    }

    fn with_groups(groups: Vec<Vec<Gem>>) -> Stage {
        Stage {
            groups: groups.into_iter().map(|gems| Group { label: String::new(), enabled: true, gems }).collect(),
            ..Stage::default()
        }
    }

    #[test]
    fn inicio_de_cada_ato_pelas_areas() {
        let starts = act_starts([(1, Some(2.0)), (1, None), (2, Some(15.0)), (2, Some(13.0)), (3, Some(28.4)), (5, None)]);
        assert_eq!(starts, BTreeMap::from([(1, 1), (2, 13), (3, 28)]));
    }

    #[test]
    fn inicio_de_cada_ato_com_as_areas_de_verdade() {
        let data = crate::data::GameData::load().expect("os dados embutidos abrem");
        let starts = act_starts(data.areas.iter().map(|area| (area.act, area.level_min)));
        assert_eq!(starts.get(&1), Some(&1));
        assert!(starts.get(&2).is_some_and(|lvl| *lvl > 1), "o Ato 2 começa depois do 1: {starts:?}");
        let mut previous = 0;
        for act in 1..=4 {
            let start = starts[&act];
            assert!(start >= previous, "os atos sobem de nível: {starts:?}");
            previous = start;
        }
    }

    #[test]
    fn etapa_de_cada_nivel() {
        let mob = [mk("Até level 14"), mk("Do 15 ao 30"), mk("Do 31 ao 51"), mk("59+"), mk("Early Endgame"), mk("Medium Budget")];
        let got: Vec<_> = [0, 1, 14, 15, 30, 31, 58, 59, 90].iter().map(|lv| current_stage_index(&mob, Some(*lv), &acts())).collect();
        assert_eq!(got, [0, 0, 0, 1, 1, 2, 2, 3, 3].map(Some));
        assert_eq!(current_stage_index(&mob, None, &acts()), Some(0), "sem nível: a primeira");
        assert_eq!(current_stage_index(&[], Some(10), &acts()), None);
        assert_eq!(next_stage_start(&mob, Some(20), &acts()), Some(31));
        assert_eq!(next_stage_start(&mob, Some(70), &acts()), None);
        let by_act = [mk("Act 1 {1}"), mk("Act 2 {2}"), mk("Act 3 {3}"), mk("Interludes+ {5}")];
        let got: Vec<_> = [1, 12, 13, 27, 28, 60].iter().map(|lv| current_stage_index(&by_act, Some(*lv), &acts())).collect();
        assert_eq!(got, [0, 0, 1, 1, 2, 2].map(Some), "pelo ato");
        let typed = [mk("Act 1"), Stage { user_level: Some(70), ..mk("Medium Budget") }];
        assert_eq!(current_stage_index(&typed, Some(75), &acts()), Some(1), "o nível escolhido pelo jogador vale");
    }

    #[test]
    fn subir_de_nivel_avisa_so_ao_trocar_de_etapa() {
        let mob = [mk("Até level 14"), mk("Do 15 ao 30"), mk("Do 31 ao 51"), mk("59+")];
        assert_eq!(entered_stage(&mob, Some(14), 15, &acts()), Some(1));
        assert_eq!(entered_stage(&mob, Some(15), 16, &acts()), None, "dentro da etapa");
        assert_eq!(entered_stage(&mob, None, 15, &acts()), None, "primeiro nível lido");
        assert_eq!(entered_stage(&mob, Some(30), 29, &acts()), None, "nível menor: outro personagem");
    }

    #[test]
    fn etapa_pulada_nunca_e_a_atual() {
        let mob = [mk("Até level 14"), mk("Do 15 ao 30"), mk("Do 31 ao 51"), mk("59+")];
        let skipped = [mob[0].clone(), Stage { skipped: true, ..mob[1].clone() }, mob[2].clone(), mob[3].clone()];
        let got: Vec<_> = [20, 40].iter().map(|lv| current_stage_index(&skipped, Some(*lv), &acts())).collect();
        assert_eq!(got, [Some(0), Some(2)]);
        assert_eq!(next_stage_start(&skipped, Some(10), &acts()), Some(31));
        assert_eq!(previous_stage(&skipped, 2).map(|s| s.title.as_str()), Some("Até level 14"));
        assert_eq!(entered_stage(&skipped, Some(14), 15, &acts()), None, "subir para uma pulada não avisa");
        let all_skipped_but_last = [Stage { skipped: true, ..mob[0].clone() }, mob[1].clone()];
        assert_eq!(current_stage_index(&all_skipped_but_last, None, &acts()), Some(1));
    }

    #[test]
    fn o_que_mudou_entre_etapas() {
        let a = Stage {
            tree: Some(Tree { nodes: vec![1, 2], ..Tree::default() }),
            ..with_groups(vec![vec![gem("Ice Shot", false), gem("Pierce I", true)]])
        };
        let b = Stage {
            tree: Some(Tree { nodes: vec![1, 2, 3, 4], ..Tree::default() }),
            ..with_groups(vec![vec![gem("Ice Shot", false), gem("Chain", true)]])
        };
        assert_eq!(diff_stages(Some(&a), &b), StageDiff {
            added_gems: vec!["Chain".into()],
            removed_gems: vec!["Pierce I".into()],
            added_nodes: 2
        });
        assert_eq!(diff_stages(None, &b), StageDiff::default());
    }

    #[test]
    fn aviso_junta_suportes_novos_por_habilidade() {
        let before = with_groups(vec![vec![gem("Explosive Grenade", false), gem("Multishot I", true)], vec![gem("Herald of Ash", false)]]);
        let after = with_groups(vec![
            vec![gem("Explosive Grenade", false), gem("Multishot II", true), gem("Short Fuse I", true)],
            vec![gem("Herald of Ash", false)],
            vec![gem("Oil Grenade", false), gem("Brutality I", true)],
            vec![gem("Pounce", false), gem("Multishot II", true)],
        ]);
        let ng = |skill: &str, is_new: bool, supports: &[&str]| NoticeGroup {
            skill: skill.into(),
            is_new,
            supports: supports.iter().map(|s| (*s).to_owned()).collect(),
        };
        assert_eq!(notice_groups(Some(&before), &after), [
            ng("Oil Grenade", true, &["Brutality I"]),
            ng("Pounce", true, &["Multishot II"]),
            ng("Explosive Grenade", false, &["Multishot II", "Short Fuse I"]),
        ]);
        assert!(notice_groups(None, &after).is_empty());
        let two_links = with_groups(vec![
            vec![gem("Explosive Grenade", false), gem("Multishot I", true)],
            vec![gem("Explosive Grenade", false), gem("Short Fuse I", true)],
            vec![gem("Herald of Ash", false)],
        ]);
        let mut off_group = two_links.clone();
        off_group.groups.push(Group { label: "Swap".into(), enabled: false, gems: vec![gem("Flame Blast", false), gem("Brutality I", true)] });
        assert!(notice_groups(Some(&two_links), &off_group).is_empty(), "grupo desligado não é novo");
        assert!(diff_stages(Some(&two_links), &off_group).added_gems.is_empty());
        assert!(diff_stages(Some(&off_group), &two_links).removed_gems.is_empty());
        let mut turned_off = two_links.clone();
        turned_off.groups[2].enabled = false;
        assert_eq!(diff_stages(Some(&two_links), &turned_off).removed_gems, ["Herald of Ash"], "grupo desligado sai");
        assert_eq!(notice_groups(Some(&before), &two_links), [ng("Explosive Grenade", false, &["Short Fuse I"])]);
    }

    #[test]
    fn barra_e_proximo_nivel_do_card() {
        let starts = [Some(1), Some(15), Some(30), None, Some(59)];
        assert_eq!([next_start(&starts, 1), next_start(&starts, 4), next_start(&starts, 3)], [Some(30), None, None]);
        assert_eq!(stage_progress(Some(15), Some(30), Some(15)), Some(0.0));
        assert_eq!(stage_progress(Some(15), Some(31), Some(23)), Some(0.5));
        assert_eq!(stage_progress(Some(15), Some(30), Some(40)), Some(1.0));
        assert_eq!(stage_progress(Some(15), None, Some(20)), None);
    }

    #[test]
    fn resumo_da_proxima_etapa() {
        let a = with_groups(vec![vec![gem("Ice Shot", false)]]);
        let b = Stage {
            tree: Some(Tree { nodes: vec![1], ..Tree::default() }),
            ..with_groups(vec![vec![gem("Ice Shot", false), gem("Chain", true)], vec![gem("Frost Bomb", false)]])
        };
        let list = [&a, &b];
        let summary = next_summary(&list, 0, |name| name == "Chain").unwrap();
        assert_eq!(summary, NextSummary { skill: "Frost Bomb".into(), other_gems: 1, points: 0 });
        assert_eq!(next_summary(&list, 1, |_| false), None, "a última não tem próxima");
    }
}
