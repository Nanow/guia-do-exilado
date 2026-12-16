//! As contas da aba Economia — porte da parte sem tela de `pages/economy/economy.component.ts`.
//!
//! Preços do poe.ninja por categoria, em Divine; a coluna em Exalted, o preço de cada um dos 7 dias (derivado da
//! variação acumulada que o poe.ninja manda), a ordem e o filtro da tabela, os favoritos, as cotações rápidas, o
//! conversor e o endereço da página do item no poe.ninja. Nada aqui fala com a rede nem desenha.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::UiLang;

/// Uma categoria do poe.ninja com câmbio. `slug` é a parte do endereço no site.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub id: &'static str,
    pub slug: &'static str,
}

/// As categorias, na ordem da tela (a mesma do app em Electron). O nome na tela é termo do jogo:
/// `GameView::term("kind.<id>")`.
pub const KINDS: &[Kind] = &[
    Kind { id: "Currency", slug: "currency" },
    Kind { id: "Fragments", slug: "fragments" },
    Kind { id: "Runes", slug: "runes" },
    Kind { id: "SoulCores", slug: "soul-cores" },
    Kind { id: "Essences", slug: "essences" },
    Kind { id: "Idols", slug: "idols" },
    Kind { id: "UncutGems", slug: "uncut-gems" },
    Kind { id: "LineageSupportGems", slug: "lineage-support-gems" },
    Kind { id: "Abyss", slug: "abyssal-bones" },
    Kind { id: "Ritual", slug: "omens" },
    Kind { id: "Expedition", slug: "expedition" },
    Kind { id: "Delirium", slug: "liquid-emotions" },
    Kind { id: "Breach", slug: "breach-catalyst" },
    Kind { id: "Verisium", slug: "verisium" },
    Kind { id: "Forgemarks", slug: "forgemarks-and-bloodmarks" },
    Kind { id: "PrecursorTablets", slug: "precursor-tablets" },
];

/// A categoria das moedas: sempre carregada, porque dá as cotações rápidas e o conversor.
pub const CURRENCY: &str = "Currency";

/// Uma linha da tabela.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub kind: String,
    pub id: String,
    /// O nome oficial em inglês, como o poe.ninja manda. Na tela passa pelo `GameView::game_name`.
    pub name: String,
    /// Preço em Divine.
    pub div: f64,
    /// Preço em Exalted, quando a categoria tem a taxa.
    pub ex: Option<f64>,
    /// Variação dos 7 dias, em %.
    pub change: Option<f64>,
    /// Preço em Divine em cada um dos últimos dias (vazio quando o poe.ninja não tem o histórico).
    pub series: Vec<f64>,
    pub details_id: String,
    /// A raridade, na categoria em que o mesmo nome tem um preço para cada uma (`Normal`, `Magic`, `Rare`). Vazia nas
    /// outras.
    pub variant: String,
}

/// O que o poe.ninja diz de um item, já lido (o `NinjaLine` do `gde-net`, sem depender dele).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Line<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub value: f64,
    pub change: Option<f64>,
    pub spark: &'a [Option<f64>],
    pub details_id: &'a str,
    pub variant: &'a str,
}

impl Row {
    /// A linha de uma categoria. `ex_rate` é quantos Exalted vale um Divine nessa categoria.
    pub fn new(kind: &str, line: &Line<'_>, ex_rate: Option<f64>) -> Self {
        Self {
            kind: kind.to_owned(),
            id: line.id.to_owned(),
            name: line.name.to_owned(),
            div: line.value,
            ex: ex_rate.filter(|rate| *rate != 0.0).map(|rate| line.value * rate),
            change: line.change,
            series: series(line.value, line.change, line.spark),
            details_id: line.details_id.to_owned(),
            variant: line.variant.to_owned(),
        }
    }

    /// O termo do jogo com a raridade da linha (`GameView::term`), quando ela tem uma que o app conhece.
    pub fn rarity_term(&self) -> Option<&'static str> {
        match self.variant.as_str() {
            "Normal" => Some("rarity.normal"),
            "Magic" => Some("rarity.magic"),
            "Rare" => Some("rarity.rare"),
            _ => None,
        }
    }
}

/// O poe.ninja dá a variação acumulada de cada dia; volta ao preço em Divine. O preço de hoje é `now` e a variação
/// total é `total`: o de 7 dias atrás é `now / (1 + total/100)`, e cada dia é esse vezes `(1 + p/100)`.
///
/// Um dia sem número repete o anterior (no app em Electron ele virava 0 %, um degrau falso no gráfico).
pub fn series(now: f64, total: Option<f64>, spark: &[Option<f64>]) -> Vec<f64> {
    let Some(total) = total else { return Vec::new() };
    if spark.is_empty() || total <= -100.0 {
        return Vec::new();
    }
    let base = now / (1.0 + total / 100.0);
    let mut last = base;
    spark
        .iter()
        .map(|day| {
            if let Some(change) = day {
                last = base * (1.0 + change / 100.0);
            }
            last
        })
        .collect()
}

// ─────────────────────────────── a tabela ───────────────────────────────

/// A coluna pela qual a tabela está em ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SortKey {
    Name,
    #[default]
    Div,
    Ex,
    Change,
}

/// A ordem da tabela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sort {
    pub key: SortKey,
    pub desc: bool,
}

impl Default for Sort {
    /// O mais caro primeiro.
    fn default() -> Self {
        Self { key: SortKey::Div, desc: true }
    }
}

impl Sort {
    /// Clicar no título da coluna: a mesma coluna inverte; outra começa do maior (o nome, de A a Z).
    pub fn click(self, key: SortKey) -> Self {
        if self.key == key {
            Self { key, desc: !self.desc }
        } else {
            Self { key, desc: key != SortKey::Name }
        }
    }

    /// A seta do título da coluna, quando é ela que ordena.
    pub fn arrow(self, key: SortKey) -> &'static str {
        match (self.key == key, self.desc) {
            (false, _) => "",
            (true, true) => "↓",
            (true, false) => "↑",
        }
    }
}

/// Põe as linhas na ordem pedida. Sem valor, o Exalted conta como 0 e a variação fica por último.
pub fn sort_rows(rows: &mut [&Row], sort: Sort) {
    // Pelo nome, cada nome vai para minúsculas uma vez só (as duas ordens são estáveis: empate fica como estava). Até
    // 10/12/2026 a comparação fazia as minúsculas dos dois lados a cada par, a cada desenho da tabela.
    if sort.key == SortKey::Name {
        if sort.desc {
            rows.sort_by_cached_key(|row| std::cmp::Reverse(row.name.to_lowercase()));
        } else {
            rows.sort_by_cached_key(|row| row.name.to_lowercase());
        }
        return;
    }
    let number = |row: &Row| match sort.key {
        SortKey::Div | SortKey::Name => row.div,
        SortKey::Ex => row.ex.unwrap_or(0.0),
        SortKey::Change => row.change.unwrap_or(f64::NEG_INFINITY),
    };
    rows.sort_by(|a, b| {
        let order = number(a).total_cmp(&number(b));
        if sort.desc {
            order.reverse()
        } else {
            order
        }
    });
}

/// Um favorito: categoria e id. Os nomes curtos (`k`, `id`) são os do `localStorage` do app em Electron.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fav {
    pub k: String,
    pub id: String,
}

/// O que a tabela mostra: os favoritos ou uma categoria.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    Favorites,
    Kind(String),
}

impl Default for View {
    fn default() -> Self {
        Self::Kind(CURRENCY.to_owned())
    }
}

/// As linhas da tabela, filtradas e em ordem.
///
/// Com texto na busca, procura em **todas** as categorias já carregadas (pelo nome em inglês ou pelo nome no
/// idioma do jogo, que `localized` dá); sem texto, mostra a vista escolhida.
pub fn visible<'a>(
    data: &'a BTreeMap<String, Vec<Row>>,
    view: &View,
    favs: &[Fav],
    query: &str,
    sort: Sort,
    localized: impl Fn(&str) -> String,
) -> Vec<&'a Row> {
    let query = query.trim().to_lowercase();
    let mut rows: Vec<&Row> = if !query.is_empty() {
        // Na ordem das categorias da tela, para empates saírem sempre iguais.
        KINDS.iter().filter_map(|kind| data.get(kind.id)).flatten().collect()
    } else {
        match view {
            View::Favorites => favs
                .iter()
                .filter_map(|fav| data.get(&fav.k)?.iter().find(|row| row.id == fav.id))
                .collect(),
            View::Kind(kind) => data.get(kind).map(|rows| rows.iter().collect()).unwrap_or_default(),
        }
    };
    if !query.is_empty() {
        rows.retain(|row| contains_folded(&row.name, &query) || contains_folded(&localized(&row.name), &query));
    }
    sort_rows(&mut rows, sort);
    rows
}

/// `text` em minúsculas contém `lower` (já em minúsculas)? Com o texto todo em ASCII (os nomes em inglês), sem criar
/// outro texto: a busca da Economia passa por todas as linhas carregadas a cada desenho.
fn contains_folded(text: &str, lower: &str) -> bool {
    if !text.is_ascii() || !lower.is_ascii() {
        return text.to_lowercase().contains(lower);
    }
    let (text, lower) = (text.as_bytes(), lower.as_bytes());
    lower.is_empty() || text.windows(lower.len()).any(|window| window.eq_ignore_ascii_case(lower))
}

/// As categorias que a vista precisa: as moedas sempre (cotações e conversor), mais a da vista ou as dos favoritos.
pub fn needed(view: &View, favs: &[Fav]) -> Vec<String> {
    let mut kinds = vec![CURRENCY.to_owned()];
    let more: Vec<&str> = match view {
        View::Favorites => favs.iter().map(|fav| fav.k.as_str()).collect(),
        View::Kind(kind) => vec![kind.as_str()],
    };
    for kind in more {
        if KINDS.iter().any(|known| known.id == kind) && !kinds.iter().any(|k| k == kind) {
            kinds.push(kind.to_owned());
        }
    }
    kinds
}

/// Liga e desliga um favorito.
pub fn toggle_fav(favs: &mut Vec<Fav>, kind: &str, id: &str) {
    match favs.iter().position(|fav| fav.k == kind && fav.id == id) {
        Some(at) => {
            favs.remove(at);
        }
        None => favs.push(Fav { k: kind.to_owned(), id: id.to_owned() }),
    }
}

pub fn is_fav(favs: &[Fav], kind: &str, id: &str) -> bool {
    favs.iter().any(|fav| fav.k == kind && fav.id == id)
}

// ─────────────────────────────── cotações e conversor ───────────────────────────────

/// A unidade de uma cotação rápida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Ex,
    Div,
}

/// Um cartão de cotação rápida: quanto vale o item, na unidade dita.
#[derive(Debug, Clone, PartialEq)]
pub struct Quote<'a> {
    pub row: &'a Row,
    pub amount: f64,
    pub unit: Unit,
}

/// Os cartões do alto da tela: o Divine e o Chaos em Exalted, e o Mirror em Divine.
pub fn quotes<'a>(currency: &'a [Row], ex_rate: Option<f64>) -> Vec<Quote<'a>> {
    let find = |id: &str| currency.iter().find(|row| row.id == id);
    let mut out = Vec::new();
    if let Some(rate) = ex_rate.filter(|rate| *rate != 0.0) {
        if let Some(divine) = find("divine") {
            out.push(Quote { row: divine, amount: rate, unit: Unit::Ex });
        }
        if let Some(chaos) = find("chaos") {
            out.push(Quote { row: chaos, amount: chaos.div * rate, unit: Unit::Ex });
        }
    }
    if let Some(mirror) = currency.iter().find(|row| row.id.to_lowercase().starts_with("mirror")) {
        out.push(Quote { row: mirror, amount: mirror.div, unit: Unit::Div });
    }
    out
}

/// Quanto `amount` de uma moeda vale na outra, pelos preços em Divine. `None` quando a de destino não tem preço.
pub fn convert(amount: f64, from_div: f64, to_div: f64) -> Option<f64> {
    (to_div != 0.0 && to_div.is_finite()).then(|| amount * from_div / to_div)
}

/// O número digitado no conversor: aceita vírgula ou ponto; o que não é número vale 0 (como o `+$event || 0`).
pub fn parse_amount(text: &str) -> f64 {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.0).unwrap_or(0.0)
}

// ─────────────────────────────── poe.ninja ───────────────────────────────

/// A liga como o poe.ninja a escreve no endereço: só letras e números, em minúsculas, e a hardcore com `hc` no fim
/// ("HC Conquerors of Wraeclast" → `conquerorsofwraeclasthc`, o mesmo `url` que o próprio poe.ninja dá à liga).
pub fn ninja_league(league: &str) -> String {
    let lower = league.to_lowercase();
    let (rest, hc) = match lower.strip_prefix("hc ") {
        Some(rest) => (rest, true),
        None => (lower.as_str(), false),
    };
    let mut path: String = rest.chars().filter(char::is_ascii_alphanumeric).collect();
    if hc {
        path.push_str("hc");
    }
    path
}

/// A página do item no poe.ninja: `https://poe.ninja/poe2/economy/<liga>/<categoria>/<item>`, com a liga de
/// [`ninja_league`].
pub fn ninja_url(league: &str, kind: &str, details_id: &str) -> String {
    let slug = KINDS.iter().find(|known| known.id == kind).map_or("currency", |known| known.slug);
    let path = ninja_league(league);
    let item: String = details_id.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    format!("https://poe.ninja/poe2/economy/{path}/{slug}/{item}")
}

// ─────────────────────────────── números e gráfico ───────────────────────────────

/// Um preço para a tela: inteiro a partir de 100, uma casa a partir de 10, duas abaixo disso; com o separador de
/// milhar e de decimal do idioma (o `toLocaleString` do app em Electron, sem zeros à direita).
///
/// Abaixo de 0,01 o app em Electron escrevia "0" (um Exalted vale 0,002 Divine); aqui ficam dois algarismos
/// significativos: `0,0022`.
pub fn format_amount(value: f64, lang: UiLang) -> String {
    if !value.is_finite() {
        return "—".to_owned();
    }
    let abs = value.abs();
    let places = if abs >= 100.0 {
        0
    } else if abs >= 10.0 {
        1
    } else if abs >= 0.01 || abs == 0.0 {
        2
    } else {
        // Dois algarismos depois dos zeros: 0,0022 · 0,00041.
        (2 - abs.log10().floor() as i64).clamp(2, 8) as usize - 1
    };
    let text = format!("{:.*}", places, value.abs());
    let (int, frac) = text.split_once('.').unwrap_or((&text, ""));
    let frac = frac.trim_end_matches('0');
    let (group, decimal) = match lang {
        UiLang::PtBr => ('.', ','),
        UiLang::En => (',', '.'),
    };
    let mut grouped = String::new();
    for (index, digit) in int.chars().enumerate() {
        if index > 0 && (int.len() - index) % 3 == 0 {
            grouped.push(group);
        }
        grouped.push(digit);
    }
    let negative = value < 0.0 && (grouped.chars().any(|c| c != '0' && c != group) || !frac.is_empty());
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&grouped);
    if !frac.is_empty() {
        out.push(decimal);
        out.push_str(frac);
    }
    out
}

/// A variação para a tela: `+18%`, `-40%`, `0%`; sem número, o travessão.
pub fn format_change(change: Option<f64>) -> String {
    match change {
        None => "—".to_owned(),
        Some(change) => {
            let rounded = change.round();
            // `-0` não existe na tela.
            let rounded = if rounded == 0.0 { 0.0 } else { rounded };
            if rounded > 0.0 {
                format!("+{rounded:.0}%")
            } else {
                format!("{rounded:.0}%")
            }
        }
    }
}

/// A escala vertical do gráfico de 7 dias: uma folga de 15 % acima e abaixo; com preço parado, a folga sai de 2 %
/// do preço (ou de 1, se o preço for zero).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
}

impl Scale {
    /// `None` com menos de dois dias: não há linha a desenhar.
    pub fn of(series: &[f64]) -> Option<Self> {
        if series.len() < 2 {
            return None;
        }
        let lo = series.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = series.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut span = hi - lo;
        if span == 0.0 {
            span = hi * 0.02;
        }
        if span == 0.0 {
            span = 1.0;
        }
        Some(Self { min: lo - span * 0.15, max: hi + span * 0.15 })
    }

    /// Onde o valor fica, de 0 (embaixo) a 1 (em cima).
    pub fn at(self, value: f64) -> f64 {
        let range = self.max - self.min;
        if range == 0.0 {
            0.5
        } else {
            (value - self.min) / range
        }
    }

    /// Os quatro valores das linhas de grade, de cima para baixo.
    pub fn grid(self) -> [f64; 4] {
        [0.0, 1.0, 2.0, 3.0].map(|step| self.max - (self.max - self.min) * step / 3.0)
    }
}

/// Os dias que ganham rótulo embaixo do gráfico: o primeiro, o do meio e o último.
pub fn labeled_days(len: usize) -> Vec<usize> {
    match len {
        0 => Vec::new(),
        1 => vec![0],
        _ => {
            let mut days = vec![0, (len - 1) / 2, len - 1];
            days.dedup();
            days
        }
    }
}

/// O mini-gráfico da linha da tabela: cada dia de 0 (embaixo) a 1 (em cima); preço parado fica no meio.
pub fn spark_points(series: &[f64]) -> Vec<f64> {
    if series.len() < 2 {
        return Vec::new();
    }
    let lo = series.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = series.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = hi - lo;
    series.iter().map(|value| if span == 0.0 { 0.5 } else { (value - lo) / span }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(kind: &str, id: &str, name: &str, div: f64, ex: Option<f64>, change: Option<f64>) -> Row {
        Row { kind: kind.into(), id: id.into(), name: name.into(), div, ex, change, ..Row::default() }
    }

    #[test]
    fn a_serie_volta_ao_preco_de_cada_dia() {
        // Hoje vale 2,4 e subiu 20 % em 7 dias: há 7 dias valia 2.
        let spark = [Some(0.0), Some(10.0), None, Some(20.0)];
        let s = series(2.4, Some(20.0), &spark);
        assert_eq!(s.len(), 4);
        assert!((s[0] - 2.0).abs() < 1e-9);
        assert!((s[1] - 2.2).abs() < 1e-9);
        assert!((s[2] - 2.2).abs() < 1e-9, "dia sem número repete o anterior");
        assert!((s[3] - 2.4).abs() < 1e-9, "o último é o preço de hoje");
    }

    #[test]
    fn a_raridade_da_linha_vira_termo_do_jogo() {
        let term = |variant: &str| Row::new("PrecursorTablets", &Line { variant, ..Line::default() }, None).rarity_term();
        assert_eq!(term("Normal"), Some("rarity.normal"));
        assert_eq!(term("Magic"), Some("rarity.magic"));
        assert_eq!(term("Rare"), Some("rarity.rare"));
        assert_eq!(term(""), None, "no câmbio não há raridade");
        assert_eq!(term("Outra"), None);
    }

    #[test]
    fn sem_historico_nao_ha_serie() {
        assert!(series(1.0, None, &[Some(1.0)]).is_empty());
        assert!(series(1.0, Some(5.0), &[]).is_empty());
        assert!(series(1.0, Some(-100.0), &[Some(1.0)]).is_empty(), "-100 % daria divisão por zero");
    }

    #[test]
    fn a_linha_calcula_o_exalted_pela_taxa() {
        let spark = [Some(1.0), Some(2.0)];
        let line = Line { id: "chaos", name: "Chaos Orb", value: 0.1305, change: Some(2.0), spark: &spark, details_id: "chaos-orb", variant: "" };
        let row = Row::new("Currency", &line, Some(461.0));
        assert!((row.ex.unwrap() - 60.1605).abs() < 1e-9);
        assert_eq!(row.series.len(), 2);
        assert_eq!(Row::new("Currency", &line, None).ex, None);
        assert_eq!(Row::new("Currency", &line, Some(0.0)).ex, None);
    }

    #[test]
    fn a_ordem_das_colunas() {
        let a = row("Currency", "a", "Bravo", 3.0, Some(10.0), Some(-5.0));
        let b = row("Currency", "b", "alfa", 1.0, None, None);
        let c = row("Currency", "c", "Charlie", 2.0, Some(5.0), Some(12.0));
        let ids = |sort: Sort| {
            let mut rows = vec![&a, &b, &c];
            sort_rows(&mut rows, sort);
            rows.iter().map(|r| r.id.as_str()).collect::<String>()
        };
        assert_eq!(ids(Sort::default()), "acb", "o mais caro primeiro");
        assert_eq!(ids(Sort::default().click(SortKey::Div)), "bca", "o mesmo título inverte");
        assert_eq!(ids(Sort::default().click(SortKey::Name)), "bac", "nome: de A a Z, sem diferença de maiúsculas");
        assert_eq!(ids(Sort::default().click(SortKey::Ex)), "acb", "sem Exalted conta 0");
        assert_eq!(ids(Sort::default().click(SortKey::Change)), "cab", "sem variação vai para o fim");
        // Nome de Z a A, e o empate (mesmo nome, outra caixa) fica na ordem em que estava, nos dois sentidos.
        let d = row("Currency", "d", "ALFA", 0.5, None, None);
        let nomes = |desc: bool| {
            let mut rows = vec![&a, &b, &c, &d];
            sort_rows(&mut rows, Sort { key: SortKey::Name, desc });
            rows.iter().map(|r| r.id.as_str()).collect::<String>()
        };
        assert_eq!(nomes(false), "bdac");
        assert_eq!(nomes(true), "cabd");
    }

    /// A busca sem diferença de maiúsculas, com e sem acento, dá o mesmo que pôr tudo em minúsculas.
    #[test]
    fn a_busca_ignora_maiusculas() {
        for (texto, busca) in [
            ("Divine Orb", "divine"),
            ("Divine Orb", "ne o"),
            ("Divine Orb", "orbs"),
            ("Orbe Divino", "orbe d"),
            ("Pedra Élfica", "élf"),
            ("Pedra Élfica", "elf"),
            ("Chaos", ""),
            ("", "a"),
        ] {
            assert_eq!(contains_folded(texto, busca), texto.to_lowercase().contains(busca), "{texto} / {busca}");
        }
    }

    #[test]
    fn a_seta_mostra_a_coluna_e_o_sentido() {
        let sort = Sort::default();
        assert_eq!(sort.arrow(SortKey::Div), "↓");
        assert_eq!(sort.arrow(SortKey::Name), "");
        assert_eq!(sort.click(SortKey::Name).arrow(SortKey::Name), "↑");
    }

    fn mesa() -> BTreeMap<String, Vec<Row>> {
        let mut data = BTreeMap::new();
        data.insert(
            "Currency".to_owned(),
            vec![row("Currency", "divine", "Divine Orb", 1.0, Some(461.0), None), row("Currency", "chaos", "Chaos Orb", 0.13, Some(60.0), Some(1.0))],
        );
        data.insert("Runes".to_owned(), vec![row("Runes", "iron", "Iron Rune", 0.001, None, None)]);
        data
    }

    #[test]
    fn a_busca_olha_todas_as_categorias_e_o_nome_no_idioma_do_jogo() {
        let data = mesa();
        let pt = |name: &str| if name == "Iron Rune" { "Runa de Ferro".to_owned() } else { name.to_owned() };
        let found = visible(&data, &View::default(), &[], "orb", Sort::default(), pt);
        assert_eq!(found.len(), 2);
        let found = visible(&data, &View::default(), &[], " FERRO ", Sort::default(), pt);
        assert_eq!(found.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["iron"], "pelo nome em português");
        let found = visible(&data, &View::default(), &[], "", Sort::default(), pt);
        assert_eq!(found.len(), 2, "sem texto, só a categoria da vista");
    }

    #[test]
    fn os_favoritos_mostram_o_que_ja_carregou() {
        let data = mesa();
        let mut favs = Vec::new();
        toggle_fav(&mut favs, "Runes", "iron");
        toggle_fav(&mut favs, "Essences", "x");
        toggle_fav(&mut favs, "Currency", "chaos");
        let found = visible(&data, &View::Favorites, &favs, "", Sort::default(), str::to_owned);
        assert_eq!(found.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["chaos", "iron"]);
        assert!(is_fav(&favs, "Runes", "iron"));
        toggle_fav(&mut favs, "Runes", "iron");
        assert!(!is_fav(&favs, "Runes", "iron"));
        assert_eq!(favs.len(), 2);
    }

    #[test]
    fn a_vista_pede_as_moedas_e_o_que_falta() {
        assert_eq!(needed(&View::default(), &[]), ["Currency"]);
        assert_eq!(needed(&View::Kind("Runes".into()), &[]), ["Currency", "Runes"]);
        let favs = [
            Fav { k: "Runes".into(), id: "a".into() },
            Fav { k: "Runes".into(), id: "b".into() },
            Fav { k: "Breach".into(), id: "c".into() },
            Fav { k: "Inventada".into(), id: "d".into() },
        ];
        assert_eq!(needed(&View::Favorites, &favs), ["Currency", "Runes", "Breach"], "sem repetir e sem categoria inventada");
    }

    #[test]
    fn os_favoritos_tem_o_formato_do_app_em_electron() {
        let favs: Vec<Fav> = serde_json::from_str(r#"[{"k":"Currency","id":"divine"}]"#).unwrap();
        assert_eq!(favs[0], Fav { k: "Currency".into(), id: "divine".into() });
        assert_eq!(serde_json::to_string(&favs).unwrap(), r#"[{"k":"Currency","id":"divine"}]"#);
    }

    #[test]
    fn as_cotacoes_rapidas() {
        let currency = vec![
            row("Currency", "divine", "Divine Orb", 1.0, None, None),
            row("Currency", "chaos", "Chaos Orb", 0.1305, None, None),
            row("Currency", "mirror", "Mirror of Kalandra", 980.0, None, None),
        ];
        let quotes = quotes(&currency, Some(461.0));
        assert_eq!(quotes.len(), 3);
        assert_eq!((quotes[0].row.id.as_str(), quotes[0].amount, quotes[0].unit), ("divine", 461.0, Unit::Ex));
        assert!((quotes[1].amount - 60.1605).abs() < 1e-9);
        assert_eq!((quotes[2].amount, quotes[2].unit), (980.0, Unit::Div));
        assert_eq!(super::quotes(&currency, None).len(), 1, "sem a taxa, só o Mirror");
    }

    #[test]
    fn o_conversor() {
        assert_eq!(convert(2.0, 1.0, 0.5), Some(4.0));
        assert_eq!(convert(1.0, 1.0, 0.0), None);
        assert_eq!(parse_amount("1,5"), 1.5);
        assert_eq!(parse_amount(" 3 "), 3.0);
        assert_eq!(parse_amount("abc"), 0.0);
        assert_eq!(parse_amount("-2"), 0.0);
    }

    #[test]
    fn a_pagina_do_poe_ninja() {
        assert_eq!(ninja_url("Runes of Aldur", "Currency", "divine-orb"), "https://poe.ninja/poe2/economy/runesofaldur/currency/divine-orb");
        assert_eq!(ninja_url("HC Runes of Aldur", "SoulCores", "x"), "https://poe.ninja/poe2/economy/runesofaldurhc/soul-cores/x");
        assert_eq!(ninja_url("Standard", "Inventada", "a b\"c"), "https://poe.ninja/poe2/economy/standard/currency/abc");
        // Estas três têm no site um nome que não é o da categoria: com o outro, a página não existe (16/12/2026).
        let page = |kind: &str| ninja_url("Standard", kind, "x");
        assert_eq!(page("Ritual"), "https://poe.ninja/poe2/economy/standard/omens/x");
        assert_eq!(page("Delirium"), "https://poe.ninja/poe2/economy/standard/liquid-emotions/x");
        assert_eq!(page("Breach"), "https://poe.ninja/poe2/economy/standard/breach-catalyst/x");
        assert_eq!(page("PrecursorTablets"), "https://poe.ninja/poe2/economy/standard/precursor-tablets/x");
        // As ligas da 1.0 do jogo, como o poe.ninja as lista (11/12/2026).
        assert_eq!(ninja_league("Conquerors of Wraeclast"), "conquerorsofwraeclast");
        assert_eq!(ninja_league("HC Conquerors of Wraeclast"), "conquerorsofwraeclasthc");
        assert_eq!(ninja_league("HC Early Access"), "earlyaccesshc");
    }

    #[test]
    fn os_numeros_no_idioma_da_interface() {
        assert_eq!(format_amount(461.0, UiLang::PtBr), "461");
        assert_eq!(format_amount(1234.4, UiLang::PtBr), "1.234");
        assert_eq!(format_amount(1234.4, UiLang::En), "1,234");
        assert_eq!(format_amount(12.34, UiLang::PtBr), "12,3");
        assert_eq!(format_amount(0.1305, UiLang::PtBr), "0,13");
        assert_eq!(format_amount(0.1305, UiLang::En), "0.13");
        assert_eq!(format_amount(2.0, UiLang::En), "2", "sem zeros à direita");
        assert_eq!(format_amount(0.002169, UiLang::En), "0.0022", "abaixo de 0,01: dois algarismos");
        assert_eq!(format_amount(0.002169, UiLang::PtBr), "0,0022");
        assert_eq!(format_amount(0.00041, UiLang::En), "0.00041");
        assert_eq!(format_amount(0.0, UiLang::En), "0");
        assert_eq!(format_amount(1_234_567.0, UiLang::En), "1,234,567");
        assert_eq!(format_change(Some(18.43)), "+18%");
        assert_eq!(format_change(Some(-40.26)), "-40%");
        assert_eq!(format_change(Some(-0.2)), "0%");
        assert_eq!(format_change(None), "—");
    }

    #[test]
    fn a_escala_do_grafico() {
        assert_eq!(Scale::of(&[1.0]), None);
        let scale = Scale::of(&[2.0, 4.0]).unwrap();
        assert!((scale.min - 1.7).abs() < 1e-9 && (scale.max - 4.3).abs() < 1e-9);
        assert!((scale.at(4.3) - 1.0).abs() < 1e-9);
        let grid = scale.grid();
        assert!((grid[0] - 4.3).abs() < 1e-9 && (grid[3] - 1.7).abs() < 1e-9);
        let parado = Scale::of(&[5.0, 5.0]).unwrap();
        assert!((parado.max - 5.015).abs() < 1e-9, "preço parado: folga de 2 %");
        let zero = Scale::of(&[0.0, 0.0]).unwrap();
        assert!((zero.max - 0.15).abs() < 1e-9);
        assert_eq!(labeled_days(7), [0, 3, 6]);
        assert_eq!(labeled_days(2), [0, 1]);
        assert_eq!(spark_points(&[1.0, 3.0, 2.0]), [0.0, 1.0, 0.5]);
        assert_eq!(spark_points(&[2.0, 2.0]), [0.5, 0.5]);
    }
}
