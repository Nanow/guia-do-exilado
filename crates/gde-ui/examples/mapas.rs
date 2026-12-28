//! Desenha as vistas da aba Mapas em PNG, **sem abrir janela**, do tamanho que elas têm na janela do app. As
//! passadas são de exemplo: nenhum arquivo do jogador é lido.
//!
//! ```bash
//! cargo run -p gde-ui --example mapas -- /tmp/mapas
//! ```

use std::path::PathBuf;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::maps::profiles::{self as map_profiles, Kind};
use gde_core::{Dictionary, GameData, UiLang};
use gde_platform::JsonStore;
use gde_ui::map_log::MapLog;
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::maps;
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("mapas"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados");
    let temp = std::env::temp_dir().join(format!("gde-exemplo-mapas-{}", std::process::id()));
    let mapa = &data.atlas_maps[0].id;
    let run = |dias: i64, level: i64, secs: i64, deaths: u32| {
        serde_json::json!({ "mapId": mapa, "seed": dias.to_string(), "level": level,
            "at": 1_796_160_000_000_i64 - dias * 86_400_000, "secs": secs, "deaths": deaths })
    };
    JsonStore::new(&temp, "mapas")
        .write(&serde_json::json!({
            "runs": [run(9, 68, 412, 1), run(4, 75, 251, 0), run(2, 79, 305, 2), run(0, 80, 188, 0)],
            // Os filtros que só o site tem, para a vista Buscar mostrar um de cada.
            "search": { "avoidSkulls": 2, "site": { "tierMin": 15, "priceMax": 5, "corrupted": "no" } },
        }))
        .expect("as passadas de exemplo");
    let log = MapLog::open(JsonStore::new(&temp, "mapas"));

    for (size, width, height) in [("padrao", 1320.0_f32, 723.0_f32), ("menor", 1200.0, 583.0), ("alta", 1320.0, 2000.0)] {
        for lang in UiLang::ALL {
            let mut config = gde_core::config::prepare(None, lang).config;
            let names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
            for (id, level) in [("058", 3), ("049", 2), ("026", 1), ("313", 2)] {
                map_profiles::click_skull(&mut config.map_info, id, level);
            }
            map_profiles::set_min(&mut config.map_info, "rarity", 40);
            map_profiles::click_star(&mut config.map_info, "035", 1);
            map_profiles::create(&mut config.map_info, Kind::Risk, "Monge de gelo", "");
            for section in ["criteria", "picker", "site", "catalog", "search", "details", "profiles", "manage", "atlas"] {
                std::env::set_var("GDE_SECTION", section);
                let screen = maps::State::from_env();
                let scale = config.app_scale() as f32;
                let units = Size::new(width / scale, height / scale);
                let scene = maps::Scene {
                    theme: Theme::for_width(units.width).at(scale),
                    dict: Dictionary::new(lang).with_game(names),
                    pace: Pace::POSED,
                    config: &config,
                    view: data.view(lang, names),
                    log: &log,
                };
                let (w, h, pixels) = headless::picture(screen.view(scene), units, scale, tk::BG);
                let file = dir.join(format!("{section}-{}-{size}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&temp);
    println!("capturas em {}", dir.display());
}
