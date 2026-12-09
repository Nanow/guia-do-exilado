//! Mostra o que o `Client.txt` desta máquina conta ao núcleo do app.
//!
//! Serve para conferir a camada do sistema (Linux ou Windows) com o jogo de verdade: o observador acha o arquivo, lê o fim dele
//! e repassa os eventos para o `gde-core` — exatamente o que a aba Campanha consome.
//!
//! Rodar:  cargo run -p gde-platform --example log            (só o estado de agora)
//!         cargo run -p gde-platform --example log -- 120      (e acompanha por 120 s, jogando)

use std::time::{Duration, Instant};

use gde_core::config::{self, GameNames};
use gde_core::guide_engine::GuideEngine;
use gde_core::maps::MapTracker;
use gde_core::timer::{NewRun, Timer};
use gde_core::{GameData, UiLang};
use gde_platform::{LogState, LogWatcher, Signal};

fn main() {
    let segundos: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);

    println!("procurando o Client.txt...");
    let candidatos = gde_platform::poe_paths::find_client_logs();
    for achado in &candidatos {
        println!(
            "  {} ({:.1} MiB)",
            achado.file.display(),
            achado.size as f64 / (1024.0 * 1024.0)
        );
    }
    let Some(melhor) = candidatos.first() else {
        println!("nenhum Client.txt encontrado. O jogo está instalado nesta máquina?");
        return;
    };

    let data = GameData::load().expect("dados embutidos");
    let cfg = config::AppConfig::default();
    let mut guide = GuideEngine::default();
    let mut maps = MapTracker::from_runs(Vec::new());
    let mut timer = Timer::default();
    let mut estado = LogState::new();
    let mut watcher = LogWatcher::new();

    let inicio = Instant::now();
    let aplicar = |sinal: &Signal, estado: &LogState, guide: &mut GuideEngine, maps: &mut MapTracker, timer: &mut Timer| {
        let agora = inicio.elapsed().as_millis() as i64;
        match sinal {
            Signal::Area { area_id, area_level, seed, initial } => {
                let view = data.view(UiLang::PtBr, GameNames::En);
                guide.on_area(area_id, *initial, view, &cfg.guide, agora);
                maps.on_area(area_id, *area_level, seed.as_deref(), agora, &data.atlas_maps);
                if !*initial {
                    let novo = NewRun {
                        id: format!("exemplo-{agora}"),
                        started_at: gde_platform::log::iso_now(),
                        now_ms: agora,
                        character: estado.character.clone(),
                    };
                    let evento = timer.on_area(area_id, &cfg.timer, &data, novo);
                    println!("   cronômetro: {evento:?}");
                }
            }
            Signal::Login => guide.on_login(),
            Signal::Death => guide.on_death(agora),
            Signal::LevelUp { level, .. } => println!("   subiu para o nível {level}"),
            Signal::StatusChanged => println!("   leitura: {:?} ({:?})", estado.status, estado.file),
        }
    };

    println!("\nlendo o fim do arquivo (o que o app faz ao abrir)...");
    for evento in watcher.start(Some(melhor.file.clone())) {
        if let Some(sinal) = estado.handle(&evento, &cfg.log.character) {
            aplicar(&sinal, &estado, &mut guide, &mut maps, &mut timer);
        }
    }

    let view = data.view(UiLang::PtBr, GameNames::En);
    println!("\n--- o que o núcleo sabe agora ---");
    println!("personagem : {} ({}), nível {:?}", estado.character, estado.class_name, estado.level);
    println!("tela de login? {}", estado.on_login_screen);
    if let Some(id) = &estado.area_id {
        println!("área       : {id} — {} (nível {:?})", view.area_name(id), estado.area_level);
    }
    let pages = guide.pages(view, &cfg.guide);
    match pages.current() {
        Some(passo) => println!("guia       : ato {}, passo {} — {}", passo.act, passo.step.id, passo.step.title),
        None => println!("guia       : nenhum passo casou com a área atual"),
    }
    println!("mapa atual : {:?}", maps.current.as_ref().map(|m| &m.id));
    println!("passadas   : {}", maps.runs.len());

    if segundos == 0 {
        println!("\n(para acompanhar ao vivo: passe os segundos, ex. `-- 120`)");
        return;
    }

    println!("\nacompanhando por {segundos}s — jogue, troque de área, e veja o que chega.\n");
    let fim = Instant::now() + Duration::from_secs(segundos);
    while Instant::now() < fim {
        for evento in watcher.poll() {
            println!("{:?}", evento.kind);
            if let Some(sinal) = estado.handle(&evento, &cfg.log.character) {
                aplicar(&sinal, &estado, &mut guide, &mut maps, &mut timer);
            }
        }
        std::thread::sleep(gde_platform::log_watcher::POLL_INTERVAL);
    }
    println!("\nfim.");
}
