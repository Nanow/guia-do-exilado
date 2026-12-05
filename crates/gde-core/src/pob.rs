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
    /// também aceitava; o resto do arquivo (árvore, itens, notas) não é olhado.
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
        Ok(Self {
            class: attr("className"),
            ascendancy: no_none(ascendancy),
            level: attr("level").parse().unwrap_or(0),
            player: stats("PlayerStat"),
            minion: stats("MinionStat"),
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
        }
    }

    /// Um número do personagem, pela chave do PoB2 (`Life`, `EnergyShield`, `TotalEHP`, `FireResist`...).
    pub fn player(&self, stat: &str) -> Option<f64> {
        find(&self.player, stat)
    }

    /// Um número dos lacaios, quando a habilidade principal é de lacaio.
    pub fn minion(&self, stat: &str) -> Option<f64> {
        find(&self.minion, stat)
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
/// As da regra do veredito (`pob_verdict`): `Missing<X>Resist` é quanto falta para o máximo daquela resistência (0 = no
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
    LazyLock::new(|| Regex::new(r"(\d)\((-?\d+(?:\.\d+)?)[-–—](-?\d+(?:\.\d+)?)\)").expect("padrão fixo"));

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
        let ja_comum = "Item Class: Rings\nRarity: Rare\nX\nRuby Ring\n--------\n+10% to Fire Resistance (implicit)";
        assert_eq!(plain_item_text(ja_comum), ja_comum);
    }

    #[test]
    fn o_slot_segue_o_idioma_do_jogo() {
        assert_eq!(slot_name("Ring 2", GameNames::Pt), "Anel 2");
        assert_eq!(slot_name("Body Armour", GameNames::Pt), "Peitoral");
        assert_eq!(slot_name("Body Armour", GameNames::En), "Body Armour");
        assert_eq!(slot_name("Weapon 1", GameNames::Pt), "Weapon 1", "sem nome conferido, fica como o PoB2 escreve");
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
        let enorme = format!("<PathOfBuilding2>{}</PathOfBuilding2>", " ".repeat(MAX_BUILD_BYTES as usize));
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
