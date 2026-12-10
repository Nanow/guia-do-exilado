//! Os casos do `test-follow.mjs` do `upstream` que valem aqui, com uma build de exemplo escrita para o teste.

use super::*;
use crate::pob::build_data::{ItemSet, SkillSet, TreeSpec};

const XML: &str = r#"<PathOfBuilding2>
  <Build level="40" className="Mercenary" ascendClassName="Witchhunter"/>
  <Skills activeSkillSet="1">
    <SkillSet id="1" title="Act 1">
      <Skill enabled="true"><Gem nameSpec="Fragmentation Rounds" gemId="Metadata/Items/Gems/SkillGemFragmentationRounds" level="2"/>
        <Gem nameSpec="Pierce I" gemId="Metadata/Items/Gem/SupportGemPierce" level="1"/></Skill>
      <Skill enabled="true" source="Item:1"><Gem nameSpec="Granted Skill" level="1"/></Skill>
    </SkillSet>
    <SkillSet id="2" title="Level 15-28 (Act 2)">
      <Skill enabled="true"><Gem nameSpec="Fragmentation Rounds" level="8"/><Gem nameSpec="Chain I" skillId="SupportChain" level="1"/></Skill>
    </SkillSet>
    <SkillSet id="3" title="Endgame {3}"><Skill enabled="true"/></SkillSet>
  </Skills>
  <Tree activeSpec="2">
    <Spec title="LEVEL 15-28 (ACT 2)" treeVersion="0_3" classId="2" ascendClassId="1" nodes="1,2,3,4"/>
    <Spec title="act 1" treeVersion="0_3" classId="2" ascendClassId="0" nodes="1,2"/>
  </Tree>
  <Notes>Use frascos.</Notes>
  <Items activeItemSet="1">
    <Item id="1">Rarity: UNIQUE
Headhunter
Heavy Belt
Implicits: 1
+25 to Strength</Item>
    <ItemSet id="1" title="Default"><Slot name="Belt" itemId="1"/><Slot name="Weapon 1 Swap" itemId="1"/></ItemSet>
  </Items>
</PathOfBuilding2>"#;

#[test]
fn nivel_e_ato_no_titulo_da_etapa() {
    let cases: &[(&str, Option<u32>, Option<u32>)] = &[
        ("Até level 14", Some(1), None),
        ("Do 15 ao 30", Some(15), None),
        ("59+", Some(59), None),
        ("60 +", Some(60), None),
        ("59+ Flameblast Swap (Opcional)", Some(59), None),
        ("Level 15-28 (Act 2)", Some(15), Some(2)),
        ("Level 29-58+ (Act 3+)", Some(29), Some(3)),
        ("Act 1 {1}", None, Some(1)),
        ("Ato 3", None, Some(3)),
        ("Interludes+ {5}", None, None),
        ("Leaguestart Absolute Minimum Entry (lvl 70 ish)", Some(70), None),
        ("Besos-Maxing Step 1 [ ~500-600 Div ish ]", None, None),
        ("Medium Budget Step 2", None, None),
        ("Early Endgame (Grenades)", None, None),
        ("Lvl 40-60", Some(40), None),
        ("Nível 12", Some(12), None),
        ("", None, None),
    ];
    for (title, level, act) in cases {
        assert_eq!(level_hints(title), (*level, *act), "título {title:?}");
    }
    assert_eq!(clean_title("  Act 1 {1} "), "Act 1");
}

#[test]
fn slot_de_cada_fonte() {
    let cases: &[(&str, Option<&str>)] = &[
        ("Weapon 1", Some("weapon")),
        ("Weapon 2", Some("offhand")),
        ("Body Armour", Some("body")),
        ("Ring 2", Some("ring2")),
        ("mainHand", Some("weapon")),
        ("offHand", Some("offhand")),
        ("leftRing", Some("ring1")),
        ("rightRing", Some("ring2")),
        ("extraRing", Some("ring3")),
        ("Flask 1", Some("flask1")),
        ("charm2", Some("charm2")),
        ("Weapon 1 Swap", None),
        ("Arm 1", None),
    ];
    for (name, want) in cases {
        assert_eq!(slot_of(name).as_deref(), *want, "slot {name:?}");
    }
}

#[test]
fn etapa_nova_limpa_o_vazio_e_le_o_nivel() {
    let empty_group = Group { label: String::new(), enabled: true, gems: Vec::new() };
    let empty_item = Item { slot: "belt".into(), ..Item::default() };
    let s1 = make_stage("1".into(), "Do 15 ao 30", None, vec![empty_group], None, vec![empty_item], "");
    assert_eq!((s1.level, s1.level_from, s1.groups.len(), s1.items.len(), s1.tree.is_none()), (Some(15), Some(LevelFrom::Title), 0, 0, true));
    let s2 = make_stage("2".into(), "Endgame", Some(68), Vec::new(), None, Vec::new(), "");
    assert_eq!((s2.level, s2.level_from), (Some(68), Some(LevelFrom::Source)), "o nível da fonte ganha do título");
    assert_eq!(make_stage("3".into(), "x", Some(0), Vec::new(), None, Vec::new(), "").level, None, "nível 0 é ignorado");
    assert!(!make_stage("4".into(), "nada", None, Vec::new(), None, Vec::new(), "").has_content());
}

fn skill_set(title: &str) -> SkillSet {
    SkillSet { id: 0, title: title.into(), active: false, groups: Vec::new() }
}

fn spec(title: &str) -> TreeSpec {
    TreeSpec { id: 0, title: title.into(), active: false, tree_version: String::new(), class_id: 0, ascend_class_id: 0, nodes: Vec::new() }
}

fn item_set(title: &str) -> ItemSet {
    ItemSet { id: 0, title: title.into(), active: false, slots: Vec::new() }
}

#[test]
fn conjuntos_viram_etapas_pelo_titulo_pela_posicao_ou_divididos() {
    let skills = [skill_set("Act 1"), skill_set("Act 2"), skill_set("Endgame")];
    let trees = [spec("endgame"), spec("act 1"), spec("ACT 2")];
    let items = [item_set("Default")];
    let pairs = pair_stages(&skills, &trees, &items);
    let got: Vec<_> = pairs.iter().map(|p| (p.title, p.tree.map(|t| t.title.as_str()), p.items.map(|i| i.title.as_str()))).collect();
    assert_eq!(got, [
        ("Act 1", Some("act 1"), Some("Default")),
        ("Act 2", Some("ACT 2"), Some("Default")),
        ("Endgame", Some("endgame"), Some("Default"))
    ]);
    let (two_skills, two_trees) = ([skill_set("A"), skill_set("B")], [spec("x"), spec("y")]);
    let by_position = pair_stages(&two_skills, &two_trees, &[]);
    let got: Vec<_> = by_position.iter().map(|p| (p.tree.map(|t| t.title.as_str()), p.items.is_none())).collect();
    assert_eq!(got, [(Some("x"), true), (Some("y"), true)], "sem título igual, pela posição");
    assert_eq!(pair_stages(&[skill_set("A")], &[spec("1"), spec("2"), spec("3")], &[]).len(), 3, "a lista mais longa manda");
    assert!(pair_stages(&[], &[], &[]).is_empty());
}

#[test]
fn build_do_pob_vira_etapas() {
    let build = build_from_pob_xml(XML, NewBuild { id: "b1".into(), ..NewBuild::default() }).unwrap();
    assert_eq!((build.name.as_str(), build.class_name.as_str(), build.ascendancy.as_str()), ("Witchhunter", "Mercenary", "Witchhunter"));
    assert_eq!(build.notes, "Use frascos.");
    assert_eq!(build.format, FOLLOW_FORMAT);
    // A etapa "Endgame" não tem gema, mas recebe o conjunto único de itens: fica.
    assert_eq!(build.stages.iter().map(|s| s.title.as_str()).collect::<Vec<_>>(), ["Act 1", "Level 15-28 (Act 2)", "Endgame"]);
    let first = &build.stages[0];
    assert_eq!(first.groups.len(), 1, "a habilidade dada por item fica de fora");
    assert_eq!(first.groups[0].gems.iter().map(|g| (g.name.as_str(), g.support)).collect::<Vec<_>>(), [
        ("Fragmentation Rounds", false),
        ("Pierce I", true)
    ]);
    assert_eq!(first.tree.as_ref().map(|t| t.nodes.clone()), Some(vec![1, 2]), "árvore pelo título");
    assert_eq!(first.items.iter().map(|i| (i.slot.as_str(), i.name.as_str(), i.rarity.as_str())).collect::<Vec<_>>(), [(
        "belt",
        "Headhunter",
        "unique"
    )]);
    assert_eq!((first.act, first.level), (Some(1), None));
    assert_eq!((build.stages[1].level, build.stages[1].act), (Some(15), Some(2)));
    assert_eq!(build.stages[1].tree.as_ref().map(|t| t.nodes.len()), Some(4));
    assert_eq!(build.stages[2].title, "Endgame", "a marca de ordem sai do título");
    let named = build_from_pob_xml(XML, NewBuild { name: "Minha".into(), ..NewBuild::default() }).unwrap();
    assert_eq!(named.name, "Minha");
}

#[test]
fn build_relida_guarda_o_que_o_jogador_ajustou() {
    let original = build_from_pob_xml(XML, NewBuild {
        id: "p1".into(),
        name: "Minha Merc".into(),
        pob: Some(PobLink { profile_id: "b.xml".into(), xml_path: "C:/x/b.xml".into(), mtime_ms: 1.0 }),
        ..NewBuild::default()
    })
    .unwrap();
    let mut typed = original.clone();
    typed.stages[0].user_level = Some(5);
    typed.stages[1].skipped = true;
    let edited = XML.replace("Fragmentation Rounds", "Gas Grenade");
    let again = refresh_from_xml(&typed, &edited, 2.0).unwrap();
    assert_eq!(again.name, "Minha Merc");
    assert_eq!(again.stages[0].user_level, Some(5));
    assert!(again.stages[1].skipped);
    assert_eq!(again.pob.as_ref().map(|p| p.mtime_ms), Some(2.0));
    assert_eq!(again.stages[0].groups[0].gems[0].name, "Gas Grenade", "as etapas foram lidas de novo");
    // Etapa reordenada no PoB2: o ajuste segue o título.
    let reordered = XML.replace(r#"<SkillSet id="1" title="Act 1">"#, r#"<SkillSet id="1" title="Act 1 (nova)">"#);
    let moved = refresh_from_xml(&typed, &reordered, 3.0).unwrap();
    assert_eq!(moved.stages[0].user_level, Some(5), "mesma etapa pelo id");
    let mob = FollowBuild { source: Source { kind: SourceKind::Mobalytics, url: String::new() }, ..typed.clone() };
    let kept = refresh_from_xml(&mob, &edited, 9.0).unwrap();
    assert_eq!(kept.stages, mob.stages, "build do Mobalytics não troca as etapas");
    assert!(refresh_from_xml(&typed, "lixo", 4.0).is_err());
}

#[test]
fn etapas_seguidas_pulam_as_puladas() {
    let mut build = build_from_pob_xml(XML, NewBuild::default()).unwrap();
    build.stages[1].skipped = true;
    assert_eq!(build.followed().map(|(i, _)| i).collect::<Vec<_>>(), [0, 2]);
}
