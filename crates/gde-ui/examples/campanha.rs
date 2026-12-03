//! Desenha as vistas da Campanha que não são a Progressão em PNG, **sem abrir janela**, do tamanho que elas têm
//! na janela do app. O progresso é de exemplo: nenhum arquivo do jogador é lido.
//!
//! ```bash
//! cargo run -p gde-ui --example campanha -- /tmp/campanha
//! ```

use std::path::PathBuf;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::timer::TimerEnv;
use gde_core::{Dictionary, GameData, UiLang};
use gde_platform::{JsonStore, LogState};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::progress::Progress;
use gde_ui::screens::campaign;
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("campanha"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let state = std::env::temp_dir().join(format!("gde-exemplo-campanha-{}", std::process::id()));
    let progress = || Progress::open(GameData::load().expect("os dados"), JsonStore::new(&state, "state"));
    let meio = {
        let config = gde_core::config::prepare(None, UiLang::PtBr).config;
        let progress = progress();
        let pages = progress.pages(&config);
        pages.visible[pages.visible.len() * 2 / 5].step.id.clone()
    };
    let store = JsonStore::new(&state, "state");
    store
        .write(&serde_json::json!({
            "guide": { "stepId": meio },
            "timer": { "currentAct": 3, "manualPause": true, "run": {
                "id": "a", "startedAt": "2026-12-01T21:11:43.304Z", "finished": false,
                "acts": [4210.0, 5125.0, 1630.0, 0, 0, 0, 0] } },
            "history": [{ "id": "b", "startedAt": "2026-11-20T12:00:00.000Z", "finished": true,
                "acts": [4500.0, 4800.0, 6100.0, 5900.0, 2100.0, 1900.0, 2000.0] }],
        }))
        .expect("o progresso de exemplo");

    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("menor", 1200.0, 583.0), ("alta", 1320.0, 2600.0)] {
        for lang in UiLang::ALL {
            let mut config = gde_core::config::prepare(None, lang).config;
            config.ui.game_names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
            for section in ["rewards", "perf", "perf-reset", "settings"] {
                std::env::set_var("GDE_SECTION", section);
                let screen = campaign::State::from_env();
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let (progress, game, env) = (progress(), LogState::new(), TimerEnv::default());
                let scene = campaign::Scene {
                    theme: Theme::for_width(units.width).at(scale),
                    dict: Dictionary::new(lang).with_game(config.ui.game_names),
                    pace: Pace::POSED,
                    config: &config,
                    progress: &progress,
                    game: &game,
                    env: &env,
                };
                let (w, h, pixels) = headless::picture(screen.view(scene), units, scale, tk::BG);
                let file = dir.join(format!("{section}-{}-{size}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&state);
    println!("capturas em {}", dir.display());
}
