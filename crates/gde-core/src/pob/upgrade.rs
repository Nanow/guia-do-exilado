//! A busca de upgrades (Fase C5 de `docs/PLANO_COMPARADOR_POB2.md`): a regra, sem rede nem PoB2.
//!
//! O caminho inteiro é: o motor calcula os pesos do slot ([`TradeWeights`], `gde-pob`); [`build_search`] monta a busca
//! anônima que vai ao site público; o lote do `gde-net` baixa as páginas; cada anúncio vira texto de item
//! ([`crate::pob::trade::listing_from_fetch`]) e volta ao motor, que diz o antes e depois; [`sort_candidates`] ordena.
//!
//! - **Sem login:** o site público recusa o grupo de pesos do PoB2 como "complexo demais" (medido em 05/12/2026), então
//!   a busca vai com um grupo de **contagem** ([`Group::Count`]) com os [`ANON_MODS`] modificadores de maior ganho, como
//!   a PR do `upstream` fazia, e com o filtro de requisitos ([`Requirements`]: só o que a build consegue vestir). Quem
//!   ordena de verdade é a simulação de cada anúncio no PoB2.
//! - **O que o jogador exige** ([`Required`], escolhido na tela pela lista do [`super::wanted`]) vai num grupo à parte:
//!   todos, ou pelo menos N deles. O Guia nunca afrouxa esse grupo sozinho.
//! - **O atributo que o item de hoje garante** ([`attribute_needs`]): sem ele, a build deixaria de atender o requisito de
//!   outro item ou de uma gema, e todo anúncio sairia "piora". O total do atributo vai num grupo "todos", junto com o que
//!   o jogador exigiu ou à parte ([`UpgradeFilters::needed`]).
//! - **O que o jogador proíbe** vai no grupo "não". Com muito filtro junto, o site recusa a busca sem login até depois do
//!   corte; aí ela sai sem esse grupo ([`without_forbidden`]), e o próprio Guia tira os anúncios que têm o proibido.
//! - **Encaixes vazios** ([`UpgradeFilters::sockets`]): o filtro do site conta todos, inclusive os que já têm runa (medido
//!   em 14/12/2026: de 100 botas com os modificadores de uma build, 83 vieram cheias). Quem confere os vazios é o Guia, em
//!   cada anúncio ([`crate::pob::trade::TradeListing::empty_sockets`]), e o lote repõe os que não servem.
//! - **Orçamento:** no máximo [`MAX_FILTERS`] filtros (o `MAX_FILTERS` do `TradeQueryGenerator` do PoB2), contando
//!   categoria, raridade, requisitos, preço e os modificadores exigidos ou proibidos. Se o site ainda disser que a busca
//!   é complexa demais ([`is_complex`]), [`shrink`] corta o grupo pela metade, **uma vez só**.
//! - **Ajuste:** com menos de uma página de anúncios, [`loosen`] baixa o mínimo do grupo pela metade, no máximo
//!   [`MAX_ADJUST`] vezes.
//! - **Lote:** [`DEFAULT_PAGES`] páginas de [`PAGE_SIZE`] anúncios, no máximo [`MAX_PAGES`]; o anúncio que não serve é
//!   reposto com as páginas seguintes da mesma busca, até os 100 que o site devolve.
//!
//! A ideia de buscar com os pesos do PoB2 e simular cada anúncio na build é a da PR #2 do `upstream` (o "Comparador PoB2");
//! a conta dos pesos é a do próprio PoB2 (créditos em `NOTICE.md`).

use serde_json::{json, Value};

use crate::config::Listing;
use crate::i18n::UiLang;
use crate::pob::trade::{ListingPrice, TradeListing, TradeWeights};
use crate::pob::verdict::{Attr, Band, SlotVerdict};
use crate::price::check::{num, CurrencyValues};

/// Páginas de fábrica (cada uma, um pedido de anúncios).
pub const DEFAULT_PAGES: u8 = 3;
/// O máximo de páginas que a tela deixa escolher.
pub const MAX_PAGES: u8 = 5;
/// Anúncios por página (o máximo que o `fetch` do site aceita num pedido).
pub const PAGE_SIZE: usize = 10;
/// Filtros por busca, como o PoB2 (`MAX_FILTERS` de `Classes/TradeQueryGenerator.lua`).
pub const MAX_FILTERS: usize = 35;
/// Abaixo disto, cortar o grupo de pesos não ajuda mais.
pub const MIN_FILTERS: usize = 6;
/// Buscas de ajuste do peso, no máximo.
pub const MAX_ADJUST: u8 = 2;
/// Modificadores por busca sem login: os 12 de maior ganho, como a PR do `upstream`. Medido no site em 05/12/2026: sem
/// login, o grupo de pesos é recusado como "complexo demais" até com 6 modificadores; o de contagem com 12, mais
/// categoria, raridade, preço e os três atributos (18 filtros), passa.
pub const ANON_MODS: usize = 12;
/// No grupo de contagem, quantos modificadores o item precisa ter (o mesmo da PR do `upstream`).
pub const COUNT_MIN: usize = 3;

/// Abaixo deste nível de personagem, a busca também limita o nível exigido pelo item (os itens mais altos pedem perto
/// de 80; acima disso, o filtro só gastaria orçamento).
pub const LEVEL_FILTER_BELOW: u32 = 80;

/// O que a build tem para vestir o item: a busca só traz o que ela atende (o filtro de requisitos do site).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Requirements {
    pub level: u32,
    pub str: f64,
    pub dex: f64,
    pub int: f64,
}

/// As categorias do site em que nenhum item pede atributo, só nível. O site tira da busca todo item sem requisito de
/// atributo assim que ela leva um limite de atributo, qualquer que seja; nelas, então, ela vai só com o nível (medido em
/// 15/12/2026, na Conquerors of Wraeclast: 10.000 amuletos sem o filtro, 0 com Força, Destreza e Inteligência até 100, e 0
/// também nos anéis, cintos e aljavas).
const NO_ATTRIBUTE_REQ: [&str; 4] = ["accessory.amulet", "accessory.ring", "accessory.belt", "armour.quiver"];

impl Requirements {
    /// Os filtros do site (`req_filters`) para a categoria: atributos com o que a build tem (fora das
    /// [`NO_ATTRIBUTE_REQ`]), e o nível só abaixo de [`LEVEL_FILTER_BELOW`].
    fn filters(self, category: &str) -> serde_json::Map<String, Value> {
        let mut out = serde_json::Map::new();
        if self.level > 0 && self.level < LEVEL_FILTER_BELOW {
            out.insert("lvl".into(), json!({ "max": self.level }));
        }
        if NO_ATTRIBUTE_REQ.contains(&category) {
            return out;
        }
        for (key, value) in [("str", self.str), ("dex", self.dex), ("int", self.int)] {
            if value.is_finite() && value >= 0.0 {
                out.insert(key.into(), json!({ "max": value.floor() }));
            }
        }
        out
    }
}

/// Um atributo que o item novo precisa dar, porque o item de hoje o garante à build: sem ele, ela deixa de atender o
/// requisito de outro item ou de uma gema ([`attribute_needs`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AttrNeed {
    pub attr: Attr,
    /// O mínimo no total do atributo no item (o site soma o "a todos os atributos", o implícito e a runa).
    pub min: f64,
    /// O que a build tem com o slot vazio e o maior requisito dos outros itens e das gemas.
    pub have: f64,
    pub need: f64,
}

/// Quanto de cada atributo o item novo precisa dar para a build continuar atendendo os requisitos que o item de hoje
/// garante: o que falta com o slot vazio, menos o que já faltava com ele (o veredito só acusa o requisito que fica pior,
/// como em [`crate::pob::verdict`]). Só os que faltam, arredondados para cima.
///
/// O mínimo é o valor do item, sem o aumento em % que a build tenha no atributo: com ele, pede um pouco a mais do que
/// precisa. O requisito do próprio item novo continua com o filtro de requisitos ([`Requirements`]).
pub fn attribute_needs(weights: &TradeWeights) -> Vec<AttrNeed> {
    weights
        .attributes
        .iter()
        .filter_map(|a| {
            let missing_now = (a.need - a.have).max(0.0);
            let min = (a.need_without - a.have_without - missing_now).ceil();
            (min.is_finite() && min > 0.0).then_some(AttrNeed { attr: a.attr, min, have: a.have_without, need: a.need_without })
        })
        .collect()
}

/// Como os modificadores vão na busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Group {
    /// O grupo de pesos: o site soma o peso de cada modificador e ordena pela soma (como o PoB2 faz logado). Sem login,
    /// o site recusa (medido em 05/12/2026); fica para quando houver busca com conta.
    Weight,
    /// O grupo de contagem: o item precisa ter [`COUNT_MIN`] dos modificadores, e o site ordena pelo de maior ganho. É o
    /// que a busca anônima usa; quem ordena de verdade é a simulação no PoB2.
    #[default]
    Count,
}

/// Os slots que a busca oferece, pelo nome e na ordem do PoB2. Frascos, patuás e joias ficam para depois.
///
/// As armas são as do conjunto de armas escolhido na tela (de fábrica, o das contas do PoB2), e o motor troca `Weapon 1`
/// pelo nome dela nele (`Weapon 1 Swap`). A categoria da busca sai do item que está na mão
/// (uma varinha busca varinhas; um escudo, escudos), e a mão vazia não tem busca: sem item, o PoB2 faria a conta com uma
/// joia no lugar da arma.
pub const SLOTS: [&str; 10] =
    ["Weapon 1", "Weapon 2", "Helmet", "Body Armour", "Gloves", "Boots", "Amulet", "Ring 1", "Ring 2", "Belt"];

/// O slot que a busca abre de fábrica.
pub const DEFAULT_SLOT: &str = "Helmet";

/// O slot do PoB2 onde entra um item desta classe (a linha `Item Class:` do jogo, em inglês). Anel vai para o `Ring 1`;
/// arma (a armadilha inclusive, que é de duas mãos), para a `Weapon 1`; escudo, broquel, foco e aljava, para a `Weapon 2`. O motor ainda troca de mão a arma que só
/// cabe na outra, ou que cabe nas duas e tem um item do mesmo tipo na outra (o cetro na mão do cetro).
pub fn slot_of_class(class: &str) -> Option<&'static str> {
    Some(match class {
        "Helmets" => "Helmet",
        "Body Armours" => "Body Armour",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Amulets" => "Amulet",
        "Rings" => "Ring 1",
        "Belts" => "Belt",
        "Wands" | "Sceptres" | "Staves" | "Bows" | "Crossbows" | "One Hand Maces" | "Two Hand Maces" | "Quarterstaves"
        | "Spears" | "Flails" | "Daggers" | "Claws" | "One Hand Swords" | "Two Hand Swords" | "One Hand Axes"
        | "Two Hand Axes" | "Talismans" | "Traps" => "Weapon 1",
        // `Shields` era a classe única até a 0.5; a 1.0 a dividiu em três.
        "Shields" | "Tower Shields" | "Crest Shields" | "Targes" | "Bucklers" | "Foci" | "Quivers" => "Weapon 2",
        _ => return None,
    })
}

/// O slot como a lista da busca o mostra: o do segundo ou do terceiro conjunto de armas vira o do primeiro (`Weapon 1 Swap`
/// e `Weapon 1 Set 3` → `Weapon 1`), porque o conjunto se escolhe à parte.
pub fn menu_slot(slot: &str) -> &str {
    super::weapon_set_of(slot).0
}

/// Como ordenar os candidatos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// A melhor faixa primeiro e, nela, a maior nota (como o card escolhe o slot).
    #[default]
    Gain,
    /// A nota dividida pelo preço, só entre os que melhoram a build e têm preço.
    GainPerPrice,
    /// O mais barato primeiro.
    Price,
    /// A maior mudança do dano.
    Dps,
    /// A maior mudança da defesa.
    Ehp,
}

impl Sort {
    pub const ALL: [Self; 5] = [Self::Gain, Self::GainPerPrice, Self::Price, Self::Dps, Self::Ehp];

    /// A chave do texto (`pob.trade.sort.*`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::Gain => "pob.trade.sort.gain",
            Self::GainPerPrice => "pob.trade.sort.gainPrice",
            Self::Price => "pob.trade.sort.price",
            Self::Dps => "pob.trade.sort.dps",
            Self::Ehp => "pob.trade.sort.ehp",
        }
    }
}

/// A moeda do preço máximo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PriceUnit {
    #[default]
    Exalted,
    Divine,
    Chaos,
}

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

/// Um modificador que o item precisa ter, ou não pode ter, já como o filtro do site ([`super::wanted::on_site`]).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Required {
    pub id: String,
    /// O mesmo modificador com outro id (o explícito de um total): sai do grupo do PoB2 junto com ele.
    pub same: Option<String>,
    pub min: Option<f64>,
    /// No modificador que o site guarda com o sentido trocado ("reduced" é um "increased" negativo).
    pub max: Option<f64>,
}

impl Required {
    /// O filtro da busca. O `value` vai sempre, mesmo vazio: é por ele que [`is_mod_group`] separa este grupo do do PoB2.
    fn filter(&self) -> Value {
        let mut value = serde_json::Map::new();
        for (key, limit) in [("min", self.min), ("max", self.max)] {
            if let Some(limit) = limit.filter(|limit| limit.is_finite()) {
                value.insert(key.into(), json!(limit));
            }
        }
        json!({ "id": self.id, "value": value })
    }

    fn is(&self, id: &str) -> bool {
        self.id == id || self.same.as_deref() == Some(id)
    }
}

/// O que o jogador escolheu na tela.
#[derive(Debug, Clone, PartialEq)]
pub struct UpgradeFilters {
    pub listing: Listing,
    /// Preço máximo, na moeda [`UpgradeFilters::unit`]. `None` (ou zero) é sem limite.
    pub max_price: Option<f64>,
    pub unit: PriceUnit,
    /// Quantas páginas baixar (1 a [`MAX_PAGES`]).
    pub pages: u8,
    /// O que o item precisa ter, escolhido pelo jogador.
    pub required: Vec<Required>,
    /// Quantos dos exigidos bastam; `None` (ou a quantidade toda) pede todos.
    pub at_least: Option<usize>,
    /// O que o item não pode ter, seja qual for o valor (o grupo "não" do site).
    pub forbidden: Vec<Required>,
    /// Os atributos que a build precisa do item ([`attribute_needs`]), já como filtro do site. Vão sempre todos, mesmo
    /// quando o jogador pediu "pelo menos N" dos dele.
    pub needed: Vec<Required>,
    /// Quantos encaixes de runa vazios o item precisa ter; `None` (ou zero), tanto faz.
    pub sockets: Option<u32>,
    /// Sem os itens espelhados.
    pub no_mirrored: bool,
    /// Quantos modificadores, no máximo, vão no grupo (além do orçamento de [`MAX_FILTERS`]).
    pub max_mods: usize,
    pub group: Group,
    /// O que a build tem para vestir o item; `None`, sem filtro de requisitos.
    pub requirements: Option<Requirements>,
}

impl Default for UpgradeFilters {
    fn default() -> Self {
        Self {
            listing: Listing::Securable,
            max_price: None,
            unit: PriceUnit::Exalted,
            pages: DEFAULT_PAGES,
            required: Vec::new(),
            at_least: None,
            forbidden: Vec::new(),
            needed: Vec::new(),
            sockets: None,
            no_mirrored: false,
            max_mods: ANON_MODS,
            group: Group::Count,
            requirements: None,
        }
    }
}

impl UpgradeFilters {
    /// As páginas dentro do limite.
    pub fn pages(&self) -> u8 {
        self.pages.clamp(1, MAX_PAGES)
    }

    fn price(&self) -> Option<f64> {
        self.max_price.filter(|price| price.is_finite() && *price > 0.0)
    }
}

/// A busca anônima que vai ao site (o corpo do `POST /api/trade2/search`), a partir dos pesos do PoB2.
///
/// Os filtros de tipo vêm da busca que o PoB2 montou (a categoria e "não único", ou os especiais de certos itens); a
/// situação do anúncio, o preço e os grupos de modificadores são os da tela. O grupo de pesos leva os modificadores com
/// ganho, na ordem do PoB2 (o maior ganho primeiro), até o orçamento de [`MAX_FILTERS`]. `None` quando não sobra
/// modificador nenhum para buscar.
pub fn build_search(weights: &TradeWeights, filters: &UpgradeFilters) -> Option<Value> {
    let mut query = weights
        .query
        .as_ref()
        .and_then(|body| body.get("query"))
        .filter(|query| query.is_object())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !query.get("filters").is_some_and(Value::is_object) {
        query["filters"] = json!({
            "type_filters": { "filters": {
                "category": { "option": weights.category },
                "rarity": { "option": "nonunique" },
            } }
        });
    }
    let price = filters.price();
    if let Some(req) = filters.requirements {
        // A categoria que vai ao site: a da busca do PoB2 ou, sem ela, a do slot.
        let category = query
            .pointer("/filters/type_filters/filters/category/option")
            .and_then(Value::as_str)
            .unwrap_or(&weights.category)
            .to_owned();
        let list = req.filters(&category);
        if !list.is_empty() {
            query["filters"]["req_filters"] = json!({ "filters": list });
        }
    }
    if filters.no_mirrored {
        *place(&mut query, &["filters", "misc_filters", "filters", "mirrored"]) = json!({ "option": "false" });
    }
    if let Some(sockets) = filters.sockets.filter(|n| *n > 0) {
        *place(&mut query, &["filters", "equipment_filters", "filters", "rune_sockets"]) = json!({ "min": sockets });
    }
    let fixed = count_filters(&query["filters"]) + usize::from(price.is_some());
    let extra = fixed + filters.required.len() + filters.forbidden.len() + filters.needed.len();
    let room = MAX_FILTERS.saturating_sub(extra).min(filters.max_mods.max(1));
    let weighted: Vec<Value> = weights
        .mods
        .iter()
        .filter(|m| !m.id.is_empty() && m.weight.is_finite() && m.weight != 0.0 && m.gain.is_finite() && m.gain > 0.0)
        .filter(|m| {
            !filters.required.iter().chain(&filters.forbidden).chain(&filters.needed).any(|asked| asked.is(&m.id))
        })
        .take(room)
        .map(|m| match filters.group {
            Group::Weight => json!({ "id": m.id, "value": { "weight": m.weight } }),
            Group::Count => json!({ "id": m.id }),
        })
        .collect();
    if weighted.is_empty() && filters.required.is_empty() {
        return None;
    }

    let mut stats = Vec::new();
    let mut sort = json!({ "price": "asc" });
    if !weighted.is_empty() {
        match filters.group {
            Group::Weight => {
                let mut group = json!({ "type": "weight", "filters": weighted });
                if weights.min_weight.is_finite() && weights.min_weight > 0.0 {
                    group["value"] = json!({ "min": weights.min_weight });
                }
                stats.push(group);
                sort = json!({ "statgroup.0": "desc" });
            }
            Group::Count => {
                // O site ordena pelo modificador de maior ganho (o primeiro explícito, como a PR).
                let top = weighted
                    .iter()
                    .filter_map(|f| f["id"].as_str())
                    .find(|id| id.starts_with("explicit."))
                    .or_else(|| weighted[0]["id"].as_str())
                    .unwrap_or_default()
                    .to_owned();
                let min = COUNT_MIN.min(weighted.len());
                stats.push(json!({ "type": "count", "value": { "min": min }, "filters": weighted }));
                sort = json!({ format!("stat.{top}"): "desc" });
            }
        }
    }
    // Sempre depois do grupo do PoB2: a ordem por peso conta os grupos pela posição (`statgroup.0`). Os atributos que a
    // build precisa entram no "todos" do jogador ou, com o "pelo menos N" dele, num "todos" à parte.
    let mut all: Vec<Value> = Vec::new();
    if !filters.required.is_empty() {
        let list: Vec<Value> = filters.required.iter().map(Required::filter).collect();
        match filters.at_least.filter(|n| (1..list.len()).contains(n)) {
            Some(min) => stats.push(json!({ "type": "count", "value": { "min": min }, "filters": list })),
            None => all = list,
        }
    }
    all.extend(filters.needed.iter().map(Required::filter));
    if !all.is_empty() {
        stats.push(json!({ "type": "and", "filters": all }));
    }
    if !filters.forbidden.is_empty() {
        let list: Vec<Value> = filters.forbidden.iter().map(|banned| json!({ "id": banned.id })).collect();
        stats.push(json!({ "type": "not", "filters": list }));
    }
    query["stats"] = Value::Array(stats);
    query["status"] = json!({ "option": filters.listing.option() });
    if let Some(max) = price {
        query["filters"]["trade_filters"] = json!({
            "filters": { "price": { "option": filters.unit.option(), "max": max } }
        });
    }
    Some(json!({ "query": query, "sort": sort }))
}

/// Quantos filtros um bloco `filters` da busca tem (`type_filters.filters.category`, `...rarity`...).
fn count_filters(filters: &Value) -> usize {
    filters
        .as_object()
        .map(|groups| {
            groups
                .values()
                .filter_map(|group| group.get("filters").and_then(Value::as_object))
                .map(serde_json::Map::len)
                .sum()
        })
        .unwrap_or(0)
}

/// O grupo dos modificadores do PoB2 na busca (de pesos ou de contagem), se ela tem. O que o jogador exigiu fica de fora,
/// mesmo quando também é um grupo de contagem ("pelo menos 2 dos 3").
fn mod_group(query: &Value) -> Option<&Value> {
    query.get("stats")?.as_array()?.iter().find(|group| is_mod_group(group))
}

fn mod_group_mut(body: &mut Value) -> Option<&mut Value> {
    body.get_mut("query")?.get_mut("stats")?.as_array_mut()?.iter_mut().find(|group| is_mod_group(group))
}

fn is_mod_group(group: &Value) -> bool {
    match group.get("type").and_then(Value::as_str) {
        Some("weight") => true,
        // Na contagem, o do PoB2 vai só com os ids; o dos exigidos, com o valor de cada um ([`Required::filter`]).
        Some("count") => group.pointer("/filters/0/value").is_none(),
        _ => false,
    }
}

/// Quantos modificadores o grupo da busca (de pesos ou de contagem) leva.
pub fn weighted_count(body: &Value) -> usize {
    body.get("query")
        .and_then(mod_group)
        .and_then(|group| group.get("filters"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

/// O site recusou a busca por ser complexa demais? (A mensagem é do site, em inglês; as palavras são as que a PR do
/// `upstream` viu.)
pub fn is_complex(message: &str) -> bool {
    let message = message.to_lowercase();
    ["complex", "too many", "exceeds"].iter().any(|word| message.contains(word))
}

/// A mesma busca com metade dos modificadores do grupo (os de maior ganho ficam). No grupo de pesos, o mínimo baixa na
/// mesma proporção; no de contagem, fica. `None` se o grupo já está em [`MIN_FILTERS`] ou menos.
pub fn shrink(body: &Value) -> Option<Value> {
    let mut next = body.clone();
    let group = mod_group_mut(&mut next)?;
    let weight = group.get("type").and_then(Value::as_str) == Some("weight");
    let list = group.get_mut("filters")?.as_array_mut()?;
    let before = list.len();
    if before <= MIN_FILTERS {
        return None;
    }
    let after = (before / 2).max(MIN_FILTERS);
    list.truncate(after);
    if !weight {
        return Some(next);
    }
    if let Some(min) = group.pointer_mut("/value/min") {
        if let Some(value) = min.as_f64() {
            *min = json!(value * after as f64 / before as f64);
        }
    }
    Some(next)
}

/// A mesma busca sem o grupo do que o jogador proibiu, para quando o site a acha complexa demais mesmo depois do
/// [`shrink`]: com muitos no "pelo menos N", um proibido a mais já não passa sem login (medido em 14/12/2026). Quem chama
/// precisa tirar os anúncios que têm o proibido. `None` se não há o que tirar.
pub fn without_forbidden(body: &Value) -> Option<Value> {
    let mut next = body.clone();
    let stats = next.get_mut("query")?.get_mut("stats")?.as_array_mut()?;
    let before = stats.len();
    stats.retain(|group| group.get("type").and_then(Value::as_str) != Some("not"));
    (stats.len() < before).then_some(next)
}

/// A mesma busca com o mínimo do grupo pela metade (para achar mais anúncios): no grupo de pesos, a soma; no de
/// contagem, quantos modificadores o item precisa ter (no mínimo 1). `None` se não há o que baixar.
pub fn loosen(body: &Value) -> Option<Value> {
    let mut next = body.clone();
    let group = mod_group_mut(&mut next)?;
    if group.get("type").and_then(Value::as_str) == Some("count") {
        let min = group.pointer_mut("/value/min")?;
        let value = min.as_u64().filter(|value| *value > 1)?;
        *min = json!(value / 2);
        return Some(next);
    }
    let min = group.pointer_mut("/value/min")?;
    let value = min.as_f64().filter(|value| *value > 0.0)?;
    *min = json!(value / 2.0);
    Some(next)
}

// ─────────────────────────── o anúncio na tela ───────────────────────────

/// A raridade, o nome e a base do item, pelas primeiras linhas do texto (`Rarity:`, nome, base). O item mágico vem sem
/// base separada (o nome junta prefixo, base e sufixo): `base` é `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ItemHead {
    pub rarity: String,
    pub name: String,
    pub base: Option<String>,
}

impl ItemHead {
    pub fn read(item_text: &str) -> Self {
        let mut lines = item_text.lines().map(str::trim).skip_while(|line| !line.starts_with("Rarity:"));
        let rarity = lines.next().and_then(|line| line.strip_prefix("Rarity:")).unwrap_or_default().trim().to_owned();
        let first = lines.next().filter(|line| !line.starts_with("---")).unwrap_or_default().to_owned();
        let second = lines.next().filter(|line| !line.starts_with("---")).map(str::to_owned);
        match (rarity.as_str(), second) {
            ("Rare" | "Unique", Some(base)) => Self { rarity, name: first, base: Some(base) },
            ("Normal", _) => Self { rarity, name: first.clone(), base: Some(first) },
            _ => Self { rarity, name: first, base: None },
        }
    }
}

/// O preço como o anúncio pede: `12 ex`, `1,5 div`, `40 c` (outra moeda, pelo id do site).
pub fn price_text(price: &ListingPrice, lang: UiLang) -> String {
    let unit = match price.currency.as_str() {
        "exalted" => "ex",
        "divine" => "div",
        "chaos" => "c",
        other => other,
    };
    format!("{} {unit}", num(price.amount, lang))
}

/// A busca que acha este anúncio no site, para o "Comprar por" abrir (no molde do `build_exact_search_url` do
/// `upstream`): a mesma busca que o achou (`search`, a que foi ao site) mais a conta do vendedor. No grupo de pesos, com a
/// soma que o site deu ao item, a soma fica numa janela de ±1; sem isso (a busca sem login, de contagem), entram a base,
/// o nome do único, o preço exato e o nível do item. A situação vira "qualquer": o anúncio de quem saiu do jogo aparece
/// marcado, em vez de sumir. `category` é a do slot, para quando `search` não é uma busca.
pub fn listing_search(search: &Value, listing: &TradeListing, category: &str) -> Value {
    let mut body = match search.get("query") {
        Some(query) if query.is_object() => search.clone(),
        _ => json!({
            "query": { "stats": [], "filters": { "type_filters": { "filters": { "category": { "option": category } } } } },
            "sort": { "price": "asc" },
        }),
    };
    let weight = listing.weight_sum.filter(|w| w.is_finite() && *w > 0.0);
    let windowed = match (weight, mod_group_mut(&mut body)) {
        (Some(w), Some(group)) if group.get("type").and_then(Value::as_str) == Some("weight") => {
            group["value"] = json!({ "min": (w * 10.0).floor() / 10.0 - 1.0, "max": (w * 10.0).round() / 10.0 + 1.0 });
            true
        }
        _ => false,
    };
    *place(&mut body, &["query", "status"]) = json!({ "option": "any" });
    let account = listing.seller.account.trim();
    if !account.is_empty() {
        *place(&mut body, &["query", "filters", "trade_filters", "filters", "account"]) = json!({ "input": account });
    }
    if windowed {
        return body;
    }
    let head = ItemHead::read(&listing.item_text);
    if let Some(base) = head.base {
        if head.rarity == "Unique" {
            *place(&mut body, &["query", "name"]) = json!(head.name);
        }
        *place(&mut body, &["query", "type"]) = json!(base);
    }
    if let Some(price) = &listing.price {
        *place(&mut body, &["query", "filters", "trade_filters", "filters", "price"]) =
            json!({ "option": price.currency, "min": price.amount, "max": price.amount });
    }
    if let Some(level) = item_level(&listing.item_text) {
        *place(&mut body, &["query", "filters", "type_filters", "filters", "ilvl"]) = json!({ "min": level, "max": level });
    }
    body
}

/// O lugar `keys` dentro de `value`, criando os objetos que faltam (o que não é objeto no caminho vira um).
fn place<'a>(mut at: &'a mut Value, keys: &[&str]) -> &'a mut Value {
    for key in keys {
        if !at.is_object() {
            *at = json!({});
        }
        at = &mut at[*key];
    }
    at
}

/// O nível do item, pela linha `Item Level:` do texto.
fn item_level(item_text: &str) -> Option<u32> {
    item_text.lines().find_map(|line| line.trim().strip_prefix("Item Level:")?.trim().parse().ok())
}

// ─────────────────────────── os candidatos ───────────────────────────

/// Um anúncio já simulado na build.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub listing: TradeListing,
    /// O veredito no slot buscado; `None` se o PoB2 não leu o item.
    pub verdict: Option<SlotVerdict>,
    /// O preço em Divine, pelos preços do poe.ninja; `None` sem preço ou com moeda sem valor conhecido.
    pub price_div: Option<f64>,
}

impl Candidate {
    pub fn new(listing: TradeListing, verdict: Option<SlotVerdict>, values: &CurrencyValues) -> Self {
        let price_div = listing.price.as_ref().and_then(|price| values.to_div(&price.currency, price.amount));
        Self { listing, verdict, price_div }
    }

    pub fn band(&self) -> Option<Band> {
        self.verdict.as_ref().map(|verdict| verdict.band)
    }

    /// A nota do veredito (a mesma que escolhe o slot do card).
    pub fn score(&self) -> Option<f64> {
        self.verdict.as_ref().map(|verdict| verdict.score).filter(|score| score.is_finite())
    }

    /// Para que lado o anúncio conta nas contagens da tela.
    pub fn side(&self) -> Side {
        match (self.band(), self.score()) {
            (Some(Band::Better), _) => Side::Better,
            (Some(Band::Tradeoff), Some(score)) if score > 0.0 => Side::Better,
            (Some(Band::Same), _) => Side::Same,
            (Some(_), _) => Side::Worse,
            (None, _) => Side::Unread,
        }
    }

    /// Só para quem melhora a build e tem preço.
    fn gain_per_price(&self) -> Option<f64> {
        if self.side() != Side::Better {
            return None;
        }
        let score = self.score().filter(|score| *score > 0.0)?;
        let price = self.price_div.filter(|price| price.is_finite() && *price > 0.0)?;
        Some(score / price)
    }
}

/// Para que lado um anúncio conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Better,
    Same,
    Worse,
    /// O PoB2 não leu o item.
    Unread,
}

/// Quantos anúncios caem em cada lado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub better: usize,
    pub same: usize,
    pub worse: usize,
    pub unread: usize,
}

pub fn counts<'a>(list: impl IntoIterator<Item = &'a Candidate>) -> Counts {
    let mut out = Counts::default();
    for candidate in list {
        match candidate.side() {
            Side::Better => out.better += 1,
            Side::Same => out.same += 1,
            Side::Worse => out.worse += 1,
            Side::Unread => out.unread += 1,
        }
    }
    out
}

/// Ordena os candidatos. Quem o PoB2 não leu vai sempre para o fim; no empate, a ordem do site fica.
pub fn sort_candidates(list: &mut [Candidate], sort: Sort) {
    use std::cmp::Ordering;
    // Maior primeiro, com `None` no fim.
    fn high(a: Option<f64>, b: Option<f64>) -> Ordering {
        match (a, b) {
            (Some(a), Some(b)) => b.partial_cmp(&a).unwrap_or(Ordering::Equal),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
    }
    let gain = |a: &Candidate, b: &Candidate| {
        let rank = |c: &Candidate| c.band().map(|band| f64::from(band.rank()));
        high(rank(a), rank(b)).then_with(|| high(a.score(), b.score()))
    };
    list.sort_by(|a, b| {
        let unread = a.verdict.is_none().cmp(&b.verdict.is_none());
        unread.then_with(|| match sort {
            Sort::Gain => gain(a, b),
            Sort::GainPerPrice => high(a.gain_per_price(), b.gain_per_price()).then_with(|| gain(a, b)),
            Sort::Price => high(a.price_div.map(|p| -p), b.price_div.map(|p| -p)).then_with(|| gain(a, b)),
            Sort::Dps => {
                high(a.verdict.as_ref().and_then(|v| v.damage_pct), b.verdict.as_ref().and_then(|v| v.damage_pct))
                    .then_with(|| gain(a, b))
            }
            Sort::Ehp => {
                high(a.verdict.as_ref().and_then(|v| v.defence_pct), b.verdict.as_ref().and_then(|v| v.defence_pct))
                    .then_with(|| gain(a, b))
            }
        })
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::pob::trade::{ListingSeller, ModWeight, SlotAttribute, StatWeight};
    use crate::pob::verdict::Reason;
    use crate::price::check::Presence;

    fn pesos(mods: usize) -> TradeWeights {
        TradeWeights {
            slot: "Helmet".into(),
            category: "armour.helmet".into(),
            pob_category: "Helmet".into(),
            item: None,
            temporary: false,
            stats: StatWeight::defaults(),
            min_weight: 40.0,
            mods: (0..mods)
                .map(|i| ModWeight {
                    id: format!("explicit.stat_{i}"),
                    text: format!("mod {i}"),
                    weight: 1.0 + i as f64,
                    gain: 100.0 - i as f64,
                })
                .collect(),
            query: Some(json!({
                "query": {
                    "filters": { "type_filters": { "filters": {
                        "category": { "option": "armour.helmet" }, "rarity": { "option": "nonunique" }
                    } } },
                    "status": { "option": "securable" },
                    "stats": [{ "type": "weight", "value": { "min": 40.0 }, "filters": [] }]
                },
                "sort": { "statgroup.0": "desc" },
                "engine": "new"
            })),
            attributes: Vec::new(),
        }
    }

    fn proibido(id: &str) -> Required {
        Required { id: format!("explicit.stat_{id}"), ..Required::default() }
    }

    fn exigido(id: &str, min: f64) -> Required {
        Required { id: format!("explicit.stat_{id}"), min: Some(min), ..Required::default() }
    }

    #[test]
    fn a_busca_cabe_no_orcamento_do_pob2() {
        let logado = UpgradeFilters { max_mods: MAX_FILTERS, group: Group::Weight, ..UpgradeFilters::default() };
        let corpo = build_search(&pesos(60), &logado).expect("busca");
        // Categoria e raridade ocupam 2 dos 35.
        assert_eq!(weighted_count(&corpo), MAX_FILTERS - 2);
        let grupo = &corpo["query"]["stats"][0];
        assert_eq!(grupo["type"], "weight");
        assert_eq!(grupo["value"]["min"], 40.0);
        assert_eq!(grupo["filters"][0], json!({ "id": "explicit.stat_0", "value": { "weight": 1.0 } }));
        assert_eq!(corpo["query"]["status"]["option"], "securable");
        assert_eq!(corpo["query"]["filters"]["type_filters"]["filters"]["category"]["option"], "armour.helmet");
        assert_eq!(corpo["sort"], json!({ "statgroup.0": "desc" }));
        assert!(corpo.get("engine").is_none(), "só o que o site precisa");
    }

    #[test]
    fn preco_situacao_e_grupos_da_tela_entram_e_gastam_o_orcamento() {
        let filtros = UpgradeFilters {
            listing: Listing::Online,
            max_price: Some(5.0),
            unit: PriceUnit::Divine,
            pages: 9,
            required: vec![exigido("1", 30.0)],
            at_least: None,
            forbidden: vec![proibido("2")],
            needed: Vec::new(),
            sockets: None,
            no_mirrored: false,
            max_mods: MAX_FILTERS,
            group: Group::Weight,
            requirements: Some(Requirements { level: 96, str: 42.0, dex: 16.5, int: 46.0 }),
        };
        let corpo = build_search(&pesos(60), &filtros).expect("busca");
        assert_eq!(filtros.pages(), MAX_PAGES);
        assert_eq!(corpo["query"]["status"]["option"], "online");
        assert_eq!(
            corpo["query"]["filters"]["trade_filters"]["filters"]["price"],
            json!({ "option": "divine", "max": 5.0 })
        );
        assert_eq!(
            corpo["query"]["filters"]["req_filters"]["filters"],
            json!({ "str": { "max": 42.0 }, "dex": { "max": 16.0 }, "int": { "max": 46.0 } }),
            "nível 96 não gasta filtro"
        );
        // 35 - categoria - raridade - 3 atributos - preço - exigido - proibido.
        assert_eq!(weighted_count(&corpo), 27);
        let baixo = Requirements { level: 40, str: 10.0, dex: 10.0, int: 10.0 };
        assert_eq!(baixo.filters("armour.helmet")["lvl"], json!({ "max": 40 }));
        let ids: Vec<&str> =
            corpo["query"]["stats"][0]["filters"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect();
        assert!(!ids.contains(&"explicit.stat_1") && !ids.contains(&"explicit.stat_2"), "o exigido e o proibido saem dos pesos");
        assert_eq!(
            corpo["query"]["stats"][1],
            json!({ "type": "and", "filters": [{ "id": "explicit.stat_1", "value": { "min": 30.0 } }] })
        );
        assert_eq!(corpo["query"]["stats"][2], json!({ "type": "not", "filters": [{ "id": "explicit.stat_2" }] }));
    }

    /// Amuleto, anel, cinto e aljava não pedem atributo, e com um limite de atributo o site não traz nenhum (medido em
    /// 15/12/2026): neles a busca vai só com o nível.
    #[test]
    fn amuleto_anel_cinto_e_aljava_vao_sem_limite_de_atributo() {
        let filtros = |level| UpgradeFilters {
            requirements: Some(Requirements { level, str: 42.0, dex: 16.5, int: 46.0 }),
            ..UpgradeFilters::default()
        };
        for categoria in ["accessory.amulet", "accessory.ring", "accessory.belt", "armour.quiver"] {
            let mut pesos = pesos(5);
            pesos.category = categoria.into();
            pesos.query.as_mut().unwrap()["query"]["filters"]["type_filters"]["filters"]["category"]["option"] =
                json!(categoria);
            let corpo = build_search(&pesos, &filtros(40)).expect("busca");
            assert_eq!(
                corpo["query"]["filters"]["req_filters"]["filters"],
                json!({ "lvl": { "max": 40 } }),
                "{categoria}: só o nível"
            );
            let corpo = build_search(&pesos, &filtros(96)).expect("busca");
            assert!(corpo["query"]["filters"].get("req_filters").is_none(), "{categoria}: no nível 96, nada");
            // Sem a busca do PoB2, a categoria do slot decide.
            pesos.query = None;
            let corpo = build_search(&pesos, &filtros(96)).expect("busca");
            assert!(corpo["query"]["filters"].get("req_filters").is_none(), "{categoria}, sem a busca do PoB2");
        }
        // O elmo continua com os três atributos.
        let corpo = build_search(&pesos(5), &filtros(96)).expect("busca");
        assert_eq!(
            corpo["query"]["filters"]["req_filters"]["filters"],
            json!({ "str": { "max": 42.0 }, "dex": { "max": 16.0 }, "int": { "max": 46.0 } })
        );
    }

    fn atributo(attr: Attr, have: f64, need: f64, have_without: f64, need_without: f64) -> SlotAttribute {
        SlotAttribute { attr, have, need, have_without, need_without }
    }

    /// A build com 96 de Inteligência, 37 do amuleto, e um item que pede 93: o amuleto novo precisa dar 34.
    #[test]
    fn o_atributo_que_o_item_de_hoje_garante_vira_exigencia() {
        let mut pesos = pesos(3);
        pesos.attributes = vec![
            atributo(Attr::Str, 43.0, 0.0, 37.0, 0.0),
            atributo(Attr::Dex, 112.0, 100.0, 106.0, 100.0),
            atributo(Attr::Int, 96.0, 93.0, 59.0, 93.0),
        ];
        assert_eq!(attribute_needs(&pesos), vec![AttrNeed { attr: Attr::Int, min: 34.0, have: 59.0, need: 93.0 }]);
        // O que já faltava com o item de hoje não é culpa do novo: ele só não pode piorar.
        pesos.attributes = vec![atributo(Attr::Dex, 90.0, 100.0, 70.0, 100.0)];
        assert_eq!(attribute_needs(&pesos)[0].min, 20.0);
        pesos.attributes = vec![atributo(Attr::Dex, 100.5, 100.0, 70.2, 100.0)];
        assert_eq!(attribute_needs(&pesos)[0].min, 30.0, "para cima");
        // O requisito que saiu junto com o item de hoje não conta.
        pesos.attributes = vec![atributo(Attr::Str, 80.0, 80.0, 40.0, 30.0)];
        assert!(attribute_needs(&pesos).is_empty());
        pesos.attributes = vec![atributo(Attr::Int, 96.0, f64::NAN, 59.0, 93.0)];
        assert_eq!(attribute_needs(&pesos)[0].min, 34.0, "sem o número de hoje, como se atendesse");
        pesos.attributes.clear();
        assert!(attribute_needs(&pesos).is_empty(), "o motor de antes não manda");
    }

    /// O atributo vai num "todos" com o que o jogador exigiu; com o "pelo menos N" dele, num "todos" à parte.
    #[test]
    fn o_atributo_que_a_build_precisa_vai_sempre_inteiro() {
        let int = Required {
            id: "pseudo.pseudo_total_intelligence".into(),
            same: Some("explicit.stat_1".into()),
            min: Some(34.0),
            max: None,
        };
        let so_ele = UpgradeFilters { needed: vec![int.clone()], ..UpgradeFilters::default() };
        let corpo = build_search(&pesos(20), &so_ele).expect("busca");
        let stats = corpo["query"]["stats"].as_array().unwrap();
        assert_eq!(stats.len(), 2);
        assert_eq!(
            stats[1],
            json!({ "type": "and", "filters": [{ "id": "pseudo.pseudo_total_intelligence", "value": { "min": 34.0 } }] })
        );
        let ids: Vec<&str> = stats[0]["filters"].as_array().unwrap().iter().map(|f| f["id"].as_str().unwrap()).collect();
        assert!(!ids.contains(&"explicit.stat_1"), "sai do grupo do PoB2, como o exigido");
        assert_eq!(weighted_count(&corpo), ANON_MODS);

        let todos = UpgradeFilters { required: vec![exigido("3", 11.0)], needed: vec![int.clone()], ..UpgradeFilters::default() };
        let stats = build_search(&pesos(20), &todos).expect("busca")["query"]["stats"].clone();
        assert_eq!(stats.as_array().unwrap().len(), 2, "um grupo só");
        assert_eq!(stats[1]["filters"].as_array().unwrap().len(), 2);

        let alguns = UpgradeFilters {
            required: vec![exigido("3", 11.0), exigido("4", 5.0), exigido("5", 9.0)],
            at_least: Some(2),
            needed: vec![int],
            ..UpgradeFilters::default()
        };
        let corpo = build_search(&pesos(20), &alguns).expect("busca");
        let stats = corpo["query"]["stats"].as_array().unwrap();
        assert_eq!(stats.len(), 3);
        assert_eq!((stats[1]["type"].as_str(), stats[1]["value"]["min"].as_u64()), (Some("count"), Some(2)));
        assert_eq!(stats[2]["type"], "and");
        assert_eq!(stats[2]["filters"][0]["id"], "pseudo.pseudo_total_intelligence");
        // O corte e o afrouxamento mexem só no grupo do PoB2.
        let afrouxada = loosen(&corpo).expect("afrouxa");
        assert_eq!(afrouxada["query"]["stats"][2], stats[2]);
    }

    #[test]
    fn o_preco_maximo_vai_na_moeda_escolhida() {
        for (unit, option) in [(PriceUnit::Exalted, "exalted"), (PriceUnit::Chaos, "chaos"), (PriceUnit::Divine, "divine")] {
            assert!(PriceUnit::ALL.contains(&unit));
            let filtros = UpgradeFilters { max_price: Some(40.0), unit, ..UpgradeFilters::default() };
            let corpo = build_search(&pesos(5), &filtros).expect("busca");
            assert_eq!(
                corpo["query"]["filters"]["trade_filters"]["filters"]["price"],
                json!({ "option": option, "max": 40.0 })
            );
        }
        let preco = ListingPrice { amount: 40.0, currency: PriceUnit::Chaos.option().into(), kind: String::new() };
        assert_eq!(price_text(&preco, UiLang::PtBr), "40 c");
    }

    /// "Pelo menos 2 dos 3": um segundo grupo de contagem, que o corte e o afrouxamento do grupo do PoB2 não mexem.
    #[test]
    fn o_que_o_jogador_exige_o_guia_nao_afrouxa() {
        let total = Required { id: "pseudo.velocidade".into(), same: Some("explicit.stat_0".into()), min: Some(30.0), max: None };
        let menos = Required { id: "explicit.requisitos".into(), same: None, min: None, max: Some(-20.0) };
        let filtros = UpgradeFilters {
            required: vec![total, exigido("3", 11.0), menos],
            at_least: Some(2),
            ..UpgradeFilters::default()
        };
        let corpo = build_search(&pesos(30), &filtros).expect("busca");
        let exigidos = json!({ "type": "count", "value": { "min": 2 }, "filters": [
            { "id": "pseudo.velocidade", "value": { "min": 30.0 } },
            { "id": "explicit.stat_3", "value": { "min": 11.0 } },
            { "id": "explicit.requisitos", "value": { "max": -20.0 } },
        ] });
        assert_eq!(corpo["query"]["stats"][1], exigidos);
        let do_pob = corpo["query"]["stats"][0]["filters"].as_array().unwrap();
        assert_eq!(do_pob.len(), ANON_MODS);
        assert!(
            do_pob.iter().all(|f| f["id"] != "explicit.stat_0" && f["id"] != "explicit.stat_3"),
            "o exigido sai do grupo do PoB2, também pelo outro id do total"
        );
        let menor = shrink(&corpo).expect("corta o do PoB2");
        assert_eq!((weighted_count(&menor), &menor["query"]["stats"][1]), (6, &exigidos));
        let solta = loosen(&corpo).expect("afrouxa o do PoB2");
        assert_eq!((&solta["query"]["stats"][0]["value"]["min"], &solta["query"]["stats"][1]), (&json!(1), &exigidos));

        // Sem modificador do PoB2, sobra só o exigido: não há o que cortar nem o que afrouxar.
        let mut sem_ganho = pesos(3);
        sem_ganho.mods.clear();
        let corpo = build_search(&sem_ganho, &filtros).expect("busca só com o exigido");
        assert_eq!(corpo["query"]["stats"], json!([exigidos]));
        assert_eq!(corpo["sort"], json!({ "price": "asc" }));
        assert_eq!((shrink(&corpo), loosen(&corpo), weighted_count(&corpo)), (None, None, 0));

        // Pedir todos (ou mais que todos) é o grupo "e".
        for n in [None, Some(3), Some(9), Some(0)] {
            let todos = UpgradeFilters { at_least: n, ..filtros.clone() };
            assert_eq!(build_search(&pesos(3), &todos).unwrap()["query"]["stats"][1]["type"], "and", "{n:?}");
        }
    }

    /// Espelhados e encaixes entram nos filtros do site (e no orçamento) sem apagar os que o PoB2 montou; o proibido sai do
    /// grupo do PoB2 pelos dois ids, e a busca sabe ficar sem o grupo "não".
    #[test]
    fn os_filtros_do_jogador_entram_na_busca() {
        let mut pesos = pesos(60);
        pesos.query.as_mut().unwrap()["query"]["filters"]["misc_filters"] = json!({ "filters": { "outro": { "min": 1 } } });
        let total = Required { id: "pseudo.vida".into(), same: Some("explicit.stat_0".into()), ..Required::default() };
        let filtros = UpgradeFilters {
            forbidden: vec![total, proibido("4")],
            sockets: Some(2),
            no_mirrored: true,
            ..UpgradeFilters::default()
        };
        let corpo = build_search(&pesos, &filtros).expect("busca");
        let do_site = &corpo["query"]["filters"];
        assert_eq!(do_site["misc_filters"]["filters"], json!({ "outro": { "min": 1 }, "mirrored": { "option": "false" } }));
        assert_eq!(do_site["equipment_filters"]["filters"], json!({ "rune_sockets": { "min": 2 } }));
        assert_eq!(do_site["type_filters"]["filters"]["category"]["option"], "armour.helmet");
        let nao = json!({ "type": "not", "filters": [{ "id": "pseudo.vida" }, { "id": "explicit.stat_4" }] });
        assert_eq!(corpo["query"]["stats"][1], nao);
        let ids = corpo["query"]["stats"][0]["filters"].to_string();
        assert!(!ids.contains("stat_0\"") && !ids.contains("stat_4\""), "{ids}");
        assert_eq!(weighted_count(&corpo), ANON_MODS, "a vaga do proibido vai para o seguinte");

        let sem = without_forbidden(&corpo).expect("tira o grupo");
        assert_eq!(sem["query"]["stats"].as_array().map(Vec::len), Some(1));
        assert_eq!(sem["query"]["filters"], corpo["query"]["filters"], "o resto fica");
        assert_eq!(without_forbidden(&sem), None);

        // Zero encaixes é tanto faz, e os filtros gastam o orçamento da busca com conta.
        let logado = UpgradeFilters { max_mods: MAX_FILTERS, sockets: Some(0), ..filtros };
        let corpo = build_search(&pesos, &logado).expect("busca");
        assert!(corpo["query"]["filters"].get("equipment_filters").is_none());
        assert_eq!(weighted_count(&corpo), MAX_FILTERS - 4 - 2, "categoria, raridade, outro, espelhado e os dois proibidos");
    }

    #[test]
    fn sem_modificador_com_ganho_nao_ha_busca() {
        let mut nada = pesos(3);
        for m in &mut nada.mods {
            m.gain = 0.0;
        }
        assert_eq!(build_search(&nada, &UpgradeFilters::default()), None);
        // Sem a busca do PoB2, a categoria vem dos pesos.
        let mut sem_query = pesos(3);
        sem_query.query = None;
        let corpo = build_search(&sem_query, &UpgradeFilters::default()).expect("busca");
        assert_eq!(corpo["query"]["stats"][0]["type"], "count", "sem login, contagem");
        assert_eq!(corpo["query"]["filters"]["type_filters"]["filters"]["rarity"]["option"], "nonunique");
        assert_eq!(weighted_count(&corpo), 3);
    }

    #[test]
    fn complexa_demais_corta_pela_metade_uma_vez_e_para_no_minimo() {
        assert!(is_complex("Query is too complex."));
        assert!(!is_complex("Invalid query"));
        let logado = UpgradeFilters { max_mods: MAX_FILTERS, group: Group::Weight, ..UpgradeFilters::default() };
        let corpo = build_search(&pesos(60), &logado).unwrap();
        let menor = shrink(&corpo).expect("corta");
        assert_eq!(weighted_count(&menor), 16);
        let min = menor["query"]["stats"][0]["value"]["min"].as_f64().unwrap();
        assert!((min - 40.0 * 16.0 / 33.0).abs() < 1e-9);
        assert_eq!(menor["query"]["stats"][0]["filters"][0]["id"], "explicit.stat_0", "os de maior ganho ficam");
        let pequena = build_search(&pesos(MIN_FILTERS), &UpgradeFilters::default()).unwrap();
        assert_eq!(shrink(&pequena), None);
    }

    #[test]
    fn sem_login_vao_menos_modificadores_e_a_contagem_ordena_pelo_maior_ganho() {
        let corpo = build_search(&pesos(60), &UpgradeFilters::default()).unwrap();
        assert_eq!(weighted_count(&corpo), ANON_MODS);
        let grupo = &corpo["query"]["stats"][0];
        assert_eq!(grupo["type"], "count");
        assert_eq!(grupo["value"]["min"], COUNT_MIN);
        assert_eq!(grupo["filters"][0], json!({ "id": "explicit.stat_0" }));
        assert_eq!(corpo["sort"], json!({ "stat.explicit.stat_0": "desc" }));
        let menor = shrink(&corpo).unwrap();
        assert_eq!((weighted_count(&menor), &menor["query"]["stats"][0]["value"]["min"]), (6, &json!(COUNT_MIN)));
        let solta = loosen(&corpo).unwrap();
        assert_eq!(solta["query"]["stats"][0]["value"]["min"], 1);
        assert_eq!(loosen(&solta), None);
    }

    #[test]
    fn o_ajuste_do_peso_baixa_o_minimo_pela_metade() {
        let pesos_logado = UpgradeFilters { group: Group::Weight, ..UpgradeFilters::default() };
        let corpo = build_search(&pesos(5), &pesos_logado).unwrap();
        let solta = loosen(&corpo).unwrap();
        assert_eq!(solta["query"]["stats"][0]["value"]["min"], 20.0);
        let mut sem_minimo = pesos(5);
        sem_minimo.min_weight = 0.0;
        assert_eq!(loosen(&build_search(&sem_minimo, &pesos_logado).unwrap()), None);
    }

    fn anuncio(texto: &str, preco: Option<(f64, &str)>) -> TradeListing {
        TradeListing {
            id: "abc".into(),
            item_text: texto.into(),
            price: preco.map(|(amount, currency)| ListingPrice { amount, currency: currency.into(), kind: "~price".into() }),
            seller: ListingSeller {
                account: "Vendedor#1234".into(),
                character: "Exilado".into(),
                presence: Presence::Online,
                instant: false,
            },
            indexed: None,
            weight_sum: None,
            empty_sockets: 0,
        }
    }

    const RARO: &str = "Item Class: Helmets\nRarity: Rare\nDoom Visage\nVisored Helm\n--------\nArmour: 100";

    #[test]
    fn cabecalho_do_item_e_busca_do_anuncio() {
        assert_eq!(
            ItemHead::read(RARO),
            ItemHead { rarity: "Rare".into(), name: "Doom Visage".into(), base: Some("Visored Helm".into()) }
        );
        assert_eq!(ItemHead::read("Rarity: Magic\nVisored Helm of the Fox\n--------\nx").base, None);
        assert_eq!(ItemHead::read("Rarity: Normal\nVisored Helm\n--------").base.as_deref(), Some("Visored Helm"));
        assert_eq!(price_text(&ListingPrice { amount: 1.5, currency: "divine".into(), kind: String::new() }, UiLang::PtBr), "1,5 div");
    }

    /// O "Comprar por" na busca sem login (de contagem): a mesma busca, mais o vendedor, a base, o preço e o nível.
    #[test]
    fn a_busca_do_anuncio_parte_da_busca_que_o_achou() {
        let filtros = UpgradeFilters { max_price: Some(5.0), ..UpgradeFilters::default() };
        let busca = build_search(&pesos(20), &filtros).expect("busca");
        let raro = format!("{RARO}\n--------\nItem Level: 81");
        let corpo = listing_search(&busca, &anuncio(&raro, Some((2.0, "divine"))), "armour.helmet");
        let query = &corpo["query"];
        assert_eq!(query["stats"], busca["query"]["stats"], "o grupo que achou o anúncio fica");
        assert_eq!(query["filters"]["type_filters"]["filters"]["category"]["option"], "armour.helmet");
        assert_eq!(query["status"]["option"], "any", "o vendedor que saiu aparece marcado");
        assert_eq!(query["type"], "Visored Helm");
        assert!(query.get("name").is_none(), "nome de raro é sorteado: o site não acha por ele");
        let trade = &query["filters"]["trade_filters"]["filters"];
        assert_eq!(trade["account"]["input"], "Vendedor#1234");
        assert_eq!(trade["price"], json!({ "option": "divine", "min": 2.0, "max": 2.0 }), "o preço exato, no lugar do máximo");
        assert_eq!(query["filters"]["type_filters"]["filters"]["ilvl"], json!({ "min": 81, "max": 81 }));

        let unico = "Item Class: Helmets\nRarity: Unique\nThe Bringer of Rain\nVisored Helm\n--------\nx";
        let corpo = listing_search(&busca, &anuncio(unico, None), "armour.helmet");
        assert_eq!(corpo["query"]["name"], "The Bringer of Rain");
        assert_eq!(corpo["query"]["type"], "Visored Helm");
        assert_eq!(
            corpo["query"]["filters"]["trade_filters"]["filters"]["price"],
            busca["query"]["filters"]["trade_filters"]["filters"]["price"],
            "sem preço no anúncio, fica o máximo da busca"
        );

        let magico = "Item Class: Helmets\nRarity: Magic\nVisored Helm of the Fox\n--------\nItem Level: 7";
        let mut sem_conta = anuncio(magico, None);
        sem_conta.seller.account.clear();
        let corpo = listing_search(&busca, &sem_conta, "armour.helmet");
        assert!(corpo["query"].get("type").is_none(), "o mágico não tem a base separada");
        assert!(corpo["query"]["filters"]["trade_filters"]["filters"].get("account").is_none());
        assert_eq!(corpo["query"]["filters"]["type_filters"]["filters"]["ilvl"]["min"], 7);
    }

    /// Com o grupo de pesos e a soma que o site deu ao item, a busca do anúncio é a mesma, com a soma numa janela de ±1.
    #[test]
    fn a_busca_do_anuncio_com_pesos_usa_a_soma() {
        let logado = UpgradeFilters { max_mods: MAX_FILTERS, group: Group::Weight, ..UpgradeFilters::default() };
        let busca = build_search(&pesos(10), &logado).expect("busca");
        let mut com_soma = anuncio(RARO, Some((2.0, "divine")));
        com_soma.weight_sum = Some(412.57);
        let corpo = listing_search(&busca, &com_soma, "armour.helmet");
        let grupo = &corpo["query"]["stats"][0];
        assert_eq!(grupo["type"], "weight");
        let (min, max) = (grupo["value"]["min"].as_f64().unwrap(), grupo["value"]["max"].as_f64().unwrap());
        assert!((min - 411.5).abs() < 1e-9 && (max - 413.6).abs() < 1e-9, "{min} {max}");
        assert_eq!(corpo["query"]["filters"]["trade_filters"]["filters"]["account"]["input"], "Vendedor#1234");
        assert!(corpo["query"].get("type").is_none(), "a soma já acha o item");
        assert!(corpo["query"]["filters"]["trade_filters"]["filters"].get("price").is_none());
    }

    /// Corpo que não é uma busca (o exemplo de captura, uma busca que não chegou): sobra uma busca mínima, com a categoria.
    #[test]
    fn a_busca_do_anuncio_sem_a_busca_feita() {
        let corpo = listing_search(&json!({}), &anuncio(RARO, Some((40.0, "exalted"))), "armour.helmet");
        assert_eq!(corpo["query"]["filters"]["type_filters"]["filters"]["category"]["option"], "armour.helmet");
        assert_eq!(corpo["query"]["type"], "Visored Helm");
        assert_eq!(corpo["query"]["filters"]["trade_filters"]["filters"]["account"]["input"], "Vendedor#1234");
        let estranho = json!({ "query": { "filters": 5 } });
        let corpo = listing_search(&estranho, &anuncio(RARO, None), "armour.helmet");
        assert_eq!(corpo["query"]["filters"]["trade_filters"]["filters"]["account"]["input"], "Vendedor#1234", "sem pânico");
    }

    fn veredito(band: Band, score: f64, dano: f64, defesa: f64) -> SlotVerdict {
        SlotVerdict {
            slot: "Helmet".into(),
            replacing: None,
            band,
            reason: Reason::BothUp,
            damage_pct: Some(dano),
            defence_pct: Some(defesa),
            score,
            rows: Vec::new(),
            unmet: Vec::new(),
        }
    }

    fn candidato(id: &str, verdict: Option<SlotVerdict>, preco: Option<(f64, &str)>) -> Candidate {
        let valores = CurrencyValues::new([("exalted", 0.01)], [("exalted", 100.0)], "divine");
        let mut listing = anuncio(RARO, preco);
        listing.id = id.into();
        Candidate::new(listing, verdict, &valores)
    }

    fn ordem(lista: &[Candidate]) -> Vec<&str> {
        lista.iter().map(|c| c.listing.id.as_str()).collect()
    }

    #[test]
    fn a_ordenacao_segue_a_escolha_e_deixa_o_ilegivel_no_fim() {
        let mut lista = vec![
            candidato("pior", Some(veredito(Band::Worse, 9.0, 9.0, -5.0)), Some((1.0, "exalted"))),
            candidato("ilegivel", None, Some((1.0, "exalted"))),
            candidato("caro", Some(veredito(Band::Better, 8.0, 2.0, 12.0)), Some((2.0, "divine"))),
            candidato("barato", Some(veredito(Band::Better, 4.0, 6.0, 1.0)), Some((20.0, "exalted"))),
            candidato("igual", Some(veredito(Band::Same, 0.1, 0.1, 0.0)), None),
        ];
        assert!((lista[3].price_div.unwrap() - 0.2).abs() < 1e-9, "20 ex a 0,01 div cada");
        sort_candidates(&mut lista, Sort::Gain);
        assert_eq!(ordem(&lista), ["caro", "barato", "igual", "pior", "ilegivel"]);
        sort_candidates(&mut lista, Sort::GainPerPrice);
        assert_eq!(ordem(&lista), ["barato", "caro", "igual", "pior", "ilegivel"], "o que piora não entra na conta por preço");
        sort_candidates(&mut lista, Sort::Price);
        assert_eq!(ordem(&lista), ["pior", "barato", "caro", "igual", "ilegivel"]);
        sort_candidates(&mut lista, Sort::Dps);
        assert_eq!(ordem(&lista), ["pior", "barato", "caro", "igual", "ilegivel"]);
        sort_candidates(&mut lista, Sort::Ehp);
        assert_eq!(ordem(&lista), ["caro", "barato", "igual", "pior", "ilegivel"]);
        assert_eq!(counts(&lista), Counts { better: 2, same: 1, worse: 1, unread: 1 });
    }

    #[test]
    fn o_slot_sai_da_classe_do_item() {
        assert_eq!(slot_of_class("Rings"), Some("Ring 1"));
        assert_eq!(slot_of_class("Body Armours"), Some("Body Armour"));
        assert_eq!(slot_of_class("Wands"), Some("Weapon 1"));
        assert_eq!(slot_of_class("Two Hand Maces"), Some("Weapon 1"));
        assert_eq!(slot_of_class("Foci"), Some("Weapon 2"));
        assert_eq!(slot_of_class("Quivers"), Some("Weapon 2"));
        // As classes da 1.0: os três escudos e a armadilha (de duas mãos).
        for escudo in ["Tower Shields", "Crest Shields", "Targes"] {
            assert_eq!(slot_of_class(escudo), Some("Weapon 2"), "{escudo}");
        }
        assert_eq!(slot_of_class("Traps"), Some("Weapon 1"));
        assert_eq!(slot_of_class("Jewels"), None, "joia fica para depois");
        assert_eq!(slot_of_class("Life Flasks"), None, "frasco também");
        // Toda classe de equipamento da checagem de preço que não é joia, frasco nem patuá tem slot.
        for (class, category) in crate::price::CLASS_TO_CATEGORY {
            let equipment = ["armour.", "accessory.", "weapon."].iter().any(|kind| category.starts_with(kind));
            if equipment {
                let slot = slot_of_class(class).unwrap_or_else(|| panic!("{class} sem slot"));
                assert!(SLOTS.contains(&slot), "{class}");
            }
        }
        assert!(SLOTS.contains(&DEFAULT_SLOT));
    }

    #[test]
    fn o_menu_mostra_a_arma_do_primeiro_conjunto() {
        assert_eq!(menu_slot("Weapon 1 Swap"), "Weapon 1");
        assert_eq!(menu_slot("Weapon 2 Swap"), "Weapon 2");
        assert_eq!(menu_slot("Weapon 1 Set 3"), "Weapon 1", "o terceiro conjunto, da 0.25.0 do PoB2");
        assert_eq!(menu_slot("Ring 2"), "Ring 2");
        assert_eq!(menu_slot("Jewel 26725"), "Jewel 26725");
    }
}
