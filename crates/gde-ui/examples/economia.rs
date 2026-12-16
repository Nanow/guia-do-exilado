//! Desenha a aba Economia em PNG, **sem abrir janela e sem rede**: os preços são de exemplo, escritos aqui, no
//! formato do poe.ninja.
//!
//! ```bash
//! cargo run -p gde-ui --example economia -- /tmp/economia
//! ```

use std::path::PathBuf;

use iced::Size;

use gde_core::config::GameNames;
use gde_core::{Dictionary, GameData, UiLang};
use gde_net::{League, Leagues};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::economy::{self, Message, Mode};
use gde_ui::theme::{self as tk, Theme};

const CURRENCY: &str = r#"{"core":{"rates":{"exalted":461.0,"chaos":7.66},"primary":"divine"},
 "lines":[
  {"id":"divine","primaryValue":1,"sparkline":{"totalChange":-0.13,"data":[-6.38,-5.49,-4.12,-1.94,-0.89,-3.12,-0.13]}},
  {"id":"exalted","primaryValue":0.002169,"volumePrimaryValue":35.0,"sparkline":{"totalChange":18.43,"data":[3.91,6.19,2.31,1.41,3.46,8.61,18.43]}},
  {"id":"chaos","primaryValue":0.1305,"sparkline":{"totalChange":0.09,"data":[7.12,5.79,4.42,1.94,0.86,3.21,0.09]}},
  {"id":"alch","primaryValue":0.002985,"sparkline":{"totalChange":-40.26,"data":[-18.17,-7.53,17.57,5.3,-0.78,-20.59,-40.26]}},
  {"id":"mirror","primaryValue":1840.5,"sparkline":{"totalChange":4.2,"data":[1,2,3,2,3,4,4.2]}},
  {"id":"annul","primaryValue":0.31,"sparkline":{"totalChange":-2.5,"data":[1,0,-1,-2,-3,-2,-2.5]}}],
 "items":[
  {"id":"divine","name":"Divine Orb","detailsId":"divine-orb"},
  {"id":"exalted","name":"Exalted Orb","detailsId":"exalted-orb"},
  {"id":"chaos","name":"Chaos Orb","detailsId":"chaos-orb"},
  {"id":"alch","name":"Orb of Alchemy","detailsId":"orb-of-alchemy"},
  {"id":"mirror","name":"Mirror of Kalandra","detailsId":"mirror-of-kalandra"},
  {"id":"annul","name":"Orb of Annulment","detailsId":"orb-of-annulment"}]}"#;

/// As tábuas, da rota dos itens do poe.ninja: uma linha para cada raridade.
const TABLETS: &str = r#"{"core":{"rates":{"exalted":505.9,"chaos":5.51},"primary":"divine"},"lines":[
  {"detailsId":"overseer-normal","name":"Overseer Tablet","variant":"Normal","primaryValue":0.514,"sparkLine":{"totalChange":-1.3,"data":[0,null,-1.5,-10.48,null,-9.74,-1.3]}},
  {"detailsId":"temple-normal","name":"Temple Tablet","variant":"Normal","primaryValue":0.3628,"sparkLine":{"totalChange":37.11,"data":[0,null,1.89,-10.9,null,-41.19,37.11]}},
  {"detailsId":"temple-magic","name":"Temple Tablet","variant":"Magic","primaryValue":0.21,"sparkLine":{"totalChange":5.0,"data":[0,1,2,3,4,4,5]}},
  {"detailsId":"irradiated-rare","name":"Irradiated Tablet","variant":"Rare","primaryValue":0.0519,"sparkLine":{"totalChange":null,"data":[]}}]}"#;

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("economia"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados");
    let prices = gde_net::trade::parse_ninja(&serde_json::from_str(CURRENCY).expect("o JSON de exemplo"));
    let tablets = gde_net::trade::parse_ninja_items(&serde_json::from_str(TABLETS).expect("o JSON de exemplo"));
    let leagues = Leagues {
        list: vec![League { id: "Runes of Aldur".into(), text: "Runes of Aldur".into() }],
        suggested: "Runes of Aldur".into(),
    };
    for lang in UiLang::ALL {
        let mut config = gde_core::config::prepare(None, lang).config;
        let names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
        for shot in ["mercado", "detalhe", "tabuas", "conversor", "erro"] {
            let mut screen = economy::State::default();
            screen.update(Message::Opened, &mut config);
            if shot == "erro" {
                screen.update(Message::Leagues(Err(gde_net::NetError::retry_in(gde_net::NetErrorKind::RateLimited, 30))), &mut config);
            } else {
                screen.update(Message::Leagues(Ok(leagues.clone())), &mut config);
                screen.update(
                    Message::Loaded { generation: 0, kind: "Currency".into(), quiet: false, result: Ok(Some(prices.clone())) },
                    &mut config,
                );
                screen.update(Message::Fav("Currency".into(), "chaos".into()), &mut config);
            }
            if shot == "detalhe" {
                screen.update(Message::Pick("Currency".into(), "exalted".into()), &mut config);
            }
            if shot == "tabuas" {
                let kind = "PrecursorTablets";
                screen.update(Message::Show(gde_core::economy::View::Kind(kind.into())), &mut config);
                screen.update(
                    Message::Loaded { generation: 0, kind: kind.into(), quiet: false, result: Ok(Some(tablets.clone())) },
                    &mut config,
                );
                screen.update(Message::Pick(kind.into(), "temple-normal".into()), &mut config);
            }
            if shot == "conversor" {
                screen.update(Message::Mode(Mode::Converter), &mut config);
            }
            let scale = config.app_scale() as f32;
            let units = Size::new(1320.0 / scale, 723.0 / scale);
            let scene = economy::Scene {
                theme: Theme::for_width(units.width).at(scale),
                dict: Dictionary::new(lang).with_game(names),
                pace: Pace::POSED,
                config: &config,
                game: data.view(lang, names),
            };
            let (w, h, pixels) = headless::picture(screen.view(scene), units, scale, tk::BG);
            let file = dir.join(format!("{shot}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
    }
    println!("capturas em {}", dir.display());
}
