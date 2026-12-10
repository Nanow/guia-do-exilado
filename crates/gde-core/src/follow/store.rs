//! O arquivo da build seguida (`follow/<id>.json`): o que entra, o que é recusado e as mudanças que o jogador faz.
//!
//! Porte do `follow-store.cjs` do `upstream` (MIT), sem o disco (quem lê e grava é o `gde-platform`). O arquivo pode ter
//! sido mexido à mão ou gravado por outra versão: cada campo é conferido, o estranho cai no padrão, e uma build sem etapa
//! nenhuma é recusada inteira. Os limites impedem que uma build enorme cresça além do que a leitura aceita.

use serde_json::{Map, Value};

use super::{
    FollowBuild, Gem, Group, Item, LevelFrom, PobLink, Source, SourceKind, Stage, Tree, FOLLOW_FORMAT, MAX_LEVEL,
};

/// Quantas builds ficam guardadas; a seguida nunca sai.
pub const BUILDS_KEPT: usize = 5;
/// O maior arquivo que se lê.
pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;

/// Os limites de cada lista e texto.
pub const MAX_STAGES: usize = 60;
pub const MAX_GROUPS: usize = 40;
pub const MAX_GEMS: usize = 12;
pub const MAX_NODES: usize = 3000;
pub const MAX_ITEMS: usize = 40;
pub const MAX_MODS: usize = 40;
pub const MAX_TEXT: usize = 300;
pub const MAX_NOTES: usize = 8000;

/// O id serve de nome de arquivo: só minúsculas, números e hífen.
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// Um id novo, como o do `upstream`: o instante em base 36 e 3 bytes ao acaso em hexadecimal.
pub fn new_id(now_ms: u64, random: [u8; 3]) -> String {
    let mut n = now_ms;
    let mut digits = Vec::new();
    loop {
        let d = (n % 36) as u8;
        digits.push(if d < 10 { b'0' + d } else { b'a' + d - 10 });
        n /= 36;
        if n == 0 {
            break;
        }
    }
    digits.reverse();
    let head = String::from_utf8(digits).unwrap_or_default();
    format!("{head}-{:02x}{:02x}{:02x}", random[0], random[1], random[2])
}

fn text(value: Option<&Value>, max: usize) -> String {
    match value {
        Some(Value::String(s)) => s.chars().take(max).collect(),
        _ => String::new(),
    }
}

fn int(value: Option<&Value>) -> Option<i64> {
    let v = value?;
    v.as_i64().or_else(|| v.as_f64().filter(|f| f.fract() == 0.0 && f.is_finite()).map(|f| f as i64))
}

fn level(value: Option<&Value>) -> Option<u32> {
    int(value).filter(|n| (1..=i64::from(MAX_LEVEL)).contains(n)).map(|n| n as u32)
}

fn list(value: Option<&Value>, max: usize) -> &[Value] {
    match value {
        Some(Value::Array(items)) => &items[..items.len().min(max)],
        _ => &[],
    }
}

fn finite(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).filter(|f| f.is_finite()).unwrap_or(0.0)
}

fn clean_gem(raw: &Value) -> Option<Gem> {
    let map = raw.as_object()?;
    let name = text(map.get("name"), MAX_TEXT);
    if name.is_empty() {
        return None;
    }
    Some(Gem {
        name,
        support: map.get("support") == Some(&Value::Bool(true)),
        level: int(map.get("level")).and_then(|n| u32::try_from(n).ok()),
        game_id: text(map.get("gameId"), MAX_TEXT),
    })
}

fn clean_group(raw: &Value) -> Option<Group> {
    let map = raw.as_object()?;
    let gems: Vec<Gem> = list(map.get("gems"), MAX_GEMS).iter().filter_map(clean_gem).collect();
    (!gems.is_empty()).then(|| Group {
        label: text(map.get("label"), MAX_TEXT),
        enabled: map.get("enabled") != Some(&Value::Bool(false)),
        gems,
    })
}

fn clean_tree(raw: Option<&Value>) -> Option<Tree> {
    let map = raw?.as_object()?;
    let nodes: Vec<u32> =
        list(map.get("nodes"), MAX_NODES).iter().filter_map(|n| int(Some(n))).filter_map(|n| u32::try_from(n).ok()).collect();
    (!nodes.is_empty()).then(|| Tree {
        version: text(map.get("version"), MAX_TEXT),
        class_id: int(map.get("classId")),
        ascend_class_id: int(map.get("ascendClassId")),
        nodes,
    })
}

fn valid_slot(slot: &str) -> bool {
    if super::SLOT_ORDER.contains(&slot) {
        return true;
    }
    ["flask", "charm"].iter().any(|kind| {
        slot.strip_prefix(kind).is_some_and(|digit| digit.len() == 1 && digit.bytes().all(|b| b.is_ascii_digit()))
    })
}

fn clean_item(raw: &Value) -> Option<Item> {
    let map = raw.as_object()?;
    let slot = text(map.get("slot"), MAX_TEXT);
    let name = text(map.get("name"), MAX_TEXT);
    if !valid_slot(&slot) || name.is_empty() {
        return None;
    }
    Some(Item {
        slot,
        name,
        base: text(map.get("base"), MAX_TEXT),
        rarity: text(map.get("rarity"), MAX_TEXT),
        mods: list(map.get("mods"), MAX_MODS).iter().filter_map(Value::as_str).map(|m| m.chars().take(MAX_TEXT).collect()).collect(),
        implicit_count: int(map.get("implicitCount")).and_then(|n| u32::try_from(n).ok()).unwrap_or(0),
    })
}

fn clean_stage(raw: &Value) -> Option<Stage> {
    let map = raw.as_object()?;
    let level_from = match map.get("levelFrom").and_then(Value::as_str) {
        Some("source") => Some(LevelFrom::Source),
        Some("title") => Some(LevelFrom::Title),
        _ => None,
    };
    Some(Stage {
        id: text(map.get("id"), MAX_TEXT),
        title: text(map.get("title"), MAX_TEXT),
        level: level(map.get("level")),
        level_from,
        act: int(map.get("act")).and_then(|n| u32::try_from(n).ok()),
        user_level: level(map.get("userLevel")),
        skipped: map.get("skipped") == Some(&Value::Bool(true)),
        groups: list(map.get("groups"), MAX_GROUPS).iter().filter_map(clean_group).collect(),
        tree: clean_tree(map.get("tree")),
        items: list(map.get("items"), MAX_ITEMS).iter().filter_map(clean_item).collect(),
        notes: text(map.get("notes"), MAX_NOTES),
    })
}

fn clean_pob(raw: Option<&Value>) -> Option<PobLink> {
    let map = raw?.as_object()?;
    let profile_id = text(map.get("profileId"), 80);
    let xml_path = text(map.get("xmlPath"), 1000);
    if profile_id.is_empty() || !xml_path.to_ascii_lowercase().ends_with(".xml") {
        return None;
    }
    Some(PobLink { profile_id, xml_path, mtime_ms: finite(map.get("mtimeMs")) })
}

/// A build lida de um arquivo; `None` quando não é uma build seguida deste formato.
pub fn clean_build(raw: &Value) -> Option<FollowBuild> {
    let map: &Map<String, Value> = raw.as_object()?;
    let id = map.get("id").and_then(Value::as_str).filter(|id| valid_id(id))?;
    if int(map.get("format")) != Some(i64::from(FOLLOW_FORMAT)) {
        return None;
    }
    let stages: Vec<Stage> = list(map.get("stages"), MAX_STAGES).iter().filter_map(clean_stage).collect();
    if stages.is_empty() {
        return None;
    }
    let source = map.get("source").and_then(Value::as_object);
    Some(FollowBuild {
        format: FOLLOW_FORMAT,
        id: id.to_owned(),
        name: text(map.get("name"), MAX_TEXT),
        class_name: text(map.get("className"), MAX_TEXT),
        ascendancy: text(map.get("ascendancy"), MAX_TEXT),
        source: Source {
            kind: source.and_then(|s| s.get("kind")).and_then(Value::as_str).and_then(SourceKind::parse).unwrap_or_default(),
            url: text(source.and_then(|s| s.get("url")), 2000),
        },
        imported_at: finite(map.get("importedAt")),
        notes: text(map.get("notes"), MAX_NOTES),
        stages,
        pob: clean_pob(map.get("pob")),
    })
}

/// A build lida do texto de um arquivo.
pub fn parse(text: &str) -> Option<FollowBuild> {
    if text.len() as u64 > MAX_FILE_BYTES {
        return None;
    }
    clean_build(&serde_json::from_str(text).ok()?)
}

/// O texto para gravar; `None` quando a build não passaria na leitura (sem etapa, id inválido) ou ficaria grande demais.
pub fn to_json(build: &FollowBuild) -> Option<String> {
    let value = serde_json::to_value(build).ok()?;
    let clean = clean_build(&value)?;
    let text = serde_json::to_string(&clean).ok()?;
    (text.len() as u64 <= MAX_FILE_BYTES).then_some(text)
}

/// As builds a apagar para ficarem só [`BUILDS_KEPT`]: as mais antigas, nunca a seguida. `saved` vem da mais nova para a
/// mais antiga.
pub fn to_prune<'a>(saved: &'a [String], keep: &str) -> Vec<&'a str> {
    saved.iter().map(String::as_str).filter(|id| *id != keep).skip(BUILDS_KEPT.saturating_sub(1)).collect()
}

/// A build com o nível de início que o jogador escolheu numa etapa (`None` volta ao da build); `None` quando a etapa não
/// existe.
pub fn with_stage_level(build: &FollowBuild, stage_id: &str, user_level: Option<u32>) -> Option<FollowBuild> {
    let at = build.stages.iter().position(|stage| stage.id == stage_id)?;
    let mut next = build.clone();
    next.stages[at].user_level = user_level.filter(|n| (1..=MAX_LEVEL).contains(n));
    Some(next)
}

/// A build com uma etapa pulada (um caminho que o jogador não segue) ou de volta. `None` quando a etapa não existe ou
/// quando seria pulada a última que sobra: uma build sem etapa não teria o que mostrar.
pub fn with_stage_skip(build: &FollowBuild, stage_id: &str, skipped: bool) -> Option<FollowBuild> {
    let at = build.stages.iter().position(|stage| stage.id == stage_id)?;
    if skipped && !build.stages.iter().any(|stage| stage.id != stage_id && !stage.skipped) {
        return None;
    }
    let mut next = build.clone();
    next.stages[at].skipped = skipped;
    Some(next)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn build() -> FollowBuild {
        FollowBuild {
            format: FOLLOW_FORMAT,
            id: "m1abc-0a0b0c".into(),
            name: "Deadeye".into(),
            class_name: "Ranger".into(),
            ascendancy: "Deadeye".into(),
            source: Source { kind: SourceKind::Pobbin, url: "https://pobb.in/abc".into() },
            imported_at: 1.0,
            notes: String::new(),
            stages: vec![
                Stage {
                    id: "1".into(),
                    title: "Act 1".into(),
                    act: Some(1),
                    groups: vec![Group { label: String::new(), enabled: true, gems: vec![Gem { name: "Spark".into(), ..Gem::default() }] }],
                    ..Stage::default()
                },
                Stage { id: "2".into(), title: "Endgame".into(), notes: "fim".into(), ..Stage::default() },
            ],
            pob: None,
        }
    }

    #[test]
    fn id_novo_e_valido() {
        let id = new_id(1_733_800_000_000, [0x0a, 0xff, 0x01]);
        assert!(valid_id(&id), "{id}");
        assert!(id.ends_with("-0aff01"));
        assert_eq!(new_id(0, [0, 0, 0]), "0-000000");
        assert!(!valid_id("../x"));
        assert!(!valid_id("ABC"));
        assert!(!valid_id(""));
    }

    #[test]
    fn grava_e_le_de_volta_igual() {
        let original = build();
        let text = to_json(&original).unwrap();
        assert_eq!(parse(&text).unwrap(), original);
        // O formato do `upstream`: camelCase e os vazios como `null`.
        let value: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(value["className"], "Ranger");
        assert_eq!(value["source"]["kind"], "pobbin");
        assert_eq!(value["stages"][0]["userLevel"], Value::Null);
        assert_eq!(value["pob"], Value::Null);
    }

    #[test]
    fn arquivo_mexido_cai_no_padrao_campo_a_campo() {
        let raw = json!({
            "format": 1, "id": "x-1", "name": 5, "source": { "kind": "outro", "url": "u" }, "importedAt": "ontem",
            "stages": [
                { "id": "1", "title": "A", "level": 500, "userLevel": 30, "skipped": "sim",
                  "groups": [{ "gems": [{ "name": "" }, { "name": "Spark", "support": "não", "level": -1 }] }, { "gems": [] }],
                  "tree": { "nodes": [1, "2", -3, 4.0] },
                  "items": [{ "slot": "ring9", "name": "x" }, { "slot": "flask1", "name": "Frasco", "mods": ["a", 2] }] },
                "lixo"
            ],
            "pob": { "profileId": "p", "xmlPath": "C:/build.txt" }
        });
        let got = clean_build(&raw).unwrap();
        assert_eq!(got.name, "");
        assert_eq!(got.source.kind, SourceKind::Pob);
        assert_eq!(got.imported_at, 0.0);
        assert_eq!(got.stages.len(), 1);
        let stage = &got.stages[0];
        assert_eq!((stage.level, stage.user_level, stage.skipped), (None, Some(30), false));
        assert_eq!(stage.groups.len(), 1);
        assert_eq!(stage.groups[0].gems, [Gem { name: "Spark".into(), support: false, level: None, game_id: String::new() }]);
        assert_eq!(stage.tree.as_ref().unwrap().nodes, [1, 4]);
        assert_eq!(stage.items.len(), 1);
        assert_eq!(stage.items[0].mods, ["a"]);
        assert_eq!(got.pob, None, "o link para um arquivo que não é .xml é recusado");
    }

    #[test]
    fn recusa_o_que_nao_e_build_seguida() {
        assert!(clean_build(&json!({ "format": 2, "id": "a", "stages": [{ "id": "1" }] })).is_none(), "outro formato");
        assert!(clean_build(&json!({ "format": 1, "id": "A B", "stages": [{ "id": "1" }] })).is_none(), "id inválido");
        assert!(clean_build(&json!({ "format": 1, "id": "a", "stages": [] })).is_none(), "sem etapa");
        assert!(parse("não é json").is_none());
        let empty = FollowBuild { stages: Vec::new(), ..build() };
        assert!(to_json(&empty).is_none(), "build sem etapa não é gravada");
    }

    #[test]
    fn so_cinco_builds_e_a_seguida_fica() {
        let saved: Vec<String> = ["f", "e", "d", "c", "b", "a"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(to_prune(&saved, "f"), ["a"]);
        assert_eq!(to_prune(&saved, "a"), ["b"], "a seguida é a mais antiga: sai a mais antiga das outras");
    }

    #[test]
    fn nivel_e_etapa_pulada() {
        let b = build();
        assert_eq!(with_stage_level(&b, "2", Some(70)).unwrap().stages[1].user_level, Some(70));
        assert_eq!(with_stage_level(&b, "2", Some(0)).unwrap().stages[1].user_level, None, "nível inválido volta ao da build");
        assert!(with_stage_level(&b, "9", Some(10)).is_none());
        let skipped = with_stage_skip(&b, "1", true).unwrap();
        assert!(skipped.stages[0].skipped);
        assert!(with_stage_skip(&skipped, "2", true).is_none(), "a última etapa não pode ser pulada");
        assert!(!with_stage_skip(&skipped, "1", false).unwrap().stages[0].skipped);
        assert!(with_stage_skip(&b, "nada", true).is_none());
    }
}
