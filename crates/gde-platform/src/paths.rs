//! Onde ficam os arquivos do jogador.
//!
//! O app em Electron usa `app.getPath('userData')`, que no Linux é `$XDG_CONFIG_HOME/guia-do-exilado`
//! (ou `~/.config/guia-do-exilado`). O porte aponta para a **mesma pasta**, de propósito: os dois apps
//! leem e gravam o mesmo `config.json` enquanto a migração não fecha.

use std::path::PathBuf;

/// Nome da pasta: o mesmo do app em Electron (o `name` do `package.json` de lá), para os dois lerem o mesmo
/// `config.json`.
pub const APP_DIR: &str = "guia-do-exilado";

/// Pasta de dados do jogador. `GDE_USER_DATA` manda, como no app atual (`main.cjs:82`).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("GDE_USER_DATA") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    dirs::config_dir()
        .map(|dir| dir.join(APP_DIR))
        .unwrap_or_else(|| PathBuf::from(".").join(APP_DIR))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasta_termina_com_o_nome_do_app() {
        // Sem mexer no ambiente do processo (outros testes rodam em paralelo): só o caminho padrão.
        if std::env::var_os("GDE_USER_DATA").is_none() {
            assert!(
                data_dir().ends_with(APP_DIR),
                "esperava terminar em {APP_DIR}, veio {}",
                data_dir().display()
            );
        }
    }
}
