//! As chamadas do Windows que pedem `unsafe`, embrulhadas em funções seguras. É o **único** crate do Guia do Exilado com
//! `unsafe` (decisão de 03/12/2026): o resto do workspace continua com `unsafe_code = "forbid"`.
//!
//! Regras deste crate:
//!
//! - **nenhuma regra do jogo aqui dentro.** Ele só busca o dado do sistema (a classe da janela em foco, o monitor, o
//!   estado de uma tecla) e entrega; quem decide é o `gde-platform`;
//! - cada bloco `unsafe` faz uma operação só e diz por que é seguro (`clippy::undocumented_unsafe_blocks` e
//!   `clippy::multiple_unsafe_ops_per_block`, no `Cargo.toml`);
//! - nada de ler ou escrever memória de outro processo, nada de injetar, nada de gancho no teclado. A única consulta a
//!   outro processo é a exceção documentada em `docs/POLITICAS_GGG.md` ("A exceção do `OpenProcess`"): o nome do
//!   executável e o bit de elevação, com o direito mínimo (`PROCESS_QUERY_LIMITED_INFORMATION`), fechando na hora.
//!
//! Fora do Windows o crate fica vazio.

#![cfg(windows)]

pub mod hotkeys;
pub mod input;
pub mod messages;
pub mod process;
pub mod system;
pub mod window;

/// O texto com o zero do fim, como o Windows pede (`PCWSTR`).
pub(crate) fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

/// O texto de um buffer do Windows, até o tamanho que ele disse ter escrito.
pub(crate) fn from_wide(buffer: &[u16], len: usize) -> String {
    String::from_utf16_lossy(&buffer[..len.min(buffer.len())])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_texto_vai_com_o_zero_do_fim_e_volta_igual() {
        let texto = wide("Path of Exile 2 — ação");
        assert_eq!(texto.last(), Some(&0));
        assert_eq!(from_wide(&texto, texto.len() - 1), "Path of Exile 2 — ação");
        assert_eq!(from_wide(&texto, 999), "Path of Exile 2 — ação\0", "tamanho maior que o buffer não estoura");
    }
}
