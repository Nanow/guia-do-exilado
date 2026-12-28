//! A camada de sistema desta máquina, do lado da interface: o único arquivo do `gde-ui` fora dos overlays que sabe em qual
//! sistema está rodando.
//!
//! O app ([`crate::app`]) recebe daqui tudo **pelo contrato** — [`TrayIcon`], [`Platform`], [`Overlays`] — e os pedidos
//! de fora da janela (bandeja, atalhos, segunda abertura) como [`Outside`], por um canal só. O que é de um sistema só
//! também mora aqui, atrás de uma função que nos outros não faz nada: o que fazer antes de sair, a linha do ambiente no
//! `debug.log`, os ajustes da janela que só um sistema tem.
//!
//! O Windows entrou pelas funções deste arquivo, sem mudar o `app/`.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};

use iced::{window, Task};

use gde_core::config::AppConfig;
use gde_platform::{instance, DebugLog, Platform, TrayIcon};

use crate::app::Outside;
use crate::overlays::Overlays;

// ───────────────── a camada de sistema ─────────────────

/// O que a camada de sistema desta máquina entrega ao app, sempre **pelo contrato**.
///
/// Qualquer um dos três pode vir `None`: sem bandeja a janela abre à vista, sem plataforma o app
/// roda sem saber do jogo, sem overlays roda sem HUD.
pub(crate) struct System {
    pub tray: Option<Box<dyn TrayIcon>>,
    pub platform: Option<Box<dyn Platform>>,
    /// Sem quem mostre overlays o app roda igual, só sem HUD.
    pub overlays: Option<Box<dyn Overlays>>,
}

/// Sobe o ícone da bandeja e a camada de sistema desta máquina.
///
#[cfg(target_os = "linux")]
pub(crate) fn start_system(log: &DebugLog, config: &AppConfig, outside: &Sender<Outside>) -> System {
    let tray = tray_up(gde_platform::linux::tray::Tray::start(config.ui.lang), log, outside);

    // O modo dos atalhos é escolha do jogador (Configurações → Atalhos). De fábrica eles ficam **com o
    // compositor** e o app não lê o teclado; ler o `/dev/input` (evdev) só com a escolha feita. O teclado virtual
    // (uinput) nasce aqui, porque o compositor leva um instante para enxergar um teclado novo.
    let modo = gde_platform::hotkey_setup::chosen_mode(config).unwrap_or_default();
    let (mut plataforma, atalhos) = gde_platform::linux::LinuxPlatform::start(log.clone(), modo);
    if let Some(titulo) = config.window.game_title.as_deref() {
        plataforma.set_extra_title(titulo);
    }
    if modo == gde_platform::HotkeyMode::Evdev {
        log.line("atalhos: o jogador escolheu o modo que lê o teclado (evdev)");
        bridge_hotkeys(atalhos, outside.clone(), log.clone());
    } else {
        // Nenhum atalho chega por este canal neste modo: o que chega vem pelo socket da instância única
        // (`--acao <id>`).
        drop(atalhos);
    }

    System { tray, platform: Some(Box::new(plataforma)), overlays: start_overlays(log, outside) }
}

/// No Windows: o ícone pelo `tray-icon`, os atalhos pelo `RegisterHotKey` (o Guia não lê o teclado, e só registra com o
/// jogo em foco) e os overlays em janela comum, que não roubam o foco do jogo.
#[cfg(windows)]
pub(crate) fn start_system(log: &DebugLog, config: &AppConfig, outside: &Sender<Outside>) -> System {
    let tray = tray_up(gde_platform::windows::tray::Tray::start(config.ui.lang), log, outside);
    let (mut plataforma, atalhos) = gde_platform::windows::WindowsPlatform::start(log.clone());
    if let Some(titulo) = config.window.game_title.as_deref() {
        plataforma.set_extra_title(titulo);
    }
    bridge_hotkeys(atalhos, outside.clone(), log.clone());
    System { tray, platform: Some(Box::new(plataforma)), overlays: start_overlays(log, outside) }
}

#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) fn start_system(log: &DebugLog, _config: &AppConfig, _outside: &Sender<Outside>) -> System {
    log.line("sem camada de sistema neste sistema: sem bandeja, foco do jogo, atalhos nem overlays");
    System { tray: None, platform: None, overlays: None }
}

/// O ícone da bandeja que subiu (ou o motivo de não ter subido), com a ponte que leva os cliques ao laço do app.
#[cfg(any(target_os = "linux", windows))]
fn tray_up<T: TrayIcon + 'static>(
    started: Result<(T, Receiver<gde_platform::platform::TrayRequest>), String>,
    log: &DebugLog,
    outside: &Sender<Outside>,
) -> Option<Box<dyn TrayIcon>> {
    use gde_platform::platform::TrayRequest;
    match started {
        Ok((tray, requests)) => {
            let sender = outside.clone();
            std::thread::Builder::new()
                .name("gde-bandeja-ponte".into())
                .spawn(move || {
                    while let Ok(request) = requests.recv() {
                        let outside = match request {
                            TrayRequest::Toggle => Outside::Toggle,
                            TrayRequest::Show => Outside::Show,
                            TrayRequest::Update => Outside::ShowUpdate,
                            TrayRequest::Quit => Outside::Quit,
                        };
                        if sender.send(outside).is_err() {
                            break;
                        }
                    }
                })
                .ok();
            log.line("ícone na bandeja no ar");
            Some(Box::new(tray))
        }
        Err(err) => {
            log.line(&format!("sem ícone na bandeja ({err}); a janela abre à vista"));
            None
        }
    }
}

/// Quanto o ESC tem de ficar apertado para abrir o Guia.
const ESC_HOLD: Duration = gde_core::hotkeys::ESC_HOLD;

/// Leva os atalhos (os lidos do teclado no modo evdev, os do `RegisterHotKey` no Windows) ao laço do app, pelo mesmo
/// caminho da bandeja.
///
/// Cada atalho vira o pedido do `--acao` de mesmo nome. O ESC é o único que olha a soltura: segurado por
/// [`ESC_HOLD`] ele abre o Guia; tocado, não faz nada aqui — o evdev não consome a tecla, então o jogo já a recebeu, e no
/// Windows quem a devolve ao jogo é a camada de lá (`gde_platform::windows::hotkeys`). Nenhuma tecla é registrada: no
/// `debug.log` só aparece o nome da ação que ainda não tem quem a atenda.
#[cfg_attr(not(any(target_os = "linux", windows)), allow(dead_code))]
fn bridge_hotkeys(fired: Receiver<gde_platform::HotkeyFired>, outside: Sender<Outside>, log: DebugLog) {
    use gde_platform::platform::Phase;
    use std::sync::mpsc::RecvTimeoutError;
    std::thread::Builder::new()
        .name("gde-atalhos-ponte".into())
        .spawn(move || {
            let mut esc_down: Option<Instant> = None;
            loop {
                let wait = esc_down.map_or(Duration::from_secs(3600), |since| ESC_HOLD.saturating_sub(since.elapsed()));
                let request = match fired.recv_timeout(wait) {
                    Ok(gde_platform::HotkeyFired { id, phase }) if id == gde_core::hotkeys::ESC_MENU => {
                        esc_down = (phase == Phase::Press).then(Instant::now);
                        continue;
                    }
                    Ok(gde_platform::HotkeyFired { phase: Phase::Release, .. }) => continue,
                    Ok(gde_platform::HotkeyFired { id, .. }) => {
                        // No Windows, as teclas do menu à vista chegam como atalho (o menu não pega o teclado), e as
                        // do campo de número da janela de preço também.
                        let menu = gde_platform::MenuKey::from_id(&id).map(|key| Outside::MenuKey(key.into()));
                        let typing = || {
                            let key = gde_platform::TypingKey::from_id(&id)?;
                            let command = crate::overlays::price::PriceCommand::Type(key.into());
                            Some(Outside::Overlay(crate::overlays::Event::Price(command)))
                        };
                        match menu.or_else(typing).or_else(|| Outside::from_action(&id)) {
                            Some(request) => request,
                            None => {
                                log.line(&format!("atalho sem ação nesta versão: {id}"));
                                continue;
                            }
                        }
                    }
                    Err(RecvTimeoutError::Timeout) => match esc_down.take() {
                        Some(_) => Outside::Show,
                        None => continue,
                    },
                    Err(RecvTimeoutError::Disconnected) => break,
                };
                if outside.send(request).is_err() {
                    break;
                }
            }
        })
        .ok();
}

/// Prepara o processo dos overlays. Ele só nasce com o primeiro HUD.
///
/// O caminho das janelas: o `wlr-layer-shell`, onde o compositor o tem; senão a janela comum pelo X11 (o XWayland do
/// GNOME, ou uma sessão X11), onde o jogo também roda. `GDE_OVERLAYS=janela` força a janela comum, para conferir aqui o
/// caminho do Windows.
#[cfg(target_os = "linux")]
fn start_overlays(log: &DebugLog, outside: &Sender<Outside>) -> Option<Box<dyn Overlays>> {
    use crate::overlays::Engine;
    let forced = std::env::var("GDE_OVERLAYS").is_ok_and(|value| value == Engine::Window.arg());
    let engine = if !forced && gde_platform::linux::layer::available() {
        Engine::Layer
    } else if std::env::var_os("DISPLAY").is_some() {
        if !forced {
            log.line("compositor sem wlr-layer-shell: os overlays vão em janela comum, pelo X11");
        }
        Engine::Window
    } else {
        log.line("compositor sem wlr-layer-shell e sem X11: o HUD não tem como aparecer por cima do jogo");
        return None;
    };
    let sender = outside.clone();
    let tell = move |event| {
        let _ = sender.send(Outside::Overlay(event));
    };
    Some(Box::new(crate::overlays::process::Process::new(log.clone(), engine, tell)))
}

/// Prepara o processo dos overlays no Windows: sempre a janela comum, sempre por cima, que aparece sem tirar o foco do
/// jogo (`overlays/windowed.rs`). Ele só nasce com o primeiro HUD.
#[cfg(windows)]
fn start_overlays(log: &DebugLog, outside: &Sender<Outside>) -> Option<Box<dyn Overlays>> {
    let sender = outside.clone();
    let tell = move |event| {
        let _ = sender.send(Outside::Overlay(event));
    };
    Some(Box::new(crate::overlays::process::Process::new(log.clone(), crate::overlays::Engine::Window, tell)))
}

// ───────────────── uma instância só ─────────────────

/// Já tem um Guia aberto: ele foi avisado para aparecer, e este processo deve sair.
pub(crate) struct AlreadyRunning;

/// Quanto o app que acabou de se atualizar espera o antigo fechar.
const AFTER_UPDATE_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// Tenta ser a instância única. `Ok(None)` = não deu para criar a trava, e o app segue sem ela.
///
/// Aberto pelo atualizador (`gde_net::updater::AFTER_UPDATE`), o app espera primeiro o antigo soltar o nome: senão
/// ele acharia o antigo ainda fechando, pediria para ele aparecer e sairia.
pub(crate) fn claim_instance(data_dir: &Path, log: &DebugLog) -> Result<Option<Receiver<instance::Request>>, AlreadyRunning> {
    if std::env::args().any(|arg| arg == gde_net::updater::AFTER_UPDATE) && !instance::wait_free(data_dir, AFTER_UPDATE_WAIT) {
        log.line("depois de atualizar: o Guia antigo não fechou a tempo");
    }
    match instance::acquire(data_dir) {
        Ok(instance::Outcome::AlreadyRunning) => {
            log.line("já tinha um Guia aberto: pedi para ele aparecer e saí");
            Err(AlreadyRunning)
        }
        Ok(instance::Outcome::First { guard, requests }) => {
            // O guard tem de viver enquanto o app viver: o nome do canal é a trava.
            std::mem::forget(guard);
            Ok(Some(requests))
        }
        Err(err) => {
            log.line(&format!("instância única indisponível ({err}); seguindo sem a trava"));
            Ok(None)
        }
    }
}

/// Leva os recados da segunda abertura (`show`, `--acao <id>`) ao laço do app, pelo mesmo caminho da bandeja.
pub(crate) fn bridge_instance(requests: Receiver<instance::Request>, outside: Sender<Outside>, log: DebugLog) {
    std::thread::Builder::new()
        .name("gde-instancia-ponte".into())
        .spawn(move || {
            while let Ok(request) = requests.recv() {
                let pedido = match request {
                    instance::Request::Show => Outside::Show,
                    // Um Guia novo, depois de atualizar, perguntando se este já fechou.
                    instance::Request::Ping => continue,
                    // Atalho registrado no compositor. As ações do HUD, do item e das
                    // macros agem; as outras (preço, regex) são das fases que ainda faltam, e ficam
                    // só no registro, para o jogador conferir que o atalho do COSMIC chega ao app.
                    instance::Request::Action(id) => {
                        log.line(&format!("ação do compositor: {id}"));
                        match Outside::from_action(&id) {
                            Some(pedido) => pedido,
                            None => continue,
                        }
                    }
                };
                if outside.send(pedido).is_err() {
                    break;
                }
            }
        })
        .ok();
}

// ───────────────── o que só um sistema tem ─────────────────

/// A linha do ambiente para o `debug.log` na abertura (no Linux: compositor, sessão, driver de vídeo; no Windows: se o
/// OpenGL do wgpu ficou de fora). `None` onde não há o que dizer.
pub(crate) fn startup_summary() -> Option<String> {
    #[cfg(target_os = "linux")]
    return Some(gde_platform::linux::environment::summary());
    #[cfg(windows)]
    return Some(gde_platform::windows::environment::summary());
    #[cfg(not(any(target_os = "linux", windows)))]
    None
}

/// O que fazer logo antes de o laço do iced terminar.
///
/// No Linux, a thread da área de transferência do iced usa a conexão com o Wayland, que fecha com o laço: sem desligá-la
/// antes, uma saída em cem terminava em falha de segmentação (visto, com o registro do núcleo).
pub(crate) fn before_exit() {
    #[cfg(target_os = "linux")]
    clipboard_wayland::shutdown();
}

// ───────────────── o lugar da janela principal ─────────────────

/// Onde a janela principal estava, sem maximizar, em pixels de verdade: a próxima nasce no mesmo lugar e do mesmo
/// tamanho. Só o Windows diz. No Wayland quem põe a janela na tela é o compositor, e o app nem sabe onde ela está.
///
/// Pelo iced o lugar viria em medidas "lógicas", convertidas pela escala do monitor onde a janela **está**: com
/// monitores de escalas diferentes (100% e 125%), a janela nova cairia longe de onde a velha estava. E sem lugar
/// nenhum o Windows põe cada janela nova um pouco abaixo e à direita da anterior, que, do tamanho da tela (depois de
/// maximizar ou de crescer), passava da borda.
///
/// Fora do Windows ninguém a cria: o tipo existe para o app não precisar saber em qual sistema está.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// O `HWND` da janela, pelo que a biblioteca de janelas dá, para o `gde-win32`. `None` se ela já não existe.
#[cfg(windows)]
fn with_hwnd<T: Send + 'static>(id: window::Id, f: impl FnOnce(isize) -> T + Send + 'static) -> Task<Option<T>> {
    use iced::window::raw_window_handle::RawWindowHandle;
    window::run(id, move |janela| match janela.window_handle().map(|handle| handle.as_raw()) {
        Ok(RawWindowHandle::Win32(win32)) => Some(f(win32.hwnd.get())),
        _ => None,
    })
}

/// Pergunta ao sistema onde a janela está ([`Placement`]), mesmo maximizada. Fora do Windows não há a quem perguntar.
pub(crate) fn placement_of(id: window::Id) -> Task<Option<Placement>> {
    #[cfg(windows)]
    return with_hwnd(id, |hwnd| {
        gde_win32::window::placement(hwnd).map(|placement| Placement {
            x: placement.normal.x,
            y: placement.normal.y,
            width: placement.normal.width,
            height: placement.normal.height,
        })
    })
    .map(Option::flatten);
    #[cfg(not(windows))]
    {
        let _ = id;
        Task::none()
    }
}

/// Põe a janela principal, que nasceu escondida, no lugar onde a anterior estava. Quem a maximiza e a mostra depois é o
/// iced. Fora do Windows não há lugar guardado ([`placement_of`]).
pub(crate) fn place_main<T: Send + 'static>(id: window::Id, placement: Placement) -> Task<T> {
    #[cfg(windows)]
    return with_hwnd(id, move |hwnd| {
        let Placement { x, y, width, height } = placement;
        gde_win32::window::restore_placement(hwnd, gde_win32::window::Bounds { x, y, width, height })
    })
    .discard();
    #[cfg(not(windows))]
    {
        let _ = (id, placement);
        Task::none()
    }
}

/// O nome do arquivo `.desktop` instalado pelos pacotes (`empacotamento/linux/guia-do-exilado.desktop`).
#[cfg(target_os = "linux")]
pub const DESKTOP_ID: &str = "guia-do-exilado";

/// Os ajustes da janela principal que só um sistema tem.
///
/// No Linux, o id da janela é o nome do `.desktop` dos pacotes: é por ele que o COSMIC acha o ícone e o nome do
/// app na barra e no alternador de janelas.
pub(crate) fn window_specific() -> window::settings::PlatformSpecific {
    #[cfg(target_os = "linux")]
    return window::settings::PlatformSpecific { application_id: DESKTOP_ID.to_owned(), ..Default::default() };
    #[cfg(not(target_os = "linux"))]
    window::settings::PlatformSpecific::default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ponte do modo evdev: cada atalho vira o pedido de mesmo nome; o ESC tocado não faz nada (o jogo já o
    /// recebeu) e segurado abre o Guia.
    #[test]
    fn a_ponte_do_evdev_manda_as_acoes_e_o_esc_segurado_abre_o_guia() {
        use gde_platform::platform::Phase;
        let dir = std::env::temp_dir().join(format!("gde-teste-ponte-{}", std::process::id()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (saida, pedidos) = std::sync::mpsc::channel();
        bridge_hotkeys(rx, saida, DebugLog::new(&dir));
        let atalho = |id: &str, phase| gde_platform::HotkeyFired { id: id.into(), phase };
        let espera = Duration::from_secs(2);

        tx.send(atalho("hideout", Phase::Press)).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Hideout);
        tx.send(atalho("macro3", Phase::Press)).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Macro(2));
        // As teclas do menu à vista (no Windows chegam como atalho).
        tx.send(atalho("menu.3", Phase::Press)).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::MenuKey(crate::overlays::menu::Key::Digit(3)));
        tx.send(atalho("menu.esc", Phase::Press)).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::MenuKey(crate::overlays::menu::Key::Escape));
        // As do campo de número da janela de preço também: viram o mesmo comando que a janela mandaria.
        tx.send(atalho("type.7", Phase::Press)).unwrap();
        let digito = crate::overlays::price::PriceCommand::Type(crate::overlays::price::TypeKey::Digit(7));
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Overlay(crate::overlays::Event::Price(digito)));

        tx.send(atalho(gde_core::hotkeys::ESC_MENU, Phase::Press)).unwrap();
        tx.send(atalho(gde_core::hotkeys::ESC_MENU, Phase::Release)).unwrap();
        assert!(pedidos.recv_timeout(ESC_HOLD * 3).is_err(), "toque rápido no ESC não abre nada");

        tx.send(atalho(gde_core::hotkeys::ESC_MENU, Phase::Press)).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Show);

        tx.send(atalho("acaoQueNaoExiste", Phase::Press)).unwrap();
        tx.send(atalho("hideout", Phase::Release)).unwrap();
        assert!(pedidos.recv_timeout(Duration::from_millis(150)).is_err());
        // A ponte acaba quando quem manda fecha o canal. Só depois disso nada mais escreve na pasta: apagar antes deixava
        // a linha do atalho sem ação recriar a pasta no `/tmp`.
        drop(tx);
        let fim = pedidos.recv_timeout(espera);
        assert_eq!(fim, Err(std::sync::mpsc::RecvTimeoutError::Disconnected), "nada mais sai da ponte");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A segunda abertura: `show` mostra a janela, a ação conhecida vira o pedido dela e a desconhecida fica só no
    /// registro.
    #[test]
    fn a_ponte_da_instancia_leva_os_recados_da_segunda_abertura() {
        let dir = std::env::temp_dir().join(format!("gde-teste-instancia-{}", std::process::id()));
        let (tx, rx) = std::sync::mpsc::channel();
        let (saida, pedidos) = std::sync::mpsc::channel();
        bridge_instance(rx, saida, DebugLog::new(&dir));
        let espera = Duration::from_secs(2);

        tx.send(instance::Request::Show).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Show);
        tx.send(instance::Request::Action("acaoQueNaoExiste".into())).unwrap();
        tx.send(instance::Request::Action("hideout".into())).unwrap();
        assert_eq!(pedidos.recv_timeout(espera).unwrap(), Outside::Hideout);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
