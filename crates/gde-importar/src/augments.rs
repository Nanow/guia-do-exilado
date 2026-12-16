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

/// Runas que o Exiled Exchange 2 traz sem o filtro do site de trade, e que o site já tem como runa: o texto é o mesmo
/// nos dois (`/api/trade2/data/stats`), e a busca por elas foi aceita em 16/12/2026. Quando a fonte trouxer o filtro,
/// vale o dela. As outras seis "Legacy of" sem filtro só existem no site como modificador de único (`explicit`).
const FILTROS: [(&str, &str); 3] = [
    ("Legacy of Keeper of the Arc", "rune.stat_998711981"),
    ("Legacy of Shiversting", "rune.stat_876831634"),
    ("Legacy of Winter's Bite", "rune.stat_2244366478"),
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
                    FILTROS.iter().find(|(nome, _)| item["name"] == *nome).map(|(_, id)| Value::from(*id))
                })?;
                // Campo que falta no item fica de fora, como o `JSON.stringify` faz com `undefined`.
                let mut saida = Map::new();
                for (de, para) in [("categories", "cats"), ("string", "text"), ("values", "values")] {
                    if let Some(valor) = efeito.get(de) {
                        saida.insert(para.into(), valor.clone());
                    }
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

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_runa_sem_filtro_na_fonte_usa_o_do_site() {
        let runa = |nome: &str, filtro: &str| {
            format!(r#"{{"name":"{nome}","tags":["rune"],"augment":[{{"string":"x","tradeId":{filtro}}}]}}"#)
        };
        let id = |linha: String| ler(&linha).unwrap()[0]["effects"][0]["id"].clone();
        assert_eq!(id(runa("Legacy of Shiversting", "null")), "rune.stat_876831634");
        assert_eq!(id(runa("Legacy of Shiversting", r#"["rune.novo"]"#)), "rune.novo", "a fonte tem a vez");
        assert_eq!(id(runa("Legacy of Redbeak", "null")), Value::Null, "sem filtro de runa no site, fica de fora");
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
