//! Interface do Guia do Exilado em iced: a janela principal (o cabeçalho, as abas, a barra de estado e as
//! telas), os overlays por cima do jogo e o tema (cores, escala de texto e fontes do app em Electron).

pub mod app;
mod art;
pub mod comparator;
mod game_icons;
mod icon_mark;
mod ingame;
mod machine;
pub mod map_log;
pub mod motion;
pub mod net_task;
pub mod net_text;
pub mod ornaments;
pub mod progress;
pub mod overlays;
pub mod price;
pub mod screens;
pub mod shell;
pub mod theme;
pub mod follow_desk;
pub mod tools_desk;
pub mod updates;
pub mod upgrade_search;
pub mod widgets;

pub use app::run;
pub use theme::Theme;
