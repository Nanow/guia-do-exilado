//! Path of Building 2: o que o Guia lê dos arquivos dele e o que o motor devolve.
//!
//! A "ponte" do comparador ([`docs/PLANO_COMPARADOR_POB2.md`]): o resumo da build salva (`.xml`), a versão do PoB2
//! (`manifest.xml`) e os tipos do que o motor calcula ([`Comparison`], [`Stats`]). Os números do resumo lido do arquivo
//! são os que o próprio PoB2 gravou ao salvar a build (os `PlayerStat` e `MinionStat`); recalcular, para comparar um item,
//! é do motor (o crate `gde-pob`, num processo à parte), que devolve os mesmos tipos daqui. Assim a regra do veredito, que
//! vem depois, fica neste crate e se testa sem PoB2.
//!
//! Nada de disco aqui: quem acha e lê os arquivos é o `gde-platform` (`pob_paths`). Os nomes de classe e ascendência
//! ficam em inglês, como o PoB2 os grava e como a aba Builds os mostra.
//!
//! [`docs/PLANO_COMPARADOR_POB2.md`]: ../../../docs/PLANO_COMPARADOR_POB2.md

pub mod build_data;
pub mod skills;
pub mod trade;
pub mod upgrade;
pub mod verdict;
pub mod wanted;

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use serde::{Deserialize, Serialize};

use crate::config::GameNames;
use crate::UiLang;

/// Até onde se lê uma build. O PoB2 grava dezenas de KB; o limite é o mesmo que a PR do `upstream` usava para o código
/// descompactado (20 MB).
pub const MAX_BUILD_BYTES: u64 = 20 * 1024 * 1024;

/// Quanto do `manifest.xml` basta para achar a versão (ela vem no começo; o arquivo inteiro passa de 200 KB).
pub const MANIFEST_HEAD_BYTES: usize = 8 * 1024;

/// Por que uma build não foi lida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// Não é XML (ou está cortado).
    NotXml,
    /// É XML, mas não é uma build do Path of Building (sem `<PathOfBuilding2>` e `<Build>`).
    NotPob,
    /// Maior que [`MAX_BUILD_BYTES`].
    TooBig,
}

/// O resumo de uma build: o que o PoB2 gravou no `.xml` ([`BuildSummary::parse`]) ou o que o motor acabou de calcular
/// ([`BuildSummary::from_stats`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildSummary {
    /// A classe (`Witch`), como o PoB2 grava.
    pub class: String,
    /// A ascendência (`Infernalist`); vazia quando a build não tem (o PoB2 grava `None`).
    pub ascendancy: String,
    pub level: u32,
    player: Vec<(String, f64)>,
    minion: Vec<(String, f64)>,
    /// Os itens equipados no conjunto de itens ativo, um por slot ocupado (as armas, as de todos os conjuntos de armas).
    #[serde(default)]
    items: Vec<Equipped>,
    /// O conjunto de armas aberto na aba Items do PoB2 (1, 2 ou 3; 0 no resumo do motor). O das contas pode ser outro:
    /// veja [`BuildSummary::weapon_set`].
    #[serde(default)]
    shown_set: u32,
    /// Os grupos de gemas do conjunto em uso e a habilidade principal que o PoB2 gravou (vazio no resumo do motor).
    #[serde(default)]
    pub skills: skills::SkillList,
}

/// Um item equipado na build salva, como o PoB2 o grava: o slot, o cabeçalho do item e as linhas de modificador.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Equipped {
    /// O slot do PoB2 (`Helmet`, `Ring 1`; nas armas, com o conjunto: `Weapon 1`, `Weapon 1 Swap`, `Weapon 1 Set 3`).
    pub slot: String,
    pub name: String,
    /// A base (`Sapphire Ring`). Vazia no item mágico, que traz a base no meio do nome, entre os afixos.
    pub base: String,
    /// A raridade como o PoB2 grava (`NORMAL`, `MAGIC`, `RARE`, `UNIQUE`, `RELIC`).
    pub rarity: String,
    /// As linhas de modificador, como a build as grava: os implícitos primeiro, depois os explícitos, sem as marcas do
    /// PoB2 (`{crafted}`, `{rune}`).
    #[serde(default)]
    pub mods: Vec<String>,
    /// Quantas das primeiras linhas de `mods` são implícitas (o PoB2 conta aí também os encantamentos e as runas).
    #[serde(default)]
    pub implicit_count: usize,
    /// Quantos encaixes de runa o item tem, cheios ou vazios.
    #[serde(default)]
    pub sockets: u32,
    /// Quantos deles estão sem runa.
    #[serde(default)]
    pub empty_sockets: u32,
}

impl Equipped {
    /// Se `pob_name`, o nome que o motor devolve para o item de um slot (o `item.name` do PoB2), é este item. A build salva
    /// traz o título e a base em linhas separadas, e o PoB2 dá ao raro, ao único e à relíquia o nome "Título, Base"
    /// (`self.title .. ", " .. self.baseName:gsub(" %(.+%)","")`, em `Classes/Item.lua`, desde a 0.23.1 pelo menos); ao
    /// mágico e ao comum, a linha do nome como está.
    pub fn is_pob_item(&self, pob_name: &str) -> bool {
        if pob_name == self.name {
            return true;
        }
        let titled = matches!(self.rarity.as_str(), "RARE" | "UNIQUE" | "RELIC") && !self.base.is_empty();
        titled
            && pob_name
                .strip_prefix(self.name.as_str())
                .and_then(|rest| rest.strip_prefix(", "))
                .is_some_and(|base| base == without_parens(&self.base))
    }
}

/// A base sem o trecho entre parênteses, como o `gsub(" %(.+%)","")` do PoB2: do primeiro ` (` até o último `)`.
fn without_parens(base: &str) -> String {
    match (base.find(" ("), base.rfind(')')) {
        (Some(start), Some(end)) if end > start + 2 => format!("{}{}", &base[..start], &base[end + 1..]),
        _ => base.to_owned(),
    }
}

/// O máximo de resistência sem nada que o aumente: o mesmo para as quatro no PoE2.
pub const BASE_MAX_RESIST: f64 = 75.0;

/// Uma resistência do resumo e quanto falta para o máximo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Resist {
    pub value: f64,
    /// Quanto falta para chegar ao máximo; 0 no máximo ou acima dele.
    pub missing: f64,
}

/// Uma linha de DPS do resumo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dps {
    pub value: f64,
    /// Dos lacaios (a habilidade principal da build é de lacaio).
    pub minion: bool,
}

/// As resistências do resumo, na ordem do PoB2, pela chave dele.
pub const RESISTANCES: [&str; 4] = ["FireResist", "ColdResist", "LightningResist", "ChaosResist"];

impl BuildSummary {
    /// Lê o `.xml` de uma build. Aceita a raiz do PoB2 (`PathOfBuilding2`) e a do PoB 1 (`PathOfBuilding`), que a PR
    /// também aceitava. Dos itens, só o cabeçalho dos equipados (nome, base, raridade); a árvore e as notas não são
    /// olhadas.
    pub fn parse(xml: &str) -> Result<Self, BuildError> {
        if xml.len() as u64 > MAX_BUILD_BYTES {
            return Err(BuildError::TooBig);
        }
        let doc = roxmltree::Document::parse(xml).map_err(|_| BuildError::NotXml)?;
        let root = doc.root_element();
        if !matches!(root.tag_name().name(), "PathOfBuilding2" | "PathOfBuilding") {
            return Err(BuildError::NotPob);
        }
        let build = root.children().find(|node| node.has_tag_name("Build")).ok_or(BuildError::NotPob)?;
        let attr = |name: &str| build.attribute(name).unwrap_or("").trim().to_owned();
        let ascendancy = attr("ascendClassName");
        let stats = |tag: &str| -> Vec<(String, f64)> {
            build
                .children()
                .filter(|node| node.has_tag_name(tag))
                .filter_map(|node| {
                    let name = node.attribute("stat")?;
                    let value: f64 = node.attribute("value")?.trim().parse().ok()?;
                    value.is_finite().then(|| (name.to_owned(), value))
                })
                .collect()
        };
        let (items, shown_set) =
            root.children().find(|node| node.has_tag_name("Items")).map_or_else(|| (Vec::new(), 1), equipped);
        Ok(Self {
            class: attr("className"),
            ascendancy: no_none(ascendancy),
            level: attr("level").parse().unwrap_or(0),
            player: stats("PlayerStat"),
            minion: stats("MinionStat"),
            items,
            shown_set,
            skills: skills::read(root, &attr("mainSocketGroup")),
        })
    }

    /// O resumo com os números que o motor calculou (as chaves de [`PLAYER_STATS`] e [`MINION_STATS`]).
    pub fn from_stats(class: &str, ascendancy: &str, level: u32, stats: &Stats) -> Self {
        let pairs = |map: &BTreeMap<String, f64>| map.iter().map(|(k, v)| (k.clone(), *v)).collect();
        Self {
            class: class.trim().to_owned(),
            ascendancy: no_none(ascendancy.trim().to_owned()),
            level,
            player: pairs(&stats.player),
            minion: pairs(&stats.minion),
            items: Vec::new(),
            shown_set: 0,
            skills: skills::SkillList::default(),
        }
    }

    /// O item equipado num slot do PoB2 (`Helmet`, `Ring 1`, `Weapon 1 Swap`); `None` com o slot vazio. `Weapon 1` é a do
    /// primeiro conjunto de armas, e não a do que está em uso.
    pub fn item(&self, slot: &str) -> Option<&Equipped> {
        self.items.iter().find(|item| item.slot == slot)
    }

    /// O conjunto de armas das contas do PoB2 com a habilidade principal `main` (o grupo de gemas; `None`, a que a build
    /// trouxe): o aberto na aba Items, se ela o usa; senão, o primeiro que ela usa. É a regra do
    /// `GetSocketGroupWeaponSet` do PoB2 (0.24.0 em diante); a build salva antes dela não limita habilidade nenhuma, e vale
    /// o aberto.
    pub fn weapon_set(&self, main: Option<u32>) -> u32 {
        let shown = self.shown_set.clamp(1, 3);
        match self.main_group(main) {
            Some(group) if !group.uses_set(shown) => (1..=3).find(|set| group.uses_set(*set)).unwrap_or(shown),
            _ => shown,
        }
    }

    /// Os conjuntos de armas da build: os dois de todo personagem e, quando ela o tem, o terceiro.
    pub fn weapon_sets(&self) -> std::ops::RangeInclusive<u32> {
        let third = self.shown_set == 3 || self.items.iter().any(|item| weapon_set_of(&item.slot).1 == 3);
        1..=if third { 3 } else { 2 }
    }

    /// O grupo de gemas principal: o `main`, se a build o tem e ele pode ser o principal; senão, o que o PoB2 gravou.
    pub fn main_group(&self, main: Option<u32>) -> Option<&skills::SkillGroup> {
        let chosen = main.and_then(|main| self.skills.group(main)).filter(|group| group.usable());
        chosen.or_else(|| self.skills.saved_main())
    }

    /// Uma resistência (`FireResist`...) e quanto falta para o máximo. O PoB2 grava o valor e o quanto passa do máximo
    /// (`FireResistOverCap`), não o máximo: passou, está no máximo; não passou, falta o que separa o valor do máximo sem
    /// aumento ([`BASE_MAX_RESIST`]). Com o máximo aumentado e o valor entre os dois, a conta diz que chegou.
    pub fn resist(&self, stat: &str) -> Option<Resist> {
        let value = self.player(stat)?;
        let over = self.player(&format!("{stat}OverCap")).unwrap_or(0.0);
        let missing = if over > 0.0 { 0.0 } else { (BASE_MAX_RESIST - value).max(0.0) };
        Some(Resist { value, missing })
    }

    /// Um número do personagem, pela chave do PoB2 (`Life`, `EnergyShield`, `TotalEHP`, `FireResist`...).
    pub fn player(&self, stat: &str) -> Option<f64> {
        find(&self.player, stat)
    }

    /// Um número dos lacaios, quando a habilidade principal é de lacaio.
    pub fn minion(&self, stat: &str) -> Option<f64> {
        find(&self.minion, stat)
    }

    /// Este resumo com o DPS de outro (o do motor, com outra habilidade principal): o resto continua o da build salva.
    pub fn with_dps(&self, numbers: &BuildSummary) -> Self {
        let mut out = self.clone();
        for (side, from) in [(&mut out.player, &numbers.player), (&mut out.minion, &numbers.minion)] {
            side.retain(|(key, _)| key != "CombinedDPS");
            if let Some(value) = find(from, "CombinedDPS") {
                side.push(("CombinedDPS".to_owned(), value));
            }
        }
        out
    }

    /// As linhas de DPS: a do personagem e a dos lacaios, as que passam de zero. Numa build de lacaio o PoB2 grava o
    /// DPS do personagem como 0 e o dos lacaios à parte; numa de ataque ou magia, só o do personagem.
    pub fn dps(&self) -> Vec<Dps> {
        let mut lines = Vec::new();
        if let Some(value) = self.player("CombinedDPS").filter(|v| *v > 0.0) {
            lines.push(Dps { value, minion: false });
        }
        if let Some(value) = self.minion("CombinedDPS").filter(|v| *v > 0.0) {
            lines.push(Dps { value, minion: true });
        }
        lines
    }
}

/// Os encaixes de um item e quantos estão vazios, como o PoB2 grava: a linha `Sockets: S S` e, para cada encaixe, uma
/// `Rune:` com o nome da runa (ou `None`).
fn sockets_in(text: &str) -> (u32, u32) {
    let values = |label: &'static str| text.lines().filter_map(move |line| line.trim().strip_prefix(label)).map(str::trim);
    let all = values("Sockets:").next().unwrap_or_default().chars().filter(|letter| *letter == 'S').count();
    let full = values("Rune:").filter(|rune| !rune.is_empty() && *rune != "None").count();
    (all as u32, all.saturating_sub(full) as u32)
}

/// Os itens equipados do conjunto ativo (`<ItemSet id=activeItemSet>`, ou as `<Slot>` direto em `<Items>`, no formato
/// antigo) e o conjunto de armas aberto. O texto de cada `<Item>` começa como o do PoB2: `Rarity: RARE`, o nome e, no raro
/// e no único, a base.
fn equipped(items: roxmltree::Node<'_, '_>) -> (Vec<Equipped>, u32) {
    let active = items.attribute("activeItemSet").unwrap_or("1");
    let sets: Vec<roxmltree::Node<'_, '_>> = items.children().filter(|node| node.has_tag_name("ItemSet")).collect();
    let set = sets.iter().find(|set| set.attribute("id") == Some(active)).or_else(|| sets.first()).copied();
    let slots = set.unwrap_or(items);
    let weapon_set = active_weapon_set(set, items);
    let texts: std::collections::HashMap<&str, &str> = items
        .children()
        .filter(|node| node.has_tag_name("Item"))
        .filter_map(|node| Some((node.attribute("id")?, node.text()?)))
        .collect();
    let mut out: Vec<Equipped> = Vec::new();
    for slot in slots.children().filter(|node| node.has_tag_name("Slot")) {
        let (Some(name), Some(id)) = (slot.attribute("name"), slot.attribute("itemId")) else { continue };
        let name = name.trim();
        let Some(text) = texts.get(id.trim()).copied() else { continue };
        let Some((item_name, base, rarity)) = item_head(text) else { continue };
        let (mods, implicit_count) = build_data::parse_item(text).map(|item| (item.mods, item.implicit_count)).unwrap_or_default();
        let (sockets, empty_sockets) = sockets_in(text);
        out.push(Equipped { slot: name.to_owned(), name: item_name, base, rarity, mods, implicit_count, sockets, empty_sockets });
    }
    (out, weapon_set)
}

/// O conjunto de armas aberto na aba Items (1, 2 ou 3). A 0.25.0 do PoB2 grava `weaponSet`, no `<ItemSet>` e no `<Items>`, e ganhou
/// o terceiro conjunto; até a 0.24.0 era `useSecondWeaponSet="true"` para o segundo.
fn active_weapon_set(set: Option<roxmltree::Node<'_, '_>>, items: roxmltree::Node<'_, '_>) -> u32 {
    let attr = |name: &str| set.and_then(|set| set.attribute(name)).or_else(|| items.attribute(name));
    match attr("weaponSet").and_then(|value| value.trim().parse::<u32>().ok()) {
        Some(number @ 1..=3) => number,
        _ if attr("useSecondWeaponSet") == Some("true") => 2,
        _ => 1,
    }
}

/// O nome do slot sem o sufixo do conjunto de armas, e o conjunto: `Weapon 1 Swap` é a `Weapon 1` do segundo, e
/// `Weapon 1 Set 3`, a do terceiro (0.25.0 do PoB2). Sem sufixo, o primeiro.
pub fn weapon_set_of(slot: &str) -> (&str, u32) {
    if let Some(main) = slot.strip_suffix(" Swap") {
        (main, 2)
    } else if let Some(main) = slot.strip_suffix(" Set 3") {
        (main, 3)
    } else {
        (slot, 1)
    }
}

/// O slot da arma no conjunto pedido, o contrário de [`weapon_set_of`]: a `Weapon 1` do segundo é a `Weapon 1 Swap`. Fora
/// das armas, o slot como veio.
pub fn slot_in_set(slot: &str, set: u32) -> String {
    match (is_weapon(slot), set) {
        (true, 2) => format!("{} Swap", weapon_set_of(slot).0),
        (true, 3) => format!("{} Set 3", weapon_set_of(slot).0),
        (true, _) => weapon_set_of(slot).0.to_owned(),
        _ => slot.to_owned(),
    }
}

/// O slot é uma das mãos, a única parte do personagem com mais de um conjunto.
pub fn is_weapon(slot: &str) -> bool {
    slot.starts_with("Weapon ")
}

/// O nome do slot na busca de upgrades: o [`slot_name`] e, nas armas, sempre com o conjunto (`Weapon 1 (I)`), porque ali o
/// jogador escolhe um dos dois.
pub fn slot_label(slot: &str, game: GameNames) -> String {
    let name = slot_name(slot, game);
    if is_weapon(slot) && weapon_set_of(slot).1 == 1 { format!("{name} ({})", set_numeral(1)) } else { name }
}

/// O número do conjunto de armas, como o jogo e o PoB2 o escrevem nos botões: `I`, `II`, `III`.
pub const fn set_numeral(set: u32) -> &'static str {
    match set {
        2 => "II",
        3 => "III",
        _ => "I",
    }
}

/// O nome, a base e a raridade no começo do texto de um item do PoB2.
fn item_head(text: &str) -> Option<(String, String, String)> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let rarity = lines.next()?.strip_prefix("Rarity:")?.trim().to_uppercase();
    let name = lines.next()?.to_owned();
    let base = match rarity.as_str() {
        "RARE" | "UNIQUE" | "RELIC" => lines.next().unwrap_or_default().to_owned(),
        "NORMAL" => name.strip_prefix("Superior ").unwrap_or(&name).to_owned(),
        _ => String::new(),
    };
    Some((name, base, rarity))
}

/// O PoB2 grava `None` na build sem ascendência.
fn no_none(ascendancy: String) -> String {
    if ascendancy.eq_ignore_ascii_case("none") {
        String::new()
    } else {
        ascendancy
    }
}

// ─────────────────────────── o que o motor devolve ───────────────────────────

/// Os números do personagem que o motor devolve, pela chave da saída do PoB2 (`build.calcsTab.mainOutput`). A mesma
/// lista vale para o resumo da build e para o antes/depois de um item.
///
/// As da regra do veredito (`pob::verdict`): `Missing<X>Resist` é quanto falta para o máximo daquela resistência (0 = no
/// máximo; `Modules/CalcDefence.lua`), e `Req<Atributo>` é o maior requisito de atributo entre os itens e gemas da
/// build, que o PoB2 só grava quando passa de zero (`Modules/CalcPerform.lua`).
pub const PLAYER_STATS: [&str; 22] = [
    "Life",
    "EnergyShield",
    "Mana",
    "Spirit",
    "TotalEHP",
    "Armour",
    "Evasion",
    "FireResist",
    "ColdResist",
    "LightningResist",
    "ChaosResist",
    "CombinedDPS",
    "MissingFireResist",
    "MissingColdResist",
    "MissingLightningResist",
    "MissingChaosResist",
    "Str",
    "Dex",
    "Int",
    "ReqStr",
    "ReqDex",
    "ReqInt",
];

/// Os números dos lacaios (`mainOutput.Minion`), quando a habilidade principal é de lacaio.
pub const MINION_STATS: [&str; 2] = ["CombinedDPS", "Life"];

/// Um conjunto de números da saída do PoB2. O que o PoB2 não calculou fica de fora (não vira zero).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Stats {
    pub player: BTreeMap<String, f64>,
    pub minion: BTreeMap<String, f64>,
}

impl Stats {
    pub fn get(&self, stat: &str, minion: bool) -> Option<f64> {
        if minion { self.minion.get(stat) } else { self.player.get(stat) }.copied()
    }
}

/// O item comparado, como o PoB2 o leu.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ItemInfo {
    pub name: String,
    pub base: String,
    /// A raridade como o PoB2 a guarda (`NORMAL`, `MAGIC`, `RARE`, `UNIQUE`, `RELIC`).
    pub rarity: String,
    /// Quantas linhas de modificador o PoB2 não reconheceu (ficaram fora da conta). Motor antigo, que não conta: 0.
    #[serde(default)]
    pub unread: u32,
}

/// O item num slot: os números da build com ele no lugar do que está lá.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotChange {
    /// O nome do slot no PoB2 (`Helmet`, `Ring 1`, `Weapon 1`, `Jewel 26725`).
    pub slot: String,
    /// O item que sairia do slot; `None` com o slot vazio.
    pub replacing: Option<String>,
    pub after: Stats,
}

/// O antes e depois de um item em cada slot onde ele cabe, pela conta do tooltip do PoB2.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Comparison {
    pub item: ItemInfo,
    /// A build como está (é o mesmo antes para todos os slots).
    pub before: Stats,
    /// Na ordem do PoB2; vazia quando o item não cabe em nenhum slot ativo.
    pub slots: Vec<SlotChange>,
}

impl Comparison {
    /// Quanto um número muda com o item num slot (`depois - antes`); `None` se o PoB2 não calculou um dos dois.
    pub fn delta(&self, slot: &SlotChange, stat: &str, minion: bool) -> Option<f64> {
        Some(slot.after.get(stat, minion)? - self.before.get(stat, minion)?)
    }
}

fn find(stats: &[(String, f64)], stat: &str) -> Option<f64> {
    stats.iter().find(|(name, _)| name == stat).map(|(_, value)| *value)
}

/// A versão do PoB2 no começo do `manifest.xml` (`<Version ... number="0.23.1" />`). Basta o começo do arquivo
/// ([`MANIFEST_HEAD_BYTES`]): aqui não se lê XML inteiro, só a primeira marca `<Version`.
pub fn manifest_version(head: &str) -> Option<String> {
    let tag = &head[head.find("<Version")?..];
    let tag = &tag[..tag.find('>')?];
    let start = tag.find("number=\"")? + "number=\"".len();
    let len = tag[start..].find('"')?;
    let number = tag[start..start + len].trim();
    let ok = !number.is_empty() && number.len() <= 32 && number.chars().all(|c| c.is_ascii_alphanumeric() || c == '.');
    ok.then(|| number.to_owned())
}

/// Um número inteiro com o separador de milhar da interface: `16.372` em português, `16,372` em inglês.
pub fn whole(value: f64, lang: UiLang) -> String {
    let rounded = value.round();
    let digits = format!("{:.0}", rounded.abs());
    let sep = match lang {
        UiLang::PtBr => '.',
        UiLang::En => ',',
    };
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(sep);
        }
        out.push(digit);
    }
    if rounded < 0.0 {
        out.insert(0, '-');
    }
    out
}

static FAIXA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d)\(([+-]?\d+(?:\.\d+)?)[-–—]([+-]?\d+(?:\.\d+)?)\)").expect("padrão fixo"));

/// O texto detalhado do jogo (o Ctrl+Alt+C, que o atalho copia) no formato do Ctrl+C comum, que é o que o PoB2 lê: sem
/// as linhas `{ Prefix Modifier ... }` e sem as faixas de cada número (`42(39-42)%` vira `42%`). O implícito, que no
/// texto detalhado vem só no cabeçalho, ganha o ` (implicit)` do Ctrl+C comum, senão o PoB2 o leria como explícito.
pub fn plain_item_text(text: &str) -> String {
    let mut out = Vec::new();
    let mut implicit = false;
    for line in text.replace('\r', "").lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('{') && trimmed.ends_with('}') {
            implicit = trimmed.contains("Implicit Modifier");
            continue;
        }
        if trimmed.starts_with("--------") {
            implicit = false;
            out.push(line.to_owned());
            continue;
        }
        let mut clean = FAIXA.replace_all(line, "$1").into_owned();
        if implicit && !clean.trim().is_empty() && !clean.contains("(implicit)") {
            clean.push_str(" (implicit)");
        }
        out.push(clean);
    }
    out.join("\n")
}

/// O nome do slot do PoB2 no idioma do jogo: `Helmet` ou `Elmo`, `Ring 2` ou `Anel 2`.
///
/// Em português, o singular das classes de item do jogo (`names-pt.json`, `classes`: Helmets = Elmos, Body Armours =
/// Peitorais, Rings = Anéis; Anel, Frasco e Patuá aparecem no singular nos próprios dados). Slot sem nome conferido (as
/// armas, as joias da árvore) fica como o PoB2 escreve.
pub fn slot_name(slot: &str, game: GameNames) -> String {
    // A mão do segundo ou do terceiro conjunto de armas: `Weapon 1 Swap` é um nome só do PoB2.
    if let (hand, set @ 2..) = weapon_set_of(slot) {
        return format!("{hand} ({})", set_numeral(set));
    }
    if game != GameNames::Pt {
        return slot.to_owned();
    }
    const NAMES: [(&str, &str); 9] = [
        ("Helmet", "Elmo"),
        ("Body Armour", "Peitoral"),
        ("Gloves", "Luvas"),
        ("Boots", "Botas"),
        ("Amulet", "Amuleto"),
        ("Belt", "Cinto"),
        ("Ring", "Anel"),
        ("Flask", "Frasco"),
        ("Charm", "Patuá"),
    ];
    for (en, pt) in NAMES {
        if slot == en {
            return pt.to_owned();
        }
        if let Some(number) = slot.strip_prefix(en).and_then(|rest| rest.strip_prefix(' ')) {
            if !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()) {
                return format!("{pt} {number}");
            }
        }
    }
    slot.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma build de lacaios no formato que o PoB2 0.23 grava (encurtada à mão: só o que o resumo lê, mais vizinhos que
    /// ele tem de ignorar).
    const LACAIOS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
	<Build level="96" ascendClassName="Infernalist" className="Witch" mainSocketGroup="12" targetVersion="0_1">
		<Spectre id="Metadata/Monsters/VaalMonsters/Living/VaalGuardMortarLiving"/>
		<PlayerStat stat="TotalDPS" value="0"/>
		<PlayerStat stat="CombinedDPS" value="0"/>
		<PlayerStat stat="TotalEHP" value="16371.602054926"/>
		<PlayerStat stat="Life" value="1854"/>
		<PlayerStat stat="EnergyShield" value="1798"/>
		<PlayerStat stat="FireResist" value="75"/>
		<PlayerStat stat="ChaosResist" value="54"/>
		<PlayerStat stat="Quebrado" value="nan"/>
		<PlayerStat stat="SemValor"/>
		<MinionStat stat="CombinedDPS" value="19326.599098214"/>
		<MinionStat stat="Life" value="12063"/>
	</Build>
	<Tree activeSpec="1"><Spec title="x"/></Tree>
	<Items activeItemSet="1"><Item id="1">Rarity: UNIQUE
Carrion Salvation
Ancestral Tiara</Item></Items>
</PathOfBuilding2>"#;

    #[test]
    fn o_texto_detalhado_vira_o_do_ctrl_c_comum() {
        let detalhado = "Item Class: Body Armours\nRarity: Rare\nPain Guardian\nSacramental Robe\n--------\n\
            Requires: Level 75, 84 (augmented) Int\n--------\n+25 to maximum Runic Ward (rune)\n--------\n\
            { Implicit Modifier — Energy Shield }\n20(20-25)% increased Energy Shield Recharge Rate\n--------\n\
            { Prefix Modifier \"Archon's\" (Tier: 2) — Energy Shield }\n+24(21-25) to maximum Energy Shield\n\
            Adds 3(2-4) to 7(6—8) Fire Damage\n-10(-12--8)% to Chaos Resistance";
        let comum = plain_item_text(detalhado);
        assert!(!comum.contains('{'), "{comum}");
        assert!(comum.contains("\n20% increased Energy Shield Recharge Rate (implicit)\n"), "{comum}");
        assert!(comum.contains("\n+24 to maximum Energy Shield\n"), "{comum}");
        assert!(comum.contains("\nAdds 3 to 7 Fire Damage\n"), "{comum}");
        assert!(comum.ends_with("\n-10% to Chaos Resistance"), "{comum}");
        assert!(comum.contains("+25 to maximum Runic Ward (rune)"));
        assert!(comum.contains("84 (augmented) Int"), "o que não é faixa fica");
        // A faixa de negativo a positivo leva o `+` no máximo.
        assert_eq!(plain_item_text("+20(-40-+40)% to Fire Resistance"), "+20% to Fire Resistance");
        assert_eq!(plain_item_text("-7(-40-+40)% to Cold Resistance"), "-7% to Cold Resistance");
        let ja_comum = "Item Class: Rings\nRarity: Rare\nX\nRuby Ring\n--------\n+10% to Fire Resistance (implicit)";
        assert_eq!(plain_item_text(ja_comum), ja_comum);
    }

    /// Com outra habilidade principal, só o DPS vem do motor: a vida, as resistências e os itens continuam os da build.
    #[test]
    fn o_dps_de_outra_habilidade_entra_no_resumo_salvo() {
        let xml = r#"<PathOfBuilding2><Build level="96" className="Druid" ascendClassName="Oracle">
            <PlayerStat stat="Life" value="1651"/><PlayerStat stat="CombinedDPS" value="38812"/>
            <PlayerStat stat="FireResist" value="76"/></Build></PathOfBuilding2>"#;
        let salvo = BuildSummary::parse(xml).unwrap();
        let mut stats = Stats::default();
        stats.player.insert("CombinedDPS".into(), 15976.0);
        stats.player.insert("Life".into(), 1.0);
        stats.minion.insert("CombinedDPS".into(), 700.0);
        let motor = BuildSummary::from_stats("", "", 0, &stats);
        let junto = salvo.with_dps(&motor);
        assert_eq!((junto.player("CombinedDPS"), junto.minion("CombinedDPS")), (Some(15976.0), Some(700.0)));
        assert_eq!((junto.player("Life"), junto.player("FireResist")), (Some(1651.0), Some(76.0)));
        assert_eq!((junto.class.as_str(), junto.level), ("Druid", 96));
        let sem_dano = salvo.with_dps(&BuildSummary::from_stats("", "", 0, &Stats::default()));
        assert!(sem_dano.dps().is_empty(), "a habilidade sem dano tira o DPS da faixa");
    }

    #[test]
    fn o_slot_segue_o_idioma_do_jogo() {
        assert_eq!(slot_name("Ring 2", GameNames::Pt), "Anel 2");
        assert_eq!(slot_name("Body Armour", GameNames::Pt), "Peitoral");
        assert_eq!(slot_name("Body Armour", GameNames::En), "Body Armour");
        assert_eq!(slot_name("Weapon 1", GameNames::Pt), "Weapon 1", "sem nome conferido, fica como o PoB2 escreve");
        assert_eq!(slot_name("Weapon 1 Swap", GameNames::Pt), "Weapon 1 (II)");
        assert_eq!(slot_name("Weapon 2 Set 3", GameNames::En), "Weapon 2 (III)");
        assert_eq!(slot_label("Weapon 1", GameNames::En), "Weapon 1 (I)", "na busca, o primeiro conjunto também se diz");
        assert_eq!(slot_label("Weapon 1 Swap", GameNames::En), "Weapon 1 (II)");
        assert_eq!(slot_label("Ring 2", GameNames::Pt), "Anel 2");
        assert_eq!(slot_name("Ringo", GameNames::Pt), "Ringo");
        assert_eq!(slot_name("Ring x", GameNames::Pt), "Ring x");
    }

    #[test]
    fn le_a_build_de_lacaios_como_o_pob2_grava() {
        let build = BuildSummary::parse(LACAIOS).unwrap();
        assert_eq!((build.class.as_str(), build.ascendancy.as_str(), build.level), ("Witch", "Infernalist", 96));
        assert_eq!(build.player("Life"), Some(1854.0));
        assert_eq!(build.player("EnergyShield"), Some(1798.0));
        assert_eq!(build.player("TotalEHP"), Some(16371.602054926));
        assert_eq!(build.player("ColdResist"), None, "o que o PoB2 não gravou não vira zero");
        assert_eq!(build.player("Quebrado"), None, "valor que não é número fica de fora");
        assert_eq!(build.player("SemValor"), None);
        assert_eq!(build.minion("Life"), Some(12063.0), "a vida dos lacaios não se mistura com a do personagem");
        assert_eq!(build.dps(), vec![Dps { value: 19326.599098214, minion: true }], "o DPS 0 do personagem some");
    }

    /// Os itens como o PoB2 0.23 grava (encurtado à mão da build de um druida): o texto do item antes dos
    /// `<ModRange>`, o conjunto ativo, slot vazio (`itemId="0"`) e o segundo conjunto de armas.
    const ITENS: &str = r#"<PathOfBuilding2><Build level="20" className="Druid"/>
	<Items useSecondWeaponSet="false" activeItemSet="2">
		<Item id="1">
			Rarity: RARE
Grim Spur
Braced Sabatons
Armour: 41
Sockets: S S
Rune: Body Rune
Rune: None
Implicits: 1
{enchant}{rune}+12% to Fire Resistance
{crafted}+30 to maximum Life
12% increased Movement Speed
Corrupted
			<ModRange id="1" range="0.5"/>
		</Item>
		<Item id="2">
			Rarity: MAGIC
Precise Lazuli Ring of Absorption
Item Level: 7
		</Item>
		<Item id="3">
			Rarity: UNIQUE
Prism of Belief
Diamond
		</Item>
		<Item id="4">
			Rarity: NORMAL
Superior Rope Belt
		</Item>
		<Item id="5">Rarity: RARE
Woe Branch
Gnarled Staff</Item>
		<Item id="6">Rarity: RARE
Spare Branch
Crude Bow</Item>
		<ItemSet id="1" title="Outro"><Slot name="Boots" itemId="3"/></ItemSet>
		<ItemSet id="2" useSecondWeaponSet="true" title="Default">
			<Slot itemPbURL="" name="Boots" itemId="1"/>
			<Slot itemPbURL="" name="Ring 1" itemId="2"/>
			<Slot itemPbURL="" name="Ring 2" itemId="0"/>
			<Slot itemPbURL="" name="Belt" itemId="4"/>
			<Slot itemPbURL="" name="Weapon 1" itemId="5"/>
			<Slot itemPbURL="" name="Weapon 1 Swap" itemId="6"/>
			<Slot itemPbURL="" name="Amulet" itemId="99"/>
		</ItemSet>
	</Items></PathOfBuilding2>"#;

    #[test]
    fn le_os_itens_equipados_do_conjunto_ativo() {
        let build = BuildSummary::parse(ITENS).unwrap();
        let botas = build.item("Boots").unwrap();
        assert_eq!((botas.name.as_str(), botas.base.as_str(), botas.rarity.as_str()), ("Grim Spur", "Braced Sabatons", "RARE"));
        assert_eq!(
            botas.mods,
            ["+12% to Fire Resistance", "+30 to maximum Life", "12% increased Movement Speed"],
            "as linhas de modificador, sem as marcas do PoB2, sem a armadura nem o Corrupted"
        );
        assert_eq!(botas.implicit_count, 1, "a runa conta como implícito, como o PoB2 grava");
        let anel = build.item("Ring 1").unwrap();
        assert_eq!((botas.sockets, botas.empty_sockets, anel.sockets), (2, 1, 0), "os encaixes, e o que está sem runa");
        assert_eq!((anel.name.as_str(), anel.base.as_str()), ("Precise Lazuli Ring of Absorption", ""), "o mágico não tem base à parte");
        assert_eq!(build.item("Ring 2"), None, "itemId 0 é slot vazio");
        assert_eq!(build.item("Amulet"), None, "item que não existe fica de fora");
        assert_eq!(build.item("Belt").unwrap().base, "Rope Belt", "o Superior do item comum sai da base");
        assert_eq!(build.item("Weapon 1").unwrap().name, "Woe Branch", "cada conjunto de armas com o item dele");
        assert_eq!(build.item("Weapon 1 Swap").unwrap().name, "Spare Branch");
        assert_eq!(build.weapon_set(None), 2, "o segundo está aberto no PoB2");
        assert_eq!(build.weapon_sets(), 1..=2);
        // A 0.25.0 do PoB2 grava o número do conjunto (`weaponSet`) e tem o terceiro, com a mão `Weapon 1 Set 3`.
        let mao = |atributo: &str| {
            let xml = ITENS
                .replace("useSecondWeaponSet=\"true\"", atributo)
                .replace("<Slot itemPbURL=\"\" name=\"Amulet\" itemId=\"99\"/>", "<Slot name=\"Weapon 1 Set 3\" itemId=\"3\"/>");
            let build = BuildSummary::parse(&xml).unwrap();
            assert_eq!(build.weapon_sets(), 1..=3, "a build tem arma no terceiro");
            build.item(&slot_in_set("Weapon 1", build.weapon_set(None))).map(|item| item.name.clone())
        };
        assert_eq!(mao("weaponSet=\"1\"").as_deref(), Some("Woe Branch"));
        assert_eq!(mao("weaponSet=\"2\"").as_deref(), Some("Spare Branch"));
        assert_eq!(mao("weaponSet=\"3\"").as_deref(), Some("Prism of Belief"), "o item que está na mão do terceiro conjunto");
        assert_eq!(mao("weaponSet=\"9\" useSecondWeaponSet=\"true\"").as_deref(), Some("Spare Branch"), "número estranho: vale o jeito antigo");
        assert_eq!(mao("").as_deref(), Some("Woe Branch"), "sem nada, o primeiro");
        assert_eq!(weapon_set_of("Weapon 2 Set 3"), ("Weapon 2", 3));
        assert_eq!(weapon_set_of("Ring 1"), ("Ring 1", 1));
        for (slot, set, nome) in [
            ("Weapon 1", 1, "Weapon 1"),
            ("Weapon 2", 2, "Weapon 2 Swap"),
            ("Weapon 1 Swap", 3, "Weapon 1 Set 3"),
            ("Weapon 2 Set 3", 1, "Weapon 2"),
            ("Ring 1", 2, "Ring 1"),
        ] {
            assert_eq!(slot_in_set(slot, set), nome, "{slot} no {}", set_numeral(set));
        }
        let lacaios = BuildSummary::parse(LACAIOS).unwrap();
        assert_eq!(lacaios.item("Helmet"), None, "sem ItemSet nem Slot, nenhum equipado");
        let antigo = r#"<PathOfBuilding2><Build/><Items activeItemSet="1"><Item id="7">Rarity: UNIQUE
Carrion Salvation
Ancestral Tiara</Item><Slot name="Helmet" itemId="7"/></Items></PathOfBuilding2>"#;
        assert_eq!(BuildSummary::parse(antigo).unwrap().item("Helmet").unwrap().base, "Ancestral Tiara", "formato antigo");
    }

    /// O nome que o motor devolve para o item que sai (o do PoB2) acha o item da build salva, para o Comparar mostrar o
    /// lado Sai inteiro: no raro e no único, "Título, Base".
    #[test]
    fn o_nome_que_o_pob2_da_ao_item_acha_o_da_build() {
        let build = BuildSummary::parse(ITENS).unwrap();
        let botas = build.item("Boots").unwrap();
        assert!(botas.is_pob_item("Grim Spur, Braced Sabatons"), "o raro, como o PoB2 o chama");
        assert!(botas.is_pob_item("Grim Spur"), "só o título também serve");
        assert!(!botas.is_pob_item("Grim Spur, Crude Bow"), "outra base é outro item");
        assert!(!botas.is_pob_item("Woe Branch, Braced Sabatons"), "outro título é outro item");
        assert!(!botas.is_pob_item("Grim Spur Braced Sabatons"), "sem a vírgula, não");
        assert!(build.item("Weapon 1 Swap").unwrap().is_pob_item("Spare Branch, Crude Bow"));
        let item = |name: &str, base: &str, rarity: &str| Equipped {
            name: name.into(),
            base: base.into(),
            rarity: rarity.into(),
            ..Default::default()
        };
        assert!(item("Prism of Belief", "Diamond", "UNIQUE").is_pob_item("Prism of Belief, Diamond"), "o único também");
        let anel = build.item("Ring 1").unwrap();
        assert!(anel.is_pob_item("Precise Lazuli Ring of Absorption"), "o mágico pelo nome inteiro");
        assert!(!anel.is_pob_item("Precise Lazuli Ring of Absorption, "), "o mágico não tem base à parte");
        let cinto = build.item("Belt").unwrap();
        assert!(cinto.is_pob_item("Superior Rope Belt"), "o comum com o Superior, como o PoB2 o chama");
        assert!(!cinto.is_pob_item("Superior Rope Belt, Rope Belt"), "o comum não ganha a base no nome");

        // O elmo de uma build da 1.0 (base Runeforged), o caso que deixava o lado Sai só com o nome.
        let xml = r#"<PathOfBuilding2><Build/><Items activeItemSet="1"><Item id="1">Rarity: RARE
Hate Guardian
Runeforged Leatherbound Hood
Evasion: 322
Sockets: S
Rune: Greater Storm Rune
Implicits: 2
{enchant}{rune}Bonded: +20 to maximum Life
{enchant}{rune}Bonded: +20 to maximum Mana
+31% to Cold Resistance</Item><ItemSet id="1"><Slot name="Helmet" itemId="1"/></ItemSet></Items></PathOfBuilding2>"#;
        let elmo = BuildSummary::parse(xml).unwrap();
        let elmo = elmo.item("Helmet").unwrap();
        assert!(elmo.is_pob_item("Hate Guardian, Runeforged Leatherbound Hood"));
        assert_eq!(elmo.mods.len(), 3, "com as linhas que o lado Sai mostra");

        // O PoB2 tira da base o trecho entre parênteses.
        let joia = item("Nome", "Foo Bar (Baz)", "RARE");
        assert!(joia.is_pob_item("Nome, Foo Bar"));
        assert!(!joia.is_pob_item("Nome, Foo Bar (Baz)"));
        assert_eq!(without_parens("Foo ()"), "Foo ()", "parênteses vazios ficam, como no PoB2");
    }

    #[test]
    fn a_resistencia_diz_quanto_falta_para_o_maximo() {
        let xml = r#"<PathOfBuilding2><Build>
            <PlayerStat stat="FireResist" value="75"/><PlayerStat stat="FireResistOverCap" value="12"/>
            <PlayerStat stat="ColdResist" value="68"/><PlayerStat stat="ColdResistOverCap" value="0"/>
            <PlayerStat stat="LightningResist" value="-30"/>
            <PlayerStat stat="ChaosResist" value="75"/><PlayerStat stat="ChaosResistOverCap" value="0"/>
            </Build></PathOfBuilding2>"#;
        let build = BuildSummary::parse(xml).unwrap();
        assert_eq!(build.resist("FireResist"), Some(Resist { value: 75.0, missing: 0.0 }));
        assert_eq!(build.resist("ColdResist"), Some(Resist { value: 68.0, missing: 7.0 }));
        assert_eq!(build.resist("LightningResist"), Some(Resist { value: -30.0, missing: 105.0 }));
        assert_eq!(build.resist("ChaosResist").unwrap().missing, 0.0, "no máximo exato, sem passar");
        assert_eq!(build.resist("Quebrado"), None);
    }

    #[test]
    fn build_de_ataque_tem_so_o_dps_do_personagem() {
        let xml = r#"<PathOfBuilding2><Build level="80" className="Mercenary" ascendClassName="None">
            <PlayerStat stat="CombinedDPS" value="250000.5"/></Build></PathOfBuilding2>"#;
        let build = BuildSummary::parse(xml).unwrap();
        assert_eq!(build.ascendancy, "", "o None do PoB2 vira sem ascendência");
        assert_eq!(build.dps(), vec![Dps { value: 250000.5, minion: false }]);
    }

    #[test]
    fn recusa_o_que_nao_e_build() {
        assert_eq!(BuildSummary::parse("não é xml"), Err(BuildError::NotXml));
        assert_eq!(BuildSummary::parse("<PathOfBuilding2><Build"), Err(BuildError::NotXml), "cortado no meio");
        assert_eq!(BuildSummary::parse("<config><Build/></config>"), Err(BuildError::NotPob));
        assert_eq!(BuildSummary::parse("<PathOfBuilding2><Tree/></PathOfBuilding2>"), Err(BuildError::NotPob));
        let ok = BuildSummary::parse("<PathOfBuilding><Build className=\"Witch\"/></PathOfBuilding>").unwrap();
        assert_eq!((ok.class.as_str(), ok.level), ("Witch", 0), "a raiz do PoB 1 também serve; nível sem número é 0");
        // Montado numa cópia só: com o `repeat` dentro de um `format!`, as cópias de 20 MB levavam o teste a 80 MB de
        // memória (medido no Windows em 10/12/2026).
        let (abre, fecha) = ("<PathOfBuilding2>", "</PathOfBuilding2>");
        let mut enorme = vec![b' '; abre.len() + MAX_BUILD_BYTES as usize + fecha.len()];
        enorme[..abre.len()].copy_from_slice(abre.as_bytes());
        let fim = enorme.len() - fecha.len();
        enorme[fim..].copy_from_slice(fecha.as_bytes());
        let enorme = String::from_utf8(enorme).expect("só ASCII");
        assert_eq!(BuildSummary::parse(&enorme), Err(BuildError::TooBig));
    }

    #[test]
    fn o_resumo_do_motor_e_o_antes_depois() {
        let mut stats = Stats::default();
        stats.player.insert("Life".into(), 1854.0);
        stats.player.insert("CombinedDPS".into(), 0.0);
        stats.minion.insert("CombinedDPS".into(), 19326.6);
        let build = BuildSummary::from_stats(" Witch ", "None", 96, &stats);
        assert_eq!((build.class.as_str(), build.ascendancy.as_str(), build.level), ("Witch", "", 96));
        assert_eq!(build.player("Life"), Some(1854.0));
        assert_eq!(build.dps(), vec![Dps { value: 19326.6, minion: true }]);

        let mut after = stats.clone();
        after.player.insert("Life".into(), 1974.0);
        after.minion.remove("CombinedDPS");
        let slot = SlotChange { slot: "Helmet".into(), replacing: Some("Old Helm".into()), after };
        let comparison = Comparison { item: ItemInfo::default(), before: stats, slots: vec![slot.clone()] };
        assert_eq!(comparison.delta(&slot, "Life", false), Some(120.0));
        assert_eq!(comparison.delta(&slot, "CombinedDPS", true), None, "sem o número depois, sem diferença");
        assert_eq!(comparison.delta(&slot, "Mana", false), None);
        // O que vai pelo processo do motor volta igual.
        let json = serde_json::to_string(&comparison).unwrap();
        assert_eq!(serde_json::from_str::<Comparison>(&json).unwrap(), comparison);
        let json = serde_json::to_string(&build).unwrap();
        assert_eq!(serde_json::from_str::<BuildSummary>(&json).unwrap(), build);
    }

    #[test]
    fn a_versao_vem_da_primeira_marca_version_do_manifesto() {
        let head = "<?xml version='1.0' encoding='UTF-8'?>\n<PoBVersion>\n\t<Version branch=\"master\" \
                    platform=\"linux\" number=\"0.23.1\" />\n\t<Source part=\"default\" url=\"https://x/\" />";
        assert_eq!(manifest_version(head).as_deref(), Some("0.23.1"));
        assert_eq!(manifest_version("<PoBVersion><Source number=\"1\"/>"), None, "sem a marca Version");
        assert_eq!(manifest_version("<Version branch=\"x\" />"), None, "sem número");
        assert_eq!(manifest_version("<Version number=\"0.1\""), None, "marca cortada");
        assert_eq!(manifest_version("<Version number=\"<script>\" />"), None, "só letras, números e pontos");
    }

    #[test]
    fn milhar_com_o_separador_da_interface() {
        assert_eq!(whole(16371.602054926, UiLang::PtBr), "16.372");
        assert_eq!(whole(16371.602054926, UiLang::En), "16,372");
        assert_eq!(whole(250000.5, UiLang::PtBr), "250.001");
        assert_eq!(whole(1854.0, UiLang::En), "1,854");
        assert_eq!(whole(999.4, UiLang::PtBr), "999");
        assert_eq!(whole(75.0, UiLang::PtBr), "75");
        assert_eq!(whole(0.0, UiLang::En), "0");
        assert_eq!(whole(-1234.0, UiLang::PtBr), "-1.234");
        assert_eq!(whole(1_234_567.0, UiLang::En), "1,234,567");
    }
}
