//! O resultado da checagem de preço: o que o site e o poe.ninja devolveram, já pronto para a janela.
//!
//! Porte das contas de `price.service.ts` (linhas da lista, câmbio, referência do poe.ninja, formato dos preços,
//! "há quanto tempo") e de `price-check.component.ts` (estimativa dos raros, chips numéricos, os ciclos de raridade
//! e de corrompido) e do `priceTick()` do `main.cjs` (quando a janela fecha sozinha).
//!
//! Nada aqui busca nada: a rede é do `gde-net`, e quem chama entrega o JSON já recebido. Tudo se testa com
//! `cargo test`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::config::{CoreCurrency, GameNames};
use crate::economy::Kind;
use crate::i18n::{Dictionary, UiLang};
use crate::overlay::{Point, Rect};
use crate::price::{Corrupted, ItemFilterState, NumFilter, PriceData, PriceMode, PricePlan, RarityOption};
use crate::price::tablet;
use crate::price::tip::{to_tip, TipItem};

// ─────────────────────────── as moedas ───────────────────────────

/// Quanto vale cada moeda em Divine, e quantas Exalted/Chaos valem 1 Divine (poe.ninja, tipo `Currency`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CurrencyValues {
    values: HashMap<String, f64>,
    rates: HashMap<String, f64>,
}

impl CurrencyValues {
    /// `lines` = (id do poe.ninja, valor em Divine). A moeda primária vale 1.
    pub fn new<'a>(
        lines: impl IntoIterator<Item = (&'a str, f64)>,
        rates: impl IntoIterator<Item = (&'a str, f64)>,
        primary: &str,
    ) -> Self {
        let mut values: HashMap<String, f64> = lines.into_iter().map(|(id, v)| (id.to_owned(), v)).collect();
        values.insert(if primary.is_empty() { "divine" } else { primary }.to_owned(), 1.0);
        Self { values, rates: rates.into_iter().map(|(id, v)| (id.to_owned(), v)).collect() }
    }

    /// Valor de `amount` unidades da moeda `id`, em Divine.
    pub fn to_div(&self, id: &str, amount: f64) -> Option<f64> {
        self.values.get(id).map(|valor| valor * amount)
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

/// O id da moeda núcleo no poe.ninja.
pub const fn core_id(core: CoreCurrency) -> &'static str {
    match core {
        CoreCurrency::Exalted => "exalted",
        CoreCurrency::Chaos => "chaos",
    }
}

/// Um número curto, no jeito do idioma: `1.234,5` ou `1,234.5`. Mais de 100 sem casas; mais de 10 com uma; o resto
/// com duas.
pub fn num(n: f64, lang: UiLang) -> String {
    if !n.is_finite() {
        return "—".to_owned();
    }
    let arredondado = if n.abs() >= 100.0 {
        n.round()
    } else if n.abs() >= 10.0 {
        (n * 10.0).round() / 10.0
    } else {
        (n * 100.0).round() / 100.0
    };
    let (milhar, decimal) = match lang {
        UiLang::En => (',', '.'),
        UiLang::PtBr => ('.', ','),
    };
    let texto = format!("{:.2}", arredondado.abs());
    let (inteiro, fracao) = texto.split_once('.').unwrap_or((texto.as_str(), ""));
    let fracao = fracao.trim_end_matches('0');
    let mut grupos = String::new();
    for (i, c) in inteiro.chars().enumerate() {
        if i > 0 && (inteiro.len() - i).is_multiple_of(3) {
            grupos.push(milhar);
        }
        grupos.push(c);
    }
    let sinal = if arredondado < 0.0 { "-" } else { "" };
    if fracao.is_empty() {
        format!("{sinal}{grupos}")
    } else {
        format!("{sinal}{grupos}{decimal}{fracao}")
    }
}

/// `1,5 div` ou `420 ex`: a unidade mais legível, na moeda núcleo escolhida.
pub fn format_div(div: Option<f64>, core: CoreCurrency, values: &CurrencyValues, lang: UiLang) -> String {
    let Some(div) = div else { return "—".to_owned() };
    let (quantia, moeda) = best_unit(div, core, values);
    let unidade = match moeda {
        "exalted" => "ex",
        "chaos" => "c",
        _ => "div",
    };
    format!("{} {unidade}", num(quantia, lang))
}

/// A moeda em que um valor em Divine se lê melhor, e quanto dela: abaixo de 0,8 div, a moeda núcleo (quando o câmbio
/// dela é conhecido); daí para cima, Divine. A moeda volta como o id do poe.ninja (`divine`, `exalted`, `chaos`).
pub fn best_unit(div: f64, core: CoreCurrency, values: &CurrencyValues) -> (f64, &'static str) {
    match values.rates.get(core_id(core)).copied() {
        Some(taxa) if div < 0.8 => (div * taxa, core_id(core)),
        _ => (div, "divine"),
    }
}

// ─────────────────────────── o tempo ───────────────────────────

/// Dias desde 1970-01-01 (algoritmo de Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `2026-12-01T22:13:45Z` (o `indexed` do site) em milissegundos desde 1970. Só UTC, que é o que o site manda.
pub fn iso_ms(text: &str) -> Option<i64> {
    let text = text.trim();
    let (data, hora) = text.split_once('T')?;
    let mut d = data.split('-').map(|p| p.parse::<i64>().ok());
    let (ano, mes, dia) = (d.next()??, d.next()??, d.next()??);
    let hora = hora.trim_end_matches('Z');
    let hora = hora.split(['+']).next()?;
    let mut h = hora.split(':');
    let horas: i64 = h.next()?.parse().ok()?;
    let minutos: i64 = h.next()?.parse().ok()?;
    let segundos: f64 = h.next().unwrap_or("0").parse().ok()?;
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    let dias = days_from_civil(ano, mes, dia);
    Some((dias * 86_400 + horas * 3600 + minutos * 60) * 1000 + (segundos * 1000.0) as i64)
}

/// "há 5 min", "ontem", "há 2 meses": o `Intl.RelativeTimeFormat` curto do app em Electron.
pub fn ago(dict: Dictionary, now_ms: i64, then_ms: Option<i64>) -> String {
    let Some(then) = then_ms else { return "—".to_owned() };
    let minutos = ((now_ms - then) as f64 / 60_000.0).round().max(0.0) as i64;
    let n = |chave: &str, valor: i64| dict.tp(chave, &[("n", &valor.to_string())]);
    if minutos == 0 {
        return dict.t("pcheck.ago.now");
    }
    if minutos < 60 {
        return n("pcheck.ago.min", minutos);
    }
    if minutos < 60 * 24 {
        return n("pcheck.ago.hour", (minutos as f64 / 60.0).round() as i64);
    }
    let dias = (minutos as f64 / 1440.0).round() as i64;
    if dias == 1 {
        return dict.t("pcheck.ago.yesterday");
    }
    if dias < 30 {
        return n("pcheck.ago.day", dias);
    }
    n("pcheck.ago.month", dias / 30)
}

// ─────────────────────────── os anúncios ───────────────────────────

/// O vendedor está online, ausente ou fora.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Presence {
    Online,
    Afk,
    #[default]
    Offline,
}

impl Presence {
    /// O estado a partir da conta do anúncio (`listing.account`): `online` nulo ou ausente é fora.
    pub(crate) fn of(account: &Value) -> Self {
        match account.get("online") {
            Some(Value::Null) | None => Self::Offline,
            Some(online) if online.get("status").and_then(Value::as_str) == Some("afk") => Self::Afk,
            Some(_) => Self::Online,
        }
    }

    /// A chave do dicionário com o nome do estado.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Online => "price.status.online",
            Self::Afk => "price.status.afk",
            Self::Offline => "price.status.offline",
        }
    }
}

/// Um anúncio da busca de itens.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ListingRow {
    pub id: String,
    pub amount: f64,
    /// O id da moeda no site (`exalted`, `divine`…).
    pub currency: String,
    /// O nome da moeda, como o site escreve (`Exalted Orb`).
    pub currency_text: String,
    /// Valor em Divine, se o poe.ninja conhece a moeda.
    pub div: Option<f64>,
    /// Quando foi anunciado (ms desde 1970).
    pub indexed: Option<i64>,
    pub presence: Presence,
    /// Compra imediata (o anúncio tem taxa).
    pub instant: bool,
    pub account: String,
    pub ign: String,
    pub ilvl: Option<u32>,
    /// Tábua: quantas utilizações restam.
    pub uses: Option<u32>,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    pub corrupted: bool,
    /// Quantos anúncios iguais do mesmo vendedor foram juntados.
    pub count: u32,
    /// O dano por segundo da arma, que o site calcula.
    pub dps: Option<f64>,
    /// A prévia do item.
    pub tip: Option<TipItem>,
}

fn s<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter().try_fold(value, |atual, campo| atual.get(*campo))
}

fn s_str<'a>(value: &'a Value, path: &[&str]) -> &'a str {
    s(value, path).and_then(Value::as_str).unwrap_or_default()
}

/// O primeiro inteiro do texto (`+20%` → 20).
fn first_int(text: &str) -> Option<u32> {
    let inicio = text.find(|c: char| c.is_ascii_digit())?;
    let digitos: String = text[inicio..].chars().take_while(char::is_ascii_digit).collect();
    digitos.parse().ok().filter(|n| *n != 0)
}

/// Os anúncios que o `fetch` devolveu, na ordem do site.
pub fn to_rows(items: &[Value], data: &PriceData, values: &CurrencyValues) -> Vec<ListingRow> {
    items
        .iter()
        .filter(|r| r.is_object())
        .map(|r| {
            let preco = s(r, &["listing", "price"]);
            let amount = preco.and_then(|p| p.get("amount")).and_then(Value::as_f64).unwrap_or(0.0);
            let currency = preco.and_then(|p| p.get("currency")).and_then(Value::as_str).unwrap_or_default();
            let item = r.get("item").unwrap_or(&Value::Null);
            let prop = |nome: &str| {
                item.get("properties")
                    .and_then(Value::as_array)
                    .and_then(|lista| lista.iter().find(|p| p.get("name").and_then(Value::as_str) == Some(nome)))
                    .and_then(|p| s(p, &["values"])?.get(0)?.get(0)?.as_str())
                    .and_then(first_int)
            };
            let account = s(r, &["listing", "account"]).unwrap_or(&Value::Null);
            ListingRow {
                id: r.get("id").and_then(Value::as_str).unwrap_or_default().to_owned(),
                amount,
                currency: currency.to_owned(),
                currency_text: data
                    .currency(currency)
                    .map(|c| c.text.clone())
                    .unwrap_or_else(|| if currency.is_empty() { "—".to_owned() } else { currency.to_owned() }),
                div: preco.and_then(|_| values.to_div(currency, amount)),
                indexed: iso_ms(s_str(r, &["listing", "indexed"])),
                presence: Presence::of(account),
                instant: s(r, &["listing", "fee"]).is_some_and(|fee| !fee.is_null()),
                account: s_str(account, &["name"]).to_owned(),
                ign: s_str(account, &["lastCharacterName"]).to_owned(),
                ilvl: item.get("ilvl").and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()),
                uses: tablet::listing_uses(item),
                level: prop("Level"),
                quality: prop("Quality"),
                corrupted: item.get("corrupted").and_then(Value::as_bool).unwrap_or(false),
                count: 1,
                dps: s(item, &["extended", "dps"]).and_then(Value::as_f64),
                tip: to_tip(item),
            }
        })
        .collect()
}

/// Junta anúncios repetidos do mesmo vendedor pelo mesmo preço.
pub fn group(rows: Vec<ListingRow>) -> Vec<ListingRow> {
    let mut out: Vec<ListingRow> = Vec::new();
    for row in rows {
        match out
            .iter_mut()
            .find(|o| o.account == row.account && o.currency == row.currency && o.amount == row.amount)
        {
            Some(mesmo) => mesmo.count += 1,
            None => out.push(row),
        }
    }
    out
}

/// O valor em Divine de cada linha, depois de o câmbio do poe.ninja chegar.
pub fn revalue(rows: &mut [ListingRow], values: &CurrencyValues) {
    for row in rows {
        if !row.currency.is_empty() {
            row.div = values.to_div(&row.currency, row.amount);
        }
    }
}

/// Uma oferta do mercado de câmbio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulkRow {
    /// A moeda que o vendedor quer.
    pub have: String,
    pub have_text: String,
    /// Quanto da moeda do comprador por 1 unidade do item.
    pub rate: f64,
    pub stock: f64,
    pub indexed: Option<i64>,
    pub presence: Presence,
    pub account: String,
    pub ign: String,
    pub div: Option<f64>,
}

/// Quantas ofertas de câmbio aparecem.
pub const BULK_ROWS: usize = 12;

/// As ofertas do câmbio, a mais barata primeiro (em Divine; sem valor conhecido vai para o fim).
pub fn to_bulk(result: &[Value], data: &PriceData, values: &CurrencyValues) -> Vec<BulkRow> {
    let mut rows: Vec<BulkRow> = result
        .iter()
        .filter_map(|raw| {
            let listing = raw.get("listing")?;
            let oferta = listing.get("offers")?.get(0)?;
            let quantos = s(oferta, &["item", "amount"]).and_then(Value::as_f64).filter(|n| *n != 0.0)?;
            let moeda = s_str(oferta, &["exchange", "currency"]);
            let rate = s(oferta, &["exchange", "amount"]).and_then(Value::as_f64).unwrap_or(0.0) / quantos;
            let account = listing.get("account").unwrap_or(&Value::Null);
            Some(BulkRow {
                have: moeda.to_owned(),
                have_text: data.currency(moeda).map_or_else(|| moeda.to_owned(), |c| c.text.clone()),
                rate,
                stock: s(oferta, &["item", "stock"]).and_then(Value::as_f64).unwrap_or(0.0),
                indexed: iso_ms(s_str(listing, &["indexed"])),
                presence: Presence::of(account),
                account: s_str(account, &["name"]).to_owned(),
                ign: s_str(account, &["lastCharacterName"]).to_owned(),
                div: values.to_div(moeda, rate),
            })
        })
        .collect();
    sort_bulk(&mut rows);
    rows.truncate(BULK_ROWS);
    rows
}

fn sort_bulk(rows: &mut [BulkRow]) {
    rows.sort_by(|a, b| a.div.unwrap_or(f64::INFINITY).total_cmp(&b.div.unwrap_or(f64::INFINITY)));
}

/// O câmbio chegou depois das ofertas: recalcula e reordena.
pub fn revalue_bulk(rows: &mut [BulkRow], values: &CurrencyValues) {
    for row in rows.iter_mut() {
        row.div = values.to_div(&row.have, row.rate);
    }
    sort_bulk(rows);
}

/// As moedas que o comprador oferece no câmbio: a núcleo, Divine e Chaos, sem repetir e sem a que se procura.
pub fn bulk_have(core: CoreCurrency, want: &str) -> Vec<String> {
    let mut have: Vec<String> = Vec::new();
    for id in [core_id(core), "divine", "chaos"] {
        if id != want && !have.iter().any(|h| h == id) {
            have.push(id.to_owned());
        }
    }
    have
}

// ─────────────────────────── o poe.ninja ───────────────────────────

/// Uma linha de preço do poe.ninja, sem o tipo da rede.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NinjaEntry {
    pub id: String,
    pub name: String,
    pub value: f64,
    pub change: Option<f64>,
    pub volume: Option<f64>,
    pub details_id: String,
    pub spark: Vec<Option<f64>>,
}

/// Um item parecido em valor.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Related {
    pub name: String,
    pub div: f64,
}

/// O preço de referência do poe.ninja.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NinjaRef {
    pub name: String,
    pub div: f64,
    pub change: Option<f64>,
    pub volume: Option<f64>,
    /// Vazio fora da página de Currency, que é a única com endereço conhecido.
    pub url: String,
    /// Os últimos 7 dias, do mais antigo ao mais recente.
    pub spark: Vec<f64>,
    pub related: Vec<Related>,
    /// Quantos anúncios o poe.ninja viu (só nos únicos).
    #[serde(default)]
    pub listings: Option<u64>,
    /// O preço é o do único corrompido (só nos únicos).
    #[serde(default)]
    pub corrupted: bool,
}

const NINJA_BASE: &str = "https://poe.ninja/poe2/economy";

/// O endereço da moeda no poe.ninja (só a página de Currency tem endereço conhecido).
pub fn ninja_url(league: &str, group: &str, details_id: &str) -> String {
    if group != "Currency" || details_id.is_empty() {
        return String::new();
    }
    // A mesma regra da Economia: a hardcore tem o `hc` no fim ("HC Runes of Aldur" é `runesofaldurhc`).
    let liga = crate::economy::ninja_league(league);
    format!("{NINJA_BASE}/{liga}/currency/{details_id}")
}

/// A referência do item `id`, com até dois vizinhos de cada lado em valor.
pub fn ninja_ref(lines: &[NinjaEntry], id: &str, group: &str, league: &str) -> Option<NinjaRef> {
    let linha = lines.iter().find(|l| l.id == id)?;
    let mut ordem: Vec<&NinjaEntry> = lines.iter().filter(|l| l.value > 0.0).collect();
    ordem.sort_by(|a, b| a.value.total_cmp(&b.value));
    let related = match ordem.iter().position(|l| l.id == id) {
        Some(em) => ordem[em.saturating_sub(2)..em]
            .iter()
            .chain(ordem.iter().skip(em + 1).take(2))
            .map(|l| Related { name: l.name.clone(), div: l.value })
            .collect(),
        None => Vec::new(),
    };
    Some(NinjaRef {
        name: linha.name.clone(),
        div: linha.value,
        change: linha.change,
        volume: linha.volume,
        url: ninja_url(league, group, &linha.details_id),
        spark: linha.spark.iter().flatten().copied().collect(),
        related,
        listings: None,
        corrupted: false,
    })
}

/// Um único no poe.ninja, sem o tipo da rede.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UniqueEntry {
    pub name: String,
    pub base: String,
    /// Em Divine.
    pub value: f64,
    pub change: Option<f64>,
    pub listings: Option<u64>,
    pub corrupted: bool,
    pub details_id: String,
    pub spark: Vec<Option<f64>>,
}

/// Os tipos de únicos do poe.ninja, pela categoria do site de trade (o prefixo dela): o id do tipo e a parte do
/// endereço da página. O patuá vem antes dos frascos: os dois são `flask.` no site, e no poe.ninja são páginas
/// diferentes. A aljava e os escudos da 1.0 ficam em Armours, como no poe.ninja (visto em 15/12/2026).
const UNIQUE_KINDS: &[(&str, Kind)] = &[
    ("weapon.", Kind { id: "UniqueWeapons", slug: "unique-weapons" }),
    ("armour.", Kind { id: "UniqueArmours", slug: "unique-armours" }),
    ("accessory.", Kind { id: "UniqueAccessories", slug: "unique-accessories" }),
    ("flask.charm", Kind { id: "UniqueCharms", slug: "unique-charms" }),
    ("flask.", Kind { id: "UniqueFlasks", slug: "unique-flasks" }),
    ("jewel", Kind { id: "UniqueJewels", slug: "unique-jewels" }),
    ("sanctum.relic", Kind { id: "UniqueSanctumRelics", slug: "unique-relics" }),
    ("map.tablet", Kind { id: "UniqueTablets", slug: "unique-tablets" }),
];

/// O tipo de únicos do poe.ninja para a classe do item (a linha `Item Class:`, em inglês). `None`: o poe.ninja não tem
/// página de únicos para ela.
pub fn ninja_unique_kind(item_class: &str) -> Option<Kind> {
    let category = crate::price::CLASS_TO_CATEGORY.iter().find(|(class, _)| *class == item_class)?.1;
    UNIQUE_KINDS.iter().find(|(prefix, _)| category.starts_with(prefix)).map(|(_, kind)| *kind)
}

/// A linha do único `name` na base `base`. A base decide: a mesma arma numa base `Runeforged …` é outra linha, com
/// outro preço. Sem a base exata, vale o nome só quando todas as linhas dele são da mesma base. Com o mesmo único
/// corrompido e não, fica a do estado do item. Linha sem preço não conta.
pub fn unique_line<'a>(lines: &'a [UniqueEntry], name: &str, base: &str, corrupted: bool) -> Option<&'a UniqueEntry> {
    let same = |a: &str, b: &str| a.trim().eq_ignore_ascii_case(b.trim());
    let by_name: Vec<&UniqueEntry> = lines.iter().filter(|line| line.value > 0.0 && same(&line.name, name)).collect();
    let exact: Vec<&UniqueEntry> = by_name.iter().copied().filter(|line| same(&line.base, base)).collect();
    let pool = if !exact.is_empty() {
        exact
    } else if by_name.windows(2).all(|pair| same(&pair[0].base, &pair[1].base)) {
        by_name
    } else {
        return None;
    };
    pool.iter().find(|line| line.corrupted == corrupted).or_else(|| pool.first()).copied()
}

/// A referência do poe.ninja de um único: o valor, a variação dos 7 dias, quantos anúncios e a página dele.
pub fn unique_ref(line: &UniqueEntry, kind: Kind, league: &str) -> NinjaRef {
    let url = if line.details_id.is_empty() {
        String::new()
    } else {
        format!("{NINJA_BASE}/{}/{}/{}", crate::economy::ninja_league(league), kind.slug, line.details_id)
    };
    NinjaRef {
        name: line.name.clone(),
        div: line.value,
        change: line.change,
        volume: None,
        url,
        spark: line.spark.iter().flatten().copied().collect(),
        related: Vec::new(),
        listings: line.listings,
        corrupted: line.corrupted,
    }
}

/// Os pontos do mini-gráfico numa caixa de 60×18 (x, y), como o `spark()` do app em Electron. Menos de dois dias, nada.
pub fn spark_points(data: &[f64]) -> Vec<(f32, f32)> {
    if data.len() < 2 {
        return Vec::new();
    }
    let min = data.iter().copied().fold(f64::INFINITY, f64::min);
    let max = data.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = if max - min == 0.0 { 1.0 } else { max - min };
    let ultimo = (data.len() - 1) as f64;
    data.iter()
        .enumerate()
        .map(|(i, v)| (((i as f64 / ultimo) * 60.0) as f32, (16.0 - ((v - min) / span) * 14.0) as f32))
        .collect()
}

// ─────────────────────────── o resumo e a estimativa ───────────────────────────

/// Quão confiável é a estimativa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Confidence {
    High,
    Mid,
    Low,
}

impl Confidence {
    pub const fn key(self) -> &'static str {
        match self {
            Self::High => "price.conf.high",
            Self::Mid => "price.conf.mid",
            Self::Low => "price.conf.low",
        }
    }
}

/// A estimativa para item raro: a mediana dos anúncios mais baratos (em Divine).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Estimate {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
    pub n: usize,
    pub level: Confidence,
}

/// Só para raro sem único escolhido, na busca de itens, como no app em Electron. Feita com os anúncios que o site já
/// devolveu: nenhum dado do item vai a terceiros.
pub fn estimate(plan: &PricePlan, rows: &[ListingRow], total: u64) -> Option<Estimate> {
    if plan.mode != PriceMode::Search || plan.rarity != "Rare" || plan.unique.is_some() {
        return None;
    }
    let mut divs: Vec<f64> = rows.iter().take(10).filter_map(|r| r.div).collect();
    if divs.len() < 2 {
        return None;
    }
    divs.sort_by(f64::total_cmp);
    let level = if total >= 20 && divs.len() >= 8 {
        Confidence::High
    } else if total >= 5 {
        Confidence::Mid
    } else {
        Confidence::Low
    };
    Some(Estimate { low: divs[0], mid: divs[divs.len() / 2], high: divs[divs.len() - 1], n: divs.len(), level })
}

/// O resumo da lista: o menor preço e a mediana, em Divine.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub low: f64,
    pub median: f64,
    pub n: usize,
}

/// O menor e a mediana dos anúncios com valor conhecido. Cada grupo de anúncios iguais conta uma vez.
pub fn summary(rows: &[ListingRow]) -> Option<Summary> {
    let mut divs: Vec<f64> = rows.iter().filter_map(|r| r.div).collect();
    if divs.is_empty() {
        return None;
    }
    divs.sort_by(f64::total_cmp);
    let meio = divs.len() / 2;
    let median = if divs.len().is_multiple_of(2) { (divs[meio - 1] + divs[meio]) / 2.0 } else { divs[meio] };
    Some(Summary { low: divs[0], median, n: divs.len() })
}

// ─────────────────────────── os filtros ───────────────────────────

/// Os filtros numéricos editáveis da faixa de chips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NumKey {
    Ilvl,
    Quality,
    GemLevel,
    Tier,
    Sockets,
    ReqLevel,
    /// Quantos prefixos o anúncio tem (mínimo e máximo).
    Prefixes,
    /// Quantos sufixos.
    Suffixes,
}

impl NumKey {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ilvl => "price.ilvl",
            Self::Quality => "price.quality",
            Self::GemLevel => "price.gemLevel",
            Self::Tier => "price.tier",
            Self::Sockets => "price.sockets",
            Self::ReqLevel => "price.reqLevel",
            Self::Prefixes => "price.prefixes",
            Self::Suffixes => "price.suffixes",
        }
    }

    pub fn of(self, filters: &ItemFilterState) -> NumFilter {
        match self {
            Self::Ilvl => filters.ilvl,
            Self::Quality => filters.quality,
            Self::GemLevel => filters.gem_level,
            Self::Tier => filters.tier,
            Self::Sockets => filters.sockets,
            Self::ReqLevel => filters.req_level,
            Self::Prefixes => filters.prefixes,
            Self::Suffixes => filters.suffixes,
        }
    }

    pub fn of_mut(self, filters: &mut ItemFilterState) -> &mut NumFilter {
        match self {
            Self::Ilvl => &mut filters.ilvl,
            Self::Quality => &mut filters.quality,
            Self::GemLevel => &mut filters.gem_level,
            Self::Tier => &mut filters.tier,
            Self::Sockets => &mut filters.sockets,
            Self::ReqLevel => &mut filters.req_level,
            Self::Prefixes => &mut filters.prefixes,
            Self::Suffixes => &mut filters.suffixes,
        }
    }
}

/// Um chip numérico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumChip {
    pub key: NumKey,
    /// Mostra o campo máximo.
    pub max: bool,
    /// Só o máximo conta (nível exigido).
    pub max_only: bool,
}

/// Os chips que o item permite: nível do item, qualidade, soquetes, nível exigido…
pub fn num_chips(plan: &PricePlan) -> Vec<NumChip> {
    if plan.mode != PriceMode::Search {
        return Vec::new();
    }
    let f = &plan.filters;
    let chip = |key, max_only: bool| NumChip { key, max: !max_only, max_only };
    let mut out = Vec::new();
    if f.ilvl.min.is_some() && plan.unique.is_none() && plan.gem.is_none() && !plan.is_waystone {
        out.push(chip(NumKey::Ilvl, false));
    }
    if plan.is_waystone && f.tier.min.is_some_and(|t| t != 0.0) {
        out.push(chip(NumKey::Tier, false));
    }
    if plan.gem.is_some() {
        out.push(chip(NumKey::GemLevel, false));
    }
    if f.quality.min.is_some_and(|q| q != 0.0) {
        out.push(chip(NumKey::Quality, false));
    }
    if f.sockets.min.is_some_and(|s| s != 0.0) {
        out.push(chip(NumKey::Sockets, false));
    }
    if f.req_level.max.is_some_and(|r| r != 0.0) && plan.gem.is_none() && plan.unique.is_none() && !plan.is_waystone {
        out.push(chip(NumKey::ReqLevel, true));
    }
    // A quantidade de prefixos e de sufixos, quando o texto do item a diz. O waystone fica de fora: os modificadores
    // dele não entram na busca.
    if plan.counts_affixes() {
        out.push(chip(NumKey::Prefixes, false));
        out.push(chip(NumKey::Suffixes, false));
    }
    out
}

/// Raridade, espelhado e santificado só valem para equipamento (não para único, gema ou waystone).
pub fn show_flags(plan: &PricePlan) -> bool {
    plan.mode == PriceMode::Search && plan.unique.is_none() && plan.gem.is_none() && !plan.is_waystone
}

/// O chip "Corrompido": qualquer → sim → não → qualquer.
pub const fn cycle_corrupted(current: Corrupted) -> Corrupted {
    match current {
        Corrupted::Any => Corrupted::Yes,
        Corrupted::Yes => Corrupted::No,
        Corrupted::No => Corrupted::Any,
    }
}

/// Raridade: desligada → a exata do item → qualquer não único → desligada.
pub fn cycle_rarity(filters: &mut ItemFilterState, item_rarity: &str) {
    let exata = match item_rarity {
        "Normal" => RarityOption::Normal,
        "Magic" => RarityOption::Magic,
        _ => RarityOption::Rare,
    };
    if !filters.rarity_enabled {
        (filters.rarity_enabled, filters.rarity) = (true, exata);
    } else if filters.rarity == exata {
        filters.rarity = RarityOption::NonUnique;
    } else {
        (filters.rarity_enabled, filters.rarity) = (false, exata);
    }
}

/// A chave do nome da raridade escolhida.
pub const fn rarity_key(option: RarityOption) -> &'static str {
    match option {
        RarityOption::Normal => "price.rarity.normal",
        RarityOption::Magic => "price.rarity.magic",
        RarityOption::Rare => "price.rarity.rare",
        RarityOption::NonUnique => "price.rarity.nonunique",
        RarityOption::Unique => "price.rarity.unique",
    }
}

// ─────────────────────────── o site ───────────────────────────

/// O `encodeURIComponent` do JavaScript.
fn encode_component(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// O id de uma busca pode ir no endereço? Só com letra, número, `-` e `_`: ele vem da rede, e vira endereço no
/// navegador. Busca com grupos "Não" e "Contagem" volta com a busca inteira compactada no id, em base64 de endereço
/// (`H4sI…`, com `-` e `_`): conferido no site em 04/12/2026. A de câmbio também volta assim (07/12/2026).
fn safe_query_id(query_id: &str) -> bool {
    !query_id.is_empty() && query_id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// O endereço para abrir a mesma busca no site de trade. Vazio sem busca feita, ou com id que não pode ir no endereço
/// ([`safe_query_id`]).
pub fn trade_url(league: &str, query_id: &str) -> String {
    if !safe_query_id(query_id) {
        return String::new();
    }
    format!("https://www.pathofexile.com/trade2/search/poe2/{}/{query_id}", encode_component(league))
}

/// O endereço da busca de câmbio no site. Vazio como o [`trade_url`].
pub fn exchange_url(league: &str, query_id: &str) -> String {
    if !safe_query_id(query_id) {
        return String::new();
    }
    format!("https://www.pathofexile.com/trade2/exchange/poe2/{}/{query_id}", encode_component(league))
}

/// O endereço que abre esta busca no site sem pedido nenhum. O id que o site devolve é a própria busca: o `query` (sem o
/// `sort`) em gzip e base64 de endereço sem `=` — medido em 10/12/2026, o id de uma busca, aberto, era o JSON do `query`
/// dela. Montado aqui, ele abre do mesmo jeito. Vazio se o `query` não é um objeto.
pub fn search_url(league: &str, query: &Value) -> String {
    if !query.is_object() {
        return String::new();
    }
    trade_url(league, &packed_query(query))
}

/// O `query` como o site o põe no id: o JSON em gzip, em base64 de endereço sem `=`.
fn packed_query(query: &Value) -> String {
    use base64::Engine as _;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(gzip(query.to_string().as_bytes()))
}

/// Gzip (RFC 1952) de um bloco só: o cabeçalho mínimo, o deflate do `miniz_oxide`, o CRC32 e o tamanho.
fn gzip(data: &[u8]) -> Vec<u8> {
    // Assinatura, deflate, sem marcas, sem data, sem extra, sistema "desconhecido".
    let mut out = vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff];
    out.extend(miniz_oxide::deflate::compress_to_vec(data, 6));
    out.extend(crc32(data).to_le_bytes());
    // O gzip guarda o tamanho módulo 2³².
    out.extend((data.len() as u32).to_le_bytes());
    out
}

/// O CRC32 do gzip (polinômio refletido `0xEDB88320`).
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// O endereço no site em português (`br.pathofexile.com`) quando os nomes do jogo estão em português: as buscas valem
/// nos dois sites, e o jogador vê o item com os nomes do jogo dele. Endereço de outro lugar fica como está.
pub fn on_site(url: &str, game: GameNames) -> String {
    match (game, url.strip_prefix("https://www.pathofexile.com/")) {
        (GameNames::Pt, Some(rest)) => format!("https://br.pathofexile.com/{rest}"),
        _ => url.to_owned(),
    }
}

// ─────────────────────────── o editor de runas ───────────────────────────

/// Uma runa, núcleo d'alma ou ídolo que vale para o equipamento, com o valor já multiplicado pelos soquetes vazios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugRow {
    pub name: String,
    /// O efeito com os números (`+18 to Dexterity`).
    pub text: String,
    /// O id do modificador no site.
    pub id: String,
    pub value: f64,
}

/// O que cada runa (`kind` = `rune`, `soulcore` ou `idol`) dá no tipo de equipamento `category`, vezes os
/// soquetes vazios. Porte do `augRows`, sem a busca por texto (a janela não tem teclado) e, por isso, sem o corte em 60
/// linhas: sem a busca, as que vinham depois (até 34 por peça) não tinham como ser escolhidas.
pub fn aug_rows(augments: &[crate::price::Augment], category: &str, empty: u32, kind: &str) -> Vec<AugRow> {
    let n = f64::from(empty.max(1));
    augments
        .iter()
        .filter(|a| a.kind == kind)
        .filter_map(|a| {
            let efeito = a.effects.iter().find(|e| e.cats.iter().any(|c| crate::price::aug_fits(c, category)))?;
            // `0.35 × 3` dá 1.0499999999999998, e com uma casa a mais o "pelo menos" deixaria de fora o próprio item.
            let total = |valor: f64| (valor * n * 1000.0).round() / 1000.0;
            let mut valores = efeito.values.iter();
            // Os números deste efeito; o que não tem número no texto traz um só.
            let quantos = efeito.text.matches('#').count().max(1).min(efeito.values.len());
            let mut text = String::with_capacity(efeito.text.len() + 4);
            for c in efeito.text.chars() {
                if c == '#' {
                    let v = total(valores.next().copied().unwrap_or(0.0));
                    text.push_str(&crate::price::number_text_pub(v));
                } else {
                    text.push(c);
                }
            }
            Some(AugRow {
                name: a.name.clone(),
                text,
                id: efeito.id.clone(),
                value: total(super::value_of(&efeito.values[..quantos]).unwrap_or(0.0)),
            })
        })
        .collect()
}

/// Escolher a mesma runa tira o filtro; escolher outra troca. O filtro vale pelo total dos soquetes vazios e
/// entra no topo da lista. Devolve o nome escolhido agora (vazio = nenhum).
pub fn pick_aug(plan: &mut PricePlan, row: &AugRow, picked: &str) -> String {
    plan.stats.retain(|s| s.key != "aug");
    if picked == row.name {
        return String::new();
    }
    plan.stats.insert(
        0,
        crate::price::StatFilter {
            key: "aug".into(),
            trade_id: row.id.clone(),
            tag: "rune".into(),
            text: format!("{} ({})", row.text, row.name),
            value: Some(row.value),
            enabled: true,
            min: Some(row.value),
            editor: Some(row.name.clone()),
            ..Default::default()
        },
    );
    row.name.clone()
}

// ─────────────────────────── quando a janela some ───────────────────────────

/// Quanto tempo a janela fica parada antes de o mouse poder fechá-la.
const GRACE_MS: u64 = 600;
/// A distância, em unidades de overlay, que o mouse pode andar antes de fechar.
const MARGIN: f64 = 40.0;

/// Quando a janela de preço some sozinha — porte do `priceTick()`.
///
/// - **Travada** (`priceLocked`): não some pelo mouse, só pelo × ou pelo atalho de novo.
/// - **Comum** (`priceCheck`): some quando o mouse se afasta. Antes de entrar na janela, conta a distância até o
///   ponto do item; depois de entrar, até a própria janela. Segurar o modificador do atalho a mantém.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PriceLinger {
    pub anchor: Point,
    pub locked: bool,
    /// O mouse já entrou na janela.
    pub engaged: bool,
}

impl PriceLinger {
    pub const fn new(anchor: Point, locked: bool) -> Self {
        Self { anchor, locked, engaged: false }
    }

    /// Hora de sumir? `zoom` = pixels por unidade do overlay; `holding` = o jogador segura o modificador.
    pub fn over(&mut self, cursor: Option<Point>, rect: Option<Rect>, age_ms: u64, zoom: f64, holding: bool) -> bool {
        if self.locked {
            return false;
        }
        let Some(at) = cursor else { return false };
        let margem = MARGIN * zoom;
        let ate_a_janela = rect.map(|r| {
            let dx = (r.x - at.x).max(0).max(at.x - r.right());
            let dy = (r.y - at.y).max(0).max(at.y - r.bottom());
            f64::from(dx).hypot(f64::from(dy))
        });
        // Dentro, ou encostado nela, conta como dentro. No Linux o mouse em cima do overlay some para o X: a
        // última posição vista é a da borda, do lado de fora, e sem a folga a janela fecharia na mão do jogador.
        if ate_a_janela.is_some_and(|d| d <= margem) {
            self.engaged = true;
            return false;
        }
        if holding || age_ms < GRACE_MS {
            return false;
        }
        let distancia = match ate_a_janela.filter(|_| self.engaged) {
            Some(d) => d,
            None => f64::from(at.x - self.anchor.x).hypot(f64::from(at.y - self.anchor.y)),
        };
        distancia > margem
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::price::{RawStaticEntry, RawStaticGroup};
    use serde_json::json;

    fn dados() -> PriceData {
        let statics = vec![RawStaticGroup {
            id: "Currency".into(),
            entries: vec![
                RawStaticEntry { id: "exalted".into(), text: "Exalted Orb".into(), image: None },
                RawStaticEntry { id: "divine".into(), text: "Divine Orb".into(), image: None },
                RawStaticEntry { id: "chaos".into(), text: "Chaos Orb".into(), image: None },
            ],
        }];
        PriceData::new(&[], &[], &statics)
    }

    fn cambio() -> CurrencyValues {
        CurrencyValues::new([("exalted", 0.01), ("chaos", 0.05)], [("exalted", 100.0), ("chaos", 20.0)], "divine")
    }

    fn anuncio(id: &str, conta: &str, valor: f64, moeda: &str) -> Value {
        json!({
            "id": id,
            "listing": {
                "indexed": "2026-12-01T22:00:00Z",
                "price": { "amount": valor, "currency": moeda },
                "fee": 10,
                "account": { "name": conta, "lastCharacterName": "Exilado", "online": { "status": "afk" } }
            },
            "item": {
                "typeLine": "Ruby Ring", "ilvl": 82, "corrupted": true,
                "properties": [{ "name": "Quality", "values": [["+20%", 1]] }, { "name": "Level", "values": [["19", 0]] }],
                "extended": { "dps": 312.5 }
            }
        })
    }

    #[test]
    fn os_numeros_seguem_o_idioma() {
        assert_eq!(num(1234.0, UiLang::PtBr), "1.234");
        assert_eq!(num(1234.0, UiLang::En), "1,234");
        assert_eq!(num(12.34, UiLang::PtBr), "12,3");
        assert_eq!(num(1.256, UiLang::En), "1.26");
        assert_eq!(num(1.5, UiLang::PtBr), "1,5");
        assert_eq!(num(1_234_567.0, UiLang::PtBr), "1.234.567");
        assert_eq!(num(-3.0, UiLang::En), "-3");
        assert_eq!(num(0.0, UiLang::En), "0");
    }

    /// Preço grande sai em Divine; pequeno, na moeda núcleo; sem a taxa, sempre em Divine.
    #[test]
    fn o_preco_escolhe_a_unidade_mais_legivel() {
        let v = cambio();
        assert_eq!(format_div(Some(1.5), CoreCurrency::Exalted, &v, UiLang::PtBr), "1,5 div");
        assert_eq!(format_div(Some(0.5), CoreCurrency::Exalted, &v, UiLang::PtBr), "50 ex");
        assert_eq!(format_div(Some(0.5), CoreCurrency::Chaos, &v, UiLang::En), "10 c");
        assert_eq!(format_div(Some(0.5), CoreCurrency::Exalted, &CurrencyValues::default(), UiLang::En), "0.5 div");
        assert_eq!(format_div(None, CoreCurrency::Exalted, &v, UiLang::En), "—");
    }

    #[test]
    fn a_data_do_site_vira_milissegundos() {
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2000-03-01T00:00:00Z"), Some(951_868_800_000));
        assert_eq!(iso_ms("2026-12-01T22:13:45Z"), Some(1_796_163_225_000));
        assert_eq!(iso_ms("2026-12-01T22:13:45.500Z"), Some(1_796_163_225_500));
        assert_eq!(iso_ms("ontem"), None);
        assert_eq!(iso_ms(""), None);
    }

    #[test]
    fn ha_quanto_tempo_nos_dois_idiomas() {
        let agora = iso_ms("2026-12-02T12:00:00Z").unwrap();
        let antes = |texto: &str| iso_ms(texto);
        let pt = Dictionary::new(UiLang::PtBr);
        let en = Dictionary::new(UiLang::En);
        assert_eq!(ago(pt, agora, antes("2026-12-02T11:55:00Z")), "há 5 min");
        assert_eq!(ago(en, agora, antes("2026-12-02T11:55:00Z")), "5 min. ago");
        assert_eq!(ago(pt, agora, antes("2026-12-02T09:00:00Z")), "há 3 h");
        assert_eq!(ago(en, agora, antes("2026-12-01T12:00:00Z")), "yesterday");
        assert_eq!(ago(pt, agora, antes("2026-11-25T12:00:00Z")), "há 7 dias");
        assert_eq!(ago(en, agora, antes("2026-09-01T12:00:00Z")), "3 mo. ago");
        assert_eq!(ago(pt, agora, antes("2026-12-02T12:00:10Z")), "agora");
        assert_eq!(ago(pt, agora, None), "—");
    }

    #[test]
    fn o_anuncio_do_site_vira_linha() {
        let rows = to_rows(&[anuncio("a", "Exilado", 2.0, "exalted")], &dados(), &cambio());
        let r = &rows[0];
        assert_eq!((r.id.as_str(), r.amount, r.currency.as_str()), ("a", 2.0, "exalted"));
        assert_eq!(r.currency_text, "Exalted Orb");
        assert_eq!(r.div, Some(0.02));
        assert_eq!(r.presence, Presence::Afk);
        assert!(r.instant && r.corrupted);
        assert_eq!((r.ilvl, r.level, r.quality), (Some(82), Some(19), Some(20)));
        assert_eq!(r.dps, Some(312.5));
        assert_eq!(r.ign, "Exilado");
        assert_eq!(r.indexed, iso_ms("2026-12-01T22:00:00Z"));
        assert!(r.tip.is_some());
        // Moeda que o site não lista e que o poe.ninja não conhece.
        let rows = to_rows(&[anuncio("b", "X", 1.0, "mirror")], &dados(), &cambio());
        assert_eq!((rows[0].currency_text.as_str(), rows[0].div), ("mirror", None));
    }

    #[test]
    fn vendedor_offline_e_sem_taxa() {
        let mut item = anuncio("a", "X", 1.0, "chaos");
        item["listing"]["account"]["online"] = Value::Null;
        item["listing"].as_object_mut().unwrap().remove("fee");
        let r = &to_rows(&[item], &dados(), &cambio())[0];
        assert_eq!(r.presence, Presence::Offline);
        assert!(!r.instant);
    }

    #[test]
    fn o_mesmo_vendedor_pelo_mesmo_preco_e_uma_linha() {
        let itens = [
            anuncio("a", "Exilado", 2.0, "exalted"),
            anuncio("b", "Exilado", 2.0, "exalted"),
            anuncio("c", "Exilado", 3.0, "exalted"),
            anuncio("d", "Outro", 2.0, "exalted"),
        ];
        let rows = group(to_rows(&itens, &dados(), &cambio()));
        let ids: Vec<(&str, u32)> = rows.iter().map(|r| (r.id.as_str(), r.count)).collect();
        assert_eq!(ids, [("a", 2), ("c", 1), ("d", 1)]);
    }

    #[test]
    fn o_cambio_que_chega_depois_da_valor_as_linhas() {
        let mut rows = to_rows(&[anuncio("a", "Z", 3.0, "chaos")], &dados(), &CurrencyValues::default());
        assert_eq!(rows[0].div, None);
        revalue(&mut rows, &cambio());
        assert!((rows[0].div.unwrap() - 0.15).abs() < 1e-9);
    }

    fn oferta(moeda: &str, paga: f64, leva: f64) -> Value {
        json!({ "listing": {
            "indexed": "2026-12-01T22:00:00Z",
            "account": { "name": "V", "online": {} },
            "offers": [{ "exchange": { "currency": moeda, "amount": paga }, "item": { "amount": leva, "stock": 40 } }]
        }})
    }

    /// A mais barata primeiro, em Divine; a que não dá para comparar vai para o fim; oferta sem quantidade sai.
    #[test]
    fn o_cambio_ordena_pelo_valor_em_divine() {
        let ofertas = [oferta("chaos", 10.0, 1.0), oferta("exalted", 30.0, 1.0), oferta("mirror", 1.0, 1.0), oferta("divine", 1.0, 0.0)];
        let rows = to_bulk(&ofertas, &dados(), &cambio());
        let moedas: Vec<&str> = rows.iter().map(|r| r.have.as_str()).collect();
        assert_eq!(moedas, ["exalted", "chaos", "mirror"]);
        assert_eq!(rows[1].have_text, "Chaos Orb");
        assert_eq!(rows[0].presence, Presence::Online);
        assert_eq!(rows[0].stock, 40.0);
        // Câmbio atrasado: reordena.
        let mut rows = to_bulk(&ofertas, &dados(), &CurrencyValues::default());
        revalue_bulk(&mut rows, &cambio());
        assert_eq!(rows[0].have, "exalted");
        // Nunca mais que 12.
        let muitas: Vec<Value> = (0..20).map(|i| oferta("chaos", f64::from(i) + 1.0, 1.0)).collect();
        assert_eq!(to_bulk(&muitas, &dados(), &cambio()).len(), BULK_ROWS);
    }

    #[test]
    fn as_moedas_oferecidas_no_cambio() {
        assert_eq!(bulk_have(CoreCurrency::Exalted, "chaos"), ["exalted", "divine"]);
        assert_eq!(bulk_have(CoreCurrency::Chaos, "divine"), ["chaos"]);
        assert_eq!(bulk_have(CoreCurrency::Exalted, "regal"), ["exalted", "divine", "chaos"]);
    }

    #[test]
    fn a_referencia_do_poe_ninja_e_os_vizinhos() {
        let linha = |id: &str, valor: f64| NinjaEntry {
            id: id.into(),
            name: id.to_uppercase(),
            value: valor,
            details_id: format!("{id}-orb"),
            spark: vec![Some(1.0), None, Some(3.0)],
            ..Default::default()
        };
        let linhas = [linha("a", 1.0), linha("b", 2.0), linha("c", 3.0), linha("d", 4.0), linha("e", 5.0), linha("z", 0.0)];
        let r = ninja_ref(&linhas, "c", "Currency", "Fate of the Vaal").unwrap();
        assert_eq!(r.div, 3.0);
        assert_eq!(r.url, "https://poe.ninja/poe2/economy/fateofthevaal/currency/c-orb");
        let vizinhos: Vec<&str> = r.related.iter().map(|x| x.name.as_str()).collect();
        assert_eq!(vizinhos, ["A", "B", "D", "E"]);
        assert_eq!(r.spark, [1.0, 3.0]);
        // Fora da página de Currency não há endereço.
        assert!(ninja_ref(&linhas, "a", "Fragments", "x").unwrap().url.is_empty());
        assert!(ninja_ref(&linhas, "nada", "Currency", "x").is_none());
    }

    /// Cada classe de item cai na página de únicos certa do poe.ninja; a que ele não tem fica sem.
    #[test]
    fn a_classe_do_item_escolhe_a_pagina_de_unicos() {
        let tipo = |classe: &str| ninja_unique_kind(classe).map(|kind| kind.id);
        assert_eq!(tipo("Bows"), Some("UniqueWeapons"));
        assert_eq!(tipo("Talismans"), Some("UniqueWeapons"));
        assert_eq!(tipo("Body Armours"), Some("UniqueArmours"));
        assert_eq!(tipo("Quivers"), Some("UniqueArmours"), "a aljava é armadura no poe.ninja");
        assert_eq!(tipo("Tower Shields"), Some("UniqueArmours"));
        assert_eq!(tipo("Foci"), Some("UniqueArmours"));
        assert_eq!(tipo("Belts"), Some("UniqueAccessories"));
        assert_eq!(tipo("Charms"), Some("UniqueCharms"), "o patuá não é frasco");
        assert_eq!(tipo("Life Flasks"), Some("UniqueFlasks"));
        assert_eq!(tipo("Jewels"), Some("UniqueJewels"));
        assert_eq!(tipo("Relics"), Some("UniqueSanctumRelics"));
        assert_eq!(tipo("Tablet"), Some("UniqueTablets"));
        assert_eq!(ninja_unique_kind("Relics").unwrap().slug, "unique-relics");
        assert_eq!(tipo("Waystones"), None);
        assert_eq!(tipo("Skill Gems"), None);
        assert_eq!(tipo("Coisa Nova"), None);
    }

    fn unico(nome: &str, base: &str, valor: f64) -> UniqueEntry {
        UniqueEntry { name: nome.into(), base: base.into(), value: valor, ..Default::default() }
    }

    /// A base decide (a mesma arma numa base `Runeforged` é outra linha); sem ela, o nome só serve sem dúvida.
    #[test]
    fn o_unico_acha_a_linha_pelo_nome_e_pela_base() {
        let linhas = [
            unico("Agnar", "Vampiric Longsword", 3.0),
            unico("Agnar", "Runemastered Vampiric Longsword", 6.0),
            unico("Headhunter", "Heavy Belt", 120.0),
            unico("Sem Preço", "Heavy Belt", 0.0),
        ];
        let valor = |nome: &str, base: &str| unique_line(&linhas, nome, base, false).map(|l| l.value);
        assert_eq!(valor("Agnar", "Vampiric Longsword"), Some(3.0));
        assert_eq!(valor("Agnar", "Runemastered Vampiric Longsword"), Some(6.0));
        assert_eq!(valor("agnar", " vampiric longsword"), Some(3.0), "sem diferença de maiúsculas e espaços");
        assert_eq!(valor("Agnar", "Outra Base"), None, "duas bases e nenhuma bate: na dúvida, nada");
        assert_eq!(valor("Headhunter", "Outra Base"), Some(120.0), "o nome com uma base só serve");
        assert_eq!(valor("Sem Preço", "Heavy Belt"), None, "linha sem preço não conta");
        assert_eq!(valor("Ninguém", "Heavy Belt"), None);

        // O mesmo único corrompido e não: fica a do estado do item; sem a dele, a outra.
        let mut corrompido = unico("Headhunter", "Heavy Belt", 90.0);
        corrompido.corrupted = true;
        let linhas = [unico("Headhunter", "Heavy Belt", 120.0), corrompido];
        assert_eq!(unique_line(&linhas, "Headhunter", "Heavy Belt", true).map(|l| l.value), Some(90.0));
        assert_eq!(unique_line(&linhas, "Headhunter", "Heavy Belt", false).map(|l| l.value), Some(120.0));
        assert_eq!(unique_line(&linhas[..1], "Headhunter", "Heavy Belt", true).map(|l| l.corrupted), Some(false));
    }

    #[test]
    fn a_referencia_de_um_unico() {
        let mut linha = unico("Runeseeker's Call", "Runic Fork", 70.0);
        linha.details_id = "runeseekers-call-runic-fork".into();
        linha.change = Some(40.0);
        linha.listings = Some(22);
        linha.spark = vec![None, None, None, Some(0.0), Some(-42.6), Some(56.0), Some(40.0)];
        let armas = ninja_unique_kind("Wands").unwrap();
        let r = unique_ref(&linha, armas, "HC Conquerors of Wraeclast");
        assert_eq!((r.name.as_str(), r.div, r.change, r.listings), ("Runeseeker's Call", 70.0, Some(40.0), Some(22)));
        assert_eq!(r.url, "https://poe.ninja/poe2/economy/conquerorsofwraeclasthc/unique-weapons/runeseekers-call-runic-fork");
        assert_eq!(r.spark, [0.0, -42.6, 56.0, 40.0]);
        assert!(r.related.is_empty() && !r.corrupted);
        linha.details_id.clear();
        assert!(unique_ref(&linha, armas, "x").url.is_empty(), "sem o id da página, sem endereço");
    }

    #[test]
    fn o_mini_grafico_cabe_na_caixa() {
        assert!(spark_points(&[1.0]).is_empty());
        let pontos = spark_points(&[1.0, 3.0, 2.0]);
        assert_eq!(pontos, [(0.0, 16.0), (30.0, 2.0), (60.0, 9.0)]);
        // Tudo igual não divide por zero.
        assert_eq!(spark_points(&[2.0, 2.0])[1], (60.0, 16.0));
    }

    fn plano_raro() -> PricePlan {
        PricePlan { mode: PriceMode::Search, rarity: "Rare".into(), ..Default::default() }
    }

    fn linhas(divs: &[f64]) -> Vec<ListingRow> {
        let base = to_rows(&[anuncio("a", "Z", 1.0, "divine")], &dados(), &cambio()).remove(0);
        divs.iter().map(|d| ListingRow { div: Some(*d), ..base.clone() }).collect()
    }

    /// A mediana dos 10 mais baratos, e a confiança pelo total encontrado.
    #[test]
    fn a_estimativa_dos_raros() {
        let e = estimate(&plano_raro(), &linhas(&[5.0, 1.0, 3.0, 2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 10.0, 99.0]), 40).unwrap();
        assert_eq!((e.low, e.mid, e.high, e.n), (1.0, 6.0, 10.0, 10));
        assert_eq!(e.level, Confidence::High);
        assert_eq!(estimate(&plano_raro(), &linhas(&[1.0, 2.0, 3.0]), 6).unwrap().level, Confidence::Mid);
        assert_eq!(estimate(&plano_raro(), &linhas(&[1.0, 2.0]), 2).unwrap().level, Confidence::Low);
        assert!(estimate(&plano_raro(), &linhas(&[1.0]), 1).is_none(), "um anúncio não é estimativa");
        let unico = PricePlan { rarity: "Unique".into(), ..plano_raro() };
        assert!(estimate(&unico, &linhas(&[1.0, 2.0]), 9).is_none());
        let cambio = PricePlan { mode: PriceMode::Bulk, ..plano_raro() };
        assert!(estimate(&cambio, &linhas(&[1.0, 2.0]), 9).is_none());
    }

    #[test]
    fn o_resumo_menor_e_mediana() {
        let r = summary(&linhas(&[4.0, 1.0, 3.0])).unwrap();
        assert_eq!((r.low, r.median, r.n), (1.0, 3.0, 3));
        assert_eq!(summary(&linhas(&[4.0, 1.0, 3.0, 2.0])).unwrap().median, 2.5);
        assert!(summary(&[]).is_none());
    }

    #[test]
    fn os_ciclos_da_raridade_e_do_corrompido() {
        let mut f = ItemFilterState::default();
        cycle_rarity(&mut f, "Magic");
        assert_eq!((f.rarity_enabled, f.rarity), (true, RarityOption::Magic));
        cycle_rarity(&mut f, "Magic");
        assert_eq!((f.rarity_enabled, f.rarity), (true, RarityOption::NonUnique));
        cycle_rarity(&mut f, "Magic");
        assert_eq!((f.rarity_enabled, f.rarity), (false, RarityOption::Magic));
        assert_eq!(cycle_corrupted(Corrupted::Any), Corrupted::Yes);
        assert_eq!(cycle_corrupted(Corrupted::Yes), Corrupted::No);
        assert_eq!(cycle_corrupted(Corrupted::No), Corrupted::Any);
    }

    #[test]
    fn os_chips_que_cada_item_permite() {
        let mut plano = plano_raro();
        plano.filters.ilvl.min = Some(80.0);
        plano.filters.quality.min = Some(20.0);
        plano.filters.req_level.max = Some(65.0);
        let chaves: Vec<NumKey> = num_chips(&plano).iter().map(|c| c.key).collect();
        assert_eq!(chaves, [NumKey::Ilvl, NumKey::Quality, NumKey::ReqLevel]);
        assert!(num_chips(&plano).last().unwrap().max_only);
        let gema = PricePlan { gem: Some("Fireball".into()), ..plano.clone() };
        let chaves: Vec<NumKey> = num_chips(&gema).iter().map(|c| c.key).collect();
        assert_eq!(chaves, [NumKey::GemLevel, NumKey::Quality]);
        assert!(!show_flags(&gema) && show_flags(&plano));
        let mut mapa = PricePlan { is_waystone: true, ..plano.clone() };
        mapa.filters.tier.min = Some(15.0);
        let chaves: Vec<NumKey> = num_chips(&mapa).iter().map(|c| c.key).collect();
        assert_eq!(chaves, [NumKey::Tier, NumKey::Quality]);

        // A quantidade de prefixos e de sufixos: só com a contagem conhecida, com mínimo e máximo, e nunca no único,
        // na gema nem no waystone. Um lado vazio (0 prefixos) não tira o chip.
        let afixos = crate::price::AffixCount { prefixes: 0, suffixes: 2, max: 3 };
        let contado = PricePlan { affixes: afixos, ..plano };
        let chips = num_chips(&contado);
        let chaves: Vec<NumKey> = chips.iter().map(|c| c.key).collect();
        assert_eq!(chaves, [NumKey::Ilvl, NumKey::Quality, NumKey::ReqLevel, NumKey::Prefixes, NumKey::Suffixes]);
        assert!(chips[3..].iter().all(|c| c.max && !c.max_only));
        let fora = |plano: PricePlan| !num_chips(&plano).iter().any(|c| matches!(c.key, NumKey::Prefixes | NumKey::Suffixes));
        assert!(fora(PricePlan { is_waystone: true, ..contado.clone() }));
        assert!(fora(PricePlan { gem: Some("Fireball".into()), ..contado.clone() }));
        assert!(fora(PricePlan { unique: Some(crate::price::UniqueName::default()), ..contado.clone() }));
        assert!(fora(PricePlan { affixes: crate::price::AffixCount { prefixes: 0, suffixes: 0, max: 3 }, ..contado }));
    }

    #[test]
    fn o_endereco_do_site_de_trade() {
        assert_eq!(
            trade_url("Fate of the Vaal", "aBc123"),
            "https://www.pathofexile.com/trade2/search/poe2/Fate%20of%20the%20Vaal/aBc123"
        );
        assert_eq!(trade_url("Standard", ""), "");
        assert_eq!(trade_url("Standard", "../x"), "", "id de fora não vira caminho");
        assert_eq!(trade_url("Standard", "a/b"), "");
        assert_eq!(trade_url("Standard", "a?b=c"), "");
        // O id compactado que o site devolveu para a busca de pedras-guia da aba Mapas (o começo dele).
        assert_eq!(
            trade_url("Standard", "H4sIAAAAAAAAA4WQXYrDMAyE76LnUNKm7t9VSgnaRC0Cxw620jYE333l7RJS2KV-svUNM2NNEAVliHCawPfC3sEJIjVDwC9LkIofrvg8gYw9KUXXQgFXtkIhg0sqZua8vLEJuNUxPXvLDcsqm9Xr3eZYmX11KFXbcsxJqrqijZSWbo0fXPa7ox0oN-xY663Tx4SNMeXW7Iyp_ky4"),
            "https://www.pathofexile.com/trade2/search/poe2/Standard/H4sIAAAAAAAAA4WQXYrDMAyE76LnUNKm7t9VSgnaRC0Cxw620jYE333l7RJS2KV-svUNM2NNEAVliHCawPfC3sEJIjVDwC9LkIofrvg8gYw9KUXXQgFXtkIhg0sqZua8vLEJuNUxPXvLDcsqm9Xr3eZYmX11KFXbcsxJqrqijZSWbo0fXPa7ox0oN-xY663Tx4SNMeXW7Iyp_ky4"
        );
        assert_eq!(exchange_url("HC Liga", "Zz9"), "https://www.pathofexile.com/trade2/exchange/poe2/HC%20Liga/Zz9");
    }

    /// Abre um id compactado: tira o cabeçalho de 10 bytes do gzip, descompacta e confere o CRC32 e o tamanho.
    fn unpack(id: &str) -> String {
        use base64::Engine as _;
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(id).expect("base64 de endereço");
        assert_eq!(bytes[..3], [0x1f, 0x8b, 8], "gzip com deflate");
        let (body, tail) = bytes[10..].split_at(bytes.len() - 18);
        let data = miniz_oxide::inflate::decompress_to_vec(body).expect("deflate");
        assert_eq!(tail[..4], crc32(&data).to_le_bytes(), "CRC32");
        assert_eq!(tail[4..], (data.len() as u32).to_le_bytes(), "tamanho");
        String::from_utf8(data).expect("texto")
    }

    /// O botão do anúncio no Buscar upgrade abre a busca sem pedir nada ao site: o id é a própria busca compactada.
    #[test]
    fn a_busca_vira_endereco_sem_pedido() {
        // O id que o site devolveu em 10/12/2026 para esta busca: o `query`, sem o `sort`. Confere também o CRC32 daqui.
        let do_site = "H4sIAAAAAAAAA6tWKi5JLCktVrKqVsovKMnMz1OyUipOTS4tSkzKSVWq1VEqqSxIBYqFZRbnF6WmKHik5uQq1QIAyI9ZPDcAAAA";
        assert_eq!(unpack(do_site), r#"{"status":{"option":"securable"},"type":"Visored Helm"}"#);

        let query = json!({ "status": { "option": "any" }, "type": "Visored Helm", "filters": {
            "trade_filters": { "filters": { "account": { "input": "Vendedor#1234" } } } } });
        let url = search_url("Fate of the Vaal", &query);
        let id = url
            .strip_prefix("https://www.pathofexile.com/trade2/search/poe2/Fate%20of%20the%20Vaal/")
            .expect("o endereço da busca, com a liga");
        assert!(id.starts_with("H4sI"), "{id}");
        assert!(safe_query_id(id));
        assert_eq!(serde_json::from_str::<Value>(&unpack(id)).expect("JSON"), query);
        assert_eq!(search_url("Standard", &Value::Null), "");
        assert_eq!(search_url("Standard", &json!([1])), "");
    }

    #[test]
    fn o_site_em_portugues_para_quem_joga_em_portugues() {
        let url = "https://www.pathofexile.com/trade2/search/poe2/Standard/H4sIabc";
        assert_eq!(on_site(url, GameNames::En), url);
        assert_eq!(on_site(url, GameNames::Pt), "https://br.pathofexile.com/trade2/search/poe2/Standard/H4sIabc");
        assert_eq!(on_site("https://poe.ninja/x", GameNames::Pt), "https://poe.ninja/x");
        assert_eq!(on_site("", GameNames::Pt), "");
    }

    /// O câmbio também devolve o id compactado, com `-` e `_`: o "Trade ↗" saía vazio.
    #[test]
    fn o_endereco_do_cambio_aceita_o_id_compactado() {
        // O id que o site devolveu para exalted → divine em 07/12/2026.
        let id = "H4sIAAAAAAAAAxXKwQnAIAwF0F3-2QmyingIGGhAkoLRCuLuxevjbfTgGB204W-oGwhuTU1wEh6eAsqQxS2koiR8bHGp6rypnB_lH7JGQwAAAA";
        assert_eq!(
            exchange_url("Runes of Aldur", id),
            format!("https://www.pathofexile.com/trade2/exchange/poe2/Runes%20of%20Aldur/{id}")
        );
        assert_eq!(exchange_url("Standard", ""), "");
        assert_eq!(exchange_url("Standard", "../x"), "", "id de fora não vira caminho");
        assert_eq!(exchange_url("Standard", "a/b"), "");
        assert_eq!(exchange_url("Standard", "a?b=c"), "");
    }

    /// A janela comum some quando o mouse se afasta; a travada, nunca pelo mouse.
    #[test]
    fn quando_a_janela_some_sozinha() {
        let janela = Rect { x: 1000, y: 6, width: 690, height: 800 };
        let mut comum = PriceLinger::new(Point { x: 300, y: 500 }, false);
        // Logo depois de abrir, nada fecha.
        assert!(!comum.over(Some(Point { x: 900, y: 900 }), Some(janela), 100, 1.0, false));
        // Perto do item, fica; longe, fecha.
        assert!(!comum.over(Some(Point { x: 320, y: 510 }), Some(janela), 900, 1.0, false));
        assert!(comum.over(Some(Point { x: 400, y: 500 }), Some(janela), 900, 1.0, false));
        // Segurando o modificador, fica.
        assert!(!comum.over(Some(Point { x: 400, y: 500 }), Some(janela), 900, 1.0, true));
        // Depois de entrar na janela, a distância é até ela.
        assert!(!comum.over(Some(Point { x: 1100, y: 100 }), Some(janela), 900, 1.0, false));
        assert!(comum.engaged);
        assert!(!comum.over(Some(Point { x: 980, y: 100 }), Some(janela), 900, 1.0, false));
        assert!(comum.over(Some(Point { x: 900, y: 100 }), Some(janela), 900, 1.0, false));
        // A margem cresce com o zoom.
        assert!(!comum.over(Some(Point { x: 940, y: 100 }), Some(janela), 900, 2.0, false));
        // Sem saber do mouse, fica.
        assert!(!comum.over(None, Some(janela), 9000, 1.0, false));
        // O X parou de ver o mouse na borda da janela (ele foi para cima do overlay): a posição velha, do lado de
        // fora e longe do item, não fecha.
        let mut chegando = PriceLinger::new(Point { x: 300, y: 500 }, false);
        assert!(!chegando.over(Some(Point { x: 995, y: 300 }), Some(janela), 900, 1.0, false));
        assert!(chegando.engaged);

        let mut travada = PriceLinger::new(Point { x: 300, y: 500 }, true);
        assert!(!travada.over(Some(Point { x: 0, y: 0 }), Some(janela), 99_000, 1.0, false));
    }

    #[test]
    fn o_editor_de_runas_multiplica_pelos_soquetes_vazios() {
        use crate::price::{Augment, AugmentEffect};
        let runa = |nome: &str, kind: &str, cats: &[&str], texto: &str, v: f64| Augment {
            name: nome.into(),
            kind: kind.into(),
            effects: vec![AugmentEffect {
                cats: cats.iter().map(|c| (*c).to_owned()).collect(),
                text: texto.into(),
                values: vec![v],
                id: format!("rune.{nome}"),
            }],
            ..Default::default()
        };
        let lista = [
            runa("Iron Rune", "rune", &["Body Armour"], "#% increased Armour", 14.0),
            runa("Adept Rune", "rune", &["Bow"], "# to Dexterity", 9.0),
            runa("Atmohua", "soulcore", &["Body Armour"], "#% to Cold Resistance", 12.0),
        ];
        let linhas = aug_rows(&lista, "Body Armour", 2, "rune");
        assert_eq!(linhas.len(), 1);
        assert_eq!((linhas[0].text.as_str(), linhas[0].value), ("28% increased Armour", 28.0));
        assert_eq!(aug_rows(&lista, "Body Armour", 0, "soulcore")[0].text, "12% to Cold Resistance");
        // A lista de verdade abre e tem runas para armadura.
        let de_verdade = crate::price::augments();
        assert!(!aug_rows(&de_verdade, "Body Armour", 1, "rune").is_empty());
        // Os números de verdade (revistos em 01/01/2027): cada efeito com o dele, por segundo e sem sobra na conta.
        let valor = |tipo: &str, vazios: u32, nome: &str| {
            let linha = aug_rows(&de_verdade, tipo, vazios, "rune").into_iter().find(|l| l.name == nome);
            linha.map(|l| (l.text, l.value)).expect(nome)
        };
        assert_eq!(valor("Body Armour", 3, "Lesser Rebirth Rune"), ("Regenerate 1.05% of maximum Life per second".into(), 1.05));
        assert_eq!(valor("Boots", 1, "Rune of Liberation").1, 0.3);
        assert_eq!(valor("Helmet", 1, "Lesser Charging Rune").1, 8.0);
        // A lista não tem corte: a peça de corpo tem mais de 90 runas.
        assert!(aug_rows(&de_verdade, "Body Armour", 1, "rune").len() > 90);
        // Com dois números, a média, como nas linhas do item.
        let nucleos = aug_rows(&de_verdade, "Bow", 1, "soulcore");
        let caos = nucleos.iter().find(|l| l.name == "Citaqualotl's Soul Core of Foulness").map(|l| (l.text.as_str(), l.value));
        assert_eq!(caos, Some(("Adds 19 to 29 Chaos damage", 24.0)));
        // Nos escudos da 1.0 valem a runa que os dados ainda marcam com "Shield" (Desert Rune) e a que já vem com o
        // nome novo (Ancient Rune of Retaliation); o Idol of Greust dá um efeito no Targe e outro no Tower Shield.
        let nomes = |tipo: &str, kind: &str| aug_rows(&de_verdade, tipo, 1, kind).into_iter().map(|l| l.name).collect::<Vec<_>>();
        for escudo in ["TowerShield", "CrestShield", "Targe"] {
            let runas = nomes(escudo, "rune");
            assert!(runas.iter().any(|n| n == "Desert Rune"), "{escudo}: a marcada com Shield");
            assert!(runas.iter().any(|n| n == "Ancient Rune of Retaliation"), "{escudo}: a que vem com o nome novo");
        }
        let greust = |tipo: &str| aug_rows(&de_verdade, tipo, 1, "idol").into_iter().find(|l| l.name == "Idol of Greust").map(|l| l.text);
        assert_eq!(greust("Targe").as_deref(), Some("Gain Deflection Rating equal to 20% of Evasion Rating"));
        assert_eq!(greust("TowerShield").as_deref(), Some("25% of Armour also applies to Elemental Damage"));
        assert_eq!(nomes("TrapTool", "rune"), ["Ancient Rune of Mechanism"]);

        let mut plano = PricePlan::default();
        let escolhida = pick_aug(&mut plano, &linhas[0], "");
        assert_eq!(escolhida, "Iron Rune");
        assert_eq!(plano.stats[0].text, "28% increased Armour (Iron Rune)");
        assert_eq!((plano.stats[0].min, plano.stats[0].trade_id.as_str()), (Some(28.0), "rune.Iron Rune"));
        // A mesma de novo tira.
        assert_eq!(pick_aug(&mut plano, &linhas[0], &escolhida), "");
        assert!(plano.stats.is_empty());
    }
}
