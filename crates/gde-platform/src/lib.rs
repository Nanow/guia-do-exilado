//! Camada de sistema do Guia do Exilado: o que toca disco, ambiente e área de trabalho.
//!
//! Fica separada do núcleo para `gde-core` continuar testável sem abrir arquivo nenhum. O que é
//! específico de Linux está em módulos próprios; o Windows entra na Fase 8 pelo mesmo contrato.

pub mod access;
pub mod exports;
pub mod instance;
pub mod keys;
pub mod local_time;
pub mod log;
pub mod log_state;
pub mod log_watcher;
pub mod paths;
pub mod platform;
pub mod poe_paths;
pub mod sound;
pub mod store;
pub mod system;

/// A implementação Linux do [`platform::Platform`] (Fase 3). O Windows entra na Fase 8 por aqui.
#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "linux")]
pub mod tray;

pub use log::DebugLog;
pub use log_state::{LogState, LogStatus, Signal};
pub use log_watcher::{LogEvent, LogEventKind, LogWatcher};
pub use paths::data_dir;
pub use platform::{
    Binding, Copies, Foreground, GamePlace, HotkeyFired, HotkeyMode, HotkeyReport, Platform, TrayIcon,
};
pub use store::JsonStore;
