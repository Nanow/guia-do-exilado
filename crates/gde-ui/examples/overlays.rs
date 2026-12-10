//! Abre o processo dos overlays de verdade, com um HUD de exemplo, para conferir o caminho das janelas sem o jogo.
//!
//! ```bash
//! cargo run -p gde-ui --example overlays                       # o caminho do sistema (layer-shell, no Wayland que tem)
//! cargo run -p gde-ui --example overlays -- janela             # a janela comum (no Linux, pelo X11)
//! cargo run -p gde-ui --example overlays -- janela 2560x1440   # numa tela deste tamanho (o padrão é 1920x1080)
//! cargo run -p gde-ui --example overlays -- janela 1920x1080@-1920,148  # numa tela que começa neste ponto (outro monitor)
//! GDE_SEGUNDOS=30 cargo run -p gde-ui --example overlays -- janela  # fica 30 s à vista (o padrão é 10)
//! GDE_MENU=1 cargo run -p gde-ui --example overlays -- janela       # com o menu de macros no meio da tela
//! GDE_CARD=1 cargo run -p gde-ui --example overlays -- janela       # com o card da "Minha build", para arrastar
//! GDE_ALARME=20 cargo run -p gde-ui --example overlays -- janela    # com o widget de alarme, que toca em 20 s
//! ```
//!
//! O card (`GDE_CARD`) usa a build de exemplo das capturas, na etapa do nível 20, e nasce à esquerda da tela; o processo
//! conta no terminal onde ele foi solto (`WidgetMoved`). O alarme (`GDE_ALARME`, os segundos até tocar; sem número, 10
//! minutos) nasce no canto de fábrica, conta o tempo a cada segundo, como no app, e toca sem som.
//!
//! O ponto e o tamanho são os do monitor em pixels de verdade, como o Windows os dá a um programa que enxerga a escala
//! de cada monitor (no PowerShell, `[System.Windows.Forms.Screen]::AllScreens` dá outros números acima de 100%).
//!
//! É o mesmo executável nos dois lados, como no app: o exemplo abre a si mesmo com `--overlays` e manda o retrato do
//! HUD pelo cano. O que o processo conta (abriu, primeiro desenho, cliques) sai no terminal e no `debug.log` de uma
//! pasta temporária, cujo caminho o exemplo mostra. Com a janela comum no Linux, `xwininfo -root -tree | grep guia`
//! mostra a janela e o lugar dela.

use std::time::Duration;

use gde_core::config::{Hud, Motion};
use gde_core::hud::HudSnapshot;
use gde_core::overlay::{Point, Screen};
use gde_core::UiLang;
use gde_platform::DebugLog;
use gde_ui::overlays::process::Process;
use gde_ui::overlays::{Engine, HudFrame, MacroFrame, MenuFrame, Overlays, Spot};
use gde_ui::tools_desk::{BuildParts, Desk};

/// A build de exemplo das capturas da "Minha build" (a mesma dos exemplos `guias` e `ferramentas`).
const SAMPLE: &str = include_str!("dados/build-exemplo.xml");

fn main() {
    if gde_ui::overlays::is_child() {
        std::process::exit(gde_ui::overlays::child());
    }
    let mut args = std::env::args().skip(1);
    let engine = Engine::from_arg(args.next().as_deref());
    let screen = args.next().and_then(|text| screen_of(&text)).unwrap_or(Screen::new(1920, 1080));
    let seconds: u32 = std::env::var("GDE_SEGUNDOS").ok().and_then(|text| text.parse().ok()).unwrap_or(10);

    let dir = std::env::temp_dir().join(format!("gde-exemplo-overlays-{}", std::process::id()));
    let log = DebugLog::new(&dir);
    println!("caminho: {}; tela {}x{}; registro em {}", engine.name(), screen.width, screen.height, dir.display());

    let mut process = Process::new(log, engine, |event| println!("o overlay contou: {event:?}"));
    let frame = HudFrame {
        snap: HudSnapshot::default(),
        lang: UiLang::PtBr,
        names: Default::default(),
        motion: Motion::Full,
        monitor: String::new(),
        screen,
        scale: 1.0,
        place: HudFrame::place_for(screen, &Hud::default()),
    };
    let menu = std::env::var_os("GDE_MENU").is_some().then(|| {
        let cursor = Point { x: screen.x + screen.width / 2, y: screen.y + screen.height / 2 };
        MenuFrame::Macros(MacroFrame {
            serial: 1,
            rows: gde_core::macros::menu_rows(&Default::default()),
            key: "F3".into(),
            lang: UiLang::PtBr,
            motion: Motion::Full,
            spot: Spot { monitor: String::new(), screen, scale: 1.0, cursor },
        })
    });
    let config = gde_core::config::prepare(None, UiLang::PtBr).config;
    let parts = if std::env::var_os("GDE_CARD").is_some() { card_parts(&dir) } else { BuildParts::default() };
    let mut desk = Desk::open(dir.join("ferramentas"));
    if let Some(text) = std::env::var_os("GDE_ALARME") {
        let ring_in = text.to_str().and_then(|text| text.parse::<f64>().ok()).unwrap_or(600.0);
        desk.tools.sound = false;
        let id = desk.id(0.0);
        desk.change(|tools| tools.add_alarm(ring_in * 1000.0, "Teste de arrasto", 0.0, id));
    }
    let widgets = parts.card.is_some() || !desk.tools.alarms.is_empty();
    for segundo in 0..seconds {
        process.hud(Some(frame.clone()));
        if segundo == 0 && menu.is_some() {
            process.menu(menu.clone());
        }
        if widgets {
            // O relógio do alarme anda um segundo por volta, e o retrato vai de novo, como o app faz com o tempo correndo.
            let now = f64::from(segundo) * 1000.0;
            desk.tick(now);
            process.widgets(desk.frame(&config, "", screen, true, now, parts.clone()));
        }
        process.watch();
        std::thread::sleep(Duration::from_secs(1));
    }
    if menu.is_some() {
        process.menu(None);
    }
    if widgets {
        process.widgets(None);
    }
    process.hud(None);
    std::thread::sleep(Duration::from_millis(500));
    process.close();
    if let Ok(text) = std::fs::read_to_string(dir.join("debug.log")) {
        println!("--- debug.log\n{text}");
    }
}

/// O card da "Minha build" para o retrato dos widgets: a build de exemplo das capturas (a do exemplo `ferramentas`), na
/// etapa do nível 20.
fn card_parts(dir: &std::path::Path) -> BuildParts {
    let data = gde_core::GameData::load().expect("os dados embutidos");
    let mut config = gde_core::config::prepare(None, UiLang::PtBr).config;
    let mut builds = gde_ui::follow_desk::FollowDesk::open(&dir.join("minha-build"), &data);
    let source = gde_core::follow::Source { kind: gde_core::follow::SourceKind::Pobbin, url: String::new() };
    config.follow.active_id = builds.import(SAMPLE, source, None, 0.0).expect("a build de exemplo entra");
    builds.toggle(&config);
    let card = builds.card(&config, Some(20), &data);
    assert!(card.is_some(), "o card está à vista");
    BuildParts { card, notice: None }
}

/// `1920x1080` (a tela começa no canto da área de trabalho) ou `1920x1080@-1920,148` (começa nesse ponto).
fn screen_of(text: &str) -> Option<Screen> {
    let (size, origin) = text.split_once('@').map_or((text, None), |(size, origin)| (size, Some(origin)));
    let (width, height) = size.split_once('x')?;
    let (x, y) = match origin {
        Some(origin) => {
            let (x, y) = origin.split_once(',')?;
            (x.parse().ok()?, y.parse().ok()?)
        }
        None => (0, 0),
    };
    Some(Screen { x, y, width: width.parse().ok()?, height: height.parse().ok()? })
}
