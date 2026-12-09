//! Desenha as seções das Configurações e a Ajuda em PNG, **sem abrir janela**, do tamanho que têm na janela do app.
//!
//! ```bash
//! cargo run -p gde-ui --example configuracoes -- /tmp/configuracoes
//! ```
//!
//! Os atalhos saem com os avisos ligados (acesso negado, um conflito, um atalho recusado), para conferir o desenho de
//! cada um; a Ajuda sai nos dois modos dos atalhos, e a busca (Ctrl+F) com três palavras.

use std::path::PathBuf;

use iced::Size;

use gde_core::config::{GameNames, LinuxHotkeys};
use gde_core::{Dictionary, UiLang};
use gde_platform::access::{Access, Door};
use gde_platform::platform::{RejectReason, Rejected};
use gde_platform::{HotkeyMode, HotkeyReport, LogStatus};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::{help, settings};
use gde_ui::theme::{self as tk, Theme};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("configuracoes"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    // Alta o bastante para a seção inteira caber sem rolar (a janela padrão tem 723 de conteúdo).
    let (width, height) = (1320.0_f32, 1700.0_f32);
    for lang in UiLang::ALL {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
        let scale = config.app_scale() as f32;
        let units = Size::new(width / scale, height / scale);
        let theme = Theme::for_width(units.width).at(scale);
        let dict = Dictionary::new(lang).with_game(config.ui.game_names);
        let dados = gde_core::GameData::load().expect("os dados embutidos abrem");
        // O PoB2 não procurado (a captura não olha o disco) e os alarmes de fábrica, com o som ligado.
        let pob = gde_ui::screens::pob::compare::State::default();
        let tools = gde_core::tools::Tools { sound: true, ..Default::default() };
        let facts = settings::Facts {
            focus_detection: true,
            pob: Some(&pob),
            tools: Some(&tools),
            version: "0.6.0",
            log_status: LogStatus::Ok,
            log_file: Some(std::path::Path::new(
                "/home/jogador/.local/share/Steam/steamapps/common/Path of Exile 2/logs/Client.txt",
            )),
            game_open: Some(false),
            updates: None,
            data: Some(&dados),
        };
        for (name, mode) in [("sistema", None), ("evdev", Some(LinuxHotkeys::Evdev))] {
            config.hotkeys.linux_mode = mode;
            config.hotkeys.next = "Ctrl+D".into();
            for section in settings::Section::READY {
                let mut state = settings::State::default();
                // A Campanha sai como quem chegou pelo "Ajustes" da aba: com o "‹ Voltar para Campanha".
                let from = (section == settings::Section::Campaign).then_some(settings::Origin::Campaign);
                let _ = state.open(section, from);
                state.set_logs(Vec::new());
                state.set_access(Access { input: Door::Denied, uinput: Door::Open });
                state.set_hotkey_report(HotkeyReport {
                    mode: HotkeyMode::Evdev,
                    accepted: vec![],
                    rejected: vec![Rejected { id: "omnikey".into(), accel: "Capslock".into(), reason: RejectReason::NoAccess }],
                });
                if section == settings::Section::Hotkeys {
                    let _ = state.update(settings::Message::Arm("prev"), &mut config);
                }
                let view = state.view(theme, dict, Pace::POSED, &config, facts);
                let (w, h, pixels) = headless::picture(view, units, scale, tk::BG);
                let key = section.name();
                let file = dir.join(format!("{key}-{name}-{}.png", lang.tag()));
                image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
            }
            let panel = help::view(
                theme,
                dict,
                &config,
                "0.6.0",
                settings::Message::Help(false),
                settings::Message::HelpCustomize,
                settings::Message::HelpProject,
            );
            let (w, h, pixels) = headless::picture(panel, units, scale, tk::BG);
            let file = dir.join(format!("ajuda-{name}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
        // A busca (Ctrl+F): uma palavra que acha em várias seções, uma de uma seção só e uma que não acha nada.
        let palavras = if lang == UiLang::PtBr { ["atalho", "bandeja", "xyz"] } else { ["hotkey", "tray", "xyz"] };
        for (n, palavra) in palavras.into_iter().enumerate() {
            let mut state = settings::State::default();
            let _ = state.update(settings::Message::Search(palavra.into()), &mut config);
            let view = state.view(theme, dict, Pace::POSED, &config, facts);
            let (w, h, pixels) = headless::picture(view, units, scale, tk::BG);
            let file = dir.join(format!("busca-{n}-{}.png", lang.tag()));
            image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
        }
    }
    println!("capturas em {}", dir.display());
}
