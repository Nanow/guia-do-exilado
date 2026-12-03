//! Abre o processo dos overlays de verdade, com um HUD de exemplo, para conferir o caminho das janelas sem o jogo.
//!
//! ```bash
//! cargo run -p gde-ui --example overlays                       # o caminho do sistema (layer-shell, no Wayland que tem)
//! cargo run -p gde-ui --example overlays -- janela             # a janela comum (no Linux, pelo X11)
//! cargo run -p gde-ui --example overlays -- janela 2560x1440   # numa tela deste tamanho (o padrão é 1920x1080)
//! GDE_SEGUNDOS=30 cargo run -p gde-ui --example overlays -- janela  # fica 30 s à vista (o padrão é 10)
//! ```
//!
//! É o mesmo executável nos dois lados, como no app: o exemplo abre a si mesmo com `--overlays` e manda o retrato do
//! HUD pelo cano. O que o processo conta (abriu, primeiro desenho, cliques) sai no terminal e no `debug.log` de uma
//! pasta temporária, cujo caminho o exemplo mostra. Com a janela comum no Linux, `xwininfo -root -tree | grep guia`
//! mostra a janela e o lugar dela.

use std::time::Duration;

use gde_core::config::{Hud, Motion};
use gde_core::hud::HudSnapshot;
use gde_core::overlay::Screen;
use gde_core::UiLang;
use gde_platform::DebugLog;
use gde_ui::overlays::process::Process;
use gde_ui::overlays::{Engine, HudFrame, Overlays};

fn main() {
    if gde_ui::overlays::is_child() {
        std::process::exit(gde_ui::overlays::child());
    }
    let mut args = std::env::args().skip(1);
    let engine = Engine::from_arg(args.next().as_deref());
    let screen = args
        .next()
        .and_then(|size| {
            let (width, height) = size.split_once('x')?;
            Some(Screen::new(width.parse().ok()?, height.parse().ok()?))
        })
        .unwrap_or(Screen::new(1920, 1080));
    let seconds = std::env::var("GDE_SEGUNDOS").ok().and_then(|text| text.parse().ok()).unwrap_or(10);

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
    for _ in 0..seconds {
        process.hud(Some(frame.clone()));
        process.watch();
        std::thread::sleep(Duration::from_secs(1));
    }
    process.hud(None);
    std::thread::sleep(Duration::from_millis(500));
    process.close();
    if let Ok(text) = std::fs::read_to_string(dir.join("debug.log")) {
        println!("--- debug.log\n{text}");
    }
}
