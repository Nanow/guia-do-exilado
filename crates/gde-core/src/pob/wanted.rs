//! O que o item da busca de upgrades precisa ter: os modificadores que o jogador exige, mesmo quando não contam no DPS
//! nem no EHP (velocidade de movimento, raridade, espírito...).
//!
//! - **A lista de cada slot** ([`catalog`]) sai dos dados do Craft (PoE2DB): os modificadores que rolam com moeda na classe
//!   do item, com os tiers de verdade. O mínimo anda de tier em tier ([`SlotMod::step`]).
//! - **A chave** ([`SlotMod::key`]) é o texto em inglês normalizado, o mesmo da checagem de preço
//!   ([`crate::price::normalize_stat`]): é ela que fica no `config.json`, e é por ela que o valor do item de hoje e o do
//!   anúncio são lidos ([`value_in`]).
//! - **No site** ([`on_site`]), o modificador vira o filtro dele, pela lista que o site manda. Onde o site tem um total
//!   pronto (velocidade de movimento, resistências, atributos), vai o total, que soma o implícito e a runa; nos outros, o
//!   explícito, que também acha o fraturado e o profanado (medido no site em 14/12/2026).

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, Mutex, PoisonError};

use regex::Regex;
use serde::Deserialize;

use crate::config::GameNames;
use crate::craft;
use crate::price::{class_of_category, normalize_stat, preferred_qualifiers, PriceData};

use super::trade::TradeListing;
use super::upgrade::Required;
use super::Equipped;

/// Quantos modificadores dá para exigir num slot. Medido no site em 14/12/2026, sem login: com os 12 do PoB2, a
/// categoria, a raridade, os três atributos e o preço, passam 10 exigidos no "todos"; no "pelo menos", passam 6, e com
/// mais que isso a busca só passa depois do corte automático ([`super::upgrade::shrink`]), que deixa 6 do PoB2.
pub const MAX_WANTED: usize = 10;

/// Quantos modificadores dá para proibir num slot: os mesmos 5 do PoB2. Medido no site em 14/12/2026, sem login: com 10
/// exigidos no "todos" e os outros filtros, passam 5 (depois do corte automático); com 10, não passam mais.
pub const MAX_BLOCKED: usize = 5;

/// Os grupos da lista, na ordem da tela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// O que ajuda a jogar e quase nunca conta no DPS ou no EHP.
    Comfort,
    /// O que o PoB2 já conta no EHP.
    Defence,
    /// Mana e atributos.
    Attributes,
    /// Dano e habilidades: o PoB2 já escolhe os melhores.
    Damage,
}

impl Group {
    pub const ALL: [Self; 4] = [Self::Comfort, Self::Defence, Self::Attributes, Self::Damage];

    /// A chave do nome no dicionário; a explicação é a mesma com `.d`.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Comfort => "pob.want.group.comfort",
            Self::Defence => "pob.want.group.defence",
            Self::Attributes => "pob.want.group.attributes",
            Self::Damage => "pob.want.group.damage",
        }
    }
}

/// Um modificador que o item do slot pode ter.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotMod {
    /// O texto em inglês com `#` no lugar do número, normalizado (`#% increased movement speed`).
    pub key: String,
    en: String,
    pt: String,
    pub group: Group,
    /// O valor é uma porcentagem.
    pub percent: bool,
    /// O menor valor de cada tier, do menor para o maior.
    pub steps: Vec<f64>,
    /// O maior valor que existe.
    pub top: f64,
}

impl SlotMod {
    /// O nome curto, no idioma do jogo: o texto oficial do PoE2DB sem o número.
    pub fn name(&self, game: GameNames) -> &str {
        if game == GameNames::Pt {
            &self.pt
        } else {
            &self.en
        }
    }

    /// O mínimo que entra quando o jogador escolhe o modificador: o tier do que o item de hoje já tem ou, sem ele, o do
    /// meio.
    pub fn first(&self, worn: Option<f64>) -> f64 {
        let lowest = self.steps.first().copied().unwrap_or_default();
        match worn {
            Some(worn) => self.steps.iter().rev().copied().find(|step| *step <= worn).unwrap_or(lowest),
            None => self.steps.get(self.steps.len().saturating_sub(1) / 2).copied().unwrap_or(lowest),
        }
    }

    /// O mínimo do tier seguinte (`up`) ou do anterior; `None` na ponta.
    pub fn step(&self, min: f64, up: bool) -> Option<f64> {
        if up {
            self.steps.iter().copied().find(|step| *step > min + 1e-9)
        } else {
            self.steps.iter().rev().copied().find(|step| *step < min - 1e-9)
        }
    }

    /// Quanto falta para o mínimo chegar ao último tier, de 0 (já é ele) para cima: quem está mais perto do topo é o que
    /// mais aperta a busca.
    pub fn tiers_above(&self, min: f64) -> usize {
        self.steps.iter().filter(|step| **step > min + 1e-9).count()
    }
}

/// Um modificador exigido: qual e o mínimo.
#[derive(Debug, Clone, PartialEq)]
pub struct Want {
    pub spec: &'static SlotMod,
    pub min: f64,
}

// ─────────────────────────── a lista do slot ───────────────────────────

/// Os modificadores que o item deste slot pode ter, do grupo [`Group::Comfort`] ao [`Group::Damage`]. Nas armas, `item` diz
/// o tipo: a base, o nome do item mágico (com a base dentro) ou a classe (`Wands`). Vazia quando o slot está vazio ou o
/// Guia não tem os dados do tipo.
///
/// Cada lista é montada uma vez e fica: são poucas (uma por slot e por tipo de arma usado).
pub fn catalog(slot: &str, item: Option<&str>) -> &'static [SlotMod] {
    static READY: LazyLock<Mutex<HashMap<String, &'static [SlotMod]>>> = LazyLock::new(Mutex::default);
    let Some(pool) = pool_of(slot, item) else { return &[] };
    let mut ready = READY.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(list) = ready.get(pool) {
        return list;
    }
    let slugs: Vec<&'static str> =
        craft::class_slugs().into_iter().filter(|slug| *slug == pool || slug.starts_with(&format!("{pool}_"))).collect();
    let list: &'static [SlotMod] = Box::leak(build(&slugs).into_boxed_slice());
    ready.insert(pool.to_owned(), list);
    list
}

/// Até quantos encaixes de runa dá para pedir no slot: o mais que se acha à venda, medido no site em 14/12/2026 (peitoral
/// com 4: 20 anúncios; cajado com 4: 2; varinha com 3: 1). 0: o tipo não tem encaixe, ou o slot está vazio e sem tipo.
pub fn socket_limit(slot: &str, item: Option<&str>) -> u32 {
    match pool_of(slot, item) {
        None | Some("Amulets" | "Rings" | "Belts" | "Quivers") => 0,
        Some(
            "Body_Armours" | "Bows" | "Crossbows" | "Quarterstaves" | "Staves" | "Talismans" | "Traps" | "Two_Hand_Maces"
            | "Two_Hand_Swords",
        ) => 4,
        Some(_) => 3,
    }
}

/// De que página do PoE2DB sai a lista: nas armaduras, a das seis variantes de atributo juntas (`Boots` = `Boots_str`,
/// `Boots_dex_int`...).
fn pool_of<'a>(slot: &str, item: Option<&str>) -> Option<&'a str> {
    Some(match slot {
        "Helmet" => "Helmets",
        "Body Armour" => "Body_Armours",
        "Gloves" => "Gloves",
        "Boots" => "Boots",
        "Amulet" => "Amulets",
        "Ring 1" | "Ring 2" => "Rings",
        "Belt" => "Belts",
        _ => {
            let item = item?.trim();
            let class = item.replace(' ', "_");
            craft::class_slugs().into_iter().find(|slug| *slug == class).or_else(|| craft::slug_of_item(item))?
        }
    })
}

/// As linhas de uma classe, só com o que a lista usa.
#[derive(Deserialize)]
struct Rows {
    mods: Vec<Row>,
}

#[derive(Deserialize)]
#[serde(default)]
struct Row {
    w: f64,
    tags: Vec<String>,
    en: String,
    pt: String,
}

impl Default for Row {
    fn default() -> Self {
        Self { w: 0.0, tags: Vec::new(), en: String::new(), pt: String::new() }
    }
}

/// O que se junta de um modificador, tier por tier.
struct Draft {
    en: String,
    pt: String,
    tags: Vec<String>,
    lows: Vec<f64>,
    top: f64,
    /// Veio de uma linha só dele; `false` quando só existe junto com outro (o campo de visão, com a precisão).
    alone: bool,
}

fn build(slugs: &[&'static str]) -> Vec<SlotMod> {
    let mut drafts: BTreeMap<String, Draft> = BTreeMap::new();
    for slug in slugs {
        let Some(rows) = craft::class_text(slug).and_then(|text| serde_json::from_str::<Rows>(&text).ok()) else { continue };
        for row in rows.mods.iter().filter(|row| row.w > 0.0) {
            let (en, pt): (Vec<&str>, Vec<&str>) = (row.en.split('\n').collect(), row.pt.split('\n').collect());
            let alone = en.len() == 1;
            for (index, line) in en.iter().enumerate() {
                let (text, values) = molded(line);
                // O dano adicionado tem dois números, e o site compara a média: fica de fora da lista.
                let [(low, high)] = values[..] else { continue };
                let key = normalize_stat(&text).0;
                let name = pt.get(index).filter(|_| pt.len() == en.len()).map(|line| molded(line).0);
                let draft = drafts.entry(key).or_insert_with(|| Draft {
                    pt: name.unwrap_or_else(|| text.clone()),
                    en: text,
                    tags: row.tags.clone(),
                    lows: Vec::new(),
                    top: high,
                    alone,
                });
                if alone && !draft.alone {
                    // O modificador sozinho manda nos tiers: os da linha dupla são menores.
                    (draft.lows, draft.top, draft.alone) = (Vec::new(), high, true);
                    draft.tags.clone_from(&row.tags);
                }
                if alone == draft.alone {
                    draft.lows.push(low);
                    draft.top = draft.top.max(high);
                }
            }
        }
    }

    let mut out: Vec<SlotMod> = drafts
        .into_iter()
        .map(|(key, mut draft)| {
            draft.lows.sort_by(f64::total_cmp);
            draft.lows.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
            SlotMod {
                group: group_of(&key, &draft.tags),
                percent: key.contains("#%"),
                en: short_en(&draft.en),
                pt: short_pt(&draft.pt),
                steps: draft.lows,
                top: draft.top,
                key,
            }
        })
        .collect();
    tell_apart(&mut out);
    out.sort_by_key(|entry| (entry.group, rank(entry.group, &entry.key)));
    out
}

/// O texto com `#` no lugar de cada número ou faixa, e os valores (a faixa `(10—14)` é 10 a 14; o número solto, ele
/// mesmo).
fn molded(line: &str) -> (String, Vec<(f64, f64)>) {
    static VALUE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\((-?\d+(?:\.\d+)?)[—–-](-?\d+(?:\.\d+)?)\)|\d+(?:\.\d+)?").expect("padrão fixo")
    });
    let mut values = Vec::new();
    let text = VALUE.replace_all(line.trim(), |found: &regex::Captures<'_>| {
        let number = |group: usize| found.get(group).and_then(|part| part.as_str().parse::<f64>().ok());
        let low = number(1).or_else(|| number(0)).unwrap_or_default();
        let high = number(2).unwrap_or(low);
        values.push((low.min(high), low.max(high)));
        "#"
    });
    (text.into_owned(), values)
}

/// Os modificadores de conforto, na ordem em que a tela os mostra e sugere.
const COMFORT: [&str; 20] = [
    "#% increased movement speed",
    "rarity of items found",
    "# to spirit",
    "increased spirit",
    "freeze duration on you",
    "shock duration on you",
    "ignite duration on you",
    "chill duration on you",
    "poison duration on you",
    "bleeding on you",
    "attribute requirements",
    "life regeneration per second",
    "mana regeneration rate",
    "per enemy killed",
    "per enemy hit",
    "flask",
    "charm",
    "light radius",
    "stun threshold",
    "movement speed penalty",
];

/// O que o jogador procura primeiro em cada um dos outros grupos; o resto vem depois, em ordem alfabética.
const DEFENCE: [&str; 7] = [
    "# to maximum life",
    "# to maximum energy shield",
    "#% to all elemental resistances",
    "#% to fire resistance",
    "#% to cold resistance",
    "#% to lightning resistance",
    "#% to chaos resistance",
];
const ATTRIBUTES: [&str; 5] = ["# to maximum mana", "# to strength", "# to dexterity", "# to intelligence", "# to all attributes"];

fn group_of(key: &str, tags: &[String]) -> Group {
    let tagged = |names: &[&str]| tags.iter().any(|tag| names.contains(&tag.as_str()));
    // O que vale para os aliados e os lacaios não é conforto nem defesa do personagem.
    if key.starts_with("allies ") || key.starts_with("minions ") {
        return Group::Damage;
    }
    // O roubo e a recuperação de vida e de mana entram no conforto, com o que se ganha ao matar e ao acertar.
    if COMFORT.iter().any(|text| key.contains(text)) || key.ends_with(" as life") || key.ends_with(" as mana") {
        return Group::Comfort;
    }
    if key.contains("maximum mana") || tagged(&["attribute"]) {
        return Group::Attributes;
    }
    let untagged = ["block chance", "physical damage reduction", "hits against you"];
    if tagged(&["life", "armour", "evasion", "energy_shield", "resistance"]) || untagged.iter().any(|text| key.contains(text)) {
        return Group::Defence;
    }
    Group::Damage
}

/// A posição de um modificador no grupo.
fn rank(group: Group, key: &str) -> usize {
    let place = match group {
        Group::Comfort => COMFORT.iter().position(|text| key.contains(text)),
        Group::Defence => DEFENCE.iter().position(|text| key == *text),
        Group::Attributes => ATTRIBUTES.iter().position(|text| key == *text),
        Group::Damage => None,
    };
    place.unwrap_or(usize::MAX)
}

// ── os nomes curtos ──
//
// O nome é o texto oficial sem o número: "Velocidade de movimento aumentada em #%" vira "Velocidade de movimento". Só se
// encurta com as palavras dele; o texto em que o número fica no meio da frase continua inteiro, com o `#`.

fn short_en(text: &str) -> String {
    const HEADS: [&str; 11] = [
        "+#% to ",
        "+#% of ",
        "+#% ",
        "+# to ",
        "#% increased ",
        "#% of ",
        "#% ",
        "# ",
        "Gain # ",
        "Grants # ",
        "Gain #% of ",
    ];
    shortened(text, HEADS.iter().find_map(|head| text.strip_prefix(head)).unwrap_or(text))
}

fn short_pt(text: &str) -> String {
    const HEADS: [&str; 18] = [
        "+#% à ", "+#% ao ", "+#% a ", "+#% de ", "+#% da ", "+#% do ", "+# à ", "+# ao ", "+# a ", "+# de ", "#% de ", "#% da ",
        "#% do ", "# de ", "Ganha # de ", "Ganha #% do ", "Concede # de ", "# ",
    ];
    let mut rest = HEADS.iter().find_map(|head| text.strip_prefix(head)).unwrap_or(text);
    // "... aumentada em #%" sai inteiro; do "... reduzida em #%", só o número (reduzir é o que o modificador faz). O que
    // vale para os aliados diz "têm a velocidade de ataque aumentada em #%", e sem o fim a frase perde o sentido.
    if !text.to_lowercase().starts_with("aliados") {
        if let Some(head) = rest.strip_suffix(" em #%") {
            rest = ["a", "o", "as", "os"].iter().find_map(|end| head.strip_suffix(&format!(" aumentad{end}"))).unwrap_or(head);
        }
    }
    shortened(text, rest)
}

/// `rest` com a primeira letra maiúscula, ou o texto inteiro quando o número ainda está no meio dele.
fn shortened(text: &str, rest: &str) -> String {
    let name = if rest.contains('#') { text } else { rest };
    let mut letters = name.chars();
    letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
}

/// Dois modificadores com o mesmo nome curto ("Armadura", o valor e a porcentagem): a porcentagem ganha um `(%)`.
fn tell_apart(list: &mut [SlotMod]) {
    let count = |names: Vec<String>| {
        names.into_iter().fold(HashMap::<String, usize>::new(), |mut seen, name| {
            *seen.entry(name).or_default() += 1;
            seen
        })
    };
    let (en, pt) = (count(list.iter().map(|m| m.en.clone()).collect()), count(list.iter().map(|m| m.pt.clone()).collect()));
    for entry in list.iter_mut().filter(|entry| entry.percent) {
        if en.get(&entry.en).is_some_and(|n| *n > 1) {
            entry.en.push_str(" (%)");
        }
        if pt.get(&entry.pt).is_some_and(|n| *n > 1) {
            entry.pt.push_str(" (%)");
        }
    }
}

// ─────────────────────────── o valor no item ───────────────────────────

const ELEMENTS: [&str; 3] = ["fire", "cold", "lightning"];
const CHAOS: &str = "chaos";
const STATS: [&str; 3] = ["strength", "dexterity", "intelligence"];

/// Se a linha `line` (normalizada) soma no modificador `key`: é ela mesma, ou uma que dá a mesma coisa junto com outras
/// ("todas as resistências elementais" soma no fogo; "todos os atributos", na Força).
fn feeds(line: &str, key: &str) -> bool {
    if line == key {
        return true;
    }
    if let Some(kind) = key.strip_prefix("#% to ").and_then(|rest| rest.strip_suffix(" resistance")) {
        if !ELEMENTS.contains(&kind) && kind != CHAOS {
            return false;
        }
        let Some(given) = line.strip_prefix("#% to ").and_then(|rest| rest.strip_suffix(" resistances")) else { return false };
        return match given {
            "all elemental" => kind != CHAOS,
            "all" => true,
            pair => pair.split(" and ").any(|part| part == kind),
        };
    }
    if let Some(stat) = key.strip_prefix("# to ").filter(|stat| STATS.contains(stat)) {
        let Some(given) = line.strip_prefix("# to ") else { return false };
        return given == "all attributes" || given.split(" and ").any(|part| part == stat);
    }
    false
}

/// Quanto deste modificador o item de um anúncio tem, somando as linhas dele (o texto em inglês, com as marcas do jogo no
/// fim). Conta o mesmo que o filtro do site: com o total pronto, o item todo; sem ele, só os explícitos. `None` quando
/// nenhuma linha o dá.
pub fn value_in(key: &str, item_text: &str) -> Option<f64> {
    let whole = has_total(key);
    let lines = item_text.lines().map(str::trim).filter(|line| whole || !INNATE.iter().any(|mark| line.ends_with(mark)));
    sum(key, lines)
}

/// O mesmo, do item que a build usa no slot.
pub fn value_worn(key: &str, worn: &Equipped) -> Option<f64> {
    let skip = if has_total(key) { 0 } else { worn.implicit_count };
    sum(key, worn.mods.iter().skip(skip).map(String::as_str))
}

/// O que o item do slot já tem nos explícitos dele, com o mínimo no tier de cada um: o "Exigir o que o item já tem".
pub fn already(list: &'static [SlotMod], worn: &Equipped) -> Vec<Want> {
    let own: Vec<String> = worn.mods.iter().skip(worn.implicit_count).map(|line| normalize_stat(without_mark(line)).0).collect();
    list.iter()
        .filter(|spec| own.contains(&spec.key))
        .map(|spec| Want { spec, min: spec.first(value_worn(&spec.key, worn)) })
        .collect()
}

/// As marcas do que não é explícito: o filtro do explícito, no site, não conta essas linhas.
const INNATE: [&str; 3] = ["(enchant)", "(rune)", "(implicit)"];

fn has_total(key: &str) -> bool {
    TOTALS.iter().any(|(name, _)| *name == key)
}

fn sum<'a>(key: &str, lines: impl Iterator<Item = &'a str>) -> Option<f64> {
    let mut total = None;
    for line in lines {
        let (text, values) = normalize_stat(without_mark(line));
        if let ([value], true) = (&values[..], feeds(&text, key)) {
            *total.get_or_insert(0.0) += value;
        }
    }
    total
}

/// A linha sem a marca do jogo no fim (`(implicit)`, `(rune)`, `(fractured)`...).
fn without_mark(line: &str) -> &str {
    let line = line.trim();
    ["(enchant)", "(rune)", "(implicit)", "(fractured)", "(desecrated)", "(crafted)"]
        .iter()
        .find_map(|mark| line.strip_suffix(mark))
        .map_or(line, str::trim_end)
}

// ─────────────────────────── quando ninguém vende ───────────────────────────

/// O que o jogador pediu do item de um slot, além do preço.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Asked {
    pub mods: Vec<Want>,
    /// Quantos bastavam (`None`: todos).
    pub at_least: Option<usize>,
    /// O que o item não pode ter.
    pub blocked: Vec<&'static SlotMod>,
    /// Quantos encaixes de runa vazios ele precisa ter (0: tanto faz).
    pub sockets: u32,
    /// Sem os itens espelhados.
    pub no_mirrored: bool,
    /// Os que a lista do site não tem: ficaram fora da busca.
    pub left_out: Vec<&'static SlotMod>,
}

impl Asked {
    /// O jogador pediu alguma coisa que pode ter esvaziado a busca, e há o que afrouxar.
    pub fn narrows(&self) -> bool {
        !self.mods.is_empty() || !self.blocked.is_empty() || self.sockets > 0
    }

    /// Por que este anúncio fica de fora, mesmo vindo na busca: o que o filtro do site não confere. `None` se ele serve.
    pub fn refuses(&self, listing: &TradeListing) -> Option<Refusal> {
        if self.sockets > listing.empty_sockets {
            return Some(Refusal::Sockets);
        }
        let banned = self.blocked.iter().any(|spec| value_in(&spec.key, &listing.item_text).is_some());
        banned.then_some(Refusal::Blocked)
    }
}

/// Por que um anúncio que o site trouxe não serve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Os encaixes dele já têm runa.
    Sockets,
    /// Ele tem um modificador proibido (só chega aqui quando a busca precisou sair sem o grupo "não").
    Blocked,
}

/// Uma saída para a busca que não achou anúncio com tudo o que o jogador exigiu. Quem escolhe é ele: o Guia só propõe.
#[derive(Debug, Clone, PartialEq)]
pub enum Relax {
    /// Aceitar o item com só estes tantos dos exigidos.
    AtLeast(usize),
    /// Baixar o mínimo deste para o tier de baixo.
    Lower(Want),
    /// Não exigir mais este.
    Drop(&'static SlotMod),
    /// Pedir só estes tantos encaixes vazios (0: tanto faz).
    Sockets(u32),
    /// Não proibir mais este.
    Allow(&'static SlotMod),
}

/// As saídas, da que muda menos para a que muda mais: pedir um encaixe a menos, aceitar um modificador a menos, baixar o
/// mínimo mais perto do topo (o mais raro no mercado), deixar de exigir o que vem depois dele e voltar a aceitar o último
/// que foi proibido.
pub fn ways_out(asked: &Asked) -> Vec<Relax> {
    let wants = &asked.mods;
    let mut out = Vec::new();
    out.extend(asked.sockets.checked_sub(1).map(Relax::Sockets));
    let needed = asked.at_least.unwrap_or(wants.len());
    if wants.len() > 1 && needed > 1 {
        out.push(Relax::AtLeast(needed - 1));
    }
    let mut hardest: Vec<&Want> = wants.iter().collect();
    hardest.sort_by_key(|want| want.spec.tiers_above(want.min));
    let lowered = hardest.iter().find_map(|want| Some(Want { spec: want.spec, min: want.spec.step(want.min, false)? }));
    let dropped = hardest.iter().find(|want| lowered.as_ref().is_none_or(|low| low.spec.key != want.spec.key));
    out.extend(lowered.map(Relax::Lower));
    out.extend(dropped.or_else(|| hardest.first()).map(|want| Relax::Drop(want.spec)));
    out.extend(asked.blocked.last().map(|spec| Relax::Allow(spec)));
    out
}

// ─────────────────────────── o filtro do site ───────────────────────────

/// Os modificadores com um total pronto no site, e o texto desse total (normalizado). O total soma o explícito, o
/// implícito e a runa; no teste de 14/12/2026 o da velocidade de movimento e o da resistência a caos acharam também o
/// fraturado e o profanado.
const TOTALS: [(&str, &str); 8] = [
    ("#% increased movement speed", "#% increased movement speed"),
    ("#% to fire resistance", "#% total to fire resistance"),
    ("#% to cold resistance", "#% total to cold resistance"),
    ("#% to lightning resistance", "#% total to lightning resistance"),
    ("#% to chaos resistance", "#% total to chaos resistance"),
    ("# to strength", "# total to strength"),
    ("# to dexterity", "# total to dexterity"),
    ("# to intelligence", "# total to intelligence"),
];

/// O filtro do site para um modificador exigido, na categoria da busca (`armour.boots`). `None` quando a lista do site não
/// o tem.
pub fn on_site(key: &str, min: f64, category: &str, site: &PriceData) -> Option<Required> {
    let class = class_of_category(category).unwrap_or_default();
    // O número do exemplo não importa: o casamento é pelo texto.
    let line = key.replace('#', "30");
    let explicit = site.match_line(&line, &["explicit"], |key| preferred_qualifiers(class, key));
    let total = TOTALS
        .iter()
        .find(|(name, _)| *name == key)
        .and_then(|(_, text)| site.stat_id(text, &["pseudo"]))
        .map(|hit| hit.id.clone());
    if let Some(id) = total {
        return Some(Required { id, same: explicit.map(|hit| hit.hit.id), min: Some(min), max: None });
    }
    let hit = explicit?;
    // "reduced" no item, "increased" no site: 15% a menos é -15, e o mínimo vira o máximo.
    let (min, max) = if hit.negated { (None, Some(-min)) } else { (Some(min), None) };
    Some(Required { id: hit.hit.id, same: None, min, max })
}

/// O filtro do site para um modificador proibido: o mesmo do exigido, sem valor nenhum (basta ter).
pub fn off_site(key: &str, category: &str, site: &PriceData) -> Option<Required> {
    on_site(key, 0.0, category, site).map(|filter| Required { min: None, max: None, ..filter })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pob::upgrade::SLOTS;
    use crate::price::RawStatGroup;

    /// A base de arma de cada slot, para os testes que passam por todos.
    const ARMA: [(&str, &str); 2] = [("Weapon 1", "Attuned Wand"), ("Weapon 2", "Omen Crest Shield")];

    fn lista(slot: &str) -> &'static [SlotMod] {
        let arma = ARMA.iter().find(|(nome, _)| *nome == slot).map(|(_, base)| *base);
        catalog(slot, arma)
    }

    fn achar(slot: &str, key: &str) -> &'static SlotMod {
        lista(slot).iter().find(|m| m.key == key).unwrap_or_else(|| panic!("{slot} sem {key}"))
    }

    #[test]
    fn as_botas_tem_a_velocidade_com_os_tiers_do_jogo() {
        let ms = achar("Boots", "#% increased movement speed");
        assert_eq!((ms.name(GameNames::Pt), ms.name(GameNames::En)), ("Velocidade de movimento", "Movement Speed"));
        assert_eq!((ms.group, ms.percent), (Group::Comfort, true));
        assert_eq!(ms.steps, [10.0, 15.0, 20.0, 25.0, 30.0, 35.0]);
        assert_eq!(ms.top, 35.0);
        assert_eq!(lista("Boots")[0].key, ms.key, "o conforto vem primeiro, e ela é a primeira dele");
        let raridade = achar("Boots", "#% increased rarity of items found");
        assert_eq!(raridade.name(GameNames::Pt), "Raridade de itens encontrados");
        assert!(lista("Helmet").iter().all(|m| m.key != ms.key), "só as botas");
    }

    #[test]
    fn o_minimo_entra_pelo_item_de_hoje_e_anda_de_tier_em_tier() {
        let ms = achar("Boots", "#% increased movement speed");
        assert_eq!(ms.first(Some(27.0)), 25.0, "o tier do que o item tem");
        assert_eq!(ms.first(Some(4.0)), 10.0, "abaixo do primeiro tier, o primeiro");
        assert_eq!(ms.first(None), 20.0, "sem ele no item, o do meio");
        assert_eq!((ms.step(25.0, true), ms.step(25.0, false)), (Some(30.0), Some(20.0)));
        assert_eq!((ms.step(35.0, true), ms.step(10.0, false)), (None, None));
        assert_eq!(ms.step(27.0, false), Some(25.0), "o mínimo fora dos tiers (dados novos) volta para eles");
        assert_eq!((ms.tiers_above(35.0), ms.tiers_above(25.0)), (0, 2));
    }

    /// Toda lista tem os grupos na ordem, sem chave nem nome repetido, com tiers crescentes e nome sem número sobrando.
    #[test]
    fn as_listas_de_todos_os_slots_sao_boas() {
        for slot in SLOTS {
            let todos = lista(slot);
            assert!(todos.len() > 10, "{slot}: {}", todos.len());
            assert!(todos.windows(2).all(|par| par[0].group <= par[1].group), "{slot}: os grupos em ordem");
            let mut vistos = std::collections::HashSet::new();
            for m in todos {
                assert!(vistos.insert(m.key.as_str()), "{slot}: {} repetida", m.key);
                assert!(!m.steps.is_empty() && m.steps.windows(2).all(|par| par[0] < par[1]), "{slot}: {:?}", m.steps);
                assert!(m.top >= m.steps[m.steps.len() - 1] && m.steps[0] > 0.0, "{slot}: {m:?}");
                for nome in [m.name(GameNames::En), m.name(GameNames::Pt)] {
                    assert!(!nome.is_empty() && !nome.contains('\n') && !nome.contains(char::is_numeric), "{slot}: {nome}");
                    assert!(!nome.starts_with(['+', '#', ' ']), "{slot}: {nome}");
                }
                assert_eq!(m.key, normalize_stat(&m.key.replace('#', "7")).0, "a chave é a mesma do texto do item");
            }
            for game in [GameNames::En, GameNames::Pt] {
                let nomes: std::collections::HashSet<&str> = todos.iter().map(|m| m.name(game)).collect();
                assert_eq!(nomes.len(), todos.len(), "{slot}: nome repetido em {game:?}");
            }
        }
    }

    #[test]
    fn os_nomes_encurtam_so_com_palavras_do_jogo() {
        for (inteiro, curto) in [
            ("+# de vida máxima", "Vida máxima"),
            ("+#% à resistência a dano de fogo", "Resistência a dano de fogo"),
            ("+# a todos os atributos", "Todos os atributos"),
            ("Requisitos de atributo reduzidos em #%", "Requisitos de atributo reduzidos"),
            ("Duração dos congelamentos em você reduzida em #%", "Duração dos congelamentos em você reduzida"),
            ("Ganha # de mana por inimigo morto", "Mana por inimigo morto"),
            ("# de regeneração de vida por segundo", "Regeneração de vida por segundo"),
            ("Ganha deflexão equivalente a #% da evasão", "Ganha deflexão equivalente a #% da evasão"),
            (
                "aliados em sua presença têm a velocidade de conjuração aumentada em #%",
                "Aliados em sua presença têm a velocidade de conjuração aumentada em #%",
            ),
        ] {
            assert_eq!(short_pt(inteiro), curto);
        }
        for (inteiro, curto) in [
            ("+# to Level of all Projectile Skills", "Level of all Projectile Skills"),
            ("#% reduced Attribute Requirements", "Reduced Attribute Requirements"),
            ("Gain # Life per enemy killed", "Life per enemy killed"),
            ("#% of Damage taken Recouped as Life", "Damage taken Recouped as Life"),
            ("Gain Deflection Rating equal to #% of Evasion Rating", "Gain Deflection Rating equal to #% of Evasion Rating"),
        ] {
            assert_eq!(short_en(inteiro), curto);
        }
        // A armadura da peça, em valor e em porcentagem.
        assert_eq!(achar("Boots", "# to armour").name(GameNames::Pt), "Armadura");
        assert_eq!(achar("Boots", "#% increased armour").name(GameNames::Pt), "Armadura (%)");
    }

    #[test]
    fn a_arma_usa_a_lista_do_tipo_dela() {
        assert!(catalog("Weapon 1", None).is_empty(), "a mão vazia não tem tipo");
        assert!(catalog("Weapon 1", Some("Chapéu de Festa")).is_empty());
        let varinha = catalog("Weapon 1", Some("Attuned Wand"));
        assert!(varinha.iter().any(|m| m.key == "# to level of all spell skills"));
        assert!(std::ptr::eq(varinha, catalog("Weapon 1", Some("Wands"))), "pela classe, a mesma lista");
        assert!(std::ptr::eq(varinha, catalog("Weapon 1", Some("Burning Attuned Wand of the Fox"))), "a base no nome do mágico");
        let arco = catalog("Weapon 1", Some("Bows"));
        assert!(arco.iter().any(|m| m.key == "#% increased attack speed"));
        assert!(!arco.iter().any(|m| m.key == "# to level of all spell skills"));
    }

    /// O que só existe junto com outro modificador (o campo de visão) entra com os tiers da linha dupla; o que existe
    /// sozinho fica com os dele.
    #[test]
    fn o_modificador_que_so_vem_junto_entra_na_lista() {
        let visao = achar("Ring 1", "#% increased light radius");
        assert_eq!(visao.group, Group::Comfort);
        let mana = achar("Helmet", "# to maximum mana");
        assert_eq!(mana.group, Group::Attributes);
        assert!(mana.top > 100.0, "o tier mais alto é o do modificador sozinho: {mana:?}");
    }

    #[test]
    fn os_grupos_separam_o_conforto_do_que_o_pob2_conta() {
        for (slot, key, grupo) in [
            ("Amulet", "# to spirit", Group::Comfort),
            ("Belt", "#% increased flask charges gained", Group::Comfort),
            ("Gloves", "# to maximum life", Group::Defence),
            ("Ring 1", "#% to chaos resistance", Group::Defence),
            ("Ring 1", "# to all attributes", Group::Attributes),
            ("Gloves", "#% increased attack speed", Group::Damage),
            ("Amulet", "# to level of all projectile skills", Group::Damage),
        ] {
            assert_eq!(achar(slot, key).group, grupo, "{key}");
        }
        assert_eq!(achar("Gloves", "# to maximum life").key, lista("Gloves").iter().find(|m| m.group == Group::Defence).unwrap().key);
    }

    #[test]
    fn o_valor_do_item_soma_as_linhas_que_dao_o_modificador() {
        let linhas = [
            "Item Class: Boots",
            "Item Level: 81",
            "+12% to all Elemental Resistances (implicit)",
            "+20% to Fire Resistance",
            "+9% to Fire and Cold Resistances (rune)",
            "+10% to Chaos Resistance (desecrated)",
            "+8 to all Attributes",
            "+15 to Strength and Dexterity",
            "30% increased Movement Speed (fractured)",
            "Adds 4 to 21 Lightning damage to Attacks",
            "+1% to Maximum Fire Resistance",
            "15% increased Rarity of Items found (rune)",
            "+40 to maximum Life (implicit)",
            "+60 to maximum Life",
        ]
        .join("\n");
        let valor = |key: &str| value_in(key, &linhas);
        assert_eq!(valor("#% to fire resistance"), Some(41.0));
        assert_eq!(valor("#% to lightning resistance"), Some(12.0));
        assert_eq!(valor("#% to chaos resistance"), Some(10.0));
        assert_eq!(valor("# to strength"), Some(23.0));
        assert_eq!(valor("# to intelligence"), Some(8.0));
        assert_eq!(valor("#% increased movement speed"), Some(30.0));
        assert_eq!(valor("#% increased rarity of items found"), None, "a runa não conta no filtro do explícito");
        assert_eq!(valor("# to maximum life"), Some(60.0));
    }

    fn bota() -> Equipped {
        Equipped {
            slot: "Boots".into(),
            name: "Doom Trail".into(),
            base: "Wrapped Sandals".into(),
            rarity: "RARE".into(),
            mods: ["+12% to Fire Resistance", "27% increased Movement Speed", "+30% to Fire Resistance", "+55 to maximum Life", "+9 to nothing"]
                .map(String::from)
                .to_vec(),
            implicit_count: 1,
            sockets: 1,
            empty_sockets: 0,
        }
    }

    #[test]
    fn o_que_o_item_ja_tem_vira_exigencia_no_tier_dele() {
        let bota = bota();
        let ja = already(lista("Boots"), &bota);
        let chaves: Vec<(&str, f64)> = ja.iter().map(|w| (w.spec.key.as_str(), w.min)).collect();
        assert_eq!(chaves.len(), 3, "{chaves:?}");
        assert_eq!(chaves[0], ("#% increased movement speed", 25.0));
        assert_eq!(chaves[1].0, "# to maximum life");
        assert!(chaves[1].1 <= 55.0);
        assert_eq!(chaves[2].0, "#% to fire resistance");
        assert_eq!(value_worn("#% to fire resistance", &bota), Some(42.0), "o total do site soma a runa e o implícito");
        assert_eq!(value_worn("#% to chaos resistance", &bota), None);
    }

    #[test]
    fn sem_anuncio_o_guia_propoe_o_que_ceder() {
        let quer = |key: &str, min: f64| Want { spec: achar("Boots", key), min };
        let (ms, raridade) = (quer("#% increased movement speed", 35.0), quer("#% increased rarity of items found", 11.0));
        let saidas = |mods: &[&Want], at_least: Option<usize>| {
            ways_out(&Asked { mods: mods.iter().map(|want| (*want).clone()).collect(), at_least, ..Asked::default() })
        };
        let baixar = Relax::Lower(Want { spec: ms.spec, min: 30.0 });
        assert_eq!(saidas(&[&raridade, &ms], None), [Relax::AtLeast(1), baixar.clone(), Relax::Drop(raridade.spec)]);
        assert_eq!(saidas(&[&raridade, &ms], Some(1)).len(), 2, "com um só, já não dá para aceitar menos");
        // Um só: baixar o mínimo dele ou tirá-lo.
        assert_eq!(saidas(&[&ms], None), [baixar, Relax::Drop(ms.spec)]);
        // No primeiro tier não há o que baixar.
        assert_eq!(saidas(&[&quer("#% increased movement speed", 10.0)], None), [Relax::Drop(ms.spec)]);
        assert!(saidas(&[], None).is_empty());

        // Os encaixes vêm primeiro (são os mais raros no mercado), e o último proibido fecha a lista.
        let pedido = Asked { sockets: 2, blocked: vec![raridade.spec, ms.spec], ..Asked::default() };
        assert!(pedido.narrows() && !Asked { no_mirrored: true, ..Asked::default() }.narrows());
        assert_eq!(ways_out(&pedido), [Relax::Sockets(1), Relax::Allow(ms.spec)]);
        assert_eq!(ways_out(&Asked { sockets: 1, ..Asked::default() }), [Relax::Sockets(0)]);
    }

    #[test]
    fn so_o_que_tem_encaixe_pede_encaixe() {
        assert_eq!((socket_limit("Boots", None), socket_limit("Body Armour", None)), (3, 4));
        assert_eq!((socket_limit("Weapon 1", Some("Wands")), socket_limit("Weapon 1", Some("Quarterstaves"))), (3, 4));
        for (slot, item) in [("Ring 1", None), ("Amulet", None), ("Belt", None), ("Weapon 2", Some("Quivers")), ("Weapon 2", None)] {
            assert_eq!(socket_limit(slot, item), 0, "{slot}");
        }
    }

    /// O filtro de encaixes do site conta os cheios, e a busca apertada sai sem os proibidos: o Guia confere cada anúncio.
    #[test]
    fn o_anuncio_que_o_site_deixou_passar_fica_de_fora() {
        let anuncio = |empty_sockets: u32, linha: &str| TradeListing {
            item_text: format!("Rarity: Rare\nGrim Spur\nBraced Sabatons\n--------\nItem Level: 80\n--------\n{linha}"),
            empty_sockets,
            ..serde_json::from_value(serde_json::json!({
                "id": "x", "item_text": "", "price": null, "indexed": null, "weight_sum": null,
                "seller": { "account": "", "character": "", "presence": "Online", "instant": false }
            }))
            .expect("anúncio")
        };
        let vida = "8.2 Life Regeneration per second";
        let sem_regen = Asked { blocked: vec![achar("Boots", "# life regeneration per second")], ..Asked::default() };
        assert_eq!(sem_regen.refuses(&anuncio(0, vida)), Some(Refusal::Blocked));
        assert_eq!(sem_regen.refuses(&anuncio(0, "+80 to maximum Life")), None);
        let com_encaixe = Asked { sockets: 1, ..sem_regen };
        assert_eq!(com_encaixe.refuses(&anuncio(0, "+80 to maximum Life")), Some(Refusal::Sockets));
        assert_eq!(com_encaixe.refuses(&anuncio(1, vida)), Some(Refusal::Blocked));
        assert_eq!(com_encaixe.refuses(&anuncio(2, "+80 to maximum Life")), None);
    }

    fn site() -> PriceData {
        let grupos = serde_json::json!([
            { "id": "pseudo", "entries": [
                { "id": "pseudo.pseudo_increased_movement_speed", "text": "#% increased Movement Speed" },
                { "id": "pseudo.pseudo_total_fire_resistance", "text": "+#% total to Fire Resistance" }
            ] },
            { "id": "explicit", "entries": [
                { "id": "explicit.ms", "text": "#% increased Movement Speed" },
                { "id": "explicit.fogo", "text": "#% to Fire Resistance" },
                { "id": "explicit.raridade", "text": "#% increased Rarity of Items found" },
                { "id": "explicit.req", "text": "#% increased Attribute Requirements" },
                { "id": "explicit.es_local", "text": "# to maximum Energy Shield (Local)" },
                { "id": "explicit.es", "text": "# to maximum Energy Shield" }
            ] }
        ]);
        PriceData::new(&serde_json::from_value::<Vec<RawStatGroup>>(grupos).unwrap(), &[], &[])
    }

    #[test]
    fn no_site_o_total_vem_antes_do_explicito() {
        let site = site();
        let filtro = |key: &str, min: f64, categoria: &str| on_site(key, min, categoria, &site);
        let ms = filtro("#% increased movement speed", 30.0, "armour.boots").expect("velocidade");
        assert_eq!((ms.id.as_str(), ms.same.as_deref()), ("pseudo.pseudo_increased_movement_speed", Some("explicit.ms")));
        assert_eq!((ms.min, ms.max), (Some(30.0), None));
        let raridade = filtro("#% increased rarity of items found", 11.0, "armour.boots").expect("raridade");
        assert_eq!((raridade.id.as_str(), raridade.same), ("explicit.raridade", None));
        // O site só tem o "increased": reduzir 20% é no máximo -20.
        let req = filtro("#% reduced attribute requirements", 20.0, "armour.boots").expect("requisitos");
        assert_eq!((req.id.as_str(), req.min, req.max), ("explicit.req", None, Some(-20.0)));
        // Na bota, o escudo de energia é o da peça; no amuleto, o do personagem.
        let es = |categoria: &str| filtro("# to maximum energy shield", 30.0, categoria).map(|f| f.id);
        assert_eq!(es("armour.boots").as_deref(), Some("explicit.es_local"));
        assert_eq!(es("accessory.amulet").as_deref(), Some("explicit.es"));
        assert_eq!(filtro("# to spirit", 30.0, "accessory.amulet"), None, "a lista do site não tem");
        // O proibido é o mesmo filtro, sem valor: basta o item ter.
        let sem_ms = off_site("#% increased movement speed", "armour.boots", &site).expect("velocidade");
        assert_eq!(sem_ms, Required { min: None, ..ms });
        let sem_req = off_site("#% reduced attribute requirements", "armour.boots", &site).expect("requisitos");
        assert_eq!((sem_req.id.as_str(), sem_req.min, sem_req.max), ("explicit.req", None, None));
    }

    /// Com a lista de verdade do site (o `trade-data-en.json` que o app guarda), todo modificador da lista tem filtro.
    /// Fora da bateria: pede o arquivo em `GDE_LISTAS_DO_SITE`.
    #[test]
    #[ignore = "pede a lista do site em GDE_LISTAS_DO_SITE"]
    fn todo_modificador_tem_filtro_no_site_de_verdade() {
        let caminho = std::env::var("GDE_LISTAS_DO_SITE").expect("GDE_LISTAS_DO_SITE");
        let texto = std::fs::read_to_string(caminho).expect("o arquivo");
        let listas: serde_json::Value = serde_json::from_str(&texto).expect("o JSON");
        let site = PriceData::new(&serde_json::from_value::<Vec<RawStatGroup>>(listas["stats"].clone()).unwrap(), &[], &[]);
        let mut faltam = Vec::new();
        let mut conferir = |slot: &str, item: Option<&str>, categoria: &str| {
            for m in catalog(slot, item) {
                match on_site(&m.key, m.steps[0], categoria, &site) {
                    Some(filtro) => println!("{categoria} · {} · {}", m.key, filtro.id),
                    None => faltam.push(format!("{categoria}: {}", m.key)),
                }
            }
        };
        for (class, categoria) in crate::price::CLASS_TO_CATEGORY {
            if let Some(slot) = crate::pob::upgrade::slot_of_class(class) {
                conferir(slot, Some(class), categoria);
            }
        }
        assert!(faltam.is_empty(), "sem filtro no site:\n{}", faltam.join("\n"));
    }
}
