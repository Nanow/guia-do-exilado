//! Põe o ícone do Guia na bandeja **com o aviso de versão nova**, sem abrir o app e sem rede: o ponto no ícone, a dica
//! com a versão e o item "Atualizar para a X" no alto do menu. É a conferência do que só se vê no sistema de verdade,
//! no Linux e no Windows, sem esperar uma versão sair.
//!
//! Nos primeiros 5 s o ícone é o normal; depois ganha o aviso. Cada clique sai escrito aqui; "Sair" encerra.
//!
//! ```bash
//! cargo run -p gde-ui --example bandeja                 # 60 s, em português
//! cargo run -p gde-ui --example bandeja -- 120 en       # 120 s, em inglês
//! ```

use std::time::{Duration, Instant};

use gde_core::UiLang;
#[cfg(target_os = "linux")]
use gde_platform::linux::tray::Tray;
use gde_platform::platform::{TrayIcon, TrayRequest, TrayUpdate};
#[cfg(windows)]
use gde_platform::windows::tray::Tray;
use gde_ui::theme as tk;

/// A versão de mentira do aviso.
const VERSION: &str = "9.9.9";
/// Quanto tempo o ícone fica como o de sempre, antes do aviso.
const PLAIN: Duration = Duration::from_secs(5);

fn main() {
    let mut args = std::env::args().skip(1);
    let seconds: u64 = args.next().and_then(|text| text.parse().ok()).unwrap_or(60);
    let lang = match args.next().as_deref() {
        Some("en") => UiLang::En,
        _ => UiLang::PtBr,
    };
    let (tray, requests) = match Tray::start(lang) {
        Ok(started) => started,
        Err(err) => {
            eprintln!("sem ícone na bandeja: {err}");
            return;
        }
    };
    println!("ícone na bandeja por {seconds} s; o aviso da versão {VERSION} entra em {} s", PLAIN.as_secs());
    let started = Instant::now();
    let mut told = false;
    while started.elapsed() < Duration::from_secs(seconds) {
        if !told && started.elapsed() >= PLAIN {
            // A cor do ponto é a do tema, como no app: a camada de sistema não tem cores.
            let [red, green, blue, _] = tk::EMBER.into_rgba8();
            // Pelo contrato, como o app chama: a bandeja do Linux tem também um `set_update` próprio, e com o método
            // direto a importação do contrato sobraria lá (o clippy do Linux recusa).
            TrayIcon::set_update(&tray, Some(TrayUpdate { version: VERSION.into(), dot: [red, green, blue] }));
            println!("aviso ligado: ponto no ícone, dica com a versão e o item no alto do menu");
            told = true;
        }
        match requests.recv_timeout(Duration::from_millis(200)) {
            Ok(TrayRequest::Quit) => {
                println!("clique: Sair");
                break;
            }
            Ok(TrayRequest::Update) => println!("clique: Atualizar (no app, abre o Guia com a faixa de aviso)"),
            Ok(TrayRequest::Show) => println!("clique: Abrir o Guia"),
            Ok(TrayRequest::Toggle) => println!("clique: no ícone (mostra ou esconde a janela)"),
            Err(_) => {}
        }
    }
}
