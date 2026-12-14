//! As habilidades de uma build salva: os grupos de gemas do conjunto em uso (`<Skills>` › `<SkillSet>` › `<Skill>`) e a
//! habilidade principal (`<Build mainSocketGroup>`), a que entra no DPS do PoB2.
//!
//! O Guia deixa o jogador trocar a principal sem mexer na build (a escolha fica na config, por build, e o motor a aplica
//! só na memória). Aqui fica só a leitura: o número de cada grupo é a posição dele na lista do PoB2
//! (`build.skillsTab.socketGroupList`), contada a partir de 1, a mesma do `mainSocketGroup`.

use serde::{Deserialize, Serialize};

/// Os grupos de gemas da build e qual deles é o principal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillList {
    /// O número do grupo principal que o PoB2 gravou (a partir de 1); 0 sem nenhum.
    pub main: u32,
    pub groups: Vec<SkillGroup>,
}

/// Um grupo de gemas.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillGroup {
    /// A posição na lista do PoB2, a partir de 1.
    pub index: u32,
    /// O nome que o jogador deu ao grupo no PoB2 (quase sempre vazio).
    pub label: String,
    /// Desligado no PoB2: uma alternativa que o autor deixou ali.
    pub enabled: bool,
    /// As gemas de habilidade (não as de suporte), pelo nome em inglês, na ordem do grupo.
    pub actives: Vec<String>,
    /// Qual das habilidades do grupo é a principal dele (a partir de 1).
    pub main_active: u32,
    /// Quantas gemas de suporte o grupo tem.
    pub supports: u32,
    /// A habilidade vem de um item ou de uma passiva (o PoB2 grava de onde), não de uma gema encaixada.
    pub granted: bool,
    /// Em que conjuntos de armas o personagem usa o grupo (o primeiro, o segundo e o terceiro). Nenhum marcado é o mesmo
    /// que todos, como no PoB2.
    #[serde(default)]
    pub sets: [bool; 3],
}

impl SkillGroup {
    /// O nome da habilidade principal do grupo (em inglês), ou o nome do grupo quando ele não tem gema de habilidade.
    pub fn name(&self) -> &str {
        let pick = usize::try_from(self.main_active.max(1) - 1).unwrap_or(0);
        self.actives.get(pick).or_else(|| self.actives.first()).map_or(self.label.as_str(), String::as_str)
    }

    /// O grupo pode ser o principal: está ligado e tem uma habilidade.
    pub fn usable(&self) -> bool {
        self.enabled && !self.actives.is_empty()
    }

    /// O grupo é usado com este conjunto de armas (1, 2 ou 3).
    pub fn uses_set(&self, set: u32) -> bool {
        let on = |set: usize| self.sets.get(set.wrapping_sub(1)).copied().unwrap_or(false);
        on(set as usize) || !self.sets.contains(&true)
    }
}

impl SkillList {
    /// O grupo de número `index`.
    pub fn group(&self, index: u32) -> Option<&SkillGroup> {
        self.groups.iter().find(|group| group.index == index)
    }

    /// O grupo principal que o PoB2 gravou.
    pub fn saved_main(&self) -> Option<&SkillGroup> {
        self.group(self.main)
    }

    /// Os grupos que podem ser o principal.
    pub fn usable(&self) -> impl Iterator<Item = &SkillGroup> {
        self.groups.iter().filter(|group| group.usable())
    }
}

/// O DPS de um grupo de gemas como habilidade principal, pela conta do motor (o PoB2 recalcula a build uma vez para cada
/// grupo e volta ao principal no fim).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillDps {
    /// O número do grupo, a partir de 1.
    pub index: u32,
    /// O nome da habilidade no PoB2 (em inglês); vazio quando ele não montou o grupo.
    pub name: String,
    /// O DPS do PoB2 (`CombinedDPS`) com o grupo como principal: 0 na habilidade sem dano; `None` no grupo que não
    /// pode ser o principal (desligado, sem habilidade).
    pub dps: Option<f64>,
    /// O DPS é dos lacaios.
    #[serde(default)]
    pub minion: bool,
}

/// Lê os grupos do conjunto de gemas em uso. A build antiga, sem `<SkillSet>`, tem os `<Skill>` direto em `<Skills>`.
pub(crate) fn read(root: roxmltree::Node<'_, '_>, main: &str) -> SkillList {
    let Some(skills) = root.children().find(|node| node.has_tag_name("Skills")) else { return SkillList::default() };
    let sets: Vec<roxmltree::Node<'_, '_>> = skills.children().filter(|node| node.has_tag_name("SkillSet")).collect();
    let active = skills.attribute("activeSkillSet").unwrap_or("1").trim();
    let set = sets.iter().find(|set| set.attribute("id").map(str::trim) == Some(active)).or_else(|| sets.first()).copied();
    let groups = set
        .unwrap_or(skills)
        .children()
        .filter(|node| node.has_tag_name("Skill"))
        .zip(1u32..)
        .map(|(node, index)| group(node, index))
        .collect();
    SkillList { main: number(main).unwrap_or(0), groups }
}

fn group(node: roxmltree::Node<'_, '_>, index: u32) -> SkillGroup {
    let mut actives = Vec::new();
    let mut supports = 0;
    for gem in node.children().filter(|gem| gem.has_tag_name("Gem")) {
        let name = gem.attribute("nameSpec").unwrap_or("").trim();
        if is_support(gem) {
            supports += 1;
        } else if !name.is_empty() {
            actives.push(name.to_owned());
        }
    }
    SkillGroup {
        index,
        label: node.attribute("label").unwrap_or("").trim().to_owned(),
        // O PoB2 grava `enabled="true"`; sem o atributo, ligado (como ele lê).
        enabled: node.attribute("enabled").is_none_or(|value| value.trim() == "true"),
        actives,
        main_active: node.attribute("mainActiveSkill").and_then(number).unwrap_or(1).max(1),
        supports,
        granted: node.attribute("source").is_some_and(|source| !source.trim().is_empty()),
        sets: weapon_sets(node),
    }
}

/// Em que conjuntos de armas o grupo é usado: o PoB2 (0.24.0 em diante) grava `set1`, `set2` e `set3`, e o que falta é
/// ligado. A habilidade que a arma dá só existe no conjunto dela, diga o que disserem os três.
fn weapon_sets(node: roxmltree::Node<'_, '_>) -> [bool; 3] {
    let from = node.attribute("source").is_some_and(|source| !source.trim().is_empty());
    let hand = node.attribute("slot").map(str::trim).filter(|slot| from && super::is_weapon(slot));
    if let Some(slot) = hand {
        let set = super::weapon_set_of(slot).1;
        return [1, 2, 3].map(|n| n == set);
    }
    ["set1", "set2", "set3"].map(|name| node.attribute(name).is_none_or(|value| value.trim() != "false"))
}

/// A gema de suporte: o PoB2 grava o `gemId` (`.../SupportGemPierce`) e o `skillId` (`SupportPiercePlayer`).
fn is_support(gem: roxmltree::Node<'_, '_>) -> bool {
    let id = gem.attribute("gemId").unwrap_or("");
    let skill = gem.attribute("skillId").unwrap_or("");
    id.rsplit('/').next().is_some_and(|last| last.starts_with("SupportGem")) || skill.starts_with("Support")
}

/// Um número do PoB2; ele grava `nil` quando não há.
fn number(text: &str) -> Option<u32> {
    text.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use crate::pob::BuildSummary;

    const BUILD: &str = r#"<PathOfBuilding2>
  <Build level="96" className="Druid" ascendClassName="Oracle" mainSocketGroup="2"/>
  <Skills activeSkillSet="2" defaultGemLevel="normalMaximum">
    <SkillSet id="1"><Skill enabled="true"><Gem nameSpec="Spark" gemId="Metadata/Items/Gems/SkillGemSpark"/></Skill></SkillSet>
    <SkillSet id="2">
      <Skill label="" mainActiveSkill="1" enabled="true" includeInFullDPS="nil">
        <Gem nameSpec="Shred" gemId="Metadata/Items/Gem/SkillGemWolfShred" skillId="WolfShredPlayer"/>
        <Gem nameSpec="Rapid Attacks II" gemId="Metadata/Items/Gems/SupportGemMartialTempoTwo" skillId="SupportRapidAttacksPlayerTwo"/>
        <Gem nameSpec="Cold Attunement" gemId="Metadata/Items/Gems/SupportGemColdInfusion" skillId="SupportAddedColdDamagePlayer"/>
      </Skill>
      <Skill label="Chefes" mainActiveSkill="2" enabled="true">
        <Gem nameSpec="Volcano" gemId="Metadata/Items/Gems/SkillGemVolcano" skillId="VolcanoPlayer"/>
        <Gem nameSpec="Tornado" gemId="Metadata/Items/Gems/SkillGemTornado" skillId="TornadoPlayer"/>
        <Gem nameSpec="Pierce I" gemId="Metadata/Items/Gem/SupportGemPierce" skillId="SupportPiercePlayer"/>
      </Skill>
      <Skill mainActiveSkill="nil" enabled="false"><Gem nameSpec="Thrashing Vines" gemId="Metadata/Items/Gems/SkillGemThrashingVines"/></Skill>
      <Skill label="Aura" source="Item:3:Some Unique" enabled="true"/>
    </SkillSet>
  </Skills>
</PathOfBuilding2>"#;

    #[test]
    fn le_os_grupos_do_conjunto_em_uso_e_o_principal() {
        let build = BuildSummary::parse(BUILD).unwrap();
        let skills = &build.skills;
        assert_eq!(skills.main, 2);
        let names: Vec<&str> = skills.groups.iter().map(|g| g.name()).collect();
        assert_eq!(names, ["Shred", "Tornado", "Thrashing Vines", "Aura"], "o conjunto 2, não o 1");
        assert_eq!(skills.groups[0].supports, 2);
        assert_eq!(skills.groups[1].actives, ["Volcano", "Tornado"]);
        assert_eq!(skills.saved_main().map(|g| g.label.as_str()), Some("Chefes"));
        assert!(!skills.groups[2].enabled && !skills.groups[2].usable(), "desligado no PoB2");
        assert!(skills.groups[3].granted && !skills.groups[3].usable(), "sem gema de habilidade");
        assert_eq!(skills.usable().map(|g| g.index).collect::<Vec<_>>(), [1, 2]);
    }

    /// O conjunto de armas das contas é o da habilidade principal, como o `GetSocketGroupWeaponSet` do PoB2 escolhe: o
    /// aberto na aba Items, se ela o usa; senão, o primeiro dela.
    #[test]
    fn o_conjunto_de_armas_e_o_da_habilidade_principal() {
        let xml = r#"<PathOfBuilding2><Build mainSocketGroup="1"/>
            <Skills activeSkillSet="1"><SkillSet id="1">
              <Skill enabled="true" set1="false" set2="true" set3="true"><Gem nameSpec="Gas Arrow"/></Skill>
              <Skill enabled="true" set1="true" set2="true" set3="true"><Gem nameSpec="Spark"/></Skill>
              <Skill enabled="true" set1="false" set2="false" set3="false"><Gem nameSpec="Arc"/></Skill>
              <Skill enabled="true" source="Default Attack" slot="Weapon 1 Swap"><Gem nameSpec="Bow Shot"/></Skill>
              <Skill enabled="true" source="Tree:11312" set1="true" set2="false" set3="false"><Gem nameSpec="Blink"/></Skill>
              <Skill enabled="false" set1="false" set2="true"><Gem nameSpec="Ice Nova"/></Skill>
            </SkillSet></Skills>
            <Items activeItemSet="1"><ItemSet id="1" weaponSet="ABERTO"/></Items></PathOfBuilding2>"#;
        let abre = |aberto: &str| BuildSummary::parse(&xml.replace("ABERTO", aberto)).unwrap();
        let build = abre("1");
        let usa: Vec<Vec<u32>> =
            build.skills.groups.iter().map(|group| (1..=3).filter(|set| group.uses_set(*set)).collect()).collect();
        assert_eq!(usa, [vec![2, 3], vec![1, 2, 3], vec![1, 2, 3], vec![2], vec![1], vec![2, 3]]);
        let conjuntos = |build: &BuildSummary| [None, Some(1), Some(2), Some(4), Some(5)].map(|main| build.weapon_set(main));
        assert_eq!(conjuntos(&build), [2, 2, 1, 2, 1], "com o primeiro aberto no PoB2");
        assert_eq!(conjuntos(&abre("2")), [2, 2, 2, 2, 1], "com o segundo");
        assert_eq!(build.weapon_set(Some(6)), 2, "o grupo desligado não é o principal: vale o da build");
        assert_eq!(build.weapon_set(Some(40)), 2, "nem o que a build não tem");
        assert_eq!(build.main_group(None).map(|group| group.name()), Some("Gas Arrow"));
    }

    #[test]
    fn build_antiga_sem_conjuntos_e_build_sem_habilidades() {
        let antiga = r#"<PathOfBuilding2><Build mainSocketGroup="1" className="Monk"/>
            <Skills><Skill enabled="true"><Gem nameSpec="Falling Thunder" skillId="FallingThunderPlayer"/></Skill></Skills>
            </PathOfBuilding2>"#;
        let build = BuildSummary::parse(antiga).unwrap();
        assert_eq!(build.skills.saved_main().map(|g| g.name()), Some("Falling Thunder"));
        let vazia = BuildSummary::parse(r#"<PathOfBuilding2><Build mainSocketGroup="nil"/></PathOfBuilding2>"#).unwrap();
        assert_eq!(vazia.skills, super::SkillList::default());
    }
}
