//! Desenha as abas Guias e Builds em PNG, **sem abrir janela**, do tamanho que elas têm na janela do app. Nenhum
//! arquivo do jogador é lido nem gravado.
//!
//! ```bash
//! cargo run -p gde-ui --example guias -- /tmp/guias
//! ```

use std::path::PathBuf;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::{Dictionary, GameData, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::{builds, guides};
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("guias"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados");
    // O que capturar: (nome, guia, capítulo). Sem guia, a biblioteca.
    let shots: &[(&str, Option<&str>, usize)] = &[
        ("biblioteca", None, 0),
        ("craft-0", Some("craft-basico"), 0),
        ("craft-1", Some("craft-basico"), 1),
        ("craft-2", Some("craft-basico"), 2),
        ("craft-3", Some("craft-basico"), 3),
        ("craft-4", Some("craft-basico"), 4),
        ("craft-5", Some("craft-basico"), 5),
        ("defesas-0", Some("defesas-resistencias"), 0),
        ("defesas-1", Some("defesas-resistencias"), 1),
        ("defesas-3", Some("defesas-resistencias"), 3),
        ("equip-1", Some("equipamentos-campanha"), 1),
        ("regex-1", Some("regex-no-poe2"), 1),
    ];
    let only = std::env::var("GDE_SHOT").ok();
    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("alta", 1320.0, 2600.0), ("menor", 1200.0, 583.0)] {
        for lang in UiLang::ALL {
            let config = gde_core::config::prepare(None, lang).config;
            // O português da interface com o jogo em português, e o inglês com o jogo em inglês; e um cruzado.
            for names in [GameNames::Pt, GameNames::En] {
                if (lang == UiLang::PtBr) != (names == GameNames::Pt) && size != "alta" {
                    continue;
                }
                let mut config = config.clone();
                config.ui.game_names = names;
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let theme = Theme::for_width(units.width).at(scale);
                let dict = Dictionary::new(lang).with_game(names);
                let tag = format!("{}-{}-{size}", lang.tag(), if names == GameNames::Pt { "jogo-pt" } else { "jogo-en" });
                for (name, guide, chapter) in shots {
                    if only.as_deref().is_some_and(|wanted| !name.starts_with(wanted)) {
                        continue;
                    }
                    let mut state = guides::State::default();
                    state.load_art_now();
                    state.demo_workshop();
                    if let Some(id) = guide {
                        state.update(guides::Message::Open(id), &mut config);
                        state.update(guides::Message::Chapter(*chapter), &mut config);
                    }
                    let scene = guides::Scene { theme, dict, pace: Pace::POSED, config: &config, view: data.view(lang, names) };
                    let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                    let file = dir.join(format!("guias-{name}-{tag}.png"));
                    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
                }
                for (name, open) in [("builds", None), ("build", Some("chaos-dot-lich"))] {
                    if only.as_deref().is_some_and(|wanted| !name.starts_with(wanted)) {
                        continue;
                    }
                    let mut state = builds::State::default();
                    state.load_art_now();
                    if let Some(id) = open {
                        state.update(builds::Message::Open(id.into()), &mut config);
                    }
                    let scene = builds::Scene { theme, dict, pace: Pace::POSED, config: &config };
                    let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
                    let file = dir.join(format!("{name}-{tag}.png"));
                    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
                }
            }
        }
    }
    println!("capturas em {}", dir.display());
}
