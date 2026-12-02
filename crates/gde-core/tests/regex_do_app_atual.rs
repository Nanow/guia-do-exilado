//! O gerador e a biblioteca comparados com a **saída do app atual**.
//!
//! `tests/regex/app-atual.json` foi gerado rodando o `vendor-regex.ts` e o `regex-library.ts` de verdade
//! (versão 0.6.0, numa cópia fora da pasta deles) com 150 seleções sorteadas. Se um padrão mudar lá, gere de
//! novo; se mudar só aqui, este teste diz qual.
//!
//! Os padrões que o porte **corrigiu de propósito** estão em [`CORRIGIDOS`], e as palavras do português trocadas pelas
//! do jogo, em [`VOCABULARIO`]. As opções que só existem aqui não
//! entram na comparação: quem as confere é `modificadores.rs`.

use std::collections::HashSet;

use gde_core::data::GameNames;
use gde_core::regex_library::{Section, REGEX_LIBRARY};
use gde_core::regex_tools::{build_vendor_regex, ModMode, VendorSelection};
use serde::Deserialize;

/// Como está no app atual e como é aqui.
const CORRIGIDOS: [(&str, &str); 2] = [
    // Achava a linha "Critical Hit Chance: 5.00%", que toda arma tem.
    ("l hit c", "(sed|o) critical h"),
    // Achava também "Critical Spell Damage Bonus".
    ("ell da", "d spell d"),
];

/// Palavras do app atual que não são as do jogo, trocadas pelas oficiais do PoE2DB nos textos em português da biblioteca.
const VOCABULARIO: [(&str, &str); 5] = [
    ("Dano de feitiço", "Dano mágico"),
    ("dano de feitiço", "dano mágico"),
    ("Resistência a fogo, gelo, raio ou a todas.", "Resistência a dano de fogo, de frio, elétrico ou a todas as elementais."),
    ("+ nível de feitiços", "+ nível de habilidades de magia"),
    ("e dos feitiços por elemento", "e das habilidades de magia por elemento"),
];

/// O texto em português do app atual com o vocabulário do jogo.
fn oficial(texto: &str) -> String {
    VOCABULARIO.iter().fold(texto.to_owned(), |texto, (antes, agora)| texto.replace(antes, agora))
}

/// O texto do app atual com os padrões corrigidos.
fn corrigido(texto: &str) -> String {
    CORRIGIDOS.iter().fold(texto.to_owned(), |texto, (antes, agora)| texto.replace(antes, agora))
}

#[derive(Deserialize)]
struct Nome {
    name: String,
    desc: String,
}

#[derive(Deserialize)]
struct Pronta {
    id: String,
    section: String,
    pt: Nome,
    en: Nome,
    classes: Vec<String>,
    mods: Vec<String>,
    text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Caso {
    classes: HashSet<String>,
    options: HashSet<String>,
    mod_mode: String,
    move_speed: i64,
    min_item_level: i64,
    max_req_level: i64,
    text: String,
    over: bool,
}

#[derive(Deserialize)]
struct Saida {
    library: Vec<Pronta>,
    cases: Vec<Caso>,
}

fn saida() -> Saida {
    serde_json::from_str(include_str!("regex/app-atual.json")).expect("a saída do app atual")
}

#[test]
fn o_gerador_escreve_o_mesmo_texto_que_o_app_atual() {
    let casos = saida().cases;
    assert_eq!(casos.len(), 150);
    for caso in casos {
        let pronto = build_vendor_regex(&VendorSelection {
            classes: caso.classes,
            options: caso.options,
            mod_mode: if caso.mod_mode == "all" { ModMode::All } else { ModMode::Any },
            move_speed: caso.move_speed,
            min_item_level: caso.min_item_level,
            max_req_level: caso.max_req_level,
        });
        let esperado = corrigido(&caso.text);
        assert_eq!(pronto.text, esperado);
        if esperado == caso.text {
            assert_eq!(pronto.over, caso.over, "{}", caso.text);
        }
    }
}

#[test]
fn a_biblioteca_e_a_mesma_busca_por_busca() {
    let biblioteca = saida().library;
    assert_eq!(biblioteca.len(), REGEX_LIBRARY.len());
    for (era, entry) in biblioteca.into_iter().zip(REGEX_LIBRARY) {
        assert_eq!(entry.id, era.id);
        assert_eq!(entry.text(), corrigido(&era.text), "{}", era.id);
        let secao = if era.section == "class" { Section::Class } else { Section::Essentials };
        assert_eq!(entry.section, secao, "{}", era.id);
        assert_eq!(
            (entry.name(GameNames::Pt).to_owned(), entry.about(GameNames::Pt).to_owned()),
            (oficial(&era.pt.name), oficial(&era.pt.desc)),
            "{}",
            era.id
        );
        assert_eq!((entry.name(GameNames::En), entry.about(GameNames::En)), (&*era.en.name, &*era.en.desc));
        let sel = entry.selection();
        assert_eq!(sel.classes, era.classes.into_iter().collect::<HashSet<_>>(), "{}", era.id);
        assert_eq!(sel.options, era.mods.into_iter().collect::<HashSet<_>>(), "{}", era.id);
    }
}
