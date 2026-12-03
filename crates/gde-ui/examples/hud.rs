//! Desenha o HUD da Fase 4 com o guia de verdade, para conferir sem abrir o jogo.
//!
//! ```bash
//! cargo run -p gde-ui --example hud                 # abre a janela do HUD
//! cargo run -p gde-ui --example hud -- en           # em inglês
//! cargo run -p gde-ui --example hud -- pt 2560x1440 # no tamanho que ele teria em 1440p
//! GDE_PASSO=4 cargo run -p gde-ui --example hud      # abre já no 5º passo do guia
//! GDE_HUD=alarme,cheia cargo run -p gde-ui --example hud # alarme tocando e aviso de tela cheia
//! GDE_HUD=cheia,teclas,pausado cargo run -p gde-ui --example hud # com as teclas de etapa e o cronômetro parado
//! # salva o HUD no meio da troca de etapa (que acontece no quadro 10):
//! GDE_MOTION=subtle GDE_SNAPSHOT_FRAME=20 GDE_SNAPSHOT_DIR=/tmp/hud cargo run -p gde-ui --example hud
//! GDE_SNAPSHOT_DIR=/tmp/hud cargo run -p gde-ui --example hud   # salva um PNG e sai
//! ```
//!
//! Os botões funcionam: anterior e próximo andam pelo guia embutido de verdade (os 100 e tantos
//! passos), e o X fecha a janela — é assim que se confere texto comprido, passo de chefe e nome de
//! área que estoura a linha, sem abrir o jogo. "Abrir a rota" só avisa no terminal: no app ele
//! troca a aba da janela principal, que é da Fase 5.
//!
//! O retrato vem do `gde_core::hud`, montado do guia embutido; o tamanho e o zoom vêm do
//! `gde_core::overlay`, com as mesmas contas do app atual. Nenhum dado do jogador é lido, e o
//! guia anda só na memória: nada é gravado em disco.

use iced::widget::container;
use iced::{window, Element, Length, Size, Subscription, Task};

use gde_core::config;
use gde_core::guide_engine::GuideEngine;
use gde_core::hud::{self, HudAlarm, HudCommand, HudSnapshot};
use gde_core::level::LevelCheck;
use gde_core::overlay::{self, Screen};
use gde_core::state::PersistedState;
use gde_core::timer::{Timer, TimerEnv};
use gde_core::{Dictionary, GameData, GameView, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::hud as hud_ui;
use gde_ui::theme::{self as tk, Theme};

#[derive(Debug, Clone)]
enum Message {
    Hud(hud_ui::Message),
    /// O tamanho que o iced deu ao HUD. O texto acompanha a largura, como na janela principal.
    Resized(Size),
    Frame,
    Captured(window::Screenshot),
}

struct Exemplo {
    /// Os dados e o guia ficam aqui porque o retrato se refaz a cada passo.
    data: GameData,
    guide: GuideEngine,
    cfg: config::AppConfig,
    timer: Timer,
    lang: UiLang,
    snap: HudSnapshot,
    dict: Dictionary,
    theme: Theme,
    zoom: f32,
    snapshot_dir: Option<std::path::PathBuf>,
    frames: u32,
}

/// Lê `pt`/`en` e `LARGURAxALTURA` da linha de comando.
fn argumentos() -> (UiLang, Screen) {
    let mut lang = UiLang::PtBr;
    let mut screen = Screen::new(1920, 1080);
    for arg in std::env::args().skip(1) {
        if let Some((largura, altura)) = arg.split_once('x') {
            if let (Ok(w), Ok(h)) = (largura.parse(), altura.parse()) {
                screen = Screen::new(w, h);
                continue;
            }
        }
        lang = UiLang::from_tag(&arg);
    }
    (lang, screen)
}

/// Relógio da máquina, em milissegundos. O `gde-core` nunca olha o relógio: quem chama informa,
/// e é por isso que o teste consegue mandar a hora que quiser.
fn agora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |desde| desde.as_millis() as i64)
}

/// O retrato do passo em que o guia está, com cronômetro e nível de exemplo.
fn retrato(
    data: &GameData,
    guide: &GuideEngine,
    cfg: &config::AppConfig,
    timer: &Timer,
    lang: UiLang,
) -> HudSnapshot {
    let env = TimerEnv::default();
    let view = GameView { data, lang, names: cfg.ui.game_names };
    let pages = guide.pages(view, &cfg.guide);

    let mut snap = hud::snapshot(hud::HudInput {
        view,
        dict: Dictionary::new(lang),
        cfg,
        pages: &pages,
        timer,
        timer_env: &env,
        level: LevelCheck { char_level: Some(12), area_level: Some(10) },
        area_id: None,
        alarms: vec![HudAlarm {
            label: "chá".into(),
            time: "02:00".into(),
            ringing: false,
            paused: false,
        }],
    });
    // O cronômetro parado não mostraria tempo nenhum; aqui ele aparece para a linha ser conferida.
    snap.timer.enabled = true;
    snap.timer.total = "01:23:45".into();
    snap.timer.act = "12:34".into();
    forcar(&mut snap);
    snap
}

/// `GDE_HUD` força um estado que só o jogo provocaria: `alarme` (tocando), `cheia` (tela cheia, em que o
/// clique não chega), `teclas` (F7 e F8 nas teclas de etapa, que vêm vazias) e `pausado` (o cronômetro
/// parado com o jogo fora de foco). Dá para juntar: `GDE_HUD=alarme,cheia,teclas`.
fn forcar(snap: &mut HudSnapshot) {
    let pedidos = std::env::var("GDE_HUD").unwrap_or_default();
    if pedidos.contains("alarme") {
        for alarme in &mut snap.alarms {
            alarme.ringing = true;
        }
    }
    snap.clicks_blocked = pedidos.contains("cheia");
    if pedidos.contains("teclas") {
        snap.prev_key = "F7".into();
        snap.next_key = "F8".into();
    }
    if pedidos.contains("pausado") {
        snap.timer.status = gde_core::timer::TimerStatus::Paused;
        snap.timer.reason = Dictionary::new(UiLang::PtBr).t("timer.reason.focus");
    }
}

/// Refaz o retrato e diz no terminal em que passo o guia está.
fn refazer(app: &mut Exemplo) {
    app.snap = retrato(&app.data, &app.guide, &app.cfg, &app.timer, app.lang);
    println!("{} · {}", app.snap.progress, app.snap.step_title);
}

/// Anda um passo no guia embutido. Devolve `false` quando não há para onde ir (começo e fim).
fn mover(app: &mut Exemplo, adiante: bool) -> bool {
    // As páginas emprestam os dados do jogo; o guia é outro campo, então as duas coisas convivem.
    let mudou = {
        let view = GameView { data: &app.data, lang: app.lang, names: app.cfg.ui.game_names };
        let pages = app.guide.pages(view, &app.cfg.guide);
        if adiante {
            app.guide.next(&pages, true, agora())
        } else {
            app.guide.prev(&pages, agora())
        }
    };
    if mudou {
        refazer(app);
    }
    mudou
}

fn main() -> iced::Result {
    let (lang, screen) = argumentos();
    let data = GameData::load().expect("os dados embutidos abrem");
    let inicio = PersistedState::default();
    let guide = GuideEngine::from_state(&inicio);
    let cfg = config::prepare(None, lang).config;
    let timer = Timer::from_state(&inicio);
    let snap = retrato(&data, &guide, &cfg, &timer, lang);

    let zoom = overlay::zoom(screen, 1.0) as f32;
    let (largura, altura) = overlay::hud_size(screen, 1.0);
    println!(
        "tela {}x{} · zoom {zoom:.3} · HUD {largura}x{altura} px",
        screen.width, screen.height
    );

    let snapshot_dir = std::env::var_os("GDE_SNAPSHOT_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from);

    let settings = window::Settings {
        // A janela nasce nas unidades em que o HUD é desenhado e o zoom as vira pixel — o mesmo
        // `tamanho / escala` que a janela principal faz em `app.rs`.
        size: Size::new(largura as f32 / zoom, altura as f32 / zoom),
        decorations: false,
        transparent: true,
        resizable: false,
        level: window::Level::AlwaysOnTop,
        ..Default::default()
    };

    let estado = Exemplo {
        data,
        guide,
        cfg,
        timer,
        lang,
        snap,
        dict: Dictionary::new(lang),
        // O tamanho do texto acompanha a largura de **quem desenha** — aqui o HUD, não a janela
        // principal. É a mesma regra do `Resized` em `app.rs`.
        theme: Theme::for_width(largura as f32 / zoom).at(zoom),
        zoom,
        snapshot_dir,
        frames: 0,
    };

    let mut estado = estado;
    let passos = std::env::var("GDE_PASSO").ok().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    for _ in 0..passos {
        mover(&mut estado, true);
    }

    // O iced pede um `Fn` para a abertura, mas só chama uma vez: o estado sai daqui de uma vez só,
    // como em `app.rs`.
    let partida = std::sync::Mutex::new(Some(estado));
    let boot = move || {
        let estado = partida
            .lock()
            .expect("abertura sem concorrência")
            .take()
            .expect("a abertura roda uma vez");
        (estado, Task::none())
    };

    iced::application(boot, update, view)
        .title(|_: &Exemplo| "Guia do Exilado — HUD".to_owned())
        .window(settings)
        .theme(|_: &Exemplo| tk::iced_theme())
        .style(|_: &Exemplo, _: &iced::Theme| iced::theme::Style {
            // Transparente, como sobre o jogo: o HUD tem a altura do conteúdo e a sobra não aparece.
            background_color: iced::Color::TRANSPARENT,
            text_color: tk::TEXT,
        })
        .antialiasing(true)
        .scale_factor(move |_: &Exemplo| zoom)
        .subscription(subscription)
        .font(tk::CINZEL)
        .font(tk::EB_GARAMOND)
        .default_font(tk::body_font())
        .run()
}

fn update(app: &mut Exemplo, message: Message) -> Task<Message> {
    match message {
        Message::Hud(message) => {
            match message.command() {
                Some(HudCommand::Next) => {
                    if !mover(app, true) {
                        println!("fim do guia");
                    }
                }
                Some(HudCommand::Prev) => {
                    if !mover(app, false) {
                        println!("começo do guia");
                    }
                }
                Some(HudCommand::Close) => return iced::exit(),
                // No app, abrir a rota troca a aba da janela principal (Fase 5), e pausar é do
                // cronômetro (Fase 6). Aqui só avisam que o clique chegou.
                Some(outro @ (HudCommand::OpenRoute | HudCommand::Pause)) => {
                    println!("comando do HUD: {outro:?} (sem efeito no exemplo)");
                }
                // Arrastar a janela: no app é o compositor que move.
                None => {}
            }
            Task::none()
        }
        Message::Resized(size) => {
            println!("área de desenho: {}x{} unidades", size.width, size.height);
            app.theme = Theme::for_width(size.width).at(app.zoom);
            Task::none()
        }
        Message::Frame => {
            app.frames += 1;
            // Com o ritmo forçado, o guia anda sozinho no quadro 10: é o acontecimento a capturar.
            if app.frames == 10 && Pace::from_env().is_some() {
                mover(app, true);
            }
            let alvo = std::env::var("GDE_SNAPSHOT_FRAME").ok().and_then(|n| n.parse().ok());
            if app.frames != alvo.unwrap_or(60) {
                return Task::none();
            }
            window::latest().and_then(window::screenshot).map(Message::Captured)
        }
        Message::Captured(shot) => {
            let Some(dir) = app.snapshot_dir.clone() else { return iced::exit() };
            let _ = std::fs::create_dir_all(&dir);
            let arquivo = dir.join("hud.png");
            let (w, h) = (shot.size.width, shot.size.height);
            match image::RgbaImage::from_raw(w, h, shot.rgba.to_vec()) {
                Some(imagem) => match imagem.save(&arquivo) {
                    Ok(()) => println!("captura salva: {} ({w}x{h})", arquivo.display()),
                    Err(err) => println!("captura falhou: {err}"),
                },
                None => println!("captura: os bytes não formaram imagem"),
            }
            iced::exit()
        }
    }
}

fn view(app: &Exemplo) -> Element<'_, Message> {
    // Na captura nada toca, para o PNG sair igual toda vez.
    let padrao = if app.snapshot_dir.is_some() {
        Pace::STILL
    } else {
        Pace::overlay(app.cfg.motion())
    };
    let pace = Pace::from_env().unwrap_or(padrao);
    container(hud_ui::view(app.theme, app.dict, pace, &app.snap).map(Message::Hud))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn subscription(app: &Exemplo) -> Subscription<Message> {
    let mut assinaturas = vec![window::resize_events().map(|(_, size)| Message::Resized(size))];
    if app.snapshot_dir.is_some() {
        assinaturas.push(window::frames().map(|_| Message::Frame));
    }
    Subscription::batch(assinaturas)
}
