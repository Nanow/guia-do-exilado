//! Conferência dos atalhos globais com o jogo rodando — a ferramenta do aceite da camada Linux.
//!
//! Lê os atalhos **da sua config de verdade** (`~/.config/guia-do-exilado/config.json`), registra
//! os que dão, e mostra o que chega enquanto você joga. Com `--enviar`, a omnikey faz o que fará no
//! app: um `Ctrl+Alt+C` e a leitura do texto do item.
//!
//! Privacidade: só as combinações configuradas são comparadas, só com o PoE 2 em foco, e **nenhuma
//! tecla é gravada em arquivo** — nem aqui, nem no `debug.log`. O que aparece na tela é o nome do
//! ajuste (`omnikey`, `hideout`), não o que você digitou.
//!
//! Rodar:  cargo run -p gde-platform --example atalhos -- 120
//!         cargo run -p gde-platform --example atalhos -- 120 --enviar

#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use gde_core::config;
#[cfg(target_os = "linux")]
use gde_platform::linux::LinuxPlatform;
#[cfg(target_os = "linux")]
use gde_platform::platform::{bindings_from_config, HotkeyMode, Platform};
#[cfg(target_os = "linux")]
use gde_platform::{DebugLog, JsonStore};

/// Fora do Linux ainda não há camada de sistema: o exemplo só avisa e sai. Assim o workspace inteiro
/// compila para Windows (`cargo check --target x86_64-pc-windows-gnu --all-targets`).
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("este exemplo usa a camada do Linux e ainda não tem versão para este sistema");
}

#[cfg(target_os = "linux")]
fn main() {
    let segundos: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(60);
    let enviar = std::env::args().any(|a| a == "--enviar");

    let dir = gde_platform::data_dir();
    let log = DebugLog::new(&dir);
    let guardado = JsonStore::new(&dir, "config").read();
    let preparada = config::prepare(guardado.as_ref(), gde_platform::system::system_lang());
    let cfg = preparada.config;

    let (mut plataforma, atalhos) = LinuxPlatform::start(log, HotkeyMode::Evdev);
    if let Some(titulo) = &cfg.window.game_title {
        plataforma.set_extra_title(titulo);
    }

    let bindings = bindings_from_config(&cfg);
    let report = plataforma.set_hotkeys(&bindings);
    println!("atalhos no ar  : {:?}", report.accepted);
    for recusado in &report.rejected {
        println!("recusado       : {} = {} ({:?})", recusado.id, recusado.accel, recusado.reason);
    }
    if report.accepted.is_empty() {
        println!("\nnenhum atalho entrou. Você está no grupo 'input'? (`id -nG`)");
        return;
    }

    println!("\nabra o PoE 2 e aperte os atalhos. {segundos}s.");
    if enviar {
        println!("--enviar ligado: a omnikey vai mandar Ctrl+Alt+C e ler o texto do item.\n");
    } else {
        println!("(sem --enviar: nada é enviado ao jogo, só se mostra o que chegou)\n");
    }

    let fim = Instant::now() + Duration::from_secs(segundos);
    let mut em_foco = false;
    while Instant::now() < fim {
        // A cada volta o foco é relido: é ele que abre ou fecha o filtro dos atalhos.
        let foco = plataforma.foreground();
        if foco.poe_focused != em_foco {
            em_foco = foco.poe_focused;
            println!(
                ">>> {} (via {})",
                if em_foco { "JOGO em foco" } else { "jogo fora de foco" },
                if foco.via.log_label().is_empty() { "nenhuma" } else { foco.via.log_label() }
            );
        }

        while let Ok(disparo) = atalhos.try_recv() {
            println!("atalho: {} ({:?})", disparo.id, disparo.phase);
            if enviar && disparo.id == "omnikey" {
                let antes = plataforma.clipboard_text().unwrap_or_default().len();
                plataforma.copy_item();
                std::thread::sleep(Duration::from_millis(1500));
                let depois = plataforma.clipboard_text().unwrap_or_default();
                println!(
                    "   área de transferência: {antes} → {} caractere(s){}",
                    depois.len(),
                    match depois.lines().next() {
                        Some(primeira) if depois.len() != antes => format!(" — {primeira}"),
                        _ => String::new(),
                    }
                );
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("\nfim.");
}
