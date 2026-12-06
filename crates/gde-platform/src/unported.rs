//! O [`crate::os`] de onde ainda não há porte: qualquer sistema fora o Linux e o Windows.
//!
//! As mesmas funções do `linux`, com os mesmos nomes. Cada uma **recusa sem derrubar o app**: sem instância única o app
//! segue como o primeiro, sem programa de som o alarme só não toca, sem as portas do teclado a tela não avisa nada. A
//! camada do Windows (`windows/`) tem estas funções de verdade, e este arquivo fica só para os outros sistemas.

/// Nada a preparar.
pub fn prepare_process() {}

/// Fora do Wayland, a biblioteca de janelas sabe trazer uma janela para a frente.
pub fn can_raise_windows() -> bool {
    true
}

/// Fora do Linux e do Windows, o idioma vem só das variáveis de ambiente ([`crate::system::system_lang`]).
pub fn ui_language() -> Option<String> {
    None
}

/// As pastas onde o jogo pode estar: a busca do Linux, a única que existe fora do Windows.
pub fn game_folders(home: &std::path::Path) -> Vec<std::path::PathBuf> {
    crate::poe_paths::game_folders(home)
}

pub mod programs {
    use std::ffi::OsStr;
    use std::io;
    use std::path::Path;

    /// Pelo crate `open`, que no Windows chama o `ShellExecuteW` (e não o `cmd /c start`, que leria o caminho como
    /// comando) e não espera o programa.
    pub fn launch(target: &OsStr) -> io::Result<()> {
        open::that_detached(target)
    }

    pub fn play_file(_file: &Path, _done: impl FnOnce() + Send + 'static) -> io::Result<()> {
        Err(io::Error::new(io::ErrorKind::Unsupported, "ainda não portado para este sistema"))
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
            access_alert: "alert.access",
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
