//! Desenha o cartão do atualizador em PNG, **sem abrir janela e sem rede**: a Release é de exemplo e o transporte
//! não sai da máquina.
//!
//! ```bash
//! cargo run -p gde-ui --example atualizador -- /tmp/atualizador
//! ```

use std::path::PathBuf;

use iced::widget::container;
use iced::{Length, Padding, Size};

use gde_core::{Dictionary, UiLang};
use gde_net::updater::{Install, PackageKind, Release, UpdateError, Updater};
use gde_net::{NetError, NetErrorKind, NoNetwork};
use gde_ui::overlays::headless;
use gde_ui::theme::{self as tk, Theme};
use gde_ui::updates::{self, Message};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("atualizador"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let release = Release {
        version: "0.7.0".into(),
        notes: "- Economia nova\n- Atualizador no Linux".into(),
        assets: vec![],
    };
    let installs = [
        ("appimage", Install::AppImage("/home/x/Guia.AppImage".into())),
        ("pacote", Install::Package(PackageKind::Deb)),
        ("solto", Install::Loose),
    ];
    for lang in UiLang::ALL {
        for (name, install) in &installs {
            let shots: [(&str, Option<Message>); 4] = [
                ("parado", None),
                ("nova", Some(Message::Checked(Ok(Some(release.clone()))))),
                ("emdia", Some(Message::Checked(Ok(None)))),
                ("erro", Some(Message::Checked(Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)))))),
            ];
            for (shot, message) in shots {
                let mut state = updates::State::new(Updater::with_transport(Box::new(NoNetwork), "0.6.0", install.clone()));
                if let Some(message) = message {
                    let _ = state.update(message);
                }
                let units = Size::new(760.0, 300.0);
                let theme = Theme::for_width(1320.0);
                let card = container(state.view(theme, Dictionary::new(lang)))
                    .width(Length::Fill)
                    .padding(Padding::from(24.0));
                let (w, h, pixels) = headless::picture(card.into(), units, 1.0, tk::BG);
                let file = dir.join(format!("{name}-{shot}-{}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
        }
    }
    println!("capturas em {}", dir.display());
}
