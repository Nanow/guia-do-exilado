//! O planner do Maxroll vira a build seguida — porte do `import-maxroll.cjs` do `upstream` (MIT).
//!
//! O planner é um JSON público (`planners.maxroll.gg/profiles/poe2/<id>`): cada perfil ("Leveling", "Endgame") se
//! divide nos passos dele ("Act1", "Act2"...), quando tem. Um guia do Maxroll (`maxroll.gg/poe2/build-guides/...`) diz na
//! página qual planner usa (`data-poe2-profile`). Os termos do Maxroll proíbem coleta automática: o app só pede no clique
//! do jogador, uma página de guia e um planner por importação (a mesma regra do `upstream`).
//!
//! O planner guarda as gemas pelo id do jogo (`Metadata/Items/Gems/SkillGemContagion`). O nome vem da tabela do PoB2
//! instalado (`Data/Gems.lua`, [`GemNames::from_pob_lua`]); sem ela, o id vira nome ("Contagion"), como no `upstream`
//! quando o catálogo dele não conhece a gema.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{clean_title, make_stage, slot_of, FollowBuild, Group, Gem, Item, NewBuild, Stage, Tree, FOLLOW_FORMAT};

/// O host do planner (o da página do guia é o `maxroll.gg`, que já está na lista do [`super::import`]).
pub const PLANNER_HOST: &str = "planners.maxroll.gg";
const PLANNER_API: &str = "https://planners.maxroll.gg/profiles/poe2/";
/// O nome que o planner dá a um item raro que o autor não batizou: esse não entra.
const PLACEHOLDER_ITEM_NAME: &str = "New Item";
/// O mais longo que as notas de um perfil ficam.
const MAX_NOTES_CHARS: usize = 8000;
/// Até onde a leitura das notas desce (o texto rico é uma árvore).
const MAX_NODE_DEPTH: usize = 40;

static GUIDE_PROFILE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"data-poe2-profile=["']([A-Za-z0-9_-]{1,80})["']"#).expect("padrão fixo"));
static LUA_GEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\t\["(Metadata/Items/Gems?/[^"]+)"\] = \{"#).expect("padrão fixo"));
static LUA_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?m)^\t\tname = "([^"]*)","#).expect("padrão fixo"));
static LUA_GAME_ID: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^\t\tgameId = "(Metadata/Items/Gems?/[^"]+)","#).expect("padrão fixo"));
static LUA_SUPPORT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\t\t\tsupport = true,").expect("padrão fixo"));
static CAMEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"([a-z])([A-Z0-9])").expect("padrão fixo"));

fn valid_id(id: &str) -> bool {
    (1..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// O endereço do JSON de um planner (`None` para id que não é de planner).
pub fn planner_url(id: &str) -> Option<String> {
    valid_id(id).then(|| format!("{PLANNER_API}{id}"))
}

/// O planner que a página de um guia usa.
pub fn planner_id_from_guide(html: &str) -> Option<String> {
    GUIDE_PROFILE.captures(html).map(|c| c[1].to_owned())
}

/// O nome e o tipo de cada gema pelo id do jogo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GemNames {
    by_id: HashMap<String, (String, bool)>,
    /// Pela última parte do id: a tabela mistura `Metadata/Items/Gem/` e `Metadata/Items/Gems/`.
    by_tail: HashMap<String, (String, bool)>,
}

impl GemNames {
    /// A tabela do `Data/Gems.lua` do PoB2: `["Metadata/Items/Gems/SkillGemX"] = { name = "X", ... tags = { support = true } }`.
    pub fn from_pob_lua(text: &str) -> Self {
        let starts: Vec<(usize, &str)> = LUA_GEM
            .captures_iter(text)
            .filter_map(|c| Some((c.get(0)?.end(), c.get(1)?.as_str())))
            .collect();
        let mut names = Self::default();
        for (at, (start, id)) in starts.iter().enumerate() {
            let end = starts.get(at + 1).map_or(text.len(), |(next, _)| *next);
            let block = &text[*start..end];
            let Some(name) = LUA_NAME.captures(block).map(|c| c[1].to_owned()).filter(|n| !n.is_empty()) else { continue };
            let support = LUA_SUPPORT.is_match(block);
            // A chave nem sempre é o id do jogo (`SkillGemMagnifiedAreaSupportTwo` guarda `SupportGemMagnifiedEffectTwo`).
            if let Some(game_id) = LUA_GAME_ID.captures(block) {
                names.insert(&game_id[1], name.clone(), support);
            }
            names.insert(id, name, support);
        }
        names
    }

    fn insert(&mut self, id: &str, name: String, support: bool) {
        let tail = id.rsplit('/').next().unwrap_or(id).to_owned();
        self.by_tail.entry(tail).or_insert_with(|| (name.clone(), support));
        self.by_id.insert(id.to_owned(), (name, support));
    }

    pub fn len(&self) -> usize {
        self.by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// O nome e se é suporte.
    pub fn get(&self, id: &str) -> Option<&(String, bool)> {
        self.by_id.get(id).or_else(|| self.by_tail.get(id.rsplit('/').next().unwrap_or(id)))
    }
}

/// `Metadata/Items/Gems/SupportGemMagnifiedEffectTwo` vira "Magnified Effect Two", quando a tabela não conhece a gema.
pub fn humanize_game_id(id: &str) -> String {
    let tail = id.rsplit('/').next().unwrap_or(id);
    let bare = tail.strip_prefix("SkillGem").or_else(|| tail.strip_prefix("SupportGem")).unwrap_or(tail);
    CAMEL.replace_all(bare, "$1 $2").trim().to_owned()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

fn text_of(value: &Value) -> &str {
    value.as_str().unwrap_or("")
}

fn min_level(value: &Value) -> Option<i64> {
    value.pointer("/buildMetadata/minLevel").and_then(Value::as_i64).filter(|level| *level > 0)
}

fn gem_of(value: &Value, names: &GemNames) -> Option<Gem> {
    let id = text_of(&value["id"]);
    if id.is_empty() {
        return None;
    }
    let (name, support) = match names.get(id) {
        Some((name, support)) => (name.clone(), *support),
        None => (humanize_game_id(id), id.contains("SupportGem")),
    };
    let level = value["level"].as_u64().filter(|level| *level > 0).and_then(|level| u32::try_from(level).ok());
    Some(Gem { name, support, level, game_id: id.to_owned() })
}

fn groups_of(step: &Value, names: &GemNames) -> Vec<Group> {
    list(&step["skills"])
        .iter()
        .map(|skill| Group {
            label: String::new(),
            enabled: true,
            gems: list(&skill["gems"]).iter().filter_map(|gem| gem_of(gem, names)).collect(),
        })
        .filter(|group| !group.gems.is_empty())
        .collect()
}

fn tree_of(variant: &Value) -> Option<Tree> {
    let mut nodes: Vec<u32> = Vec::new();
    for entry in list(&variant["history"]) {
        let id = entry.as_u64().or_else(|| entry["id"].as_u64()).or_else(|| entry["id"].as_str().and_then(|s| s.parse().ok()));
        if let Some(id) = id.filter(|id| *id > 0).and_then(|id| u32::try_from(id).ok()) {
            if !nodes.contains(&id) {
                nodes.push(id);
            }
        }
    }
    (!nodes.is_empty()).then(|| Tree { version: String::new(), class_id: None, ascend_class_id: None, nodes })
}

/// Os itens com nome; os raros sem nome ("New Item") e a segunda arma ficam de fora (como no PoB2).
fn items_of(variant: &Value, items: &Value) -> Vec<Item> {
    let Some(slots) = variant["items"].as_object() else { return Vec::new() };
    let mut out = Vec::new();
    for (raw_slot, item_id) in slots {
        let name = match raw_slot.as_str() {
            "BodyArmour" => "Body Armour",
            "Helm" => "Helmet",
            "Weapon2" | "Offhand2" => continue,
            other => other,
        };
        let Some(slot) = slot_of(name) else { continue };
        let key = item_id.as_u64().map(|n| n.to_string()).or_else(|| item_id.as_str().map(str::to_owned)).unwrap_or_default();
        let item = &items[key.as_str()];
        let item_name = text_of(&item["name"]).trim();
        if item_name.is_empty() || item_name == PLACEHOLDER_ITEM_NAME {
            continue;
        }
        out.push(Item {
            slot,
            name: item_name.to_owned(),
            base: String::new(),
            rarity: text_of(&item["rarity"]).to_lowercase(),
            mods: Vec::new(),
            implicit_count: 0,
        });
    }
    out
}

/// O texto rico das notas (o editor Lexical) em texto simples, um parágrafo por linha.
pub fn rich_text(value: &Value) -> String {
    if let Some(html) = value.as_str() {
        return tidy(&strip_html(html));
    }
    fn walk(node: &Value, depth: usize, out: &mut String) {
        if !node.is_object() || depth > MAX_NODE_DEPTH {
            return;
        }
        if node["type"] == "linebreak" {
            out.push('\n');
        } else if let Some(text) = node["text"].as_str() {
            out.push_str(text);
        } else if let Some(label) = node["label"].as_str() {
            out.push_str(label);
        }
        if node["type"] == "listitem" {
            out.push_str("• ");
        }
        for child in list(&node["children"]) {
            walk(child, depth + 1, out);
        }
        if matches!(node["type"].as_str(), Some("paragraph" | "heading" | "listitem" | "quote")) {
            out.push('\n');
        }
    }
    let mut out = String::new();
    walk(if value["root"].is_object() { &value["root"] } else { value }, 0, &mut out);
    tidy(&out)
}

fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => {
                inside = false;
                out.push(' ');
            }
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
}

/// Sem espaço sobrando no fim das linhas e no máximo uma linha em branco seguida.
fn tidy(text: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if line.trim().is_empty() && out.last().is_none_or(|last| last.trim().is_empty()) {
            continue;
        }
        out.push(line);
    }
    out.join("\n").trim().to_owned()
}

fn join_notes(parts: &[String]) -> String {
    let text = parts.iter().filter(|part| !part.is_empty()).cloned().collect::<Vec<_>>().join("\n\n");
    if text.chars().count() > MAX_NOTES_CHARS {
        let cut: String = text.chars().take(MAX_NOTES_CHARS).collect();
        format!("{}…", cut.trim_end())
    } else {
        text
    }
}

fn profile_notes(profile: &Value) -> String {
    let notes = &profile["widgetNotes"];
    join_notes(&[rich_text(&notes["skills"]), rich_text(&notes["passives"]), rich_text(&notes["equipment"])])
}

fn stages_of_profile(profile: &Value, index: usize, items: &Value, names: &GemNames) -> Vec<Stage> {
    let steps = list(&profile["skills"]["steps"]);
    let trees = list(&profile["passives"]["variants"]);
    let gear = list(&profile["equipment"]["variants"]);
    let titles: [Vec<&str>; 3] = [
        steps.iter().map(|s| text_of(&s["name"])).collect(),
        trees.iter().map(|t| text_of(&t["name"])).collect(),
        gear.iter().map(|g| text_of(&g["name"])).collect(),
    ];
    let pairs = super::pair_lists(&titles);
    let name = text_of(&profile["name"]).trim();
    let notes = profile_notes(profile);
    if pairs.is_empty() {
        return vec![make_stage(format!("{}.1", index + 1), name, min_level(profile), Vec::new(), None, Vec::new(), &notes)];
    }
    let many = pairs.len() > 1;
    pairs
        .iter()
        .enumerate()
        .map(|(at, (lead, [s, t, g]))| {
            let lead_at = [*s, *t, *g][*lead].unwrap_or(0);
            let sub = if many { titles[*lead][lead_at].trim() } else { "" };
            let step = s.map(|i| &steps[i]);
            let set = g.map(|i| &gear[i]);
            let level_of = |v: Option<&Value>| v.and_then(min_level);
            // O nível do perfil abre o primeiro passo; os outros usam o do equipamento ou o das gemas.
            let level = if at == 0 {
                min_level(profile).or_else(|| level_of(set)).or_else(|| level_of(step))
            } else {
                level_of(set).or_else(|| level_of(step))
            };
            let title = match (sub.is_empty(), name.is_empty()) {
                (false, false) => format!("{name}: {sub}"),
                (false, true) => sub.to_owned(),
                _ => name.to_owned(),
            };
            make_stage(
                format!("{}.{}", index + 1, at + 1),
                &title,
                level,
                step.map(|step| groups_of(step, names)).unwrap_or_default(),
                t.and_then(|i| tree_of(&trees[i])),
                set.map(|set| items_of(set, items)).unwrap_or_default(),
                if at == 0 { &notes } else { "" },
            )
        })
        .collect()
}

/// "Druid1" vira "Druid": o planner guarda a classe no código da ascendência.
fn class_of(profile: &Value) -> String {
    let code = text_of(&profile["ascendancy"]);
    let letters: String = code.chars().take_while(char::is_ascii_alphabetic).collect();
    if !letters.is_empty() && code[letters.len()..].chars().all(|c| c.is_ascii_digit()) { letters } else { String::new() }
}

/// A build a partir do JSON do planner (o `data` dele vem como texto JSON). `None` quando não é um planner com perfis.
pub fn build_from_planner(json: &str, new: NewBuild, names: &GemNames) -> Option<FollowBuild> {
    let planner: Value = serde_json::from_str(json).ok()?;
    let parsed;
    let data = match &planner["data"] {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).ok()?;
            &parsed
        }
        other => other,
    };
    let profiles = list(&data["profiles"]);
    if profiles.is_empty() {
        return None;
    }
    let stages: Vec<Stage> = profiles
        .iter()
        .enumerate()
        .flat_map(|(index, profile)| stages_of_profile(profile, index, &data["items"], names))
        .filter(Stage::has_content)
        .collect();
    let name = if new.name.trim().is_empty() {
        let title = clean_title(text_of(&planner["name"]));
        if title.is_empty() { text_of(&profiles[0]["name"]).trim().to_owned() } else { title }
    } else {
        new.name.trim().to_owned()
    };
    Some(FollowBuild {
        format: FOLLOW_FORMAT,
        id: new.id,
        name,
        class_name: class_of(&profiles[0]),
        ascendancy: String::new(),
        source: new.source,
        imported_at: new.imported_at,
        notes: String::new(),
        stages,
        pob: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::follow::{Source, SourceKind};

    /// Um planner pequeno, no formato do Maxroll (o `data` é texto JSON), escrito à mão.
    fn planner() -> String {
        let data = serde_json::json!({
            "items": {
                "1": { "name": "Rope Cuffs", "rarity": "magic" },
                "2": { "name": "New Item", "rarity": "rare" },
                "3": { "name": "Polcirkeln", "rarity": "unique" },
                "4": { "name": "Arma Reserva", "rarity": "rare" }
            },
            "profiles": [
                {
                    "name": "Leveling",
                    "ascendancy": "Druid1",
                    "buildMetadata": { "minLevel": 1 },
                    "widgetNotes": { "skills": { "root": { "children": [
                        { "type": "paragraph", "children": [
                            { "type": "text", "text": "Use " },
                            { "type": "embed", "text": "Volcano" },
                            { "type": "text", "text": " cedo." }
                        ]},
                        { "type": "listitem", "children": [{ "type": "text", "text": "vida" }] }
                    ]}}},
                    "skills": { "steps": [
                        { "name": "Act1", "skills": [{ "gems": [
                            { "id": "Metadata/Items/Gems/SkillGemContagion", "level": 20 },
                            { "id": "Metadata/Items/Gem/SupportGemUnleashOne", "level": 1 }
                        ]}]},
                        { "name": "Act2", "skills": [{ "gems": [
                            { "id": "Metadata/Items/Gems/SkillGemFrostBomb", "level": 5 }
                        ]}]}
                    ]},
                    "passives": { "variants": [
                        { "name": "Act1", "history": [10, 11, 11, 12] },
                        { "name": "Act2", "history": [10, 11, 12, { "id": 13 }] }
                    ]},
                    "equipment": { "variants": [
                        { "name": "Act1", "items": { "Gloves": 1, "Helm": 2 } },
                        { "name": "Act2", "items": { "Gloves": 1, "Ring": 3, "Weapon2": 4 }, "buildMetadata": { "minLevel": 16 } }
                    ]}
                },
                { "name": "Endgame", "ascendancy": "Druid1", "buildMetadata": { "minLevel": 68 },
                  "skills": { "steps": [{ "name": "Endgame", "skills": [{ "gems": [{ "id": "Metadata/Items/Gems/SkillGemVolcano" }] }] }] } }
            ]
        });
        serde_json::json!({ "id": "abc", "name": "Grim Spire   Guide", "data": data.to_string() }).to_string()
    }

    fn nova() -> NewBuild {
        NewBuild {
            id: "b1".into(),
            name: String::new(),
            source: Source { kind: SourceKind::Maxroll, url: "https://maxroll.gg/poe2/planner/abc".into() },
            imported_at: 1.0,
            pob: None,
        }
    }

    const LUA: &str = "return {\n\t[\"Metadata/Items/Gems/SkillGemContagion\"] = {\n\t\tname = \"Contagion\",\n\t\ttags = {\n\t\t\tspell = true,\n\t\t},\n\t},\n\t[\"Metadata/Items/Gems/SupportGemUnleash\"] = {\n\t\tname = \"Unleash\",\n\t\tgameId = \"Metadata/Items/Gem/SupportGemUnleashOne\",\n\t\ttags = {\n\t\t\tsupport = true,\n\t\t},\n\t},\n}\n";

    #[test]
    fn o_planner_vira_etapas_por_perfil_e_passo() {
        let nomes = GemNames::from_pob_lua(LUA);
        assert_eq!(nomes.len(), 3, "a chave e o gameId");
        let build = build_from_planner(&planner(), nova(), &nomes).expect("é um planner");
        assert_eq!(build.name, "Grim Spire Guide");
        assert_eq!(build.class_name, "Druid");
        let titulos: Vec<&str> = build.stages.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titulos, ["Leveling: Act1", "Leveling: Act2", "Endgame"]);
        let ids: Vec<&str> = build.stages.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ids, ["1.1", "1.2", "2.1"]);
        let [um, dois, fim] = &build.stages[..] else { panic!() };
        assert_eq!((um.level, dois.level, fim.level), (Some(1), Some(16), Some(68)), "o perfil abre; depois o equipamento");
        assert_eq!(um.act, Some(1), "\"Act1\" no título");
        // Pela tabela do PoB2, mesmo com `Gem/` no lugar de `Gems/`; sem ela, o id vira nome.
        let gemas: Vec<(&str, bool, Option<u32>)> =
            um.groups[0].gems.iter().map(|g| (g.name.as_str(), g.support, g.level)).collect();
        assert_eq!(gemas, [("Contagion", false, Some(20)), ("Unleash", true, Some(1))]);
        assert_eq!(dois.groups[0].gems[0].name, "Frost Bomb");
        assert_eq!(um.tree.as_ref().map(|t| t.nodes.clone()), Some(vec![10, 11, 12]), "sem repetir");
        assert_eq!(dois.tree.as_ref().map(|t| t.nodes.len()), Some(4), "o nó também vem como objeto");
        // O raro sem nome e a segunda arma ficam de fora.
        let itens: Vec<(&str, &str, &str)> = dois.items.iter().map(|i| (i.slot.as_str(), i.name.as_str(), i.rarity.as_str())).collect();
        assert_eq!(itens, [("gloves", "Rope Cuffs", "magic"), ("ring1", "Polcirkeln", "unique")]);
        assert_eq!(um.items.len(), 1);
        assert_eq!(um.notes, "Use Volcano cedo.\n• vida", "as notas do perfil vão na primeira etapa dele");
        assert!(dois.notes.is_empty());
    }

    #[test]
    fn o_que_nao_e_planner_nao_vira_build() {
        let nomes = GemNames::default();
        assert!(build_from_planner("lixo", nova(), &nomes).is_none());
        assert!(build_from_planner(r#"{"data":"{\"profiles\":[]}"}"#, nova(), &nomes).is_none());
        assert!(build_from_planner(r#"{"data":"nao e json"}"#, nova(), &nomes).is_none());
    }

    #[test]
    fn o_guia_diz_qual_planner_usa() {
        let html = r#"<div class="x" data-poe2-profile="z7coxn0y" data-x="1"></div>"#;
        assert_eq!(planner_id_from_guide(html).as_deref(), Some("z7coxn0y"));
        assert_eq!(planner_id_from_guide("<div>nada</div>"), None);
        assert_eq!(planner_url("z7coxn0y").as_deref(), Some("https://planners.maxroll.gg/profiles/poe2/z7coxn0y"));
        assert_eq!(planner_url("../x"), None);
    }

    #[test]
    fn o_id_da_gema_vira_nome() {
        assert_eq!(humanize_game_id("Metadata/Items/Gems/SupportGemMagnifiedEffectTwo"), "Magnified Effect Two");
        assert_eq!(humanize_game_id("Metadata/Items/Gems/SkillGemFrostBomb"), "Frost Bomb");
    }

    #[test]
    fn texto_rico_e_html() {
        assert_eq!(rich_text(&Value::String("<p>Oi</p><p>Tchau &amp; até</p>".into())), "Oi  Tchau & até");
        assert_eq!(rich_text(&Value::Null), "");
    }
}
