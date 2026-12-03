//! O [`crate::os`] de onde ainda não há porte: o Windows, até ele entrar, e qualquer outro sistema.
//!
//! As mesmas funções do `linux`, com os mesmos nomes. Cada uma **recusa sem derrubar o app**: sem instância única o app
//! segue como o primeiro, sem programa de som o alarme só não toca, sem as portas do teclado a tela não avisa nada. A
//! camada do Windows cria `windows/` com estas funções de verdade, e este arquivo fica só para os outros sistemas.

/// Nada a preparar.
pub fn prepare_process() {}

/// Fora do Wayland, a biblioteca de janelas sabe trazer uma janela para a frente.
pub fn can_raise_windows() -> bool {
    true
}

pub mod instance {
    use std::io;
    use std::path::Path;
    use std::sync::mpsc;

    use crate::instance::{Guard, Outcome};

    /// Nada segura o nome.
    pub type Held = ();

    /// Sem canal: o app segue como primeira instância.
    pub fn acquire(_data_dir: &Path) -> io::Result<Outcome> {
        let (_sender, requests) = mpsc::channel();
        Ok(Outcome::First { guard: Guard { _held: () }, requests })
    }

    /// Sem canal, ninguém para receber.
    pub fn send(_data_dir: &Path, _line: &str) -> io::Result<bool> {
        Ok(false)
    }
}

pub mod programs {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;

    fn unported() -> io::Error {
        io::Error::new(io::ErrorKind::Unsupported, "ainda não portado para este sistema")
    }

    pub fn launch(_target: &OsStr) -> io::Result<()> {
        Err(unported())
    }

    pub fn play_file(_file: &Path) -> io::Result<()> {
        Err(unported())
    }
}

pub mod access {
    use crate::access::Access;

    /// Este sistema não tem as portas do Linux: as duas ficam desconhecidas, e a tela não avisa nada.
    pub fn probe() -> Access {
        Access::default()
    }
}

pub mod setup {
    use gde_core::config::AppConfig;

    use crate::access::Access;
    use crate::hotkey_setup::{HotkeySetup, Notice, Tone};
    use crate::platform::HotkeyMode;

    /// Sem modo nenhum: a tela não oferece escolha e explica por quê.
    pub fn describe(_config: &AppConfig) -> HotkeySetup {
        HotkeySetup {
            routes: Vec::new(),
            chosen: None,
            unavailable: Some(Notice { tone: Tone::Info, title: "set.hk.unported", lines: vec!["set.hk.unported.d"] }),
            nogame_hint: "set.hk.nogame.d",
            conflict_hint: "set.hk.conflict.linux",
        }
    }

    pub fn chosen_mode(_config: &AppConfig) -> Option<HotkeyMode> {
        None
    }

    /// Não há modo a gravar: a config fica como está.
    pub fn store_mode(_config: &mut AppConfig, _mode: HotkeyMode) {}

    pub fn access_warnings(_mode: Option<HotkeyMode>, _access: &Access) -> Vec<Notice> {
        Vec::new()
    }
}
