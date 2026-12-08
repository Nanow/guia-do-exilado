//! Núcleo do Guia do Exilado: tipos e regras puras.
//!
//! Regra do porte: este crate **não** conhece iced nem sistema operacional. Nada aqui abre arquivo,
//! lê variável de ambiente ou desenha tela — só transforma dados. É o que deixa as regras do jogo
//! testáveis com `cargo test`, sem abrir janela.

/// Lê um campo de texto fechado (ex.: `price.listing`) sem recusar o arquivo: valor desconhecido
/// cai no padrão. O app em Electron não valida esses campos, e uma config estranha não pode derrubar o app.
///
/// Fica na raiz do crate porque `config` e `data` usam a mesma regra: macro declarada aqui vale para
/// os módulos declarados depois.
macro_rules! lenient_enum {
    ($tipo:ty, [$(($texto:literal, $variante:expr)),+ $(,)?]) => {
        impl<'de> Deserialize<'de> for $tipo {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = String::deserialize(d).unwrap_or_default();
                Ok(match text.as_str() {
                    $($texto => $variante,)+
                    _ => Self::default(),
                })
            }
        }
    };
}

pub mod builds;
pub mod campaign;
pub mod config;
pub mod craft;
pub mod craft_bench;
pub mod craft_odds;
pub mod craft_optimizer;
pub mod craft_prices;
pub mod craft_paste;
pub mod craft_plan;
pub mod data;
pub mod economy;
pub mod guide_engine;
pub mod guides;
pub mod hotkeys;
pub mod hud;
pub mod i18n;
pub mod item;
pub mod item_card;
pub mod item_lang;
pub mod level;
pub mod macros;
pub mod map_profiles;
pub mod maps;
pub mod overlay;
pub mod pob;
pub mod pob_trade;
pub mod pob_upgrade;
pub mod pob_verdict;
pub mod price;
pub mod price_check;
pub mod price_tip;
pub mod regex_library;
pub mod regex_saved;
pub mod regex_tools;
pub mod rewards;
pub mod state;
pub mod timer;
pub mod tools;

pub use config::{AppConfig, CONFIG_VERSION};
pub use data::{GameData, GameView};
pub use i18n::{Dictionary, UiLang};
