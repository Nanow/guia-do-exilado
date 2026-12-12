//! A build inteira de um `.xml` do PoB2: os conjuntos de gemas, as árvores, os conjuntos de itens e as notas.
//!
//! O [`super::BuildSummary`] lê só o resumo e o conjunto de itens ativo, que é o que o comparador usa. A "Minha build"
//! (`crate::follow`) precisa de tudo: cada conjunto vira uma etapa. Porte do `pob-build-data.cjs` do `upstream` (MIT),
//! lido pelo `roxmltree` em vez de expressões regulares; as regras (o que é suporte, o que é linha de modificador, as
//! cores das notas) são as dele.
//!
//! Também decodifica o **código** do PoB2 (o texto que o botão "Share" copia): base64 de URL com zlib dentro.

use base64::Engine as _;

use super::{BuildError, MAX_BUILD_BYTES};

/// O cabeçalho da build: classe, ascendência, nível e a versão do jogo para a qual ela foi feita.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BuildMeta {
    pub class: String,
    /// Vazia quando a build não tem (o PoB2 grava `None`).
    pub ascendancy: String,
    pub level: u32,
    pub target_version: String,
}

/// Uma gema de um grupo, como o PoB2 a grava.
#[derive(Debug, Clone, PartialEq)]
pub struct PobGem {
    /// O nome da gema em inglês (`nameSpec`).
    pub name: String,
    pub support: bool,
    pub enabled: bool,
    pub level: Option<u32>,
    /// O id do jogo (`Metadata/Items/Gems/SkillGemFireball`); vazio em build antiga.
    pub gem_id: String,
}

/// Um grupo de gemas (um `<Skill>` do PoB2): a habilidade e os suportes ligados a ela.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillGroup {
    pub label: String,
    /// Desligado no PoB2: uma alternativa que o autor deixou ali, não algo que o personagem usa.
    pub enabled: bool,
    pub slot: String,
    /// Habilidade dada por item ou passiva, que o jogador não encaixa (o PoB2 grava de onde vem).
    pub source: String,
    pub gems: Vec<PobGem>,
}

/// Um conjunto de gemas (`<SkillSet>`); a build antiga, sem conjuntos, vira o conjunto 1.
#[derive(Debug, Clone, PartialEq)]
pub struct SkillSet {
    pub id: u32,
    pub title: String,
    pub active: bool,
    pub groups: Vec<SkillGroup>,
}

/// Uma árvore de passivas (`<Spec>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeSpec {
    /// A posição na lista, a partir de 1 (o PoB2 não grava id na árvore).
    pub id: u32,
    pub title: String,
    pub active: bool,
    /// A versão da árvore (`0_3`), a pasta do `TreeData` que a desenha.
    pub tree_version: String,
    pub class_id: i64,
    pub ascend_class_id: i64,
    /// Os nós escolhidos, pelo id do `tree.json`.
    pub nodes: Vec<u32>,
}

/// Um item da build: o nome, a base, a raridade e as linhas de modificador.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PobItem {
    pub name: String,
    pub base: String,
    /// Em minúsculas (`rare`, `unique`, `magic`, `normal`, `relic`).
    pub rarity: String,
    /// Implícitos primeiro, depois os explícitos, sem as marcas `{crafted}` do PoB2.
    pub mods: Vec<String>,
    /// Quantas das primeiras linhas de `mods` são implícitas.
    pub implicit_count: usize,
}

/// Um conjunto de itens (`<ItemSet>`): cada slot e o id do item que está nele.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSet {
    pub id: u32,
    pub title: String,
    pub active: bool,
    /// Na ordem do arquivo. Os slots de troca de arma (`Weapon 1 Swap` e, da 0.25.0 do PoB2, `Weapon 1 Set 3`) ficam de
    /// fora.
    pub slots: Vec<(String, u32)>,
}

/// Todos os itens da build e os conjuntos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemsData {
    pub sets: Vec<ItemSet>,
    /// Pelo id do `<Item>`.
    pub by_id: Vec<(u32, PobItem)>,
}

impl ItemsData {
    /// O item pelo id.
    pub fn item(&self, id: u32) -> Option<&PobItem> {
        self.by_id.iter().find(|(item_id, _)| *item_id == id).map(|(_, item)| item)
    }
}

/// A build inteira.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuildData {
    pub meta: BuildMeta,
    pub skill_sets: Vec<SkillSet>,
    pub tree_specs: Vec<TreeSpec>,
    pub items: ItemsData,
    pub notes: String,
}

impl BuildData {
    /// Lê o `.xml` (ou o texto que o código decodificado dá). Aceita a raiz do PoB2 e a do PoB 1, como o resumo.
    pub fn parse(xml: &str) -> Result<Self, BuildError> {
        if xml.len() as u64 > MAX_BUILD_BYTES {
            return Err(BuildError::TooBig);
        }
        let doc = roxmltree::Document::parse(xml).map_err(|_| BuildError::NotXml)?;
        let root = doc.root_element();
        if !matches!(root.tag_name().name(), "PathOfBuilding2" | "PathOfBuilding") {
            return Err(BuildError::NotPob);
        }
        let child = |tag: &str| root.children().find(|node| node.has_tag_name(tag));
        let build = child("Build").ok_or(BuildError::NotPob)?;
        let attr = |name: &str| build.attribute(name).unwrap_or("").trim().to_owned();
        let ascendancy = attr("ascendClassName");
        Ok(Self {
            meta: BuildMeta {
                class: attr("className"),
                ascendancy: if ascendancy.eq_ignore_ascii_case("none") { String::new() } else { ascendancy },
                level: attr("level").parse().unwrap_or(0),
                target_version: attr("targetVersion"),
            },
            skill_sets: child("Skills").map(skill_sets).unwrap_or_default(),
            tree_specs: child("Tree").map(tree_specs).unwrap_or_default(),
            items: child("Items").map(items_data).unwrap_or_default(),
            notes: child("Notes").map(|node| clean_notes(&all_text(node))).unwrap_or_default(),
        })
    }
}

/// O texto de um nó com o dos filhos (o `<Item>` do PoB2 mistura texto e `<ModRange/>`).
fn all_text(node: roxmltree::Node<'_, '_>) -> String {
    node.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect()
}

fn number<T: std::str::FromStr>(node: roxmltree::Node<'_, '_>, name: &str) -> Option<T> {
    node.attribute(name).map(str::trim).filter(|v| !v.is_empty() && *v != "nil").and_then(|v| v.parse().ok())
}

fn gem(node: roxmltree::Node<'_, '_>) -> PobGem {
    let gem_id = node.attribute("gemId").unwrap_or("").to_owned();
    let skill_id = node.attribute("skillId").unwrap_or("");
    PobGem {
        name: node.attribute("nameSpec").unwrap_or("").trim().to_owned(),
        support: gem_id.to_ascii_lowercase().contains("supportgem") || skill_id.starts_with("Support"),
        enabled: node.attribute("enabled").is_none_or(|v| v == "true"),
        level: number(node, "level"),
        gem_id,
    }
}

fn group(node: roxmltree::Node<'_, '_>) -> SkillGroup {
    let text = |name: &str| node.attribute(name).unwrap_or("").to_owned();
    SkillGroup {
        label: text("label"),
        enabled: node.attribute("enabled") == Some("true") || node.attribute("active") == Some("true"),
        slot: text("slot"),
        source: text("source"),
        gems: node.children().filter(|n| n.has_tag_name("Gem")).map(gem).collect(),
    }
}

fn skill_sets(skills: roxmltree::Node<'_, '_>) -> Vec<SkillSet> {
    let active: u32 = number(skills, "activeSkillSet").unwrap_or(1);
    let sets: Vec<_> = skills.children().filter(|n| n.has_tag_name("SkillSet")).collect();
    let groups = |node: roxmltree::Node<'_, '_>| node.children().filter(|n| n.has_tag_name("Skill")).map(group).collect();
    if sets.is_empty() {
        // Build de antes dos conjuntos: os `<Skill>` direto em `<Skills>`.
        return vec![SkillSet { id: 1, title: String::new(), active: true, groups: groups(skills) }];
    }
    sets.iter()
        .enumerate()
        .map(|(index, set)| {
            let id = number(*set, "id").unwrap_or(index as u32 + 1);
            SkillSet { id, title: set.attribute("title").unwrap_or("").to_owned(), active: id == active, groups: groups(*set) }
        })
        .collect()
}

fn tree_specs(tree: roxmltree::Node<'_, '_>) -> Vec<TreeSpec> {
    let active: u32 = number(tree, "activeSpec").unwrap_or(1);
    tree.children()
        .filter(|n| n.has_tag_name("Spec"))
        .enumerate()
        .map(|(index, spec)| {
            let id = index as u32 + 1;
            TreeSpec {
                id,
                title: spec.attribute("title").unwrap_or("").to_owned(),
                active: id == active,
                tree_version: spec.attribute("treeVersion").unwrap_or("").to_owned(),
                class_id: number(spec, "classId").unwrap_or(0),
                ascend_class_id: number(spec, "ascendClassId").unwrap_or(0),
                nodes: spec
                    .attribute("nodes")
                    .unwrap_or("")
                    .split(',')
                    .filter_map(|n| n.trim().parse::<u32>().ok())
                    .filter(|n| *n > 0)
                    .collect(),
            }
        })
        .collect()
}

fn items_data(items: roxmltree::Node<'_, '_>) -> ItemsData {
    let by_id = items
        .children()
        .filter(|n| n.has_tag_name("Item"))
        .filter_map(|node| {
            let id: u32 = number(node, "id").filter(|id| *id > 0)?;
            Some((id, parse_item(&all_text(node))?))
        })
        .collect();
    let active: u32 = number(items, "activeItemSet").unwrap_or(1);
    let sets = items
        .children()
        .filter(|n| n.has_tag_name("ItemSet"))
        .enumerate()
        .map(|(index, set)| {
            let id = number(set, "id").unwrap_or(index as u32 + 1);
            let slots = set
                .children()
                .filter(|n| n.has_tag_name("Slot"))
                .filter_map(|slot| {
                    let name = slot.attribute("name")?.trim();
                    let item: u32 = number(slot, "itemId").filter(|id| *id > 0)?;
                    let swap = name.to_ascii_lowercase().contains("swap") || super::weapon_set_of(name).1 != 1;
                    (!name.is_empty() && !swap).then(|| (name.to_owned(), item))
                })
                .collect();
            ItemSet { id, title: set.attribute("title").unwrap_or("").to_owned(), active: id == active, slots }
        })
        .collect();
    ItemsData { sets, by_id }
}

/// Linhas que o PoB2 escreve sobre o item, não modificadores (a lista do `upstream`).
const ITEM_META: &[&str] = &[
    "unique id",
    "item level",
    "quality",
    "levelreq",
    "level",
    "sockets",
    "rune",
    "limited to",
    "radius",
    "requires",
    "implicits",
    "armour",
    "evasion",
    "evasion rating",
    "energy shield",
    "ward",
    "spirit",
    "block",
    "charm slots",
    "catalyst",
    "catalystquality",
    "talisman tier",
    "has alt variant",
    "selected variant",
    "variant",
    "league",
    "source",
    "prefix",
    "suffix",
    "crafted",
    "note",
    "item class",
    "armourbasepercentile",
    "evasionbasepercentile",
    "energyshieldbasepercentile",
];

/// Marcas sozinhas na linha, que não são modificador.
const ITEM_FLAGS: &[&str] = &[
    "corrupted",
    "mirrored",
    "fractured item",
    "synthesised item",
    "sanctified",
    "unidentified",
    "split",
    "desecrated",
];

/// `Quality: +20%`, `Item Level: 82`, `Has Alt Variant Two: true`: a palavra da lista, qualquer coisa sem dois-pontos
/// e então os dois-pontos.
fn is_meta(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    let Some(colon) = lower.find(':') else { return false };
    let head = &lower[..colon];
    ITEM_META.iter().any(|word| {
        head.strip_prefix(word).is_some_and(|rest| rest.is_empty() || !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_'))
    })
}

fn is_flag(line: &str) -> bool {
    ITEM_FLAGS.iter().any(|flag| line.eq_ignore_ascii_case(flag))
}

/// Tira as marcas do começo da linha (`{crafted}`, `{tags:fire}{range:0.5}`).
fn strip_mod_tags(line: &str) -> &str {
    let mut rest = line.trim_start();
    while let Some(after) = rest.strip_prefix('{') {
        match after.find('}') {
            Some(end) => rest = after[end + 1..].trim_start(),
            None => break,
        }
    }
    rest.trim()
}

/// Decodifica as entidades que sobram no texto (o `roxmltree` já decodifica as do XML; o PoB2 às vezes grava
/// `&apos;` dentro do texto que já era texto).
fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    text.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

/// O texto de um `<Item>` do PoB2: `Rarity: RARE`, o nome, a base (raro e único) e as linhas.
pub fn parse_item(text: &str) -> Option<PobItem> {
    let text = decode_entities(text);
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let rarity = lines.first()?.strip_prefix("Rarity:").or_else(|| lines.first()?.strip_prefix("rarity:"))?;
    let rarity = rarity.split_whitespace().next().unwrap_or("").to_lowercase();
    let mut at = 1;
    let name = lines.get(at).copied().unwrap_or("").to_owned();
    at += 1;
    let two_lines = matches!(rarity.as_str(), "rare" | "unique" | "relic")
        && lines.get(at).is_some_and(|line| !is_meta(line) && !is_flag(line));
    let base = if two_lines {
        at += 1;
        lines[at - 1].to_owned()
    } else {
        name.clone()
    };
    let mut implicits = 0usize;
    let mut mods = Vec::new();
    for line in lines.iter().skip(at) {
        if let Some(count) = line.strip_prefix("Implicits:") {
            implicits = count.trim().parse().unwrap_or(0);
        } else if !is_meta(line) && !is_flag(line) && !line.chars().all(|c| c == '-') {
            // A linha "--------" separa as partes do item copiado do jogo: não é modificador.
            let clean = strip_mod_tags(line);
            if !clean.is_empty() {
                mods.push(clean.to_owned());
            }
        }
    }
    Some(PobItem { name, base, rarity, implicit_count: implicits.min(mods.len()), mods })
}

/// As notas sem as cores do PoB2 (`^1`, `^xFF0000`), sem espaço no fim das linhas e sem mais de uma linha em branco
/// seguida.
pub fn clean_notes(text: &str) -> String {
    let text = decode_entities(text).replace("\r\n", "\n");
    let mut plain = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '^' {
            plain.push(c);
            continue;
        }
        match chars.peek().copied() {
            Some(d) if d.is_ascii_digit() => {
                chars.next();
            }
            Some('x' | 'X') => {
                let rest: String = chars.clone().skip(1).take(6).collect();
                if rest.len() == 6 && rest.chars().all(|h| h.is_ascii_hexdigit()) {
                    for _ in 0..7 {
                        chars.next();
                    }
                } else {
                    plain.push(c);
                }
            }
            _ => plain.push(c),
        }
    }
    let mut out = String::new();
    let mut blank = 0;
    for line in plain.split('\n').map(str::trim_end) {
        if line.trim().is_empty() {
            blank += 1;
            continue;
        }
        if !out.is_empty() {
            out.push_str(if blank > 0 { "\n\n" } else { "\n" });
        }
        blank = 0;
        out.push_str(line);
    }
    out
}

/// Por que um código do PoB2 não virou build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeError {
    /// Não é base64 ou o zlib dentro está quebrado.
    Invalid,
    /// Descompactado, passaria de [`MAX_BUILD_BYTES`].
    TooBig,
}

/// O XML de um código do PoB2: base64 de URL (`-` e `_`, com ou sem `=`) e zlib. Aceita também o base64 comum (`+` e
/// `/`) e espaços ou quebras de linha no meio, que aparecem quando o código passa por um chat.
pub fn decode_pob_code(code: &str) -> Result<String, CodeError> {
    let compact: String = code
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| match c {
            '+' => '-',
            '/' => '_',
            other => other,
        })
        .collect();
    let compact = compact.trim_end_matches('=');
    if compact.is_empty() || !compact.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(CodeError::Invalid);
    }
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(compact).map_err(|_| CodeError::Invalid)?;
    let limit = MAX_BUILD_BYTES as usize;
    let xml = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes, limit).map_err(|err| {
        if matches!(err.status, miniz_oxide::inflate::TINFLStatus::HasMoreOutput) {
            CodeError::TooBig
        } else {
            CodeError::Invalid
        }
    })?;
    String::from_utf8(xml).map_err(|_| CodeError::Invalid)
}

/// O código do PoB2 de um XML (o contrário de [`decode_pob_code`]), para os testes e para quem precisar copiar a build.
pub fn encode_pob_code(xml: &str) -> String {
    let packed = miniz_oxide::deflate::compress_to_vec_zlib(xml.as_bytes(), 6);
    base64::engine::general_purpose::URL_SAFE.encode(packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) const XML: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<PathOfBuilding2>
  <Build level="62" targetVersion="0_1" className="Ranger" ascendClassName="Deadeye" mainSocketGroup="1"/>
  <Skills activeSkillSet="2" defaultGemLevel="normalMaximum">
    <SkillSet id="1" title="Act 1">
      <Skill enabled="true" slot="" label="" mainActiveSkill="1">
        <Gem nameSpec="Lightning Arrow" gemId="Metadata/Items/Gems/SkillGemLightningArrow" skillId="LightningArrowPlayer" level="3" quality="0" enabled="true"/>
        <Gem nameSpec="Pierce I" gemId="Metadata/Items/Gem/SupportGemPierce" skillId="SupportPiercePlayer" level="1" enabled="true"/>
      </Skill>
      <Skill enabled="false" label="Swap">
        <Gem nameSpec="Escape Shot" gemId="Metadata/Items/Gems/SkillGemEscapeShot" level="1"/>
      </Skill>
      <Skill enabled="true" source="Item:3">
        <Gem nameSpec="Granted" gemId="Metadata/Items/Gems/SkillGemX" level="1"/>
      </Skill>
    </SkillSet>
    <SkillSet id="2" title="Level 15-28 (Act 2)">
      <Skill enabled="true" label="">
        <Gem nameSpec="Lightning Arrow" gemId="Metadata/Items/Gems/SkillGemLightningArrow" level="10"/>
        <Gem nameSpec="Chain I" skillId="SupportChainPlayer" level="nil"/>
      </Skill>
    </SkillSet>
  </Skills>
  <Tree activeSpec="1">
    <Spec title="Act 1" treeVersion="0_1" classId="2" ascendClassId="0" nodes="10,20,0,abc,30">
      <URL>https://example.invalid/</URL>
    </Spec>
    <Spec title="act 2" treeVersion="0_1" classId="2" ascendClassId="1" nodes="10,20,30,40,50"/>
  </Tree>
  <Notes>^xFF0000Fogo^7 acima de 30%


fim  </Notes>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Rapture Spiral
Mnemonic Ring
Unique ID: abc
Item Level: 82
LevelReq: 57
Implicits: 1
{crafted}8% increased maximum Mana
24% increased Cast Speed
Corrupted
<ModRange id="1" range="0.5"/></Item>
    <Item id="2">Rarity: UNIQUE
Headhunter
Heavy Belt
Implicits: 1
+25 to Strength
+40 to maximum Life</Item>
    <Item id="3">Rarity: MAGIC
Clinician&apos;s Silver Charm
Implicits: 0
35% increased Duration</Item>
    <ItemSet id="1" title="Default">
      <Slot name="Ring 1" itemId="1"/>
      <Slot name="Belt" itemId="2"/>
      <Slot name="Weapon 1 Swap" itemId="2"/>
      <Slot name="Charm 1" itemId="3"/>
      <Slot name="Helmet" itemId="0"/>
    </ItemSet>
  </Items>
</PathOfBuilding2>"#;

    #[test]
    fn le_conjuntos_de_gemas_com_grupos_e_suportes() {
        let data = BuildData::parse(XML).unwrap();
        assert_eq!(data.meta, BuildMeta { class: "Ranger".into(), ascendancy: "Deadeye".into(), level: 62, target_version: "0_1".into() });
        assert_eq!(data.skill_sets.len(), 2);
        let first = &data.skill_sets[0];
        assert_eq!((first.id, first.title.as_str(), first.active), (1, "Act 1", false));
        assert!(data.skill_sets[1].active, "o ativo é o do activeSkillSet");
        assert_eq!(first.groups.len(), 3);
        assert_eq!(first.groups[0].gems.iter().map(|g| (g.name.as_str(), g.support, g.level)).collect::<Vec<_>>(), [
            ("Lightning Arrow", false, Some(3)),
            ("Pierce I", true, Some(1))
        ]);
        assert!(!first.groups[1].enabled, "grupo desligado");
        assert_eq!(first.groups[2].source, "Item:3", "habilidade dada por item guarda a origem");
        let chain = &data.skill_sets[1].groups[0].gems[1];
        assert!(chain.support, "suporte pelo skillId");
        assert_eq!(chain.level, None, "nível nil vira vazio");
    }

    #[test]
    fn build_antiga_sem_conjuntos_vira_o_conjunto_1() {
        let xml = r#"<PathOfBuilding2><Build className="Witch"/><Skills><Skill enabled="true"><Gem nameSpec="Spark"/></Skill></Skills></PathOfBuilding2>"#;
        let data = BuildData::parse(xml).unwrap();
        assert_eq!(data.skill_sets.len(), 1);
        assert_eq!(data.skill_sets[0].groups[0].gems[0].name, "Spark");
        assert!(data.skill_sets[0].active);
    }

    #[test]
    fn le_as_arvores_sem_os_nos_quebrados() {
        let data = BuildData::parse(XML).unwrap();
        assert_eq!(data.tree_specs.len(), 2);
        assert_eq!(data.tree_specs[0].nodes, [10, 20, 30]);
        assert!(data.tree_specs[0].active);
        assert_eq!((data.tree_specs[1].class_id, data.tree_specs[1].ascend_class_id), (2, 1));
    }

    #[test]
    fn le_itens_e_conjuntos_sem_a_troca_de_arma_nem_o_slot_vazio() {
        let data = BuildData::parse(XML).unwrap();
        let set = &data.items.sets[0];
        assert_eq!(set.slots, [("Ring 1".to_owned(), 1), ("Belt".to_owned(), 2), ("Charm 1".to_owned(), 3)]);
        let ring = data.items.item(1).unwrap();
        assert_eq!(ring, &PobItem {
            name: "Rapture Spiral".into(),
            base: "Mnemonic Ring".into(),
            rarity: "rare".into(),
            mods: vec!["8% increased maximum Mana".into(), "24% increased Cast Speed".into()],
            implicit_count: 1,
        });
        let belt = data.items.item(2).unwrap();
        assert_eq!((belt.name.as_str(), belt.base.as_str(), belt.rarity.as_str(), belt.implicit_count), (
            "Headhunter",
            "Heavy Belt",
            "unique",
            1
        ));
        let charm = data.items.item(3).unwrap();
        assert_eq!((charm.name.as_str(), charm.base.as_str()), ("Clinician's Silver Charm", "Clinician's Silver Charm"));
        assert_eq!(charm.mods, ["35% increased Duration"]);
    }

    #[test]
    fn notas_sem_as_cores_do_pob() {
        let data = BuildData::parse(XML).unwrap();
        assert_eq!(data.notes, "Fogo acima de 30%\n\nfim");
        assert_eq!(clean_notes("\n\t\t\n\t"), "");
        assert_eq!(clean_notes("a ^ b ^xZZ"), "a ^ b ^xZZ", "circunflexo que não é cor fica");
    }

    #[test]
    fn linhas_de_meta_nao_viram_modificador() {
        assert!(is_meta("Quality: +20%"));
        assert!(is_meta("Has Alt Variant Two: true"));
        assert!(is_meta("Evasion Rating: 120"));
        assert!(!is_meta("Levels of all Spell Skills: 2"), "palavra que só começa igual não conta");
        assert!(!is_meta("+2 to Level of all Minion Skills"));
        assert_eq!(strip_mod_tags("{tags:fire}{range:0.5}+12 to Strength"), "+12 to Strength");
    }

    #[test]
    fn codigo_do_pob_vai_e_volta() {
        let code = encode_pob_code(XML);
        assert_eq!(decode_pob_code(&code).unwrap(), XML);
        let standard = code.replace('-', "+").replace('_', "/");
        let broken = format!("{}\n{}", &standard[..20], &standard[20..]);
        assert_eq!(decode_pob_code(&broken).unwrap(), XML, "base64 comum, quebrado no meio");
        assert_eq!(decode_pob_code("isto não é código"), Err(CodeError::Invalid));
        assert_eq!(decode_pob_code("QUJD"), Err(CodeError::Invalid), "base64 sem zlib");
        assert_eq!(decode_pob_code(""), Err(CodeError::Invalid));
    }

    #[test]
    fn recusa_o_que_nao_e_build() {
        assert_eq!(BuildData::parse("<html/>"), Err(BuildError::NotPob));
        assert_eq!(BuildData::parse("não é xml"), Err(BuildError::NotXml));
        assert_eq!(BuildData::parse("<PathOfBuilding2><Skills/></PathOfBuilding2>"), Err(BuildError::NotPob));
    }

    #[test]
    fn a_linha_de_tracos_do_item_nao_e_modificador() {
        let item = parse_item("Rarity: RARE\nStorm Song\nAshen Staff\n--------\n32% increased Spell Damage").unwrap();
        assert_eq!(item.mods, ["32% increased Spell Damage"]);
    }
}
