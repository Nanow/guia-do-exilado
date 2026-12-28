//! Desenha as vistas da Regex (Ferramentas › Regex, desde 10/12/2026) em PNG, **sem abrir janela**, do tamanho que elas
//! têm na janela do app: com o menu das Ferramentas ao lado.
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
use gde_core::{Dictionary, GameData, GameView, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::tools;
use gde_ui::theme::{self as tk, Theme};
use gde_ui::tools_desk::Desk;

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("regex"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let desk_dir = std::env::temp_dir().join(format!("gde-exemplo-regex-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&desk_dir);
    let desk = Desk::open(&desk_dir);
    let data = GameData::load().expect("os dados embutidos");
    // O item da Regex aberto; o `GDE_SECTION` escolhe a vista.
    std::env::set_var("GDE_TOOLS", "regex");
    // A janela padrão e a menor (1200x680), na escala de fábrica, sem o cabeçalho e a barra de estado.
    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("menor", 1200.0, 583.0)] {
        for lang in UiLang::ALL {
            let mut config = gde_core::config::prepare(None, lang).config;
            config.ui.game_names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
            for saved in config.regex.saved.iter_mut().take(3) {
                saved.fav = Some(true);
            }
            let view = GameView { data: &data, lang, names: config.ui.game_names };
            for section in ["create", "demo", "tablets", "library", "saved", "edit"] {
                std::env::set_var("GDE_SECTION", section);
                let state = tools::State::from_env(&config);
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let theme = Theme::for_width(units.width).at(scale);
                let scene = tools::Scene {
                    theme,
                    dict: Dictionary::new(lang).with_game(config.ui.game_names),
                    pace: Pace::POSED,
                    config: &config,
                    view,
                    desk: &desk,
                    now: 0.0,
                };
                let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                let file = dir.join(format!("{section}-{}-{size}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&desk_dir);
    println!("capturas em {}", dir.display());
}
