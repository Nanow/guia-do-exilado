//! Camada de sistema do Guia do Exilado: o que toca disco, ambiente e área de trabalho.
//!
//! Fica separada do núcleo para `gde-core` continuar testável sem abrir arquivo nenhum.
//!
//! **Uma pasta por sistema, com as mesmas funções.** Os arquivos daqui de cima são a regra, sem sistema operacional; o
//! que fala com o sistema mora em `linux/` e em `windows/`. As funções que todo sistema oferece com os mesmos nomes são
//! chamadas por [`os`], e este é o único lugar do crate que escolhe o sistema. Onde ainda não há porte (outro sistema),
//! o [`os`] é o `unported`, que recusa sem derrubar o app.

pub mod access;
/// A área de transferência (`arboard`), a mesma nos dois sistemas.
#[cfg(any(target_os = "linux", windows))]
pub mod clipboard;
pub mod exports;
pub mod follow_store;
pub mod game_window;
pub mod hotkey_setup;
pub mod instance;
pub mod keys;
pub mod local_time;
pub mod log;
pub mod log_state;
pub mod log_watcher;
pub mod paths;
pub mod platform;
pub mod pob_paths;
pub mod poe_paths;
pub mod sound;
pub mod store;
pub mod system;
/// O ponto de aviso no ícone da bandeja. Só onde há bandeja (é quem traz o `image`).
#[cfg(any(target_os = "linux", windows))]
pub mod tray_mark;
pub mod vk;

/// A implementação Linux do [`platform::Platform`], da bandeja e das funções de [`os`].
#[cfg(target_os = "linux")]
pub mod linux;

/// A implementação Windows, pelo crate `gde-win32` (o único com `unsafe`).
#[cfg(windows)]
pub mod windows;

/// Onde ainda não há porte: qualquer sistema fora o Linux e o Windows.
#[cfg(not(any(target_os = "linux", windows)))]
mod unported;

/// As funções que todo sistema oferece, com os mesmos nomes: `prepare_process`, `can_raise_windows`, `ui_language`,
/// `game_folders` e os módulos `programs`, `access` e `setup`. O resto do crate chama `os::...` e não sabe em qual
/// sistema está.
#[cfg(target_os = "linux")]
use linux as os;
#[cfg(windows)]
use windows as os;
#[cfg(not(any(target_os = "linux", windows)))]
use unported as os;

/// Prepara o processo, antes de qualquer thread e de a placa de vídeo ser aberta. No Linux escolhe o driver de vídeo e
/// pode recomeçar o processo com ele; no Windows tira o OpenGL do wgpu; nos outros sistemas, nada.
pub fn prepare_process() {
    os::prepare_process();
}

pub use log::DebugLog;
pub use log_state::{LogState, LogStatus, Signal};
pub use log_watcher::{LogEvent, LogEventKind, LogWatcher};
pub use paths::data_dir;
pub use platform::{
    Binding, Copies, Foreground, GamePlace, HotkeyFired, HotkeyMode, HotkeyReport, MenuKey, Platform, TrayIcon,
    TypingKey,
};
pub use store::JsonStore;
