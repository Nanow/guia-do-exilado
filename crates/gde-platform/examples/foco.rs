//! Mostra quem está em primeiro plano e qual regra reconheceria o jogo.
//!
//! É a conferência da outra metade da camada Linux: abra o PoE 2 com isto rodando e veja a estratégia
//! (`via`) que valeu, igual ao que vai para o `debug.log`.
//!
//! **Não lê teclado nem envia tecla nenhuma** — só olha propriedade de janela.
//!
//! Rodar:  cargo run -p gde-platform --example foco           (uma leitura)
//!         cargo run -p gde-platform --example foco -- 60      (acompanha por 60 s)

#[cfg(target_os = "linux")]
use std::time::{Duration, Instant};

#[cfg(target_os = "linux")]
use gde_platform::linux::LinuxPlatform;
#[cfg(target_os = "linux")]
use gde_platform::platform::{HotkeyMode, Platform};
#[cfg(target_os = "linux")]
use gde_platform::DebugLog;

/// Fora do Linux ainda não há camada de sistema: o exemplo só avisa e sai. Assim o workspace inteiro
/// compila para Windows (`cargo check --target x86_64-pc-windows-gnu --all-targets`).
#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("este exemplo usa a camada do Linux e ainda não tem versão para este sistema");
}

#[cfg(target_os = "linux")]
fn main() {
    let segundos: u64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(0);
    let log = DebugLog::new(std::env::temp_dir().join("gde-exemplo-foco"));
    // Modo do compositor: este exemplo não abre `/dev/input`.
    let (mut plataforma, _atalhos) = LinuxPlatform::start(log, HotkeyMode::Compositor);

    mostrar(&mut plataforma);
    if segundos == 0 {
        println!("\n(para acompanhar: passe os segundos, ex. `-- 60`, e abra o jogo)");
        return;
    }

    println!("\nacompanhando por {segundos}s — abra o PoE 2 e troque de janela.\n");
    let fim = Instant::now() + Duration::from_secs(segundos);
    let mut anterior = String::new();
    while Instant::now() < fim {
        let foco = plataforma.foreground();
        let agora = format!("{}|{}|{}", foco.poe_focused, foco.via.log_label(), foco.class);
        if agora != anterior {
            anterior = agora;
            mostrar(&mut plataforma);
            println!();
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    println!("fim.");
}

#[cfg(target_os = "linux")]
fn mostrar(plataforma: &mut LinuxPlatform) {
    let foco = plataforma.foreground();
    println!("detecção de foco: {}", if foco.available { "no ar" } else { "indisponível" });
    println!("fonte           : {}", foco.source.log_label());
    println!("jogo em foco?   : {}", foco.poe_focused);
    println!("via             : {}", if foco.via.log_label().is_empty() { "(nenhuma)" } else { foco.via.log_label() });
    println!("classe          : {}", foco.class);
    println!("título          : {}", foco.title);
    match plataforma.game_place() {
        Some(lugar) => println!("monitor         : {lugar:?}"),
        None => println!("monitor         : (não sei dizer)"),
    }
    println!("layer-shell     : {}", gde_platform::linux::layer::available());
    println!(
        "janela do jogo aberta? {}",
        match plataforma.game_window_exists() {
            Some(true) => "sim",
            Some(false) => "não",
            None => "não sei dizer",
        }
    );
    println!("inatividade     : {:?}", plataforma.idle_seconds());
}
