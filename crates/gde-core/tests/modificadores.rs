//! O gerador de busca contra **a lista inteira de modificadores do jogo** (`assets/data/modificadores.tsv`).
//!
//! Quatro perguntas: todo modificador tem uma opção que o acha? Cada opção acha só o que deve? O destaque de cada
//! opção acende exatamente nos equipamentos em que ela existe? E o nome na tela usa só palavras do jogo?

use std::collections::BTreeSet;

use gde_core::maps::profiles::fold;
use gde_core::regex_tools::{game_mods, GameMod, VendorGroup, VendorOption, VENDOR_CLASSES, VENDOR_GROUPS};
use regex::{Regex, RegexBuilder};

/// O texto como aparece no item: um número no lugar de cada `#`.
fn no_item(texto: &str) -> String {
    texto.replace('#', "12")
}

/// O jogo não diferencia maiúscula de minúscula.
fn padrao(opcao: &VendorOption) -> Regex {
    RegexBuilder::new(opcao.pattern).case_insensitive(true).build().expect("padrão válido")
}

fn modificadores() -> Vec<(&'static VendorGroup, &'static VendorOption, Regex)> {
    VENDOR_GROUPS
        .iter()
        .filter(|grupo| !grupo.is_property())
        .flat_map(|grupo| grupo.options.iter().map(move |opcao| (grupo, opcao, padrao(opcao))))
        .collect()
}

fn chave(grupo: &VendorGroup, opcao: &VendorOption) -> String {
    format!("{}:{}", grupo.id, opcao.id)
}

/// As linhas que a opção acha, segundo a lista.
fn achadas_por(chave: &str) -> Vec<&'static GameMod> {
    game_mods().iter().filter(|linha| linha.options.contains(&chave)).collect()
}

#[test]
fn a_lista_esta_inteira_e_nos_dois_idiomas() {
    let linhas = game_mods();
    // 162 até 26/12/2026, quando entrou o sufixo do cetro da 1.0.1 do jogo (Puppet Master).
    assert_eq!(linhas.len(), 163);
    let classes: BTreeSet<&str> = VENDOR_CLASSES.iter().flat_map(|g| g.options).map(|classe| classe.id).collect();
    for linha in linhas {
        assert!(!linha.en.is_empty() && !linha.pt.is_empty(), "{}", linha.en);
        assert!(linha.en.is_ascii(), "o jogo em inglês só usa ASCII: {}", linha.en);
        assert!(!linha.gear.is_empty() && !linha.options.is_empty(), "{}", linha.en);
        assert!(linha.gear.iter().all(|classe| classes.contains(classe)), "{}", linha.en);
    }
    let unicas: BTreeSet<&str> = linhas.iter().map(|linha| linha.en).collect();
    assert_eq!(unicas.len(), linhas.len(), "linha repetida");
}

/// Toda linha do jogo é achada pelas opções esperadas, e por nenhuma outra.
#[test]
fn cada_modificador_do_jogo_e_achado_por_quem_deve() {
    let opcoes = modificadores();
    for linha in game_mods() {
        let acham: BTreeSet<String> = opcoes
            .iter()
            .filter(|(_, _, padrao)| padrao.is_match(&no_item(linha.en)))
            .map(|(grupo, opcao, _)| chave(grupo, opcao))
            .collect();
        assert!(!acham.is_empty(), "nenhuma opção acha: {}", linha.en);
        let esperadas: BTreeSet<String> = linha.options.iter().map(|id| (*id).to_owned()).collect();
        assert_eq!(acham, esperadas, "{}", linha.en);
    }
}

/// Nenhuma opção procura um texto que o jogo não escreve.
#[test]
fn toda_opcao_acha_algum_modificador() {
    for (grupo, opcao, _) in modificadores() {
        assert!(!achadas_por(&chave(grupo, opcao)).is_empty(), "{}", chave(grupo, opcao));
    }
}

/// O destaque acende nos equipamentos em que o modificador existe, nem mais nem menos. O que o cetro dá aos aliados
/// e aos lacaios tem grupo próprio, e não conta como vida ou velocidade do próprio item; a quebra da armadura do
/// inimigo, nas espadas e maças, também não conta como armadura.
#[test]
fn o_destaque_e_o_que_existe_no_equipamento() {
    for (grupo, opcao, _) in modificadores() {
        let existe: BTreeSet<&str> = achadas_por(&chave(grupo, opcao))
            .into_iter()
            .filter(|linha| {
                let dos_outros = linha.en.starts_with("Allies") || linha.en.starts_with("Minions");
                let do_inimigo = linha.en.starts_with("Break");
                (grupo.id == "allies" || !dos_outros) && (grupo.id == "inflict" || !do_inimigo)
            })
            .flat_map(|linha| linha.gear.iter().copied())
            .collect();
        let destaca: BTreeSet<&str> = VENDOR_CLASSES
            .iter()
            .flat_map(|grupo| grupo.options)
            .filter(|classe| classe.gear & opcao.gear != 0)
            .map(|classe| classe.id)
            .collect();
        assert_eq!(destaca, existe, "{}", chave(grupo, opcao));
    }
}

/// As palavras de um texto, sem acento e sem número: "Resist.-limite" vira `resist` e `limite`.
fn palavras(texto: &str) -> Vec<String> {
    fold(texto)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|palavra| !palavra.is_empty() && !palavra.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_owned)
        .collect()
}

/// O nome na tela é o texto do jogo encurtado: toda palavra dele (de quatro letras ou mais) está no texto oficial que
/// a opção acha, no mesmo idioma. Palavra cortada vale: "Resist." é "resistência".
#[test]
fn os_nomes_usam_as_palavras_do_jogo() {
    // A única palavra que não é do jogo: diz que basta uma das habilidades ("Any skills" é curta e passa sozinha).
    const DA_TELA: &[&str] = &["qualquer"];
    let mut fora: Vec<String> = Vec::new();
    for (grupo, opcao, _) in modificadores() {
        let linhas = achadas_por(&chave(grupo, opcao));
        for (nome, oficial) in [
            (opcao.en, linhas.iter().map(|linha| linha.en).collect::<Vec<_>>().join(" ")),
            (opcao.pt, linhas.iter().map(|linha| linha.pt).collect::<Vec<_>>().join(" ")),
        ] {
            let do_jogo = palavras(&oficial);
            for palavra in palavras(nome)
                .into_iter()
                .filter(|palavra| palavra.chars().count() >= 4 && !DA_TELA.contains(&palavra.as_str()))
            {
                if !do_jogo.iter().any(|oficial| oficial.starts_with(&palavra)) {
                    fora.push(format!("{}: \"{nome}\" tem \"{palavra}\", que não está em \"{oficial}\"", chave(grupo, opcao)));
                }
            }
        }
    }
    assert!(fora.is_empty(), "{} palavra(s) fora do texto do jogo:\n{}", fora.len(), fora.join("\n"));
}

/// As linhas que todo item tem, por ser o que é, não são modificador. Sem isto, "chance de crítico" marcava toda arma.
#[test]
fn nenhum_modificador_acha_as_linhas_fixas_do_item() {
    let mut fixas: Vec<String> = [
        "Critical Hit Chance: 5.00%",
        "Armour: 120 (augmented)",
        "Evasion Rating: 16",
        "Energy Shield: 203 (augmented)",
        "Runic Ward: 30 (augmented)",
        "Block chance: 20%",
        "Spirit: 100",
        "Physical Damage: 45-94 (augmented)",
        "Elemental Damage: 14-21 (fire), 14-27 (cold), 1-46 (lightning)",
        "Fire Damage: 1-3",
        "Cold Damage: 39-75 (augmented)",
        "Lightning Damage: 1-90",
        "Chaos Damage: 1-3",
        "Attacks per Second: 1.65 (augmented)",
        "Reload Time: 0.80",
        "Requires: Level 80, 108 Str, 108 Dex, 108 (augmented) Int",
        "Quality: +20% (augmented)",
        "Sockets: S S",
        "Item Level: 82",
        "Rarity: Rare",
        // Penalidade também não é o que se procura.
        "5% reduced Movement Speed",
        "Grants Skill: Parry",
        "Grants Skill: Raise Shield",
    ]
    .map(str::to_owned)
    .into();
    fixas.extend(VENDOR_CLASSES.iter().flat_map(|g| g.options).map(|classe| format!("Item Class: {}", classe.en)));
    for (grupo, opcao, padrao) in modificadores() {
        for linha in &fixas {
            assert!(!padrao.is_match(linha), "{} acha \"{linha}\"", chave(grupo, opcao));
        }
    }
}

/// O exemplo que motivou a revisão, com um item copiado do jogo: 30% de velocidade de movimento.
#[test]
fn as_botas_de_verdade_sao_achadas() {
    let botas = include_str!("itens/botas-raras-loath-tread.txt");
    let acham = |grupo: &str, id: &str| {
        let (_, _, padrao) =
            modificadores().into_iter().find(|(g, o, _)| (g.id, o.id) == (grupo, id)).expect("a opção");
        botas.lines().any(|linha| padrao.is_match(linha))
    };
    for (grupo, id) in [("speed", "move"), ("defs", "inces"), ("defmods", "esmod"), ("res", "fire"), ("res", "light")] {
        assert!(acham(grupo, id), "{grupo}:{id}");
    }
    for (grupo, id) in [("speed", "aspd"), ("defmods", "life"), ("res", "cold"), ("defs", "esrec")] {
        assert!(!acham(grupo, id), "{grupo}:{id}");
    }
}
