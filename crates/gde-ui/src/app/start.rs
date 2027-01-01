//! A abertura do app e as assinaturas: o pulso, os eventos da janela e a ponte com as threads do sistema.

use super::*;

/// O modo captura (`GDE_SNAPSHOT_DIR`): abre uma aba, salva um PNG e fecha. Também guarda o ritmo forçado das animações
/// (`GDE_MOTION`), para medir e capturar sem depender do foco.
#[derive(Default)]
pub(super) struct Capture {
    /// Pasta das capturas, quando `GDE_SNAPSHOT_DIR` está definida.
    pub(super) dir: Option<std::path::PathBuf>,
    /// Em que quadro a captura acontece (`GDE_SNAPSHOT_FRAME`).
    pub(super) frame: u32,
    /// Em que quadro a Campanha avança uma etapa (`GDE_SNAPSHOT_STEP`).
    pub(super) step: Option<u32>,
    /// Ritmo forçado por `GDE_MOTION`.
    pub(super) forced_pace: Option<Pace>,
    /// Quadros já desenhados.
    pub(super) frames: u32,
}

impl Capture {
    /// Lê o resto das variáveis do modo captura. `dir` já vem lida, porque a abertura a usa antes.
    fn from_env(dir: Option<std::path::PathBuf>) -> Self {
        Self {
            dir,
            frame: std::env::var("GDE_SNAPSHOT_FRAME").ok().and_then(|n| n.parse().ok()).unwrap_or(60),
            step: std::env::var("GDE_SNAPSHOT_STEP").ok().and_then(|n| n.parse().ok()),
            forced_pace: Pace::from_env(),
            frames: 0,
        }
    }
}

pub(super) fn subscription(app: &App) -> Subscription<Message> {
    let mut subscriptions = vec![
        // Só existe a janela principal; quando o primeiro overlay nascer, o id do evento passa a
        // importar (a escala de texto é da principal).
        window::resize_events().map(|(_, size)| Message::Resized(size)),
        // Fechar pelo gerenciador de janelas é o mesmo que o X da janela.
        window::close_requests().map(|_| Message::HideToTray),
        // E se a janela for fechada mesmo assim, o mapa precisa saber.
        window::close_events().map(Message::WindowClosed),
        iced::event::listen_with(window_event),
        Subscription::run(outside_events),
        // O pulso: foco do jogo e `Client.txt`.
        iced::time::every(PULSE).map(|_| Message::Pulse),
    ];
    // O atualizador confere de novo a cada 6 h, como o app em Electron.
    if app.config.updates.auto_check && app.capture.dir.is_none() {
        subscriptions.push(iced::time::every(updates::EVERY).map(|_| Message::Updates(updates::Message::Check)));
    }
    if app.ingame.busy() || app.price.is_open() || app.comparator.card.is_open() {
        subscriptions.push(iced::time::every(QUICK).map(|_| Message::Quick));
    }
    if app.capture.dir.is_some() {
        subscriptions.push(window::frames().map(|_| Message::Frame));
    }
    // Só enquanto um campo de atalho espera a tecla, ou a Ajuda está aberta (o Esc a fecha): fora disso, a tela de
    // Configurações não recebe tecla nenhuma.
    if app.settings.help_open() || (app.tab == Tab::Settings && app.settings.capturing()) {
        subscriptions.push(
            iced::keyboard::listen().filter_map(|event| settings::key_event(event).map(Message::Settings)),
        );
    }
    Subscription::batch(subscriptions)
}

/// O foco, a escala do monitor e o Tab, que o iced conta como eventos comuns da janela.
pub(super) fn window_event(event: iced::Event, status: iced::event::Status, id: window::Id) -> Option<Message> {
    use iced::keyboard::{key::Named, Event as Key, Key as Pressed};
    match event {
        // O iced não anda de campo em campo sozinho. Quem já usou a tecla (a área de várias linhas) fica com ela.
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Named(Named::Tab), modifiers, .. })
            if status == iced::event::Status::Ignored && !modifiers.command() && !modifiers.alt() =>
        {
            Some(Message::FocusField { back: modifiers.shift() })
        }
        // Esc e Ctrl+Z da aba Craft, quando nenhum campo usou a tecla.
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Named(Named::Escape), .. })
            if status == iced::event::Status::Ignored =>
        {
            Some(Message::CraftKey(craft::Key::Escape))
        }
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Named(Named::Escape), .. }) => Some(Message::FieldEscape),
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Character(letter), modifiers, .. })
            if status == iced::event::Status::Ignored && modifiers.command() && letter.eq_ignore_ascii_case("z") =>
        {
            Some(Message::CraftKey(craft::Key::Undo))
        }
        // O Ctrl+F das Configurações (a busca), quando nenhum campo usou a tecla.
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Character(letter), modifiers, .. })
            if status == iced::event::Status::Ignored && modifiers.command() && letter.eq_ignore_ascii_case("f") =>
        {
            Some(Message::Find)
        }
        // O Ctrl+V do Craft (a Bancada e o Planejador), quando nenhum campo usou a tecla (num campo, o Ctrl+V cola no campo).
        iced::Event::Keyboard(Key::KeyPressed { key: Pressed::Character(letter), modifiers, .. })
            if status == iced::event::Status::Ignored && modifiers.command() && letter.eq_ignore_ascii_case("v") =>
        {
            Some(Message::CraftKey(craft::Key::Paste))
        }
        iced::Event::Window(window::Event::Focused) => Some(Message::Focus(id, true)),
        iced::Event::Window(window::Event::Unfocused) => Some(Message::Focus(id, false)),
        iced::Event::Window(window::Event::Rescaled(scale)) => Some(Message::Monitor(id, scale)),
        _ => None,
    }
}

// ───────────────── pedidos de fora da janela ─────────────────

/// A ponte entre as threads do sistema (bandeja, instância única) e o laço do iced.
///
/// O `Receiver` é criado na abertura, antes de a janela existir, então fica guardado aqui até a
/// assinatura pegá-lo — uma vez só, porque a assinatura é criada uma vez.
static OUTSIDE: OnceLock<Mutex<Option<Receiver<Outside>>>> = OnceLock::new();

pub(super) fn park_outside(receiver: Receiver<Outside>) {
    let slot = OUTSIDE.get_or_init(|| Mutex::new(None));
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(receiver);
    }
}

pub(super) fn take_outside() -> Option<Receiver<Outside>> {
    OUTSIDE.get()?.lock().ok()?.take()
}

/// Lê os pedidos em uma thread (o `recv` bloqueia) e entrega ao iced sem travar o laço.
pub(super) fn outside_events() -> impl Stream<Item = Message> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    if let Some(requests) = take_outside() {
        std::thread::Builder::new()
            .name("gde-pedidos".into())
            .spawn(move || {
                while let Ok(request) = requests.recv() {
                    if sender.unbounded_send(request).is_err() {
                        break; // a janela fechou
                    }
                }
            })
            .ok();
    }
    receiver.map(Message::Outside)
}

// ───────────────────────── abertura ─────────────────────────

/// Abre o app. Devolve `Ok(())` sem abrir janela quando já existe um Guia rodando.
pub fn run() -> iced::Result {
    let data_dir = paths::data_dir();
    let log = DebugLog::new(&data_dir);

    // Uma instância só: a segunda avisa a primeira e sai.
    let Ok(requests) = machine::claim_instance(&data_dir, &log) else {
        return Ok(());
    };

    let store = JsonStore::new(&data_dir, "config");
    let stored = store.read();
    let prepared = config::prepare(stored.as_ref(), system::system_lang());
    log.line(&format!(
        "abrindo v{} — config em {}",
        system::version(),
        store.path().display()
    ));
    for step in &prepared.applied {
        log.line(&format!("config: {step}"));
    }
    if let Some(ambiente) = machine::startup_summary() {
        log.line(&ambiente);
    }
    let config = prepared.config;
    if prepared.save {
        // O que não deu para ler (um valor estranho, ou o arquivo nem ser JSON) fica guardado antes de ir por cima.
        // Sem a cópia, o arquivo não é regravado: o app roda com a config consertada só na memória.
        let unreadable = stored.is_none() && store.path().exists();
        let kept = if prepared.repaired || unreadable {
            match store.set_aside() {
                Ok(aside) => {
                    log.line(&format!("config original guardada em {}", aside.display()));
                    true
                }
                Err(err) => {
                    log.line(&format!("config não regravada: não deu para guardar a original ({err})"));
                    false
                }
            }
        } else {
            true
        };
        if kept {
            if let Err(err) = store.write(&config) {
                log.line(&format!("não deu para gravar a config: {err}"));
            }
        }
    }

    let (outside_sender, outside_receiver) = std::sync::mpsc::channel();
    if let Some(requests) = requests {
        machine::bridge_instance(requests, outside_sender.clone(), log.clone());
    }

    // A camada de sistema desta máquina, devolvida pelo contrato.
    let machine::System { tray, platform, overlays } = machine::start_system(&log, &config, &outside_sender);

    park_outside(outside_receiver);

    // Começar escondido só faz sentido se o ícone da bandeja existe: senão não teria como voltar.
    let start_hidden = config.window.start_minimized && tray.is_some();
    if config.window.start_minimized && !start_hidden {
        log.line("pedido para iniciar escondido ignorado: sem bandeja, a janela ficaria inalcançável");
    }

    // Modo captura, para comparar tela a tela com o app em Electron durante a migração.
    // Também é o que deixa a janela aparecer e fechar sozinha sem ninguém clicando.
    let snapshot = std::env::var_os("GDE_SNAPSHOT_DIR")
        .filter(|dir| !dir.is_empty())
        .map(std::path::PathBuf::from);
    if let Some(dir) = &snapshot {
        log.line(&format!("modo captura: salvando em {}", dir.display()));
    }
    let start_hidden = start_hidden && snapshot.is_none();

    // A janela nasce em [`main_window_settings`], com o tamanho já dividido pela escala.
    let scale = config.app_scale() as f32;

    // O iced pede um `Fn` para a abertura, mas só chama uma vez; o estado sai daqui de uma vez só.
    // Os dados do jogo entram no binário e um teste garante que abrem: aqui não há o que tratar.
    let data = gde_core::GameData::load().expect("os dados embutidos abrem");
    let my_build = crate::follow_desk::FollowDesk::open(&data_dir, &data).with_log(log.clone());
    let progress = Progress::open(data, JsonStore::new(&data_dir, "state"));
    let map_log = MapLog::open(JsonStore::new(&data_dir, "mapas"));
    let desk = crate::tools_desk::Desk::open(&data_dir).with_log(log.clone());

    // Captura é da janela principal: nenhum overlay aparece por cima dela.
    let overlays = if snapshot.is_some() { None } else { overlays };

    // A rede: as listas do site de trade vão para `price-data/`, a mesma pasta do app em Electron.
    let net: std::sync::Arc<dyn gde_net::TradeApi> = {
        let registro = log.clone();
        std::sync::Arc::new(
            gde_net::TradeClient::new(&data_dir, system::version()).with_log(move |line| registro.line(line)),
        )
    };

    // Os favoritos da Economia, num arquivo próprio (o app em Electron os guardava no `localStorage`).
    let economy_store = JsonStore::new(&data_dir, "economia");

    let parts = Mutex::new(Some((config, store, log, tray, platform, overlays, progress, map_log, desk, my_build)));

    let boot = move || {
        let mut slot = parts.lock().expect("abertura sem concorrência");
        let (config, store, log, tray, platform, overlays, progress, map_log, desk, my_build) =
            slot.take().expect("a abertura roda uma vez");

        let mut app = App {
            dict: Dictionary::new(config.ui.lang).with_game(config.ui.game_names),
            theme: Theme::for_width(WINDOW_SIZE.width / scale),
            tab: Tab::from_env().unwrap_or(Tab::Campaign),
            settings: settings::State::from_env(),
            campaign: campaign::State::from_env(),
            maps: maps::State::from_env(),
            // Favoritos e o que foi lido: arquivos próprios, ao lado do `config.json` (no app em Electron,
            // `localStorage`).
            guides: store
                .path()
                .parent()
                .map(|dir| guides::State::open_store(JsonStore::new(dir, "guias")))
                .unwrap_or_default(),
            mine: mine::State::default(),
            builds: store
                .path()
                .parent()
                .map(|dir| builds::State::open_store(JsonStore::new(dir, "builds-favoritas")))
                .unwrap_or_default(),
            economy: economy::State::open(economy_store.clone()),
            craft: craft::State::from_env(),
            tools: tools::State::from_env(&config),
            pob: pob::State::from_env(),
            comparator: ComparatorLink::default(),
            net: std::sync::Arc::clone(&net),
            // No modo captura, a `GDE_UPDATE` põe uma versão nova de mentira, sem rede.
            updates: snapshot
                .as_ref()
                .and_then(|_| updates::State::posed(system::version()))
                .unwrap_or_else(|| updates::State::new(gde_net::updater::Updater::new(system::version())))
                .remembering(&config.updates.dismissed_version),
            map_log,
            desk,
            my_build,
            exports: exports::dir(),
            progress,
            overlays: OverlaySync::new(overlays),
            ingame: InGame::default(),
            price: crate::price::State::default(),
            price_typing: false,
            price_return: None,
            window: MainWindow::new(!start_hidden, system::can_raise_windows()),
            quitting: false,
            store,
            log,
            config,
            tray,
            platform,
            game: GameLink::new(),
            capture: Capture::from_env(snapshot.clone()),
        };
        // De que build são as contas, antes de o primeiro atalho do comparador chegar.
        app.sync_basis();
        if app.tab.header() == Tab::MyBuild {
            app.pob.opened(&app.config);
        }

        // Com o `daemon`, "abrir escondido" é **não abrir janela** — sem a piscada de abrir e
        // esconder que o `iced::application` obrigava. Aí ninguém mandaria `Ready` e o `Client.txt`
        // nunca começaria a ser lido: o aviso sai daqui mesmo.
        let partida = if start_hidden {
            Task::done(Message::Ready)
        } else {
            app.open_main().then(|id| {
                Task::batch([Task::done(Message::Ready), Task::done(Message::Opened(id))])
            })
        };
        (app, partida)
    };

    iced::daemon(boot, update, view)
        .title(title)
        .theme(app_theme)
        .style(app_style)
        .scale_factor(app_scale)
        .subscription(subscription)
        // Sem isto o desenho livre (estandarte, selo, losangos) sai serrilhado.
        .antialiasing(true)
        .font(tk::CINZEL)
        .font(tk::EB_GARAMOND)
        .default_font(tk::body_font())
        .run()
}
