//! Onde ficam os arquivos do jogador.
//!
//! O app em Electron usa `app.getPath('userData')`, que no Linux é `$XDG_CONFIG_HOME/guia-do-exilado`
//! (ou `~/.config/guia-do-exilado`). O porte aponta para a **mesma pasta**, de propósito: os dois apps
//! leem e gravam o mesmo `config.json` enquanto a migração não fecha.

use std::path::{Path, PathBuf};

/// Nome da pasta: o mesmo do app em Electron (o `name` do `package.json` de lá), para os dois lerem o mesmo
/// `config.json`.
pub const APP_DIR: &str = "guia-do-exilado";

/// O outro nome que a pasta pode ter na 0.6.0 do **Windows**. O empacotador de lá tinha `productName: "Guia do Exilado"`
/// (no `build` do `package.json`, não no topo), e sem uma máquina com a 0.6.0 instalada não se sabe se ele chegou ao
/// `app.getPath('userData')`: `%APPDATA%\guia-do-exilado` ou `%APPDATA%\Guia do Exilado`. O app aceita os dois
/// ([`choose`]), e os dois apps continuam dividindo o `config.json`.
pub const OLD_WINDOWS_DIR: &str = "Guia do Exilado";

/// Pasta de dados do jogador. `GDE_USER_DATA` manda, como no app em Electron (`main.cjs:82`).
pub fn data_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("GDE_USER_DATA") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    let Some(base) = dirs::config_dir() else { return PathBuf::from(".").join(APP_DIR) };
    if cfg!(windows) {
        choose(&base, Path::exists)
    } else {
        base.join(APP_DIR)
    }
}

/// A pasta de sempre; a da 0.6.0 do Windows ([`OLD_WINDOWS_DIR`]) só quando a de sempre não existe e a outra tem um
/// `config.json`.
pub fn choose(base: &Path, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let usual = base.join(APP_DIR);
    let old = base.join(OLD_WINDOWS_DIR);
    if !exists(&usual) && exists(&old.join("config.json")) {
        old
    } else {
        usual
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pasta_da_0_6_0_do_windows_so_vale_sem_a_de_sempre() {
        let base = Path::new("C:/Users/x/AppData/Roaming");
        let usual = base.join(APP_DIR);
        let old = base.join(OLD_WINDOWS_DIR);
        let config_antiga = old.join("config.json");
        assert_eq!(choose(base, |_| false), usual, "máquina nova");
        assert_eq!(choose(base, |path| path == config_antiga), old, "só a 0.6.0, com a config dela");
        assert_eq!(choose(base, |path| path == old), usual, "a pasta antiga sem config não conta");
        assert_eq!(choose(base, |path| path == usual || path == config_antiga), usual, "a de sempre ganha");
    }

    #[test]
    fn a_pasta_termina_com_o_nome_do_app() {
        // Sem mexer no ambiente do processo (outros testes rodam em paralelo): só o caminho padrão.
        if std::env::var_os("GDE_USER_DATA").is_none() {
            let dir = data_dir();
            assert!(
                dir.ends_with(APP_DIR) || (cfg!(windows) && dir.ends_with(OLD_WINDOWS_DIR)),
                "esperava terminar em {APP_DIR}, veio {}",
                dir.display()
            );
        }
    }
}
