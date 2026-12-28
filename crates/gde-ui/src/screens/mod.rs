//! As telas da janela principal.
//!
//! Uma por aba do cabeçalho (Campanha, Mapas, Craft, Economia e Ferramentas), mais as Configurações e a
//! Ajuda. O Craft saiu das Ferramentas e virou aba própria em 02/12/2026. Guias e Builds continuam aqui, mas saíram
//! do cabeçalho no mesmo dia (ver `Tab::HIDDEN`); Builds voltou em 10/12/2026, com a Minha build ao lado, e saiu de novo
//! em 18/12/2026 (a Minha build ficou). A Regex fez o caminho contrário em 10/12/2026: deixou o cabeçalho e virou um item
//! das Ferramentas ([`tools::regex`]).

pub mod builds;
pub mod campaign;
pub mod coming_soon;
pub mod craft;
pub mod economy;
pub mod guides;
pub mod help;
pub mod maps;
pub mod mine;
pub mod pob;
pub mod settings;
pub mod site;
pub mod tools;
