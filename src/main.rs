//! Abertura do Guia do Exilado.
//!
//! Sem argumento, abre o app. Com `--acao <id>`, só entrega a ação ao Guia que já está rodando e
//! sai: é o **modo em que os atalhos são do compositor** (Fase 3), em que o jogador registra a
//! tecla no COSMIC e o app não lê o teclado. `<id>` é o nome do ajuste em `config.hotkeys`
//! (`omnikey`, `hideout`, `macroMenu`, `regexMenu`, `priceCheck`, `priceLocked`, `pobCompare`, `prev`, `next`,
//! `pause`, `toggleHud`).
//!
//! Com `--overlays` (interno: quem passa é o próprio app) este processo só desenha o HUD por cima do
//! jogo. É separado para uma queda do driver de vídeo lá não derrubar o Guia.
//!
//! Com `--pob` (interno também) este processo é o motor do Path of Building 2 (`gde-pob`): roda o PoB2 instalado e conversa
//! com o app pelo stdin e pelo stdout, sem janela e sem placa de vídeo. É separado porque o PoB2 ocupa uns 350 MB, que
//! voltam ao sistema quando ele fecha, e uma queda do LuaJIT não derruba o Guia.
//!
//! No Windows, o `.exe` de release é um programa de janela, e não de console: sem isso, abrir o Guia (ou o atalho que
//! chama `--acao`) abriria junto uma janela preta de terminal. O de depuração (`cargo run`) continua com o console,
//! onde aparecem os erros. O que o app tem a dizer vai para o `debug.log` nos dois.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> iced::Result {
    if let Some(id) = acao_pedida() {
        let dir = gde_platform::data_dir();
        let log = gde_platform::DebugLog::new(&dir);
        match gde_platform::instance::notify_action(&dir, &id) {
            Ok(true) => log.line(&format!("ação entregue pelo compositor: {id}")),
            Ok(false) => log.line(&format!("ação '{id}' sem app aberto para receber")),
            Err(err) => log.line(&format!("ação '{id}' não foi entregue: {err}")),
        }
        return Ok(());
    }
    // O motor do PoB2 não desenha nada: sai antes do preparo da placa de vídeo, que pode recomeçar o processo.
    if gde_pob::server::is_child() {
        std::process::exit(gde_pob::server::run_stdio());
    }
    // Daqui em diante há placa de vídeo. Antes de qualquer thread: pode recomeçar o processo.
    gde_platform::prepare_process();
    if gde_ui::overlays::is_child() {
        std::process::exit(gde_ui::overlays::child());
    }
    gde_ui::run()
}

/// Lê `--acao <id>` (ou `--acao=<id>`) da linha de comando.
fn acao_pedida() -> Option<String> {
    let mut argumentos = std::env::args().skip(1);
    while let Some(argumento) = argumentos.next() {
        if let Some(id) = argumento.strip_prefix("--acao=") {
            return Some(id.to_string());
        }
        if argumento == "--acao" {
            return argumentos.next();
        }
    }
    None
}
