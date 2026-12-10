//! O retrato do card da "Minha build" por cima do jogo (Alt+B) e o do aviso de etapa nova.
//!
//! Como o HUD, o card não tem regra: a janela principal monta o retrato pronto ([`BuildCard`], [`BuildNotice`]) e o
//! processo dos overlays só desenha. Porte do `follow-card.component.ts` e do aviso (`notice-window.cjs`) do `upstream`
//! (MIT), com uma diferença de propósito: lá, Q e E trocam a etapa com o mouse em cima do card, e a tecla **também
//! chega ao jogo** (solta a habilidade). Aqui a etapa troca por clique nas setas do card (uma tecla do jogador = uma
//! ação, `docs/REGRAS.md`).
//!
//! O card mostra só as etapas que o jogador não pulou, como no `upstream`: a posição e o total contam só essas.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::stage::{self, diff_stages, next_start, stage_progress, stage_start};
use super::{FollowBuild, Stage, SLOT_ORDER};

/// A cor da gema no jogo, pelo atributo dela.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum GemColor {
    Red,
    Green,
    Blue,
    #[default]
    White,
}

/// O que o card sabe de uma gema além do nome: a cor, se é suporte e a figura.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GemLook {
    pub color: GemColor,
    /// `None` quando os dados não conhecem a gema: vale o que o PoB2 gravou.
    pub support: Option<bool>,
    /// O caminho da figura embutida (o do `icons.json`), se houver.
    pub icon: Option<String>,
}

/// Uma gema no card.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardGem {
    /// O nome em inglês, como o PoB2 grava: é o que aparece e o que o clique copia (os nomes das gemas em português
    /// não estão nos dados do app).
    pub name: String,
    pub color: GemColor,
    pub icon: Option<String>,
    pub support: bool,
    /// Entrou nesta etapa (não estava na anterior).
    pub is_new: bool,
}

/// Um grupo de gemas: a habilidade em destaque e os suportes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardGroup {
    /// A habilidade do grupo; `None` num grupo só de suportes.
    pub head: Option<CardGem>,
    pub rest: Vec<CardGem>,
    /// Desligado no PoB2: aparece apagado.
    pub enabled: bool,
}

/// Os pontos de passiva da etapa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardPoints {
    /// A primeira etapa com árvore: mostra o total, não o que mudou.
    pub first: bool,
    pub total: usize,
    pub added: usize,
}

/// Um item da etapa.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardItem {
    /// O slot comum (`weapon`, `ring1`, `flask2`): a tela escolhe o rótulo.
    pub slot: String,
    pub name: String,
    pub base: String,
    pub rarity: String,
    pub mods: Vec<String>,
    pub implicit_count: usize,
}

/// O que a próxima etapa traz.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardNext {
    /// O nível em que ela começa, se souber.
    pub level: Option<u32>,
    pub title: String,
    /// A primeira habilidade nova.
    pub skill: Option<CardGem>,
    pub other_gems: usize,
    pub points: usize,
}

/// O card inteiro.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildCard {
    pub build: String,
    /// O título da etapa; vazio, a tela escreve "Etapa N".
    pub stage: String,
    /// A posição da etapa à vista entre as seguidas, a partir de 0.
    pub index: usize,
    pub total: usize,
    pub start: Option<u32>,
    /// O último nível desta etapa (um antes do começo da próxima).
    pub end: Option<u32>,
    /// O nível do personagem, se já foi lido.
    pub level: Option<u32>,
    /// É a etapa do nível do personagem.
    pub here: bool,
    /// De 0 a 1 entre esta etapa e a próxima, só na etapa do nível.
    pub progress: Option<f64>,
    pub groups: Vec<CardGroup>,
    /// Gemas que saíram desde a etapa anterior.
    pub removed: Vec<String>,
    pub points: Option<CardPoints>,
    pub items: Vec<CardItem>,
    pub notes: String,
    pub next: Option<CardNext>,
    /// A tecla que abre e fecha o card, já escrita (para o rodapé).
    pub key: String,
}

impl BuildCard {
    pub fn can_prev(&self) -> bool {
        self.index > 0
    }

    pub fn can_next(&self) -> bool {
        self.index + 1 < self.total
    }
}

/// Uma habilidade no aviso.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoticeLine {
    pub skill: CardGem,
    /// A habilidade é nova (a etapa anterior não a usava).
    pub is_new: bool,
    pub supports: Vec<CardGem>,
}

/// O aviso de etapa nova: aparece por cima do jogo quando o personagem sobe de nível e muda de etapa, e some sozinho.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BuildNotice {
    /// Muda a cada aviso: o mesmo número é o mesmo aviso.
    pub serial: u64,
    pub build: String,
    pub stage: String,
    pub index: usize,
    /// O nível que levou à etapa.
    pub level: u32,
    pub lines: Vec<NoticeLine>,
    pub added_nodes: usize,
    pub removed: Vec<String>,
    /// A tecla do card, para o "aperte Alt+B para ver".
    pub key: String,
}

/// O que o jogador faz no card ou no aviso. Quem age é a janela principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CardCommand {
    /// A etapa anterior.
    Prev,
    /// A próxima etapa.
    Next,
    /// Volta para a etapa do nível do personagem.
    Here,
    /// Fecha o card.
    Close,
    /// Copia este texto (o nome de uma gema) para a área de transferência.
    Copy(String),
    /// Fecha o aviso.
    CloseNotice,
}

/// As etapas seguidas (sem as puladas).
fn followed(build: &FollowBuild) -> Vec<&Stage> {
    build.stages.iter().filter(|stage| !stage.skipped).collect()
}

/// A posição, entre as etapas seguidas, da etapa do nível do personagem. `None` sem etapa.
pub fn level_stage(build: &FollowBuild, level: Option<u32>, acts: &BTreeMap<u32, u32>) -> Option<usize> {
    let index = stage::current_stage_index(&build.stages, level, acts)?;
    let position = build.stages[..index].iter().filter(|stage| !stage.skipped).count();
    let total = followed_count(build);
    (total > 0).then(|| position.min(total - 1))
}

/// Quantas etapas o card mostra.
pub fn followed_count(build: &FollowBuild) -> usize {
    build.stages.iter().filter(|stage| !stage.skipped).count()
}

fn gem(name: &str, support: bool, is_new: bool, look: &dyn Fn(&str) -> GemLook) -> CardGem {
    let found = look(name);
    CardGem { name: name.to_owned(), color: found.color, icon: found.icon, support: found.support.unwrap_or(support), is_new }
}

/// Os grupos de gemas de uma etapa, com o "nova" no que está em `added` (o card e a página "Minha build").
pub fn stage_groups(current: &Stage, added: &[String], look: &dyn Fn(&str) -> GemLook) -> Vec<CardGroup> {
    current
        .groups
        .iter()
        .map(|group| {
            let mut gems = group.gems.iter().map(|g| gem(&g.name, g.support, added.contains(&g.name), look));
            let (head, mut rest) = match gems.next() {
                Some(first) if !first.support => (Some(first), Vec::new()),
                Some(first) => (None, vec![first]),
                None => (None, Vec::new()),
            };
            rest.extend(gems);
            CardGroup { head, rest, enabled: group.enabled }
        })
        .collect()
}

/// Os pontos de passiva da etapa: o total e quantos entraram desde a anterior.
pub fn stage_points(previous: Option<&Stage>, current: &Stage, added: usize) -> Option<CardPoints> {
    current.tree.as_ref().map(|tree| {
        let first = previous.and_then(|prev| prev.tree.as_ref()).is_none();
        CardPoints { first, total: tree.nodes.len(), added }
    })
}

/// Os itens da etapa, na ordem dos slots.
pub fn stage_items(current: &Stage) -> Vec<CardItem> {
    let mut items: Vec<CardItem> = current
        .items
        .iter()
        .map(|item| CardItem {
            slot: item.slot.clone(),
            name: item.name.clone(),
            base: item.base.clone(),
            rarity: item.rarity.clone(),
            mods: item.mods.clone(),
            implicit_count: item.implicit_count as usize,
        })
        .collect();
    let order = |slot: &str| SLOT_ORDER.iter().position(|s| *s == slot).unwrap_or(SLOT_ORDER.len());
    items.sort_by(|a, b| order(&a.slot).cmp(&order(&b.slot)).then_with(|| a.slot.cmp(&b.slot)));
    items
}

/// O card na etapa `viewed` (a posição entre as seguidas; `None`: a do nível).
pub fn card(
    build: &FollowBuild,
    viewed: Option<usize>,
    level: Option<u32>,
    acts: &BTreeMap<u32, u32>,
    look: &dyn Fn(&str) -> GemLook,
    key: &str,
) -> Option<BuildCard> {
    let stages = followed(build);
    if stages.is_empty() {
        return None;
    }
    let at_level = level_stage(build, level, acts).unwrap_or(0);
    let index = viewed.unwrap_or(at_level).min(stages.len() - 1);
    let current = stages[index];
    let previous = index.checked_sub(1).map(|i| stages[i]);
    let starts: Vec<Option<u32>> = stages.iter().map(|stage| stage_start(stage, acts)).collect();
    let start = starts[index];
    let next_level = next_start(&starts, index);
    let here = index == at_level;
    let diff = diff_stages(previous, current);
    let groups = stage_groups(current, &diff.added_gems, look);
    let points = stage_points(previous, current, diff.added_nodes);
    let items = stage_items(current);
    let next = stages.get(index + 1).and_then(|after| {
        // Sem a gema nos dados, vale o que o PoB2 gravou.
        let recorded = |name: &str| after.groups.iter().flat_map(|g| &g.gems).any(|g| g.name == name && g.support);
        let summary = stage::next_summary(&stages, index, |name| look(name).support.unwrap_or_else(|| recorded(name)))?;
        Some(CardNext {
            level: stage_start(after, acts),
            title: after.title.clone(),
            skill: (!summary.skill.is_empty()).then(|| gem(&summary.skill, false, true, look)),
            other_gems: summary.other_gems,
            points: summary.points,
        })
    });
    Some(BuildCard {
        build: build.name.clone(),
        stage: current.title.clone(),
        index,
        total: stages.len(),
        start,
        end: next_level.filter(|next| start.is_none_or(|start| *next > start)).map(|next| next - 1),
        level,
        here,
        progress: if here { stage_progress(start, next_level, level) } else { None },
        groups,
        removed: diff.removed_gems,
        points,
        items,
        notes: current.notes.clone(),
        next,
        key: key.to_owned(),
    })
}

/// O aviso da etapa `index` (posição na lista inteira, como o [`stage::entered_stage`] devolve), no nível `level`.
pub fn notice(
    build: &FollowBuild,
    index: usize,
    level: u32,
    look: &dyn Fn(&str) -> GemLook,
    key: &str,
    serial: u64,
) -> Option<BuildNotice> {
    let current = build.stages.get(index)?;
    let previous = stage::previous_stage(&build.stages, index);
    let lines = stage::notice_groups(previous, current)
        .into_iter()
        .map(|group| NoticeLine {
            skill: gem(&group.skill, false, group.is_new, look),
            is_new: group.is_new,
            supports: group.supports.iter().map(|name| gem(name, true, true, look)).collect(),
        })
        .collect();
    let diff = diff_stages(previous, current);
    Some(BuildNotice {
        serial,
        build: build.name.clone(),
        stage: current.title.clone(),
        index: build.stages[..index].iter().filter(|stage| !stage.skipped).count(),
        level,
        lines,
        added_nodes: diff.added_nodes,
        removed: diff.removed_gems,
        key: key.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::follow::{Gem, Group, Item, Tree};

    fn acts() -> BTreeMap<u32, u32> {
        BTreeMap::from([(1, 1), (2, 13)])
    }

    fn g(name: &str, support: bool) -> Gem {
        Gem { name: name.into(), support, ..Gem::default() }
    }

    fn stage(id: &str, level: u32, groups: Vec<Vec<Gem>>, nodes: &[u32]) -> Stage {
        Stage {
            id: id.into(),
            title: format!("Etapa {id}"),
            level: Some(level),
            groups: groups.into_iter().map(|gems| Group { label: String::new(), enabled: true, gems }).collect(),
            tree: (!nodes.is_empty()).then(|| Tree { nodes: nodes.to_vec(), ..Tree::default() }),
            ..Stage::default()
        }
    }

    fn build() -> FollowBuild {
        let mut first = stage("1", 1, vec![vec![g("Spark", false), g("Pierce I", true)]], &[1, 2]);
        first.items = vec![
            Item { slot: "ring1".into(), name: "Anel".into(), ..Item::default() },
            Item { slot: "weapon".into(), name: "Cajado".into(), ..Item::default() },
        ];
        FollowBuild {
            name: "Faísca".into(),
            stages: vec![
                first,
                stage("2", 15, vec![vec![g("Spark", false), g("Chain I", true)], vec![g("Frost Bomb", false)]], &[1, 2, 3]),
                Stage { skipped: true, ..stage("3", 20, vec![vec![g("Fireball", false)]], &[]) },
                stage("4", 30, vec![vec![g("Spark", false)]], &[1, 2, 3, 4, 5]),
            ],
            ..FollowBuild::default()
        }
    }

    fn look(name: &str) -> GemLook {
        match name {
            "Spark" | "Frost Bomb" => {
                GemLook { color: GemColor::Blue, support: Some(false), icon: Some(format!("icons/{name}.webp")) }
            }
            "Chain I" | "Pierce I" => GemLook { color: GemColor::Green, support: Some(true), icon: None },
            _ => GemLook::default(),
        }
    }

    #[test]
    fn o_card_abre_na_etapa_do_nivel_sem_as_puladas() {
        let card = card(&build(), None, Some(22), &acts(), &look, "Alt+B").unwrap();
        assert_eq!((card.index, card.total, card.here), (1, 3, true), "a pulada não conta");
        assert_eq!((card.start, card.end), (Some(15), Some(29)));
        assert_eq!(card.progress, Some(7.0 / 15.0));
        let head = card.groups[0].head.as_ref().unwrap();
        assert_eq!((head.name.as_str(), head.color, head.is_new), ("Spark", GemColor::Blue, false));
        assert!(card.groups[0].rest[0].is_new, "o Chain I entrou nesta etapa");
        assert!(card.groups[1].head.as_ref().unwrap().is_new);
        assert_eq!(card.removed, ["Pierce I"]);
        assert_eq!(card.points, Some(CardPoints { first: false, total: 3, added: 1 }));
        let next = card.next.as_ref().unwrap();
        assert_eq!((next.level, next.skill.is_none(), next.other_gems, next.points), (Some(30), true, 0, 2));
        assert_eq!(card.key, "Alt+B");
    }

    #[test]
    fn outra_etapa_a_vista_e_a_primeira() {
        let card = card(&build(), Some(0), Some(22), &acts(), &look, "").unwrap();
        assert!(!card.here && !card.can_prev() && card.can_next());
        assert_eq!(card.progress, None, "a barra só na etapa do nível");
        assert_eq!(card.points, Some(CardPoints { first: true, total: 2, added: 0 }));
        let slots: Vec<&str> = card.items.iter().map(|i| i.slot.as_str()).collect();
        assert_eq!(slots, ["weapon", "ring1"], "na ordem dos slots");
        let next = card.next.unwrap();
        assert_eq!(next.skill.map(|s| s.name), Some("Frost Bomb".into()));
        assert_eq!(next.other_gems, 1, "o Chain I");
        let last = super::card(&build(), Some(99), None, &acts(), &look, "").unwrap();
        assert_eq!((last.index, last.next.is_none(), last.can_next()), (2, true, false));
        assert!(super::card(&FollowBuild::default(), None, None, &acts(), &look, "").is_none());
    }

    #[test]
    fn grupo_so_de_suportes_nao_tem_destaque() {
        let mut b = build();
        b.stages[0].groups = vec![Group { label: String::new(), enabled: false, gems: vec![g("Pierce I", true)] }];
        let card = card(&b, Some(0), None, &acts(), &look, "").unwrap();
        assert!(card.groups[0].head.is_none());
        assert_eq!(card.groups[0].rest.len(), 1);
        assert!(!card.groups[0].enabled);
    }

    #[test]
    fn aviso_da_etapa_nova() {
        let b = build();
        let notice = notice(&b, 3, 30, &look, "Alt+B", 7).unwrap();
        assert_eq!((notice.index, notice.level, notice.serial), (2, 30, 7), "a posição conta só as seguidas");
        assert_eq!(notice.added_nodes, 2);
        assert_eq!(notice.removed, ["Chain I", "Frost Bomb"]);
        assert!(notice.lines.is_empty(), "nada novo: o Spark já estava");
        let second = super::notice(&b, 1, 15, &look, "", 8).unwrap();
        assert_eq!(second.lines.len(), 2);
        assert_eq!(second.lines[0].skill.name, "Frost Bomb");
        assert!(second.lines[0].is_new);
        let supports: Vec<&str> = second.lines[1].supports.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(supports, ["Chain I"]);
        assert!(super::notice(&b, 9, 1, &look, "", 0).is_none());
    }

    #[test]
    fn retrato_atravessa_em_json() {
        let card = card(&build(), None, Some(22), &acts(), &look, "Alt+B").unwrap();
        let text = serde_json::to_string(&card).unwrap();
        assert_eq!(serde_json::from_str::<BuildCard>(&text).unwrap(), card);
    }
}
