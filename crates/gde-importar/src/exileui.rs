//! Áreas, gemas e modificadores de mapa, dos dados do Exile-UI (MIT, (c) 2022 Lailloken), que por sua vez vêm do Path
//! of Building e do poedb (ver `NOTICE.md`). Porte do `import-exileui-data.mjs` e do `import-map-mods.mjs`.
//!
//! O Exile-UI não vem junto: o comando recebe a pasta de uma cópia dele (`git clone` do repositório) e lê
//! `data/english/[leveltracker] areas 2.json`, `[leveltracker] gems 2.json` e `map-info 2.txt`.

use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::base::{gravar_json, ler_json, numero, parse_float, Pastas, Recuo, Resultado};
use crate::ordem::comparar;

const FONTE: &str = "Derivado do Exile-UI (MIT, (c) 2022 Lailloken) — dados originais de Path of Building e poedb.";

/// O nome oficial (o do cliente em inglês, conferido no poe2db em 01/12/2026) onde o Exile-UI abrevia ou escreve
/// diferente: "Lost City" é "The Lost City", "The Dreadnought" é "Dreadnought". Sem esta tabela, importar de novo
/// desfaria a correção dos nomes de área feita no porte (01/12/2026: 20 áreas e 2 mapas passaram ao nome oficial).
const NOMES_OFICIAIS: &[(&str, &str)] = &[
    ("g1_1", "The Riverbank"),
    ("g1_4", "The Grelwood"),
    ("g1_5", "The Red Vale"),
    ("g1_6", "The Grim Tangle"),
    ("g1_7", "Cemetery of the Eternals"),
    ("g1_8", "Mausoleum of the Praetor"),
    ("g1_9", "Tomb of the Consort"),
    ("g1_10", "Root Hollow"),
    ("g1_11", "Hunting Grounds"),
    ("g1_14", "The Manor Ramparts"),
    ("g2_town", "The Ardura Caravan"),
    ("g2_3", "The Halani Gates"),
    ("g2_3a", "The Halani Gates"),
    ("g2_4_2", "The Lost City"),
    ("g2_5_2", "The Bone Pits"),
    ("g2_7", "The Titan Grotto"),
    ("g2_9_2", "The Spires of Deshar"),
    ("g2_12", "Dreadnought"),
    ("g2_13", "Trial of the Sekhemas"),
    ("g3_2_2", "The Matlan Waterways"),
    ("g3_4", "The Venom Crypts"),
    ("g3_7", "The Azak Bog"),
    ("g3_8", "The Drowned City"),
    ("g3_10_airlock", "The Temple of Chaos"),
    ("g3_17", "The Black Chambers"),
    ("g4_8b", "Arastas"),
    ("g4_11_1b", "Ngakanu"),
    ("p2_town", "The Khari Bazaar"),
    ("p2_1", "The Khari Crossing"),
    ("p2_5", "The Galai Gates"),
    ("p3_7", "The Cuachic Vault"),
    ("g_endgame_town", "The Ziggurat Refuge"),
];

/// `areas.json` e `gems.json`.
pub fn areas_e_gemas(pastas: &Pastas, exileui: &Path) -> Resultado<()> {
    let pasta = exileui.join("data/english");
    let areas = areas(&ler_json(&pasta.join("[leveltracker] areas 2.json"))?)?;
    let gemas = gemas(&ler_json(&pasta.join("[leveltracker] gems 2.json"))?)?;
    let (n_areas, n_gemas) = (areas.len(), gemas.len());
    gravar_json(&pastas.gravar("data/areas.json"), &json!({ "_source": FONTE, "areas": areas }), Recuo::Um)?;
    gravar_json(&pastas.gravar("data/gems.json"), &json!({ "_source": FONTE, "gems": gemas }), Recuo::Um)?;
    println!("áreas: {n_areas}, gemas: {n_gemas}");
    Ok(())
}

fn areas(fonte: &Value) -> Resultado<Vec<Value>> {
    let atos = fonte.as_array().ok_or("areas 2.json: esperava uma lista por ato")?;
    let mut saida = Vec::new();
    for (i, lista) in atos.iter().enumerate() {
        for area in lista.as_array().into_iter().flatten() {
            let id = area["id"].as_str().unwrap_or_default().to_lowercase();
            if id.starts_with("expeditionsubarea") {
                continue;
            }
            let bruto = area["name"].as_str().unwrap_or_default();
            let bruto = bruto.strip_suffix(" (blocked)").or_else(|| bruto.strip_suffix(" (hostile)")).unwrap_or(bruto);
            let nome = NOMES_OFICIAIS
                .iter()
                .find(|(chave, _)| *chave == id)
                .map_or_else(|| maiusculas_de_titulo(bruto), |(_, nome)| (*nome).to_owned());
            let mut registro = Map::new();
            registro.insert("id".into(), Value::from(id.clone()));
            // Os scripts antigos só conheciam oito atos; uma lista a mais fica sem ato, como lá.
            if i < 8 {
                registro.insert("act".into(), Value::from(i + 1));
            }
            registro.insert("name".into(), Value::from(nome));
            if id.ends_with("_town") {
                registro.insert("town".into(), Value::Bool(true));
            }
            if let Some(recomendado) = area["recommendation"].as_str().filter(|r| !r.is_empty()) {
                let mut niveis = recomendado.split('|').map(parse_float);
                registro.insert("levelMin".into(), niveis.next().map_or(Value::Null, numero));
                registro.insert("levelMax".into(), niveis.next().map_or(Value::Null, numero));
            }
            saida.push(Value::Object(registro));
        }
    }
    Ok(saida)
}

/// "the grelwood" → "The Grelwood", com "of", "the", "and", "to" e "in" em minúscula no meio do nome.
fn maiusculas_de_titulo(nome: &str) -> String {
    const PEQUENAS: [&str; 5] = ["of", "the", "and", "to", "in"];
    let palavras: Vec<String> = nome
        .split(' ')
        .enumerate()
        .map(|(i, palavra)| {
            let mut letras = palavra.chars();
            match letras.next() {
                Some(primeira) if (i == 0 || !PEQUENAS.contains(&palavra)) && primeira.is_alphabetic() => {
                    primeira.to_uppercase().chain(letras).collect()
                }
                _ => palavra.to_owned(),
            }
        })
        .collect();
    let junto = palavras.join(" ");
    let regex = regex::Regex::new(r"'S(?-u:\b)").expect("padrão fixo");
    regex.replace_all(&junto, "'s").into_owned()
}

fn gemas(fonte: &Value) -> Resultado<Vec<Value>> {
    let tipos = fonte.as_object().ok_or("gems 2.json: esperava um objeto por tipo de gema")?;
    let mut saida: Vec<Value> = Vec::new();
    for (tipo, lista) in tipos {
        if !["skill", "spirit", "support"].contains(&tipo.as_str()) {
            continue;
        }
        for (nome, valor) in lista.as_object().into_iter().flatten() {
            let (nivel, atributo) = match valor.as_array() {
                Some(par) => (par.first().cloned().unwrap_or(Value::Null), par.get(1).and_then(Value::as_i64)),
                None => (Value::from(0), Some(4)),
            };
            let atributo = match atributo {
                Some(1) => "str",
                Some(2) => "dex",
                Some(3) => "int",
                _ => "none",
            };
            saida.push(json!({ "name": nome, "type": tipo, "tier": nivel, "attr": atributo }));
        }
    }
    // Ordenação estável, como o `Array.sort` do Node: empate fica na ordem em que veio.
    saida.sort_by(|a, b| comparar(a["name"].as_str().unwrap_or_default(), b["name"].as_str().unwrap_or_default()));
    Ok(saida)
}

/// `map-mods.json`: os padrões de texto (em inglês, como no jogo) e o tipo de cada modificador de mapa. Os rótulos e
/// os textos oficiais em português ficam em `map-mods-nomes.tsv`, feito à mão.
pub fn mods_de_mapa(pastas: &Pastas, exileui: &Path) -> Resultado<()> {
    let caminho = exileui.join("data/english/map-info 2.txt");
    let texto = fs::read_to_string(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let mods = ler_mods_de_mapa(&texto);
    let total = mods.len();
    let saida = json!({
        "_source": "Padrões de modificadores de mapa derivados do Exile-UI (MIT, (c) 2022 Lailloken).",
        "mods": mods,
    });
    gravar_json(&pastas.gravar("data/map-mods.json"), &saida, Recuo::Um)?;
    println!("modificadores de mapa: {total}");
    Ok(())
}

fn ler_mods_de_mapa(texto: &str) -> Vec<Value> {
    struct Atual {
        padrao: String,
        tipo: String,
    }
    let mut por_id: Vec<(String, Value)> = Vec::new();
    let mut comecou = false;
    let mut atual: Option<Atual> = None;
    for linha in texto.trim_start_matches('\u{feff}').lines() {
        let linha = linha.split(";##").next().unwrap_or_default().trim();
        if linha.is_empty() {
            continue;
        }
        if let Some(secao) = linha.strip_prefix('[').and_then(|s| s.strip_suffix(']')).filter(|s| !s.is_empty()) {
            let secao = secao.trim();
            if secao == "unknown mod" {
                comecou = true;
            }
            atual = comecou.then(|| Atual { padrao: secao.to_owned(), tipo: String::new() });
            continue;
        }
        let Some(mod_atual) = atual.as_mut() else { continue };
        let Some((chave, valor)) = linha.split_once('=') else { continue };
        let chave = chave.trim_end();
        if chave.is_empty() || !chave.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            continue;
        }
        let valor = valor.trim();
        if chave == "type" {
            mod_atual.tipo = valor.to_owned();
        }
        if chave == "ID" {
            let id = format!("{valor:0>3}");
            let posicao = match por_id.iter().position(|(chave, _)| *chave == id) {
                Some(p) => p,
                None => {
                    por_id.push((id.clone(), json!({ "id": id, "type": mod_atual.tipo, "patterns": [] })));
                    por_id.len() - 1
                }
            };
            if mod_atual.padrao != "unknown mod" {
                let partes: Vec<&str> = mod_atual.padrao.split('|').collect();
                if let Some(padroes) = por_id[posicao].1["patterns"].as_array_mut() {
                    padroes.push(json!(partes));
                }
            }
        }
    }
    let mut mods: Vec<Value> = por_id.into_iter().map(|(_, m)| m).collect();
    mods.sort_by(|a, b| comparar(a["id"].as_str().unwrap_or_default(), b["id"].as_str().unwrap_or_default()));
    mods
}

#[cfg(test)]
mod testes {
    use super::*;

    fn assets(arquivo: &str) -> Value {
        let caminho = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data").join(arquivo);
        serde_json::from_str(&fs::read_to_string(caminho).unwrap()).unwrap()
    }

    #[test]
    fn maiusculas_como_o_script_antigo() {
        assert_eq!(maiusculas_de_titulo("the grelwood"), "The Grelwood");
        assert_eq!(maiusculas_de_titulo("cemetery of the eternals"), "Cemetery of the Eternals");
        assert_eq!(maiusculas_de_titulo("KINGS'S MARCH"), "KINGS's MARCH");
        assert_eq!(maiusculas_de_titulo("doryani's triumph"), "Doryani's Triumph");
    }

    #[test]
    fn areas_com_nome_oficial_nivel_e_cidade() {
        let fonte = json!([
            [
                {"id": "G1_town", "name": "clearfell encampment"},
                {"id": "G2_4_2", "name": "lost city (hostile)", "recommendation": "22|23.5"},
                {"id": "ExpeditionSubArea_1", "name": "x"}
            ],
            [], [], [], [], [], [], [],
            [{"id": "x_9", "name": "nine"}]
        ]);
        let areas = areas(&fonte).unwrap();
        assert_eq!(areas[0], json!({"id": "g1_town", "act": 1, "name": "Clearfell Encampment", "town": true}));
        assert_eq!(areas[1], json!({"id": "g2_4_2", "act": 1, "name": "The Lost City", "levelMin": 22, "levelMax": 23.5}));
        assert_eq!(areas[2], json!({"id": "x_9", "name": "Nine"}), "o nono ato fica sem número, como no script antigo");
        assert_eq!(areas.len(), 3);
    }

    /// Todo nome oficial da tabela é o que o `areas.json` de hoje usa para aquele código: a tabela não desfaz nada.
    #[test]
    fn a_tabela_de_nomes_bate_com_o_areas_json() {
        let dados = assets("areas.json");
        for (id, nome) in NOMES_OFICIAIS {
            let area = dados["areas"].as_array().unwrap().iter().find(|a| a["id"] == *id);
            assert_eq!(area.map(|a| a["name"].clone()), Some(Value::from(*nome)), "{id}");
        }
    }

    #[test]
    fn gemas_ordenadas_e_com_atributo() {
        let fonte = json!({
            "skill": {"Kelari's Malediction": [3, 3], "Kelari, the Tainted Sands": [1, 2], "Arc": 7},
            "other": {"x": [1, 1]},
            "support": {"arc support": [1, 9]}
        });
        let gemas = gemas(&fonte).unwrap();
        let nomes: Vec<&str> = gemas.iter().map(|g| g["name"].as_str().unwrap()).collect();
        assert_eq!(nomes, ["Arc", "arc support", "Kelari, the Tainted Sands", "Kelari's Malediction"]);
        assert_eq!(gemas[0], json!({"name": "Arc", "type": "skill", "tier": 0, "attr": "none"}));
        assert_eq!(gemas[3]["attr"], "int");
        assert_eq!(gemas[1]["attr"], "none");
    }

    #[test]
    fn mods_de_mapa_juntam_padroes_pelo_id() {
        let texto = "\u{feff}[mod types]\nID=999\n[unknown mod]\ntype=x\nID=0\n\
                     [monsters deal # extra cold|cold] ;## comentário\ntype = 2\nID = 7\n\
                     [player has less recovery]\ntype=3\nID=7\n[sem id]\ntype=1\n";
        let mods = ler_mods_de_mapa(texto);
        assert_eq!(
            Value::from(mods),
            json!([
                {"id": "000", "type": "x", "patterns": []},
                {"id": "007", "type": "2", "patterns": [["monsters deal # extra cold", "cold"], ["player has less recovery"]]}
            ])
        );
    }
}
