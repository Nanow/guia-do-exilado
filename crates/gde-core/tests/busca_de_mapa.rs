//! A busca de mapas contra pedras-guia copiadas do jogo, em inglês e em português: o trecho de um modificador acende
//! a pedra-guia **se e só se** ela tem o modificador, e o mínimo de uma propriedade, se e só se o valor chega lá.
//!
//! As pedras-guia de `pedras-guia/` vêm dos exemplos do Guia do Exilado de origem (commit `305b480`, de 26/12/2026,
//! licença MIT). Nenhuma delas tem modificador abissal: esses só têm os testes de texto de `maps::tokens`.

use gde_core::data::{GameData, GameNames, MapModDef};
use gde_core::maps::tokens::token_hits;
use gde_core::maps::{min_term, normalize_mod_line, PropSearch, PROP_SEARCH};

const EN: &str = include_str!("pedras-guia/en.txt");
const PT: &str = include_str!("pedras-guia/pt.txt");

fn itens(texto: &str) -> Vec<&str> {
    texto.split("=====").map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// As linhas do item como o jogo as mostra: sem o cabeçalho de cada modificador (`{ Prefix Modifier … }`), sem a
/// faixa de valores (`(12-14)`) e sem o aviso do fim da linha (`— Unscalable Value`), que só a cópia avançada traz.
fn linhas(item: &str) -> Vec<String> {
    let faixa = regex::Regex::new(r"\(-?\d+(?:\.\d+)?[-–]-?\d+(?:\.\d+)?\)").expect("padrão fixo");
    item.lines()
        .map(|linha| linha.trim().trim_start_matches('\u{3164}'))
        .filter(|linha| !linha.is_empty() && !linha.starts_with('{') && !linha.starts_with("----"))
        .map(|linha| linha.split(" — ").next().unwrap_or(linha))
        .map(|linha| faixa.replace_all(linha, "").to_lowercase())
        .collect()
}

/// O padrão e a linha do item na mesma forma: número, sinal e `%` viram `#`.
fn forma(texto: &str) -> String {
    let sinal = regex::Regex::new(r"[+-]?#%?").expect("padrão fixo");
    sinal.replace_all(&normalize_mod_line(texto), "#").into_owned()
}

/// A pedra-guia tem o modificador? Alguma variante com todas as linhas presentes.
fn tem(def: &MapModDef, names: GameNames, do_item: &[String]) -> bool {
    let padroes = if names == GameNames::Pt { &def.pt_patterns } else { &def.patterns };
    padroes.iter().any(|variante| {
        variante.iter().all(|padrao| {
            let padrao = forma(padrao);
            do_item.iter().any(|linha| if padrao.contains('#') { *linha == padrao } else { linha.contains(&padrao) })
        })
    })
}

#[test]
fn o_trecho_acende_a_pedra_guia_que_tem_o_modificador_e_so_ela() {
    let dados = GameData::load().expect("dados embutidos");
    let mut vistos = std::collections::BTreeSet::new();
    for (names, texto, quantas) in [(GameNames::En, EN, 17), (GameNames::Pt, PT, 5)] {
        let tokens = dados.map_tokens(names);
        let pedras = itens(texto);
        assert_eq!(pedras.len(), quantas, "{names:?}");
        for pedra in pedras {
            let visto = linhas(pedra);
            let normalizado: Vec<String> = visto.iter().map(|linha| forma(linha)).collect();
            for def in dados.map_mods.iter().filter(|def| def.prop.is_none()) {
                let Some(trecho) = tokens.get(&def.id) else { continue };
                let acende = visto.iter().find(|linha| token_hits(trecho, linha));
                let tem = tem(def, names, &normalizado);
                assert_eq!(
                    acende.is_some(),
                    tem,
                    "{names:?}: o trecho {trecho:?} do {} acende {acende:?}; a pedra-guia tem o modificador: {tem}\n{pedra}",
                    def.id
                );
                if tem {
                    vistos.insert((names == GameNames::Pt, def.id.clone()));
                }
            }
        }
    }
    // Os exemplos cobrem a maior parte do que rola hoje.
    let em_ingles = vistos.iter().filter(|(pt, _)| !pt).count();
    let em_portugues = vistos.iter().filter(|(pt, _)| *pt).count();
    assert!(em_ingles >= 25 && em_portugues >= 15, "en: {em_ingles}, pt: {em_portugues}");
}

#[test]
fn o_minimo_acende_a_pedra_guia_que_chega_la_e_so_ela() {
    // Os rótulos das propriedades no jogo em português, para achar a linha no item.
    let em_portugues = [
        ("rarity", "raridade de itens: "),
        ("pack", "tamanho de grupos de monstros: "),
        ("monsterRarity", "raridade de monstros: "),
        ("waystones", "chance de obtenção de pedra-guia: "),
        ("effectiveness", "efetividade do"),
    ];
    let mut conferidas = 0;
    for (names, texto) in [(GameNames::En, EN), (GameNames::Pt, PT)] {
        for pedra in itens(texto) {
            let visto = linhas(pedra);
            for busca in PROP_SEARCH {
                let valor = visto.iter().find_map(|linha| {
                    let (rotulo, resto) = linha.split_once(": ")?;
                    let e_esta = if names == GameNames::En {
                        PropSearch::of_label(&capitalizado(rotulo)).is_some_and(|achada| achada.key == busca.key)
                    } else {
                        em_portugues.iter().any(|(chave, comeco)| *chave == busca.key && linha.starts_with(comeco))
                    };
                    let numero: String = resto.chars().filter(char::is_ascii_digit).collect();
                    e_esta.then(|| numero.parse::<i64>().ok()).flatten()
                });
                let acende = |minimo: i64| {
                    let termo = min_term(busca.key, minimo, names);
                    let expressao = regex::Regex::new(termo.trim_matches('"')).expect("padrão válido");
                    visto.iter().any(|linha| expressao.is_match(linha))
                };
                match valor {
                    Some(valor) if (1..199).contains(&valor) => {
                        assert!(acende(valor), "{names:?} {}: {valor} devia bater o mínimo {valor}\n{pedra}", busca.key);
                        assert!(acende(1), "{names:?} {}: {valor} devia bater o mínimo 1", busca.key);
                        assert!(!acende(valor + 1), "{names:?} {}: {valor} não chega a {}\n{pedra}", busca.key, valor + 1);
                        conferidas += 1;
                    }
                    Some(_) => {}
                    // Sem a propriedade, nenhum mínimo acende a pedra-guia.
                    None => assert!(!acende(1), "{names:?} {}: a pedra-guia não tem a propriedade\n{pedra}", busca.key),
                }
            }
        }
    }
    assert!(conferidas > 50, "{conferidas}");
}

/// `item rarity` → `Item Rarity`, como o rótulo do item.
fn capitalizado(rotulo: &str) -> String {
    rotulo
        .split(' ')
        .map(|palavra| {
            let mut letras = palavra.chars();
            letras.next().map_or_else(String::new, |primeira| primeira.to_uppercase().chain(letras).collect())
        })
        .collect::<Vec<_>>()
        .join(" ")
}
