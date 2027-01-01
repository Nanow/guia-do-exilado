//! Checagem de preço: do item lido ao corpo da busca no site de trade.
//!
//! Porte de `price-build.ts` e das consultas de `price-data.service.ts`. O modelo é o do
//! Exiled Exchange 2 (MIT).
//!
//! As listas do site (modificadores, itens, moedas) vêm da rede e são guardadas em disco por 12 h —
//! isso é do `gde-net`. Aqui elas são só entrada: [`PriceData::new`] recebe o JSON já lido e monta os
//! índices; nada neste módulo busca nada.

pub mod budget;
pub mod check;
pub mod tablet;
pub mod tip;
pub mod wording;

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use serde_json::{json, Map, Value};

pub use crate::config::Listing;
pub use wording::Place;

// ─────────────────────────────── tabelas ───────────────────────────────

/// Classe do item (linha `Item Class:`) → categoria do site de trade.
pub(crate) const CLASS_TO_CATEGORY: &[(&str, &str)] = &[
    ("Helmets", "armour.helmet"),
    ("Body Armours", "armour.chest"),
    ("Gloves", "armour.gloves"),
    ("Boots", "armour.boots"),
    // Até a 0.5 havia uma classe só, `Shields`; a 1.0 a dividiu em três. A checagem de preço busca as três na
    // categoria de todos os escudos; as que o site ganhou depois, uma para cada, estão em [`SHIELD_CATEGORIES`].
    // `Shields` fica na frente: é o nome que [`class_of_category`] devolve para a de todos.
    ("Shields", "armour.shield"),
    ("Tower Shields", "armour.shield"),
    ("Crest Shields", "armour.shield"),
    ("Targes", "armour.shield"),
    ("Bucklers", "armour.buckler"),
    ("Foci", "armour.focus"),
    ("Quivers", "armour.quiver"),
    ("Amulets", "accessory.amulet"),
    ("Rings", "accessory.ring"),
    ("Belts", "accessory.belt"),
    ("Wands", "weapon.wand"),
    ("Sceptres", "weapon.sceptre"),
    ("Staves", "weapon.staff"),
    ("Bows", "weapon.bow"),
    ("Crossbows", "weapon.crossbow"),
    ("One Hand Maces", "weapon.onemace"),
    ("Two Hand Maces", "weapon.twomace"),
    ("Quarterstaves", "weapon.warstaff"),
    ("Spears", "weapon.spear"),
    ("Flails", "weapon.flail"),
    ("Daggers", "weapon.dagger"),
    ("Claws", "weapon.claw"),
    ("One Hand Swords", "weapon.onesword"),
    ("Two Hand Swords", "weapon.twosword"),
    ("One Hand Axes", "weapon.oneaxe"),
    ("Two Hand Axes", "weapon.twoaxe"),
    ("Talismans", "weapon.talisman"),
    ("Traps", "weapon.trap"),
    ("Jewels", "jewel"),
    ("Life Flasks", "flask.life"),
    ("Mana Flasks", "flask.mana"),
    ("Charms", "flask.charm"),
    ("Waystones", "map.waystone"),
    ("Relics", "sanctum.relic"),
    // O jogo escreve `Item Class: Tablet`, no singular; o app em Electron só tem o plural, então toda
    // tablet cai em "o site não tem categoria para esta classe".
    ("Tablet", "map.tablet"),
    ("Tablets", "map.tablet"),
    ("Skill Gems", "gem.activegem"),
    ("Support Gems", "gem.supportgem"),
    ("Meta Gems", "gem.metagem"),
];

/// As categorias de escudo que o site de trade ganhou depois da 1.0 (vistas em 26/12/2026). Só chegam ao Guia pelo
/// PoB2: da 0.28.0 em diante, a busca de upgrades do escudo vai para a categoria do tipo dele. A checagem de preço não
/// as usa.
const SHIELD_CATEGORIES: &[(&str, &str)] =
    &[("Tower Shields", "armour.towershield"), ("Crest Shields", "armour.crestshield"), ("Targes", "armour.targe")];

/// Classe do item → tipo de equipamento usado nos dados de runas, quando o nome não é só o singular.
const AUG_CATEGORY: &[(&str, &str)] = &[
    ("Staves", "Staff"),
    ("Quarterstaves", "Warstaff"),
    ("Foci", "Focus"),
    ("Body Armours", "Body Armour"),
    // Os escudos da 1.0 têm nome próprio nos dados, sem espaço (o do Targe é só o singular). A runa que os dados
    // ainda marcam com "Shield" vale nos três ([`aug_fits`]).
    ("Tower Shields", "TowerShield"),
    ("Crest Shields", "CrestShield"),
    ("Traps", "TrapTool"),
];

/// Classes que aceitam runa.
const AUG_CLASSES: &[&str] = &[
    "Helmets",
    "Body Armours",
    "Gloves",
    "Boots",
    "Shields",
    "Tower Shields",
    "Crest Shields",
    "Targes",
    "Bucklers",
    "Foci",
    "Wands",
    "Sceptres",
    "Staves",
    "Bows",
    "Crossbows",
    "One Hand Maces",
    "Two Hand Maces",
    "Quarterstaves",
    "Spears",
    "Flails",
    "Daggers",
    "Claws",
    "One Hand Swords",
    "Two Hand Swords",
    "One Hand Axes",
    "Two Hand Axes",
    "Talismans",
    "Traps",
];

/// Categoria do site de trade (`armour.helmet`) → classe do item, como o jogo escreve na linha `Item Class:`
/// (`Helmets`). O contrário da tabela da checagem de preço; `None` para categoria que o jogo não tem como classe
/// (`weapon.one`, `jewel.abyss`...).
pub fn class_of_category(category: &str) -> Option<&'static str> {
    CLASS_TO_CATEGORY.iter().chain(SHIELD_CATEGORIES).find(|(_, categoria)| *categoria == category).map(|(classe, _)| *classe)
}

/// Se o efeito que os dados marcam com o tipo `marcado` vale na peça do tipo `category`. "Shield" era o escudo de
/// antes da 1.0, e os dados ainda marcam assim a runa que não mudou desde então: ela vale nos três escudos de hoje. A
/// que mudou vem com os nomes novos, e pode valer só em alguns (o Idol of Greust dá um efeito no Targe e outro no
/// Tower Shield e no Crest Shield).
pub fn aug_fits(marcado: &str, category: &str) -> bool {
    marcado == category || (marcado == "Shield" && matches!(category, "TowerShield" | "CrestShield" | "Targe"))
}

/// Tipo de equipamento para o editor de runas; `None` quando a peça não aceita runa.
pub fn aug_category_of(item_class: &str) -> Option<String> {
    if !AUG_CLASSES.contains(&item_class) {
        return None;
    }
    if let Some((_, nome)) = AUG_CATEGORY.iter().find(|(classe, _)| *classe == item_class) {
        return Some((*nome).to_string());
    }
    // O singular resolve o resto: `Rings` → `Ring`.
    Some(
        item_class
            .strip_suffix('s')
            .unwrap_or(item_class)
            .to_string(),
    )
}

const PSEUDO_ELE: &str = "pseudo.pseudo_total_elemental_resistance";
const PSEUDO_CHAOS: &str = "pseudo.pseudo_total_chaos_resistance";
const PSEUDO_LIFE: &str = "pseudo.pseudo_total_life";
/// Quantos prefixos e quantos sufixos o item tem: os pseudo-mods "# Prefix Modifiers" e "# Suffix Modifiers" do site.
const PSEUDO_PREFIXES: &str = "pseudo.pseudo_number_of_prefix_mods";
const PSEUDO_SUFFIXES: &str = "pseudo.pseudo_number_of_suffix_mods";

/// Linhas de resistência e quanto cada uma soma em elemental e em caos.
const RES: &[(&str, f64, f64)] = &[
    ("#% to fire resistance", 1.0, 0.0),
    ("#% to cold resistance", 1.0, 0.0),
    ("#% to lightning resistance", 1.0, 0.0),
    ("#% to all elemental resistances", 3.0, 0.0),
    ("#% to all resistances", 3.0, 1.0),
    ("#% to fire and lightning resistances", 2.0, 0.0),
    ("#% to fire and cold resistances", 2.0, 0.0),
    ("#% to cold and lightning resistances", 2.0, 0.0),
    ("#% to chaos resistance", 0.0, 1.0),
    ("#% to fire and chaos resistances", 1.0, 1.0),
    ("#% to cold and chaos resistances", 1.0, 1.0),
    ("#% to lightning and chaos resistances", 1.0, 1.0),
];

// ─────────────────────────────── tipos ───────────────────────────────

/// O que o filtro representa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum StatKind {
    /// Modificador do item.
    #[default]
    Stat,
    /// Propriedade da base (defesa, dano por segundo).
    Prop,
    /// Propriedade do waystone.
    Map,
}

/// O tipo do modificador, para a janela separar a lista em grupos (decisão do mantenedor, 03/12/2026). A ordem é a
/// dos grupos na janela, a mesma em que o jogo mostra o item.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModGroup {
    /// Vale para o item inteiro: pseudo-mods, propriedades da base e do waystone, a runa simulada no editor. Fica em
    /// cima, fora dos grupos.
    #[default]
    Item,
    Enchant,
    /// Runa, núcleo de alma ou ídolo encaixado (o grupo `rune` do site, "Aprimoramento").
    Augment,
    Implicit,
    Prefix,
    Suffix,
    /// Modificador de item único: não é prefixo nem sufixo.
    Unique,
    /// Explícito sem lado conhecido (texto básico, sem o cabeçalho do Ctrl+Alt+C).
    Explicit,
    /// Modificador de relíquia.
    Sanctum,
    /// Habilidade que o item concede.
    Skill,
}

/// Quantos prefixos e sufixos o item tem e quantos cabem nele, pela raridade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AffixCount {
    pub prefixes: usize,
    pub suffixes: usize,
    /// 3 no raro, 1 no mágico, 0 no resto.
    pub max: usize,
}

impl AffixCount {
    /// O texto do item disse de que lado é cada modificador (o cabeçalho do Ctrl+Alt+C), e a raridade tem prefixo e
    /// sufixo. Sem isso (texto básico, item não identificado, normal, único) a contagem não quer dizer nada.
    pub const fn known(self) -> bool {
        self.max > 0 && self.prefixes + self.suffixes > 0
    }
}

/// Um filtro da busca, do jeito que a janela de preço mostra.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StatFilter {
    pub key: String,
    pub kind: StatKind,
    /// O tipo do modificador (prefixo, sufixo, implícito…), para a janela agrupar.
    pub group: ModGroup,
    /// A posição do modificador em [`ParsedItem::mods`]: as linhas de um modificador híbrido têm a mesma.
    pub source: Option<usize>,
    /// Id do site para modificadores; vazio nas propriedades.
    pub trade_id: String,
    /// Propriedades: chave do filtro do site (`ar`, `ev`, `es`, `pdps`, `map_iir`…).
    pub prop_key: Option<String>,
    /// Grupo do site (`explicit`, `implicit`, `pseudo`, `property`…).
    pub tag: String,
    /// Texto mostrado, com os números do item.
    pub text: String,
    pub value: Option<f64>,
    pub tier: Option<u32>,
    /// 0 a 1: quão alta é a rolagem na faixa do tier.
    pub roll: Option<f64>,
    pub enabled: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// Valor original da propriedade, antes de simular outra qualidade.
    pub orig: Option<f64>,
    /// Opção escolhida (anoint `Allocates X`): número ou texto, como o site manda.
    pub option: Option<Value>,
    /// Posto pelo editor de runas (nome da runa).
    pub editor: Option<String>,
    /// Escondido por padrão (somado num pseudo, ou sem utilidade para o preço).
    pub hidden: bool,
    /// O item diz o contrário do site (`15% reduced X`, e o site só tem `#% increased X`). A janela mostra o valor e
    /// a faixa como o item escreve; a busca manda tudo com o sinal trocado (`max: -14` no lugar de `min: 14`).
    pub negated: bool,
}

/// Filtro numérico editável.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NumFilter {
    pub enabled: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
}

/// Raridade da busca.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub enum RarityOption {
    Normal,
    Magic,
    Rare,
    /// Qualquer coisa que não seja único.
    #[default]
    NonUnique,
    Unique,
}

impl RarityOption {
    /// Como o site chama a opção.
    pub const fn option(self) -> &'static str {
        match self {
            Self::Normal => "normal",
            Self::Magic => "magic",
            Self::Rare => "rare",
            Self::NonUnique => "nonunique",
            Self::Unique => "unique",
        }
    }
}

/// A raridade que uma tela de busca no site oferece para o que não é único (pedras-guia, tábuas): qualquer, ou uma só.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SiteRarity {
    #[default]
    Any,
    Normal,
    Magic,
    Rare,
}

lenient_enum!(SiteRarity, [
    ("any", SiteRarity::Any),
    ("normal", SiteRarity::Normal),
    ("magic", SiteRarity::Magic),
    ("rare", SiteRarity::Rare),
]);

impl SiteRarity {
    pub const ALL: [Self; 4] = [Self::Any, Self::Normal, Self::Magic, Self::Rare];

    /// A opção do filtro no site. `None`: qualquer, o filtro não vai.
    pub const fn option(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Normal => Some("normal"),
            Self::Magic => Some("magic"),
            Self::Rare => Some("rare"),
        }
    }
}

/// A moeda de um preço no site de trade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PriceUnit {
    #[default]
    Exalted,
    Divine,
    Chaos,
}

lenient_enum!(PriceUnit, [("exalted", PriceUnit::Exalted), ("chaos", PriceUnit::Chaos), ("divine", PriceUnit::Divine)]);

impl PriceUnit {
    pub const ALL: [Self; 3] = [Self::Exalted, Self::Chaos, Self::Divine];

    /// O id da moeda no site (o `option` do filtro de preço). Com a moeda escolhida, o site só traz anúncio com preço
    /// nela (a lista dele tem à parte o "Exalted Orb Equivalent", que converte as outras).
    pub const fn option(self) -> &'static str {
        match self {
            Self::Exalted => "exalted",
            Self::Divine => "divine",
            Self::Chaos => "chaos",
        }
    }
}

/// Há quanto tempo o anúncio foi publicado.
pub const LISTED_OPTIONS: &[&str] = &[
    "", "1day", "3days", "1week", "2weeks", "1month", "2months",
];
/// Moedas aceitas no filtro de preço (`""` = qualquer).
pub const CURRENCY_OPTIONS: &[&str] = &["", "exalted", "chaos", "divine"];

/// Item corrompido: qualquer, só corrompido, só não corrompido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, Deserialize)]
pub enum Corrupted {
    #[default]
    Any,
    Yes,
    No,
}

/// Os filtros de item da janela.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemFilterState {
    /// Procurar pela base (tipo) em vez de só pela categoria.
    pub by_base: bool,
    pub rarity_enabled: bool,
    pub rarity: RarityOption,
    pub ilvl: NumFilter,
    pub quality: NumFilter,
    pub gem_level: NumFilter,
    pub tier: NumFilter,
    /// Soquetes de runa.
    pub sockets: NumFilter,
    /// Nível exigido (só o máximo conta).
    pub req_level: NumFilter,
    /// Quantos prefixos o anúncio pode ter. Vem desligado, com o mínimo e o máximo no número do item (o "marcar
    /// tudo" do Ctrl+Alt+D liga: [`PricePlan::select_all`]); o zero conta ("nenhum prefixo"). Só quando a contagem é
    /// conhecida ([`AffixCount::known`]).
    pub prefixes: NumFilter,
    /// O mesmo para os sufixos.
    pub suffixes: NumFilter,
    pub corrupted: Corrupted,
    pub no_mirrored: bool,
    pub no_sanctified: bool,
    pub listed: String,
    pub currency: String,
}

/// Que tipo de busca o item pede.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PriceMode {
    /// Mercado de câmbio (moedas, fragmentos).
    Bulk,
    #[default]
    Search,
    /// O site não tem categoria para esta classe de item.
    Unsupported,
}

/// O número de cada anúncio na coluna do nível.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LevelCol {
    /// O nível do item.
    #[default]
    ItemLevel,
    /// As utilizações que restam: é o que muda o preço de uma tábua.
    Uses,
    /// Nenhum: a pedra-guia já diz o tier no nome.
    Hidden,
}

/// Moeda ou fragmento do mercado de câmbio.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BulkItem {
    pub id: String,
    pub text: String,
    pub image: String,
    pub group: String,
    pub stack: u32,
}

/// Nome e base de um único.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UniqueName {
    pub name: String,
    pub r#type: String,
}

/// Tudo o que a janela de preço precisa mostrar e enviar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PricePlan {
    pub mode: PriceMode,
    pub title: String,
    pub subtitle: String,
    /// Gema: o nível entra no lugar do subtítulo (o texto sai do dicionário).
    pub subtitle_level: Option<u32>,
    pub rarity: String,
    pub category: Option<String>,
    /// Texto da categoria mostrado (`Amulet`).
    pub category_label: String,
    pub is_waystone: bool,
    /// A faixa de cima alterna entre categoria e base.
    pub can_toggle_base: bool,
    /// Texto fixo da faixa quando não alterna (único, gema, waystone).
    pub fixed_label: String,
    pub unique: Option<UniqueName>,
    /// Gema: o nome dela faz o papel de base.
    pub gem: Option<String>,
    pub base_type: Option<String>,
    pub bulk: Option<BulkItem>,
    pub filters: ItemFilterState,
    pub stats: Vec<StatFilter>,
    /// Prefixos e sufixos do item, para o título dos grupos ("3 de 3").
    pub affixes: AffixCount,
    /// Soquetes de runa: total e vazios.
    pub sockets_total: u32,
    pub sockets_empty: u32,
    pub aug_category: Option<String>,
    /// Único não identificado: nomes possíveis para escolher.
    pub candidates: Vec<String>,
    /// Qualidade simulada no editor (`None` = a do item).
    pub sim_quality: Option<f64>,
    pub item_quality: f64,
    /// Linhas do item que o site não reconheceu.
    pub unmatched: Vec<String>,
    /// Chave do dicionário com o motivo; `reason_arg` entra no lugar de `{cls}`.
    pub reason: Option<String>,
    pub reason_arg: Option<String>,
    /// O número que a lista de anúncios mostra na coluna do nível.
    pub level_col: LevelCol,
    /// O plano escolheu o que sai marcado (na tábua, os modificadores que mais pesam no preço): o
    /// [`Self::select_all`] não mexe.
    pub own_choice: bool,
}

impl PricePlan {
    /// Marca todas as linhas que a janela mostra: pseudo-mods, propriedades e modificadores. É como o atalho
    /// `priceCheck` (Ctrl+Alt+D) abre, a pedido do mantenedor (03/12/2026); o `priceLocked` fica com a escolha do
    /// [`build_plan`]. As escondidas ficam de fora: já entram somadas num pseudo-mod, ou não dizem nada do preço (os
    /// modificadores do waystone). Na tábua em que o plano escolheu ([`Self::own_choice`]) a escolha fica: com todo
    /// modificador marcado, no valor exato, a busca quase nunca acha outra igual.
    ///
    /// A quantidade de prefixos e de sufixos entra junto, com o número do item (pedido do mantenedor, 28/12/2026), só
    /// onde a janela mostra os dois chips ([`Self::counts_affixes`]): um filtro ligado que não aparece não teria como
    /// ser desligado.
    pub fn select_all(&mut self) {
        if self.own_choice {
            return;
        }
        for stat in self.stats.iter_mut().filter(|stat| !stat.hidden) {
            stat.enabled = true;
        }
        if self.counts_affixes() {
            self.filters.prefixes.enabled = true;
            self.filters.suffixes.enabled = true;
        }
    }

    /// A janela mostra os chips da quantidade de prefixos e de sufixos: o texto do item diz a contagem
    /// ([`AffixCount::known`]) e os modificadores dele entram na busca. No único, na gema e no waystone não entram.
    pub fn counts_affixes(&self) -> bool {
        self.mode == PriceMode::Search
            && self.affixes.known()
            && self.unique.is_none()
            && self.gem.is_none()
            && !self.is_waystone
    }
}

// ─────────────────────────── dados do site ───────────────────────────

/// Normaliza um texto de modificador: números viram `#`, sem `+` na frente.
pub fn normalize_stat(text: &str) -> (String, Vec<f64>) {
    static NUMERO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").expect("padrão fixo"));
    static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));

    let mut values = Vec::new();
    let mut com_cerquilha = String::with_capacity(text.len());
    let mut fim_anterior = 0;
    for achado in NUMERO.find_iter(text) {
        com_cerquilha.push_str(&text[fim_anterior..achado.start()]);
        values.push(achado.as_str().parse().unwrap_or_default());
        com_cerquilha.push('#');
        fim_anterior = achado.end();
    }
    com_cerquilha.push_str(&text[fim_anterior..]);
    let sem_mais = com_cerquilha.replace("+#", "#");
    let key = ESPACOS.replace_all(&sem_mais, " ").trim().to_lowercase();
    (key, values)
}

/// A mesma normalização sem mexer nos números (o texto do site já vem com `#`).
fn normalize_trade(text: &str) -> String {
    static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));
    let sem_mais = text.replace("+#", "#");
    ESPACOS.replace_all(&sem_mais, " ").trim().to_lowercase()
}

/// Uma entrada da lista de modificadores do site.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawStat {
    pub id: String,
    pub text: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub option: Option<RawStatOption>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawStatOption {
    pub options: Vec<RawOption>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawOption {
    pub id: Value,
    pub text: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawStatGroup {
    pub id: String,
    pub entries: Vec<RawStat>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawItemGroup {
    pub entries: Vec<RawItemEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawItemEntry {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub flags: Option<RawFlags>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawFlags {
    pub unique: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawStaticGroup {
    pub id: String,
    pub entries: Vec<RawStaticEntry>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RawStaticEntry {
    pub id: String,
    pub text: String,
    pub image: Option<String>,
}

/// Moeda, fragmento ou essência do mercado de câmbio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaticEntry {
    pub id: String,
    pub text: String,
    pub image: String,
    /// Grupo do trade, que é também o tipo do poe.ninja.
    pub group: String,
}

/// Um modificador com lista de opções (o `Allocates X` do anoint).
#[derive(Debug, Clone)]
struct OptionStat {
    id: String,
    kind: String,
    pre: String,
    post: String,
    options: Vec<(String, Value)>,
}

/// Um achado na lista de modificadores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatHit {
    pub id: String,
    pub text: String,
    pub kind: String,
}

/// Uma opção escolhida.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionHit {
    pub id: String,
    pub kind: String,
    pub option: Value,
}

/// Os dados do site de trade, indexados para consulta.
#[derive(Debug, Default)]
pub struct PriceData {
    /// Texto normalizado → grupo → modificadores. Mais de um quando o site repete o texto ([`wording::choose`] escolhe).
    stat_by_key: HashMap<String, HashMap<String, Vec<StatHit>>>,
    /// Os textos do site com qualificador no fim (` (Local)`, ` (Charm)`, ` (Jewel)`…), pelo texto sem ele: o item
    /// nunca escreve o qualificador. Texto sem qualificador → grupo → modificadores.
    qualified: HashMap<String, HashMap<String, Vec<StatHit>>>,
    /// Os textos do site "dobrados" ([`fold`]): plural, `an additional`, `added`. Só vale quando acha um id só.
    folded: HashMap<String, HashMap<String, Vec<StatHit>>>,
    static_by_text: HashMap<String, StaticEntry>,
    static_by_id: HashMap<String, StaticEntry>,
    option_stats: Vec<OptionStat>,
    unique_by_base: HashMap<String, Vec<String>>,
}

// O `()` vazio é como o jogo copia o anoint de algumas joias (`Allocates Incendiary() — Unscalable Value`).
static OPCAO_NO_FIM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*\((?:(?:passive|notable)[^)]*)?\)\s*$").expect("padrão fixo")
});

// ─────────────────────────── achar o modificador do site ───────────────────────────
//
// O texto que o jogo copia nem sempre é o texto da lista do site. As diferenças que existem (medidas em 02/12/2026
// com a lista do site e com todos os prefixos e sufixos do PoE2DB):
//
// - o site separa a versão `(Local)` (a do próprio item: defesa de armadura, velocidade de ataque de arma) da global,
//   e o item nunca escreve o `(Local)`; o mesmo com `(Charm)`, `(Flask)`, `(Jewel)`, `(Gold Piles)`;
// - o jogo escreve `15% reduced X` e o site só tem `#% increased X` (com valor negativo), ou o contrário;
// - o site deixa alguns números no texto (`retain 40% of Glory`, `within 2m`, `for 60 seconds`);
// - plural e singular (`0.1 metres` × `# metre`), `an additional` × `2 additional`, `additional` × `added`;
// - número com melhoria (`+4(3)`), e frase do site com quebra de linha, que o item copia em duas linhas.
//
// Da revisão de todos os ids (01/01/2027) vieram mais duas, no módulo [`wording`]: o mesmo texto com mais de um id, e a
// frase que o jogo escreve de outro jeito (`slower` × `faster`, `Always` × `#% chance to`).

/// Qualificador no fim do texto do site, já normalizado: ` (local)`.
static QUALIFICADOR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r" \([a-z ]+\)$").expect("padrão fixo"));
/// Número com o valor antes da melhoria entre parênteses: `+4(3)`.
static NUMERO_MELHORADO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d)\(\d+(?:\.\d+)?\)").expect("padrão fixo"));
static NUMERO_DA_LINHA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").expect("padrão fixo"));
static SENTIDO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(reduced|increased)\b").expect("padrão fixo"));
static UM_ADICIONAL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\ban additional\b").expect("padrão fixo"));
static ESPACOS_DA_LINHA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));
/// Até quantos números da linha entram na procura dos números fixos do site (2^n tentativas).
const MAX_NUMEROS_FIXOS: usize = 6;

/// Guarda o achado no grupo, sem repetir o id.
fn push_unique(grupos: &mut HashMap<String, Vec<StatHit>>, grupo: &str, achado: &StatHit) {
    let lista = grupos.entry(grupo.to_string()).or_default();
    if !lista.iter().any(|outro| outro.id == achado.id) {
        lista.push(achado.clone());
    }
}

/// O texto normalizado "dobrado", igual dos dois lados: `an additional` vira `# additional`, `added` vira
/// `additional`, e cada palavra perde o `s` do fim (`metres` → `metre`, `slots` → `slot`).
fn fold(key: &str) -> String {
    let um = UM_ADICIONAL.replace_all(key, "# additional");
    um.split(' ')
        .map(|palavra| if palavra == "added" { "additional" } else { palavra })
        .map(|palavra| palavra.strip_suffix('s').filter(|resto| resto.len() >= 3).unwrap_or(palavra))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Onde o item fica no corpo, para escolher a versão do modificador que o site guarda para ele.
pub fn preferred_qualifiers(item_class: &str, key: &str) -> &'static [&'static str] {
    let categoria = CLASS_TO_CATEGORY
        .iter()
        .find(|(classe, _)| *classe == item_class)
        .map_or("", |(_, categoria)| *categoria);
    let defesa = ["armour", "evasion", "energy shield", "block chance"]
        .iter()
        .any(|palavra| key.contains(palavra));
    match categoria {
        // Na aljava a velocidade de ataque é global, e ela não tem defesa.
        "armour.quiver" => &[],
        // Na armadura, só a defesa e o bloqueio são do item: precisão e velocidade de ataque de luva são globais.
        c if c.starts_with("armour.") && defesa => &["local"],
        c if c.starts_with("weapon.") => &["local"],
        "flask.charm" => &["charm"],
        "flask.life" | "flask.mana" => &["flask"],
        "jewel" => &["jewel"],
        "map.tablet" | "map.waystone" => &["gold piles"],
        _ => &[],
    }
}

/// Uma tentativa de texto para a linha: a chave, os números que viram filtro e se o sentido foi trocado.
struct Attempt {
    key: String,
    values: Vec<f64>,
    negated: bool,
}

/// As tentativas, da mais fiel para a menos: o texto como veio, com o sentido trocado, e depois deixando alguns
/// números como estão (os que o site escreve no texto), dos que deixam menos números para os que deixam mais.
fn attempts(text: &str) -> Vec<Attempt> {
    let limpo = NUMERO_MELHORADO.replace_all(text, "$1");
    // `Allocates Incendiary()`: o `()` vazio que o jogo copia na Megalomaniac.
    let limpo = limpo.trim_end().strip_suffix("()").unwrap_or(&limpo).to_string();
    let mut textos = vec![(limpo.clone(), false)];
    let sentidos: Vec<_> = SENTIDO.find_iter(&limpo).collect();
    if let [palavra] = sentidos[..] {
        let outra = if palavra.as_str() == "reduced" { "increased" } else { "reduced" };
        textos.push((format!("{}{outra}{}", &limpo[..palavra.start()], &limpo[palavra.end()..]), true));
    }

    let mut out = Vec::new();
    // Primeiro todos os números viram `#` (o normal), nos dois sentidos; depois os números fixos.
    for fixos in 0..=MAX_NUMEROS_FIXOS {
        for (texto, negated) in &textos {
            let numeros: Vec<_> = NUMERO_DA_LINHA.find_iter(texto).collect();
            if fixos > numeros.len().min(MAX_NUMEROS_FIXOS) {
                continue;
            }
            for mascara in 0u32..(1 << numeros.len().min(MAX_NUMEROS_FIXOS)) {
                if mascara.count_ones() as usize != fixos {
                    continue;
                }
                let mut chave = String::with_capacity(texto.len());
                let mut values = Vec::new();
                let mut fim = 0;
                for (posicao, numero) in numeros.iter().enumerate() {
                    chave.push_str(&texto[fim..numero.start()]);
                    if posicao < MAX_NUMEROS_FIXOS && mascara & (1 << posicao) != 0 {
                        chave.push_str(numero.as_str());
                    } else {
                        values.push(numero.as_str().parse().unwrap_or_default());
                        chave.push('#');
                    }
                    fim = numero.end();
                }
                chave.push_str(&texto[fim..]);
                let chave = chave.replace("+#", "#");
                let key = ESPACOS_DA_LINHA.replace_all(&chave, " ").trim().to_lowercase();
                out.push(Attempt { key, values, negated: *negated });
            }
        }
    }
    out
}

/// O modificador do site achado para uma linha do item.
#[derive(Debug, Clone, PartialEq)]
pub struct LineMatch {
    pub hit: StatHit,
    /// Os números do item que viram filtro (sem os que o site escreve no texto).
    pub values: Vec<f64>,
    /// O item diz `reduced` e o site `increased` (ou o contrário).
    pub negated: bool,
    /// O valor não está escrito na linha: é o que a frase quer dizer (`Always Poison on Hit` = 100).
    pub implied: bool,
}

impl PriceData {
    /// Monta os índices a partir das três listas do site.
    pub fn new(
        stats: &[RawStatGroup],
        items: &[RawItemGroup],
        statics: &[RawStaticGroup],
    ) -> Self {
        let mut dados = Self::default();
        for grupo in stats {
            for entrada in &grupo.entries {
                let chave = normalize_trade(&entrada.text);
                let achado = StatHit {
                    id: entrada.id.clone(),
                    text: entrada.text.clone(),
                    kind: grupo.id.clone(),
                };
                if let Some((sem, _)) = QUALIFICADOR.captures(&chave).and_then(|c| c.get(0)).map(|m| chave.split_at(m.start())) {
                    push_unique(dados.qualified.entry(sem.to_string()).or_default(), &grupo.id, &achado);
                }
                push_unique(dados.folded.entry(fold(&chave)).or_default(), &grupo.id, &achado);
                push_unique(dados.stat_by_key.entry(chave).or_default(), &grupo.id, &achado);
                let Some(opcoes) = &entrada.option else {
                    continue;
                };
                if opcoes.options.is_empty() || !entrada.text.contains('#') {
                    continue;
                }
                let (antes, depois) = entrada
                    .text
                    .split_once('#')
                    .unwrap_or((entrada.text.as_str(), ""));
                dados.option_stats.push(OptionStat {
                    id: entrada.id.clone(),
                    kind: grupo.id.clone(),
                    pre: antes.to_lowercase(),
                    post: depois.to_lowercase(),
                    options: opcoes
                        .options
                        .iter()
                        .map(|opcao| {
                            (opcao.text.to_lowercase().trim().to_string(), opcao.id.clone())
                        })
                        .collect(),
                });
            }
        }
        for grupo in items {
            for entrada in &grupo.entries {
                let (Some(nome), Some(base)) = (&entrada.name, &entrada.kind) else {
                    continue;
                };
                if !entrada.flags.as_ref().is_some_and(|f| f.unique) {
                    continue;
                }
                let lista = dados.unique_by_base.entry(base.to_lowercase()).or_default();
                if !lista.contains(nome) {
                    lista.push(nome.clone());
                }
            }
        }
        for grupo in statics {
            for entrada in &grupo.entries {
                let entry = StaticEntry {
                    id: entrada.id.clone(),
                    text: entrada.text.clone(),
                    image: entrada
                        .image
                        .as_deref()
                        .filter(|caminho| !caminho.is_empty())
                        .map(|caminho| format!("https://web.poecdn.com{caminho}"))
                        .unwrap_or_default(),
                    group: grupo.id.clone(),
                };
                dados
                    .static_by_text
                    .insert(entrada.text.to_lowercase(), entry.clone());
                dados.static_by_id.insert(entrada.id.clone(), entry);
            }
        }
        dados
    }

    /// Id do site para um texto normalizado, preferindo os grupos na ordem dada.
    pub fn stat_id(&self, key: &str, kinds: &[&str]) -> Option<&StatHit> {
        let por_grupo = self.stat_by_key.get(key)?;
        kinds.iter().find_map(|grupo| por_grupo.get(*grupo)?.first())
    }

    /// O modificador do grupo com este texto; entre dois com o mesmo texto, o do item ([`wording::choose`]).
    fn exact(&self, key: &str, group: &str, place: &Place) -> Option<StatHit> {
        wording::choose(self.stat_by_key.get(key)?.get(group)?, key, group, place).cloned()
    }

    /// O modificador do grupo num índice que junta textos diferentes na mesma chave: só vale quando todos são o mesmo
    /// texto. Com textos diferentes não dá para saber qual é o do item, e nenhum serve.
    fn only_text(
        indice: &HashMap<String, HashMap<String, Vec<StatHit>>>,
        key: &str,
        group: &str,
        place: &Place,
    ) -> Option<StatHit> {
        let lista = indice.get(key)?.get(group)?;
        let texto = normalize_trade(&lista.first()?.text);
        if !lista.iter().all(|hit| normalize_trade(&hit.text) == texto) {
            return None;
        }
        wording::choose(lista, &texto, group, place).cloned()
    }

    /// Acha o modificador do site para uma linha do item (o texto como o jogo copia, em inglês).
    ///
    /// `kinds` são os grupos do site, na ordem de preferência; `place`, o item, que decide o qualificador
    /// ([`preferred_qualifiers`] — o `(Local)` da armadura e da arma, por exemplo) e, no texto que o site repete, o id.
    /// Um grupo só passa a vez ao seguinte depois de todas as tentativas: a linha profanada que o site guarda como `…
    /// (Jewel)` é do grupo dos profanados, e não a do mesmo texto nos explícitos.
    pub fn match_line(&self, text: &str, kinds: &[&str], place: Place) -> Option<LineMatch> {
        let tentativas = attempts(text);
        kinds.iter().find_map(|grupo| self.match_in(&tentativas, grupo, &place))
    }

    /// A procura num grupo do site, da tentativa mais fiel para a menos: o texto exato; o sentido trocado (`reduced` ↔
    /// `increased`); os números que o site escreve no texto; qualquer qualificador, se der um texto só; o texto
    /// "dobrado" ([`fold`]), se der um texto só; e a outra frase do jogo para o mesmo modificador ([`wording::of_game`]).
    fn match_in(&self, tentativas: &[Attempt], group: &str, place: &Place) -> Option<LineMatch> {
        let achou = |tentativa: &Attempt, hit: StatHit| LineMatch {
            hit,
            values: tentativa.values.clone(),
            negated: tentativa.negated,
            implied: false,
        };
        for tentativa in tentativas {
            if let Some(hit) = wording::instead(&tentativa.key, group, place).and_then(|key| self.exact(key, group, place)) {
                return Some(achou(tentativa, hit));
            }
            for qualificador in place.qualifiers(&tentativa.key) {
                if let Some(hit) = self.exact(&format!("{} ({qualificador})", tentativa.key), group, place) {
                    return Some(achou(tentativa, hit));
                }
            }
            if let Some(hit) = self.exact(&tentativa.key, group, place) {
                return Some(achou(tentativa, hit));
            }
        }
        for tentativa in tentativas {
            if let Some(hit) = Self::only_text(&self.qualified, &tentativa.key, group, place) {
                return Some(achou(tentativa, hit));
            }
        }
        for tentativa in tentativas {
            if let Some(hit) = Self::only_text(&self.folded, &fold(&tentativa.key), group, place) {
                return Some(achou(tentativa, hit));
            }
        }
        tentativas.iter().find_map(|tentativa| {
            let mut frases = wording::of_game(&tentativa.key).iter().cloned().chain(wording::with_name(&tentativa.key));
            frases.find_map(|frase| Some(frase.to_match(self.exact(&frase.site, group, place)?, tentativa)))
        })
    }

    /// Modificador com opção (`Allocates Nome`): devolve o id e a opção escolhida.
    pub fn option_stat(&self, line: &str, kinds: &[&str]) -> Option<OptionHit> {
        let texto = line.to_lowercase();
        let texto = OPCAO_NO_FIM.replace(&texto, "");
        let texto = texto.trim();
        for stat in &self.option_stats {
            if !kinds.contains(&stat.kind.as_str())
                || !texto.starts_with(&stat.pre)
                || !texto.ends_with(&stat.post)
            {
                continue;
            }
            let meio = texto[stat.pre.len()..texto.len() - stat.post.len()].trim();
            let achado = stat
                .options
                .iter()
                .find(|(nome, _)| nome == meio)
                .or_else(|| stat.options.iter().find(|(nome, _)| nome == texto));
            if let Some((_, opcao)) = achado {
                return Some(OptionHit {
                    id: stat.id.clone(),
                    kind: stat.kind.clone(),
                    option: opcao.clone(),
                });
            }
        }
        None
    }

    /// Únicos possíveis para uma base (resolve item não identificado).
    pub fn uniques_of(&self, base: &str) -> Vec<String> {
        self.unique_by_base
            .get(&base.to_lowercase())
            .cloned()
            .unwrap_or_default()
    }

    /// Moeda pelo texto ou pelo id.
    pub fn currency(&self, text_or_id: &str) -> Option<&StaticEntry> {
        self.static_by_text
            .get(&text_or_id.to_lowercase())
            .or_else(|| self.static_by_id.get(text_or_id))
    }
}

// ─────────────────────────── runas, núcleos e ídolos ───────────────────────────

/// O que a runa, o núcleo d'alma ou o ídolo dá em cada tipo de equipamento.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Augment {
    pub name: String,
    pub kind: String,
    pub tier: String,
    pub icon: String,
    pub effects: Vec<AugmentEffect>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct AugmentEffect {
    /// Tipos de equipamento onde o efeito vale.
    pub cats: Vec<String>,
    pub text: String,
    pub values: Vec<f64>,
    pub id: String,
}

const AUGMENTS: &str = include_str!("../../../../assets/data/augments.json");

/// A lista de runas, núcleos d'alma e ídolos. Lista vazia se o arquivo estiver quebrado, como no app
/// atual — o editor de runas fica sem opções em vez de derrubar a tela.
pub fn augments() -> Vec<Augment> {
    serde_json::from_str(AUGMENTS).unwrap_or_default()
}

// ─────────────────────────── montagem do plano ───────────────────────────

use crate::item::{ItemMod, ModKind, ModOrigin, ModPart, ParsedItem};

/// A linha do modificador remontada em texto.
fn line_text(parts: &[ModPart]) -> String {
    parts.iter().map(ModPart::display).collect()
}

/// O grupo da janela: pelo cabeçalho do Ctrl+Alt+C (`{ Prefix Modifier … }`), e pelo grupo do site onde o
/// cabeçalho não diz (texto básico, profanado sem lado, relíquia, habilidade concedida).
fn group_of(modificador: &ItemMod, site: &str) -> ModGroup {
    match site {
        "sanctum" => return ModGroup::Sanctum,
        "skill" => return ModGroup::Skill,
        _ => {}
    }
    match modificador.kind {
        ModKind::Prefix => ModGroup::Prefix,
        ModKind::Suffix => ModGroup::Suffix,
        ModKind::Implicit => ModGroup::Implicit,
        ModKind::Unique => ModGroup::Unique,
        ModKind::Rune => ModGroup::Augment,
        ModKind::Enchant => ModGroup::Enchant,
        ModKind::Desecrated | ModKind::Explicit => match site {
            "implicit" => ModGroup::Implicit,
            "enchant" => ModGroup::Enchant,
            "rune" => ModGroup::Augment,
            _ => ModGroup::Explicit,
        },
    }
}

/// Em que grupos do site procurar o modificador, na ordem de preferência.
fn types_for(modificador: &ItemMod, item_class: &str) -> Vec<&'static str> {
    let mut tipos = match (modificador.origin, modificador.kind) {
        (Some(ModOrigin::Fractured), _) => vec!["fractured", "explicit"],
        (Some(ModOrigin::Crafted), _) => vec!["crafted", "explicit"],
        (Some(ModOrigin::Desecrated), _) | (_, ModKind::Desecrated) => {
            vec!["desecrated", "explicit"]
        }
        (_, ModKind::Implicit) => vec!["implicit", "explicit"],
        (_, ModKind::Rune) => vec!["rune", "implicit"],
        // O `{ Enhancement }` da Megalomaniac (`Allocates Incendiary`) o site guarda como explícito.
        (_, ModKind::Enchant) => vec!["enchant", "explicit"],
        _ => vec!["explicit", "fractured", "crafted", "desecrated"],
    };
    // Os modificadores da relíquia ficam num grupo próprio do site.
    if item_class == "Relics" {
        tipos.insert(0, "sanctum");
    }
    tipos
}

/// De quantas linhas do item é a maior frase do site com quebra de linha (as `Wind Skills which can be boosted…`).
const MAX_JOINED_LINES: usize = 4;

/// O valor que vai para o filtro. `Adds # to #` usa a média dos dois, como o Exiled Exchange 2.
fn value_of(values: &[f64]) -> Option<f64> {
    match values {
        [] => None,
        [primeiro, segundo, ..] => Some((primeiro + segundo) / 2.0),
        [unico] => Some(*unico),
    }
}

/// Faixa do tier da linha (média quando há dois valores).
fn bounds(parts: &[ModPart]) -> Option<(f64, f64)> {
    let com_faixa: Vec<&ModPart> = parts
        .iter()
        .filter(|pedaco| pedaco.value.is_some() && pedaco.min.is_some() && pedaco.max.is_some())
        .collect();
    if com_faixa.is_empty() {
        return None;
    }
    let quantos = com_faixa.len().min(2) as f64;
    let media = |pegar: fn(&ModPart) -> f64| -> f64 {
        com_faixa.iter().take(2).map(|p| pegar(p)).sum::<f64>() / quantos
    };
    Some((
        media(|p| p.min.unwrap_or_default()),
        media(|p| p.max.unwrap_or_default()),
    ))
}

/// Valor mínimo da busca, como no Exiled Exchange 2.
///
/// Com faixa de tier, desce uma fração **da faixa**; sem faixa, uma porcentagem do valor. Sempre
/// arredonda para baixo, e nunca desce abaixo do mínimo do tier.
pub fn with_range(valor: f64, percent: f64, faixa: Option<(f64, f64)>) -> (f64, Option<f64>) {
    let fracao = percent / 100.0;
    if let Some((baixo, alto)) = faixa {
        if alto > baixo && valor > 0.0 {
            let desceu = (valor - (alto - baixo) * fracao).floor();
            return (baixo.floor().max(desceu), None);
        }
    }
    if valor >= 0.0 {
        ((valor * (1.0 - fracao)).floor(), None)
    } else {
        // Mod negativo: a folga vai para o outro lado.
        ((valor * (1.0 + fracao)).floor(), None)
    }
}

/// Pseudo-mods: resistências e vida somadas num filtro só, já marcado. Os mods somados ficam
/// escondidos.
fn pseudo_filters(stats: &mut [StatFilter], range: f64) -> Vec<StatFilter> {
    let (mut ele, mut chaos, mut life) = (0.0, 0.0, 0.0);
    let (mut ele_src, mut chaos_src, mut life_src) = (Vec::new(), Vec::new(), Vec::new());

    for (posicao, stat) in stats.iter().enumerate() {
        if stat.kind != StatKind::Stat || stat.value.is_none() || stat.tag == "rune" {
            continue;
        }
        let valor = stat.value.unwrap_or_default();
        if let Some((_, peso_ele, peso_chaos)) =
            RES.iter().find(|(chave, _, _)| *chave == stat.key)
        {
            if *peso_ele > 0.0 {
                ele += valor * peso_ele;
                ele_src.push(posicao);
            }
            if *peso_chaos > 0.0 {
                chaos += valor * peso_chaos;
                chaos_src.push(posicao);
            }
        } else if stat.key == "# to maximum life" {
            life += valor;
            life_src.push(posicao);
        }
    }

    let mut out = Vec::new();
    let mut juntar = |id: &str, texto: String, valor: f64, fontes: &[usize], stats: &mut [StatFilter]| {
        let (min, max) = with_range(valor, range, None);
        out.push(StatFilter {
            key: id.to_string(),
            kind: StatKind::Stat,
            trade_id: id.to_string(),
            tag: "pseudo".to_string(),
            text: texto,
            value: Some(valor),
            enabled: true,
            min: Some(min),
            max,
            ..StatFilter::default()
        });
        for posicao in fontes {
            stats[*posicao].hidden = true;
        }
    };

    if ele > 0.0 {
        juntar(
            PSEUDO_ELE,
            format!("+{}% total Elemental Resistance", number_text(ele)),
            ele,
            &ele_src,
            stats,
        );
    }
    if chaos > 0.0 {
        juntar(
            PSEUDO_CHAOS,
            format!("+{}% total to Chaos Resistance", number_text(chaos)),
            chaos,
            &chaos_src,
            stats,
        );
    }
    if life > 0.0 {
        juntar(
            PSEUDO_LIFE,
            format!("+{} total maximum Life", number_text(life)),
            life,
            &life_src,
            stats,
        );
    }
    out
}

/// Número como o JavaScript escreve: sem `.0` quando é inteiro.
/// O número como texto: inteiro sem casas. Para o editor de runas do `price::check`.
pub fn number_text_pub(valor: f64) -> String {
    number_text(valor)
}

fn number_text(valor: f64) -> String {
    if valor.fract() == 0.0 && valor.is_finite() {
        format!("{}", valor as i64)
    } else {
        format!("{valor}")
    }
}

/// Número para o JSON: inteiro quando é inteiro, para o corpo sair igual ao do app em Electron.
fn number(valor: f64) -> Value {
    if valor.fract() == 0.0 && valor.abs() < 9e15 {
        Value::from(valor as i64)
    } else {
        Value::from(valor)
    }
}

static PRIMEIRO_NUMERO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"-?\d+(?:[.,]\d+)?").expect("padrão fixo"));

/// Primeiro número do texto, aceitando vírgula decimal.
fn num(text: Option<&str>) -> Option<f64> {
    let achado = PRIMEIRO_NUMERO.find(text?)?;
    achado.as_str().replace(',', ".").parse().ok()
}

static FAIXA_DE_DANO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d+(?:\.\d+)?)\s*[-–]\s*(\d+(?:\.\d+)?)").expect("padrão fixo")
});

/// `10-20` → média. Soma todas as faixas da linha.
fn avg_range(text: &str) -> f64 {
    FAIXA_DE_DANO
        .captures_iter(text)
        .map(|achado| {
            let baixo: f64 = achado[1].parse().unwrap_or_default();
            let alto: f64 = achado[2].parse().unwrap_or_default();
            (baixo + alto) / 2.0
        })
        .sum()
}

static PROP_ARMOUR: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Armour$").expect("padrão fixo"));
static PROP_EVASION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Evasion( Rating)?$").expect("padrão fixo"));
static PROP_ES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Energy Shield$").expect("padrão fixo"));
static PROP_APS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Attacks per Second$").expect("padrão fixo"));
static PROP_PHYS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Physical Damage$").expect("padrão fixo"));
static PROP_ELE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Elemental Damage$").expect("padrão fixo"));

/// Propriedade do item pelo padrão do rótulo.
fn prop_by<'i>(item: &'i ParsedItem, padrao: &Regex) -> Option<&'i str> {
    item.properties
        .iter()
        .find(|propriedade| padrao.is_match(&propriedade.label))
        .map(|propriedade| propriedade.value.as_str())
}

/// Propriedades da base: defesa (armaduras) e dano por segundo (armas).
fn property_filters(item: &ParsedItem, range: f64) -> Vec<StatFilter> {
    let mut out = Vec::new();
    let montar = |prop_key: &str, texto: String, valor: f64, enabled: bool| {
        let (min, max) = with_range(valor, range, None);
        StatFilter {
            key: format!("prop:{prop_key}"),
            kind: StatKind::Prop,
            prop_key: Some(prop_key.to_string()),
            tag: "property".to_string(),
            text: texto,
            value: Some(valor),
            orig: Some(valor),
            enabled,
            min: Some(min),
            max,
            ..StatFilter::default()
        }
    };

    let ar = num(prop_by(item, &PROP_ARMOUR));
    let ev = num(prop_by(item, &PROP_EVASION));
    let es = num(prop_by(item, &PROP_ES));
    let defesas: Vec<f64> = [ar, ev, es]
        .into_iter()
        .flatten()
        .filter(|valor| *valor > 0.0)
        .collect();
    if !defesas.is_empty() {
        // Defesa pura (só uma): já vem marcada. Híbrida: o jogador escolhe.
        let unica = defesas.len() == 1;
        if let Some(ar) = ar.filter(|v| *v != 0.0) {
            out.push(montar("ar", format!("Armour: {}", number_text(ar)), ar, unica));
        }
        if let Some(ev) = ev.filter(|v| *v != 0.0) {
            out.push(montar("ev", format!("Evasion: {}", number_text(ev)), ev, unica));
        }
        if let Some(es) = es.filter(|v| *v != 0.0) {
            out.push(montar(
                "es",
                format!("Energy Shield: {}", number_text(es)),
                es,
                unica,
            ));
        }
    }

    if let Some(aps) = num(prop_by(item, &PROP_APS)).filter(|v| *v != 0.0) {
        let phys = avg_range(prop_by(item, &PROP_PHYS).unwrap_or_default());
        let mut ele = avg_range(prop_by(item, &PROP_ELE).unwrap_or_default());
        if ele == 0.0 {
            // Sem a linha somada, soma as três.
            for elemento in ["Fire", "Cold", "Lightning"] {
                let padrao =
                    Regex::new(&format!("^{elemento} Damage$")).expect("rótulo conhecido");
                ele += avg_range(prop_by(item, &padrao).unwrap_or_default());
            }
        }
        let pdps = phys * aps;
        let edps = ele * aps;
        let dps = pdps + edps;
        if dps > 0.0 {
            if edps > 0.0 {
                out.push(montar(
                    "edps",
                    format!("Elemental DPS: {edps:.1}"),
                    edps,
                    edps / dps >= 0.15,
                ));
            }
            if pdps > 0.0 {
                out.push(montar(
                    "pdps",
                    format!("Physical DPS: {pdps:.1}"),
                    pdps,
                    pdps / dps >= 0.67,
                ));
            }
        }
    }
    out
}

/// Propriedades do waystone → filtros do site.
struct MapProp {
    label: &'static str,
    key: &'static str,
    text: &'static str,
    on: bool,
}

const MAP_PROPS: &[MapProp] = &[
    MapProp { label: r"^Item Rarity$", key: "map_iir", text: "Item Rarity", on: true },
    MapProp { label: r"^(Monster )?Pack Size$", key: "map_packsize", text: "Pack Size", on: false },
    MapProp { label: r"^Monster Rarity$", key: "map_rare_monsters", text: "Monster Rarity", on: true },
    MapProp { label: r"^Monster Effectiveness$", key: "map_magic_monsters", text: "Monster Effectiveness", on: false },
    MapProp { label: r"^Waystone Drop Chance$", key: "map_bonus", text: "Waystone Drop Chance", on: false },
    MapProp { label: r"^Revives Available$", key: "map_revives", text: "Revives Available", on: false },
];

fn map_filters(item: &ParsedItem, range: f64) -> Vec<StatFilter> {
    let mut out = Vec::new();
    for prop in MAP_PROPS {
        let padrao = Regex::new(prop.label).expect("padrão fixo");
        let Some(propriedade) = item
            .properties
            .iter()
            .find(|candidata| padrao.is_match(&candidata.label))
        else {
            continue;
        };
        let Some(valor) = num(Some(&propriedade.value)).filter(|v| *v > 0.0) else {
            continue;
        };
        let (min, max) = with_range(valor, range, None);
        out.push(StatFilter {
            key: format!("map:{}", prop.key),
            kind: StatKind::Map,
            prop_key: Some(prop.key.to_string()),
            tag: "property".to_string(),
            text: format!(
                "{}: {}",
                prop.text,
                propriedade.value.strip_prefix('+').unwrap_or(&propriedade.value)
            ),
            value: Some(valor),
            enabled: prop.on,
            min: Some(min),
            max,
            ..StatFilter::default()
        });
    }
    out
}

static AUMENTO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(\d+)% increased (.+)$").expect("padrão fixo")
});

/// Soma dos `#% increased X` do item que valem para a defesa ou dano dado.
fn increased_for(item: &ParsedItem, kind: &str) -> f64 {
    let nomes: &[&str] = match kind {
        "ar" => &["armour", "armour and evasion", "armour and energy shield"],
        "ev" => &[
            "evasion rating",
            "evasion",
            "armour and evasion",
            "evasion and energy shield",
        ],
        "es" => &[
            "energy shield",
            "armour and energy shield",
            "evasion and energy shield",
        ],
        "pdps" => &["physical damage"],
        _ => &[],
    };
    let mut soma = 0.0;
    for modificador in &item.mods {
        for parts in &modificador.lines {
            let texto = line_text(parts);
            let texto = texto.strip_prefix('+').unwrap_or(&texto).trim();
            let Some(achado) = AUMENTO.captures(texto) else {
                continue;
            };
            if nomes.contains(&achado[2].to_lowercase().trim()) {
                soma += achado[1].parse::<f64>().unwrap_or_default();
            }
        }
    }
    soma
}

/// Editor de qualidade: recalcula defesa e dano físico por segundo para outra qualidade.
///
/// A base é `total / (1 + (qualidade + % aumentado))`; o novo valor é
/// `base * (1 + (nova + % aumentado))`.
pub fn apply_quality(
    plan: &PricePlan,
    item: &ParsedItem,
    quality: Option<f64>,
    range: f64,
) -> PricePlan {
    let antiga = item.quality.map_or(0.0, f64::from);
    let nova = quality.unwrap_or(antiga);
    let mut saida = plan.clone();
    for stat in &mut saida.stats {
        let Some(prop_key) = stat.prop_key.clone() else {
            continue;
        };
        if stat.kind != StatKind::Prop
            || stat.orig.is_none()
            || !["ar", "ev", "es", "pdps"].contains(&prop_key.as_str())
        {
            continue;
        }
        let aumento = increased_for(item, &prop_key);
        let original = stat.orig.unwrap_or_default();
        let valor = original * ((100.0 + nova + aumento) / (100.0 + antiga + aumento));
        let (min, max) = with_range(valor, range, None);
        let rotulo = stat.text.split(':').next().unwrap_or_default().to_string();
        let mostrado = if prop_key == "pdps" {
            format!("{valor:.1}")
        } else {
            number_text(valor.round())
        };
        stat.value = Some(valor);
        stat.text = format!("{rotulo}: {mostrado}");
        stat.min = Some(min);
        stat.max = max;
    }
    saida.sim_quality = if quality.is_none() || nova == antiga {
        None
    } else {
        Some(nova)
    };
    saida
}

static STACK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)").expect("padrão fixo"));
static EMPILHAVEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)Currency|Fragments|Omens|Essences|Runes|Soul Cores|Uncut|Idols|Abyss|Delirium|Breach|Ritual|Expedition|Verisium|Vaal")
        .expect("padrão fixo")
});
static CLASSE_DE_GEMA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Gems$").expect("padrão fixo"));
static PRIMEIRO_INTEIRO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)").expect("padrão fixo"));
/// O tier no nome da base: `Waystone (Tier 15)`.
static TIER_NO_NOME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Tier (\d+)").expect("padrão fixo"));

/// A base que o site conhece. O item Normal tem uma linha de nome só, que é a própria base, e o `parse_item` a
/// deixa no `name`: sem isto, a busca "pela base" do item Normal caía na categoria e achava qualquer base. Com
/// qualidade, o jogo põe "Superior" na frente do nome (o mesmo que o `pob.rs` tira do item que o PoB2 exporta);
/// o "Exceptional" segue o `upstream` e não foi conferido no jogo. Nenhuma base começa com essas palavras.
fn search_base(item: &ParsedItem) -> String {
    if item.base.is_empty() && item.rarity == "Normal" {
        let nome = item.name.trim();
        return nome
            .strip_prefix("Superior ")
            .or_else(|| nome.strip_prefix("Exceptional "))
            .unwrap_or(nome)
            .to_string();
    }
    item.base.clone()
}

/// Monta o plano de preço do item: o que mostrar na janela e o que enviar ao site.
pub fn build_plan(item: &ParsedItem, data: &PriceData, range: f64) -> PricePlan {
    let rarity = item.rarity.clone();
    let prop = |label: &str| {
        item.properties
            .iter()
            .find(|propriedade| propriedade.label == label)
            .map(|propriedade| propriedade.value.as_str())
    };
    let stack = prop("Stack Size")
        .and_then(|texto| STACK.captures(texto))
        .map(|achado| achado[1].to_string());
    // `Rings` → `Ring`, para o rótulo da categoria.
    let cls = item
        .item_class
        .strip_suffix('s')
        .unwrap_or(&item.item_class)
        .to_string();
    let socket_count = item
        .sockets
        .as_deref()
        .map_or(0, |texto| texto.matches('S').count()) as u32;

    /// `enabled` só vale com valor diferente de zero, como o `!!v` do app em Electron.
    fn nf(valor: Option<f64>, enabled: bool) -> NumFilter {
        NumFilter {
            enabled: enabled && valor.is_some_and(|v| v != 0.0),
            min: valor,
            max: None,
        }
    }

    let runas = item
        .mods
        .iter()
        .filter(|modificador| modificador.kind == ModKind::Rune)
        .count() as u32;

    let mut plan = PricePlan {
        mode: PriceMode::Search,
        title: if item.name.is_empty() {
            item.base.clone()
        } else {
            item.name.clone()
        },
        subtitle: if !item.name.is_empty() && !item.base.is_empty() {
            item.base.clone()
        } else {
            String::new()
        },
        subtitle_level: None,
        rarity: rarity.clone(),
        category: CLASS_TO_CATEGORY
            .iter()
            .find(|(classe, _)| *classe == item.item_class)
            .map(|(_, categoria)| (*categoria).to_string()),
        category_label: cls.clone(),
        is_waystone: false,
        can_toggle_base: false,
        fixed_label: String::new(),
        unique: None,
        gem: None,
        base_type: Some(search_base(item)).filter(|base| !base.is_empty()),
        bulk: None,
        filters: ItemFilterState {
            by_base: false,
            rarity_enabled: false,
            rarity: match rarity.as_str() {
                "Normal" => RarityOption::Normal,
                "Magic" => RarityOption::Magic,
                _ => RarityOption::NonUnique,
            },
            ilvl: nf(item.item_level.map(f64::from), false),
            quality: nf(item.quality.map(f64::from), false),
            gem_level: nf(None, false),
            tier: nf(None, false),
            sockets: nf((socket_count != 0).then(|| f64::from(socket_count)), false),
            req_level: NumFilter {
                enabled: false,
                min: None,
                max: item.level_req.map(f64::from),
            },
            prefixes: NumFilter::default(),
            suffixes: NumFilter::default(),
            corrupted: Corrupted::Any,
            no_mirrored: matches!(rarity.as_str(), "Normal" | "Magic" | "Rare"),
            no_sanctified: matches!(rarity.as_str(), "Normal" | "Magic" | "Rare"),
            listed: String::new(),
            currency: String::new(),
        },
        stats: Vec::new(),
        affixes: AffixCount {
            prefixes: item.prefixes,
            suffixes: item.suffixes,
            max: item.max_affixes,
        },
        sockets_total: socket_count,
        sockets_empty: socket_count.saturating_sub(runas),
        aug_category: aug_category_of(&item.item_class),
        candidates: Vec::new(),
        sim_quality: None,
        item_quality: item.quality.map_or(0.0, f64::from),
        unmatched: Vec::new(),
        reason: None,
        reason_arg: None,
        level_col: LevelCol::ItemLevel,
        own_choice: false,
    };
    // A quantidade de prefixos e de sufixos, para quem quiser exigi-la (pedido do mantenedor, 28/12/2026): o número
    // do item no mínimo e no máximo, desligado. Quem liga é o "marcar tudo" do Ctrl+Alt+D ([`PricePlan::select_all`]).
    if plan.affixes.known() {
        let exato = |quantos: usize| NumFilter {
            enabled: false,
            min: Some(quantos as f64),
            max: Some(quantos as f64),
        };
        plan.filters.prefixes = exato(item.prefixes);
        plan.filters.suffixes = exato(item.suffixes);
    }

    // Moeda, fragmento, essência…: vai para o mercado de câmbio.
    let moeda = (!item.name.is_empty())
        .then(|| data.currency(&item.name))
        .flatten()
        .or_else(|| {
            (!item.base.is_empty())
                .then(|| data.currency(&item.base))
                .flatten()
        });
    let empilhavel =
        stack.is_some() || rarity == "Currency" || EMPILHAVEL.is_match(&item.item_class);
    // Só a gema lapidada fica fora do câmbio. A bruta (`Uncut Skill Gems`, raridade `Currency`) também tem a classe
    // terminando em `Gems`, mas se vende no câmbio: pela busca de item, com "compra imediata", o site não devolve
    // nenhuma (conferido em 07/12/2026). O app em Electron deixava a bruta cair na busca de gema.
    let gema_lapidada = rarity == "Gem"
        || (CLASSE_DE_GEMA.is_match(&item.item_class) && !item.item_class.starts_with("Uncut"));
    if let Some(moeda) = moeda {
        if empilhavel && !gema_lapidada {
            plan.mode = PriceMode::Bulk;
            plan.title = moeda.text.clone();
            plan.subtitle = stack
                .as_deref()
                .map_or(String::new(), |quantas| format!("x{quantas}"));
            plan.bulk = Some(BulkItem {
                id: moeda.id.clone(),
                text: moeda.text.clone(),
                image: moeda.image.clone(),
                group: moeda.group.clone(),
                stack: stack
                    .as_deref()
                    .and_then(|quantas| quantas.parse().ok())
                    .filter(|quantas: &u32| *quantas != 0)
                    .unwrap_or(1),
            });
            return plan;
        }
    }

    // Gemas. A bruta que não está na lista do câmbio (lista velha no disco) ainda cai aqui e procura pelo nome.
    if rarity == "Gem" || CLASSE_DE_GEMA.is_match(&item.item_class) {
        let nivel = prop("Level")
            .and_then(|texto| STACK.captures(texto))
            .and_then(|achado| achado[1].parse::<f64>().ok())
            .filter(|nivel| *nivel != 0.0);
        plan.gem = Some(item.name.clone());
        plan.fixed_label = cls;
        plan.base_type = None;
        plan.subtitle = String::new();
        plan.subtitle_level = nivel.map(|nivel| nivel as u32);
        plan.filters.gem_level = nf(nivel, nivel.is_some_and(|nivel| nivel > 1.0));
        let qualidade = item.quality.map(f64::from);
        plan.filters.quality = nf(qualidade, qualidade.is_some_and(|q| q >= 10.0));
        plan.filters.corrupted = if item.corrupted {
            Corrupted::Yes
        } else {
            Corrupted::No
        };
        plan.filters.no_mirrored = false;
        plan.filters.no_sanctified = false;
        return plan;
    }

    let e_unico = rarity == "Unique";
    let e_waystone = plan.category.as_deref() == Some("map.waystone");
    // A tábua única não muda: o preço dela continua vindo do poe.ninja.
    let e_tablet = plan.category.as_deref() == Some(tablet::CATEGORY) && !e_unico;
    if e_tablet {
        // A mágica traz os afixos no nome, e o site só aceita a base como tipo.
        if let Some(base) = tablet::known_base(item) {
            plan.base_type = Some(base.to_string());
        }
    }
    // O waystone de hoje não tem mais a linha `Waystone Tier:`: o tier só aparece no nome da base
    // (`Waystone (Tier 15)`). O app em Electron só olha a propriedade, então num waystone atual o tier se
    // perde — e tier é o que mais mexe no preço de um waystone. A reserva pelo nome é a mesma regra
    // que o `maps::parse_map` já usa.
    let tier = prop("Waystone Tier")
        .and_then(|texto| PRIMEIRO_INTEIRO.captures(texto))
        .and_then(|achado| achado[1].parse::<f64>().ok())
        .filter(|tier| *tier != 0.0)
        .or_else(|| {
            let nome = if item.base.is_empty() {
                &item.name
            } else {
                &item.base
            };
            TIER_NO_NOME
                .captures(nome)
                .and_then(|achado| achado[1].parse::<f64>().ok())
                .filter(|tier| *tier != 0.0)
        });

    if item.unidentified {
        plan.filters.by_base = true;
        plan.reason = Some("price.r.unidentified".to_string());
        if e_unico {
            plan.candidates = data.uniques_of(if item.base.is_empty() {
                &item.name
            } else {
                &item.base
            });
        }
    } else if e_unico {
        plan.unique = Some(UniqueName {
            name: item.name.clone(),
            r#type: item.base.clone(),
        });
        plan.category = None;
    } else if rarity == "Normal" {
        plan.filters.by_base = true;
    } else if e_tablet && plan.base_type.is_some() {
        // Como no Exiled Exchange 2: a base da tábua já traz o implícito dela, então a busca é pela base. Com a
        // raridade, a tábua única da mesma base (a `Freedom of Faith` é um `Ritual Tablet`) fica de fora.
        plan.filters.by_base = true;
        plan.filters.rarity_enabled = true;
        plan.filters.rarity = RarityOption::NonUnique;
    }

    if e_waystone {
        plan.is_waystone = true;
        plan.level_col = LevelCol::Hidden;
        plan.title = match tier {
            Some(tier) => format!("Waystone (Tier {})", number_text(tier)),
            None => "Waystone".to_string(),
        };
        plan.subtitle = String::new();
        plan.fixed_label = plan.category_label.clone();
    }
    if e_waystone {
        if let Some(tier) = tier {
            plan.filters.tier = NumFilter {
                enabled: true,
                min: Some(tier),
                max: Some(tier),
            };
            plan.filters.by_base = false;
            plan.filters.no_mirrored = false;
            plan.filters.no_sanctified = false;
        }
    }
    if e_unico {
        plan.filters.no_mirrored = false;
        plan.filters.no_sanctified = false;
    }
    // Normal: a raridade exata já vem ligada (só ele aceita Chance Orb).
    if rarity == "Normal" && !e_waystone {
        plan.filters.rarity_enabled = true;
    }
    plan.can_toggle_base = plan.base_type.is_some()
        && plan.category.is_some()
        && !e_unico
        && !e_waystone
        && !item.unidentified;
    if e_unico {
        plan.fixed_label = plan.base_type.clone().unwrap_or_default();
    }
    if !plan.can_toggle_base && plan.fixed_label.is_empty() {
        plan.fixed_label = plan
            .base_type
            .clone()
            .unwrap_or_else(|| plan.category_label.clone());
    }
    // Waystone: corrompido não muda o preço.
    plan.filters.corrupted = if e_waystone {
        Corrupted::Any
    } else if item.corrupted {
        Corrupted::Yes
    } else {
        Corrupted::No
    };

    if plan.category.is_none()
        && plan.unique.is_none()
        && !plan.filters.by_base
        && plan.gem.is_none()
    {
        plan.mode = PriceMode::Unsupported;
        plan.reason = Some("price.r.unsupported".to_string());
        plan.reason_arg = Some(if item.item_class.is_empty() {
            "?".to_string()
        } else {
            item.item_class.clone()
        });
        return plan;
    }

    // Mods → filtros. Nenhum mod vem marcado: só os pseudo-mods e as propriedades importantes.
    let mut stats: Vec<StatFilter> = Vec::new();
    let mut unmatched: Vec<String> = Vec::new();
    let mods: &[ItemMod] = if item.unidentified { &[] } else { &item.mods };
    let place = Place { item_class: &item.item_class, unique: if e_unico { &item.name } else { "" } };
    for (posicao, modificador) in mods.iter().enumerate() {
        let mut tipos = types_for(modificador, &item.item_class);
        // A habilidade que o item concede (`Grants Skill: Level 18 Chaos Bolt`) tem grupo próprio no site. O jogo a
        // copia sem cabeçalho, como se fosse um explícito.
        if modificador.lines.first().is_some_and(|linha| line_text(linha).starts_with("Grants Skill: ")) {
            tipos.push("skill");
        }
        let mut linha = 0;
        while linha < modificador.lines.len() {
            let mut parts = modificador.lines[linha].clone();
            let mut text = line_text(&parts);
            linha += 1;
            // A linha das utilizações sozinha não é modificador: vira o filtro próprio, mais abaixo.
            if e_tablet && tablet::is_uses_line(&text) {
                continue;
            }
            if let Some(opcao) = data.option_stat(&text, &tipos) {
                stats.push(StatFilter {
                    key: format!("opt:{text}"),
                    kind: StatKind::Stat,
                    group: group_of(modificador, &opcao.kind),
                    source: Some(posicao),
                    trade_id: opcao.id,
                    tag: opcao.kind.clone(),
                    text,
                    value: None,
                    option: Some(opcao.option),
                    enabled: opcao.kind == "enchant",
                    ..StatFilter::default()
                });
                continue;
            }
            // Frase do site com quebra de linha (`Adds Ritual Altars to a Map` + `# uses remaining`): o item a copia em
            // mais de uma linha, e só as linhas juntas acham.
            let juntas = || {
                let cabem = (modificador.lines.len() - linha + 1).min(MAX_JOINED_LINES);
                (2..=cabem).rev().find_map(|quantas| {
                    let linhas = &modificador.lines[linha - 1..linha - 1 + quantas];
                    let junto = linhas.iter().map(|linha| line_text(linha)).collect::<Vec<_>>().join("\n");
                    let achado = data.match_line(&junto, &tipos, place)?;
                    Some((achado, junto, linhas.concat(), quantas))
                })
            };
            // Fora da tábua, as linhas juntas vêm antes: sozinha, a primeira de `#% increased Rarity of Items found` +
            // `Your other Modifiers to Rarity … do not apply` acharia o modificador comum, que o item não tem.
            let mut frase = if e_tablet { None } else { juntas() };
            // A tábua tem tabela própria: a lista do site escreve várias linhas dela só no singular, e a que ela
            // acha pode ser de outro tipo de tábua.
            let mut achado = if frase.is_some() {
                None
            } else if e_tablet {
                let base = plan.base_type.as_deref().unwrap_or_default();
                tablet::match_line(&text, base, modificador.kind == ModKind::Prefix).or_else(|| {
                    let mut do_site = data.match_line(&text, &tipos, place)?;
                    if let Some(certo) = tablet::id_for_base(&do_site.hit.id, base) {
                        do_site.hit.id = certo.to_string();
                    }
                    Some(do_site)
                })
            } else {
                data.match_line(&text, &tipos, place)
            };
            if achado.is_none() && frase.is_none() && e_tablet {
                frase = juntas();
            }
            if let Some((da_frase, junto, pedacos, quantas)) = frase {
                achado = Some(da_frase);
                text = junto;
                parts = pedacos;
                linha += quantas - 1;
            }
            let Some(achado) = achado else {
                // O implícito da tábua que o site não reconhece não faz falta: a base já diz o que ele diz.
                if !(e_tablet && modificador.kind == ModKind::Implicit) {
                    unmatched.push(text);
                }
                continue;
            };
            let valor = value_of(&achado.values);
            let (min, max) = match valor {
                None => (None, None),
                // O implícito da tábua só repete a base e as utilizações, que têm filtro próprio.
                Some(_) if e_tablet && achado.hit.kind == "implicit" => (None, None),
                // A tábua vai no valor do item, sem folga para baixo (como no Exiled Exchange 2).
                Some(valor) if e_tablet => (Some(valor), None),
                // O valor que a frase quer dizer (`Always` = 100) não é rolagem: não tem folga.
                Some(valor) if achado.implied => (Some(valor), None),
                Some(valor) => {
                    let (min, max) = with_range(valor, range, bounds(&parts));
                    (Some(min), max)
                }
            };
            stats.push(StatFilter {
                // A chave é a do texto do item (é por ela que os pseudo-mods somam), não a do site.
                key: normalize_stat(&text).0,
                kind: StatKind::Stat,
                group: group_of(modificador, &achado.hit.kind),
                source: Some(posicao),
                trade_id: achado.hit.id,
                tag: achado.hit.kind,
                text,
                value: valor,
                tier: modificador.tier,
                roll: modificador.roll,
                enabled: false,
                min,
                max,
                // Num waystone os mods não definem o preço.
                hidden: e_waystone,
                negated: achado.negated,
                ..StatFilter::default()
            });
        }
    }

    // Únicos não usam pseudo-mods (o preço depende de cada mod); waystones só usam propriedades; a tábua não tem
    // vida nem resistência para somar.
    let pseudo = if e_waystone || e_unico || e_tablet {
        Vec::new()
    } else {
        pseudo_filters(&mut stats, range)
    };
    let props = if e_waystone {
        map_filters(item, range)
    } else {
        property_filters(item, range)
    };
    plan.stats = pseudo;
    plan.stats.extend(props);
    plan.stats.extend(stats);

    if e_tablet {
        plan.level_col = LevelCol::Uses;
        // O id é o da lista do site: sem ele o filtro não entra, porque um id desconhecido derruba a busca inteira.
        if let (Some(usos), Some(filtro)) = (tablet::uses_of(item), data.stat_id(tablet::USES_KEY, &["pseudo"])) {
            plan.stats.insert(0, tablet::uses_filter(usos, filtro));
        }
        let base = plan.base_type.clone().unwrap_or_default();
        if !item.unidentified && rarity != "Normal" && tablet::check_mods(&mut plan.stats, &base) {
            plan.own_choice = true;
            plan.reason = Some("price.r.tablet".to_string());
        }
    }

    // Único com poucos mods: todos marcados, porque é deles que vem o preço.
    if e_unico {
        let visiveis = plan.stats.iter().filter(|stat| !stat.hidden).count();
        if visiveis > 0 && visiveis <= 3 {
            for stat in &mut plan.stats {
                if !stat.hidden {
                    stat.enabled = true;
                }
            }
        }
    }
    plan.unmatched = unmatched;
    plan
}

// ─────────────────────────── corpo das buscas ───────────────────────────

/// Põe um filtro dentro do grupo dele, criando o grupo na primeira vez.
fn set(filtros: &mut Map<String, Value>, grupo: &str, chave: &str, valor: Value) {
    let entrada = filtros
        .entry(grupo.to_string())
        .or_insert_with(|| json!({ "filters": {} }));
    if let Some(dentro) = entrada.get_mut("filters").and_then(Value::as_object_mut) {
        dentro.insert(chave.to_string(), valor);
    }
}

/// Corpo do `POST /api/trade2/search`.
pub fn build_search_query(
    plan: &PricePlan,
    listing: Listing,
    currency_option: Option<&str>,
) -> Value {
    let mut filters: Map<String, Value> = Map::new();
    let mut query: Map<String, Value> = Map::new();
    let f = &plan.filters;

    if let Some(unico) = &plan.unique {
        query.insert("name".into(), Value::from(unico.name.clone()));
        query.insert("type".into(), Value::from(unico.r#type.clone()));
    } else if let Some(gema) = &plan.gem {
        query.insert("type".into(), Value::from(gema.clone()));
    } else if f.by_base && plan.base_type.is_some() {
        query.insert(
            "type".into(),
            Value::from(plan.base_type.clone().unwrap_or_default()),
        );
    } else if let Some(categoria) = &plan.category {
        set(&mut filters, "type_filters", "category", json!({ "option": categoria }));
    }

    if plan.unique.is_some() {
        set(&mut filters, "type_filters", "rarity", json!({ "option": "unique" }));
    } else if f.rarity_enabled {
        set(
            &mut filters,
            "type_filters",
            "rarity",
            json!({ "option": f.rarity.option() }),
        );
    }

    /// Mínimo e máximo, pulando o que é zero — é o `if (v.min)` do app em Electron.
    fn range(filtro: &NumFilter, with_max: bool) -> Map<String, Value> {
        let mut out = Map::new();
        if let Some(min) = filtro.min.filter(|v| *v != 0.0) {
            out.insert("min".into(), number(min));
        }
        if with_max {
            if let Some(max) = filtro.max.filter(|v| *v != 0.0) {
                out.insert("max".into(), number(max));
            }
        }
        out
    }

    /// Só manda o filtro quando ele está ligado e tem algum valor.
    fn set_range(filtros: &mut Map<String, Value>, grupo: &str, chave: &str, filtro: &NumFilter) {
        let valores = range(filtro, true);
        if filtro.enabled && !valores.is_empty() {
            set(filtros, grupo, chave, Value::Object(valores));
        }
    }

    set_range(&mut filters, "type_filters", "ilvl", &f.ilvl);
    set_range(&mut filters, "type_filters", "quality", &f.quality);
    set_range(&mut filters, "equipment_filters", "rune_sockets", &f.sockets);
    if f.req_level.enabled {
        if let Some(max) = f.req_level.max.filter(|v| *v != 0.0) {
            set(
                &mut filters,
                "req_filters",
                "lvl",
                json!({ "max": number(max) }),
            );
        }
    }
    set_range(&mut filters, "misc_filters", "gem_level", &f.gem_level);
    set_range(&mut filters, "map_filters", "map_tier", &f.tier);
    if f.corrupted != Corrupted::Any {
        let valor = if f.corrupted == Corrupted::Yes {
            "true"
        } else {
            "false"
        };
        set(
            &mut filters,
            "misc_filters",
            "corrupted",
            json!({ "option": valor }),
        );
    }
    if f.no_mirrored {
        set(
            &mut filters,
            "misc_filters",
            "mirrored",
            json!({ "option": "false" }),
        );
    }
    if f.no_sanctified && f.corrupted != Corrupted::Yes {
        set(
            &mut filters,
            "misc_filters",
            "sanctified",
            json!({ "option": "false" }),
        );
    }
    let moeda = if f.currency.is_empty() {
        currency_option.unwrap_or_default()
    } else {
        f.currency.as_str()
    };
    if !moeda.is_empty() {
        set(&mut filters, "trade_filters", "price", json!({ "option": moeda }));
    }
    if !f.listed.is_empty() {
        set(&mut filters, "trade_filters", "indexed", json!({ "option": f.listed }));
    }

    let mut lista_de_stats: Vec<Value> = Vec::new();
    for stat in &plan.stats {
        if !stat.enabled {
            continue;
        }
        let mut valor: Map<String, Value> = Map::new();
        if let Some(opcao) = &stat.option {
            valor.insert("option".into(), opcao.clone());
        }
        // Sentido trocado (`15% reduced`, e o site guarda `-15` em `#% increased`): o mínimo do jogador vira o máximo
        // negativo do site, e o máximo vira o mínimo.
        let (min, max) = if stat.negated {
            (stat.max.map(|v| -v), stat.min.map(|v| -v))
        } else {
            (stat.min, stat.max)
        };
        if let Some(min) = min {
            valor.insert("min".into(), number(min));
        }
        if let Some(max) = max {
            valor.insert("max".into(), number(max));
        }
        match stat.kind {
            StatKind::Stat => lista_de_stats.push(json!({
                "id": stat.trade_id,
                "value": Value::Object(valor),
                "disabled": false,
            })),
            StatKind::Prop => {
                if let Some(chave) = &stat.prop_key {
                    set(&mut filters, "equipment_filters", chave, Value::Object(valor));
                }
            }
            StatKind::Map => {
                if let Some(chave) = &stat.prop_key {
                    set(&mut filters, "map_filters", chave, Value::Object(valor));
                }
            }
        }
    }

    // A quantidade de prefixos e de sufixos. Com mínimo, entra na lista de sempre; só com máximo, num grupo "não".
    let mut proibidos: Vec<Value> = Vec::new();
    for (id, filtro) in [(PSEUDO_PREFIXES, &f.prefixes), (PSEUDO_SUFFIXES, &f.suffixes)] {
        match affix_count(id, filtro) {
            Some((Lado::Exigir, filtro)) => lista_de_stats.push(filtro),
            Some((Lado::Proibir, filtro)) => proibidos.push(filtro),
            None => {}
        }
    }
    let mut grupos = vec![json!({ "type": "and", "filters": lista_de_stats })];
    if !proibidos.is_empty() {
        grupos.push(json!({ "type": "not", "filters": proibidos }));
    }

    query.insert("status".into(), json!({ "option": listing.option() }));
    query.insert("stats".into(), Value::Array(grupos));
    query.insert("filters".into(), Value::Object(filters));

    let mut corpo = json!({ "query": Value::Object(query), "sort": { "price": "asc" } });
    // "Agrupar os anúncios do mesmo vendedor" entra por último, e só quando cabe no teto do site para a busca sem
    // login ([`budget`]): ele custa o mesmo que um filtro (dois, sem outro filtro no bloco dele), e a janela já junta
    // os anúncios repetidos de um vendedor ([`check::group`]). Entre ele e um filtro que o jogador marcou, fica o
    // filtro.
    let tem_bloco = corpo["query"]["filters"].get("trade_filters").is_some();
    let custo = if tem_bloco { budget::STEP } else { 2 * budget::STEP };
    if budget::score(&corpo) + custo <= budget::CEILING {
        if let Some(filtros) = corpo["query"]["filters"].as_object_mut() {
            set(filtros, "trade_filters", "collapse", json!({ "option": "true" }));
        }
    }
    corpo
}

/// Em que grupo da busca o filtro entra: no "e" (o anúncio tem de ter) ou no "não" (não pode ter).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Lado {
    Exigir,
    Proibir,
}

/// O filtro de quantidade de prefixos (ou de sufixos) como o site entende.
///
/// Para o site, o item **sem nenhum** prefixo não tem o pseudo-mod "# Prefix Modifiers": pedir "no máximo 0" (ou "no
/// máximo 1") na lista de sempre deixa esses itens de fora (conferido em 28/12/2026: "máximo 0" devolveu 0 anúncios).
/// Por isso, sem um mínimo de 1 ou mais, o máximo vira o contrário num grupo "não": "no máximo 1" é "não ter 2 ou
/// mais", e "nenhum" é "não ter 1 ou mais", que aceita o item sem o pseudo-mod.
fn affix_count(id: &str, filtro: &NumFilter) -> Option<(Lado, Value)> {
    if !filtro.enabled {
        return None;
    }
    let min = filtro.min.map(f64::ceil).filter(|min| *min >= 1.0);
    let max = filtro.max.map(|max| max.floor().max(0.0));
    let (lado, valor) = match (min, max) {
        (Some(min), Some(max)) => (Lado::Exigir, json!({ "min": number(min), "max": number(max) })),
        (Some(min), None) => (Lado::Exigir, json!({ "min": number(min) })),
        (None, Some(max)) => (Lado::Proibir, json!({ "min": number(max + 1.0) })),
        (None, None) => return None,
    };
    Some((lado, json!({ "id": id, "value": valor, "disabled": false })))
}

/// Corpo do `POST /api/trade2/exchange` (mercado de câmbio).
pub fn build_exchange_query(
    want: &str,
    have: &[String],
    listing: Listing,
    minimum: Option<u32>,
) -> Value {
    let mut consulta = json!({
        "status": { "option": if listing == Listing::Any { "any" } else { "online" } },
        "have": have,
        "want": [want],
    });
    if let Some(minimo) = minimum.filter(|m| *m != 0) {
        if let Some(campos) = consulta.as_object_mut() {
            campos.insert("minimum".into(), Value::from(minimo));
        }
    }
    json!({ "engine": "new", "query": consulta, "sort": { "have": "asc" } })
}

// ─────────────────────────────── testes ───────────────────────────────

#[cfg(test)]
mod testes {
    use super::*;
    use crate::item::parse_item;

    /// Quanto o mínimo da busca desce em relação ao valor (porcentagem).
    const FOLGA: f64 = 10.0;

    /// As listas do site, só com o que os testes usam.
    fn dados() -> PriceData {
        let stats = vec![
            RawStatGroup {
                id: "explicit".into(),
                entries: vec![
                    RawStat {
                        id: "explicit.fire".into(),
                        text: "#% to Fire Resistance".into(),
                        kind: "explicit".into(),
                        option: None,
                    },
                    RawStat {
                        id: "explicit.cold".into(),
                        text: "#% to Cold Resistance".into(),
                        kind: "explicit".into(),
                        option: None,
                    },
                    RawStat {
                        id: "explicit.life".into(),
                        text: "+# to maximum Life".into(),
                        kind: "explicit".into(),
                        option: None,
                    },
                    RawStat {
                        id: "explicit.attrs".into(),
                        text: "+# to all Attributes".into(),
                        kind: "explicit".into(),
                        option: None,
                    },
                ],
            },
            RawStatGroup {
                id: "enchant".into(),
                entries: vec![RawStat {
                    id: "enchant.anoint".into(),
                    text: "Allocates #".into(),
                    kind: "enchant".into(),
                    option: Some(RawStatOption {
                        options: vec![RawOption {
                            id: Value::from(42),
                            text: "Heavy Armour".into(),
                        }],
                    }),
                }],
            },
        ];
        let items = vec![RawItemGroup {
            entries: vec![RawItemEntry {
                name: Some("Astramentis".into()),
                kind: Some("Stellar Amulet".into()),
                flags: Some(RawFlags { unique: true }),
            }],
        }];
        let statics = vec![RawStaticGroup {
            id: "Currency".into(),
            entries: vec![RawStaticEntry {
                id: "chaos".into(),
                text: "Chaos Orb".into(),
                image: Some("/image/chaos.png".into()),
            }],
        }];
        PriceData::new(&stats, &items, &statics)
    }

    // ── contas soltas ──

    #[test]
    fn a_folga_da_busca_desce_da_faixa_do_tier() {
        // Com faixa: desce 10% de (49-40) = 0,9 → 45 - 0,9 = 44,1 → 44.
        assert_eq!(with_range(45.0, FOLGA, Some((40.0, 49.0))), (44.0, None));
        // Nunca desce abaixo do mínimo do tier.
        assert_eq!(with_range(41.0, FOLGA, Some((40.0, 49.0))), (40.0, None));
        // Faixa de um valor só não serve: desce do valor.
        assert_eq!(with_range(45.0, FOLGA, Some((45.0, 45.0))), (40.0, None));
        // Sem faixa: 10% do valor.
        assert_eq!(with_range(100.0, FOLGA, None), (90.0, None));
        assert_eq!(with_range(0.0, FOLGA, None), (0.0, None));
        // Negativo: a folga vai para o outro lado.
        assert_eq!(with_range(-20.0, FOLGA, None), (-22.0, None));
    }

    #[test]
    fn a_chave_do_modificador_junta_os_numeros() {
        let (chave, valores) = normalize_stat("+40% to Fire Resistance");
        assert_eq!(chave, "#% to fire resistance");
        assert_eq!(valores, vec![40.0]);
        // `Adds 10 to 20` guarda os dois.
        let (chave, valores) = normalize_stat("Adds 10 to 20 Physical Damage");
        assert_eq!(chave, "adds # to # physical damage");
        assert_eq!(valores, vec![10.0, 20.0]);
        // E o valor do filtro é a média.
        assert_eq!(value_of(&valores), Some(15.0));
        assert_eq!(value_of(&[]), None);
    }

    #[test]
    fn o_tipo_de_equipamento_para_runa() {
        assert_eq!(aug_category_of("Rings"), None, "anel não aceita runa");
        assert_eq!(aug_category_of("Body Armours").as_deref(), Some("Body Armour"));
        assert_eq!(aug_category_of("Quarterstaves").as_deref(), Some("Warstaff"));
        assert_eq!(aug_category_of("Helmets").as_deref(), Some("Helmet"));
        // Os três escudos da 1.0 e a armadilha têm o nome dos dados, sem espaço.
        assert_eq!(aug_category_of("Shields").as_deref(), Some("Shield"));
        assert_eq!(aug_category_of("Tower Shields").as_deref(), Some("TowerShield"));
        assert_eq!(aug_category_of("Crest Shields").as_deref(), Some("CrestShield"));
        assert_eq!(aug_category_of("Targes").as_deref(), Some("Targe"));
        assert_eq!(aug_category_of("Traps").as_deref(), Some("TrapTool"));
        // A runa marcada só com "Shield" vale nos três escudos de hoje, e em mais nada.
        for escudo in ["TowerShield", "CrestShield", "Targe", "Shield"] {
            assert!(aug_fits("Shield", escudo), "{escudo}");
        }
        assert!(!aug_fits("Shield", "Buckler") && !aug_fits("Shield", "Focus"));
        assert!(aug_fits("Targe", "Targe") && !aug_fits("Targe", "TowerShield") && !aug_fits("TowerShield", "Shield"));
    }

    #[test]
    fn as_listas_do_site_viram_indice() {
        let dados = dados();
        let achado = dados
            .stat_id("#% to fire resistance", &["explicit"])
            .expect("tem de achar");
        assert_eq!(achado.id, "explicit.fire");
        assert_eq!(achado.kind, "explicit");
        // Grupo que não existe não acha.
        assert!(dados.stat_id("#% to fire resistance", &["implicit"]).is_none());
        assert!(dados.stat_id("nada disso", &["explicit"]).is_none());
    }

    #[test]
    fn modificador_com_opcao_devolve_a_opcao() {
        let dados = dados();
        let achado = dados
            .option_stat("Allocates Heavy Armour", &["enchant"])
            .expect("tem de achar");
        assert_eq!(achado.id, "enchant.anoint");
        assert_eq!(achado.option, Value::from(42));
        // O texto entre parênteses no fim sai antes de comparar.
        assert!(dados
            .option_stat("Allocates Heavy Armour (passive)", &["enchant"])
            .is_some());
        assert!(dados.option_stat("Allocates Outra Coisa", &["enchant"]).is_none());
    }

    #[test]
    fn a_moeda_e_achada_pelo_texto_ou_pelo_id() {
        let dados = dados();
        let moeda = dados.currency("chaos orb").expect("pelo texto");
        assert_eq!(moeda.id, "chaos");
        assert_eq!(moeda.group, "Currency");
        assert_eq!(moeda.image, "https://web.poecdn.com/image/chaos.png");
        assert_eq!(dados.currency("chaos").map(|m| m.id.as_str()), Some("chaos"));
        assert!(dados.currency("nada").is_none());
    }

    #[test]
    fn os_unicos_de_uma_base() {
        let dados = dados();
        assert_eq!(dados.uniques_of("stellar amulet"), vec!["Astramentis"]);
        assert!(dados.uniques_of("Outra Base").is_empty());
    }

    #[test]
    fn a_lista_de_runas_embutida_abre() {
        let lista = augments();
        assert!(!lista.is_empty());
        assert!(lista.iter().all(|runa| !runa.name.is_empty()));
        assert!(lista.iter().any(|runa| runa.kind == "rune"));
    }

    // ── o plano ──

    const ARMADURA: &str = "\
Item Class: Body Armours
Rarity: Rare
Dread Shelter
Advanced Vest
--------
Energy Shield: 100
--------
Item Level: 80
--------
+40% to Fire Resistance
+35% to Cold Resistance
+80 to maximum Life";

    /// Cada filtro sabe o tipo do modificador (pelo cabeçalho do Ctrl+Alt+C) e de qual modificador veio: é com isso
    /// que a janela separa os grupos e junta as linhas de um híbrido.
    #[test]
    fn cada_filtro_sabe_o_tipo_e_o_modificador() {
        let texto = "\
Item Class: Body Armours
Rarity: Rare
Nome
Advanced Vest
--------
Energy Shield: 100
--------
Item Level: 80
--------
{ Implicit Modifier }
+5(5-7) to all Attributes
--------
{ Prefix Modifier \"Hale\" (Tier: 2) — Life }
+80(70-89) to maximum Life
{ Prefix Modifier \"Dois\" (Tier: 1) — Life, Attribute }
+30(25-35) to maximum Life
+10(8-12) to all Attributes
{ Suffix Modifier \"of the Kiln\" (Tier: 3) — Elemental, Fire, Resistance }
+40(36-40)% to Fire Resistance";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.affixes, AffixCount { prefixes: 2, suffixes: 1, max: 3 });

        let de = |trecho: &str| {
            plan.stats.iter().find(|s| s.text.contains(trecho) && s.tag != "pseudo").unwrap_or_else(|| panic!("{trecho}"))
        };
        assert_eq!(de("+5 to all").group, ModGroup::Implicit);
        assert_eq!(de("+80 to").group, ModGroup::Prefix);
        assert_eq!(de("Fire Resistance").group, ModGroup::Suffix);
        // As duas linhas do híbrido: mesmo grupo, mesmo modificador, outro que o do prefixo de cima.
        let (vida, atributos) = (de("+30 to"), de("+10 to all"));
        assert_eq!((vida.group, atributos.group), (ModGroup::Prefix, ModGroup::Prefix));
        assert_eq!(vida.source, atributos.source);
        assert_ne!(vida.source, de("+80 to").source);
        // Pseudo-mods e propriedades valem para o item inteiro.
        assert!(plan.stats.iter().filter(|s| s.tag == "pseudo" || s.kind == StatKind::Prop).all(|s| s.group == ModGroup::Item));

        // Sem o cabeçalho (texto básico), o lado não é conhecido.
        let basico = build_plan(&parse_item(ARMADURA).expect("é um item"), &dados(), FOLGA);
        assert!(basico.stats.iter().filter(|s| s.source.is_some()).all(|s| s.group == ModGroup::Explicit));
        assert_eq!(basico.affixes, AffixCount { prefixes: 0, suffixes: 0, max: 3 });
    }

    #[test]
    fn as_resistencias_e_a_vida_viram_um_filtro_so() {
        let item = parse_item(ARMADURA).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.mode, PriceMode::Search);
        assert_eq!(plan.category.as_deref(), Some("armour.chest"));
        assert!(plan.unmatched.is_empty(), "{:?}", plan.unmatched);

        // Dois pseudo-mods, a defesa e os três mods somados (agora escondidos).
        assert_eq!(plan.stats.len(), 6);
        assert_eq!(plan.stats[0].tag, "pseudo");
        assert_eq!(plan.stats[0].text, "+75% total Elemental Resistance");
        assert_eq!(plan.stats[0].value, Some(75.0));
        assert_eq!(plan.stats[0].min, Some(67.0));
        assert!(plan.stats[0].enabled);
        assert_eq!(plan.stats[1].text, "+80 total maximum Life");
        assert_eq!(plan.stats[1].min, Some(72.0));

        // A defesa pura vem marcada.
        assert_eq!(plan.stats[2].kind, StatKind::Prop);
        assert_eq!(plan.stats[2].prop_key.as_deref(), Some("es"));
        assert_eq!(plan.stats[2].text, "Energy Shield: 100");
        assert!(plan.stats[2].enabled);
        assert_eq!(plan.stats[2].min, Some(90.0));

        // Os mods que entraram nos pseudos ficam escondidos e desligados.
        for stat in &plan.stats[3..] {
            assert!(stat.hidden, "{:?}", stat.text);
            assert!(!stat.enabled, "{:?}", stat.text);
        }
    }

    #[test]
    fn defesa_hibrida_nao_vem_marcada() {
        let texto = "\
Item Class: Body Armours
Rarity: Rare
Nome
Base
--------
Armour: 200
Evasion: 150
--------
Item Level: 80";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let defesas: Vec<&StatFilter> = plan
            .stats
            .iter()
            .filter(|stat| stat.kind == StatKind::Prop)
            .collect();
        assert_eq!(defesas.len(), 2);
        assert!(defesas.iter().all(|stat| !stat.enabled), "o jogador escolhe");
    }

    /// O `priceCheck` (Ctrl+Alt+D) marca tudo o que a janela mostra; o que foi somado num pseudo-mod continua escondido e desligado.
    #[test]
    fn marcar_tudo_liga_so_o_que_esta_a_vista() {
        let texto = "\
Item Class: Body Armours
Rarity: Rare
Nome
Base
--------
Armour: 200
Evasion: 150
--------
Item Level: 80";
        let mut hibrida = build_plan(&parse_item(texto).expect("é um item"), &dados(), FOLGA);
        hibrida.select_all();
        assert_eq!(hibrida.stats.len(), 2);
        assert!(hibrida.stats.iter().all(|stat| stat.enabled));

        let mut plan = build_plan(&parse_item(ARMADURA).expect("é um item"), &dados(), FOLGA);
        plan.select_all();
        assert!(plan.stats[..3].iter().all(|stat| stat.enabled && !stat.hidden));
        assert!(plan.stats[3..].iter().all(|stat| stat.hidden && !stat.enabled));
    }

    #[test]
    fn o_dano_por_segundo_vem_das_propriedades_da_arma() {
        let texto = "\
Item Class: Bows
Rarity: Rare
Arco
Base
--------
Physical Damage: 100-200
Elemental Damage: 10-30
Attacks per Second: 1.50
--------
Item Level: 80";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let por_chave = |chave: &str| {
            plan.stats
                .iter()
                .find(|stat| stat.prop_key.as_deref() == Some(chave))
                .cloned()
        };
        // Físico: média 150 × 1,5 = 225. Elemental: média 20 × 1,5 = 30.
        let pdps = por_chave("pdps").expect("tem dano físico");
        assert_eq!(pdps.value, Some(225.0));
        assert_eq!(pdps.text, "Physical DPS: 225.0");
        // 225 de 255 é mais de dois terços: vem marcado.
        assert!(pdps.enabled);
        let edps = por_chave("edps").expect("tem dano elemental");
        assert_eq!(edps.value, Some(30.0));
        // 30 de 255 é menos de 15%: fica desmarcado.
        assert!(!edps.enabled);
    }

    #[test]
    fn moeda_vai_para_o_mercado_de_cambio() {
        let texto = "\
Item Class: Stackable Currency
Rarity: Currency
Chaos Orb
--------
Stack Size: 12/20";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.mode, PriceMode::Bulk);
        assert_eq!(plan.title, "Chaos Orb");
        assert_eq!(plan.subtitle, "x12");
        let bulk = plan.bulk.expect("tem moeda");
        assert_eq!(bulk.id, "chaos");
        assert_eq!(bulk.stack, 12);
        assert_eq!(bulk.group, "Currency");
    }

    #[test]
    fn gema_procura_pelo_nome_e_pelo_nivel() {
        let texto = "\
Item Class: Skill Gems
Rarity: Gem
Fireball
--------
Level: 20
Quality: +20% (augmented)
--------
Item Level: 50";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.gem.as_deref(), Some("Fireball"));
        assert_eq!(plan.base_type, None);
        assert_eq!(plan.subtitle_level, Some(20));
        assert!(plan.filters.gem_level.enabled);
        assert_eq!(plan.filters.gem_level.min, Some(20.0));
        assert!(plan.filters.quality.enabled, "qualidade de 10 para cima conta");
        assert_eq!(plan.filters.corrupted, Corrupted::No);
        assert!(!plan.filters.no_mirrored);
    }

    #[test]
    fn unico_procura_por_nome_e_base_e_marca_os_poucos_mods() {
        let texto = "\
Item Class: Amulets
Rarity: Unique
Astramentis
Stellar Amulet
--------
Item Level: 50
--------
+100 to all Attributes";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let unico = plan.unique.clone().expect("é único");
        assert_eq!(unico.name, "Astramentis");
        assert_eq!(unico.r#type, "Stellar Amulet");
        assert_eq!(plan.category, None, "único procura por nome, não por categoria");
        assert_eq!(plan.fixed_label, "Stellar Amulet");
        assert!(!plan.can_toggle_base);
        assert!(!plan.filters.no_mirrored);
        // Único com poucos mods: todos marcados.
        assert_eq!(plan.stats.len(), 1);
        assert!(plan.stats[0].enabled);
        assert_eq!(plan.stats[0].tag, "explicit");
    }

    #[test]
    fn unico_nao_identificado_lista_os_candidatos() {
        let texto = "\
Item Class: Amulets
Rarity: Unique
Stellar Amulet
--------
Item Level: 50
--------
Unidentified";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert!(plan.filters.by_base);
        assert_eq!(plan.reason.as_deref(), Some("price.r.unidentified"));
        assert_eq!(plan.candidates, vec!["Astramentis"]);
        assert!(plan.stats.is_empty(), "sem mods conhecidos, sem filtro de mod");
    }

    #[test]
    fn waystone_procura_por_tier_e_propriedades() {
        let texto = "\
Item Class: Waystones
Rarity: Rare
Waystone of Dread
Waystone (Tier 10)
--------
Waystone Tier: 10
Item Rarity: +40% (augmented)
Monster Pack Size: +12% (augmented)
--------
Item Level: 75
--------
25% increased Quantity of Items found in this Area";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert!(plan.is_waystone);
        assert_eq!(plan.title, "Waystone (Tier 10)");
        assert!(plan.filters.tier.enabled);
        assert_eq!(plan.filters.tier.min, Some(10.0));
        assert_eq!(plan.filters.tier.max, Some(10.0));
        assert!(!plan.filters.by_base);
        assert_eq!(plan.filters.corrupted, Corrupted::Any, "corrompido não muda o preço");

        let raridade = plan
            .stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some("map_iir"))
            .expect("tem raridade de itens");
        assert_eq!(raridade.kind, StatKind::Map);
        assert_eq!(raridade.text, "Item Rarity: 40%");
        assert!(raridade.enabled);

        let pack = plan
            .stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some("map_packsize"))
            .expect("tem tamanho de pack");
        assert!(!pack.enabled);

        // O mod do waystone não entrou no site: fica na lista de não reconhecidos.
        assert_eq!(plan.unmatched.len(), 1);
    }

    #[test]
    fn classe_que_o_site_nao_tem_e_recusada() {
        let texto = "\
Item Class: Something Else
Rarity: Rare
Nome
Base
--------
Item Level: 50";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.mode, PriceMode::Unsupported);
        assert_eq!(plan.reason.as_deref(), Some("price.r.unsupported"));
        assert_eq!(plan.reason_arg.as_deref(), Some("Something Else"));
    }

    #[test]
    fn item_normal_procura_pela_base_com_raridade_exata() {
        let texto = "\
Item Class: Body Armours
Rarity: Normal
Advanced Vest
--------
Item Level: 80";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert!(plan.filters.by_base);
        assert!(plan.filters.rarity_enabled);
        assert_eq!(plan.filters.rarity, RarityOption::Normal);
        assert_eq!(plan.base_type.as_deref(), Some("Advanced Vest"), "a linha do nome é a base");
        assert!(plan.can_toggle_base, "dá para trocar a base pela categoria");
        assert_eq!(plan.subtitle, "", "a base não se repete embaixo do nome");
        let corpo = build_search_query(&plan, Listing::Securable, None);
        assert_eq!(corpo["query"]["type"], "Advanced Vest");
        assert!(corpo["query"]["filters"]["type_filters"]["filters"].get("category").is_none());
    }

    #[test]
    fn item_normal_com_qualidade_procura_a_base_sem_o_superior() {
        let texto = "\
Item Class: Belts
Rarity: Normal
Superior Rope Belt
--------
Quality: +12% (augmented)
--------
Item Level: 40";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.title, "Superior Rope Belt", "o título continua o nome do jogo");
        assert_eq!(plan.base_type.as_deref(), Some("Rope Belt"));
        let corpo = build_search_query(&plan, Listing::Securable, None);
        assert_eq!(corpo["query"]["type"], "Rope Belt");
    }

    #[test]
    fn soquetes_de_runa_contam_os_vazios() {
        let texto = "\
Item Class: Body Armours
Rarity: Rare
Nome
Base
--------
Sockets: S S S
--------
Item Level: 80
--------
+12 to Dexterity (rune)";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.sockets_total, 3);
        assert_eq!(plan.sockets_empty, 2);
        assert_eq!(plan.filters.sockets.min, Some(3.0));
        assert!(!plan.filters.sockets.enabled, "o jogador liga se quiser");
    }

    // ── a qualidade simulada ──

    #[test]
    fn simular_outra_qualidade_recalcula_a_defesa() {
        let texto = "\
Item Class: Body Armours
Rarity: Rare
Nome
Base
--------
Energy Shield: 100
Quality: +20% (augmented)
--------
Item Level: 80
--------
20% increased Energy Shield";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        assert_eq!(plan.item_quality, 20.0);
        assert_eq!(plan.sim_quality, None);

        // Sem qualidade: 100 × (100+0+20)/(100+20+20) = 85,71 → mostra 86.
        let sem_qualidade = apply_quality(&plan, &item, Some(0.0), FOLGA);
        let es = sem_qualidade
            .stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some("es"))
            .expect("tem escudo");
        assert_eq!(es.text, "Energy Shield: 86");
        assert_eq!(es.orig, Some(100.0), "o valor do item fica guardado");
        assert_eq!(sem_qualidade.sim_quality, Some(0.0));

        // Voltar para a qualidade do item desliga a simulação.
        let igual = apply_quality(&plan, &item, Some(20.0), FOLGA);
        assert_eq!(igual.sim_quality, None);
        let es = igual
            .stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some("es"))
            .expect("tem escudo");
        assert_eq!(es.text, "Energy Shield: 100");
    }

    // ── o corpo da busca ──

    #[test]
    fn o_corpo_da_busca_sai_como_o_site_espera() {
        let item = parse_item(ARMADURA).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let corpo = build_search_query(&plan, Listing::Securable, None);

        assert_eq!(corpo["sort"]["price"], "asc");
        assert_eq!(corpo["query"]["status"]["option"], "securable");
        assert_eq!(
            corpo["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
            "armour.chest"
        );
        // Estados do item.
        assert_eq!(
            corpo["query"]["filters"]["misc_filters"]["filters"]["corrupted"]["option"],
            "false"
        );
        assert_eq!(
            corpo["query"]["filters"]["misc_filters"]["filters"]["mirrored"]["option"],
            "false"
        );
        assert_eq!(
            corpo["query"]["filters"]["trade_filters"]["filters"]["collapse"]["option"],
            "true"
        );
        // A defesa vai no grupo de equipamento, não na lista de mods.
        assert_eq!(
            corpo["query"]["filters"]["equipment_filters"]["filters"]["es"]["min"],
            90
        );
        // Só os pseudo-mods marcados entram na lista.
        let lista = corpo["query"]["stats"][0]["filters"]
            .as_array()
            .expect("lista de mods")
            .clone();
        assert_eq!(lista.len(), 2);
        assert_eq!(lista[0]["id"], "pseudo.pseudo_total_elemental_resistance");
        assert_eq!(lista[0]["value"]["min"], 67);
        assert_eq!(lista[0]["disabled"], false);
        assert_eq!(lista[1]["id"], "pseudo.pseudo_total_life");
        assert_eq!(lista[1]["value"]["min"], 72);
    }

    /// Os números do corpo têm de sair inteiros, não `67.0`: é o que o app em Electron manda.
    #[test]
    fn os_numeros_do_corpo_sao_inteiros() {
        let item = parse_item(ARMADURA).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let texto = build_search_query(&plan, Listing::Securable, None).to_string();
        assert!(texto.contains("\"min\":67"), "{texto}");
        assert!(!texto.contains("67.0"), "{texto}");
    }

    #[test]
    fn unico_manda_nome_e_base_no_corpo() {
        let texto = "\
Item Class: Amulets
Rarity: Unique
Astramentis
Stellar Amulet
--------
Item Level: 50
--------
+100 to all Attributes";
        let item = parse_item(texto).expect("é um item");
        let plan = build_plan(&item, &dados(), FOLGA);
        let corpo = build_search_query(&plan, Listing::Online, None);
        assert_eq!(corpo["query"]["name"], "Astramentis");
        assert_eq!(corpo["query"]["type"], "Stellar Amulet");
        assert_eq!(
            corpo["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"],
            "unique"
        );
        assert_eq!(corpo["query"]["status"]["option"], "online");
    }

    #[test]
    fn a_moeda_escolhida_entra_no_filtro_de_preco() {
        let item = parse_item(ARMADURA).expect("é um item");
        let mut plan = build_plan(&item, &dados(), FOLGA);
        // Escolha da janela vence a das configurações.
        plan.filters.currency = "divine".into();
        let corpo = build_search_query(&plan, Listing::Securable, Some("exalted"));
        assert_eq!(
            corpo["query"]["filters"]["trade_filters"]["filters"]["price"]["option"],
            "divine"
        );
        // Sem escolha na janela, vale a das configurações.
        plan.filters.currency = String::new();
        let corpo = build_search_query(&plan, Listing::Securable, Some("exalted"));
        assert_eq!(
            corpo["query"]["filters"]["trade_filters"]["filters"]["price"]["option"],
            "exalted"
        );
    }

    #[test]
    fn o_filtro_desligado_nao_entra_no_corpo() {
        let item = parse_item(ARMADURA).expect("é um item");
        let mut plan = build_plan(&item, &dados(), FOLGA);
        // O nível do item existe no plano, mas desligado.
        assert_eq!(plan.filters.ilvl.min, Some(80.0));
        let corpo = build_search_query(&plan, Listing::Securable, None);
        assert!(corpo["query"]["filters"]["type_filters"]["filters"]["ilvl"].is_null());
        // Ligando, entra.
        plan.filters.ilvl.enabled = true;
        let corpo = build_search_query(&plan, Listing::Securable, None);
        assert_eq!(
            corpo["query"]["filters"]["type_filters"]["filters"]["ilvl"]["min"],
            80
        );
    }

    /// Um raro com 2 prefixos e 1 sufixo, no texto do Ctrl+Alt+C.
    const DOIS_E_UM: &str = "\
Item Class: Body Armours
Rarity: Rare
Nome
Advanced Vest
--------
Energy Shield: 100
--------
Item Level: 80
--------
{ Prefix Modifier \"Hale\" (Tier: 2) — Life }
+80(70-89) to maximum Life
{ Prefix Modifier \"Dois\" (Tier: 1) — Life, Attribute }
+30(25-35) to maximum Life
{ Suffix Modifier \"of the Kiln\" (Tier: 3) — Elemental, Fire, Resistance }
+40(36-40)% to Fire Resistance";

    /// A quantidade de prefixos e de sufixos vem com o número do item nos dois campos, desligada (o plano do Ctrl+D);
    /// sem o cabeçalho do Ctrl+Alt+C o lado não é conhecido, e o filtro não existe.
    #[test]
    fn a_quantidade_de_prefixos_e_sufixos_vem_do_item_e_desligada() {
        let plan = build_plan(&parse_item(DOIS_E_UM).expect("é um item"), &dados(), FOLGA);
        assert!(plan.affixes.known() && plan.counts_affixes());
        assert_eq!(plan.filters.prefixes, NumFilter { enabled: false, min: Some(2.0), max: Some(2.0) });
        assert_eq!(plan.filters.suffixes, NumFilter { enabled: false, min: Some(1.0), max: Some(1.0) });
        // Desligada, não muda o corpo da busca.
        let corpo = build_search_query(&plan, Listing::Securable, None);
        assert_eq!(corpo["query"]["stats"].as_array().map(Vec::len), Some(1));
        assert!(!corpo.to_string().contains("pseudo_number_of"), "{corpo}");

        let basico = build_plan(&parse_item(ARMADURA).expect("é um item"), &dados(), FOLGA);
        assert!(!basico.affixes.known() && !basico.counts_affixes());
        assert_eq!((basico.filters.prefixes, basico.filters.suffixes), (NumFilter::default(), NumFilter::default()));
    }

    /// O "marcar tudo" do Ctrl+Alt+D liga também a quantidade de prefixos e de sufixos, com o número do item, e ela
    /// vai na busca. Só onde a janela mostra os chips: sem a contagem, no waystone, na gema e no único nada liga.
    #[test]
    fn marcar_tudo_liga_a_quantidade_de_prefixos_e_sufixos() {
        let plan = build_plan(&parse_item(DOIS_E_UM).expect("é um item"), &dados(), FOLGA);
        let mut tudo = plan.clone();
        tudo.select_all();
        assert_eq!(tudo.filters.prefixes, NumFilter { enabled: true, min: Some(2.0), max: Some(2.0) });
        assert_eq!(tudo.filters.suffixes, NumFilter { enabled: true, min: Some(1.0), max: Some(1.0) });
        let corpo = build_search_query(&tudo, Listing::Securable, None);
        let grupos = corpo["query"]["stats"].as_array().expect("os grupos");
        assert_eq!(grupos.len(), 1, "{corpo}");
        let lista = grupos[0]["filters"].as_array().expect("a lista");
        assert!(lista.contains(
            &json!({ "id": "pseudo.pseudo_number_of_prefix_mods", "value": { "min": 2, "max": 2 }, "disabled": false })
        ));
        assert!(lista.contains(
            &json!({ "id": "pseudo.pseudo_number_of_suffix_mods", "value": { "min": 1, "max": 1 }, "disabled": false })
        ));

        // O lado vazio liga igual, e vai como "não ter 1 ou mais".
        let mut sem_prefixo = plan.clone();
        sem_prefixo.affixes = AffixCount { prefixes: 0, suffixes: 1, max: 3 };
        sem_prefixo.filters.prefixes = NumFilter { enabled: false, min: Some(0.0), max: Some(0.0) };
        sem_prefixo.select_all();
        let corpo = build_search_query(&sem_prefixo, Listing::Securable, None);
        assert_eq!(
            corpo["query"]["stats"][1],
            json!({ "type": "not", "filters": [
                { "id": "pseudo.pseudo_number_of_prefix_mods", "value": { "min": 1 }, "disabled": false },
            ] })
        );

        // Onde os chips não aparecem, o "marcar tudo" não liga um filtro que o jogador não teria como desligar.
        let desligada = |mut plano: PricePlan| {
            plano.select_all();
            !plano.filters.prefixes.enabled && !plano.filters.suffixes.enabled
        };
        assert!(desligada(build_plan(&parse_item(ARMADURA).expect("é um item"), &dados(), FOLGA)));
        assert!(desligada(PricePlan { is_waystone: true, ..plan.clone() }));
        assert!(desligada(PricePlan { gem: Some("Fireball".into()), ..plan.clone() }));
        assert!(desligada(PricePlan { unique: Some(UniqueName::default()), ..plan.clone() }));
        assert!(desligada(PricePlan { mode: PriceMode::Unsupported, ..plan.clone() }));
        // Na tábua em que o plano escolheu, a escolha fica.
        assert!(desligada(PricePlan { own_choice: true, ..plan }));
    }

    /// Ligada, a quantidade vai como o pseudo-mod do site. O item sem nenhum prefixo não tem o pseudo-mod: "nenhum" e
    /// "no máximo N" vão num grupo "não" (não ter N + 1 ou mais), que aceita esse item.
    #[test]
    fn a_quantidade_de_prefixos_e_sufixos_no_corpo_da_busca() {
        let mut plan = build_plan(&parse_item(DOIS_E_UM).expect("é um item"), &dados(), FOLGA);
        let antes = build_search_query(&plan, Listing::Securable, None)["query"]["stats"][0]["filters"]
            .as_array()
            .map_or(0, Vec::len);
        plan.filters.prefixes.enabled = true;
        plan.filters.suffixes.enabled = true;
        let corpo = build_search_query(&plan, Listing::Securable, None);
        let grupos = corpo["query"]["stats"].as_array().expect("os grupos");
        assert_eq!(grupos.len(), 1, "com mínimo, tudo no grupo de sempre: {corpo}");
        let lista = grupos[0]["filters"].as_array().expect("a lista");
        assert_eq!(lista.len(), antes + 2);
        assert_eq!(
            lista[antes],
            json!({ "id": "pseudo.pseudo_number_of_prefix_mods", "value": { "min": 2, "max": 2 }, "disabled": false })
        );
        assert_eq!(
            lista[antes + 1],
            json!({ "id": "pseudo.pseudo_number_of_suffix_mods", "value": { "min": 1, "max": 1 }, "disabled": false })
        );

        // Nenhum prefixo (0 a 0) e no máximo 2 sufixos (sem mínimo): os dois no grupo "não".
        plan.filters.prefixes = NumFilter { enabled: true, min: Some(0.0), max: Some(0.0) };
        plan.filters.suffixes = NumFilter { enabled: true, min: None, max: Some(2.0) };
        let corpo = build_search_query(&plan, Listing::Securable, None);
        let grupos = corpo["query"]["stats"].as_array().expect("os grupos");
        assert_eq!(grupos[0]["filters"].as_array().map(Vec::len), Some(antes));
        assert_eq!(
            grupos[1],
            json!({ "type": "not", "filters": [
                { "id": "pseudo.pseudo_number_of_prefix_mods", "value": { "min": 1 }, "disabled": false },
                { "id": "pseudo.pseudo_number_of_suffix_mods", "value": { "min": 3 }, "disabled": false },
            ]})
        );

        // Só o mínimo: "2 ou mais". Sem número nenhum, o filtro ligado não manda nada.
        plan.filters.prefixes = NumFilter { enabled: true, min: Some(2.0), max: None };
        plan.filters.suffixes = NumFilter { enabled: true, min: None, max: None };
        let corpo = build_search_query(&plan, Listing::Securable, None);
        let grupos = corpo["query"]["stats"].as_array().expect("os grupos");
        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0]["filters"][antes]["value"], json!({ "min": 2 }));
        assert_eq!(grupos[0]["filters"].as_array().map(Vec::len), Some(antes + 1));
    }

    #[test]
    fn o_corpo_do_mercado_de_cambio() {
        let corpo = build_exchange_query(
            "chaos",
            &["exalted".to_string(), "divine".to_string()],
            Listing::Securable,
            None,
        );
        assert_eq!(corpo["engine"], "new");
        assert_eq!(corpo["query"]["status"]["option"], "online");
        assert_eq!(corpo["query"]["want"][0], "chaos");
        assert_eq!(corpo["query"]["have"][1], "divine");
        assert!(corpo["query"]["minimum"].is_null());
        assert_eq!(corpo["sort"]["have"], "asc");

        // "Qualquer" é o único que não vira "online".
        let qualquer = build_exchange_query("chaos", &[], Listing::Any, Some(5));
        assert_eq!(qualquer["query"]["status"]["option"], "any");
        assert_eq!(qualquer["query"]["minimum"], 5);
    }

    // ── achar o modificador do site (textos e ids de verdade, da lista do site de 02/12/2026) ──

    /// Um pedaço da lista de verdade do site, com as armadilhas: a versão `(Local)`, o `increased` no lugar do
    /// `reduced`, números no texto, plural, quebra de linha.
    fn site() -> PriceData {
        let grupo = |id: &str, pares: &[(&str, &str)]| RawStatGroup {
            id: id.into(),
            entries: pares
                .iter()
                .map(|(id, text)| RawStat { id: (*id).into(), text: (*text).into(), kind: String::new(), option: None })
                .collect(),
        };
        let stats = vec![
            grupo(
                "explicit",
                &[
                    ("explicit.stat_3484657501", "# to Armour (Local)"),
                    ("explicit.stat_809229260", "# to Armour"),
                    ("explicit.stat_691932474", "# to Accuracy Rating (Local)"),
                    ("explicit.stat_803737631", "# to Accuracy Rating"),
                    ("explicit.stat_210067635", "#% increased Attack Speed (Local)"),
                    ("explicit.stat_681332047", "#% increased Attack Speed"),
                    ("explicit.stat_3639275092", "#% increased Attribute Requirements"),
                    ("explicit.stat_2749595652", "#% chance for Skills to retain 40% of Glory on use"),
                    ("explicit.stat_2913235441", "When you kill a Rare monster, you gain its Modifiers for 60 seconds"),
                    ("explicit.stat_2541588185", "#% increased Duration (Charm)"),
                    ("explicit.stat_1256719186", "#% increased Duration (Flask)"),
                    ("explicit.stat_258119672", "# metre to Dodge Roll distance"),
                    ("explicit.stat_1967051901", "Loads an additional bolt"),
                    ("explicit.stat_849987426", "Allies in your Presence deal # to # added Attack Fire Damage"),
                    ("explicit.stat_3035140377", "# to Level of all Attack Skills"),
                    ("explicit.stat_2954116742|62310", "Allocates Incendiary"),
                    // Dois ids que "dobram" no mesmo texto: a dobra não escolhe nenhum.
                    ("explicit.dobra_a", "# Widget per Second"),
                    ("explicit.dobra_b", "# Widgets per Seconds"),
                ],
            ),
            grupo("implicit", &[("implicit.stat_3166002380", "Adds Ritual Altars to a Map \n# use remaining")]),
            grupo("enchant", &[("enchant.stat_210067635", "#% increased Attack Speed (Local)")]),
            grupo("sanctum", &[("sanctum.stat_1583320325", "#% increased Honour restored")]),
        ];
        PriceData::new(&stats, &[], &[])
    }

    const EXPLICITO: &[&str] = &["explicit", "fractured", "crafted", "desecrated"];

    /// O id achado para a linha num item da classe dada.
    fn achar(classe: &str, linha: &str) -> Option<LineMatch> {
        site().match_line(linha, EXPLICITO, Place::of(classe))
    }

    fn id(classe: &str, linha: &str) -> String {
        achar(classe, linha).map(|m| m.hit.id).unwrap_or_default()
    }

    #[test]
    fn defesa_de_armadura_e_ataque_de_arma_usam_a_versao_local_do_site() {
        // Defesa na peça de armadura: a do próprio item.
        assert_eq!(id("Body Armours", "+16 to Armour"), "explicit.stat_3484657501");
        assert_eq!(id("Shields", "+16 to Armour"), "explicit.stat_3484657501");
        // No cinto a armadura é global.
        assert_eq!(id("Belts", "+16 to Armour"), "explicit.stat_809229260");
        // Na arma, velocidade de ataque e precisão são do item.
        assert_eq!(id("Bows", "5% increased Attack Speed"), "explicit.stat_210067635");
        assert_eq!(id("Quarterstaves", "+16 to Accuracy Rating"), "explicit.stat_691932474");
        // Na luva e na aljava são globais, e no anel também.
        assert_eq!(id("Gloves", "5% increased Attack Speed"), "explicit.stat_681332047");
        assert_eq!(id("Gloves", "+16 to Accuracy Rating"), "explicit.stat_803737631");
        assert_eq!(id("Quivers", "5% increased Attack Speed"), "explicit.stat_681332047");
        assert_eq!(id("Rings", "+16 to Accuracy Rating"), "explicit.stat_803737631");
        // A melhoria de qualidade da arma também é local.
        let melhoria = site().match_line("7% increased Attack Speed", &["enchant", "explicit"], Place::of("Quarterstaves"));
        assert_eq!(melhoria.map(|m| m.hit.id).as_deref(), Some("enchant.stat_210067635"));
    }

    #[test]
    fn reduced_vira_increased_com_o_sinal_trocado_na_busca() {
        let achado = achar("Bows", "35% reduced Attribute Requirements").expect("o site tem a versão increased");
        assert_eq!(achado.hit.id, "explicit.stat_3639275092");
        assert!(achado.negated);
        assert_eq!(achado.values, vec![35.0]);

        // Na busca, "pelo menos 31% reduced" vira "no máximo -31% increased".
        let plano = PricePlan {
            stats: vec![StatFilter {
                trade_id: achado.hit.id,
                kind: StatKind::Stat,
                text: "35% reduced Attribute Requirements".into(),
                value: Some(35.0),
                min: Some(31.0),
                enabled: true,
                negated: true,
                ..StatFilter::default()
            }],
            ..PricePlan::default()
        };
        let corpo = build_search_query(&plano, Listing::Securable, None);
        let filtro = &corpo["query"]["stats"][0]["filters"][0]["value"];
        assert_eq!(filtro["max"], -31);
        assert!(filtro["min"].is_null(), "sem máximo do jogador, sem mínimo no site: {filtro}");
    }

    #[test]
    fn numero_escrito_no_texto_do_site_fica_no_lugar() {
        let gloria = achar("Amulets", "20% chance for Skills to retain 40% of Glory on use").expect("acha");
        assert_eq!(gloria.hit.id, "explicit.stat_2749595652");
        assert_eq!(gloria.values, vec![20.0], "o 40 é do texto, não do item");
        let unico = achar("Belts", "When you kill a Rare monster, you gain its Modifiers for 60 seconds").expect("acha");
        assert_eq!(unico.hit.id, "explicit.stat_2913235441");
        assert!(unico.values.is_empty());
    }

    #[test]
    fn qualificador_de_patua_frasco_e_numero_melhorado() {
        assert_eq!(id("Charms", "21% increased Duration"), "explicit.stat_2541588185");
        assert_eq!(id("Life Flasks", "21% increased Duration"), "explicit.stat_1256719186");
        // `+4(3)`: o valor de agora, sem o de antes da melhoria.
        let melhorado = achar("Crossbows", "+4(3) to Level of all Attack Skills").expect("acha");
        assert_eq!((melhorado.hit.id.as_str(), melhorado.values.as_slice()), ("explicit.stat_3035140377", &[4.0][..]));
    }

    #[test]
    fn plural_an_additional_e_added_so_quando_da_um_id_so() {
        assert_eq!(id("Boots", "+0.1 metres to Dodge Roll distance"), "explicit.stat_258119672");
        let dois = achar("Crossbows", "Loads 2 additional bolts").expect("acha");
        assert_eq!((dois.hit.id.as_str(), dois.values.as_slice()), ("explicit.stat_1967051901", &[2.0][..]));
        assert_eq!(
            id("Sceptres", "Allies in your Presence deal 9 to 13 additional Attack Fire Damage"),
            "explicit.stat_849987426"
        );
        assert_eq!(achar("Rings", "3 Widgets per Second"), None, "dois ids no mesmo texto dobrado: nenhum");
        assert_eq!(achar("Rings", "+16 to Frobnication"), None);
    }

    #[test]
    fn duas_linhas_do_item_juntas_e_os_grupos_de_reliquia_e_megalomaniac() {
        let tablet = parse_item(
            "Item Class: Tablet\nRarity: Magic\nRitual Tablet\n--------\nItem Level: 80\n--------\n\
             { Implicit Modifier }\nAdds Ritual Altars to a Map\n10 uses remaining\n--------\n",
        )
        .expect("é item");
        let plano = build_plan(&tablet, &site(), FOLGA);
        assert!(plano.unmatched.is_empty(), "{:?}", plano.unmatched);
        let altar = plano.stats.iter().find(|s| s.trade_id == "implicit.stat_3166002380").expect("as duas linhas juntas");
        assert_eq!((altar.text.as_str(), altar.value), ("Adds Ritual Altars to a Map\n10 uses remaining", Some(10.0)));

        let reliquia = parse_item(
            "Item Class: Relics\nRarity: Magic\nUrn Relic\n--------\nItem Level: 64\n--------\n9% increased Honour restored\n",
        )
        .expect("é item");
        let plano = build_plan(&reliquia, &site(), FOLGA);
        assert_eq!(plano.stats.iter().map(|s| s.trade_id.as_str()).collect::<Vec<_>>(), ["sanctum.stat_1583320325"]);

        let joia = parse_item(
            "Item Class: Jewels\nRarity: Unique\nMegalomaniac\nDiamond\n--------\nItem Level: 79\n--------\n\
             { Enhancement }\nAllocates Incendiary() — Unscalable Value\n",
        )
        .expect("é item");
        let plano = build_plan(&joia, &site(), FOLGA);
        assert!(plano.unmatched.is_empty(), "{:?}", plano.unmatched);
        assert!(plano.stats.iter().any(|s| s.trade_id == "explicit.stat_2954116742|62310"));
    }
}
