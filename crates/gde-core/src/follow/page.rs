//! As contas da página "Minha build": o bloco de cada etapa (com o resumo do que muda) e o que a etapa escolhida mostra
//! (as gemas, os itens que trocam, os pontos). Porte do `follow-stages.component.ts`, do `follow-gems` e do `follow-doll`
//! do `upstream` (MIT). A tela só desenha; as regras ficam aqui, testáveis.

use std::collections::BTreeMap;

use super::card::{stage_groups, stage_items, stage_points, CardGroup, CardItem, CardPoints, GemLook};
use super::stage::{current_stage_index, diff_stages, next_stage_start, previous_stage, stage_start};
use super::{FollowBuild, Stage};

/// O que uma etapa muda, no bloco dela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summary {
    /// A primeira etapa: quantas habilidades e quantos suportes ela tem.
    First { skills: usize, supports: usize },
    /// As outras: o que entra e quantas saem, desde a etapa anterior não pulada.
    Change { skills: usize, supports: usize, out: usize },
    /// As mesmas gemas da anterior.
    Same,
}

/// O bloco de uma etapa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tile {
    /// A posição na lista inteira (com as puladas).
    pub index: usize,
    pub id: String,
    pub title: String,
    /// O nível em que a etapa começa (o do jogador, se ele escolheu).
    pub start: Option<u32>,
    /// O nível que o jogador escolheu.
    pub user: Option<u32>,
    pub summary: Summary,
    /// O personagem já passou desta etapa.
    pub done: bool,
    /// É a etapa do nível do personagem.
    pub current: bool,
    pub skipped: bool,
}

fn summary(previous: Option<&Stage>, current: &Stage) -> Summary {
    let gems: Vec<_> = current.groups.iter().flat_map(|group| &group.gems).collect();
    let Some(previous) = previous else {
        let skills = gems.iter().filter(|gem| !gem.support).count();
        return Summary::First { skills, supports: gems.len() - skills };
    };
    let diff = diff_stages(Some(previous), current);
    let added: Vec<_> = gems.iter().filter(|gem| diff.added_gems.contains(&gem.name)).collect();
    let skills = added.iter().filter(|gem| !gem.support).count();
    let (supports, out) = (added.len() - skills, diff.removed_gems.len());
    if skills + supports + out == 0 {
        Summary::Same
    } else {
        Summary::Change { skills, supports, out }
    }
}

/// Os blocos das etapas, na ordem da build.
pub fn tiles(build: &FollowBuild, level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Vec<Tile> {
    let here = level.and_then(|_| current_stage_index(&build.stages, level, acts));
    build
        .stages
        .iter()
        .enumerate()
        .map(|(index, stage)| {
            let start = stage_start(stage, acts);
            let current = here == Some(index);
            Tile {
                index,
                id: stage.id.clone(),
                title: stage.title.trim().to_owned(),
                start,
                user: stage.user_level,
                summary: summary(previous_stage(&build.stages, index), stage),
                done: !stage.skipped && !current && matches!((level, start), (Some(level), Some(start)) if start <= level),
                current,
                skipped: stage.skipped,
            }
        })
        .collect()
}

/// A etapa que a página abre: a do nível do personagem (ou a primeira não pulada).
pub fn opening_stage(build: &FollowBuild, level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Option<usize> {
    current_stage_index(&build.stages, level, acts)
}

/// O que o cabeçalho diz: a etapa atual e o nível da próxima.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// O título da etapa do nível; vazio sem nível lido.
    pub current: String,
    pub current_index: Option<usize>,
    pub next_level: Option<u32>,
}

pub fn head(build: &FollowBuild, level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Head {
    let index = level.and_then(|_| current_stage_index(&build.stages, level, acts));
    Head {
        current: index.and_then(|i| build.stages.get(i)).map(|stage| stage.title.trim().to_owned()).unwrap_or_default(),
        current_index: index,
        next_level: next_stage_start(&build.stages, level, acts),
    }
}

/// O caminho até a próxima etapa, para a barra da faixa: de qual para qual (a posição na lista inteira), quantos níveis
/// faltam e quanto já andou (de 0 a 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub from: usize,
    pub to: usize,
    pub left: u32,
    pub done: f32,
}

/// `None` sem nível lido, na última etapa ou com a atual sem nível de início.
pub fn progress(build: &FollowBuild, level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Option<Progress> {
    let level = level?;
    let from = current_stage_index(&build.stages, Some(level), acts)?;
    let next = next_stage_start(&build.stages, Some(level), acts)?;
    let to = build.stages.iter().position(|stage| !stage.skipped && stage_start(stage, acts) == Some(next))?;
    let start = stage_start(&build.stages[from], acts).filter(|start| *start <= level)?;
    Some(Progress { from, to, left: next - level, done: (level - start) as f32 / (next - start) as f32 })
}

/// Um item da etapa e se ele troca desde a anterior.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DollItem {
    pub item: CardItem,
    pub is_new: bool,
}

/// O que a etapa escolhida mostra.
#[derive(Debug, Clone, PartialEq)]
pub struct Detail {
    pub groups: Vec<CardGroup>,
    /// As gemas que saem nesta etapa.
    pub removed: Vec<String>,
    pub skills: usize,
    pub supports: usize,
    /// Alguma gema entra nesta etapa (a legenda do "nova").
    pub has_new: bool,
    pub items: Vec<DollItem>,
    /// Quantos itens trocam.
    pub items_new: usize,
    pub points: Option<CardPoints>,
    pub notes: String,
}

impl Detail {
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.items.is_empty() && self.points.is_none() && self.notes.trim().is_empty()
    }
}

/// A etapa `index` (posição na lista inteira), comparada com a anterior não pulada.
pub fn detail(build: &FollowBuild, index: usize, look: &dyn Fn(&str) -> GemLook) -> Option<Detail> {
    let current = build.stages.get(index)?;
    let previous = previous_stage(&build.stages, index);
    let diff = diff_stages(previous, current);
    let groups = stage_groups(current, &diff.added_gems, look);
    let gems: Vec<_> = groups.iter().flat_map(|group| group.head.iter().chain(&group.rest)).collect();
    let skills = gems.iter().filter(|gem| !gem.support).count();
    let before: Vec<(&str, &str)> =
        previous.map(|prev| prev.items.iter().map(|item| (item.slot.as_str(), item.name.as_str())).collect()).unwrap_or_default();
    let items: Vec<DollItem> = stage_items(current)
        .into_iter()
        .map(|item| {
            let is_new = previous.is_some() && !before.iter().any(|(slot, name)| *slot == item.slot && *name == item.name);
            DollItem { item, is_new }
        })
        .collect();
    Some(Detail {
        skills,
        supports: gems.len() - skills,
        has_new: gems.iter().any(|gem| gem.is_new),
        removed: diff.removed_gems,
        items_new: items.iter().filter(|item| item.is_new).count(),
        items,
        points: stage_points(previous, current, diff.added_nodes),
        notes: current.notes.clone(),
        groups,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::follow::{Gem, Group, Item, Source, Tree};

    fn gema(name: &str, support: bool) -> Gem {
        Gem { name: name.into(), support, level: None, game_id: String::new() }
    }

    fn etapa(id: &str, level: Option<u32>, gems: &[(&str, bool)], items: &[(&str, &str)], nodes: &[u32]) -> Stage {
        Stage {
            id: id.into(),
            title: format!("Etapa {id}"),
            level,
            level_from: None,
            act: None,
            user_level: None,
            skipped: false,
            groups: vec![Group { label: String::new(), enabled: true, gems: gems.iter().map(|(n, s)| gema(n, *s)).collect() }],
            tree: (!nodes.is_empty()).then(|| Tree { version: String::new(), class_id: None, ascend_class_id: None, nodes: nodes.to_vec() }),
            items: items
                .iter()
                .map(|(slot, name)| Item {
                    slot: (*slot).into(),
                    name: (*name).into(),
                    base: String::new(),
                    rarity: "rare".into(),
                    mods: Vec::new(),
                    implicit_count: 0,
                })
                .collect(),
            notes: String::new(),
        }
    }

    fn build() -> FollowBuild {
        FollowBuild {
            format: 1,
            id: "b".into(),
            name: "Teste".into(),
            class_name: "Witch".into(),
            ascendancy: String::new(),
            source: Source::default(),
            imported_at: 0.0,
            notes: String::new(),
            stages: vec![
                etapa("1", Some(1), &[("Spark", false), ("Pierce I", true)], &[("gloves", "A"), ("boots", "B")], &[1, 2]),
                etapa("2", Some(12), &[("Spark", false), ("Pierce I", true)], &[("gloves", "A"), ("boots", "C")], &[1, 2, 3]),
                etapa("3", Some(30), &[("Spark", false), ("Arc", false), ("Fork", true)], &[], &[]),
            ],
            pob: None,
        }
    }

    #[test]
    fn o_resumo_de_cada_bloco() {
        let acts = BTreeMap::new();
        let blocos = tiles(&build(), Some(15), &acts);
        let resumos: Vec<Summary> = blocos.iter().map(|b| b.summary).collect();
        assert_eq!(
            resumos,
            [
                Summary::First { skills: 1, supports: 1 },
                Summary::Same,
                Summary::Change { skills: 1, supports: 1, out: 1 },
            ]
        );
        let estado: Vec<(bool, bool)> = blocos.iter().map(|b| (b.done, b.current)).collect();
        assert_eq!(estado, [(true, false), (false, true), (false, false)]);
        assert!(tiles(&build(), None, &acts).iter().all(|b| !b.current && !b.done), "sem nível, ninguém está aqui");
    }

    #[test]
    fn o_caminho_ate_a_proxima_etapa() {
        let acts = BTreeMap::new();
        assert_eq!(progress(&build(), Some(21), &acts), Some(Progress { from: 1, to: 2, left: 9, done: 0.5 }));
        assert_eq!(progress(&build(), Some(12), &acts).map(|p| (p.left, p.done)), Some((18, 0.0)), "acabou de entrar");
        assert_eq!(progress(&build(), Some(50), &acts), None, "na última não há próxima");
        assert_eq!(progress(&build(), None, &acts), None);
        let mut b = build();
        b.stages[1].skipped = true;
        assert_eq!(progress(&b, Some(21), &acts).map(|p| (p.from, p.to)), Some((0, 2)), "a pulada fica de fora");
        b.stages[0].level = None;
        assert_eq!(progress(&b, Some(21), &acts), None, "sem o nível em que a atual começa, não há de onde medir");
    }

    #[test]
    fn a_etapa_pulada_some_da_conta() {
        let mut b = build();
        b.stages[1].skipped = true;
        let blocos = tiles(&b, Some(40), &BTreeMap::new());
        assert!(blocos[1].skipped && !blocos[1].done);
        assert_eq!(blocos[2].summary, Summary::Change { skills: 1, supports: 1, out: 1 }, "compara com a 1, não com a pulada");
        assert!(blocos[2].current);
    }

    #[test]
    fn o_detalhe_conta_gemas_itens_e_pontos() {
        let look = |_: &str| GemLook::default();
        let b = build();
        let primeira = detail(&b, 0, &look).expect("existe");
        assert_eq!((primeira.skills, primeira.supports, primeira.items_new), (1, 1, 0), "a primeira não troca nada");
        assert!(!primeira.has_new);
        let segunda = detail(&b, 1, &look).expect("existe");
        let trocam: Vec<(&str, bool)> = segunda.items.iter().map(|d| (d.item.slot.as_str(), d.is_new)).collect();
        assert_eq!(trocam, [("gloves", false), ("boots", true)]);
        assert_eq!(segunda.points.map(|p| (p.total, p.added)), Some((3, 1)));
        let terceira = detail(&b, 2, &look).expect("existe");
        assert_eq!(terceira.removed, ["Pierce I"]);
        assert!(terceira.has_new);
        assert!(detail(&b, 9, &look).is_none());
        let topo = head(&b, Some(15), &BTreeMap::new());
        assert_eq!((topo.current.as_str(), topo.next_level), ("Etapa 2", Some(30)));
        assert_eq!(head(&b, None, &BTreeMap::new()).current, "");
    }
}
