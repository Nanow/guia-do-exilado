//! Interface do Guia do Exilado em iced.
//!
//! A Fase 1 entrega o esqueleto: janela principal com o cabeçalho, as abas, a barra de estado, a
//! tela de Configurações que de fato grava, e o tema (cores, escala de texto e fontes do app atual).
//! As abas de conteúdo chegam nas fases seguintes e por enquanto mostram o cartão "em breve", que é
//! o mesmo que o app atual já faz com Profit Calculator e Craft.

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
pub mod tools_desk;
pub mod updates;
pub mod upgrade_search;
pub mod widgets;

pub use app::run;
pub use theme::Theme;
