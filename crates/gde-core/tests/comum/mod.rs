//! O que os testes de busca contra itens copiados do jogo têm em comum: separar os itens de um arquivo e ler as linhas
//! de cada um como o jogo as mostra.

use std::sync::LazyLock;

use regex::Regex;

/// A faixa de valores que só a cópia avançada traz: `(12-14)`.
static FAIXA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(-?\d+(?:\.\d+)?[-–]-?\d+(?:\.\d+)?\)").expect("padrão fixo"));

/// Os itens de um arquivo de exemplos, separados por `=====`.
pub fn itens(texto: &str) -> Vec<&str> {
    texto.split("=====").map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// As linhas do item como o jogo as mostra, em minúsculas: sem o cabeçalho de cada modificador
/// (`{ Prefix Modifier … }`), sem a faixa de valores (`(12-14)`) e sem o aviso do fim da linha (`— Unscalable Value`),
/// que só a cópia avançada traz.
pub fn linhas(item: &str) -> Vec<String> {
    item.lines()
        .map(|linha| linha.trim().trim_start_matches('\u{3164}'))
        .filter(|linha| !linha.is_empty() && !linha.starts_with('{') && !linha.starts_with("----"))
        .map(|linha| linha.split(" — ").next().unwrap_or(linha))
        .map(|linha| FAIXA.replace_all(linha, "").to_lowercase())
        .collect()
}
