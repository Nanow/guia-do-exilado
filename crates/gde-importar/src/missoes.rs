//! As missões da campanha e suas recompensas: `quests.json`, da página Quest do poe2db, e as recompensas anotadas nos
//! passos do guia (`guide.json`). Porte do `import-poe2db-quests.mjs` e do `apply-quest-rewards.mjs`.
//!
//! **Duas correções em relação aos scripts antigos**, as mesmas que o porte fez à mão em 01/12/2026:
//! - o nome em português é pareado com o inglês **pelo endereço da missão**, não pela posição na página. A página em
//!   português escreve "Optional" (em inglês), o script antigo procurava "Opcional", as duas listas saíam de tamanhos
//!   diferentes e 59 dos 77 nomes ficavam trocados;
//! - a recompensa em português saiu (vinha trocada do mesmo jeito, com itens "[DNT-UNUSED]", e nenhuma tela a usa).
//!
//! E o guia não é mais reescrito: o script antigo convertia de volta em texto simples todo opcional sem recompensa,
//! o que hoje apagaria o inglês (`en`), a área e os itens de cada um, e acrescentava de novo os opcionais que já
//! estavam lá. Aqui ele só põe a recompensa onde ela vai; rodar duas vezes dá o mesmo arquivo.

use std::collections::HashMap;

use regex::Regex;
use serde_json::{json, Map, Value};

use crate::base::{gravar_json, ler_json, pausa, texto_do_html, Http, Pastas, Recuo, Resultado};

/// Uma missão lida de um cartão da página Quest.
#[derive(Debug, PartialEq)]
struct Cartao {
    endereco: String,
    nome: String,
    propriedades: Vec<String>,
}

/// Os cartões da página: `<div class="flex-grow-1 ms-2"><div><a class="Quest" href="Reaching_Clearfell">nome</a></div>`
/// seguido das propriedades (`Normal`, `Act 1`, `Reward: ...`).
fn cartoes(html: &str) -> Vec<Cartao> {
    let link = Regex::new(r#"^\s*<div><a class="Quest"[^>]*href="([^"]+)">([^<]*)</a></div>"#).expect("padrão fixo");
    let propriedade = Regex::new(r#"(?s)<div class="property">(.*?)</div>"#).expect("padrão fixo");
    html.split(r#"<div class="flex-grow-1 ms-2">"#)
        .skip(1)
        .filter_map(|pedaco| {
            let achado = link.captures(pedaco)?;
            // As propriedades vão até o próximo cartão (o `split` já cortou ali).
            let propriedades = propriedade.captures_iter(pedaco).map(|p| texto_do_html(&p[1])).collect();
            Some(Cartao { endereco: achado[1].to_owned(), nome: texto_do_html(&achado[2]), propriedades })
        })
        .collect()
}

/// As missões da campanha, na ordem da página em inglês: `[nome, Normal|Optional, Act N|Interlude, Reward: ...?]`.
fn missoes_em_ingles(html: &str) -> Vec<(Cartao, bool, String, String)> {
    let ato = Regex::new(r"^(Act \d|Interlude)").expect("padrão fixo");
    let recompensa = Regex::new(r"^Reward:\s*").expect("padrão fixo");
    let virgula = Regex::new(r"\s+,").expect("padrão fixo");
    cartoes(html)
        .into_iter()
        .filter_map(|cartao| {
            let tipo = cartao.propriedades.first()?;
            let opcional = match tipo.as_str() {
                "Normal" => false,
                "Optional" => true,
                _ => return None,
            };
            let nome_do_ato = cartao.propriedades.get(1).filter(|a| ato.is_match(a))?.clone();
            let premio = cartao
                .propriedades
                .get(2)
                .filter(|r| recompensa.is_match(r))
                .map(|r| virgula.replace_all(recompensa.replace(r, "").trim(), ",").into_owned())
                .unwrap_or_default();
            Some((cartao, opcional, nome_do_ato, premio))
        })
        .collect()
}

/// `quests.json`.
pub fn missoes(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let ingles = http.texto("https://poe2db.tw/us/Quest")?.ok_or("poe2db.tw/us/Quest respondeu com erro")?;
    pausa(800);
    let portugues = http.texto("https://poe2db.tw/pt/Quest")?.ok_or("poe2db.tw/pt/Quest respondeu com erro")?;
    let saida = montar(&ingles, &portugues, &crate::base::hoje());
    let total = saida["quests"].as_array().map_or(0, Vec::len);
    let com_portugues = saida["quests"].as_array().into_iter().flatten().filter(|q| q.get("namePt").is_some()).count();
    gravar_json(&pastas.gravar("data/quests.json"), &saida, Recuo::Um)?;
    println!("{total} missões, {com_portugues} com o nome em português");
    Ok(())
}

fn montar(ingles: &str, portugues: &str, data: &str) -> Value {
    // O primeiro cartão de cada endereço é o que vale (a página repete a missão em outras tabelas).
    let mut nome_pt: HashMap<String, String> = HashMap::new();
    for cartao in cartoes(portugues) {
        nome_pt.entry(cartao.endereco).or_insert(cartao.nome);
    }
    let missoes: Vec<Value> = missoes_em_ingles(ingles)
        .into_iter()
        .map(|(cartao, opcional, ato, premio)| {
            let mut missao = Map::new();
            missao.insert("name".into(), Value::from(cartao.nome.clone()));
            // Sem nome em português, ou com o mesmo do inglês (a página sem tradução), fica sem `namePt`.
            if let Some(pt) = nome_pt.get(&cartao.endereco).filter(|pt| !pt.is_empty() && **pt != cartao.nome) {
                missao.insert("namePt".into(), Value::from(pt.clone()));
            }
            missao.insert("act".into(), Value::from(ato));
            missao.insert("optional".into(), Value::Bool(opcional));
            if !premio.is_empty() {
                missao.insert("reward".into(), Value::from(premio));
            }
            Value::Object(missao)
        })
        .collect();
    let (ano, resto) = data.split_once('-').unwrap_or((data, ""));
    let (mes, dia) = resto.split_once('-').unwrap_or((resto, ""));
    json!({
        "_source": format!(
            "Missões e recompensas de poe2db.tw (/us/Quest). Nomes em português: poe2db.tw (/pt/Quest), pareados pelo \
             endereço de cada missão ({dia}/{mes}/{ano})."
        ),
        "quests": missoes,
    })
}

// ─────────────────────────────── recompensas no guia ───────────────────────────────

/// Recompensa de missão principal: em qual passo do guia ela é recebida. `contem` separa missões de mesmo nome.
struct Principal {
    passo: &'static str,
    ato: &'static str,
    missao: &'static str,
    de: Option<&'static str>,
    contem: Option<&'static str>,
}

type Texto = &'static str;

const fn principal(passo: Texto, ato: Texto, missao: Texto, de: Option<Texto>) -> Principal {
    Principal { passo, ato, missao, de, contem: None }
}

const PRINCIPAIS: [Principal; 16] = [
    principal("a1-02", "Act 1", "Reaching Clearfell", Some("Renly")),
    principal("a1-08", "Act 1", "Secrets in the Dark", Some("Renly")),
    principal("a1-16", "Act 1", "Sorrow Among Stones", None),
    principal("a1-18", "Act 1", "The Trail of Corruption", None),
    principal("a1-19", "Act 1", "Ominous Altars", None),
    principal("a1-20", "Act 1", "The Lost Lute", Some("Una")),
    principal("a1-23", "Act 1", "The Mad Wolf of Ogham", None),
    principal("a2-02", "Act 2", "Earning Passage", Some("Zarka")),
    principal("a2-13", "Act 2", "The City of Seven Waters", Some("Zarka")),
    principal("a2-16", "Act 2", "A Theft of Ivory", Some("Zarka")),
    principal("a2-19", "Act 2", "A Crown of Stone", Some("Zarka")),
    principal("a2-19", "Act 2", "The Trail of Corruption", Some("Zarka")),
    principal("a3-19", "Act 3", "Legacy of the Vaal", None),
    principal("a4-01", "Act 4", "The Search", None),
    principal("a4-14", "Act 4", "Shrike Island", None),
    Principal { passo: "a4-22", ato: "Act 4", missao: "Dark Mists", de: None, contem: Some("Tome") },
];

/// Onde a recompensa de uma missão opcional entra: no opcional cujo texto tem `procura`, ou num opcional próprio
/// (`texto` em português e `en`), criado se ainda não existir.
enum Lugar {
    Procura(&'static str),
    Proprio { texto: &'static str, en: &'static str },
}

struct Opcional {
    passo: &'static str,
    lugar: Lugar,
    ato: &'static str,
    missao: &'static str,
    de: Option<&'static str>,
}

const OPCIONAIS: [Opcional; 8] = [
    Opcional {
        passo: "a1-05",
        lugar: Lugar::Procura("Devourer"),
        ato: "Act 1",
        missao: "Treacherous Ground",
        de: Some("Renly"),
    },
    Opcional { passo: "a3-03", lugar: Lugar::Procura("Venom"), ato: "Act 3", missao: "The Slithering Dead", de: None },
    Opcional { passo: "a3-08", lugar: Lugar::Procura("Ignagduk"), ato: "Act 3", missao: "Tribal Vengeance", de: None },
    Opcional {
        passo: "a3-17",
        lugar: Lugar::Proprio {
            texto: "Tesouros de Utzaal (missão opcional)",
            en: "Treasures of Utzaal (optional quest)",
        },
        ato: "Act 3",
        missao: "Treasures of Utzaal",
        de: None,
    },
    Opcional {
        passo: "a4-09",
        lugar: Lugar::Proprio { texto: "Missão de Whakapanu Island", en: "Whakapanu Island quest" },
        ato: "Act 4",
        missao: "Whakapanu Island",
        de: None,
    },
    Opcional {
        passo: "a4-12",
        lugar: Lugar::Proprio { texto: "Missão da Abandoned Prison", en: "Abandoned Prison quest" },
        ato: "Act 4",
        missao: "Abandoned Prison",
        de: None,
    },
    // O Ato 5, da 1.0 do jogo. As outras duas opcionais dele (The Blighted e Pleasure and Pain) ficam escritas à mão no
    // guia: o que importa nelas (o Gemcrust Skull e o Book of Specialisation) se pega no chão, não vem na recompensa.
    Opcional {
        passo: "a5-04",
        lugar: Lugar::Procura("Roda d'água"),
        ato: "Act 5",
        missao: "Restoring the Supply",
        de: Some("Elwynian"),
    },
    Opcional { passo: "a5-05", lugar: Lugar::Procura("Thrax"), ato: "Act 5", missao: "Dear Veronica", de: Some("Cedrus") },
];

/// `guide.json`: põe em cada passo as recompensas oficiais das missões (`quests.json`). Sem rede.
pub fn recompensas_no_guia(pastas: &Pastas) -> Resultado<()> {
    let missoes = ler_json(&pastas.ler("data/quests.json"))?;
    let mut guia = ler_json(&pastas.ler("data/guide.json"))?;
    let n = aplicar(&mut guia, missoes["quests"].as_array().map(Vec::as_slice).unwrap_or_default())?;
    gravar_json(&pastas.gravar("data/guide.json"), &guia, Recuo::Dois)?;
    println!("recompensas aplicadas: {n}");
    Ok(())
}

fn recompensa(missoes: &[Value], ato: &str, nome: &str, contem: Option<&str>, de: Option<&str>) -> Resultado<Value> {
    let missao = missoes
        .iter()
        .find(|q| {
            q["act"] == ato
                && q["name"] == nome
                && contem.is_none_or(|c| q["reward"].as_str().unwrap_or_default().contains(c))
        })
        .filter(|q| q["reward"].as_str().is_some_and(|r| !r.is_empty()))
        .ok_or_else(|| format!("missão sem recompensa no quests.json: {ato} {nome}"))?;
    let mut saida = Map::new();
    saida.insert("quest".into(), missao["name"].clone());
    saida.insert("items".into(), missao["reward"].clone());
    if let Some(de) = de {
        saida.insert("from".into(), Value::from(de));
    }
    Ok(Value::Object(saida))
}

fn aplicar(guia: &mut Value, missoes: &[Value]) -> Resultado<usize> {
    let mut aplicadas = 0;
    let mut passos_vistos = Vec::new();
    for ato in guia["acts"].as_array_mut().ok_or("guide.json: sem `acts`")? {
        for passo in ato["steps"].as_array_mut().into_iter().flatten() {
            let id = passo["id"].as_str().unwrap_or_default().to_owned();
            let principais: Vec<&Principal> = PRINCIPAIS.iter().filter(|p| p.passo == id).collect();
            if !principais.is_empty() {
                let lista = principais
                    .iter()
                    .map(|p| recompensa(missoes, p.ato, p.missao, p.contem, p.de))
                    .collect::<Resultado<Vec<_>>>()?;
                aplicadas += lista.len();
                juntar_recompensas(passo, lista)?;
                passos_vistos.push(id.clone());
            }
            if let Some(opcional) = OPCIONAIS.iter().find(|o| o.passo == id) {
                let premio = recompensa(missoes, opcional.ato, opcional.missao, None, opcional.de)?;
                pendurar(passo, opcional, premio)?;
                aplicadas += 1;
                passos_vistos.push(id);
            }
        }
    }
    // Passo que sumiu do guia é erro: a recompensa ficaria esquecida sem ninguém perceber.
    let faltando: Vec<&str> = PRINCIPAIS
        .iter()
        .map(|p| p.passo)
        .chain(OPCIONAIS.iter().map(|o| o.passo))
        .filter(|passo| !passos_vistos.iter().any(|v| v == passo))
        .collect();
    if !faltando.is_empty() {
        return Err(format!("passos que não existem mais no guia: {}", faltando.join(", ")).into());
    }
    Ok(aplicadas)
}

/// Troca, em `rewards`, a recompensa de cada missão pela do `quests.json`, e acrescenta a que falta logo depois das
/// outras de missão. As que não são de missão (as dos chefes, como "+30 Spirit" do King in the Mists, postas à mão no
/// mesmo campo) ficam onde estão: o script antigo reescrevia o campo inteiro e as apagaria.
fn juntar_recompensas(passo: &mut Value, novas: Vec<Value>) -> Resultado<()> {
    let objeto = passo.as_object_mut().ok_or("passo do guia que não é objeto")?;
    let lista = objeto.entry("rewards").or_insert_with(|| Value::Array(Vec::new()));
    let lista = lista.as_array_mut().ok_or("`rewards` que não é lista")?;
    for (i, nova) in novas.into_iter().enumerate() {
        match lista.iter().position(|atual| atual["quest"] == nova["quest"]) {
            Some(posicao) => lista[posicao] = nova,
            None => lista.insert(i.min(lista.len()), nova),
        }
    }
    Ok(())
}

fn pendurar(passo: &mut Value, opcional: &Opcional, premio: Value) -> Resultado<()> {
    let objeto = passo.as_object_mut().ok_or("passo do guia que não é objeto")?;
    let lista = objeto.entry("optionals").or_insert_with(|| Value::Array(Vec::new()));
    let lista = lista.as_array_mut().ok_or("`optionals` que não é lista")?;
    // Opcional em texto simples vira objeto para poder levar a recompensa.
    for item in lista.iter_mut() {
        if let Value::String(texto) = item {
            *item = json!({ "text": texto.clone() });
        }
    }
    let texto_de = |item: &Value| item["text"].as_str().unwrap_or_default().to_owned();
    let achado = match &opcional.lugar {
        Lugar::Procura(trecho) => lista.iter_mut().find(|item| texto_de(item).contains(trecho)).ok_or_else(|| {
            format!("{}: nenhum opcional com \"{trecho}\" para a recompensa de {}", opcional.passo, opcional.missao)
        })?,
        Lugar::Proprio { texto, en } => {
            let posicao =
                lista.iter().position(|item| item["reward"]["quest"] == opcional.missao || texto_de(item) == *texto);
            match posicao {
                Some(p) => &mut lista[p],
                None => {
                    lista.push(json!({ "text": texto, "en": en }));
                    lista.last_mut().ok_or("lista vazia logo depois de crescer")?
                }
            }
        }
    };
    if let Some(objeto) = achado.as_object_mut() {
        objeto.insert("reward".into(), premio);
    }
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn cartao(endereco: &str, nome: &str, propriedades: &[&str]) -> String {
        let props: String = propriedades.iter().map(|p| format!(r#"<div class="property">{p}</div>"#)).collect();
        format!(
            r#"<div class="flex-grow-1 ms-2"><div><a class="Quest" data-hover="?s=x" href="{endereco}">{nome}</a></div>{props}</div>"#
        )
    }

    #[test]
    fn pareia_pelo_endereco_e_nao_pela_posicao() {
        let ingles = [
            cartao("Reaching_Clearfell", "Reaching Clearfell", &["Normal", "Act 1", "Reward: <span><a>Uncut Skill Gem (Level 1)</a></span>"]),
            cartao("Treacherous_Ground", "Treacherous Ground", &["Optional", "Act 1", "Reward: <a>100 Gold</a> , <a>Uncut Support Gem</a>"]),
            cartao("Utopia", "Utopia", &["Normal", "Act 4"]),
            cartao("Explore_the_Temple", "Explore the Temple", &["MasterMission"]),
        ]
        .concat();
        // Em português a página escreve "Optional" e a ordem pode ser outra; a missão sem tradução repete o inglês.
        let portugues = [
            cartao("Treacherous_Ground", "Chão Perigoso", &["Optional", "Ato 1"]),
            cartao("Utopia", "Utopia", &["Normal", "Ato 4"]),
            cartao("Reaching_Clearfell", "Chegando em Clearfell", &["Normal", "Ato 1", "Recompensa: x"]),
        ]
        .concat();
        let saida = montar(&ingles, &portugues, "2026-12-02");
        assert_eq!(
            saida,
            json!({
                "_source": "Missões e recompensas de poe2db.tw (/us/Quest). Nomes em português: poe2db.tw (/pt/Quest), \
                            pareados pelo endereço de cada missão (02/12/2026).",
                "quests": [
                    {"name": "Reaching Clearfell", "namePt": "Chegando em Clearfell", "act": "Act 1", "optional": false,
                     "reward": "Uncut Skill Gem (Level 1)"},
                    {"name": "Treacherous Ground", "namePt": "Chão Perigoso", "act": "Act 1", "optional": true,
                     "reward": "100 Gold, Uncut Support Gem"},
                    {"name": "Utopia", "act": "Act 4", "optional": false}
                ]
            })
        );
    }

    fn assets(arquivo: &str) -> String {
        let caminho = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data").join(arquivo);
        std::fs::read_to_string(caminho).unwrap()
    }

    /// Com os dados de hoje, aplicar as recompensas dá exatamente o `guide.json` que está no repositório: o porte
    /// reproduz o que o script antigo deixou, sem estragar o que veio depois (`en`, `area`, `items`).
    #[test]
    fn o_guia_de_hoje_ja_esta_com_as_recompensas() {
        let original = assets("guide.json");
        let missoes: Value = serde_json::from_str(&assets("quests.json")).unwrap();
        let mut guia: Value = serde_json::from_str(&original).unwrap();
        let n = aplicar(&mut guia, missoes["quests"].as_array().unwrap()).unwrap();
        // As 22 de antes e as duas opcionais do Ato 5 (a 1.0 do jogo).
        assert_eq!(n, 24);
        let texto = String::from_utf8(crate::base::json_em_texto(&guia, Recuo::Dois).unwrap()).unwrap();
        assert!(texto == original, "o guide.json mudaria");
        // E de novo, por cima do resultado: nada muda.
        aplicar(&mut guia, missoes["quests"].as_array().unwrap()).unwrap();
        assert!(String::from_utf8(crate::base::json_em_texto(&guia, Recuo::Dois).unwrap()).unwrap() == original);
    }

    #[test]
    fn opcional_proprio_e_criado_uma_vez_e_texto_simples_vira_objeto() {
        let missoes = vec![json!({"name": "Treasures of Utzaal", "act": "Act 3", "reward": "1000 Gold"})];
        let mut passo = json!({"id": "a3-17", "optionals": ["Pegue o baú"]});
        let opcional = OPCIONAIS.iter().find(|o| o.passo == "a3-17").unwrap();
        for _ in 0..2 {
            let premio = recompensa(&missoes, "Act 3", "Treasures of Utzaal", None, None).unwrap();
            pendurar(&mut passo, opcional, premio).unwrap();
        }
        assert_eq!(
            passo["optionals"],
            json!([
                {"text": "Pegue o baú"},
                {"text": "Tesouros de Utzaal (missão opcional)", "en": "Treasures of Utzaal (optional quest)",
                 "reward": {"quest": "Treasures of Utzaal", "items": "1000 Gold"}}
            ])
        );
    }

    #[test]
    fn recompensa_de_chefe_no_mesmo_passo_fica() {
        let mut passo = json!({"id": "a1-19", "rewards": [
            {"quest": "The King in the Mists", "items": "+30 Spirit", "from": "The King in the Mists"}
        ]});
        juntar_recompensas(&mut passo, vec![json!({"quest": "Ominous Altars", "items": "Ruby Charm"})]).unwrap();
        juntar_recompensas(&mut passo, vec![json!({"quest": "Ominous Altars", "items": "Ruby Charm"})]).unwrap();
        assert_eq!(
            passo["rewards"],
            json!([
                {"quest": "Ominous Altars", "items": "Ruby Charm"},
                {"quest": "The King in the Mists", "items": "+30 Spirit", "from": "The King in the Mists"}
            ])
        );
    }

    #[test]
    fn missao_sem_recompensa_e_erro() {
        let missoes = vec![json!({"name": "Utopia", "act": "Act 4"})];
        assert!(recompensa(&missoes, "Act 4", "Utopia", None, None).is_err());
    }
}
