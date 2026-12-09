//! A prévia do item de um anúncio: aparece ao lado da janela de preço quando o jogador passa o mouse no olho
//! da linha, como no Exiled Exchange 2.
//!
//! Porte de `price-tip.ts`. Converte o item que o site de trade devolve (`/api/trade2/fetch`) num formato
//! simples, que o overlay desenha sem regra nenhuma.
//!
//! **O texto é o do site, em inglês**, como no app 0.6.0: o site de trade responde em inglês, e os rótulos
//! fixos daqui (`Stack Size`, `Requires`, `Item Level`, `Sockets`, `Corrupted`…) são os do jogo em inglês, para a
//! prévia ler igual ao resto do item.

use std::sync::LazyLock;

use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// De que parte do item a linha vem: decide a cor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipKind {
    Prop,
    Req,
    Socket,
    Enchant,
    Rune,
    Implicit,
    Explicit,
    Fractured,
    Desecrated,
    Crafted,
    State,
    Desc,
    Flavour,
}

/// Uma linha da prévia.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TipLine {
    pub kind: TipKind,
    /// A parte em cinza (o nome da propriedade).
    pub label: Option<String>,
    /// A parte em destaque (o valor).
    pub text: String,
    /// A cor do valor, como o site manda: 1 aumentado, 4 fogo, 5 frio, 6 raio, 7 caos, 9 corrompido.
    pub tone: Option<i64>,
    /// O tier do modificador (`P1`, `S3`…).
    pub tier: Option<String>,
}

impl TipLine {
    fn new(kind: TipKind, text: impl Into<String>) -> Self {
        Self { kind, label: None, text: text.into(), tone: None, tier: None }
    }

    fn labeled(kind: TipKind, label: impl Into<String>, text: impl Into<String>) -> Self {
        Self { label: Some(label.into()), ..Self::new(kind, text) }
    }
}

/// A raridade, que pinta o título.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TipRarity {
    #[default]
    Normal,
    Magic,
    Rare,
    Unique,
    Currency,
    Gem,
}

/// O item pronto para desenhar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TipItem {
    /// Endereço do ícone no `web.poecdn.com`, ou vazio. O overlay não baixa nada: fica para quando houver cache.
    pub icon: String,
    pub title: Vec<String>,
    pub rarity: TipRarity,
    /// Blocos separados por uma linha, como no jogo.
    pub sections: Vec<Vec<TipLine>>,
}

/// `[Resistances|Fire Resistance]` → `Fire Resistance`; `[Armour]` → `Armour`.
pub fn clean_markup(text: &str) -> String {
    static COM_BARRA: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\[([^\]|]*)\|([^\]]*)\]").expect("padrão fixo"));
    static SEM_BARRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[([^\]]*)\]").expect("padrão fixo"));
    let texto = COM_BARRA.replace_all(text, "$2");
    SEM_BARRA.replace_all(&texto, "$1").trim().to_owned()
}

fn rarity_of(item: &Value) -> TipRarity {
    let r = item.get("rarity").and_then(Value::as_str).unwrap_or_default().to_lowercase();
    match r.as_str() {
        "magic" => return TipRarity::Magic,
        "rare" => return TipRarity::Rare,
        "unique" => return TipRarity::Unique,
        "gem" => return TipRarity::Gem,
        "currency" => return TipRarity::Currency,
        _ => {}
    }
    match item.get("frameType").and_then(Value::as_i64) {
        Some(1) => TipRarity::Magic,
        Some(2) => TipRarity::Rare,
        Some(3) => TipRarity::Unique,
        Some(4) => TipRarity::Gem,
        Some(5) => TipRarity::Currency,
        _ => TipRarity::Normal,
    }
}

/// Um valor de propriedade: `["+20%", 1]` → (`+20%`, 1).
fn prop_values(prop: &Value) -> Vec<(String, i64)> {
    prop.get("values")
        .and_then(Value::as_array)
        .map(|valores| {
            valores
                .iter()
                .filter_map(|par| {
                    let par = par.as_array()?;
                    let texto = match par.first()? {
                        Value::String(texto) => texto.clone(),
                        outro => outro.to_string(),
                    };
                    Some((clean_markup(&texto), par.get(1).and_then(Value::as_i64).unwrap_or(0)))
                })
                .collect()
        })
        .unwrap_or_default()
}

fn prop_line(prop: &Value, kind: TipKind) -> Option<TipLine> {
    static LUGAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{(\d+)\}").expect("padrão fixo"));
    let valores = prop_values(prop);
    let tone = valores.iter().map(|(_, tom)| *tom).find(|tom| *tom != 0);
    let nome = clean_markup(prop.get("name").and_then(Value::as_str).unwrap_or_default());
    let modo = prop.get("displayMode").and_then(Value::as_i64);
    if modo == Some(3) {
        // Formato com {0}, {1}…: o texto inteiro é o valor.
        let texto = LUGAR.replace_all(&nome, |achado: &regex::Captures<'_>| {
            achado[1].parse::<usize>().ok().and_then(|i| valores.get(i)).map(|(v, _)| v.clone()).unwrap_or_default()
        });
        return Some(TipLine { tone, ..TipLine::new(kind, texto.into_owned()) });
    }
    let juntos = valores.iter().map(|(v, _)| v.as_str()).collect::<Vec<_>>().join(", ");
    if valores.is_empty() {
        return (!nome.is_empty()).then(|| TipLine::new(kind, nome));
    }
    if modo == Some(1) {
        return Some(TipLine { tone, ..TipLine::labeled(kind, format!(" {nome}"), juntos) });
    }
    Some(TipLine { tone, ..TipLine::labeled(kind, format!("{nome}: "), juntos) })
}

/// Os modificadores de uma lista do site: texto (formato antigo) ou `{ description, mods: [{ tier }] }`.
fn mods(item: &Value, field: &str, kind: TipKind) -> Vec<TipLine> {
    let Some(lista) = item.get(field).and_then(Value::as_array) else { return Vec::new() };
    lista
        .iter()
        .map(|m| match m {
            Value::String(texto) => TipLine::new(kind, clean_markup(texto)),
            outro => {
                let texto = outro
                    .get("description")
                    .or_else(|| outro.get("text"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let tiers: Vec<&str> = outro
                    .get("mods")
                    .and_then(Value::as_array)
                    .map(|lista| lista.iter().filter_map(|x| x.get("tier")?.as_str()).filter(|t| !t.is_empty()).collect())
                    .unwrap_or_default();
                let tier = (!tiers.is_empty()).then(|| tiers.join(" + "));
                TipLine { tier, ..TipLine::new(kind, clean_markup(texto)) }
            }
        })
        .collect()
}

fn text_of<'a>(item: &'a Value, field: &str) -> Option<&'a str> {
    item.get(field).and_then(Value::as_str).filter(|texto| !texto.trim().is_empty())
}

/// A prévia a partir do item do anúncio; `None` se não houver o que mostrar.
pub fn to_tip(item: &Value) -> Option<TipItem> {
    if !item.is_object() {
        return None;
    }
    let rarity = rarity_of(item);
    let title: Vec<String> = [text_of(item, "name"), text_of(item, "typeLine").or_else(|| text_of(item, "baseType"))]
        .into_iter()
        .flatten()
        .map(clean_markup)
        .collect();
    if title.is_empty() {
        return None;
    }
    let mut sections: Vec<Vec<TipLine>> = Vec::new();
    let mut push = |linhas: Vec<TipLine>| {
        let linhas: Vec<TipLine> = linhas.into_iter().filter(|linha| !linha.text.is_empty()).collect();
        if !linhas.is_empty() {
            sections.push(linhas);
        }
    };
    let lista = |campo: &str| item.get(campo).and_then(Value::as_array).cloned().unwrap_or_default();

    let mut props: Vec<TipLine> = lista("properties").iter().filter_map(|p| prop_line(p, TipKind::Prop)).collect();
    if let Some(pilha) = item.get("stackSize").and_then(Value::as_u64).filter(|n| *n > 0) {
        let maximo = item.get("maxStackSize").and_then(Value::as_u64).map(|m| format!("/{m}")).unwrap_or_default();
        props.push(TipLine::labeled(TipKind::Prop, "Stack Size: ", format!("{pilha}{maximo}")));
    }
    push(props);

    let exigencias = lista("requirements");
    if exigencias.iter().any(|p| prop_line(p, TipKind::Req).is_some()) {
        let partes: Vec<String> = exigencias
            .iter()
            .map(|p| {
                let nome = clean_markup(p.get("name").and_then(Value::as_str).unwrap_or_default());
                let valores: Vec<String> = prop_values(p).into_iter().map(|(v, _)| v).collect();
                format!("{nome} {}", valores.join(", ")).trim().to_owned()
            })
            .collect();
        push(vec![TipLine::labeled(TipKind::Req, "Requires: ", partes.join(", "))]);
    }
    if let Some(nivel) = item.get("ilvl").and_then(Value::as_u64).filter(|n| *n > 0) {
        push(vec![TipLine::labeled(TipKind::Prop, "Item Level: ", nivel.to_string())]);
    }
    let soquetes = lista("sockets");
    if !soquetes.is_empty() {
        let encaixados: Vec<String> = lista("socketedItems")
            .iter()
            .filter_map(|s| text_of(s, "typeLine").or_else(|| text_of(s, "baseType")))
            .map(clean_markup)
            .filter(|nome| !nome.is_empty())
            .collect();
        let resto = if encaixados.is_empty() { String::new() } else { format!(" ({})", encaixados.join(", ")) };
        push(vec![TipLine::labeled(TipKind::Socket, "Sockets: ", format!("{}{resto}", soquetes.len()))]);
    }
    push(mods(item, "enchantMods", TipKind::Enchant));
    push(mods(item, "runeMods", TipKind::Rune));
    push(mods(item, "implicitMods", TipKind::Implicit));
    let mut explicitos = mods(item, "fracturedMods", TipKind::Fractured);
    explicitos.extend(mods(item, "desecratedMods", TipKind::Desecrated));
    explicitos.extend(mods(item, "mutatedMods", TipKind::Desecrated));
    explicitos.extend(mods(item, "explicitMods", TipKind::Explicit));
    explicitos.extend(mods(item, "craftedMods", TipKind::Crafted));
    push(explicitos);
    push(
        ["descrText", "secDescrText"]
            .into_iter()
            .filter_map(|campo| text_of(item, campo))
            .map(|texto| TipLine::new(TipKind::Desc, clean_markup(texto)))
            .collect(),
    );
    push(
        lista("flavourText")
            .iter()
            .filter_map(Value::as_str)
            .map(|texto| TipLine::new(TipKind::Flavour, clean_markup(texto)))
            .collect(),
    );
    let flag = |campo: &str| item.get(campo).and_then(Value::as_bool);
    let mut estados = Vec::new();
    let estado = |texto: &str, tom: i64| TipLine { tone: Some(tom), ..TipLine::new(TipKind::State, texto) };
    if flag("corrupted") == Some(true) {
        estados.push(estado("Corrupted", 9));
    }
    if flag("sanctified") == Some(true) {
        estados.push(estado("Sanctified", 9));
    }
    if flag("mirrored") == Some(true) {
        estados.push(estado("Mirrored", 1));
    }
    if flag("identified") == Some(false) {
        estados.push(estado("Unidentified", 9));
    }
    push(estados);

    // Só o endereço do próprio CDN do jogo: nada que venha de fora vira pedido para outro lugar.
    let icon = text_of(item, "icon").filter(|url| url.starts_with("https://web.poecdn.com/")).unwrap_or_default();
    Some(TipItem { icon: icon.to_owned(), title, rarity, sections })
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_marcacao_do_site_vira_texto() {
        assert_eq!(clean_markup("[Resistances|Fire Resistance]"), "Fire Resistance");
        assert_eq!(clean_markup("+20 to [Armour]"), "+20 to Armour");
        assert_eq!(clean_markup("  sem nada  "), "sem nada");
    }

    /// Um anel raro como o site manda: título, propriedades, exigências, nível, modificadores com tier e estado.
    #[test]
    fn o_item_do_anuncio_vira_previa() {
        let item = json!({
            "name": "Doom Loop",
            "typeLine": "Ruby Ring",
            "frameType": 2,
            "ilvl": 81,
            "corrupted": true,
            "icon": "https://web.poecdn.com/gen/image/ring.png",
            "properties": [
                { "name": "[Quality]", "values": [["+20%", 1]], "displayMode": 0 },
                { "name": "Rings" , "values": [], "displayMode": 0 }
            ],
            "requirements": [{ "name": "Level", "values": [["60", 0]], "displayMode": 0 }],
            "implicitMods": ["+25% to [Resistances|Fire Resistance]"],
            "explicitMods": [
                { "description": "+80 to maximum Life", "mods": [{ "tier": "P1" }] },
                "+30% to Cold Resistance"
            ],
            "craftedMods": ["+10 to Dexterity"]
        });
        let tip = to_tip(&item).unwrap();
        assert_eq!(tip.title, vec!["Doom Loop", "Ruby Ring"]);
        assert_eq!(tip.rarity, TipRarity::Rare);
        assert_eq!(tip.icon, "https://web.poecdn.com/gen/image/ring.png");
        // Propriedades, exigências, nível, implícito, explícitos e estado.
        assert_eq!(tip.sections.len(), 6, "{:#?}", tip.sections);
        assert_eq!(tip.sections[0][0].label.as_deref(), Some("Quality: "));
        assert_eq!(tip.sections[0][0].text, "+20%");
        assert_eq!(tip.sections[0][0].tone, Some(1));
        assert_eq!(tip.sections[0][1].text, "Rings");
        assert_eq!(tip.sections[1][0].text, "Level 60");
        assert_eq!(tip.sections[2][0].text, "81");
        assert_eq!(tip.sections[3][0].text, "+25% to Fire Resistance");
        assert_eq!(tip.sections[4][0].tier.as_deref(), Some("P1"));
        assert_eq!(tip.sections[4].len(), 3);
        assert_eq!(tip.sections[4][2].kind, TipKind::Crafted);
        assert_eq!(tip.sections[5][0].text, "Corrupted");
    }

    #[test]
    fn formato_com_lugares_e_valor_antes_do_nome() {
        let item = json!({
            "typeLine": "Divine Orb",
            "frameType": 5,
            "stackSize": 3,
            "maxStackSize": 20,
            "properties": [
                { "name": "Adds {0} to {1} Fire Damage", "values": [["3", 4], ["6", 4]], "displayMode": 3 },
                { "name": "Charges", "values": [["2", 0]], "displayMode": 1 }
            ]
        });
        let tip = to_tip(&item).unwrap();
        assert_eq!(tip.rarity, TipRarity::Currency);
        let linhas = &tip.sections[0];
        assert_eq!(linhas[0].text, "Adds 3 to 6 Fire Damage");
        assert_eq!(linhas[0].tone, Some(4));
        assert_eq!((linhas[1].text.as_str(), linhas[1].label.as_deref()), ("2", Some(" Charges")));
        assert_eq!(linhas[2].text, "3/20");
    }

    /// Ícone fora do CDN do jogo não passa; item sem nome não vira prévia.
    #[test]
    fn so_o_cdn_do_jogo_e_so_item_com_nome() {
        let tip = to_tip(&json!({ "typeLine": "Ring", "icon": "https://evil.example/x.png" })).unwrap();
        assert!(tip.icon.is_empty());
        assert!(to_tip(&json!({ "ilvl": 3 })).is_none());
        assert!(to_tip(&Value::Null).is_none());
    }

    #[test]
    fn soquetes_e_estados() {
        let item = json!({
            "typeLine": "Expert Plate",
            "sockets": [{}, {}],
            "socketedItems": [{ "typeLine": "Greater Iron Rune" }],
            "identified": false,
            "mirrored": true,
            "sanctified": true
        });
        let tip = to_tip(&item).unwrap();
        assert_eq!(tip.sections[0][0].text, "2 (Greater Iron Rune)");
        let estados: Vec<&str> = tip.sections[1].iter().map(|l| l.text.as_str()).collect();
        assert_eq!(estados, ["Sanctified", "Mirrored", "Unidentified"]);
    }
}
