//! `textos-do-trade.tsv`: as frases que o jogo escreve de um jeito e a lista de modificadores do site de trade guarda
//! de outro (`Minions Revive 10% slower` × `Minions Revive #% faster`, `Always Poison on Hit` × `#% chance to Poison on
//! Hit`), nos dois idiomas. Vêm dos dados do Exiled Exchange 2 (MIT, © 2020 Alexander Drozdov / kvan7), que as tira dos
//! arquivos de texto do jogo.
//!
//! O Exiled Exchange 2 não vem junto: o comando recebe a pasta de uma cópia dele e lê
//! `renderer/public/data/<idioma>/stats.ndjson` (`en` e `pt`). Os textos do site são pedidos ao próprio site, nas duas
//! línguas, e só entra a frase que o app não acharia sozinho: a igual à do site, e a que só troca `increased` por
//! `reduced` no inglês, ficam de fora.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

use regex::Regex;
use serde_json::Value;

use crate::base::{pausa, Http, Pastas, Resultado};

const ARQUIVO: &str = "data/textos-do-trade.tsv";
const LISTA_EN: &str = "https://www.pathofexile.com/api/trade2/data/stats";
const LISTA_PT: &str = "https://br.pathofexile.com/api/trade2/data/stats";

const CABECALHO: &str = "\
Frases que o jogo escreve de um jeito e o site de trade guarda de outro, com # no lugar dos números (e \\n na quebra de
linha). Colunas, separadas por tabulação: o sentido (- quando a frase do jogo diz o contrário da do site, e o valor
troca de sinal), o valor que a frase sem número quer dizer (\"Always Poison on Hit\" é 100), a frase do jogo em inglês, a
do site em inglês e a do jogo em português. Linha sem tabulação é comentário.
Fonte: Exiled Exchange 2 (MIT, © 2020 Alexander Drozdov / kvan7), refeito por `cargo run -p gde-importar -- textos-do-trade`.
";

/// Modificadores de vários números que o site guarda num texto só, com um deles. Nas outras frases com essa mesma
/// quantidade de `#`, o número é outra coisa (a joia de esmeralda no lugar da de rubi), e a busca sairia errada.
const OUTRO_NUMERO: [&str; 2] = [
    "You can only Socket # Ruby Jewel in this item",
    "Wind Skills which can be boosted by Elemental Ground Surfaces have #% chance\nto count as being boosted by Ignited Ground",
];

/// O começo dos modificadores das joias de raio.
const RAIO: [&str; 2] = ["Small Passive Skills in Radius also grant ", "Notable Passive Skills in Radius also grant "];

/// Uma frase do jogo para um modificador do site.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Frase {
    texto: String,
    negada: bool,
    valor: Option<String>,
}

/// O que uma frase quer dizer além do texto: se nega a do site, e o valor fixo.
type Sentido<'a> = (bool, Option<&'a String>);

impl Frase {
    fn sentido(&self) -> Sentido<'_> {
        (self.negada, self.valor.as_ref())
    }
}

/// A fonte escreve sem o `+` o número que é parte do texto (`1% to Maximum Cold Resistance per # Blue Support Gems
/// Socketed`), e o jogo e o site escrevem com ele.
fn com_o_sinal_do_site(frase: &str, site: &str) -> String {
    let digito = |texto: &str| texto.starts_with(|c: char| c.is_ascii_digit());
    let falta = digito(frase) && site.strip_prefix('+').is_some_and(digito);
    if falta { format!("+{frase}") } else { frase.to_owned() }
}

fn numeros(texto: &str) -> usize {
    texto.matches('#').count()
}

/// Um modificador dos dados do Exiled Exchange 2: o nome interno, os ids do site e as frases.
#[derive(Debug, Clone)]
struct Modificador {
    interno: String,
    ids: Vec<String>,
    frases: Vec<Frase>,
}

/// A linha da tabela, na ordem das colunas que a ordena: a frase do jogo, a do site, a em português.
type Linha = (String, String, String, bool, Option<String>);

pub fn importar(pastas: &Pastas, http: &Http, ee2: &Path) -> Resultado<()> {
    let ler_lado = |idioma: &str| -> Resultado<Vec<Modificador>> {
        let caminho = ee2.join(format!("renderer/public/data/{idioma}/stats.ndjson"));
        ler(&fs::read_to_string(&caminho).map_err(|e| format!("{}: {e}", caminho.display()))?)
    };
    let (ingles, portugues) = (ler_lado("en")?, ler_lado("pt")?);
    let site_en = textos_do_site(&http.json(LISTA_EN)?);
    pausa(1000);
    let site_pt = textos_do_site(&http.json(LISTA_PT)?);

    let linhas = montar(&ingles, &portugues, &site_en, &site_pt);
    let destino = pastas.gravar(ARQUIVO);
    if let Some(pasta) = destino.parent() {
        fs::create_dir_all(pasta)?;
    }
    fs::write(&destino, em_texto(&linhas)).map_err(|e| format!("{}: {e}", destino.display()))?;
    println!("{} frases -> {}", linhas.len(), destino.display());
    Ok(())
}

/// Os modificadores de um `stats.ndjson`, um por linha (ou vários, quando o mesmo texto tem mais de um id).
fn ler(texto: &str) -> Resultado<Vec<Modificador>> {
    let mut saida = Vec::new();
    for (n, linha) in texto.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let valor: Value = serde_json::from_str(linha).map_err(|e| format!("stats.ndjson, linha {}: {e}", n + 1))?;
        let varios = valor["stats"].as_array().cloned();
        for stat in varios.unwrap_or_else(|| vec![valor]) {
            // O `Allocates X` é uma lista de opções: o app já a lê da lista do site.
            if stat["trade"]["option"].as_bool() == Some(true) {
                continue;
            }
            let Some(interno) = stat["id"].as_str() else { continue };
            let ids = stat["trade"]["ids"].as_object().into_iter().flat_map(|grupos| grupos.values());
            let ids = ids.flat_map(|lista| lista.as_array().into_iter().flatten()).filter_map(Value::as_str);
            let frases = stat["matchers"].as_array().into_iter().flatten().filter_map(|frase| {
                let texto = frase["string"].as_str()?.trim().to_owned();
                let sem_numero = !texto.contains('#');
                Some(Frase {
                    negada: frase["negate"].as_bool() == Some(true),
                    valor: frase.get("value").filter(|valor| sem_numero && valor.is_number()).map(Value::to_string),
                    texto,
                })
            });
            saida.push(Modificador {
                interno: interno.to_owned(),
                ids: ids.map(str::to_owned).collect(),
                frases: frases.collect(),
            });
        }
    }
    Ok(saida)
}

/// Id → os textos do site (o mesmo id pode ter dois: o de antes e o de depois de uma troca de nome).
fn textos_do_site(lista: &Value) -> HashMap<String, Vec<String>> {
    let mut saida: HashMap<String, Vec<String>> = HashMap::new();
    for stat in lista["result"].as_array().into_iter().flatten().flat_map(|grupo| grupo["entries"].as_array().into_iter().flatten()) {
        if let (Some(id), Some(texto)) = (stat["id"].as_str(), stat["text"].as_str()) {
            saida.entry(id.to_owned()).or_default().push(texto.trim().to_owned());
        }
    }
    saida
}

/// A comparação de dois textos: números viram `#`, sem o `+` na frente (o `-` de `-# seconds to base…` faz parte do texto
/// do site, e o app não o acharia sem ele), sem o caractere invisível que o cliente em
/// português põe no meio de alguns, espaço simples e minúscula.
fn chave(texto: &str) -> String {
    let numero = Regex::new(r"\+?(?:#|\d+(?:\.\d+)?)").expect("padrão fixo");
    let limpo: String = texto.chars().filter(|c| *c != '\u{3164}').collect();
    numero.replace_all(&limpo, "#").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A mesma chave com o sentido trocado, quando ela tem uma palavra de sentido só: é o que o app já tenta no inglês.
fn trocada(chave: &str) -> Option<String> {
    let palavras: Vec<&str> = chave.split(' ').collect();
    let de_sentido = palavras.iter().filter(|palavra| matches!(**palavra, "increased" | "reduced")).count();
    (de_sentido == 1).then(|| {
        palavras
            .iter()
            .map(|palavra| match *palavra {
                "increased" => "reduced",
                "reduced" => "increased",
                outra => outra,
            })
            .collect::<Vec<_>>()
            .join(" ")
    })
}

/// O texto do site sem o qualificador do fim (` (Local)`), que nem o jogo nem o Exiled Exchange 2 escrevem.
fn sem_qualificador(texto: &str) -> &str {
    texto.rfind(" (").filter(|_| texto.ends_with(')')).map_or(texto, |corte| &texto[..corte])
}

fn montar(
    ingles: &[Modificador],
    portugues: &[Modificador],
    site_en: &HashMap<String, Vec<String>>,
    site_pt: &HashMap<String, Vec<String>>,
) -> BTreeSet<Linha> {
    let mut par: HashMap<&str, Vec<&Modificador>> = HashMap::new();
    for stat in portugues {
        par.entry(&stat.interno).or_default().push(stat);
    }
    let mut saida = BTreeSet::new();
    for stat in ingles {
        // Um id basta para saber o texto do site: os grupos (explícito, runa…) escrevem o mesmo.
        let Some(do_site) = stat.ids.iter().find_map(|id| site_en.get(id)) else { continue };
        // Sem tirar o qualificador: o app não acha `Duração aumentada em #%` na lista que só tem `… em #% (Frasco)`.
        let do_site_pt: Vec<String> = stat.ids.iter().filter_map(|id| site_pt.get(id)).flatten().map(|texto| chave(texto)).collect();
        let chaves: Vec<String> = do_site.iter().map(|texto| chave(sem_qualificador(texto))).collect();
        let direta = |frase: &Frase| {
            let da_frase = chave(&frase.texto);
            // O texto do site com `-#` o app só acha por esta tabela: ele lê o `-` do item como parte do número.
            !do_site[0].contains("-#") && chaves.contains(&da_frase) || trocada(&da_frase).is_some_and(|outra| chaves.contains(&outra))
        };
        // O valor do site segue o texto do site (medido em 01/01/2027: `#% reduced effect of Curses on you` só acha com
        // número positivo), e a fonte marca como negada a frase `reduced` mesmo quando é ela a do site.
        let site_negado = stat.frases.iter().find(|frase| chaves.contains(&chave(&frase.texto))).is_some_and(|frase| frase.negada);
        let outro_numero = |frase: &Frase| {
            let site = &do_site[0];
            OUTRO_NUMERO.contains(&site.as_str())
                && numeros(&frase.texto) == numeros(site)
                && frase.texto.trim_end_matches("Jewels in this item") != site.trim_end_matches("Jewel in this item")
        };
        // As frases em português do mesmo modificador, separadas pelo que querem dizer (sentido e valor).
        let mut em_pt: BTreeMap<Sentido, Vec<&str>> = BTreeMap::new();
        for frase in par.get(stat.interno.as_str()).into_iter().flatten().flat_map(|stat| &stat.frases) {
            let lista = em_pt.entry(frase.sentido()).or_default();
            if !lista.contains(&frase.texto.as_str()) {
                lista.push(&frase.texto);
            }
        }
        let mut do_sentido: BTreeMap<Sentido, Vec<&Frase>> = BTreeMap::new();
        for frase in &stat.frases {
            do_sentido.entry(frase.sentido()).or_default().push(frase);
        }
        for (sentido, frases) in do_sentido {
            let traducoes = em_pt.remove(&sentido).unwrap_or_default();
            // A tradução só serve com a mesma quantidade de números: é por ela que os valores passam de uma para a outra.
            let serve = |frase: &Frase, pt: &str| numeros(&frase.texto) == numeros(pt) && !outro_numero(frase);
            let nova = |pt: &str| !do_site_pt.contains(&chave(pt));
            let mut usadas: BTreeSet<&str> = BTreeSet::new();
            let mut pares: Vec<(&Frase, &str)> = Vec::new();
            for (n, frase) in frases.iter().enumerate() {
                let na_posicao = traducoes.get(n).filter(|_| traducoes.len() == frases.len()).copied();
                let primeira = || traducoes.iter().copied().find(|pt| serve(frase, pt) && nova(pt));
                let traducao = na_posicao.filter(|pt| serve(frase, pt)).or_else(primeira).filter(|pt| nova(pt)).unwrap_or_default();
                usadas.insert(traducao);
                pares.push((frase, traducao));
            }
            // A frase em português que sobrou entra com a primeira inglesa que serve: sem ela, a linha não seria traduzida.
            for pt in traducoes.iter().copied().filter(|pt| nova(pt) && !usadas.contains(pt)) {
                pares.extend(frases.iter().find(|frase| serve(frase, pt)).map(|frase| (*frase, pt)));
            }
            for (frase, traducao) in pares {
                // Frase que o app acha sozinho em inglês só entra pela em português, que ele não acharia.
                if (direta(frase) && traducao.is_empty()) || outro_numero(frase) {
                    continue;
                }
                saida.insert((
                    com_o_sinal_do_site(&frase.texto, &do_site[0]),
                    do_site[0].clone(),
                    traducao.to_owned(),
                    frase.negada != site_negado,
                    frase.valor.clone(),
                ));
            }
        }
    }
    // As joias de raio repetem o modificador depois de um começo fixo (`Small Passive Skills in Radius also grant Dazes on
    // Hit`), e a fonte não traz a outra frase delas.
    let do_site: BTreeSet<&str> = site_en.values().flatten().map(String::as_str).collect();
    let no_raio: Vec<Linha> = saida
        .iter()
        .flat_map(|linha: &Linha| RAIO.iter().map(move |comeco| (format!("{comeco}{}", linha.1), format!("{comeco}{}", linha.0), linha)))
        .filter(|(site, frase, linha)| do_site.contains(site.as_str()) && linha.0 != linha.1 && !do_site.contains(frase.as_str()))
        .map(|(site, frase, linha)| (frase, site, String::new(), linha.3, linha.4.clone()))
        .filter(|linha| trocada(&chave(&linha.0)).is_none_or(|outra| outra != chave(&linha.1)))
        .collect();
    saida.extend(no_raio);
    saida
}

fn em_texto(linhas: &BTreeSet<Linha>) -> String {
    let uma_linha = |texto: &str| texto.replace('\n', "\\n");
    let mut saida = CABECALHO.to_owned();
    for (do_jogo, do_site, em_pt, negada, valor) in linhas {
        let colunas = [
            if *negada { "-" } else { "+" }.to_owned(),
            valor.clone().unwrap_or_default(),
            uma_linha(do_jogo),
            uma_linha(do_site),
            uma_linha(em_pt),
        ];
        saida.push_str(&colunas.join("\t"));
        saida.push('\n');
    }
    saida
}

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;

    fn site(pares: &[(&str, &str)]) -> HashMap<String, Vec<String>> {
        let entradas: Vec<Value> = pares.iter().map(|(id, texto)| json!({"id": id, "text": texto})).collect();
        textos_do_site(&json!({"result": [{"id": "explicit", "entries": entradas}]}))
    }

    #[test]
    fn so_entra_a_frase_que_o_app_nao_acharia() {
        let en = ler(concat!(
            r##"{"id":"revive","matchers":[{"string":"Minions Revive #% faster"},{"string":"Minions Revive #% slower","negate":true}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
            "\n",
            r##"{"id":"poison","matchers":[{"string":"#% chance to Poison on Hit"},{"string":"Always Poison on Hit","value":100}],"trade":{"ids":{"explicit":["explicit.stat_2"]}}}"##,
            "\n",
            r##"{"id":"dur","matchers":[{"string":"#% increased Duration"},{"string":"#% reduced Duration","negate":true}],"trade":{"ids":{"explicit":["explicit.stat_3"]}}}"##,
            "\n",
            r##"{"id":"anoint","matchers":[{"string":"Allocates Void","value":7}],"trade":{"ids":{"enchant":["enchant.stat_4"]},"option":true}}"##,
        ))
        .unwrap();
        let pt = ler(concat!(
            r##"{"id":"revive","matchers":[{"string":"Lacaios revivem #% mais rápido"},{"string":"Lacaios revivem #% mais devagar","negate":true}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
            "\n",
            r##"{"id":"poison","matchers":[{"string":"#% de chance de envenenar"},{"string":"Sempre envenena","value":100}],"trade":{"ids":{"explicit":["explicit.stat_2"]}}}"##,
            "\n",
            r##"{"id":"dur","matchers":[{"string":"Duração aumentada em #%"},{"string":"Duração reduzida em #%","negate":true}],"trade":{"ids":{"explicit":["explicit.stat_3"]}}}"##,
        ))
        .unwrap();
        let site_en = site(&[
            ("explicit.stat_1", "Minions Revive #% faster"),
            ("explicit.stat_2", "#% chance to Poison on Hit"),
            ("explicit.stat_3", "#% increased Duration (Flask)"),
        ]);
        let site_pt = site(&[
            ("explicit.stat_1", "Lacaios revivem #% mais rápido"),
            ("explicit.stat_2", "#% de chance de envenenar"),
            ("explicit.stat_3", "Duração aumentada em #% (Frasco)"),
        ]);
        let texto = em_texto(&montar(&en, &pt, &site_en, &site_pt));
        let linhas: Vec<&str> = texto.lines().filter(|linha| linha.contains('\t')).collect();
        assert_eq!(
            linhas,
            [
                // Em inglês o app acha sozinho estas duas; elas existem pela frase em português, que o site só tem com o
                // `(Frasco)` no fim.
                "+\t\t#% increased Duration\t#% increased Duration (Flask)\tDuração aumentada em #%",
                "-\t\t#% reduced Duration\t#% increased Duration (Flask)\tDuração reduzida em #%",
                "+\t100\tAlways Poison on Hit\t#% chance to Poison on Hit\tSempre envenena",
                "-\t\tMinions Revive #% slower\tMinions Revive #% faster\tLacaios revivem #% mais devagar",
            ]
        );
    }

    #[test]
    fn a_traducao_tem_os_mesmos_numeros_e_nenhuma_se_perde() {
        let stat = |texto: &str| ler(texto).unwrap();
        let en = stat(
            r##"{"id":"guard","matchers":[{"string":"Gain Guard for # seconds"},{"string":"Gain #% Guard for # seconds"}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
        );
        let pt = stat(
            r##"{"id":"guard","matchers":[{"string":"Ganha #% de Guarda por # segundos"},{"string":"Recebe Guarda por # segundos"},{"string":"Recebe Guarda por # segundo"}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
        );
        let site_en = site(&[("explicit.stat_1", "Gain Guard for # seconds")]);
        let site_pt = site(&[("explicit.stat_1", "Ganha Guarda por # segundos")]);
        let linhas: Vec<(String, String)> =
            montar(&en, &pt, &site_en, &site_pt).into_iter().map(|(do_jogo, _, em_pt, ..)| (do_jogo, em_pt)).collect();
        let par = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            linhas,
            [
                par("Gain #% Guard for # seconds", "Ganha #% de Guarda por # segundos"),
                par("Gain Guard for # seconds", "Recebe Guarda por # segundo"),
                par("Gain Guard for # seconds", "Recebe Guarda por # segundos"),
            ]
        );
    }

    #[test]
    fn o_sinal_que_e_parte_do_texto_e_a_joia_de_raio() {
        let en = ler(concat!(
            r##"{"id":"cold","matchers":[{"string":"1% to Cold Resistance per # Blue Gems"},{"string":"1% to Cold Resistance per Blue Gem","value":1}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
            "\n",
            r##"{"id":"delay","matchers":[{"string":"# second to base delay"}],"trade":{"ids":{"explicit":["explicit.stat_2"]}}}"##,
            "\n",
            r##"{"id":"daze","matchers":[{"string":"#% chance to Daze on Hit"},{"string":"Dazes on Hit","value":100}],"trade":{"ids":{"explicit":["explicit.stat_3"]}}}"##,
        ))
        .unwrap();
        let site_en = site(&[
            ("explicit.stat_1", "+1% to Cold Resistance per Blue Gem"),
            ("explicit.stat_2", "-# second to base delay"),
            ("explicit.stat_3", "Dazes on Hit"),
            ("explicit.stat_4", "Small Passive Skills in Radius also grant Dazes on Hit"),
        ]);
        let linhas: Vec<(String, String)> =
            montar(&en, &[], &site_en, &HashMap::new()).into_iter().map(|linha| (linha.0, linha.1)).collect();
        let par = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(
            linhas,
            [
                par("# second to base delay", "-# second to base delay"),
                par("#% chance to Daze on Hit", "Dazes on Hit"),
                par("+1% to Cold Resistance per # Blue Gems", "+1% to Cold Resistance per Blue Gem"),
                par(
                    "Small Passive Skills in Radius also grant #% chance to Daze on Hit",
                    "Small Passive Skills in Radius also grant Dazes on Hit"
                ),
            ]
        );
    }

    #[test]
    fn o_sentido_e_o_do_texto_do_site() {
        let en = ler(
            r##"{"id":"life","matchers":[{"string":"#% more maximum Life"},{"string":"#% less maximum Life","negate":true}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
        )
        .unwrap();
        let site_en = site(&[("explicit.stat_1", "#% less maximum Life")]);
        let linhas: Vec<(String, bool)> =
            montar(&en, &[], &site_en, &HashMap::new()).into_iter().map(|linha| (linha.0, linha.3)).collect();
        assert_eq!(linhas, [("#% more maximum Life".to_owned(), true)]);
    }

    #[test]
    fn o_numero_que_e_outra_coisa_fica_de_fora() {
        let en = ler(
            r##"{"id":"socket","matchers":[{"string":"You can only Socket # Ruby Jewels in this item"},{"string":"You can only Socket # Emerald Jewels in this item"},{"string":"You can only Socket # Ruby and # Emerald Jewels in this item"}],"trade":{"ids":{"explicit":["explicit.stat_1"]}}}"##,
        )
        .unwrap();
        let site_en = site(&[("explicit.stat_1", "You can only Socket # Ruby Jewel in this item")]);
        let frases: Vec<String> = montar(&en, &[], &site_en, &HashMap::new()).into_iter().map(|linha| linha.0).collect();
        assert_eq!(
            frases,
            ["You can only Socket # Ruby Jewels in this item", "You can only Socket # Ruby and # Emerald Jewels in this item"]
        );
    }

    #[test]
    fn a_chave_ignora_sinal_numero_e_invisivel() {
        assert_eq!(chave("\u{3164}+#% de  dano\nde Ataque"), chave("12% de dano de ataque"));
        assert_ne!(chave("-# second to base"), chave("# second to base"));
        assert_eq!(trocada("#% reduced duration").as_deref(), Some("#% increased duration"));
        assert_eq!(trocada("#% more damage"), None);
        assert_eq!(sem_qualificador("# to Armour (Local)"), "# to Armour");
    }
}
