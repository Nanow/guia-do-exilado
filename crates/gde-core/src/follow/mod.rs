//! "Minha build": a build que o jogador segue, dividida em etapas (gemas, árvore, itens e notas de cada fase do jogo).
//!
//! Porte do `follow-model.cjs`, do `pob-follow.cjs` e do `follow-pob.cjs` do `upstream` (MIT), com o formato do arquivo
//! dele (`follow/<id>.json`, [`FOLLOW_FORMAT`]), para os dois apps lerem o mesmo arquivo. Daqui saem as regras puras: a
//! etapa que cada título indica, de que slot é cada item, como os conjuntos do PoB2 viram etapas e como uma build relida
//! guarda o que o jogador ajustou. Qual etapa vale para o nível do personagem fica em [`stage`]; o arquivo, em [`store`];
//! o que o jogador colou (código, XML ou link), em [`import`]; o planner do Maxroll, em [`maxroll`]; as contas da página
//! "Minha build" (o resumo de cada etapa, os itens que trocam), em [`page`].
//!
//! **Diferenças do `upstream`, de propósito:** as builds vêm do PoB2 (a pasta de builds dele, o código colado ou um link
//! de site de código do PoB2) e do planner do Maxroll (um JSON público, um pedido no clique). As do Mobalytics e a do
//! personagem no poe.ninja, que o `upstream` lê por uma janela de navegador escondida (passando pela checagem do
//! Cloudflare), ficam de fora: `docs/PLANO_FUNCOES_UPSTREAM.md`, "Fica de fora". Um arquivo dele com uma build dessas
//! fontes ainda abre aqui, porque o formato é o mesmo.

pub mod card;
pub mod import;
pub mod maxroll;
pub mod page;
pub mod stage;
pub mod store;

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::maps::profiles::fold;
use crate::pob::build_data::{BuildData, ItemsData, ItemSet, SkillSet, TreeSpec};
use crate::pob::BuildError;

/// Versão do formato do arquivo (`format`), a mesma do `upstream`.
pub const FOLLOW_FORMAT: u32 = 1;

/// O nível mais alto do personagem.
pub const MAX_LEVEL: u32 = 100;

/// De onde a build veio. O texto vai para o arquivo como o `upstream` grava (`source.kind`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SourceKind {
    /// Um `.xml` da pasta de builds do PoB2, ou o XML colado.
    #[default]
    Pob,
    /// Um link do pobb.in.
    Pobbin,
    /// O código do PoB2 colado, ou um link de outro site de código (pastebin, rentry, poe2db).
    Paste,
    /// Um link de código do PoB2 no poe.ninja.
    Ninja,
    /// Um link de código do PoB2 no Maxroll.
    Maxroll,
    /// Só do `upstream` (página do Mobalytics): abre, mas nunca é atualizada aqui.
    Mobalytics,
}

impl SourceKind {
    /// O texto do arquivo; outro valor cai no padrão.
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text {
            "pob" => Self::Pob,
            "pobbin" => Self::Pobbin,
            "paste" => Self::Paste,
            "ninja" => Self::Ninja,
            "maxroll" => Self::Maxroll,
            "mobalytics" => Self::Mobalytics,
            _ => return None,
        })
    }
}

/// De onde a build veio e o link, quando veio de um.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Source {
    pub kind: SourceKind,
    pub url: String,
}

/// O `.xml` do PoB2 de onde a build veio, para ser relida quando o jogador o muda no PoB2.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PobLink {
    /// No `upstream`, o id do perfil do Upgrader; aqui, o nome do arquivo (o app não tem perfis).
    pub profile_id: String,
    pub xml_path: String,
    /// Quando o arquivo foi mudado pela última vez, em ms desde 1970 (o `mtimeMs` do Node).
    pub mtime_ms: f64,
}

/// Uma gema de um grupo.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Gem {
    /// Em inglês, como o PoB2 grava; a tela mostra no idioma do jogo.
    pub name: String,
    pub support: bool,
    pub level: Option<u32>,
    /// O id do jogo (`Metadata/Items/Gems/...`), quando o PoB2 gravou.
    pub game_id: String,
}

/// Um grupo de gemas: a habilidade e os suportes ligados a ela.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Group {
    pub label: String,
    /// Desligado no PoB2: alternativa, nunca conta como gema que entra ou sai.
    pub enabled: bool,
    pub gems: Vec<Gem>,
}

impl Default for Group {
    fn default() -> Self {
        Self { label: String::new(), enabled: true, gems: Vec::new() }
    }
}

/// A árvore de uma etapa.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Tree {
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ascend_class_id: Option<i64>,
    pub nodes: Vec<u32>,
}

/// Um item de uma etapa.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    /// O slot pelo nome comum a todas as fontes ([`slot_of`]): `weapon`, `ring1`, `flask2`...
    pub slot: String,
    pub name: String,
    pub base: String,
    /// Em minúsculas (`rare`, `unique`...).
    pub rarity: String,
    pub mods: Vec<String>,
    pub implicit_count: u32,
}

/// De onde veio o nível de início da etapa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LevelFrom {
    /// A fonte deu o número.
    Source,
    /// Lido do título ("Level 15-28").
    Title,
}

/// Uma etapa: o que usar numa fase do jogo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Stage {
    pub id: String,
    pub title: String,
    /// O nível em que a etapa começa, pela fonte ou pelo título.
    pub level: Option<u32>,
    pub level_from: Option<LevelFrom>,
    /// O ato que o título indica ("Act 2"), para quando não há nível.
    pub act: Option<u32>,
    /// O nível que o jogador escolheu; vale mais que os outros.
    pub user_level: Option<u32>,
    /// Pulada pelo jogador (um caminho da build que ele não segue).
    pub skipped: bool,
    pub groups: Vec<Group>,
    pub tree: Option<Tree>,
    pub items: Vec<Item>,
    pub notes: String,
}

impl Stage {
    /// Tem algo para mostrar? Etapa vazia não entra na build.
    pub fn has_content(&self) -> bool {
        !self.groups.is_empty() || self.tree.is_some() || !self.items.is_empty() || !self.notes.is_empty()
    }
}

/// A build seguida.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FollowBuild {
    pub format: u32,
    pub id: String,
    pub name: String,
    pub class_name: String,
    pub ascendancy: String,
    pub source: Source,
    /// Quando foi importada, em ms desde 1970.
    pub imported_at: f64,
    pub notes: String,
    pub stages: Vec<Stage>,
    pub pob: Option<PobLink>,
}

impl FollowBuild {
    /// As etapas que o jogador não pulou, com a posição de cada uma na lista inteira.
    pub fn followed(&self) -> impl Iterator<Item = (usize, &Stage)> {
        self.stages.iter().enumerate().filter(|(_, stage)| !stage.skipped)
    }
}

// ─────────────────────────── títulos e slots ───────────────────────────

fn valid_level(n: i64) -> Option<u32> {
    (1..=i64::from(MAX_LEVEL)).contains(&n).then_some(n as u32)
}

static ORDER_MARK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{[^}]*\}").expect("padrão fixo"));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));

/// O título sem as marcas de ordem do Mobalytics (`Act 1 {1}`) e sem espaço sobrando.
pub fn clean_title(title: &str) -> String {
    let without = ORDER_MARK.replace_all(title, " ");
    SPACES.replace_all(without.trim(), " ").into_owned()
}

static RE_ACT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:act|ato)\s*(\d)\b").expect("padrão fixo"));
// Sem olhar-adiante no `regex`: o `(?!\d)` do `upstream` vira "um não-dígito ou o fim" depois do segundo número.
static RE_RANGE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:^|[^\d])(\d{1,3})\s*(?:-|–|ao|a|to)\s*(\d{1,3})(?:[^\d]|$)").expect("padrão fixo"));
static RE_UP_TO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(?:ate|up to|until|till)\s+(?:o\s+)?(?:level|lvl|lv|nivel|nv)?\.?\s*\d{1,3}\b").expect("padrão fixo")
});
static RE_LABELED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:level|lvl|lv|nivel|nv)\.?\s*(\d{1,3})\b").expect("padrão fixo"));
static RE_PLUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|[^\d])(\d{1,3})\s*\+").expect("padrão fixo"));

/// O nível de início e o ato escritos no título de uma etapa, em inglês ou português ("Level 15-28 (Act 2)", "Do 15 ao
/// 30", "59+", "Até level 14").
pub fn level_hints(title: &str) -> (Option<u32>, Option<u32>) {
    let text = fold(&clean_title(title));
    let number = |m: Option<regex::Match<'_>>| m.and_then(|m| m.as_str().parse::<i64>().ok());
    let act = RE_ACT.captures(&text).and_then(|c| number(c.get(1))).map(|n| n as u32);
    let level = if let Some(range) = RE_RANGE.captures(&text).filter(|c| number(c.get(1)) < number(c.get(2))) {
        number(range.get(1)).and_then(valid_level)
    } else if RE_UP_TO.is_match(&text) {
        Some(1)
    } else if let Some(labeled) = RE_LABELED.captures(&text) {
        number(labeled.get(1)).and_then(valid_level)
    } else {
        RE_PLUS.captures(&text).and_then(|c| number(c.get(1))).and_then(valid_level)
    };
    (level, act)
}

/// Os slots de equipamento, na ordem em que a tela os mostra.
pub const SLOT_ORDER: [&str; 11] =
    ["weapon", "offhand", "helmet", "body", "gloves", "boots", "amulet", "ring1", "ring2", "ring3", "belt"];

const SLOT_ALIASES: [(&str, &[&str]); 11] = [
    ("weapon", &["weapon 1", "weapon", "mainhand", "main hand", "weapon1"]),
    ("offhand", &["weapon 2", "offhand", "off hand", "weapon2", "shield"]),
    ("helmet", &["helmet", "helm"]),
    ("body", &["body armour", "body armor", "body", "chest"]),
    ("gloves", &["gloves"]),
    ("boots", &["boots"]),
    ("amulet", &["amulet"]),
    ("ring1", &["ring 1", "ring", "leftring", "left ring", "ring1"]),
    ("ring2", &["ring 2", "rightring", "right ring", "ring2"]),
    ("ring3", &["ring 3", "extraring", "extra ring", "ring3"]),
    ("belt", &["belt"]),
];

static LETTER_DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z])([0-9])").expect("padrão fixo"));
static FLASK_CHARM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(flask|charm)\s*(\d)$").expect("padrão fixo"));

/// O slot comum pelo nome que a fonte dá (`Weapon 1`, `Ring 2`, `Flask 1`, `mainHand`); `None` para o que não é slot de
/// equipamento (a troca de arma, os braços do Kalguur).
pub fn slot_of(name: &str) -> Option<String> {
    // `mainHand` e `leftRing` (Mobalytics) viram `mainhand` e `leftring`, que estão na lista.
    let lower = fold(name);
    let split = LETTER_DIGIT.replace_all(&lower, "$1 $2").replace(['_', '-'], " ");
    let n = SPACES.replace_all(split.trim(), " ").into_owned();
    let joined = n.replace(' ', "");
    for (slot, names) in SLOT_ALIASES {
        if names.contains(&n.as_str()) || names.contains(&joined.as_str()) {
            return Some(slot.to_owned());
        }
    }
    FLASK_CHARM.captures(&n).map(|c| format!("{}{}", &c[1], &c[2]))
}

/// O nome do slot como o PoB2 o escreve (`ring1` vira `Ring 1`), para a tela dar o nome no idioma do jogo
/// (`gde_core::pob::slot_name`).
pub fn slot_pob_name(slot: &str) -> String {
    let fixed = match slot {
        "weapon" => "Weapon 1",
        "offhand" => "Weapon 2",
        "helmet" => "Helmet",
        "body" => "Body Armour",
        "gloves" => "Gloves",
        "boots" => "Boots",
        "amulet" => "Amulet",
        "belt" => "Belt",
        _ => "",
    };
    if !fixed.is_empty() {
        return fixed.to_owned();
    }
    for (prefix, name) in [("ring", "Ring"), ("flask", "Flask"), ("charm", "Charm")] {
        if let Some(number) = slot.strip_prefix(prefix).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit())) {
            return format!("{name} {number}");
        }
    }
    slot.to_owned()
}

/// Uma etapa nova a partir do que a fonte deu, com o nível lido do título quando a fonte não deu um.
pub fn make_stage(id: String, title: &str, level: Option<i64>, groups: Vec<Group>, tree: Option<Tree>, items: Vec<Item>, notes: &str) -> Stage {
    let (hint_level, act) = level_hints(title);
    let source_level = level.and_then(valid_level);
    let level = source_level.or(hint_level);
    let level_from = match (source_level, hint_level) {
        (Some(_), _) => Some(LevelFrom::Source),
        (None, Some(_)) => Some(LevelFrom::Title),
        _ => None,
    };
    Stage {
        id,
        title: clean_title(title),
        level,
        level_from,
        act,
        user_level: None,
        skipped: false,
        groups: groups.into_iter().filter(|group| !group.gems.is_empty()).collect(),
        tree: tree.filter(|tree| !tree.nodes.is_empty()),
        items: items.into_iter().filter(|item| !item.slot.is_empty() && !item.name.is_empty()).collect(),
        notes: notes.trim().to_owned(),
    }
}

// ─────────────────────────── do PoB2 para etapas ───────────────────────────

fn title_key(title: &str) -> String {
    let folded = fold(&clean_title(title));
    folded
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Uma etapa montada a partir dos conjuntos do PoB2.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Paired<'a> {
    pub title: &'a str,
    pub skills: Option<&'a SkillSet>,
    pub tree: Option<&'a TreeSpec>,
    pub items: Option<&'a ItemSet>,
}

/// Como três listas de títulos (gemas, árvore, itens) viram etapas: a lista mais longa manda; as outras entram pelo título
/// igual e, se tiverem o mesmo tamanho, pela posição. Uma lista de um só conjunto vale para todas as etapas. Devolve, por
/// etapa, a lista que manda e a posição em cada lista (o `pairStages` do `upstream`, que o PoB2 e o Maxroll usam).
pub fn pair_lists(titles: &[Vec<&str>; 3]) -> Vec<(usize, [Option<usize>; 3])> {
    // Em caso de empate vence a primeira (gemas, árvore, itens), como no `reduce` do `upstream`.
    let mut lead = 0;
    for (index, list) in titles.iter().enumerate() {
        if list.len() > titles[lead].len() {
            lead = index;
        }
    }
    let lead_len = titles[lead].len();
    let pick = |list: usize, title: &str, at: usize| -> Option<usize> {
        let rows = &titles[list];
        if rows.is_empty() {
            return None;
        }
        if rows.len() == 1 {
            return Some(0);
        }
        let key = title_key(title);
        if !key.is_empty() {
            if let Some(found) = rows.iter().position(|row| title_key(row) == key) {
                return Some(found);
            }
        }
        (rows.len() == lead_len).then_some(at)
    };
    (0..lead_len)
        .map(|at| {
            let title = titles[lead][at];
            let index = |list: usize| if list == lead { Some(at) } else { pick(list, title, at) };
            (lead, [index(0), index(1), index(2)])
        })
        .collect()
}

/// Como os conjuntos do PoB2 viram etapas ([`pair_lists`]).
pub fn pair_stages<'a>(skills: &'a [SkillSet], trees: &'a [TreeSpec], items: &'a [ItemSet]) -> Vec<Paired<'a>> {
    let titles: [Vec<&str>; 3] = [
        skills.iter().map(|s| s.title.as_str()).collect(),
        trees.iter().map(|t| t.title.as_str()).collect(),
        items.iter().map(|i| i.title.as_str()).collect(),
    ];
    pair_lists(&titles)
        .into_iter()
        .map(|(lead, [s, t, i])| {
            let at = [s, t, i][lead].unwrap_or(0);
            Paired {
                title: titles[lead][at],
                skills: s.map(|i| &skills[i]),
                tree: t.map(|i| &trees[i]),
                items: i.map(|i| &items[i]),
            }
        })
        .collect()
}

fn groups_of(set: &SkillSet) -> Vec<Group> {
    set.groups
        .iter()
        // Habilidade dada por item ou passiva: o jogador não encaixa.
        .filter(|group| group.source.is_empty())
        .map(|group| Group {
            label: group.label.clone(),
            enabled: group.enabled,
            gems: group
                .gems
                .iter()
                .filter(|gem| !gem.name.is_empty())
                .map(|gem| Gem { name: gem.name.clone(), support: gem.support, level: gem.level, game_id: gem.gem_id.clone() })
                .collect(),
        })
        .filter(|group| !group.gems.is_empty())
        .collect()
}

fn tree_of(spec: &TreeSpec) -> Tree {
    Tree {
        version: spec.tree_version.clone(),
        class_id: Some(spec.class_id),
        ascend_class_id: Some(spec.ascend_class_id),
        nodes: spec.nodes.clone(),
    }
}

fn items_of(set: &ItemSet, all: &ItemsData) -> Vec<Item> {
    set.slots
        .iter()
        .filter_map(|(name, id)| {
            let slot = slot_of(name)?;
            let item = all.item(*id)?;
            Some(Item {
                slot,
                name: item.name.clone(),
                base: item.base.clone(),
                rarity: item.rarity.clone(),
                mods: item.mods.clone(),
                implicit_count: item.implicit_count as u32,
            })
        })
        .collect()
}

/// O que dar a uma build nova além do XML.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewBuild {
    pub id: String,
    /// Vazio: a ascendência, ou a classe.
    pub name: String,
    pub source: Source,
    pub imported_at: f64,
    pub pob: Option<PobLink>,
}

/// A build seguida a partir do XML do PoB2. Pode sair sem etapa (build vazia): quem importa avisa o jogador.
pub fn build_from_pob_xml(xml: &str, new: NewBuild) -> Result<FollowBuild, BuildError> {
    let data = BuildData::parse(xml)?;
    Ok(build_from_data(&data, new))
}

/// A build seguida a partir da build já lida.
pub fn build_from_data(data: &BuildData, new: NewBuild) -> FollowBuild {
    let stages = pair_stages(&data.skill_sets, &data.tree_specs, &data.items.sets)
        .into_iter()
        .enumerate()
        .map(|(index, pair)| {
            make_stage(
                (index + 1).to_string(),
                pair.title,
                None,
                pair.skills.map(groups_of).unwrap_or_default(),
                pair.tree.map(tree_of),
                pair.items.map(|set| items_of(set, &data.items)).unwrap_or_default(),
                "",
            )
        })
        .filter(Stage::has_content)
        .collect();
    let name = if !new.name.trim().is_empty() {
        new.name.trim().to_owned()
    } else if !data.meta.ascendancy.is_empty() {
        data.meta.ascendancy.clone()
    } else {
        data.meta.class.clone()
    };
    FollowBuild {
        format: FOLLOW_FORMAT,
        id: new.id,
        name,
        class_name: data.meta.class.clone(),
        ascendancy: data.meta.ascendancy.clone(),
        source: new.source,
        imported_at: new.imported_at,
        notes: data.notes.clone(),
        stages,
        pob: new.pob,
    }
}

/// A build relida do `.xml` que o jogador mudou no PoB2. O que ele ajustou continua: o nome, o nível de início escolhido e
/// as etapas puladas (pela mesma etapa, ou pelo mesmo título). Build de uma fonte que não é o PoB2 (a do Mobalytics, do
/// `upstream`) não troca as etapas: só guarda a data nova do arquivo.
pub fn refresh_from_xml(old: &FollowBuild, xml: &str, mtime_ms: f64) -> Result<FollowBuild, BuildError> {
    let with_time = |pob: &Option<PobLink>| pob.clone().map(|link| PobLink { mtime_ms, ..link });
    if old.source.kind == SourceKind::Mobalytics {
        return Ok(FollowBuild { pob: with_time(&old.pob), ..old.clone() });
    }
    let fresh = build_from_pob_xml(xml, NewBuild {
        id: old.id.clone(),
        name: old.name.clone(),
        source: old.source.clone(),
        imported_at: old.imported_at,
        pob: with_time(&old.pob),
    })?;
    Ok(carry_over(old, fresh))
}

/// A build nova com o que o jogador ajustou na velha: o nível de início escolhido e as etapas puladas (pela mesma etapa, ou
/// pelo mesmo título).
pub fn carry_over(old: &FollowBuild, fresh: FollowBuild) -> FollowBuild {
    let stage_key = |stage: &Stage| stage.title.trim().to_lowercase();
    let stages = fresh
        .stages
        .into_iter()
        .map(|stage| {
            let was = old
                .stages
                .iter()
                .find(|was| was.id == stage.id)
                .or_else(|| old.stages.iter().find(|was| stage_key(was) == stage_key(&stage)));
            match was {
                Some(was) => Stage { user_level: was.user_level.or(stage.user_level), skipped: was.skipped, ..stage },
                None => stage,
            }
        })
        .collect();
    FollowBuild { stages, ..fresh }
}

#[cfg(test)]
mod tests;
