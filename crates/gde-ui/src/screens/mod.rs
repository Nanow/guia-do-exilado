//! As telas da janela principal.
//!
//! Uma por aba do cabeçalho (Campanha, Regex, Mapas, Craft, Economia e Ferramentas), mais as Configurações e a
//! Ajuda. O Craft saiu das Ferramentas e virou aba própria em 02/12/2026. Guias e Builds continuam aqui, mas saíram
//! do cabeçalho no mesmo dia (ver `Tab::HIDDEN`).

pub mod builds;
pub mod campaign;
pub mod coming_soon;
pub mod craft;
pub mod economy;
pub mod guides;
pub mod help;
pub mod maps;
pub mod pob;
pub mod regex;
pub mod settings;
pub mod tools;
