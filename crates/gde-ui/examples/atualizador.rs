//! Desenha o aviso de atualização em PNG, **sem abrir janela e sem rede**: a faixa que fica debaixo do cabeçalho, o
//! selo em que ela se recolhe e o cartão de Configurações → Sobre, em cada fase, nos dois idiomas. A Release é de
//! exemplo (com as notas de uma versão de verdade) e o transporte não sai da máquina.
//!
//! ```bash
//! cargo run -p gde-ui --example atualizador -- /tmp/atualizador
//! ```

use std::path::PathBuf;

use iced::widget::container;
use iced::{Element, Length, Padding, Size};

use gde_core::{Dictionary, UiLang};
use gde_net::updater::{Asset, Install, PackageKind, Release, UpdateError, Updater};
use gde_net::{NetError, NetErrorKind, NoNetwork};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::theme::{self as tk, Theme};
use gde_ui::updates::{self, Message, State};

/// As notas como o atualizador as recebe: o corpo da Release, que é este arquivo.
const NOTES: &str = include_str!("../../../docs/releases/v0.9.25.md");

fn release() -> Release {
    Release {
        version: "0.9.26".into(),
        notes: NOTES.into(),
        // O arquivo do AppImage, para o "Atualizar agora" passar da conferência e a fase de download aparecer.
        assets: vec![Asset {
            name: format!("Guia-{}.AppImage", std::env::consts::ARCH),
            size: 5,
            sha256: Some("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into()),
            url: "https://exemplo.invalid/guia".into(),
        }],
    }
}

/// As fases: o nome do arquivo e as mensagens que levam até ela.
fn shots() -> Vec<(&'static str, Vec<Message>)> {
    let found = || Message::Checked(Ok(Some(release())));
    let offline = || Message::Checked(Err(UpdateError::Net(NetError::new(NetErrorKind::Offline))));
    vec![
        ("parado", vec![]),
        ("emdia", vec![Message::Checked(Ok(None))]),
        ("semrede", vec![offline()]),
        ("nova", vec![found()]),
        ("novidades", vec![found(), Message::Notes]),
        ("baixando", vec![found(), Message::Install, Message::Progress(0.42)]),
        ("pronta", vec![found(), Message::Install, Message::Installed(Ok("/home/x/Guia.AppImage".into()))]),
        ("erro", vec![found(), Message::Install, Message::Installed(Err(UpdateError::Disk))]),
    ]
}

fn save(dir: &std::path::Path, file: &str, content: Element<'_, Message>, size: Size) {
    let (width, height, pixels) = headless::picture(content, size, 1.0, tk::BG);
    image::RgbaImage::from_raw(width, height, pixels).expect("a imagem").save(dir.join(file)).expect("o PNG");
}

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("atualizador"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let installs = [
        ("appimage", Install::AppImage("/home/x/Guia.AppImage".into())),
        ("pacote", Install::Package(PackageKind::Deb)),
        ("solto", Install::Loose),
    ];
    // A largura da janela padrão em unidades de interface (1320 px com a escala de 110%).
    let theme = Theme::for_width(1200.0);
    let pace = Pace::POSED;
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for (name, install) in &installs {
            for (shot, messages) in shots() {
                let mut state = State::new(Updater::with_transport(Box::new(NoNetwork), "0.9.25", install.clone()));
                for message in messages {
                    let _ = state.update(message);
                }
                let tag = format!("{name}-{shot}-{}", lang.tag());
                let card = container(state.view(theme, dict, pace)).width(Length::Fill).padding(Padding::from(24.0));
                save(&dir, &format!("cartao-{tag}.png"), card.into(), Size::new(760.0, 420.0));
                if let Some(strip) = state.banner(theme, dict, pace) {
                    save(&dir, &format!("faixa-{tag}.png"), strip, Size::new(1200.0, 200.0));
                }
                // O "Depois": a faixa se recolhe no selo, por extenso e só com a marca.
                let _ = state.update(updates::Message::Later);
                for (kind, compact) in [("selo", false), ("selo-curto", true)] {
                    if let Some(seal) = state.seal(theme, dict, pace, compact) {
                        let seal = container(seal).padding(Padding::from(12.0));
                        save(&dir, &format!("{kind}-{tag}.png"), seal.into(), Size::new(260.0, 56.0));
                    }
                }
            }
        }
    }
    println!("capturas em {}", dir.display());
}
