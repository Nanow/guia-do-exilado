//! Desenha a bancada de craft (Ferramentas → Craft BETA) em PNG, **sem abrir janela**, do tamanho que ela tem
//! na janela do app, em alguns estados: o arco novo, um raro com o material na mão, a revelação de um
//! profanado, as essências, os presságios e as runas nos soquetes (com o gasto aberto).
//!
//! ```bash
//! cargo run -p gde-ui --example craft -- /tmp/craft
//! ```

use std::path::PathBuf;
use std::time::Instant;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::craft_bench::MatTab;
use gde_core::{Dictionary, GameData, GameView, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::tools::{self, craft};
use gde_ui::theme::{self as tk, Theme};
use gde_ui::tools_desk::Desk;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/craft".into()));
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let desk_dir = std::env::temp_dir().join(format!("gde-exemplo-craft-{}", std::process::id()));
    let data = GameData::load().expect("os dados embutidos");
    let scenes: [(&str, Vec<craft::Message>); 10] = [
        (
            "chances",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("annul".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Target("IncreasedAccuracy".into()),
                craft::Message::Target("LocalIncreasedPhysicalDamagePercent".into()),
            ],
        ),
        ("alquimia", vec![craft::Message::Pick("alchemy".into())]),
        ("classe", vec![craft::Message::Class("Body_Armours_str_dex".into())]),
        // Uma das classes da expansão de 02/12/2026, com a figura da base baixada do PoE2DB.
        ("classe-nova", vec![craft::Message::Class("One_Hand_Maces".into())]),
        ("inicio", vec![]),
        (
            "raro",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Toggle("IncreasedAccuracy|1".into()),
            ],
        ),
        (
            "revelar",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("annul".into()),
                craft::Message::Apply,
                craft::Message::Pick("desecrate:Preserved Jawbone".into()),
                craft::Message::Apply,
                craft::Message::OpenReveal,
                craft::Message::Origin(craft::Origin::Desecrated),
                craft::Message::UsedOpen,
            ],
        ),
        (
            "essencias",
            vec![
                craft::Message::Tab(MatTab::Essences),
                craft::Message::PickGroup("Essence of Abrasion".into()),
                craft::Message::Origin(craft::Origin::Essence),
            ],
        ),
        ("pressagios", vec![craft::Message::Tab(MatTab::Omens), craft::Message::Omen("om-echoes")]),
        (
            "runas",
            vec![
                craft::Message::Tab(MatTab::Sockets),
                craft::Message::Pick("socket:0".into()),
                craft::Message::Apply,
                craft::Message::Pick("socket:1".into()),
                craft::Message::Apply,
                craft::Message::Pick("chaos".into()),
                craft::Message::UsedOpen,
            ],
        ),
    ];
    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        for (name, messages) in &scenes {
            let mut desk = Desk::open(&desk_dir);
            let mut state = tools::State::default();
            let view = GameView { data: &data, lang, names };
            let mut send = |message: tools::Message, config: &mut gde_core::config::AppConfig, desk: &mut Desk| {
                let ctx = tools::Ctx { config, desk, view, now: 0.0, instant: Instant::now() };
                let _ = state.update(message, ctx);
            };
            send(tools::Message::Open(tools::Tab::Craft), &mut config, &mut desk);
            for message in messages {
                send(tools::Message::Craft(message.clone()), &mut config, &mut desk);
            }
            // A janela padrão, na escala de fábrica, sem o cabeçalho e a barra de estado.
            let scale = config.app_scale() as f32;
            let units = Size::new(1320.0 / scale, 723.0 / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = tools::Scene {
                theme,
                dict: Dictionary::new(lang).with_game(names),
                pace: Pace::POSED,
                config: &config,
                view,
                desk: &desk,
                now: 0.0,
            };
            let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
            let file = dir.join(format!("{name}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
    }
    let _ = std::fs::remove_dir_all(&desk_dir);
    println!("capturas em {}", dir.display());
}
