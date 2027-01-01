//! `augments.json`: runas, núcleos d'alma e ídolos, com o efeito por tipo de equipamento, dos dados do Exiled
//! Exchange 2 (MIT, © 2020 Alexander Drozdov / kvan7). Porte do `import-ee2-augments.mjs`.
//!
//! O Exiled Exchange 2 não vem junto: o comando recebe a pasta de uma cópia dele e lê
//! `renderer/public/data/en/items.ndjson` (um item por linha) e o `stats.ndjson` ao lado, que diz como o site guarda cada
//! efeito.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::base::{gravar_json, numero, Pastas, Recuo, Resultado};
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

struct RunaQueFalta {
    nome: &'static str,
    grau: &'static str,
    tipos: &'static [&'static str],
    efeito: &'static str,
    valor: i64,
    filtro: &'static str,
}

/// Runas que o site de trade e o PoB2 têm e a fonte ainda não (visto em 01/01/2027, com o PoB2 0.28.1). Quando a fonte
/// trouxer a runa, vale a dela.
const QUE_FALTAM: [RunaQueFalta; 1] = [RunaQueFalta {
    nome: "Lesser Charging Rune",
    grau: "lesser",
    tipos: &["Helmet", "Body Armour", "Boots", "Gloves", "Buckler", "Focus", "Shield"],
    efeito: "#% increased Runic Ward Regeneration Rate",
    valor: 8,
    filtro: "rune.stat_2392260628",
}];

/// Efeitos que a fonte traz com o número errado: a runa, o filtro, o número dela e o certo. O da Rune of Liberation é de
/// 0,3 metro no texto do jogo (PoB2) e vinha como 0,03.
const NUMEROS: [(&str, &str, f64, f64); 1] = [("Rune of Liberation", "rune.stat_258119672", 0.03, 0.3)];

pub fn importar(pastas: &Pastas, ee2: &Path) -> Resultado<()> {
    let caminho = ee2.join("renderer/public/data/en/items.ndjson");
    let texto = fs::read_to_string(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let caminho = ee2.join("renderer/public/data/en/stats.ndjson");
    let stats = fs::read_to_string(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?;
    let mut itens = ler(&texto, &ler_stats(&stats)?)?;
    completar(&mut itens);
    let total = itens.len();
    let destino = pastas.gravar("data/augments.json");
    gravar_json(&destino, &Value::Array(itens), Recuo::Compacto)?;
    let tamanho = fs::metadata(&destino).map_or(0, |m| m.len());
    println!("{total} itens -> {} ({} KB)", destino.display(), tamanho / 1024);
    Ok(())
}

/// O que o `stats.ndjson` diz de um filtro do site: o nome interno do efeito (`life_regeneration_rate_per_minute_%`) e o
/// texto do site.
#[derive(Debug, Clone, Default)]
struct Filtro {
    interno: String,
    site: String,
}

fn ler_stats(texto: &str) -> Resultado<HashMap<String, Filtro>> {
    let mut saida = HashMap::new();
    for (n, linha) in texto.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let valor: Value = serde_json::from_str(linha).map_err(|e| format!("stats.ndjson, linha {}: {e}", n + 1))?;
        let varios = valor["stats"].as_array().cloned();
        for stat in varios.unwrap_or_else(|| vec![valor]) {
            let texto = |campo: &str| stat[campo].as_str().unwrap_or_default().to_owned();
            for id in stat["trade"]["ids"]["rune"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                saida.insert(id.to_owned(), Filtro { interno: texto("id"), site: texto("ref") });
            }
        }
    }
    Ok(saida)
}

/// Os números de cada efeito da runa.
///
/// A fonte manda, em cada efeito, os números de **todos** os efeitos da runa naquele tipo de equipamento, na ordem deles
/// (visto em 01/01/2027): os dois da Legacy of Quill Rain vêm com `[50, -20]`, e são 50% de velocidade de ataque e -20% de
/// dano. Efeito sem número no texto também ocupa um lugar (o `[1, 40]` da Legacy of Candlemaker). Só separa quando a
/// conta fecha; quando não fecha, os números ficam como vieram.
fn valores_de_cada(efeitos: &[Value]) -> Vec<Option<Value>> {
    let lugares = |efeito: &Value| efeito["string"].as_str().map_or(1, |texto| texto.matches('#').count().max(1));
    let quantos = |efeito: &Value| efeito["values"].as_array().map_or(0, Vec::len);
    efeitos
        .iter()
        .enumerate()
        .map(|(n, efeito)| {
            let valores = efeito["values"].as_array()?;
            let junto = |outro: &&Value| outro["categories"] == efeito["categories"] && quantos(outro) == valores.len();
            let antes: usize = efeitos[..n].iter().filter(junto).map(lugares).sum();
            let total: usize = efeitos.iter().filter(junto).map(lugares).sum();
            if total != valores.len() {
                return Some(Value::from(valores.clone()));
            }
            Some(Value::from(valores[antes..antes + lugares(efeito)].to_vec()))
        })
        .collect()
}

fn ler(texto: &str, filtros: &HashMap<String, Filtro>) -> Resultado<Vec<Value>> {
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
        let numeros = valores_de_cada(efeitos);
        let efeitos: Vec<Value> = efeitos
            .iter()
            .zip(numeros)
            .filter_map(|(efeito, numeros)| {
                let da_fonte = efeito["tradeId"].as_array().and_then(|ids| ids.first()).cloned();
                let id = da_fonte.or_else(|| {
                    FILTROS
                        .iter()
                        .find(|(nome, texto, _)| item["name"] == *nome && efeito["string"] == *texto)
                        .map(|(_, _, id)| Value::from(*id))
                })?;
                // Campo que falta no item fica de fora, como o `JSON.stringify` faz com `undefined`.
                let mut saida = Map::new();
                let campos = [("cats", efeito.get("categories").cloned()), ("values", numeros)];
                saida.extend(campos.into_iter().filter_map(|(nome, valor)| Some((nome.to_owned(), valor?))));
                if let Some(texto) = efeito["string"].as_str() {
                    let mut texto = texto.to_owned();
                    if let Some(valores) = saida.get_mut("values") {
                        let filtro = id.as_str().and_then(|id| filtros.get(id)).cloned().unwrap_or_default();
                        em_segundos(&texto, valores);
                        por_segundo(&filtro.interno, valores);
                        no_sentido_do_site(&filtro.site, &mut texto, valores);
                        for (_, _, errado, certo) in NUMEROS.iter().filter(|(nome, filtro, ..)| item["name"] == *nome && id == *filtro) {
                            for valor in valores.as_array_mut().into_iter().flatten().filter(|valor| **valor == *errado) {
                                *valor = numero(*certo);
                            }
                        }
                    }
                    saida.insert("text".into(), texto.into());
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
    ordenar(&mut saida);
    Ok(saida)
}

fn ordenar(runas: &mut [Value]) {
    runas.sort_by(|a, b| comparar(a["name"].as_str().unwrap_or_default(), b["name"].as_str().unwrap_or_default()));
}

/// Acrescenta as runas que a fonte ainda não tem ([`QUE_FALTAM`]).
fn completar(runas: &mut Vec<Value>) {
    for falta in QUE_FALTAM {
        if !runas.iter().any(|runa| runa["name"] == falta.nome) {
            let efeitos = json!([{"cats": falta.tipos, "text": falta.efeito, "values": [falta.valor], "id": falta.filtro}]);
            runas.push(json!({"name": falta.nome, "kind": "rune", "tier": falta.grau, "icon": "", "effects": efeitos}));
        }
    }
    ordenar(runas);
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

/// O efeito que o jogo guarda por minuto (o nome interno diz: `..._per_minute`) passa para o valor por segundo, que é o
/// que o texto e o site escrevem. As Rebirth Runes vinham com 21 a 30% de vida por segundo, e são de 0,35 a 0,5%.
///
/// A fonte já converte alguns (os 3 de vida por segundo da Legacy of Erian's Cobble, os 0,3 de carga do Idol of
/// Maxarius), sem marcar quais. Menos de 12 por minuto seria menos de 0,2 por segundo, e nenhuma runa dá tão pouco: daí
/// para baixo, o número já é por segundo.
fn por_segundo(interno: &str, valores: &mut Value) {
    if !interno.contains("per_minute") {
        return;
    }
    for valor in valores.as_array_mut().into_iter().flatten() {
        if let Some(minuto) = valor.as_f64().filter(|numero| *numero >= 12.0) {
            *valor = numero((minuto / 60.0 * 1000.0).round() / 1000.0);
        }
    }
}

/// O efeito que o site guarda no sentido contrário do da fonte (`#% reduced effect of Curses on you`, e a fonte manda
/// `#% increased effect…` com -50) passa para o sentido do site: o texto do site, com o número positivo.
fn no_sentido_do_site(site: &str, texto: &mut String, valores: &mut Value) {
    const PARES: [(&str, &str); 2] = [("increased", "reduced"), ("more", "less")];
    let contrario = PARES.iter().any(|(mais, menos)| texto.replacen(mais, menos, 1) == site && *texto != site);
    let Some([valor]) = valores.as_array_mut().map(Vec::as_mut_slice) else { return };
    if let Some(negativo) = valor.as_f64().filter(|numero| contrario && *numero < 0.0) {
        *valor = numero(-negativo);
        site.clone_into(texto);
    }
}

#[cfg(test)]
mod testes {

    use super::*;

    #[test]
    fn o_efeito_em_milissegundos_passa_para_segundos() {
        let runa = |efeito: &str, valores: &str| {
            let linha = format!(r#"{{"name":"Runa","tags":["rune"],"augment":[{{"string":"{efeito}","values":{valores},"tradeId":["rune.1"]}}]}}"#);
            ler(&linha, &HashMap::new()).unwrap()[0]["effects"][0]["values"].clone()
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
        let id = |linha: String| ler(&linha, &HashMap::new()).unwrap()[0]["effects"][0]["id"].clone();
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
        let efeitos = ler(duas, &HashMap::new()).unwrap()[0]["effects"].clone();
        assert_eq!((&efeitos[0]["id"], &efeitos[1]["id"]), (&json!("rune.stat_839061788"), &json!("rune.stat_420762674")));
    }

    /// Uma runa com os efeitos dados, no formato da fonte, e os valores de cada efeito depois de lida.
    fn valores(nome: &str, efeitos: &Value, filtros: &HashMap<String, Filtro>) -> Vec<(Value, Value)> {
        let linha = json!({"name": nome, "tags": ["rune"], "augment": efeitos}).to_string();
        let itens = ler(&linha, filtros).unwrap();
        let efeitos = itens[0]["effects"].as_array().unwrap();
        efeitos.iter().map(|efeito| (efeito["text"].clone(), efeito["values"].clone())).collect()
    }

    #[test]
    fn cada_efeito_fica_com_os_numeros_dele() {
        let sem_filtros = HashMap::new();
        let arco = json!([
            {"categories": ["Bow"], "string": "#% increased Attack Speed", "values": [50, -20], "tradeId": ["rune.1"]},
            {"categories": ["Bow"], "string": "#% more Attack Damage", "values": [50, -20], "tradeId": ["rune.2"]},
            {"categories": ["Gloves"], "string": "#% increased Damage", "values": [7], "tradeId": ["rune.3"]}
        ]);
        let numeros: Vec<Value> = valores("Legacy of Quill Rain", &arco, &sem_filtros).into_iter().map(|(_, v)| v).collect();
        assert_eq!(numeros, [json!([50]), json!([-20]), json!([7])]);

        // O efeito sem número também ocupa um lugar, e o que ficou sem filtro do site (fora da lista) também.
        let luva = json!([
            {"categories": ["Gloves"], "string": "Flammability Magnitude is doubled", "values": [1, 23, 34]},
            {"categories": ["Gloves"], "string": "Adds # to # Fire damage", "values": [1, 23, 34], "tradeId": ["rune.2"]}
        ]);
        assert_eq!(valores("Legacy of Candlemaker", &luva, &sem_filtros)[0].1, json!([23, 34]));

        // A conta que não fecha fica como veio.
        let idolo = json!([{"categories": ["Boots"], "string": "Other Idols gain", "values": [1, 1], "tradeId": ["rune.1"]}]);
        assert_eq!(valores("Fox Idol", &idolo, &sem_filtros)[0].1, json!([1, 1]));
    }

    #[test]
    fn o_efeito_por_minuto_passa_para_segundos() {
        let filtros = ler_stats(concat!(
            r#"{"ref":"Regenerate #% of maximum Life per second","id":"life_regeneration_rate_per_minute_%","trade":{"ids":{"rune":["rune.1"]}}}"#,
            "\n",
            r#"{"resolve":{},"stats":[{"ref":"Flasks gain # charges","id":"charges_per_minute","trade":{"ids":{"rune":["rune.2"]}}}]}"#,
        ))
        .unwrap();
        let runa = |id: &str, valor: f64| {
            let efeito = json!([{"categories": ["Boots"], "string": "#% per second", "values": [valor], "tradeId": [id]}]);
            valores("Rebirth Rune", &efeito, &filtros)[0].1.clone()
        };
        assert_eq!(runa("rune.1", 21.0), json!([0.35]));
        assert_eq!(runa("rune.1", 300.0), json!([5]));
        assert_eq!(runa("rune.1", 3.0), json!([3.0]), "a fonte já converteu este");
        assert_eq!(runa("rune.2", 0.3), json!([0.3]));
        assert_eq!(runa("rune.9", 300.0), json!([300.0]), "só o que o nome interno diz que é por minuto");
    }

    #[test]
    fn a_runa_que_falta_entra_so_quando_a_fonte_nao_a_tem() {
        let mut runas = vec![json!({"name": "Mind Rune"}), json!({"name": "Body Rune"})];
        completar(&mut runas);
        let nomes: Vec<&str> = runas.iter().filter_map(|runa| runa["name"].as_str()).collect();
        assert_eq!(nomes, ["Body Rune", "Lesser Charging Rune", "Mind Rune"]);
        completar(&mut runas);
        assert_eq!(runas.len(), 3);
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
        let itens = ler(texto, &HashMap::new()).unwrap();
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
