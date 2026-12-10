//! O que atravessa entre o app e o processo dos overlays: uma linha de JSON por recado, na entrada e na
//! saída padrão do processo.
//!
//! Os dois lados são **o mesmo executável**, então não há versão para conferir. Linha que não se entende
//! é ignorada: alguma biblioteca pode escrever na saída padrão por conta própria.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::{Event, HudFrame, ItemFrame, MenuFrame};

/// Do app para o processo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Request {
    /// Mostre isto. `None` esconde.
    Hud(Option<Box<HudFrame>>),
    /// O popup de item. `None` esconde.
    Item(Option<Box<ItemFrame>>),
    /// O menu. `None` esconde, e o teclado volta para o jogo.
    Menu(Option<Box<MenuFrame>>),
    /// Uma tecla do menu à vista que chegou ao app como atalho (no Windows o menu não pega o teclado).
    MenuKey(super::menu::Key),
    /// A janela de preço. `None` esconde (e a prévia do anúncio junto).
    Price(Option<Box<super::price::PriceFrame>>),
    /// Os widgets de alarme e de nota. `None` esconde os dois.
    Widgets(Option<Box<super::widget::WidgetsFrame>>),
    /// Responda com o mesmo número. É como o app sabe que o processo não congelou com o teclado do jogador
    /// na mão.
    Ping(u64),
    /// Feche tudo e termine. O fim da entrada padrão quer dizer o mesmo: app morto não deixa HUD para trás.
    Quit,
}

/// Do processo para o app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Reply {
    Event(Event),
    /// A resposta de um [`Request::Ping`].
    Pong(u64),
    /// Uma linha para o `debug.log`. Quem escreve no arquivo é só o app, que é quem sabe onde ele fica.
    Log(String),
}

/// Um recado em uma linha, já com a quebra no fim. `None` para o que não vira JSON.
pub fn line(message: &impl Serialize) -> Option<String> {
    let mut text = serde_json::to_string(message).ok()?;
    text.push('\n');
    Some(text)
}

pub fn parse<T: DeserializeOwned>(line: &str) -> Option<T> {
    serde_json::from_str(line.trim()).ok()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::{Hud, Motion};
    use gde_core::hud::{HudAlarm, HudCommand, HudInput, VendorTip};
    use gde_core::level::{LevelCheck, LevelState};
    use gde_core::item::card::{ItemCommand, ItemLink};
    use gde_core::overlay::{Point, Rect, Screen};
    use gde_core::timer::TimerStatus;
    use gde_core::{GameData, GameView, UiLang};

    use super::super::{MacroFrame, RegexFrame, Spot};

    fn volta(request: &Request) -> Request {
        let text = line(request).unwrap();
        assert_eq!(text.matches('\n').count(), 1, "um recado, uma linha: {text}");
        parse(&text).expect("o outro lado entende")
    }

    /// Todo passo da campanha, nos dois idiomas, chega igual ao que saiu: se um campo novo do retrato não
    /// atravessar, é aqui que aparece.
    #[test]
    fn todo_passo_do_guia_chega_igual_do_outro_lado() {
        let data = GameData::load().unwrap();
        let screen = Screen { x: -1920, y: 0, width: 2560, height: 1440 };
        let mut passos = 0;
        for lang in UiLang::ALL {
            let cfg = gde_core::config::prepare(None, lang).config;
            let view = GameView { data: &data, lang, names: cfg.ui.game_names };
            let start = gde_core::state::PersistedState::default();
            let timer = gde_core::timer::Timer::from_state(&start);
            let env = gde_core::timer::TimerEnv::default();
            let mut guide = gde_core::guide_engine::GuideEngine::from_state(&start);
            loop {
                let pages = guide.pages(view, &cfg.guide);
                let snap = gde_core::hud::snapshot(HudInput {
                    view,
                    dict: gde_core::Dictionary::new(lang),
                    cfg: &cfg,
                    pages: &pages,
                    timer: &timer,
                    timer_env: &env,
                    level: LevelCheck { char_level: Some(12), area_level: Some(10) },
                    area_id: None,
                    alarms: vec![HudAlarm { label: "chá\ncom quebra".into(), ..Default::default() }],
                });
                let frame = HudFrame {
                    snap,
                    lang,
                    names: cfg.ui.game_names,
                    motion: Motion::Subtle,
                    monitor: "DP-1".into(),
                    screen,
                    scale: 1.25,
                    place: HudFrame::place_for(screen, &Hud::default()),
                };
                let request = Request::Hud(Some(Box::new(frame)));
                assert_eq!(volta(&request), request);
                passos += 1;
                if !guide.next(&pages, true, 0) {
                    break;
                }
            }
        }
        assert!(passos > 200, "o guia tem 105 passos em cada idioma; foram {passos}");
    }

    /// Os valores que o guia de exemplo não produz.
    #[test]
    fn todo_estado_do_hud_atravessa() {
        for status in [TimerStatus::Idle, TimerStatus::Running, TimerStatus::Paused, TimerStatus::Finished] {
            for state in
                [LevelState::None, LevelState::Ok, LevelState::Edge, LevelState::Warn, LevelState::Danger]
            {
                for motion in [Motion::Full, Motion::Subtle, Motion::Off] {
                    let mut frame = HudFrame {
                        snap: Default::default(),
                        lang: UiLang::En,
                        names: Default::default(),
                        motion,
                        monitor: String::new(),
                        screen: Screen::new(1920, 1080),
                        scale: 0.85,
                        place: Rect { x: -5, y: 7, width: 528, height: 360 },
                    };
                    frame.snap.timer.status = status;
                    frame.snap.level.state = state;
                    frame.snap.clicks_blocked = true;
                    frame.snap.vendor_tip = Some(VendorTip { count: 3, key: "F6".into() });
                    let request = Request::Hud(Some(Box::new(frame)));
                    assert_eq!(volta(&request), request);
                }
            }
        }
        assert_eq!(volta(&Request::Hud(None)), Request::Hud(None));
        assert_eq!(volta(&Request::Quit), Request::Quit);
        assert_eq!(volta(&Request::Ping(9)), Request::Ping(9));
        for key in [super::super::menu::Key::Digit(7), super::super::menu::Key::Up, super::super::menu::Key::Escape] {
            assert_eq!(volta(&Request::MenuKey(key)), Request::MenuKey(key));
        }
        assert_eq!(volta(&Request::Item(None)), Request::Item(None));
        assert_eq!(volta(&Request::Menu(None)), Request::Menu(None));
    }

    fn lugar() -> Spot {
        Spot {
            monitor: "DP-1".into(),
            screen: Screen { x: -1920, y: 0, width: 2560, height: 1440 },
            scale: 0.85,
            cursor: Point { x: -100, y: 700 },
        }
    }

    /// Os itens de verdade, dos dois tipos, abertos e fechados, chegam iguais ao que saíram.
    #[test]
    fn o_popup_de_item_chega_igual_do_outro_lado() {
        let data = GameData::load().unwrap();
        for lang in UiLang::ALL {
            let cfg = gde_core::config::prepare(None, lang).config;
            let view = GameView { data: &data, lang, names: cfg.ui.game_names };
            for raw in [
                include_str!("../../../gde-core/tests/itens/waystone-t15-barren-frontier.txt"),
                include_str!("../../../gde-core/tests/itens/waystone-t13-putrid-navigation.txt"),
                include_str!("../../../gde-core/tests/itens/armadura-rara-pain-guardian.txt"),
            ] {
                for expanded in [false, true] {
                    let item = gde_core::item::card::CopiedItem::read(raw, &data).unwrap();
                    let request = Request::Item(Some(Box::new(ItemFrame {
                        serial: 4,
                        card: item.card(&cfg, view, expanded),
                        lang,
                        names: cfg.ui.game_names,
                        motion: Motion::Off,
                        spot: lugar(),
                        clicks_blocked: expanded,
                        build: expanded.then(|| crate::overlays::BuildTiles { key: "F7".into() }),
                    })));
                    assert_eq!(volta(&request), request);
                }
            }
        }
    }

    /// Buscas com aspas, barras e quebra, que é o que uma regex é.
    #[test]
    fn o_menu_de_regex_chega_igual_do_outro_lado() {
        use gde_core::config::{Regex, SavedString};
        let busca = |fav| SavedString {
            id: "a".into(),
            name: "Botas \"rápidas\"".into(),
            variants: vec!["\"(1[5-9]|[2-9]\\d)% i.*mov\"".into(), "linha\nquebrada".into()],
            fav,
            ..SavedString::default()
        };
        let regex = Regex { saved: vec![busca(Some(true)), busca(None)], ..Regex::default() };
        let request = Request::Menu(Some(Box::new(MenuFrame::Regex(RegexFrame {
            serial: 9,
            items: gde_core::regex_tools::saved::menu_items(&regex),
            first: 1,
            key: "F6".into(),
            lang: UiLang::En,
            motion: Motion::Subtle,
            spot: lugar(),
        }))));
        assert_eq!(volta(&request), request);
    }

    #[test]
    fn o_menu_de_macros_chega_igual_do_outro_lado() {
        let mut rows = gde_core::macros::menu_rows(&Default::default());
        rows[0].label = "com \"aspas\",\nquebra e acentuação".into();
        for icon in gde_core::macros::MacroIcon::ALL {
            rows[1].icon = icon;
            let request = Request::Menu(Some(Box::new(MenuFrame::Macros(MacroFrame {
                serial: 1,
                rows: rows.clone(),
                key: "Ctrl+Alt+F3".into(),
                lang: UiLang::En,
                motion: Motion::Subtle,
                spot: lugar(),
            }))));
            assert_eq!(volta(&request), request);
        }
    }

    #[test]
    fn toda_resposta_atravessa() {
        let place = Rect { x: -100, y: 40, width: 704, height: 480 };
        for event in [
            Event::Command(HudCommand::Prev),
            Event::Command(HudCommand::Next),
            Event::Command(HudCommand::Pause),
            Event::Command(HudCommand::OpenRoute),
            Event::Command(HudCommand::Close),
            Event::Moved(place),
            Event::Item(ItemCommand::Open(ItemLink::Craft)),
            Event::Item(ItemCommand::Fold),
            Event::Item(ItemCommand::Rank("p-rarity".into())),
            Event::ItemPlaced(place),
            Event::Macro(8),
            Event::Regex { id: "seed-ms".into(), variant: 3 },
            Event::MenuClose,
            Event::Lost,
        ] {
            let reply = Reply::Event(event);
            assert_eq!(parse::<Reply>(&line(&reply).unwrap()), Some(reply));
        }
        assert_eq!(parse::<Reply>(&line(&Reply::Pong(3)).unwrap()), Some(Reply::Pong(3)));
        let log = Reply::Log("duas\nlinhas \"entre aspas\" e acentuação".into());
        assert_eq!(parse::<Reply>(&line(&log).unwrap()), Some(log));
    }

    /// Os widgets de alarme e de nota, com textos que não cabem numa linha de JSON sem escapar.
    #[test]
    fn os_widgets_atravessam_e_os_botoes_voltam() {
        use gde_core::tools::{Tools, WidgetCommand, WidgetKind};
        use super::super::widget::WidgetsFrame;
        let mut tools = Tools::default();
        tools.add_alarm(60_000.0, "chá \"quente\"\ncom quebra", 0.0, "a".into());
        tools.add_alarm(5_000.0, "", 0.0, "b".into());
        tools.tick(10_000.0);
        let mut n = 0;
        let mut ids = move || {
            n += 1;
            format!("id{n}")
        };
        let nota = tools.add_note("map", "Farm", "linha um\nlinha dois", &["um".to_owned(), "dois".to_owned()], 0.0, &mut ids);
        tools.toggle_pin(&nota);
        for (alarm_at, names) in [(Some(Point { x: -1920, y: 9 }), gde_core::config::GameNames::Pt), (None, Default::default())] {
            let frame = WidgetsFrame {
                snap: tools.widgets(1_000.0),
                alarm: true,
                note: alarm_at.is_some(),
                lang: UiLang::PtBr,
                names,
                motion: Motion::Off,
                monitor: "DP-1".into(),
                screen: Screen { x: -1920, y: 0, width: 2560, height: 1440 },
                scale: 0.85,
                alarm_at,
                note_at: None,
                // O card e o aviso da "Minha build" atravessam junto.
                build: alarm_at.is_some().then(|| gde_core::follow::card::BuildCard {
                    build: "Faísca".into(),
                    stage: "Ato 2".into(),
                    total: 3,
                    progress: Some(0.5),
                    ..Default::default()
                }),
                notice: alarm_at.is_some().then(|| gde_core::follow::card::BuildNotice {
                    serial: 4,
                    level: 15,
                    ..Default::default()
                }),
                build_at: alarm_at,
            };
            let request = Request::Widgets(Some(Box::new(frame)));
            assert_eq!(volta(&request), request);
        }
        assert_eq!(volta(&Request::Widgets(None)), Request::Widgets(None));
        for event in [
            Event::Widget(WidgetCommand::AlarmPause("a".into())),
            Event::Widget(WidgetCommand::AlarmSilence),
            Event::Widget(WidgetCommand::NoteTask { note: nota.clone(), task: "id2".into() }),
            Event::WidgetMoved(WidgetKind::Note, Point { x: -5, y: 300 }),
        ] {
            let reply = Reply::Event(event);
            assert_eq!(parse::<Reply>(&line(&reply).unwrap()), Some(reply));
        }
    }

    #[test]
    fn linha_que_nao_e_recado_e_ignorada() {
        for lixo in ["", "   ", "WARNING: radv is not conformant", "{}", "{\"Log\":1}", "null", "[1,2"] {
            assert_eq!(parse::<Reply>(lixo), None, "{lixo}");
            assert_eq!(parse::<Request>(lixo), None, "{lixo}");
        }
    }
}
