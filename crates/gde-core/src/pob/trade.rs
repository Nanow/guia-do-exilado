//! A busca de upgrades com o PoB2 (Fase C5 do comparador, `docs/PLANO_COMPARADOR_POB2.md`): os tipos do que o motor
//! devolve para uma busca e o anúncio do site de trade virando o texto de item que o PoB2 lê.
//!
//! - [`TradeWeights`]: o que o gerador de busca do próprio PoB2 (`Classes/TradeQueryGenerator.lua`, pilotado sem tela pelo
//!   motor, crate `gde-pob`, pedido `trade_query`) calculou para um slot da build: a categoria do site, cada modificador do
//!   site com o peso dele e o JSON da busca que o PoB2 montaria. A busca que o app manda ao site é montada depois, a partir
//!   daqui.
//! - [`listing_from_fetch`]: um resultado do `fetch` do site de trade (`/api/trade2/fetch/...`) vira o texto do item **no
//!   formato do Ctrl+C do jogo, em inglês** — o que o `new("Item", raw)` do PoB2 lê, o comparador recebe ("Testar no
//!   Comparador") e o [`crate::item::parse_item`] do app entende —, mais o preço e o vendedor. O PoB2 faz a mesma conversão
//!   no `FetchResultBlock` de `Classes/TradeQueryRequests.lua`, mas no formato interno dele (`Implicits: 2`, `{enchant}`);
//!   o que entra e o que fica de fora foi conferido nele e no `ParseRaw` de `Classes/Item.lua`.
//!
//! Nada de disco nem rede aqui: o JSON chega pronto do `gde-net`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::pob::verdict::Attr;
use crate::pob::ItemInfo;
use crate::price::class_of_category;
use crate::price::check::{iso_ms, Presence};
use crate::price::tip::clean_markup;

// ─────────────────────────── o que o motor devolve ───────────────────────────

/// Uma conta do PoB2 que a busca valoriza, pela chave dele (`FullDPS`, `TotalEHP`, `Life`...: as da `data.powerStatList`
/// do PoB2), e o peso dela na soma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatWeight {
    pub stat: String,
    pub weight: f64,
}

/// Os pesos de fábrica do PoB2 (`initStatSortSelectionList` de `Classes/TradeQuery.lua`), os mesmos da PR do `upstream`.
pub const DEFAULT_STAT_WEIGHTS: [(&str, f64); 2] = [("FullDPS", 1.0), ("TotalEHP", 0.5)];

impl StatWeight {
    pub fn new(stat: impl Into<String>, weight: f64) -> Self {
        Self { stat: stat.into(), weight }
    }

    /// `FullDPS` 1,0 e `TotalEHP` 0,5.
    pub fn defaults() -> Vec<Self> {
        DEFAULT_STAT_WEIGHTS.iter().map(|(stat, weight)| Self::new(*stat, *weight)).collect()
    }

    /// Os pesos que valem: nome não vazio, número finito e positivo, sem repetir a conta (fica o primeiro). Sem nenhum,
    /// os de fábrica.
    pub fn sanitize(weights: &[Self]) -> Vec<Self> {
        let mut out: Vec<Self> = Vec::new();
        for weight in weights {
            let stat = weight.stat.trim();
            let ok = !stat.is_empty() && weight.weight.is_finite() && weight.weight > 0.0;
            if ok && !out.iter().any(|w| w.stat == stat) {
                out.push(Self::new(stat, weight.weight));
            }
        }
        if out.is_empty() { Self::defaults() } else { out }
    }
}

/// O que entra na conta dos pesos além das contas do PoB2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeightOptions {
    /// Os modificadores de corrupção (os `enchant.` do site) também ganham peso: a caixa "Corrupted Mods" do PoB2,
    /// ligada de fábrica.
    pub include_corrupted: bool,
    /// As runas também ganham peso: o "Rune Behaviour: Keep" do PoB2. De fábrica, não (o PoB2 parte de "Copy Current":
    /// as runas do item atual vão para o candidato).
    pub include_runes: bool,
}

impl Default for WeightOptions {
    fn default() -> Self {
        Self { include_corrupted: true, include_runes: false }
    }
}

/// Um modificador do site de trade e quanto ele vale para a build naquele slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModWeight {
    /// O id do site (`explicit.stat_3299347043`): o que vai no filtro da busca.
    pub id: String,
    /// O texto do site, em inglês (`+# to maximum Life`), como está no `Data/QueryMods.lua` do PoB2. Para a tela, o app
    /// traduz pelo id.
    pub text: String,
    /// Quanto cada ponto do modificador vale (o ganho dividido pelo valor testado): o `weight` do filtro no grupo de pesos
    /// do site.
    pub weight: f64,
    /// O ganho com o modificador no valor testado (a qualidade de afixo padrão do PoB2 entre o mínimo e o máximo do slot),
    /// em milésimos da soma ponderada das contas (o `meanStatDiff` do PoB2).
    pub gain: f64,
}

/// O que a busca de upgrades de um slot deve valorizar, pela conta do gerador de busca do PoB2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TradeWeights {
    /// O slot no PoB2 (`Helmet`, `Ring 1`, `Jewel 26725`).
    pub slot: String,
    /// A categoria do site de trade (`armour.helmet`, `accessory.ring`, `weapon.onemace`, `jewel`).
    pub category: String,
    /// A categoria do item para o PoB2 (`Helmet`, `Ring`, `1HMace`, `BaseJewel`): a chave das faixas no `QueryMods`.
    pub pob_category: String,
    /// O item que estava no slot durante a conta (o copiado, se veio um, ou o equipado); `None` com o slot vazio.
    pub item: Option<ItemInfo>,
    /// O item copiado entrou no slot só na memória (e já saiu).
    pub temporary: bool,
    /// As contas que valeram, com o peso de cada uma.
    pub stats: Vec<StatWeight>,
    /// O mínimo do grupo de pesos que o PoB2 põe na busca: metade do ganho do item do slot (0 com o slot vazio).
    pub min_weight: f64,
    /// Todos os modificadores com ganho, do maior ganho para o menor (no empate, o maior peso), como o PoB2 ordena.
    pub mods: Vec<ModWeight>,
    /// O corpo da busca que o PoB2 montou (`query` com os grupos `weight` e `and`, `sort`), com até 35 filtros e sem
    /// olhar o orçamento de complexidade do site. `None` se ele não montou.
    pub query: Option<Value>,
    /// A Força, a Destreza e a Inteligência da build com o item do slot e com o slot vazio. Vazia se o motor não calculou
    /// (um motor de antes desta conta, ou a conta com o slot vazio falhou).
    #[serde(default)]
    pub attributes: Vec<SlotAttribute>,
}

/// Um atributo da build, com o item do slot e sem ele: o que ela tem e o maior requisito dos itens e das gemas (na saída
/// do PoB2, `Int` e `ReqInt`; o requisito do próprio item sai junto com ele). É por ele que a busca sabe quanto do
/// atributo o item novo precisa dar ([`crate::pob::upgrade::attribute_needs`]).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlotAttribute {
    pub attr: Attr,
    /// Com o item do slot (o copiado, quando veio um).
    pub have: f64,
    pub need: f64,
    /// Com o slot vazio.
    pub have_without: f64,
    pub need_without: f64,
}

// ─────────────────────────── o anúncio do site ───────────────────────────

/// Um anúncio do site de trade pronto para o PoB2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TradeListing {
    /// O id do anúncio no site (o que o `fetch` recebe).
    pub id: String,
    /// O item no formato do Ctrl+C do jogo, em inglês ([`item_text`]).
    pub item_text: String,
    /// `None` quando o anúncio não tem preço.
    pub price: Option<ListingPrice>,
    pub seller: ListingSeller,
    /// Quando foi anunciado (ms desde 1970).
    pub indexed: Option<i64>,
    /// A soma ponderada que o site calculou para o item (a linha `Sum: 412.5`), quando a busca tinha um grupo de pesos.
    pub weight_sum: Option<f64>,
    /// Quantos encaixes do item ainda estão sem runa. O texto do item só diz quantos encaixes ele tem, e o filtro do site
    /// também conta os cheios.
    #[serde(default)]
    pub empty_sockets: u32,
}

/// O preço pedido.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingPrice {
    pub amount: f64,
    /// O id da moeda no site (`exalted`, `divine`…).
    pub currency: String,
    /// `~price` ou `~b/o`, como o site manda.
    pub kind: String,
}

/// Quem vende.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingSeller {
    /// A conta (`Nome#1234`).
    pub account: String,
    /// O último personagem da conta.
    pub character: String,
    pub presence: Presence,
    /// Compra imediata (o anúncio tem taxa).
    pub instant: bool,
}

/// Um resultado do `fetch` do site (com `id`, `listing` e `item`) pronto para o PoB2. `category` é a categoria do site
/// que a busca usou (`armour.helmet`): dela sai a linha `Item Class:`, que o site não manda. `None` se o resultado não tem
/// item.
pub fn listing_from_fetch(result: &Value, category: Option<&str>) -> Option<TradeListing> {
    let item = result.get("item")?;
    let item_text = item_text(item, category.and_then(class_of_category))?;
    let listing = result.get("listing").unwrap_or(&Value::Null);
    let price = listing.get("price").filter(|p| p.is_object()).and_then(|p| {
        Some(ListingPrice {
            amount: p.get("amount").and_then(Value::as_f64).filter(|a| a.is_finite())?,
            currency: text(p, "currency").unwrap_or_default().to_owned(),
            kind: text(p, "type").unwrap_or_default().to_owned(),
        })
    });
    let account = listing.get("account").unwrap_or(&Value::Null);
    Some(TradeListing {
        id: text(result, "id").unwrap_or_default().to_owned(),
        item_text,
        price,
        seller: ListingSeller {
            account: text(account, "name").unwrap_or_default().to_owned(),
            character: text(account, "lastCharacterName").unwrap_or_default().to_owned(),
            presence: Presence::of(account),
            instant: listing.get("fee").is_some_and(|fee| !fee.is_null()),
        },
        indexed: text(listing, "indexed").and_then(iso_ms),
        weight_sum: weight_sum(item),
        empty_sockets: list(item, "sockets").len().saturating_sub(list(item, "socketedItems").len()) as u32,
    })
}

/// O item de um anúncio (o `item` do resultado do `fetch`) como o jogo o copia com Ctrl+C, em inglês: `Item Class` (se
/// veio), `Rarity`, nome e base; as propriedades; `Requires:`; `Sockets:`; `Item Level:`; os encantamentos, as runas e os
/// implícitos, cada linha com a marca do jogo no fim (`(enchant)`, `(rune)`, `(implicit)`); os explícitos (`(fractured)`,
/// `(desecrated)`, `(crafted)`); e os estados (`Unidentified`, `Mirrored`, `Corrupted` ou `Twice Corrupted`,
/// `Sanctified`), cada parte separada por `--------`. `None` se o item não tem nome de base.
///
/// Das propriedades, só as que o `ParseRaw` do PoB2 reconhece (defesas, qualidade, espírito, dano e velocidade de arma,
/// bloqueio, raio e limite de joia): as outras (`Runic Ward`, `Stack Size`, as frases de frasco e de amuleto) ele lê como
/// modificador. As habilidades concedidas (`Grants Skill:`) ficam de fora pelo mesmo motivo; o PoB2 as tira da base.
pub fn item_text(item: &Value, item_class: Option<&str>) -> Option<String> {
    let base = clean_markup(text(item, "typeLine").or_else(|| text(item, "baseType"))?);
    if base.is_empty() {
        return None;
    }
    let identified = item.get("identified").and_then(Value::as_bool) != Some(false);
    let name = text(item, "name").map(clean_name).filter(|n| !n.is_empty());

    let mut head = Vec::new();
    if let Some(class) = item_class {
        head.push(format!("Item Class: {class}"));
    }
    head.push(format!("Rarity: {}", rarity(item)));
    if let (Some(name), true) = (name, identified) {
        head.push(name);
    }
    head.push(base);

    let mut sections = vec![head];
    let mut push = |lines: Vec<String>| {
        if !lines.is_empty() {
            sections.push(lines);
        }
    };
    push(properties(item));
    push(requirements(item).into_iter().collect());
    let sockets = list(item, "sockets").len();
    if sockets > 0 {
        push(vec![format!("Sockets: {}", vec!["S"; sockets].join(" "))]);
    }
    if let Some(level) = item.get("ilvl").and_then(Value::as_u64).filter(|n| *n > 0) {
        push(vec![format!("Item Level: {level}")]);
    }
    push(marked(&mod_lines(item, "enchantMods"), Some("enchant")));
    push(marked(&mod_lines(item, "runeMods"), Some("rune")));
    push(marked(&mod_lines(item, "implicitMods"), Some("implicit")));
    push(explicits(item));

    let flag = |key: &str| item.get(key).and_then(Value::as_bool) == Some(true);
    if !identified {
        push(vec!["Unidentified".to_owned()]);
    }
    if flag("mirrored") {
        push(vec!["Mirrored".to_owned()]);
    }
    if flag("doubleCorrupted") {
        push(vec!["Twice Corrupted".to_owned()]);
    } else if flag("corrupted") {
        push(vec!["Corrupted".to_owned()]);
    }
    if flag("sanctified") {
        push(vec!["Sanctified".to_owned()]);
    }
    Some(sections.iter().map(|lines| lines.join("\n")).collect::<Vec<_>>().join("\n--------\n"))
}

/// As propriedades que o PoB2 lê sem confundir com modificador (as de `specName` do `ParseRaw`).
const PROPERTIES: [&str; 19] = [
    "Quality",
    "Armour",
    "Evasion Rating",
    "Energy Shield",
    "Ward",
    "Spirit",
    "Charm Slots",
    "Physical Damage",
    "Elemental Damage",
    "Fire Damage",
    "Cold Damage",
    "Lightning Damage",
    "Chaos Damage",
    "Critical Hit Chance",
    "Attacks per Second",
    "Reload Time",
    "Block chance",
    "Chance to Block",
    "Radius",
];

/// `Limited to` só vale para joia no PoB2, mas a linha não atrapalha nos outros itens.
const JEWEL_PROPERTIES: [&str; 1] = ["Limited to"];

fn properties(item: &Value) -> Vec<String> {
    list(item, "properties")
        .iter()
        .filter_map(|prop| {
            let name = clean_markup(text(prop, "name").unwrap_or_default());
            let known = PROPERTIES.contains(&name.as_str())
                || JEWEL_PROPERTIES.contains(&name.as_str())
                || (name.starts_with("Quality (") && name.ends_with("Modifiers)"));
            let values = values(prop);
            (known && !values.is_empty()).then(|| format!("{name}: {}", values.join(", ")))
        })
        .collect()
}

/// `Requires: Level 65, 47 Str, 84 (augmented) Int`, com o nível primeiro (é o que o PoB2 procura).
fn requirements(item: &Value) -> Option<String> {
    let mut level = None;
    let mut others = Vec::new();
    for req in list(item, "requirements") {
        let name = clean_markup(text(req, "name").unwrap_or_default());
        let Some(value) = values(req).into_iter().next() else { continue };
        if name == "Level" {
            level = Some(format!("Level {value}"));
        } else if !name.is_empty() {
            others.push(format!("{value} {name}"));
        }
    }
    let parts: Vec<String> = level.into_iter().chain(others).collect();
    (!parts.is_empty()).then(|| format!("Requires: {}", parts.join(", ")))
}

/// Os valores de uma propriedade com a marca do jogo: `["231", 1]` → `231 (augmented)`, `["373-601", 4]` →
/// `373-601 (fire)`.
fn values(prop: &Value) -> Vec<String> {
    list(prop, "values")
        .iter()
        .filter_map(|pair| {
            let pair = pair.as_array()?;
            let value = match pair.first()? {
                Value::String(text) => clean_markup(text),
                Value::Number(n) => n.to_string(),
                _ => return None,
            };
            if value.is_empty() {
                return None;
            }
            let marker = match pair.get(1).and_then(Value::as_i64) {
                Some(1) => Some("augmented"),
                Some(4) => Some("fire"),
                Some(5) => Some("cold"),
                Some(6) => Some("lightning"),
                Some(7) => Some("chaos"),
                _ => None,
            };
            Some(match marker {
                Some(marker) => format!("{value} ({marker})"),
                None => value,
            })
        })
        .collect()
}

/// Os explícitos: os fraturados, os profanados, os comuns e os criados. O site pode repetir num `explicitMods` as linhas
/// que também manda em `fracturedMods`, `desecratedMods` ou `craftedMods`; a repetição sai (uma vez por linha marcada),
/// para o PoB2 não somar o modificador duas vezes.
fn explicits(item: &Value) -> Vec<String> {
    let fractured = mod_lines(item, "fracturedMods");
    let desecrated = mod_lines(item, "desecratedMods");
    let crafted = mod_lines(item, "craftedMods");
    let mut plain = mod_lines(item, "explicitMods");
    plain.extend(mod_lines(item, "mutatedMods"));
    for line in fractured.iter().chain(&desecrated).chain(&crafted) {
        if let Some(at) = plain.iter().position(|p| p == line) {
            plain.remove(at);
        }
    }
    let mut out = marked(&fractured, Some("fractured"));
    out.extend(marked(&desecrated, Some("desecrated")));
    out.extend(marked(&plain, None));
    out.extend(marked(&crafted, Some("crafted")));
    out
}

/// As linhas de uma lista de modificadores do site, sem a marcação (`[Resistances|Fire Resistance]`). Cada item da lista
/// é texto (o formato de sempre) ou `{ "description": ... }`; um modificador de duas linhas vira duas.
fn mod_lines(item: &Value, field: &str) -> Vec<String> {
    list(item, field)
        .iter()
        .filter_map(|m| match m {
            Value::String(text) => Some(text.as_str()),
            other => other.get("description").or_else(|| other.get("text")).and_then(Value::as_str),
        })
        .flat_map(str::lines)
        .map(clean_markup)
        .filter(|line| !line.is_empty())
        .collect()
}

fn marked(lines: &[String], marker: Option<&str>) -> Vec<String> {
    lines
        .iter()
        .map(|line| match marker {
            Some(marker) => format!("{line} ({marker})"),
            None => line.clone(),
        })
        .collect()
}

/// A raridade como o jogo escreve (`Rare`); sem o campo, pelo `frameType`.
fn rarity(item: &Value) -> String {
    if let Some(word) = text(item, "rarity") {
        let mut chars = word.chars();
        if let Some(first) = chars.next() {
            return first.to_uppercase().chain(chars.flat_map(char::to_lowercase)).collect();
        }
    }
    match item.get("frameType").and_then(Value::as_i64) {
        Some(1) => "Magic",
        Some(2) => "Rare",
        Some(3) => "Unique",
        Some(4) => "Gem",
        Some(5) => "Currency",
        _ => "Normal",
    }
    .to_owned()
}

/// O nome sem os prefixos de formatação antigos do site (`<<set:MS>><<set:M>><<set:S>>`).
fn clean_name(name: &str) -> String {
    let mut out = name;
    while let Some(rest) = out.strip_prefix("<<") {
        match rest.find(">>") {
            Some(end) => out = &rest[end + 2..],
            None => break,
        }
    }
    clean_markup(out)
}

/// `Sum: 412.5` no primeiro pseudo-modificador (texto ou `{ "description": ... }`).
fn weight_sum(item: &Value) -> Option<f64> {
    let first = list(item, "pseudoMods").first()?;
    let line = first.as_str().or_else(|| first.get("description").and_then(Value::as_str))?;
    let number = line.trim().strip_prefix("Sum:")?.trim();
    number.parse::<f64>().ok().filter(|n| n.is_finite())
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).filter(|t| !t.trim().is_empty())
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    use crate::item::parse_item;

    /// Um elmo raro como o `fetch` do site de trade manda (os campos que o PoE2 usa, com a marcação do site nos nomes):
    /// propriedades aumentadas, exigências com atributo, duas runas, cinco explícitos, vendedor on-line e preço `~price`.
    fn elmo() -> Value {
        json!({
            "id": "f0c0d4b2a7a95c2d3b0b8e7f0c9b1c0e6d2a6f6f4a9d1d3c3e5b0f9a8c7d6e5f",
            "listing": {
                "method": "psapi",
                "indexed": "2026-12-04T21:30:00Z",
                "stash": { "name": "~price 2 divine", "x": 4, "y": 0 },
                "whisper": "@Exilado Hi, I would like to buy your Doom Visage Visored Helm listed for 2 divine",
                "account": {
                    "name": "Vendedor#1234",
                    "online": { "league": "Standard" },
                    "lastCharacterName": "Exilado",
                    "language": "en_US",
                    "realm": "poe2"
                },
                "price": { "type": "~price", "amount": 2, "currency": "divine" }
            },
            "item": {
                "realm": "poe2",
                "verified": true,
                "w": 2,
                "h": 2,
                "icon": "https://web.poecdn.com/gen/image/elmo.png",
                "league": "Standard",
                "sockets": [{ "group": 0, "type": "rune" }, { "group": 1, "type": "rune" }],
                "name": "Doom Visage",
                "typeLine": "Visored Helm",
                "baseType": "Visored Helm",
                "rarity": "Rare",
                "ilvl": 82,
                "identified": true,
                "properties": [
                    { "name": "[Quality]", "values": [["+20%", 1]], "displayMode": 0, "type": 6 },
                    { "name": "[Armour]", "values": [["231", 1]], "displayMode": 0, "type": 16 },
                    { "name": "[Evasion|Evasion Rating]", "values": [["198", 1]], "displayMode": 0, "type": 17 }
                ],
                "requirements": [
                    { "name": "[Level]", "values": [["65", 0]], "displayMode": 0, "type": 62 },
                    { "name": "[Strength|Str]", "values": [["47", 0]], "displayMode": 1, "type": 63 },
                    { "name": "[Dexterity|Dex]", "values": [["47", 1]], "displayMode": 1, "type": 64 }
                ],
                "socketedItems": [{ "typeLine": "Greater Iron Rune" }, { "typeLine": "Greater Iron Rune" }],
                "runeMods": ["18% increased [Armour], [Evasion] and [EnergyShield|Energy Shield]"],
                "explicitMods": [
                    "+87 to maximum [Life]",
                    "+38% to [Resistances|Fire Resistance]",
                    { "description": "+29% to [Resistances|Cold Resistance]", "mods": [{ "tier": "S3" }] },
                    "54% increased [Armour] and [Evasion]",
                    "+18 to [Strength]"
                ],
                "frameType": 2,
                "extended": {
                    "hashes": { "explicit": [["explicit.stat_3299347043", [0]]] }
                }
            }
        })
    }

    const ELMO: &str = "\
Item Class: Helmets
Rarity: Rare
Doom Visage
Visored Helm
--------
Quality: +20% (augmented)
Armour: 231 (augmented)
Evasion Rating: 198 (augmented)
--------
Requires: Level 65, 47 Str, 47 (augmented) Dex
--------
Sockets: S S
--------
Item Level: 82
--------
18% increased Armour, Evasion and Energy Shield (rune)
--------
+87 to maximum Life
+38% to Fire Resistance
+29% to Cold Resistance
54% increased Armour and Evasion
+18 to Strength";

    #[test]
    fn o_elmo_do_anuncio_vira_o_texto_do_ctrl_c() {
        let anuncio = listing_from_fetch(&elmo(), Some("armour.helmet")).unwrap();
        assert_eq!(anuncio.item_text, ELMO);
        assert_eq!(anuncio.id, "f0c0d4b2a7a95c2d3b0b8e7f0c9b1c0e6d2a6f6f4a9d1d3c3e5b0f9a8c7d6e5f");
        assert_eq!(
            anuncio.price,
            Some(ListingPrice { amount: 2.0, currency: "divine".into(), kind: "~price".into() })
        );
        assert_eq!(
            anuncio.seller,
            ListingSeller {
                account: "Vendedor#1234".into(),
                character: "Exilado".into(),
                presence: Presence::Online,
                instant: false,
            }
        );
        assert_eq!(anuncio.indexed, iso_ms("2026-12-04T21:30:00Z"));
        assert_eq!(anuncio.weight_sum, None, "sem grupo de pesos na busca");
        // Sem a categoria, sem a linha `Item Class:` (o site não manda a classe).
        assert_eq!(anuncio.empty_sockets, 0, "os dois encaixes têm runa");
        let mut meio = elmo();
        meio["item"]["socketedItems"].as_array_mut().unwrap().pop();
        assert_eq!(listing_from_fetch(&meio, None).unwrap().empty_sockets, 1);
        meio["item"].as_object_mut().unwrap().remove("socketedItems");
        assert_eq!(listing_from_fetch(&meio, None).unwrap().empty_sockets, 2);
        let sem_classe = listing_from_fetch(&elmo(), None).unwrap();
        assert_eq!(sem_classe.item_text, ELMO.replacen("Item Class: Helmets\n", "", 1));
        assert!(listing_from_fetch(&elmo(), Some("weapon.one")).unwrap().item_text.starts_with("Rarity: Rare"));
    }

    #[test]
    fn o_texto_e_o_que_o_leitor_de_item_do_app_entende() {
        let item = parse_item(&listing_from_fetch(&elmo(), Some("armour.helmet")).unwrap().item_text).unwrap();
        assert_eq!(item.item_class, "Helmets");
        assert_eq!((item.rarity.as_str(), item.name.as_str(), item.base.as_str()), ("Rare", "Doom Visage", "Visored Helm"));
        assert_eq!((item.item_level, item.quality, item.level_req), (Some(82), Some(20), Some(65)));
        assert_eq!(item.sockets.as_deref(), Some("S S"));
        assert_eq!(item.mods.len(), 6, "a runa e os cinco explícitos: {:#?}", item.mods);
        assert!(!item.corrupted);
    }

    /// Um anel corrompido com encantamento, implícito, fraturado e profanado; o site repete no `explicitMods` as linhas
    /// fraturadas e profanadas, e a busca tinha grupo de pesos (`Sum:`). Vendedor fora, compra imediata, `~b/o`.
    #[test]
    fn o_anel_com_marcas_e_estados() {
        let anel = json!({
            "id": "a1",
            "listing": {
                "indexed": "2026-12-03T08:00:00Z",
                "fee": 3,
                "account": { "name": "Outra#0001", "online": null, "lastCharacterName": "Anelzeiro" },
                "price": { "type": "~b/o", "amount": 35, "currency": "exalted" }
            },
            "item": {
                "name": "Woe Loop",
                "typeLine": "Ruby Ring",
                "baseType": "Ruby Ring",
                "rarity": "Rare",
                "frameType": 2,
                "ilvl": 79,
                "identified": true,
                "corrupted": true,
                "requirements": [{ "name": "Level", "values": [["44", 0]], "displayMode": 0 }],
                "enchantMods": ["+12% to [Resistances|Chaos Resistance]"],
                "implicitMods": ["+26% to [Resistances|Fire Resistance]"],
                "fracturedMods": ["+71 to maximum [Life]"],
                "desecratedMods": ["+15% to all [ElementalDamage|Elemental] [Resistances|Resistances]"],
                "explicitMods": [
                    "+71 to maximum [Life]",
                    "+15% to all [ElementalDamage|Elemental] [Resistances|Resistances]",
                    "+31% to [Resistances|Lightning Resistance]",
                    "+24 to [Intelligence]"
                ],
                "pseudoMods": ["Sum: 412.5"]
            }
        });
        let anuncio = listing_from_fetch(&anel, Some("accessory.ring")).unwrap();
        assert_eq!(
            anuncio.item_text,
            "\
Item Class: Rings
Rarity: Rare
Woe Loop
Ruby Ring
--------
Requires: Level 44
--------
Item Level: 79
--------
+12% to Chaos Resistance (enchant)
--------
+26% to Fire Resistance (implicit)
--------
+71 to maximum Life (fractured)
+15% to all Elemental Resistances (desecrated)
+31% to Lightning Resistance
+24 to Intelligence
--------
Corrupted"
        );
        assert_eq!(anuncio.price.as_ref().map(|p| (p.amount, p.currency.as_str(), p.kind.as_str())), Some((35.0, "exalted", "~b/o")));
        assert_eq!((anuncio.seller.presence, anuncio.seller.instant), (Presence::Offline, true));
        assert_eq!(anuncio.weight_sum, Some(412.5));
        let item = parse_item(&anuncio.item_text).unwrap();
        assert!(item.corrupted);
        assert_eq!(item.mods.len(), 6);

        // Quando o site manda as listas separadas, nada é tirado.
        let mut separado = anel.clone();
        separado["item"]["explicitMods"] = json!(["+31% to [Resistances|Lightning Resistance]", "+24 to [Intelligence]"]);
        separado["item"]["doubleCorrupted"] = json!(true);
        separado["item"]["pseudoMods"] = json!([{ "description": "Sum: 7" }]);
        let separado = listing_from_fetch(&separado, Some("accessory.ring")).unwrap();
        assert_eq!(separado.item_text, anuncio.item_text.replace("\nCorrupted", "\nTwice Corrupted"));
        assert_eq!(separado.weight_sum, Some(7.0));
    }

    /// Arma: as faixas de dano com a marca do elemento, e a propriedade sem valor (a classe) fica de fora. Armadura: o
    /// `Runic Ward`, que o PoB2 leria como modificador, fica de fora. Os estados vão cada um na sua parte.
    #[test]
    fn propriedades_de_arma_e_o_que_o_pob2_nao_le() {
        let besta = json!({
            "name": "Gloom Core",
            "typeLine": "Elegant Crossbow",
            "rarity": "Rare",
            "ilvl": 81,
            "sanctified": true,
            "mirrored": true,
            "properties": [
                { "name": "[Crossbow]", "values": [], "displayMode": 0 },
                { "name": "[Quality]", "values": [["+20%", 1]], "displayMode": 0 },
                { "name": "[Physical] Damage", "values": [["37-148", 1]], "displayMode": 0 },
                { "name": "[Fire] Damage", "values": [["373-601", 4]], "displayMode": 0 },
                { "name": "[Elemental] Damage", "values": [["20-31", 4], ["2-91", 6]], "displayMode": 0 },
                { "name": "[Critical|Critical Hit] Chance", "values": [["5.00%", 0]], "displayMode": 0 },
                { "name": "Attacks per Second", "values": [["1.65", 0]], "displayMode": 0 },
                { "name": "Reload Time", "values": [["0.85", 0]], "displayMode": 0 }
            ],
            "requirements": [
                { "name": "[Strength|Str]", "values": [["89", 0]], "displayMode": 1 },
                { "name": "[Level]", "values": [["78", 0]], "displayMode": 0 }
            ],
            "grantedSkills": [{ "name": "Grants Skill", "values": [["Level 20 Some Skill", 0]] }],
            "implicitMods": ["35% chance to [Pierce] an Enemy"]
        });
        assert_eq!(
            item_text(&besta, Some("Crossbows")).unwrap(),
            "\
Item Class: Crossbows
Rarity: Rare
Gloom Core
Elegant Crossbow
--------
Quality: +20% (augmented)
Physical Damage: 37-148 (augmented)
Fire Damage: 373-601 (fire)
Elemental Damage: 20-31 (fire), 2-91 (lightning)
Critical Hit Chance: 5.00%
Attacks per Second: 1.65
Reload Time: 0.85
--------
Requires: Level 78, 89 Str
--------
Item Level: 81
--------
35% chance to Pierce an Enemy (implicit)
--------
Mirrored
--------
Sanctified"
        );
        let veste = json!({
            "name": "Pain Guardian",
            "typeLine": "Sacramental Robe",
            "frameType": 2,
            "properties": [
                { "name": "[EnergyShield|Energy Shield]", "values": [["600", 1]], "displayMode": 0 },
                { "name": "[RunicWard|Runic Ward]", "values": [["30", 1]], "displayMode": 0 },
                { "name": "Stack Size", "values": [["1/1", 0]], "displayMode": 0 }
            ]
        });
        assert_eq!(
            item_text(&veste, None).unwrap(),
            "Rarity: Rare\nPain Guardian\nSacramental Robe\n--------\nEnergy Shield: 600 (augmented)",
            "a raridade pelo frameType"
        );
    }

    #[test]
    fn magico_normal_e_nao_identificado() {
        let magico = json!({
            "name": "",
            "typeLine": "Hale Wooden Buckler",
            "baseType": "Wooden Buckler",
            "rarity": "Magic",
            "ilvl": 5,
            "properties": [
                { "name": "[Block] chance", "values": [["20%", 0]], "displayMode": 0 },
                { "name": "[Evasion|Evasion Rating]", "values": [["16", 0]], "displayMode": 0 }
            ],
            "explicitMods": ["+12 to maximum [Life]"]
        });
        assert_eq!(
            item_text(&magico, Some("Bucklers")).unwrap(),
            "Item Class: Bucklers\nRarity: Magic\nHale Wooden Buckler\n--------\nBlock chance: 20%\nEvasion Rating: 16\n\
             --------\nItem Level: 5\n--------\n+12 to maximum Life"
        );
        let normal = json!({ "typeLine": "Gold Ring", "rarity": "Normal", "implicitMods": ["+8% to [ItemRarity|Rarity of Items] found"] });
        assert_eq!(
            item_text(&normal, None).unwrap(),
            "Rarity: Normal\nGold Ring\n--------\n+8% to Rarity of Items found (implicit)"
        );
        // Raro não identificado: o jogo mostra só a base, e o `Unidentified` no fim.
        let fechado = json!({ "name": "Ignorado", "typeLine": "Visored Helm", "rarity": "Rare", "identified": false, "ilvl": 70 });
        assert_eq!(
            item_text(&fechado, Some("Helmets")).unwrap(),
            "Item Class: Helmets\nRarity: Rare\nVisored Helm\n--------\nItem Level: 70\n--------\nUnidentified"
        );
        // Nome com os prefixos antigos de formatação e duas linhas num modificador.
        let antigo = json!({
            "name": "<<set:MS>><<set:M>><<set:S>>Doom Loop",
            "typeLine": "Ruby Ring",
            "frameType": 2,
            "explicitMods": [{ "text": "Primeira linha\nSegunda linha" }]
        });
        assert_eq!(item_text(&antigo, None).unwrap(), "Rarity: Rare\nDoom Loop\nRuby Ring\n--------\nPrimeira linha\nSegunda linha");
    }

    #[test]
    fn o_que_nao_e_anuncio_nao_vira_nada() {
        assert!(listing_from_fetch(&json!({ "id": "x" }), None).is_none(), "sem item");
        assert!(listing_from_fetch(&json!({ "item": { "ilvl": 3 } }), None).is_none(), "sem base");
        assert!(item_text(&json!({ "typeLine": "  " }), None).is_none());
        // Sem `listing`: o item vale, sem preço nem vendedor.
        let so_item = listing_from_fetch(&json!({ "item": { "typeLine": "Gold Ring" } }), None).unwrap();
        assert_eq!((so_item.price, so_item.seller.presence, so_item.seller.instant), (None, Presence::Offline, false));
        let sem_quantia = json!({ "item": { "typeLine": "Gold Ring" }, "listing": { "price": { "currency": "chaos" } } });
        assert_eq!(listing_from_fetch(&sem_quantia, None).unwrap().price, None);
    }

    #[test]
    fn os_pesos_das_contas() {
        assert_eq!(StatWeight::defaults(), vec![StatWeight::new("FullDPS", 1.0), StatWeight::new("TotalEHP", 0.5)]);
        assert_eq!(StatWeight::sanitize(&[]), StatWeight::defaults(), "sem nenhum, os de fábrica");
        let pedidos = [
            StatWeight::new(" Life ", 2.0),
            StatWeight::new("Life", 9.0),
            StatWeight::new("Mana", 0.0),
            StatWeight::new("Armour", f64::NAN),
            StatWeight::new("", 1.0),
            StatWeight::new("TotalEHP", 0.25),
        ];
        assert_eq!(StatWeight::sanitize(&pedidos), vec![StatWeight::new("Life", 2.0), StatWeight::new("TotalEHP", 0.25)]);
        assert_eq!(StatWeight::sanitize(&[StatWeight::new("Mana", -1.0)]), StatWeight::defaults());
        assert_eq!(WeightOptions::default(), WeightOptions { include_corrupted: true, include_runes: false });
        let parcial: WeightOptions = serde_json::from_str(r#"{"include_runes":true}"#).unwrap();
        assert_eq!(parcial, WeightOptions { include_corrupted: true, include_runes: true }, "o que falta cai no padrão");
    }

    #[test]
    fn os_pesos_vao_e_voltam_pelo_processo_do_motor() {
        let pesos = TradeWeights {
            slot: "Helmet".into(),
            category: "armour.helmet".into(),
            pob_category: "Helmet".into(),
            item: Some(ItemInfo { name: "Doom Visage, Visored Helm".into(), base: "Visored Helm".into(), rarity: "RARE".into(), unread: 0 }),
            temporary: true,
            stats: StatWeight::defaults(),
            min_weight: 37.5,
            mods: vec![ModWeight { id: "explicit.stat_3299347043".into(), text: "+# to maximum Life".into(), weight: 1.5, gain: 30.0 }],
            query: Some(json!({ "query": { "stats": [{ "type": "weight", "value": { "min": 37.5 } }] } })),
            attributes: vec![SlotAttribute { attr: Attr::Int, have: 96.0, need: 93.0, have_without: 59.0, need_without: 93.0 }],
        };
        let texto = serde_json::to_string(&pesos).unwrap();
        assert_eq!(serde_json::from_str::<TradeWeights>(&texto).unwrap(), pesos);
        // O motor de antes desta conta não manda os atributos.
        let mut antigo = serde_json::to_value(&pesos).unwrap();
        antigo.as_object_mut().unwrap().remove("attributes");
        assert!(serde_json::from_value::<TradeWeights>(antigo).unwrap().attributes.is_empty());
        let anuncio = listing_from_fetch(&elmo(), Some("armour.helmet")).unwrap();
        let texto = serde_json::to_string(&anuncio).unwrap();
        assert_eq!(serde_json::from_str::<TradeListing>(&texto).unwrap(), anuncio);
    }

    #[test]
    fn a_classe_vem_da_categoria_do_site() {
        assert_eq!(class_of_category("armour.helmet"), Some("Helmets"));
        assert_eq!(class_of_category("accessory.ring"), Some("Rings"));
        assert_eq!(class_of_category("weapon.warstaff"), Some("Quarterstaves"));
        assert_eq!(class_of_category("map.tablet"), Some("Tablet"), "a do jogo, no singular");
        assert_eq!(class_of_category("weapon.one"), None, "a categoria genérica do PoB2 não é classe");
        // As de cada escudo, que a busca do PoB2 devolve da 0.28.0 em diante; a de todos continua.
        assert_eq!(class_of_category("armour.towershield"), Some("Tower Shields"));
        assert_eq!(class_of_category("armour.crestshield"), Some("Crest Shields"));
        assert_eq!(class_of_category("armour.targe"), Some("Targes"));
        assert_eq!(class_of_category("armour.shield"), Some("Shields"));
    }
}
