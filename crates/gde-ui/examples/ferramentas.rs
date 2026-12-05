//! Desenha a aba Ferramentas (Macros, Alarmes, Notas, Trocas, Profit e PoB2 upgrades) e os dois widgets por cima do
//! jogo (alarme e nota) em PNG, **sem abrir janela**, nos dois idiomas, com alarmes, notas e trocas de exemplo. O PoB2
//! upgrades mostra o Path of Building 2 desta máquina, se houver (só lê a pasta do programa e as builds), e de novo com
//! um caminho pela metade no campo da pasta (`pob-pasta-*.png`).
//!
//! ```bash
//! cargo run -p gde-ui --example ferramentas -- /tmp/ferramentas
//! ```

use std::path::PathBuf;
use std::time::Instant;

use iced::{Element, Size};

use gde_core::config::{AppConfig, GameNames};
use gde_core::overlay::Screen;
use gde_core::tools::{Trade, TradeKind, WidgetKind};
use gde_core::{Dictionary, GameData, GameView, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::widget::WidgetsFrame;
use gde_ui::overlays::{headless, widget_alarm, widget_note};
use gde_ui::screens::tools;
use gde_ui::theme::{self as tk, Theme};
use gde_ui::tools_desk::Desk;

const T0: f64 = 1_764_547_200_000.0;

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("ferramentas"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let desk_dir = std::env::temp_dir().join(format!("gde-exemplo-ferramentas-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&desk_dir);
    let data = GameData::load().expect("os dados embutidos");

    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let _ = std::fs::remove_dir_all(&desk_dir);
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        let mut desk = Desk::open(&desk_dir);
        let view = GameView { data: &data, lang, names };
        let mut state = tools::State::default();
        let send = |state: &mut tools::State, message: tools::Message, config: &mut AppConfig, desk: &mut Desk| {
            let ctx = tools::Ctx { config, desk, view, now: T0, instant: Instant::now() };
            let _ = state.update(message, ctx);
        };

        // Dados de exemplo: três alarmes (um tocando, um pausado), duas notas (uma fixada) e um diário.
        let id = desk.id(T0);
        desk.change(|t| t.add_alarm(25.0 * 60_000.0, "Pizza", T0 - 600_000.0, id));
        let id = desk.id(T0);
        desk.change(|t| t.add_alarm(5.0 * 60_000.0, "", T0 - 400_000.0, id));
        let id = desk.id(T0);
        desk.change(|t| t.add_alarm(60.0 * 60_000.0, "Sessão de farm", T0 - 120_000.0, id));
        let paused = desk.tools.alarms[2].id.clone();
        desk.change(|t| {
            t.pause_alarm(&paused, T0);
            t.tick(T0);
            t.sw_toggle(T0 - 754_000.0);
        });
        send(&mut state, tools::Message::Notes(tools::notes::Message::Create(0)), &mut config, &mut desk);
        send(&mut state, tools::Message::Notes(tools::notes::Message::Create(2)), &mut config, &mut desk);
        let note = desk.tools.notes[1].clone();
        desk.change(|t| {
            t.toggle_pin(&note.id);
            t.toggle_task(&note.id, &note.tasks[0].id, T0);
        });
        send(&mut state, tools::Message::Notes(tools::notes::Message::Select(note.id.clone())), &mut config, &mut desk);
        desk.change_trades(|trades| {
            for (kind, what, qty, currency) in [
                (TradeKind::Sell, "Mageblood", 120.0, "Divine"),
                (TradeKind::Buy, "Headhunter", 85.5, "Divine"),
                (TradeKind::Buy, "", 300.0, "Exalted"),
            ] {
                trades.push(Trade { id: what.into(), at: T0, kind, what: what.into(), qty, currency: currency.into() });
            }
        });
        for (field, value) in [
            (tools::trades::Ratio::Give, "1"),
            (tools::trades::Ratio::Get, "3.4"),
            (tools::trades::Ratio::MarketGive, "1"),
            (tools::trades::Ratio::MarketGet, "3"),
        ] {
            send(&mut state, tools::Message::Trades(tools::trades::Message::Ratio(field, value.into())), &mut config, &mut desk);
        }

        for tab in tools::Tab::ALL {
            send(&mut state, tools::Message::Open(tab), &mut config, &mut desk);
            // A janela padrão, na escala de fábrica, sem o cabeçalho e a barra de estado.
            let scale = config.app_scale() as f32;
            let units = Size::new(1320.0 / scale, 1400.0 / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = tools::Scene {
                theme,
                dict: Dictionary::new(lang).with_game(names),
                pace: Pace::POSED,
                config: &config,
                view,
                desk: &desk,
                now: T0,
            };
            save(&dir, &format!("{}-{}", tab.label_key().replace("tools.tab.", ""), lang.tag()), state.view(scene), units, scale);
            if tab == tools::Tab::Pob {
                // O campo da pasta com um caminho pela metade: o aviso de por que não gravou.
                for message in [tools::pob::Message::Folder("Path of Building".into()), tools::pob::Message::SaveFolder] {
                    send(&mut state, tools::Message::Pob(message), &mut config, &mut desk);
                }
                let dict = Dictionary::new(lang).with_game(names);
                let scene = tools::Scene { theme, dict, pace: Pace::POSED, config: &config, view, desk: &desk, now: T0 };
                save(&dir, &format!("pob-pasta-{}", lang.tag()), state.view(scene), units, scale);
            }
        }

        // Os widgets, como o processo dos overlays os desenha, num 1440p.
        let screen = Screen::new(2560, 1440);
        let frame: WidgetsFrame = desk.frame(&config, "DP-1", screen, true, T0).expect("há o que mostrar");
        for kind in [WidgetKind::Alarm, WidgetKind::Note] {
            let zoom = frame.zoom(kind) as f32;
            let width = WidgetsFrame::overlay(kind).width(screen, frame.scale) as f32 / zoom;
            let theme = Theme::for_width(width).at(zoom);
            let dict = frame.dict();
            let draw = |theme| -> Element<'_, gde_ui::overlays::widget::Message> {
                match kind {
                    WidgetKind::Alarm => widget_alarm::view(theme, dict, Pace::STILL, &frame),
                    WidgetKind::Note => widget_note::view(theme, dict, &frame),
                }
            };
            let height = headless::measured(draw(theme), width).pixels(f64::from(zoom)) as f32 / zoom;
            save(&dir, &format!("widget-{}-{}", kind.key(), lang.tag()), draw(theme), Size::new(width, height), zoom);
        }
    }
    let _ = std::fs::remove_dir_all(&desk_dir);
    println!("capturas em {}", dir.display());
}

fn save<M: 'static>(dir: &std::path::Path, name: &str, content: Element<'_, M>, units: Size, scale: f32) {
    let (w, h, pixels) = headless::picture(content, units, scale, tk::BG);
    let file = dir.join(format!("{name}.png"));
    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
    println!("{name}: {w}x{h}");
}
