//! Tábuas (os tablets que dão modificadores a um mapa): a busca do baú e a do site de trade, das mesmas escolhas.
//!
//! Porte de `stash-search/mod-regex.ts`, `mod-search.ts` e `mod-trade.ts` do Guia do Exilado de origem (commit
//! `305b480`, de 26/12/2026, ainda em MIT), só a parte das tábuas. Os dados estão em `assets/data/tablets.json`: os
//! modificadores, as bases, os afixos e as palavras dos nomes vêm de lá (que os tira do PoE2DB), e os ids do site de
//! trade foram conferidos em `/api/trade2/data/stats` em 28/12/2026.
//!
//! A busca do jogo olha linha por linha do item. O trecho de cada modificador é o menor pedaço do texto dele que não
//! aparece em outro modificador, numa linha que toda tábua tem, numa nota de preço nem num nome de tábua.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::config::{GameNames, Listing};
use crate::regex_tools::saved::search_len;
use crate::regex_tools::{clean, min_token_len, price_notes, SEARCH_LIMIT};

// ───────────────────────── os dados ─────────────────────────

/// Um tipo de tábua.
#[derive(Debug, Clone, Deserialize)]
pub struct Base {
    pub en: String,
    pub pt: String,
    /// A chave do tipo nos modificadores (`abyss`, `breach`…).
    pub sub: String,
    /// O implícito do tipo no site de trade ("Adds Abysses to a Map").
    pub implicit: String,
}

impl Base {
    pub fn name(&self, names: GameNames) -> &str {
        if names == GameNames::Pt { &self.pt } else { &self.en }
    }

    /// O nome sem a palavra que todo tipo tem ("Ritual Tablet" = "Ritual", "Tábua do Abismo" = "Abismo"), para o
    /// botão que já está debaixo do título "Tábuas". Só encurta: usa palavras do nome oficial.
    pub fn short(&self, names: GameNames) -> &str {
        let short = match names {
            GameNames::En => self.en.strip_suffix(" Tablet"),
            GameNames::Pt => self.pt.strip_prefix("Tábua ").map(|rest| {
                ["de ", "do ", "da "].iter().find_map(|word| rest.strip_prefix(word)).unwrap_or(rest)
            }),
        };
        short.filter(|short| !short.is_empty()).unwrap_or_else(|| self.name(names))
    }
}

#[derive(Debug, Clone, Deserialize)]
struct Alt {
    en: String,
    pt: String,
}

#[derive(Debug, Deserialize)]
struct RawMod {
    gen: u8,
    en: Vec<String>,
    pt: Vec<String>,
    max: f64,
    subs: Vec<String>,
    #[serde(default)]
    dec: Vec<usize>,
    #[serde(default)]
    alt: Vec<Alt>,
    #[serde(default)]
    caps: HashMap<String, f64>,
}

#[derive(Debug, Deserialize)]
struct Pair<T> {
    en: T,
    pt: T,
}

impl<T> Pair<T> {
    fn of(&self, names: GameNames) -> &T {
        if names == GameNames::Pt { &self.pt } else { &self.en }
    }
}

#[derive(Debug, Deserialize)]
struct NameWords {
    first: Vec<String>,
    second: Vec<String>,
}

/// Um filtro do site de trade para uma linha.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct TradeStat {
    pub id: String,
    /// O site guarda o contrário ("faster" para o "slower" do jogo): o mínimo vira máximo negativo.
    #[serde(default)]
    pub neg: bool,
    /// Só vale para estes tipos (nome em inglês). Vazio: para todo tipo que outro filtro da linha não cobre.
    #[serde(default)]
    pub types: Vec<String>,
}

impl TradeStat {
    /// O filtro vale para este tipo de tábua (nome em inglês)? Sem lista de tipos, vale para todos.
    pub fn fits(&self, base: &str) -> bool {
        self.types.is_empty() || self.types.iter().any(|each| each == base)
    }
}

/// A categoria da tábua no site de trade.
pub const CATEGORY: &str = "map.tablet";
/// O filtro do site para as utilizações que restam (`# uses remaining (Tablets)`).
pub const USES_STAT: &str = "pseudo.pseudo_number_of_uses_remaining";

#[derive(Debug, Deserialize)]
struct Raw {
    bases: Vec<Base>,
    mods: Vec<RawMod>,
    extra: Pair<Vec<String>>,
    affixes: Pair<Vec<String>>,
    names: Pair<NameWords>,
    trade: HashMap<String, Vec<TradeStat>>,
}

/// O que os trechos de busca precisam conhecer além dos modificadores: as outras linhas de um item e as palavras dos
/// nomes.
#[derive(Debug)]
struct Words {
    extra: Pair<Vec<String>>,
    affixes: Pair<Vec<String>>,
    names: Pair<NameWords>,
}

/// Uma linha de modificador, com `#` no lugar do número.
#[derive(Debug, Clone)]
pub struct StatLine {
    /// O texto em inglês: é a chave da linha.
    pub key: String,
    pub pt: String,
    /// 1 = prefixo, 2 = sufixo.
    pub gen: u8,
    /// O maior valor que a linha rola.
    pub max: i64,
    /// Os tipos de tábua em que ela rola.
    pub subs: Vec<String>,
    /// O valor pode ter casa decimal ("5.86%").
    pub dec: bool,
    alt: Vec<Alt>,
    max_by_sub: HashMap<String, i64>,
}

impl StatLine {
    pub fn text(&self, names: GameNames) -> &str {
        if names == GameNames::Pt { &self.pt } else { &self.key }
    }

    /// Dá para pedir um mínimo? Só com um número só na linha, e quando ele passa de 1.
    pub fn has_min(&self) -> bool {
        self.key.matches('#').count() == 1 && self.max >= 2
    }

    /// O maior valor nestes tipos ("additional Shrines": 2 só na Overseer Tablet). Sem tipo: o maior de todos.
    pub fn max_on(&self, subs: &[&str]) -> i64 {
        let here = subs.iter().filter_map(|sub| self.max_by_sub.get(*sub)).copied().max().unwrap_or(0);
        if here > 0 && here < self.max { here } else { self.max }
    }

    /// O texto da linha em todas as formas em que o jogo a escreve (o plural e, se há, o singular), em minúsculas.
    pub fn forms(&self, names: GameNames) -> Vec<String> {
        let alts = self.alt.iter().map(|alt| if names == GameNames::Pt { &alt.pt } else { &alt.en });
        std::iter::once(self.text(names)).chain(alts.map(String::as_str)).map(clean).collect()
    }
}

/// Os dados das tábuas e os trechos de busca de cada idioma, calculados na primeira vez que alguém pede.
pub struct Tablets {
    pub bases: Vec<Base>,
    pub lines: Vec<StatLine>,
    trade: HashMap<String, Vec<TradeStat>>,
    words: Words,
    tokens: [OnceLock<Tokens>; 2],
}

/// Os dados embutidos.
pub fn tablets() -> &'static Tablets {
    static DATA: OnceLock<Tablets> = OnceLock::new();
    DATA.get_or_init(|| {
        let raw: Raw = serde_json::from_str(include_str!("../../../../assets/data/tablets.json"))
            .expect("assets/data/tablets.json é um JSON no formato esperado");
        Tablets {
            lines: stat_lines(&raw.mods),
            bases: raw.bases,
            trade: raw.trade,
            words: Words { extra: raw.extra, affixes: raw.affixes, names: raw.names },
            tokens: [OnceLock::new(), OnceLock::new()],
        }
    })
}

/// A busca do jogo olha linha por linha, e o mesmo texto pode rolar em mais de um modificador: cada texto é uma linha.
fn stat_lines(mods: &[RawMod]) -> Vec<StatLine> {
    let mut out: Vec<StatLine> = Vec::new();
    for def in mods {
        for (i, en) in def.en.iter().enumerate() {
            let first = i == 0;
            let dec = def.dec.contains(&i);
            let top = |sub: &String| def.caps.get(sub).copied().unwrap_or(def.max) as i64;
            match out.iter_mut().find(|line| line.key == *en) {
                None => out.push(StatLine {
                    key: en.clone(),
                    pt: def.pt.get(i).unwrap_or(en).clone(),
                    gen: def.gen,
                    max: if first { def.max as i64 } else { 0 },
                    subs: def.subs.clone(),
                    dec,
                    alt: if first { def.alt.clone() } else { Vec::new() },
                    max_by_sub: def.subs.iter().map(|sub| (sub.clone(), if first { top(sub) } else { 0 })).collect(),
                }),
                Some(line) => {
                    line.dec |= dec;
                    if first {
                        line.max = line.max.max(def.max as i64);
                        for sub in &def.subs {
                            let known = line.max_by_sub.get(sub).copied().unwrap_or(0);
                            line.max_by_sub.insert(sub.clone(), known.max(top(sub)));
                        }
                    }
                    for sub in &def.subs {
                        if !line.subs.contains(sub) {
                            line.subs.push(sub.clone());
                        }
                    }
                }
            }
        }
    }
    out
}

impl Tablets {
    pub fn line(&self, key: &str) -> Option<&StatLine> {
        self.lines.iter().find(|line| line.key == key)
    }

    pub fn base(&self, en: &str) -> Option<&Base> {
        self.bases.iter().find(|base| base.en == en)
    }

    /// A linha rola em todo tipo de tábua?
    pub fn everywhere(&self, line: &StatLine) -> bool {
        self.bases.iter().all(|base| line.subs.contains(&base.sub))
    }

    /// Os filtros do site para uma linha.
    pub fn trade_stats(&self, key: &str) -> &[TradeStat] {
        self.trade.get(key).map_or(&[], Vec::as_slice)
    }

    fn tokens(&self, names: GameNames) -> &Tokens {
        self.tokens[usize::from(names == GameNames::Pt)].get_or_init(|| Tokens::build(self, names))
    }

    /// O termo de busca de uma linha; com `min` acima de zero, o número entra antes ou depois do trecho, como no item.
    /// Vazio: a linha não tem trecho só dela.
    pub fn term(&self, key: &str, min: i64, names: GameNames) -> String {
        self.line(key).map_or_else(String::new, |line| self.tokens(names).term(line, min, names))
    }

    /// O trecho do nome de um tipo de tábua.
    pub fn base_term(&self, en: &str, names: GameNames) -> String {
        self.tokens(names).bases.get(en).cloned().unwrap_or_default()
    }
}

// ───────────────────────── o texto ─────────────────────────

/// "Item Class: Tablet" / "Classe do Item: Tábua": sem tipo escolhido, os modificadores sozinhos acertam outros itens.
const fn tablet_class(names: GameNames) -> &'static str {
    match names {
        GameNames::Pt => "m: t.bua",
        GameNames::En => "s: tab",
    }
}

/// As classes de item que a regex de vendedor não lista, por não se comprarem na campanha. Com as de lá
/// ([`super::VENDOR_CLASSES`]) são todas as que aparecem em "Item Class: …".
const OTHER_CLASSES: [(&str, &str); 7] = [
    ("Shields", "Escudos"),
    ("Jewels", "Joias"),
    ("Life Flasks", "Frascos de Vida"),
    ("Mana Flasks", "Frascos de Mana"),
    ("Charms", "Patuás"),
    ("Relics", "Relíquias"),
    ("Tablet", "Tábua"),
];

/// As linhas que um item mostra além dos modificadores: o trecho não pode acertá-las.
const COMMON: &[&str] = &[
    "item class: #", "rarity: normal", "rarity: magic", "rarity: rare", "rarity: unique", "item level: #",
    "quality: +#% (augmented)", "corrupted", "unidentified", "sockets: s s s", "can be used in a map device",
    "requires: level # (unmet), # (augmented) str, # (unmet) dex, # int",
    "requires: # (unmet) strength, # dexterity, # intelligence", "requires: level #, # str, # dex, # int",
    "physical damage: #-# (augmented)", "elemental damage: #-# (fire), #-# (cold), #-# (lightning)",
    "fire damage: #-# (fire)", "cold damage: #-# (cold)", "lightning damage: #-# (lightning)",
    "chaos damage: #-# (chaos)", "critical hit chance: #.#%", "attacks per second: #.#", "reload time: #.#",
    "block chance: #%", "armour: #", "evasion rating: #", "energy shield: #", "spirit: #", "grants skill: level #",
    "place this item on the relic altar at the start of the trial of the sekhemas",
    "used automatically when condition is met. can only hold charges while in belt. refill at wells or by killing monsters.",
    "right click to drink. can only hold charges while in belt. refill at wells or by killing monsters.",
    "+# to level of all attack skills", "+#% to critical hit chance", "#% increased armour, evasion and energy shield",
    "companions have #% increased attack speed", "#% increased sand disk travel distance",
];

const COMMON_PT: &[&str] = &[
    "classe do item: #", "raridade: normal", "raridade: mágico", "raridade: raro", "raridade: único",
    "nível do item: #", "qualidade: +#% (augmented)", "corrompido", "não identificado", "encaixes: s s s",
    "requer: nível # (unmet), # (augmented) for, # (unmet) des, # int",
    "requer: # (unmet) força, # destreza, # inteligência", "requer: nível #, # for, # des, # int",
    "dano físico: #-# (augmented)", "dano elemental: #-# (fire), #-# (cold), #-# (lightning)",
    "dano de fogo: #-# (fire)", "dano de frio: #-# (cold)", "dano elétrico: #-# (lightning)",
    "dano de caos: #-# (chaos)", "chance de golpe crítico: #.#%", "ataques por segundo: #.#", "tempo de recarga: #.#",
    "chance de bloqueio: #%", "armadura: #", "evasão: #", "escudo de energia: #", "espírito: #",
    "concede habilidade: # nível #", "coloque este item no altar de relíquias no início da provação das sekhemas",
    "usado automaticamente quando a condição é cumprida. só pode manter cargas enquanto estiver no cinto. recarrega em poços ou ao matar monstros.",
    "clique com o botão direito para beber. só pode manter cargas enquanto estiver no cinto. recarrega em poços ou ao matar monstros.",
    "usado automaticamente quando a condição é atendida. só pode armazenar cargas enquanto estiver no cinto. recarrega em poços ou ao matar monstros.",
    "clique com o botão direito para beber. só pode armazenar cargas enquanto estiver no cinto. recarrega em poços ou ao matar monstros.",
    "insira-a em um encaixe de joias atribuída à árvore de habilidades passivas. clique com o botão direito para removê-la do encaixe.",
    "pode ser usada em um dispositivo de mapas pessoal para adicionar modificadores em um mapa.",
    "consome # de # cargas ao usar", "recupera # de vida em # segundos", "recupera # de mana em # segundos",
    "+# ao nível de todas as habilidades de ataque", "+#% à chance de golpe crítico",
    "armadura, evasão e escudo de energia aumentados em #%",
    "companheiros têm a velocidade de ataque aumentada em #%",
    "distância de deslocamento do disco de areia aumentado em #%",
];

/// O jogo põe estas palavras em volta do nome da base de qualquer equipamento.
const fn quality_words(names: GameNames) -> [&'static str; 2] {
    match names {
        GameNames::Pt => ["excepcional", "superior"],
        GameNames::En => ["exceptional", "superior"],
    }
}

fn common(names: GameNames) -> Vec<String> {
    let (lines, class): (&[&str], &str) = match names {
        GameNames::Pt => (COMMON_PT, "classe do item: "),
        GameNames::En => (COMMON, "item class: "),
    };
    let pick = |en: &'static str, pt: &'static str| if names == GameNames::Pt { pt } else { en };
    let sold = super::VENDOR_CLASSES.iter().flat_map(|group| group.options).map(|option| pick(option.en, option.pt));
    let other = OTHER_CLASSES.iter().map(|(en, pt)| pick(en, pt));
    lines.iter().map(|line| (*line).to_owned()).chain(sold.chain(other).map(|name| format!("{class}{name}"))).collect()
}


/// O texto na forma em que o trecho é procurado, um byte por letra. Em português, tudo que não é letra simples,
/// número ou pontuação comum vira `.`, que na busca do jogo vale por qualquer letra: o trecho não depende de acento.
fn dotted(line: &str, names: GameNames) -> Vec<u8> {
    line.chars()
        .map(|letter| {
            let plain = if names == GameNames::Pt {
                letter.is_ascii_lowercase() || letter.is_ascii_digit() || " #%+,:'-".contains(letter)
            } else {
                letter.is_ascii()
            };
            if plain { letter as u8 } else { b'.' }
        })
        .collect()
}

/// As linhas juntas, uma por linha, com quebra antes da primeira e depois da última. O que o [`dotted`] devolve é só
/// ASCII: um byte por letra, e a busca de texto da biblioteca padrão serve.
fn wrap<'l>(lines: impl IntoIterator<Item = &'l Vec<u8>>) -> String {
    let mut out = String::from("\n");
    for line in lines {
        out.extend(line.iter().map(|byte| char::from(*byte)));
        out.push('\n');
    }
    out
}

/// `piece` aparece em `hay`? O `.` do pedaço vale por qualquer letra da mesma linha; `before` e `after` são quebras de
/// linha, para o pedaço que só vale no começo ou no fim.
fn occurs(hay: &str, piece: &[u8], before: bool, after: bool) -> bool {
    let bytes = hay.as_bytes();
    let mut needle = Vec::with_capacity(piece.len() + 2);
    let mut wild = Vec::with_capacity(piece.len() + 2);
    if before {
        needle.push(b'\n');
        wild.push(false);
    }
    needle.extend_from_slice(piece);
    wild.extend(piece.iter().map(|byte| *byte == b'.'));
    if after {
        needle.push(b'\n');
        wild.push(false);
    }
    if needle.len() > bytes.len() {
        return false;
    }
    // O maior pedaço sem curinga serve de âncora: a busca de texto da biblioteca padrão o acha depressa (medido em
    // 28/12/2026: comparar janela por janela deixava a primeira busca em português três vezes mais lenta).
    let (mut at, mut size, mut start) = (0, 0, 0);
    for (end, any) in wild.iter().copied().chain(std::iter::once(true)).enumerate() {
        if any {
            if end - start > size {
                (at, size) = (start, end - start);
            }
            start = end + 1;
        }
    }
    let fits = |from: usize| {
        needle.iter().zip(&wild).zip(&bytes[from..from + needle.len()]).all(|((want, any), have)| {
            if *any { *have != b'\n' } else { want == have }
        })
    };
    if size == 0 {
        return (0..=bytes.len() - needle.len()).any(fits);
    }
    let Ok(anchor) = std::str::from_utf8(&needle[at..at + size]) else { return false };
    let mut from = 0;
    while let Some(found) = hay.get(from..).and_then(|rest| rest.find(anchor)) {
        let place = from + found;
        if place >= at && place - at + needle.len() <= bytes.len() && fits(place - at) {
            return true;
        }
        from = place + 1;
    }
    false
}

/// Todo caractere de regex menos o `.`, que vale por qualquer letra.
fn escape(piece: &[u8]) -> String {
    let mut out = String::with_capacity(piece.len() + 4);
    for byte in piece {
        if br"\+()[]{}*?|^$".contains(byte) {
            out.push('\\');
        }
        out.push(*byte as char);
    }
    out
}

/// O pedaço como a busca do jogo o lê: o `#` é um número (com casa decimal, se a linha tem).
fn to_regex(piece: &[u8], dec: bool) -> String {
    escape(piece).replace('#', if dec { r"[\d.]+" } else { r"\d+" })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Token {
    from: usize,
    to: usize,
    /// Só vale no começo da linha (`^`) ou no fim (`$`).
    start: bool,
    end: bool,
}

fn render(line: &[u8], token: Token, dec: bool) -> String {
    format!(
        "{}{}{}",
        if token.start { "^" } else { "" },
        to_regex(&line[token.from..token.to], dec),
        if token.end { "$" } else { "" }
    )
}

/// O menor pedaço de `line` que não aparece em `others`. Com `anchors`, vale também o pedaço que só é único no começo
/// ou no fim da linha (não serve para nomes, que dividem a linha com os afixos).
fn shortest_token(
    line: &[u8],
    others: &str,
    min: usize,
    anchors: bool,
    blocked: &[(usize, usize)],
    hits_name: &dyn Fn(&[u8]) -> bool,
) -> Option<Token> {
    let mut best: Option<Token> = None;
    let mut best_cost = usize::MAX;
    let mut len = min.min(line.len()).max(1);
    while len <= line.len() && len < best_cost {
        for from in 0..=line.len() - len {
            let to = from + len;
            let piece = &line[from..to];
            let letters = piece.windows(2).any(|pair| pair.iter().all(u8::is_ascii_lowercase));
            if !letters || piece.iter().filter(|byte| **byte == b'.').count() > 2 {
                continue;
            }
            if blocked.iter().any(|(a, b)| from < *b && to > *a) {
                continue;
            }
            let (head, tail) = (piece[0] == b' ', piece[len - 1] == b' ');
            let mut forms: Vec<Token> = Vec::new();
            if !head && !tail && !occurs(others, piece, false, false) {
                forms.push(Token { from, to, start: false, end: false });
            }
            if anchors && to == line.len() && !head && !occurs(others, piece, false, true) {
                forms.push(Token { from, to, start: false, end: true });
            }
            if anchors && from == 0 && !tail && !occurs(others, piece, true, false) {
                forms.push(Token { from, to, start: true, end: false });
            }
            if forms.is_empty() || hits_name(piece) {
                continue;
            }
            for form in forms {
                // O pedaço ancorado paga um a mais: do mesmo tamanho, ganha o que vale em qualquer lugar.
                let cost = render(line, form, false).len() + usize::from(form.start || form.end);
                if cost < best_cost {
                    (best, best_cost) = (Some(form), cost);
                }
            }
            // Nenhum pedaço deste tamanho ou maior custa menos que o próprio tamanho: o primeiro que chega lá ganha.
            if best_cost <= len {
                return best;
            }
        }
        len += 1;
    }
    best.or_else(|| anchors.then_some(Token { from: 0, to: line.len(), start: true, end: true }))
}

/// Os adjetivos em português seguem o gênero da base ("Fortificado", "Tábua Fortificada").
fn genders(phrase: &str) -> Vec<String> {
    let letters: Vec<char> = phrase.chars().collect();
    let mut other = letters.clone();
    let mut run = 0;
    for (i, letter) in letters.iter().enumerate() {
        run = if letter.is_alphabetic() { run + 1 } else { 0 };
        let last = letters.get(i + 1).is_none_or(|next| !next.is_alphanumeric() && *next != '_');
        if *letter == 'o' && run >= 4 && last {
            other[i] = 'a';
        }
    }
    vec![phrase.to_owned(), other.into_iter().collect()]
}

/// O nome de um item tem linha própria: o da rara ("Voidtouched Invocation") e o da magica, com a base entre os afixos.
/// Um pedaço acerta um nome quando cabe numa parte dele ou atravessa o espaço entre duas.
struct NameGuard {
    phrases: String,
    parts: Vec<Vec<u8>>,
    tails: HashSet<Vec<u8>>,
    heads: HashSet<Vec<u8>>,
}

impl NameGuard {
    fn new(data: &Tablets, names: GameNames, with_bases: bool) -> Self {
        let low = |list: &[String]| -> Vec<String> {
            list.iter().map(|word| word.to_lowercase()).filter(|word| !word.trim().is_empty()).collect()
        };
        let words = data.words.names.of(names);
        let (first, second) = (low(&words.first), low(&words.second));
        let mut parts: Vec<String> = Vec::new();
        for affix in low(data.words.affixes.of(names)) {
            let affix = clean(&affix);
            parts.extend(if names == GameNames::Pt { genders(&affix) } else { vec![affix] });
        }
        parts.extend(quality_words(names).map(str::to_owned));
        if with_bases {
            parts.extend(data.bases.iter().map(|base| clean(base.name(names))));
        }
        let mut seen = HashSet::new();
        parts.retain(|part| seen.insert(part.clone()));
        // Em português a segunda palavra vem antes, e o espaço pode vir junto da palavra.
        let mut rare: Vec<String> = Vec::new();
        for a in &first {
            for b in &second {
                if names == GameNames::Pt {
                    rare.extend([format!("{b}{a}"), format!("{b} {a}"), format!("{a} {b}")]);
                } else {
                    rare.push(format!("{a} {b}"));
                }
            }
        }
        let all: Vec<Vec<u8>> = parts
            .iter()
            .chain(&rare)
            .chain(&first)
            .chain(&second)
            .map(|phrase| dotted(&clean(phrase), names))
            .collect();
        let parts: Vec<Vec<u8>> = parts.iter().map(|part| dotted(part, names)).collect();
        let tails = parts.iter().flat_map(|word| (0..word.len()).map(|from| word[from..].to_vec())).collect();
        let heads = parts.iter().flat_map(|word| (1..=word.len()).map(|to| word[..to].to_vec())).collect();
        Self { phrases: wrap(&all), parts, tails, heads }
    }

    fn hits(&self, piece: &[u8]) -> bool {
        if piece.iter().any(|byte| !(byte.is_ascii_lowercase() || b".' -".contains(byte))) {
            return false;
        }
        if occurs(&self.phrases, piece, false, false) {
            return true;
        }
        let same = |word: &[u8], bit: &[u8]| word.iter().zip(bit).all(|(have, want)| *want == b'.' || have == want);
        let ends = |bit: &[u8]| {
            if bit.contains(&b'.') {
                self.parts.iter().any(|word| word.len() >= bit.len() && same(&word[word.len() - bit.len()..], bit))
            } else {
                self.tails.contains(bit)
            }
        };
        let starts = |bit: &[u8]| {
            if bit.contains(&b'.') {
                self.parts.iter().any(|word| word.len() >= bit.len() && same(&word[..bit.len()], bit))
            } else {
                self.heads.contains(bit)
            }
        };
        (1..piece.len())
            .filter(|i| piece[*i] == b' ')
            .any(|i| i + 1 < piece.len() && ends(&piece[..i]) && starts(&piece[i + 1..]))
    }
}

/// Os pedaços de uma linha que o jogo pode escrever de outro jeito ("(s)", e em português "m" ou "metros" depois do
/// número): o trecho fica fora deles.
fn unsure(raw: &str, names: GameNames) -> Vec<(usize, usize)> {
    let letters: Vec<char> = raw.chars().collect();
    let is = |at: usize, text: &str| letters[at..].iter().copied().take(text.chars().count()).eq(text.chars());
    let mut out = Vec::new();
    for at in 0..letters.len() {
        if is(at, "(s)") {
            out.push((at, at + 3));
        }
        if names == GameNames::Pt && at >= 2 && is(at - 2, "# ") {
            for unit in ["metros", "m"] {
                let end = at + unit.len();
                if is(at, unit) && letters.get(end) == Some(&' ') {
                    out.push((at, end));
                    break;
                }
            }
        }
    }
    out
}

struct Hit {
    line: Vec<u8>,
    token: Token,
}

/// Os trechos de um idioma: um por forma de cada linha, o termo pronto de cada linha e um por tipo de tábua.
struct Tokens {
    /// Pelo texto da forma.
    hits: HashMap<String, Hit>,
    /// Pela chave da linha: o termo sem mínimo, com uma alternativa por forma.
    plain: HashMap<String, String>,
    bases: HashMap<String, String>,
}

impl Tokens {
    fn build(data: &Tablets, names: GameNames) -> Self {
        let forms: Vec<Vec<String>> = data.lines.iter().map(|line| line.forms(names)).collect();
        let extra: Vec<String> = data
            .words
            .extra
            .of(names)
            .iter()
            .cloned()
            .chain(common(names))
            .chain(price_notes(names))
            .map(|line| clean(&line))
            .collect();
        let base_names: Vec<String> = data.bases.iter().map(|base| clean(base.name(names))).collect();
        let dot = |line: &String| dotted(line, names);
        let all_dotted: Vec<(&String, Vec<u8>)> = forms.iter().flatten().map(|form| (form, dot(form))).collect();
        let extra_dotted: Vec<(&String, Vec<u8>)> = extra.iter().map(|line| (line, dot(line))).collect();
        let names_dotted: Vec<Vec<u8>> = base_names.iter().map(dot).collect();

        let guard = NameGuard::new(data, names, true);
        let mut hits = HashMap::new();
        for own in &forms {
            // As outras linhas: tudo menos as formas desta.
            let others = wrap(
                all_dotted
                    .iter()
                    .chain(&extra_dotted)
                    .filter(|(text, _)| !own.contains(text))
                    .map(|(_, line)| line)
                    .chain(&names_dotted),
            );
            for raw in own {
                if hits.contains_key(raw) {
                    continue;
                }
                let line = dotted(raw, names);
                let token = shortest_token(&line, &others, min_token_len(names), true, &unsure(raw, names), &|piece| {
                    guard.hits(piece)
                });
                if let Some(token) = token {
                    hits.insert(raw.clone(), Hit { line, token });
                }
            }
        }

        let base_guard = NameGuard::new(data, names, false);
        let mut bases = HashMap::new();
        for (i, base) in data.bases.iter().enumerate() {
            let name = &names_dotted[i];
            let others = wrap(
                names_dotted
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| *j != i)
                    .map(|(_, line)| line)
                    .chain(all_dotted.iter().map(|(_, line)| line))
                    .chain(extra_dotted.iter().map(|(_, line)| line)),
            );
            let token = shortest_token(name, &others, 4, false, &[], &|piece| base_guard.hits(piece));
            let term = token.map_or_else(|| to_regex(name, false), |token| render(name, token, false));
            bases.insert(base.en.clone(), term);
        }
        let plain = data.lines.iter().zip(&forms).map(|(line, own)| (line.key.clone(), plain_term(&hits, own, line.dec))).collect();
        Self { hits, plain, bases }
    }

    fn term(&self, line: &StatLine, min: i64, names: GameNames) -> String {
        // Com mínimo acima de 1 o singular fica de fora: ele sempre quer dizer um.
        if min > 1 {
            let plural = clean(line.text(names));
            return self.hits.get(&plural).map_or_else(String::new, |hit| with_min(hit, min, line.dec));
        }
        self.plain.get(&line.key).cloned().unwrap_or_default()
    }
}

/// O termo de uma linha sem mínimo: uma alternativa por forma, menos quando o trecho de uma já acerta a outra (é o
/// que costuma acontecer com o plural e o singular).
fn plain_term(hits: &HashMap<String, Hit>, forms: &[String], dec: bool) -> String {
    let mut terms: Vec<String> = Vec::new();
    for raw in forms {
        let sample = raw.replace('#', "7");
        if terms.iter().any(|term| regex::Regex::new(term).is_ok_and(|rx| rx.is_match(&sample))) {
            continue;
        }
        if let Some(hit) = hits.get(raw) {
            terms.push(render(&hit.line, hit.token, dec));
        }
    }
    terms.join("|")
}

/// Onde fica o valor: o único `#` da linha, ou o único `#%`.
fn value_slot(line: &[u8]) -> Option<usize> {
    let hashes: Vec<usize> = (0..line.len()).filter(|at| line[*at] == b'#').collect();
    if let [only] = hashes[..] {
        return Some(only);
    }
    let percents: Vec<usize> = hashes.into_iter().filter(|at| line.get(at + 1) == Some(&b'%')).collect();
    if let [only] = percents[..] { Some(only) } else { None }
}

/// O termo com o mínimo. Com casa decimal, os algarismos depois do ponto não podem contar como um número à parte.
fn with_min(hit: &Hit, min: i64, dec: bool) -> String {
    let Hit { line, token } = hit;
    let base = render(line, *token, dec);
    let Some(slot) = value_slot(line).filter(|_| min > 0) else { return base };
    let num = number_at_least(min);
    let whole = r"(^|[^.\d])";
    if slot >= token.from && slot < token.to {
        let before = to_regex(&line[token.from..slot], dec);
        let lead = if dec && before.is_empty() && !token.start { whole } else { "" };
        let fraction = if dec { r"(\.\d+)?" } else { "" };
        let after = to_regex(&line[slot + 1..token.to], dec);
        let (start, end) = (if token.start { "^" } else { "" }, if token.end { "$" } else { "" });
        return format!("{start}{before}{lead}{num}{fraction}{after}{end}");
    }
    if slot < token.from {
        return format!("{}{num}.*{base}", if dec { whole } else { "" });
    }
    if !dec {
        return format!("{base}.*{num}");
    }
    if slot == token.to { format!("{base}{num}") } else { format!(r"{base}.*[^.\d]{num}") }
}

/// Um número inteiro maior ou igual a `n`, com quantos algarismos tiver: 45 vira `(4[5-9]|[5-9]\d|\d{3,})`.
pub fn number_at_least(n: i64) -> String {
    let n = n.clamp(0, 99_999);
    if n == 0 {
        return r"\d+".to_owned();
    }
    let digits: Vec<u32> = n.to_string().chars().filter_map(|digit| digit.to_digit(10)).collect();
    let text = n.to_string();
    let len = digits.len();
    let any = |count: usize| match count {
        0 => String::new(),
        1 => r"\d".to_owned(),
        _ => format!(r"\d{{{count}}}"),
    };
    let range = |from: u32| if from == 9 { "9".to_owned() } else { format!("[{from}-9]") };
    let mut parts = vec![format!("{}{}", &text[..len - 1], range(digits[len - 1]))];
    for i in (0..len - 1).rev() {
        if digits[i] < 9 {
            parts.push(format!("{}{}{}", &text[..i], range(digits[i] + 1), any(len - 1 - i)));
        }
    }
    parts.push(format!(r"\d{{{},}}", len + 1));
    format!("({})", parts.join("|"))
}

// ───────────────────────── as escolhas ─────────────────────────

/// Quantos dos modificadores marcados em "Quero" o item precisa ter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    All,
    Any,
    /// Pelo menos dois. A busca do jogo não sabe contar: no baú vale como "qualquer um"; no site, o número conta.
    AtLeast2,
}

/// A raridade pedida: a mesma escolha da busca de pedras-guia.
pub use crate::price::SiteRarity as Rarity;

/// "Rarity: Rare" / "Raridade: Raro", o bastante para não acertar outra linha. A inicial é a mesma nos dois idiomas
/// (Normal, Magic/Mágico, Rare/Raro).
fn rarity_term(rarity: Rarity, names: GameNames) -> String {
    let lead = if names == GameNames::Pt { "ridade: " } else { "y: " };
    rarity.option().map_or_else(String::new, |option| format!("{lead}{}", &option[..1]))
}

/// O que o jogador escolheu numa busca de tábuas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    /// Os tipos, pelo nome em inglês. Vazio: qualquer tábua.
    pub bases: Vec<String>,
    pub rarity: Rarity,
    /// Os modificadores que o item precisa ter, na ordem em que foram marcados, com o mínimo de cada um (0: qualquer
    /// valor). A ordem decide o que sai primeiro quando a busca não cabe.
    pub want: Vec<(String, i64)>,
    /// Os que o item não pode ter. Nunca está também em `want`.
    pub avoid: Vec<String>,
    pub mode: Mode,
    /// Quantas utilizações ainda restam, no mínimo. Zero e um: qualquer.
    pub min_uses: i64,
}

/// O maior número de utilizações que a tela deixa pedir.
pub const MAX_USES: i64 = 20;

impl Selection {
    pub fn has_base(&self, en: &str) -> bool {
        self.bases.iter().any(|base| base == en)
    }

    pub fn wants(&self, key: &str) -> bool {
        self.want.iter().any(|(want, _)| want == key)
    }

    pub fn avoids(&self, key: &str) -> bool {
        self.avoid.iter().any(|avoid| avoid == key)
    }

    pub fn min_of(&self, key: &str) -> i64 {
        self.want.iter().find(|(want, _)| want == key).map_or(0, |(_, min)| *min)
    }

    /// Marca ou desmarca um tipo. O que não rola mais nos tipos escolhidos sai das listas: escondido, ainda mudaria
    /// a busca.
    pub fn toggle_base(&mut self, en: &str) {
        match self.bases.iter().position(|base| base == en) {
            Some(at) => drop(self.bases.remove(at)),
            None => self.bases.push(en.to_owned()),
        }
        let possible: HashSet<&str> = self.possible().into_iter().map(|(line, _)| line.key.as_str()).collect();
        self.want.retain(|(key, _)| possible.contains(key.as_str()));
        self.avoid.retain(|key| possible.contains(key.as_str()));
    }

    /// "Quero": marcar tira do "Evitar".
    pub fn toggle_want(&mut self, key: &str) {
        match self.want.iter().position(|(want, _)| want == key) {
            Some(at) => drop(self.want.remove(at)),
            None => {
                self.avoid.retain(|avoid| avoid != key);
                self.want.push((key.to_owned(), 0));
            }
        }
    }

    /// "Evitar": marcar tira do "Quero".
    pub fn toggle_avoid(&mut self, key: &str) {
        match self.avoid.iter().position(|avoid| avoid == key) {
            Some(at) => drop(self.avoid.remove(at)),
            None => {
                self.want.retain(|(want, _)| want != key);
                self.avoid.push(key.to_owned());
            }
        }
    }

    /// O mínimo de um modificador marcado em "Quero", dentro do que ele rola nos tipos escolhidos.
    pub fn set_min(&mut self, key: &str, min: i64) {
        let top = tablets().line(key).map_or(0, |line| self.min_cap(line));
        if let Some((_, now)) = self.want.iter_mut().find(|(want, _)| want == key) {
            *now = min.clamp(0, top);
        }
    }

    /// Até quanto dá para pedir de mínimo nesta linha, nos tipos escolhidos. Zero: aqui a linha não aceita mínimo
    /// (tem mais de um número, ou não passa de 1).
    pub fn min_cap(&self, line: &StatLine) -> i64 {
        let top = if line.has_min() { line.max_on(&self.subs()) } else { 0 };
        if top > 1 { top } else { 0 }
    }

    /// O mínimo que vale para a linha: o pedido, dentro do que ela rola nos tipos escolhidos agora. Trocar de tipo
    /// não deixa para trás um mínimo que a linha não alcança mais.
    pub fn min_for(&self, line: &StatLine) -> i64 {
        self.min_of(&line.key).min(self.min_cap(line))
    }

    /// O mínimo de utilizações, dentro do que a tela deixa pedir.
    pub fn set_min_uses(&mut self, uses: i64) {
        self.min_uses = uses.clamp(0, MAX_USES);
    }

    /// Um passo para cima ou para baixo no mínimo de utilizações. Toda tábua tem pelo menos uma: abaixo de duas, o
    /// filtro some.
    pub fn step_uses(&mut self, up: bool) {
        self.min_uses = match (up, self.min_uses) {
            (true, uses) => (uses.max(1) + 1).min(MAX_USES),
            (false, uses) if uses > 2 => uses - 1,
            (false, _) => 0,
        };
    }

    /// As chaves (`abyss`, `ritual`…) dos tipos escolhidos.
    fn subs(&self) -> Vec<&'static str> {
        tablets().bases.iter().filter(|base| self.has_base(&base.en)).map(|base| base.sub.as_str()).collect()
    }

    pub fn clear(&mut self) {
        *self = Self { mode: self.mode, ..Self::default() };
    }

    /// Há algo escolhido? A classe sozinha não vale uma busca.
    pub fn any(&self) -> bool {
        !self.bases.is_empty()
            || self.rarity != Rarity::Any
            || !self.want.is_empty()
            || !self.avoid.is_empty()
            || self.min_uses > 1
    }

    /// As linhas que rolam nos tipos escolhidos, com o maior valor de cada uma neles. Sem tipo, só as que rolam em
    /// qualquer tábua.
    pub fn possible(&self) -> Vec<(&'static StatLine, i64)> {
        let data = tablets();
        let subs = self.subs();
        data.lines
            .iter()
            .filter(|line| {
                if subs.is_empty() { data.everywhere(line) } else { line.subs.iter().any(|sub| subs.contains(&sub.as_str())) }
            })
            .map(|line| (line, line.max_on(&subs)))
            .collect()
    }

}

/// A busca pronta, e o que ficou de fora dela.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModSearch {
    pub text: String,
    /// Nem o obrigatório (tipo, raridade, utilizações) coube no campo do jogo.
    pub over: bool,
    /// As linhas pedidas ou evitadas que ficaram de fora: sem trecho, ou além do limite.
    pub cut: Vec<String>,
}

impl ModSearch {
    /// A busca que dá para colar no jogo: há uma, e ela cabe no campo.
    pub fn usable(&self) -> Option<&str> {
        (!self.text.is_empty() && !self.over).then_some(self.text.as_str())
    }
}

fn quote(terms: &[String]) -> String {
    terms.iter().filter(|term| !term.is_empty()).map(|term| format!("\"{term}\"")).collect::<Vec<_>>().join(" ")
}

/// A busca para colar no baú, no idioma em que o jogo está.
pub fn search(sel: &Selection, names: GameNames) -> ModSearch {
    if !sel.any() {
        return ModSearch::default();
    }
    let data = tablets();
    let mut required: Vec<String> = Vec::new();
    let bases: Vec<String> =
        data.bases.iter().filter(|base| sel.has_base(&base.en)).map(|base| data.base_term(&base.en, names)).collect();
    required.push(if bases.is_empty() { tablet_class(names).to_owned() } else { bases.join("|") });
    required.push(rarity_term(sel.rarity, names));
    // Toda tábua tem pelo menos uma utilização, e uma só é singular no jogo ("1 use remaining", "Resta 1 utilização").
    if sel.min_uses > 1 {
        let num = number_at_least(sel.min_uses);
        required.push(if names == GameNames::Pt { format!("restam {num} util") } else { format!("{num} uses rem") });
    }

    let possible = sel.possible();
    let line_of = |key: &str| possible.iter().find(|(line, _)| line.key == key).map(|(line, _)| *line);
    let mut cut: Vec<String> = Vec::new();
    let mut term_of = |line: &StatLine, min: i64| {
        let term = data.term(&line.key, min, names);
        if term.is_empty() {
            cut.push(line.key.clone());
        }
        term
    };
    let want: Vec<(String, String)> = sel
        .want
        .iter()
        .filter_map(|(key, _)| line_of(key))
        .map(|line| (line.key.clone(), term_of(line, sel.min_for(line))))
        .filter(|(_, term)| !term.is_empty())
        .collect();
    let avoid: Vec<(String, String)> = sel
        .avoid
        .iter()
        .filter(|key| !sel.wants(key))
        .filter_map(|key| line_of(key))
        .map(|line| (line.key.clone(), term_of(line, 0)))
        .filter(|(_, term)| !term.is_empty())
        .collect();

    let compose = |want: &[&(String, String)], avoid: &[&(String, String)]| {
        let mut terms = required.clone();
        if sel.mode == Mode::All {
            terms.extend(want.iter().map(|(_, term)| term.clone()));
        } else {
            terms.push(want.iter().map(|(_, term)| term.as_str()).collect::<Vec<_>>().join("|"));
        }
        terms.extend(avoid.iter().map(|(_, term)| format!("!{term}")));
        quote(&terms)
    };
    if search_len(&quote(&required)) > SEARCH_LIMIT {
        cut.extend(want.iter().chain(&avoid).map(|(key, _)| key.clone()));
        return ModSearch { text: quote(&required), over: true, cut };
    }
    // Além do limite: o obrigatório fica, depois os pedidos na ordem em que foram marcados, depois os evitados.
    let mut kept: Vec<&(String, String)> = Vec::new();
    for each in &want {
        kept.push(each);
        if search_len(&compose(&kept, &[])) > SEARCH_LIMIT {
            kept.pop();
            cut.push(each.0.clone());
        }
    }
    let mut kept_avoid: Vec<&(String, String)> = Vec::new();
    for each in &avoid {
        kept_avoid.push(each);
        if search_len(&compose(&kept, &kept_avoid)) > SEARCH_LIMIT {
            kept_avoid.pop();
            cut.push(each.0.clone());
        }
    }
    ModSearch { text: compose(&kept, &kept_avoid), over: false, cut }
}

// ───────────────────────── o site de trade ─────────────────────────

/// A mesma busca, no site de trade.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabletTrade {
    /// Corpo do `POST /api/trade2/search/poe2/<liga>`. `Null` quando não há o que buscar.
    pub query: Value,
    /// As linhas pedidas ou evitadas que o site não tem como filtrar nos tipos escolhidos.
    pub skipped: Vec<String>,
}

impl TabletTrade {
    pub fn is_empty(&self) -> bool {
        self.query.is_null()
    }
}

/// Os filtros de uma linha para os tipos escolhidos: o que tem `types` só vale para eles; o que não tem, para o tipo
/// que nenhum outro cobre. Sem tipo escolhido, todos.
fn stats_for<'s>(stats: &'s [TradeStat], types: &[&str]) -> Vec<&'s TradeStat> {
    if types.is_empty() {
        return stats.iter().collect();
    }
    let covered = |name: &str| stats.iter().any(|stat| stat.types.iter().any(|each| each == name));
    let rest = types.iter().any(|name| !covered(name));
    stats
        .iter()
        .filter(|stat| if stat.types.is_empty() { rest } else { stat.types.iter().any(|each| types.contains(&each.as_str())) })
        .collect()
}

fn stat_filter(stat: &TradeStat, min: i64) -> Value {
    match (min > 0, stat.neg) {
        (false, _) => json!({ "id": stat.id }),
        (true, true) => json!({ "id": stat.id, "value": { "max": -min } }),
        (true, false) => json!({ "id": stat.id, "value": { "min": min } }),
    }
}

fn unique(filters: Vec<Value>) -> Vec<Value> {
    let mut seen = HashSet::new();
    filters.into_iter().filter(|filter| seen.insert(filter["id"].as_str().unwrap_or_default().to_owned())).collect()
}

/// A busca das mesmas escolhas no site de trade. O tipo de anúncio é o dos ajustes da checagem de preço.
pub fn trade(sel: &Selection, listing: Listing) -> TabletTrade {
    if !sel.any() {
        return TabletTrade::default();
    }
    let data = tablets();
    let bases: Vec<&Base> = data.bases.iter().filter(|base| sel.has_base(&base.en)).collect();
    let types: Vec<&str> = bases.iter().map(|base| base.en.as_str()).collect();
    let possible = sel.possible();
    let line_of = |key: &str| possible.iter().find(|(line, _)| line.key == key).map(|(line, _)| *line);
    let mut skipped: Vec<String> = Vec::new();
    let mut resolve = |key: &str| {
        let stats = stats_for(data.trade_stats(key), &types);
        if stats.is_empty() {
            skipped.push(key.to_owned());
        }
        stats
    };

    let mut groups: Vec<Value> = Vec::new();
    // Um tipo vai no tipo da busca; vários, como "um destes implícitos" (um por tipo).
    if bases.len() > 1 {
        let implicits: Vec<Value> = bases.iter().map(|base| json!({ "id": base.implicit })).collect();
        groups.push(json!({ "type": "count", "value": { "min": 1 }, "filters": implicits }));
    }
    if sel.min_uses > 1 {
        let uses = json!({ "id": USES_STAT, "value": { "min": sel.min_uses } });
        groups.push(json!({ "type": "and", "filters": [uses] }));
    }

    let want: Vec<(Vec<&TradeStat>, i64)> = sel
        .want
        .iter()
        .filter_map(|(key, _)| line_of(key))
        .map(|line| (resolve(&line.key), sel.min_for(line)))
        .filter(|(stats, _)| !stats.is_empty())
        .collect();
    let filters_of = |(stats, min): &(Vec<&TradeStat>, i64)| -> Vec<Value> {
        stats.iter().map(|stat| stat_filter(stat, *min)).collect()
    };
    if !want.is_empty() {
        if sel.mode == Mode::All {
            // Uma linha com vários filtros pede o seu próprio "um destes".
            let single: Vec<Value> = want.iter().filter(|(stats, _)| stats.len() == 1).flat_map(filters_of).collect();
            if !single.is_empty() {
                groups.push(json!({ "type": "and", "filters": unique(single) }));
            }
            for each in want.iter().filter(|(stats, _)| stats.len() > 1) {
                groups.push(json!({ "type": "count", "value": { "min": 1 }, "filters": filters_of(each) }));
            }
        } else {
            // O item mostra cada modificador uma vez, num dos filtros dele: contar os filtros conta os modificadores.
            // Duas linhas no mesmo filtro contam uma vez, então "pelo menos N" não pede mais do que as distintas.
            let mut seen: HashSet<&str> = HashSet::new();
            let distinct = want
                .iter()
                .filter(|(stats, _)| {
                    let new = stats.iter().any(|stat| !seen.contains(stat.id.as_str()));
                    seen.extend(stats.iter().map(|stat| stat.id.as_str()));
                    new
                })
                .count();
            let min = if sel.mode == Mode::AtLeast2 { distinct.clamp(1, 2) } else { 1 };
            let filters = unique(want.iter().flat_map(filters_of).collect());
            groups.push(json!({ "type": "count", "value": { "min": min }, "filters": filters }));
        }
    }
    // Um filtro que também é pedido faria a busca não achar nada.
    let wanted: HashSet<&str> = want.iter().flat_map(|(stats, _)| stats.iter().map(|stat| stat.id.as_str())).collect();
    let avoid: Vec<Value> = sel
        .avoid
        .iter()
        .filter(|key| !sel.wants(key))
        .filter_map(|key| line_of(key))
        .flat_map(|line| resolve(&line.key))
        .filter(|stat| !wanted.contains(stat.id.as_str()))
        .map(|stat| json!({ "id": stat.id }))
        .collect();
    if !avoid.is_empty() {
        groups.push(json!({ "type": "not", "filters": unique(avoid) }));
    }

    let mut kind = Map::new();
    kind.insert("category".into(), json!({ "option": CATEGORY }));
    if let Some(option) = sel.rarity.option() {
        kind.insert("rarity".into(), json!({ "option": option }));
    }
    let mut query = Map::new();
    query.insert("status".into(), json!({ "option": listing.option() }));
    if let [only] = bases[..] {
        query.insert("type".into(), json!(only.en));
    }
    query.insert("filters".into(), json!({ "type_filters": { "disabled": false, "filters": kind } }));
    if !groups.is_empty() {
        query.insert("stats".into(), Value::Array(groups));
    }
    TabletTrade { query: json!({ "query": query, "sort": { "price": "asc" } }), skipped }
}

#[cfg(test)]
mod testes {
    use super::*;

    const IDIOMAS: [GameNames; 2] = [GameNames::En, GameNames::Pt];

    /// O termo como a busca do jogo o lê. Compilado uma vez por termo: os testes o passam por milhares de linhas.
    fn busca(termo: &str) -> regex::Regex {
        regex::Regex::new(termo).unwrap_or_else(|erro| panic!("{termo:?} não é uma busca válida: {erro}"))
    }

    /// A linha como o jogo a mostra, com um número no lugar do `#`.
    fn com_numero(forma: &str, dec: bool) -> String {
        forma.replace('#', if dec { "7.5" } else { "7" })
    }

    #[test]
    fn os_dados_embutidos_abrem() {
        let dados = tablets();
        assert_eq!(dados.bases.len(), 8);
        assert_eq!(dados.lines.len(), 82, "dois textos rolam em mais de um modificador");
        assert_eq!(dados.lines.iter().filter(|line| dados.everywhere(line)).count(), 24);
        for line in &dados.lines {
            assert!(matches!(line.gen, 1 | 2), "{}", line.key);
            assert!(!line.subs.is_empty() && !line.pt.is_empty(), "{}", line.key);
            assert!(!dados.trade_stats(&line.key).is_empty(), "sem filtro no site: {}", line.key);
        }
        for base in &dados.bases {
            assert!(base.implicit.starts_with("implicit.stat_"), "{}", base.en);
            assert!(dados.lines.iter().any(|line| line.subs.contains(&base.sub)), "{}", base.en);
        }
    }

    /// O botão do tipo só encurta o nome oficial, e nenhum fica igual a outro.
    #[test]
    fn o_nome_curto_do_tipo_usa_palavras_do_nome() {
        for names in IDIOMAS {
            let curtos: Vec<&str> = tablets().bases.iter().map(|base| base.short(names)).collect();
            for (base, curto) in tablets().bases.iter().zip(&curtos) {
                assert!(base.name(names).ends_with(curto) || base.name(names).starts_with(curto), "{curto}");
                assert!(!curto.is_empty() && !curto.contains("Tablet") && !curto.contains("Tábua"), "{curto}");
            }
            let distintos: HashSet<&&str> = curtos.iter().collect();
            assert_eq!(distintos.len(), curtos.len(), "{curtos:?}");
        }
        assert_eq!(tablets().base("Abyss Tablet").map(|base| base.short(GameNames::Pt)), Some("Abismo"));
        assert_eq!(tablets().base("Irradiated Tablet").map(|base| base.short(GameNames::Pt)), Some("Irradiada"));
    }

    /// Todo modificador tem trecho nos dois idiomas; o trecho acerta todas as formas dele e nenhuma de outro.
    #[test]
    fn o_trecho_de_cada_modificador_e_so_dele() {
        let dados = tablets();
        for names in IDIOMAS {
            // Cada forma como aparece no item, com um número no lugar do `#`: uma lista por linha.
            let formas: Vec<Vec<String>> = dados
                .lines
                .iter()
                .map(|line| line.forms(names).iter().map(|forma| com_numero(forma, line.dec)).collect())
                .collect();
            for (line, proprias) in dados.lines.iter().zip(&formas) {
                let termo = dados.term(&line.key, 0, names);
                assert!(!termo.is_empty(), "{names:?}: sem trecho para {}", line.key);
                let rx = busca(&termo);
                for forma in proprias {
                    assert!(rx.is_match(forma), "{names:?}: {termo:?} não acerta {forma:?}");
                }
                for (outra, alheias) in dados.lines.iter().zip(&formas).filter(|(outra, _)| outra.key != line.key) {
                    for texto in alheias {
                        assert!(!rx.is_match(texto), "{names:?}: {termo:?} ({}) acerta {texto:?} ({})", line.key, outra.key);
                    }
                }
            }
        }
    }

    /// Nem o trecho de um modificador nem o de um tipo acertam o que toda tábua tem, uma nota de preço ou um nome.
    #[test]
    fn os_trechos_nao_acertam_linha_comum_nota_de_preco_nem_nome() {
        let dados = tablets();
        for names in IDIOMAS {
            let palavras = dados.words.names.of(names);
            let mut alheias: Vec<String> = dados.words.extra.of(names).iter().map(|linha| clean(linha)).collect();
            alheias.extend(common(names).iter().map(|linha| clean(linha)));
            alheias.extend(price_notes(names).iter().map(|linha| clean(linha)));
            // O nome da tábua rara e o da magica, com os afixos em volta da base.
            let mut nomes: Vec<String> = Vec::new();
            for primeira in &palavras.first {
                for segunda in &palavras.second {
                    nomes.push(clean(&if names == GameNames::Pt {
                        format!("{segunda}{primeira}")
                    } else {
                        format!("{primeira} {segunda}")
                    }));
                }
            }
            for base in &dados.bases {
                let nome = clean(base.name(names));
                for afixo in dados.words.affixes.of(names).iter().map(|afixo| clean(afixo)) {
                    nomes.extend([format!("{afixo} {nome}"), format!("{nome} {afixo}")]);
                }
            }
            // As listas saem prontas daqui: montá-las dentro do laço de cada modificador era o que pesava no teste.
            let alheias: Vec<String> = alheias.iter().map(|linha| com_numero(linha, false)).collect();
            let nomes: Vec<String> = nomes.iter().map(|linha| com_numero(linha, false)).collect();
            for line in &dados.lines {
                let termo = dados.term(&line.key, 0, names);
                let rx = busca(&termo);
                for texto in alheias.iter().chain(&nomes) {
                    assert!(!rx.is_match(texto), "{names:?}: {termo:?} ({}) acerta {texto:?}", line.key);
                }
            }
            // O trecho do tipo acerta o nome dele, e só o dele.
            let formas: Vec<String> =
                dados.lines.iter().flat_map(|line| line.forms(names)).map(|forma| com_numero(&forma, false)).collect();
            for base in &dados.bases {
                let termo = dados.base_term(&base.en, names);
                assert!(termo.chars().count() >= 4, "{names:?}: {termo:?}");
                let rx = busca(&termo);
                for outra in &dados.bases {
                    let nome = clean(outra.name(names));
                    assert_eq!(rx.is_match(&nome), outra.en == base.en, "{names:?}: {termo:?} em {nome:?}");
                }
                for linha in alheias.iter().chain(&formas) {
                    assert!(!rx.is_match(linha), "{names:?}: {termo:?} acerta {linha:?}");
                }
            }
        }
    }

    #[test]
    fn o_numero_minimo_aceita_dali_para_cima() {
        assert_eq!(number_at_least(45), r"(4[5-9]|[5-9]\d|\d{3,})");
        assert_eq!(number_at_least(0), r"\d+");
        for minimo in [1, 2, 9, 10, 19, 45, 99, 100, 250] {
            let rx = regex::Regex::new(&format!("^{}$", number_at_least(minimo))).expect("número");
            for valor in 0..1200 {
                assert_eq!(rx.is_match(&valor.to_string()), valor >= minimo, "{minimo} em {valor}");
            }
        }
    }

    /// O mínimo vale no número da própria linha, antes ou depois do trecho, e o singular fica de fora acima de um.
    #[test]
    fn o_minimo_olha_o_numero_da_linha() {
        let dados = tablets();
        for names in IDIOMAS {
            for line in dados.lines.iter().filter(|line| line.has_min()) {
                let texto = clean(line.text(names));
                let minimo = line.max.clamp(2, 12);
                let termo = dados.term(&line.key, minimo, names);
                assert!(!termo.is_empty(), "{names:?}: {}", line.key);
                let rx = busca(&termo);
                for (valor, espera) in [(minimo, true), (minimo + 1, true), (minimo - 1, false), (minimo * 10, true)] {
                    let linha = texto.replace('#', &valor.to_string());
                    assert_eq!(rx.is_match(&linha), espera, "{names:?}: {termo:?} em {linha:?}");
                }
                // O singular vem sem número ("an additional Shrine") ou com o 1 escrito ("1 altar adicional").
                for singular in line.forms(names).iter().skip(1) {
                    let linha = singular.replace('#', "1");
                    assert!(!rx.is_match(&linha), "{names:?}: {termo:?} acerta o singular {linha:?}");
                }
            }
        }
    }

    /// O maior valor segue o tipo: os altares adicionais rolam até 2 só na Overseer Tablet.
    #[test]
    fn o_maximo_segue_o_tipo_escolhido() {
        let altares = "Map contains # additional Shrines";
        let maximo = |bases: &[&str]| {
            let sel = Selection { bases: bases.iter().map(|base| (*base).to_owned()).collect(), ..Selection::default() };
            sel.possible().into_iter().find(|(line, _)| line.key == altares).map(|(_, max)| max)
        };
        assert_eq!(maximo(&[]), Some(2));
        assert_eq!(maximo(&["Overseer Tablet"]), Some(2));
        assert_eq!(maximo(&["Ritual Tablet"]), Some(1));
        assert_eq!(maximo(&["Ritual Tablet", "Overseer Tablet"]), Some(2));
        // Onde só rola um, o mínimo pedido não muda a busca.
        let mut sel = Selection { bases: vec!["Ritual Tablet".to_owned()], ..Selection::default() };
        sel.toggle_want(altares);
        let sem = search(&sel, GameNames::En).text;
        sel.set_min(altares, 2);
        assert_eq!(search(&sel, GameNames::En).text, sem);
    }

    /// O mínimo pedido antes de escolher o tipo não sobra quando o tipo escolhido depois não chega lá: a busca do baú
    /// e a do site pediriam um valor que a tábua não rola. Tirar o tipo devolve o mínimo que o jogador digitou.
    #[test]
    fn trocar_o_tipo_nao_deixa_um_minimo_que_a_linha_nao_alcanca() {
        let altares = "Map contains # additional Shrines";
        let linha = tablets().line(altares).expect("a linha existe");
        let mut sel = Selection::default();
        sel.toggle_want(altares);
        sel.set_min(altares, 2);
        assert_eq!((sel.min_cap(linha), sel.min_for(linha)), (2, 2));
        let com_dois = search(&sel, GameNames::En).text;

        sel.toggle_base("Ritual Tablet");
        assert!(sel.wants(altares), "a Ritual Tablet também tem a linha");
        assert_eq!((sel.min_cap(linha), sel.min_for(linha)), (0, 0), "na Ritual Tablet só rola um");
        let mut sem_minimo = Selection { bases: vec!["Ritual Tablet".to_owned()], ..Selection::default() };
        sem_minimo.toggle_want(altares);
        assert_eq!(search(&sel, GameNames::En).text, search(&sem_minimo, GameNames::En).text);
        let no_site = trade(&sel, Listing::default()).query;
        assert!(!no_site.is_null() && !no_site.to_string().contains("\"min\":2"), "{no_site}");

        sel.toggle_base("Ritual Tablet");
        assert_eq!(sel.min_for(linha), 2, "sem o tipo, vale de novo o que foi digitado");
        assert_eq!(search(&sel, GameNames::En).text, com_dois);
    }

    /// As utilizações andam de um em um, de 2 até o limite da tela; abaixo de 2 o filtro some (toda tábua tem uma).
    #[test]
    fn as_utilizacoes_andam_de_um_em_um() {
        let mut sel = Selection::default();
        sel.step_uses(true);
        assert_eq!(sel.min_uses, 2, "o primeiro passo já pede duas");
        sel.step_uses(true);
        assert_eq!(sel.min_uses, 3);
        sel.step_uses(false);
        sel.step_uses(false);
        assert_eq!(sel.min_uses, 0, "abaixo de duas, sem filtro");
        sel.step_uses(false);
        assert_eq!(sel.min_uses, 0);
        sel.set_min_uses(999);
        assert_eq!(sel.min_uses, MAX_USES);
        sel.step_uses(true);
        assert_eq!(sel.min_uses, MAX_USES);
        sel.set_min_uses(-3);
        assert_eq!(sel.min_uses, 0);
    }

    /// Além dos 250 do campo do jogo, o tipo fica, depois os pedidos na ordem em que foram marcados, e o resto é dito.
    #[test]
    fn o_que_nao_cabe_sai_pelo_fim_e_e_contado() {
        let mut sel = Selection { bases: vec!["Ritual Tablet".to_owned()], mode: Mode::All, ..Selection::default() };
        let todas: Vec<String> = sel.possible().into_iter().map(|(line, _)| line.key.clone()).collect();
        for key in &todas {
            sel.toggle_want(key);
            sel.set_min(key, 2);
        }
        for names in IDIOMAS {
            let busca = search(&sel, names);
            assert!(!busca.over && !busca.cut.is_empty(), "{names:?}");
            assert!(search_len(&busca.text) <= SEARCH_LIMIT, "{names:?}: {}", search_len(&busca.text));
            assert!(busca.text.contains(&dados_term(&todas[0], sel.min_of(&todas[0]), names)), "{names:?}: o primeiro pedido fica");
            assert!(!busca.cut.contains(&todas[0]) && busca.cut.contains(todas.last().expect("há linhas")), "{names:?}");
        }
        // Sem nada escolhido não há busca: a classe sozinha não vale uma.
        assert_eq!(search(&Selection::default(), GameNames::En), ModSearch::default());
        // "Qualquer um" junta os pedidos num termo só.
        let mut sel = Selection { mode: Mode::Any, ..Selection::default() };
        sel.toggle_want("#% increased Pack Size in Map");
        sel.toggle_want("#% increased Gold found in Map");
        let busca = search(&sel, GameNames::En).text;
        assert_eq!(busca.matches('"').count(), 4, "{busca}");
        assert!(busca.starts_with("\"s: tab\" \"") && busca.contains('|'), "{busca}");
    }

    fn dados_term(key: &str, min: i64, names: GameNames) -> String {
        let line = tablets().line(key).expect("a linha existe");
        tablets().term(key, if line.has_min() { min } else { 0 }, names)
    }
}
