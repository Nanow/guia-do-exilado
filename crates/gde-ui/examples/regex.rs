//! Desenha as vistas da aba Regex em PNG, **sem abrir janela**, do tamanho que elas têm na janela do app.
//!
//! ```bash
//! cargo run -p gde-ui --example regex -- /tmp/regex
//! ```
//!
//! Serve também porque a captura do app (`GDE_SNAPSHOT_DIR`) não mostra o texto das áreas de várias linhas: o
//! iced as guarda por referência fraca, e a foto chega depois de ela morrer. Na tela elas aparecem.

use std::path::PathBuf;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::{Dictionary, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::regex;
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("regex"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    // A janela padrão e a menor (1200x680), na escala de fábrica, sem o cabeçalho e a barra de estado.
    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("menor", 1200.0, 583.0)] {
        for lang in UiLang::ALL {
            let mut config = gde_core::config::prepare(None, lang).config;
            config.ui.game_names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
            for saved in config.regex.saved.iter_mut().take(3) {
                saved.fav = Some(true);
            }
            for section in ["create", "demo", "library", "saved", "edit", "settings"] {
                std::env::set_var("GDE_SECTION", section);
                let state = regex::State::from_env(&config);
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let theme = Theme::for_width(units.width).at(scale);
                let scene = regex::Scene { theme, dict: Dictionary::new(lang).with_game(config.ui.game_names), pace: Pace::POSED, config: &config };
                let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                let file = dir.join(format!("{section}-{}-{size}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
        }
    }
    println!("capturas em {}", dir.display());
}
