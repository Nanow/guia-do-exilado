//! A ordem alfabética do `localeCompare` do Node (a colação raiz do ICU), que os scripts antigos usavam para ordenar
//! gemas, augments e modificadores de mapa. Ordenar byte a byte mudaria a ordem dos arquivos sem mudar nada no jogo:
//! "Kelari, the Tainted Sands" vem antes de "Kelari's Malediction" (a vírgula vem antes do apóstrofo no ICU, e depois
//! na tabela ASCII).
//!
//! Só o que os nomes do jogo usam: espaço e pontuação antes dos números, números antes das letras, letra sem diferença
//! de maiúscula nem de acento no primeiro nível; depois o acento; por fim minúscula antes de maiúscula.

use std::cmp::Ordering;

/// Pontuação e símbolos na ordem da colação raiz do ICU (CLDR), do menor para o maior.
const PONTUACAO: &str = "_-‐‑‒–—―,;:!¡?¿.…'‘’‚‛\"“”„«»()[]{}§¶@*/\\&#%‰†‡•`´˜^¯¨°©®+±÷×<=>¬|¦~¤¢$£¥€";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Peso {
    Espaco,
    Pontuacao(usize),
    Digito(u32),
    Letra(char),
    Outro(char),
}

/// Compara como `a.localeCompare(b)`.
pub fn comparar(a: &str, b: &str) -> Ordering {
    let primario = |s: &str| s.chars().map(|c| peso(c).0).collect::<Vec<_>>();
    let acentos = |s: &str| s.chars().map(|c| peso(c).1).collect::<Vec<_>>();
    let caixa = |s: &str| s.chars().map(char::is_uppercase).collect::<Vec<_>>();
    primario(a)
        .cmp(&primario(b))
        .then_with(|| acentos(a).cmp(&acentos(b)))
        .then_with(|| caixa(a).cmp(&caixa(b)))
}

/// O peso de primeiro nível e o acento (0 = sem acento).
fn peso(c: char) -> (Peso, u8) {
    if c.is_whitespace() {
        return (Peso::Espaco, 0);
    }
    if let Some(i) = PONTUACAO.chars().position(|p| p == c) {
        return (Peso::Pontuacao(i), 0);
    }
    if let Some(d) = c.to_digit(10) {
        return (Peso::Digito(d), 0);
    }
    let minuscula = c.to_lowercase().next().unwrap_or(c);
    let (base, acento) = sem_acento(minuscula);
    if base.is_alphabetic() {
        (Peso::Letra(base), acento)
    } else {
        (Peso::Outro(base), 0)
    }
}

/// A letra sem o acento (as do latim que aparecem nos nomes) e qual acento era.
fn sem_acento(c: char) -> (char, u8) {
    const TABELA: [(&str, char); 7] = [
        ("áàâãäå", 'a'),
        ("ç", 'c'),
        ("éèêë", 'e'),
        ("íìîï", 'i'),
        ("ñ", 'n'),
        ("óòôõö", 'o'),
        ("úùûü", 'u'),
    ];
    for (acentuadas, base) in TABELA {
        if let Some(i) = acentuadas.chars().position(|a| a == c) {
            return (base, u8::try_from(i + 1).unwrap_or(u8::MAX));
        }
    }
    (c, 0)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn em_ordem(nomes: &[String]) -> Result<(), String> {
        for par in nomes.windows(2) {
            if comparar(&par[0], &par[1]) == Ordering::Greater {
                return Err(format!("{:?} veio antes de {:?}", par[0], par[1]));
            }
        }
        Ok(())
    }

    #[test]
    fn casos_do_icu() {
        assert_eq!(comparar("Kelari, the Tainted Sands", "Kelari's Malediction"), Ordering::Less);
        assert_eq!(comparar("Arc", "arc"), Ordering::Greater);
        assert_eq!(comparar("arc", "Arcane"), Ordering::Less);
        assert_eq!(comparar("Arc Blast", "Arcane"), Ordering::Less);
        assert_eq!(comparar("Rune 2", "Rune A"), Ordering::Less);
        assert_eq!(comparar("e", "é"), Ordering::Less);
        assert_eq!(comparar("é", "f"), Ordering::Less);
    }

    fn assets(arquivo: &str) -> serde_json::Value {
        let caminho = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data").join(arquivo);
        serde_json::from_str(&std::fs::read_to_string(caminho).unwrap()).unwrap()
    }

    fn nomes(lista: &serde_json::Value, campo: &str) -> Vec<String> {
        lista.as_array().unwrap().iter().map(|x| x[campo].as_str().unwrap().to_owned()).collect()
    }

    /// A ordem que o Node deixou nos arquivos de hoje é a que esta comparação dá: rodar o importador de novo não
    /// embaralha nada.
    #[test]
    fn a_ordem_dos_arquivos_de_hoje() {
        em_ordem(&nomes(&assets("gems.json")["gems"], "name")).unwrap();
        em_ordem(&nomes(&assets("augments.json"), "name")).unwrap();
        em_ordem(&nomes(&assets("map-mods.json")["mods"], "id")).unwrap();
    }
}
