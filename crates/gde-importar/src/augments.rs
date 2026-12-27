//! `augments.json`: runas, núcleos d'alma e ídolos, com o efeito por tipo de equipamento, dos dados do Exiled
//! Exchange 2 (MIT, © 2020 Alexander Drozdov / kvan7). Porte do `import-ee2-augments.mjs`.
//!
//! O Exiled Exchange 2 não vem junto: o comando recebe a pasta de uma cópia dele e lê
//! `renderer/public/data/en/items.ndjson` (um item por linha).

use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::base::{gravar_json, Pastas, Recuo, Resultado};
use crate::ordem::comparar;

/// Efeitos de runa que o Exiled Exchange 2 traz sem o filtro do site de trade, e que o site já tem como runa
/// (`/api/trade2/data/stats`): a runa, o texto do efeito na fonte e o filtro. O texto é o mesmo nos dois (o site escreve
/// "second" onde a fonte escreve "seconds"), e a busca por cada filtro foi aceita pelo site: os três primeiros em
/// 16/12/2026 (a fonte já os traz desde a 1.0.103), os outros em 26/12/2026. Quando a fonte trouxer o filtro, vale o
/// dela. Duas "Legacy of" continuam de fora, porque o site só as tem como modificador de único (`explicit`): Ervig's
/// Cane e Rondel de Ezo.
const FILTROS: [(&str, &str, &str); 10] = [
    ("Legacy of Keeper of the Arc", "Runic Influx", "rune.stat_998711981"),
    ("Legacy of Shiversting", "Cannot be Frozen", "rune.stat_876831634"),
    (
        "Legacy of Winter's Bite",
        "Treat Cold Damage as though it was Physical for determining Impale Magnitude",
        "rune.stat_2244366478",
    ),
    ("Legacy of Bluetongue", "#% increased Damage while on Low Mana", "rune.stat_1482170859"),
    ("Legacy of Elevore", "Use a Random Charm when you Deflect a Hit", "rune.stat_1207517985"),
    ("Legacy of Greentusk", "Parried Debuff lasts for an additional # seconds", "rune.stat_1156833964"),
    ("Legacy of Seske's Spoon", "Hits Daze enemies that are on full life", "rune.stat_973826230"),
    (
        "Legacy of The Fallen Formation",
        "Allies in your Presence Regenerate Life equal to #% of your maximum Life per second",
        "rune.stat_839061788",
    ),
    (
        "Legacy of The Fallen Formation",
        "Allies in your Presence Regenerate Mana equal to #% of your maximum Mana per second",
        "rune.stat_420762674",
    ),
    ("Legacy of Wulfsbane", "Intimidate Enemies on Block for # seconds", "rune.stat_3703496511"),
];

pub fn importar(pastas: &Pastas, ee2: &Path) -> Resultado<()> {
    let caminho = ee2.join("renderer/public/data/en/items.ndjson");
    let texto = fs::read_to_string(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let itens = ler(&texto)?;
    let total = itens.len();
    let destino = pastas.gravar("data/augments.json");
    gravar_json(&destino, &Value::Array(itens), Recuo::Compacto)?;
    let tamanho = fs::metadata(&destino).map_or(0, |m| m.len());
    println!("{total} itens -> {} ({} KB)", destino.display(), tamanho / 1024);
    Ok(())
}

fn ler(texto: &str) -> Resultado<Vec<Value>> {
    let mut saida = Vec::new();
    for (n, linha) in texto.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let item: Value = serde_json::from_str(linha).map_err(|e| format!("items.ndjson, linha {}: {e}", n + 1))?;
        let Some(efeitos) = item["augment"].as_array().filter(|a| !a.is_empty()) else { continue };
        let marcas: Vec<&str> = item["tags"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let tipo = if marcas.contains(&"rune") {
            "rune"
        } else if marcas.contains(&"soul_core") {
            "soulcore"
        } else if marcas.contains(&"idol") {
            "idol"
        } else {
            "other"
        };
        let grau = marcas
            .iter()
            .find_map(|m| m.strip_prefix("rune_").or_else(|| m.strip_prefix("soul_core_")))
            .unwrap_or_default();
        let icone = item["icon"].as_str().filter(|i| i.starts_with("https://web.poecdn.com/")).unwrap_or_default();
        let efeitos: Vec<Value> = efeitos
            .iter()
            .filter_map(|efeito| {
                let da_fonte = efeito["tradeId"].as_array().and_then(|ids| ids.first()).cloned();
                let id = da_fonte.or_else(|| {
                    FILTROS
                        .iter()
                        .find(|(nome, texto, _)| item["name"] == *nome && efeito["string"] == *texto)
                        .map(|(_, _, id)| Value::from(*id))
                })?;
                // Campo que falta no item fica de fora, como o `JSON.stringify` faz com `undefined`.
                let mut saida = Map::new();
                for (de, para) in [("categories", "cats"), ("string", "text"), ("values", "values")] {
                    if let Some(valor) = efeito.get(de) {
                        saida.insert(para.into(), valor.clone());
                    }
                }
                if let (Some(texto), Some(valores)) = (efeito["string"].as_str(), saida.get_mut("values")) {
                    em_segundos(texto, valores);
                }
                saida.insert("id".into(), id);
                Some(Value::Object(saida))
            })
            .collect();
        saida.push(json!({
            "name": item["name"],
            "kind": tipo,
            "tier": grau,
            "icon": icone,
            "effects": efeitos,
        }));
    }
    saida.sort_by(|a, b| comparar(a["name"].as_str().unwrap_or_default(), b["name"].as_str().unwrap_or_default()));
    Ok(saida)
}

/// O efeito "por # segundos" que a fonte manda em milissegundos passa para segundos, que é o que o texto diz e o que o
/// site de trade usa no filtro.
///
/// Visto em 26/12/2026: três efeitos vinham assim (4000 no Onslaught dos companheiros, que já estava no app, 8000 na
/// Legacy of Wulfsbane e 1000 na Legacy of Greentusk), e os outros dois em segundos vinham com o número certo (4). No
/// site, a busca por cada um dos três achou anúncios com o valor em segundos e nenhum com o da fonte. Nenhuma runa dura
/// mil segundos: o número de 1000 para cima é milissegundo.
fn em_segundos(texto: &str, valores: &mut Value) {
    if !texto.contains("# second") {
        return;
    }
    for valor in valores.as_array_mut().into_iter().flatten() {
        if let Some(milissegundos) = valor.as_f64().filter(|numero| *numero >= 1000.0) {
            let segundos = milissegundos / 1000.0;
            // Inteiro continua inteiro no arquivo (8, e não 8.0).
            *valor = if segundos.fract() == 0.0 { json!(segundos as i64) } else { json!(segundos) };
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_efeito_em_milissegundos_passa_para_segundos() {
        let runa = |efeito: &str, valores: &str| {
            let linha = format!(r#"{{"name":"Runa","tags":["rune"],"augment":[{{"string":"{efeito}","values":{valores},"tradeId":["rune.1"]}}]}}"#);
            ler(&linha).unwrap()[0]["effects"][0]["values"].clone()
        };
        assert_eq!(runa("Intimidate Enemies on Block for # seconds", "[8000]"), json!([8]));
        assert_eq!(runa("Lasts for an additional # second", "[1500, 4]"), json!([1.5, 4]), "o que já vem em segundos fica");
        assert_eq!(runa("Gain Onslaught for # seconds when your Marks Activate", "[4]"), json!([4]));
        // Fora do "# segundos", o número grande é o da fonte: não é tempo.
        assert_eq!(runa("+# to Accuracy Rating", "[2000]"), json!([2000]));
        assert_eq!(runa("Regenerate #% of maximum Life per second", "[1200]"), json!([1200]));
    }

    #[test]
    fn a_runa_sem_filtro_na_fonte_usa_o_do_site() {
        let runa = |nome: &str, efeito: &str, filtro: &str| {
            format!(r#"{{"name":"{nome}","tags":["rune"],"augment":[{{"string":"{efeito}","tradeId":{filtro}}}]}}"#)
        };
        let id = |linha: String| ler(&linha).unwrap()[0]["effects"][0]["id"].clone();
        assert_eq!(id(runa("Legacy of Shiversting", "Cannot be Frozen", "null")), "rune.stat_876831634");
        assert_eq!(id(runa("Legacy of Shiversting", "Cannot be Frozen", r#"["rune.novo"]"#)), "rune.novo", "a fonte tem a vez");
        assert_eq!(id(runa("Legacy of Shiversting", "outro efeito", "null")), Value::Null, "o filtro é o daquele efeito");
        assert_eq!(
            id(runa("Legacy of Rondel de Ezo", "#% chance to Curse Enemies with Enfeeble on Block", "null")),
            Value::Null,
            "sem filtro de runa no site, fica de fora"
        );
        // Dois efeitos na mesma runa, cada um com o filtro dele.
        let duas = concat!(
            r#"{"name":"Legacy of The Fallen Formation","tags":["rune"],"augment":["#,
            r#"{"string":"Allies in your Presence Regenerate Life equal to #% of your maximum Life per second","tradeId":null},"#,
            r#"{"string":"Allies in your Presence Regenerate Mana equal to #% of your maximum Mana per second","tradeId":null}]}"#,
        );
        let efeitos = ler(duas).unwrap()[0]["effects"].clone();
        assert_eq!((&efeitos[0]["id"], &efeitos[1]["id"]), (&json!("rune.stat_839061788"), &json!("rune.stat_420762674")));
    }

    #[test]
    fn so_o_que_tem_augment_ordenado() {
        let texto = concat!(
            r#"{"name":"Lesser Rune","tags":["rune","rune_lesser"],"icon":"https://web.poecdn.com/a.png","augment":[{"categories":["armour"],"string":"+# life","values":[10],"tradeId":["rune.1","x"]},{"string":"sem id"}]}"#,
            "\n",
            r#"{"name":"Atmohua's Soul Core","tags":["soul_core","soul_core_greater"],"icon":"http://outro/x.png","augment":[{"string":"y","tradeId":["sc.2"]}]}"#,
            "\n\n",
            r#"{"name":"Sem augment","augment":[]}"#,
            "\n",
            r#"{"name":"Idolo","tags":["idol"],"augment":[{"tradeId":["i.3"]}]}"#,
        );
        let itens = ler(texto).unwrap();
        assert_eq!(
            Value::from(itens),
            json!([
                {"name": "Atmohua's Soul Core", "kind": "soulcore", "tier": "greater", "icon": "",
                 "effects": [{"text": "y", "id": "sc.2"}]},
                {"name": "Idolo", "kind": "idol", "tier": "", "icon": "", "effects": [{"id": "i.3"}]},
                {"name": "Lesser Rune", "kind": "rune", "tier": "lesser", "icon": "https://web.poecdn.com/a.png",
                 "effects": [{"cats": ["armour"], "text": "+# life", "values": [10], "id": "rune.1"}]}
            ])
        );
    }
}
