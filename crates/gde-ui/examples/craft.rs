//! Desenha a bancada de craft (a aba Craft) em PNG, **sem abrir janela**, do tamanho que ela tem na janela do app
//! (a janela padrão sem o cabeçalho e a barra de estado), em alguns estados: o arco novo, um raro com o material
//! na mão e alvos marcados, a pool aberta, a revelação de um profanado, as essências, os presságios, as runas nos
//! soquetes e o histórico. A cena `estreita` usa a janela mínima (1200 × 680).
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
use gde_ui::screens::craft;
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "/tmp/craft".into()));
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados embutidos");
    let scenes: [(&str, Vec<craft::Message>); 13] = [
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
                craft::Message::Pane(craft::Pane::Pool),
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
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Origin(craft::Origin::Desecrated),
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
            ],
        ),
        (
            "historico",
            vec![
                craft::Message::Pick("transmute".into()),
                craft::Message::Apply,
                craft::Message::Pick("augment".into()),
                craft::Message::Apply,
                craft::Message::Pick("regal".into()),
                craft::Message::Apply,
                craft::Message::Pick("divine".into()),
                craft::Message::Apply,
                craft::Message::Pane(craft::Pane::History),
            ],
        ),
        (
            "ligas",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Tab(MatTab::Alloys),
                craft::Message::Pane(craft::Pane::Pool),
                craft::Message::Origin(craft::Origin::Alloy),
            ],
        ),
        (
            "estreita",
            vec![
                craft::Message::Pick("alchemy".into()),
                craft::Message::Apply,
                craft::Message::Pick("exalt".into()),
                craft::Message::Target("IncreasedAccuracy".into()),
            ],
        ),
    ];
    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        for (name, messages) in &scenes {
            let mut state = craft::State::default();
            let view = GameView { data: &data, lang, names };
            for message in messages {
                let _ = state.update(message.clone(), view, Instant::now());
            }
            // A janela padrão (ou a mínima), na escala de fábrica, sem o cabeçalho (65) e a barra de estado (35).
            let scale = config.app_scale() as f32;
            let (width, height) = if *name == "estreita" { (1200.0, 680.0) } else { (1320.0, 820.0) };
            let units = Size::new(width / scale, (height - 100.0) / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = craft::Scene { theme, dict: Dictionary::new(lang).with_game(names), pace: Pace::POSED, view };
            let (w, h, pixels) = headless::picture(state.view(scene), units, scale, tk::BG);
            let file = dir.join(format!("{name}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
    }
    println!("capturas em {}", dir.display());
}
