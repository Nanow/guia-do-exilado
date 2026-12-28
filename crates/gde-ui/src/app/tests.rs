use super::*;
use super::main_window::{main_window_settings, window_icon};
use super::start::window_event;
use super::view::{main_view, system_status};

use gde_core::config::GameNames;

#[test]
fn a_janela_tem_o_icone_do_app() {
    assert!(window_icon().is_some(), "o PNG de 256 do app tem de decodificar");
}

/// Manda uma mensagem da tela de Configurações pelo caminho de verdade: embrulhada pela raiz.
fn ajuste(app: &mut App, message: settings::Message) {
    let _ = update(app, Message::Settings(message));
}

/// Um app montado à mão, com a config em uma pasta de teste (sem janela e sem bandeja).
fn app_de_teste(name: &str) -> (App, std::path::PathBuf) {
    // Só letra e número no nome da pasta: o Windows recusa aspas e dois-pontos, que o `{:?}` de um pedido traz.
    let name: String = name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let dir = std::env::temp_dir().join(format!("gde-teste-ui-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = JsonStore::new(&dir, "config");
    let prepared = config::prepare(None, UiLang::PtBr);
    store.write(&prepared.config).unwrap();
    let app = App {
        dict: Dictionary::new(prepared.config.ui.lang),
        theme: Theme::default(),
        tab: Tab::Settings,
        settings: settings::State::default(),
        campaign: campaign::State::default(),
        maps: maps::State::default(),
        guides: guides::State::default(),
        mine: mine::State::default(),
        builds: builds::State::default(),
        economy: economy::State::default(),
        craft: craft::State::default(),
        tools: tools::State::default(),
        pob: pob::State::default(),
        comparator: ComparatorLink::default(),
        // Nenhum pedido de verdade sai do `cargo test`.
        net: std::sync::Arc::new(gde_net::TradeClient::offline()),
        updates: updates::State::new(gde_net::updater::Updater::offline(system::version())),
        map_log: MapLog::open(JsonStore::new(&dir, "mapas")),
        desk: crate::tools_desk::Desk::open(&dir),
        my_build: crate::follow_desk::FollowDesk::open(&dir, crate::game_data_once()),
        exports: dir.join("planilhas"),
        progress: Progress::open(crate::game_data_once().clone(), JsonStore::new(&dir, "state")),
        // Nenhuma superfície nasce dentro do `cargo test`. Quem quiser olhar põe um `Palco`.
        overlays: OverlaySync::new(None),
        ingame: InGame::default(),
        price: crate::price::State::default(),
        price_typing: false,
        price_return: None,
        // Sem janela nenhuma, como o app começando escondido na bandeja. O sistema não deixa trazer a janela para a
        // frente, como no Wayland, que é onde o app roda hoje.
        window: MainWindow::new(true, false),
        quitting: false,
        store,
        log: DebugLog::new(&dir),
        config: prepared.config,
        tray: None,
        // Sem camada de sistema nos testes: nada de abrir X11, teclado virtual ou `/dev/input`
        // dentro do `cargo test`.
        platform: None,
        game: GameLink::new(),
        capture: Capture { frame: 60, ..Capture::default() },
    };
    (app, dir)
}

/// Um processo de overlays de mentira: guarda o que o app mandou mostrar.
#[derive(Clone, Default)]
struct Palco {
    hud: std::sync::Arc<Mutex<Vec<Option<HudFrame>>>>,
    item: std::sync::Arc<Mutex<Vec<Option<ItemFrame>>>>,
    menu: std::sync::Arc<Mutex<Vec<Option<MenuFrame>>>>,
    /// As teclas que chegaram ao menu como atalho.
    teclas: std::sync::Arc<Mutex<Vec<overlays::menu::Key>>>,
    /// Quantas vezes o processo foi dispensado.
    descansos: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

/// Um que nunca consegue entregar, e conta as tentativas.
struct Castigo(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Overlays for Castigo {
    fn hud(&mut self, _: Option<HudFrame>) -> bool {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        false
    }

    fn item(&mut self, _: Option<ItemFrame>) -> bool {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        false
    }

    fn menu(&mut self, _: Option<MenuFrame>) -> bool {
        self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        false
    }

    fn watch(&mut self) {}

    fn rest(&mut self) {}

    fn close(&mut self) {}
}

impl Palco {
    fn mandados(&self) -> Vec<Option<HudFrame>> {
        self.hud.lock().unwrap().clone()
    }

    /// O que está à vista agora.
    fn visto(&self) -> Option<HudFrame> {
        self.mandados().last().cloned().flatten()
    }
}

impl Overlays for Palco {
    fn hud(&mut self, frame: Option<HudFrame>) -> bool {
        self.hud.lock().unwrap().push(frame);
        true
    }

    fn item(&mut self, frame: Option<ItemFrame>) -> bool {
        self.item.lock().unwrap().push(frame);
        true
    }

    fn menu(&mut self, frame: Option<MenuFrame>) -> bool {
        self.menu.lock().unwrap().push(frame);
        true
    }

    fn menu_key(&mut self, key: overlays::menu::Key) -> bool {
        self.teclas.lock().unwrap().push(key);
        true
    }

    fn watch(&mut self) {}

    fn rest(&mut self) {
        self.descansos.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn close(&mut self) {
        self.hud.lock().unwrap().push(None);
    }
}

/// O app com o personagem na campanha e o jogo em foco, num monitor 1440p.
fn app_jogando(name: &str) -> (App, Palco, std::path::PathBuf) {
    let (mut app, dir) = app_de_teste(name);
    let palco = Palco::default();
    app.overlays.process = Some(Box::new(palco.clone()));
    app.game.state.status = LogStatus::Ok;
    app.game.state.area_id = Some("g1_1".into());
    app.game.foreground = gde_platform::Foreground {
        available: true,
        poe_focused: true,
        ..Default::default()
    };
    app.overlays.screen = overlay::Screen::new(2560, 1440);
    app.game.place = Some(GamePlace { monitor: "DP-1".into(), screen: app.overlays.screen, clicks_blocked: false });
    app.sync_hud();
    (app, palco, dir)
}

fn pelo_hud(app: &mut App, command: HudCommand) {
    let _ = update(app, Message::Outside(Outside::Overlay(overlays::Event::Command(command))));
}

/// O jogo fechado há tempo bastante dispensa o processo dos overlays, e só com nada à vista.
#[test]
fn com_o_jogo_fechado_o_processo_dos_overlays_e_dispensado() {
    let (mut app, palco, dir) = app_jogando("descanso");
    let vezes = || palco.descansos.load(std::sync::atomic::Ordering::Relaxed);
    let inicio = Instant::now();
    let em = |segundos| inicio + Duration::from_secs(segundos);

    // O HUD está à vista: nem o jogo parecendo fechado o derruba.
    app.game.open = Some(false);
    app.rest_overlays(em(0));
    app.rest_overlays(em(600));
    assert_eq!(vezes(), 0);

    // O jogo saiu da frente e o HUD sumiu, mas o jogo segue aberto.
    app.game.foreground.poe_focused = false;
    app.sync_hud();
    assert!(palco.visto().is_none());
    app.game.open = Some(true);
    app.rest_overlays(em(601));
    app.rest_overlays(em(1200));
    assert_eq!(vezes(), 0);

    // Sem saber se o jogo está aberto, ele fica.
    app.game.open = None;
    app.rest_overlays(em(1201));
    app.rest_overlays(em(1800));
    assert_eq!(vezes(), 0);

    // Uma ausência curta não conta, e a conta recomeça.
    app.game.open = Some(false);
    app.rest_overlays(em(2000));
    app.rest_overlays(em(2029));
    app.game.open = Some(true);
    app.rest_overlays(em(2030));
    app.game.open = Some(false);
    app.rest_overlays(em(2031));
    app.rest_overlays(em(2060));
    assert_eq!(vezes(), 0);
    app.rest_overlays(em(2061));
    assert_eq!(vezes(), 1, "fechado há 30 s");
    app.rest_overlays(em(2062));
    assert_eq!(vezes(), 1, "uma vez só, e não a cada pulso");

    // O jogo voltou: o HUD é mandado de novo, e é isso que abre outro processo.
    app.game.open = Some(true);
    app.game.foreground.poe_focused = true;
    app.sync_hud();
    assert!(palco.visto().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

fn do_log(kind: gde_platform::LogEventKind) -> gde_platform::LogEvent {
    gde_platform::LogEvent { kind, time: None, initial: false }
}

fn entrou(area: &str, semente: &str) -> gde_platform::LogEvent {
    do_log(gde_platform::LogEventKind::Area {
        area_id: area.into(),
        area_level: 79,
        seed: Some(semente.into()),
    })
}

/// Virou o ato: a planilha é gravada sozinha, como no app em Electron. Começar a campanha e andar dentro do ato,
/// não.
#[test]
fn virar_o_ato_grava_a_planilha() {
    let (mut app, dir) = app_de_teste("planilha");
    let planilha = dir.join("planilhas").join(exports::CAMPAIGNS);
    app.apply_log(vec![entrou("g1_1", "1"), entrou("g1_2", "2")]);
    assert!(!planilha.exists());
    app.apply_log(vec![entrou("g2_1", "3")]);
    let texto = std::fs::read_to_string(&planilha).expect("a planilha do ato 1");
    // Os seis atos da 1.0 do jogo; as colunas dos Interlúdios só existem com campanha de antes dela.
    assert!(texto.contains("\"Ato 6\"") && !texto.contains("Interlúdio"), "{texto}");
    assert_eq!(texto.trim_end().lines().count(), 2, "o cabeçalho e a campanha de agora");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O botão grava na hora, e a tela conta onde.
#[test]
fn exportar_pela_tela_conta_onde_ficou() {
    let (mut app, dir) = app_de_teste("planilha-botao");
    let _ = update(&mut app, Message::Campaign(campaign::Message::Export));
    assert!(dir.join("planilhas").join(exports::CAMPAIGNS).exists());
    // Sem onde gravar, o erro aparece, e o app segue.
    app.exports = "/proc/nao/da".into();
    let _ = update(&mut app, Message::Campaign(campaign::Message::Export));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Os ajustes da Campanha (nas Configurações › Campanha desde 09/12/2026) valem na hora: o HUD acompanha.
#[test]
fn os_ajustes_da_campanha_valem_na_hora() {
    let (mut app, palco, dir) = app_jogando("ajustes-campanha");
    let manda = |app: &mut App, message| {
        let _ = update(app, Message::Settings(settings::Message::Campaign(message)));
    };
    manda(&mut app, settings::campaign::Message::Opacity(0.5));
    assert_eq!(palco.visto().unwrap().snap.opacity, 0.5);
    assert_eq!(app.store.read().unwrap()["hud"]["opacity"], 0.5);
    manda(&mut app, settings::campaign::Message::Hud(false));
    assert!(palco.visto().is_none());
    assert_eq!(app.store.read().unwrap()["hud"]["enabled"], false);
    manda(&mut app, settings::campaign::Message::Hud(true));
    manda(&mut app, settings::campaign::Message::ResetHud);
    assert!(app.store.read().unwrap()["hud"]["pos"].is_object());
    let _ = std::fs::remove_dir_all(&dir);
}

/// O "Ajustes" de cada aba abre a seção dela nas Configurações, e o "‹ Voltar" devolve à aba. A pasta do PoB2 e os
/// alarmes, que se ajustam lá, mexem no estado das abas.
#[test]
fn o_ajustes_de_cada_aba_abre_a_secao_e_volta() {
    let (mut app, dir) = app_de_teste("ajustes-das-abas");
    let casos = [
        (Tab::Campaign, Message::Campaign(campaign::Message::Settings), settings::Section::Campaign),
        (Tab::Maps, Message::Maps(maps::Message::Settings), settings::Section::Items),
        (Tab::Pob, Message::Pob(pob::Message::Settings), settings::Section::Pob),
        (Tab::Tools, Message::Tools(tools::Message::Settings), settings::Section::Tools),
        (Tab::Economy, Message::Economy(economy::Message::ChangeLeague), settings::Section::Game),
    ];
    for (tab, ajustes, secao) in casos {
        let _ = update(&mut app, Message::Go(tab));
        let _ = update(&mut app, ajustes);
        assert_eq!((app.tab, app.settings.section()), (Tab::Settings, secao), "{tab:?}");
        assert!(app.settings.origin().is_some());
        let _ = main_view(&app);
        ajuste(&mut app, settings::Message::Back);
        assert_eq!(app.tab, tab, "o Voltar devolve à aba");
    }
    // A Regex é um item das Ferramentas desde 10/12/2026: com ela aberta, o Ajustes do menu vai à seção dela, e o
    // Voltar reabre o item, mesmo que outro tenha sido aberto no caminho.
    let _ = update(&mut app, Message::Go(Tab::Tools));
    let _ = update(&mut app, Message::Tools(tools::Message::Open(tools::Tab::Regex)));
    let _ = update(&mut app, Message::Tools(tools::Message::Settings));
    assert_eq!((app.tab, app.settings.section()), (Tab::Settings, settings::Section::Regex));
    assert_eq!(app.settings.origin(), Some(settings::Origin::Regex));
    let _ = main_view(&app);
    app.tools.show(tools::Tab::Macros);
    ajuste(&mut app, settings::Message::Back);
    assert_eq!((app.tab, app.tools.tab()), (Tab::Tools, tools::Tab::Regex));
    // O "Abrir Regex" do vendedor da Campanha cai no mesmo item.
    app.tools.show(tools::Tab::Notes);
    let _ = update(&mut app, Message::Go(Tab::Campaign));
    let _ = update(&mut app, Message::Campaign(campaign::Message::OpenRegex));
    assert_eq!((app.tab, app.tools.tab()), (Tab::Tools, tools::Tab::Regex));
    let _ = main_view(&app);
    // Saindo por outro caminho, o Voltar some.
    let _ = update(&mut app, Message::Campaign(campaign::Message::Settings));
    let _ = update(&mut app, Message::Go(Tab::Craft));
    let _ = update(&mut app, Message::Go(Tab::Settings));
    assert!(app.settings.origin().is_none());
    // O rodapé dos alarmes também leva às Configurações › Ferramentas.
    let _ = update(&mut app, Message::Tools(tools::Message::Alarms(tools::alarms::Message::Settings)));
    assert_eq!((app.tab, app.settings.section()), (Tab::Settings, settings::Section::Tools));

    // A seção PoB2 procura o PoB2 ao abrir, mesmo com a aba PoB2 nunca aberta: não diz "não encontrado" sem olhar.
    let (mut nova, outra) = app_de_teste("ajustes-pob-sem-aba");
    let _ = update(&mut nova, Message::Go(Tab::Settings));
    assert!(!nova.pob.compare.scanned());
    ajuste(&mut nova, settings::Message::SetSection(settings::Section::Pob));
    assert!(nova.pob.compare.scanned());
    let _ = std::fs::remove_dir_all(&outra);

    // O som dos alarmes, mudado nas Configurações, vai para o estado da aba Ferramentas.
    let antes = app.desk.tools.sound;
    ajuste(&mut app, settings::Message::Alarm(tools::alarms::Message::Sound(!antes)));
    assert_eq!(app.desk.tools.sound, !antes);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O Ctrl+F que nenhum campo usou vira a busca; o Esc limpa a busca das Configurações e não chega ao Craft.
#[test]
fn o_ctrl_f_e_o_esc_da_busca_das_configuracoes() {
    use iced::keyboard::{key::Named, Event as Key, Key as Pressed, Location, Modifiers};
    let tecla = |key: Pressed, modifiers: Modifiers| {
        iced::Event::Keyboard(Key::KeyPressed {
            key: key.clone(),
            modified_key: key.clone(),
            physical_key: iced::keyboard::key::Physical::Unidentified(
                iced::keyboard::key::NativeCode::Unidentified,
            ),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat: false,
        })
    };
    let id = window::Id::unique();
    let ctrl_f = tecla(Pressed::Character("f".into()), Modifiers::CTRL);
    assert!(matches!(window_event(ctrl_f.clone(), iced::event::Status::Ignored, id), Some(Message::Find)));
    assert!(window_event(ctrl_f, iced::event::Status::Captured, id).is_none(), "o campo que usou a tecla fica com ela");
    assert!(window_event(tecla(Pressed::Character("f".into()), Modifiers::empty()), iced::event::Status::Ignored, id)
        .is_none());

    let (mut app, dir) = app_de_teste("busca-configuracoes");
    app.tab = Tab::Settings;
    let _ = update(&mut app, Message::Settings(settings::Message::Search("hud".into())));
    assert_eq!(app.settings.query(), "hud");
    let esc = window_event(tecla(Pressed::Named(Named::Escape), Modifiers::empty()), iced::event::Status::Ignored, id);
    let _ = update(&mut app, esc.expect("o Esc solto vira mensagem"));
    assert_eq!(app.settings.query(), "", "o Esc limpa a busca");
    // O Esc com o cursor no campo (o campo usa a tecla para soltar o cursor) também limpa.
    let _ = update(&mut app, Message::Settings(settings::Message::Search("hud".into())));
    let esc = window_event(tecla(Pressed::Named(Named::Escape), Modifiers::empty()), iced::event::Status::Captured, id);
    assert!(matches!(esc, Some(Message::FieldEscape)));
    let _ = update(&mut app, esc.unwrap());
    assert_eq!(app.settings.query(), "", "o Esc do campo também limpa");
    // Em outra aba, o Esc do campo não faz nada com a busca.
    let _ = update(&mut app, Message::Settings(settings::Message::Search("hud".into())));
    app.tab = Tab::Craft;
    let _ = update(&mut app, Message::FieldEscape);
    assert_eq!(app.settings.query(), "hud");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O caso que aconteceu de verdade (01/12/2026): uma campanha no Ato 1 e um mapa com outro personagem.
#[test]
fn o_mapa_de_outro_personagem_nao_conta_na_campanha() {
    let (mut app, dir) = app_de_teste("outro-personagem");
    app.game.foreground =
        gde_platform::Foreground { available: true, poe_focused: true, ..Default::default() };
    app.apply_log(vec![entrou("g1_1", "1")]);
    let conta = |app: &mut App, inicio: i64| {
        let env = app.timer_env();
        for segundo in 0..10 {
            app.progress.pass(&app.config, &env, inicio + segundo * 1000);
        }
        app.progress.timer().total_seconds()
    };
    let campanha = conta(&mut app, 1_000_000);
    assert!(campanha > 8.0, "{campanha}");
    for (area, inicio) in [("HideoutCanal", 2_000_000), ("MapAugury", 3_000_000), ("G_Endgame_Town", 4_000_000)] {
        app.apply_log(vec![entrou(area, area)]);
        // O primeiro pulso depois de um salto de tempo soma no máximo 2 s, e nem esses podem entrar.
        assert_eq!(conta(&mut app, inicio), campanha, "{area}");
    }
    assert!(!app.progress.timer().run.as_ref().unwrap().finished, "nem encerra a campanha");
    app.apply_log(vec![entrou("g1_2", "2")]);
    assert!(conta(&mut app, 5_000_000) > campanha + 8.0, "de volta à campanha, retoma sozinho");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn zerar_o_cronometro_guarda_as_campanhas_concluidas() {
    let (mut app, dir) = app_de_teste("zerar");
    app.apply_log(vec![entrou("g1_1", "1"), entrou("g6_1", "2"), entrou("G_Endgame_Town", "3")]);
    assert_eq!(app.progress.timer().history.len(), 1, "a campanha terminou no endgame");
    let _ = update(&mut app, Message::Campaign(campaign::Message::TimerReset));
    assert!(app.progress.timer().run.is_none());
    assert_eq!(app.progress.timer().history.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Do `Client.txt` até o arquivo: a passada pelo mapa, com a morte, e o fim dela ao sair do app.
#[test]
fn a_passada_pelo_mapa_vem_do_log() {
    let (mut app, dir) = app_de_teste("passada");
    let mapa = app.progress.data().atlas_maps[0].id.clone();
    app.apply_log(vec![entrou(&format!("Map{mapa}"), "1")]);
    assert_eq!(app.map_log.tracker().current.as_ref().unwrap().id, mapa);
    let morte = gde_platform::LogEventKind::Death { character: String::new() };
    app.apply_log(vec![do_log(morte)]);
    let _ = update(&mut app, Message::Outside(Outside::Quit));
    let runs = JsonStore::new(&dir, "mapas").read().unwrap()["runs"].clone();
    assert_eq!((&runs[0]["mapId"], &runs[0]["level"]), (&mapa.into(), &79.into()));
    assert_eq!(runs.as_array().unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// As notas vão para o `config.json`, que é dividido; a busca, para o `mapas.json`, que é só daqui.
#[test]
fn as_notas_dos_mapas_gravam_e_a_busca_fica_no_arquivo_dela() {
    let (mut app, dir) = app_de_teste("mapas");
    app.tab = Tab::Maps;
    let manda = |app: &mut App, message| {
        let _ = update(app, Message::Maps(message));
    };
    let switch = maps::Message::Switch(gde_core::maps::profiles::Kind::Farm, "Outro".into());
    manda(&mut app, switch);
    assert_eq!(app.store.read().unwrap()["mapInfo"]["farmProfile"], "Outro");
    let mut busca = app.map_log.search();
    busca.avoid_skulls = 1;
    app.map_log.set_search(busca);
    assert_eq!(JsonStore::new(&dir, "mapas").read().unwrap()["search"]["avoidSkulls"], 1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O botão do site de trade copia a mesma busca da subaba Busca; sem busca, não copia nada.
#[test]
fn o_trade_dos_mapas_copia_a_busca_da_aba() {
    let (mut app, dir) = app_de_teste("trade-mapas-regex");
    app.tab = Tab::Maps;
    let data = app.progress.data();
    let names = app.config.ui.game_names;
    let da_aba = gde_core::maps::search_by(
        &data.map_mods,
        data.map_tokens(names),
        &app.config.map_info,
        app.map_log.search(),
        names,
    )
    .text;
    assert!(!da_aba.is_empty(), "os perfis padrão já marcam modificadores");
    assert_eq!(app.map_trade_regex(), Some(da_aba));

    let mut nada = app.map_log.search();
    nada.avoid = false;
    nada.find = false;
    app.map_log.set_search(nada);
    assert_eq!(app.map_trade_regex(), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Na bandeja a ilustração do ato (6 MB) não é aberta nem guardada; a janela que volta pede de novo.
#[test]
fn na_bandeja_nao_ha_ilustracao() {
    let (mut app, _, dir) = app_com_janela("sem-ilustracao");
    app.tab = Tab::Campaign;
    let pede = |app: &mut App| {
        let Some(current) = app.progress.pages(&app.config).current().map(|step| step.act) else { panic!() };
        let pages = app.progress.pages(&app.config);
        app.campaign.follow(app.theme, &pages).art == Some(art::scene(current))
    };
    assert!(pede(&mut app), "a janela aberta pede a do ato");
    assert!(!pede(&mut app), "e uma vez só");

    let _ = update(&mut app, Message::HideToTray);
    assert_eq!(app.follow().units(), 0, "sem janela não há o que pedir");
    assert!(pede(&mut app), "fechar soltou a que estava guardada");

    // Fechada por fora (o compositor a derrubou), o mesmo.
    let _ = update(&mut app, Message::Outside(Outside::Show));
    let janela = app.main_window().unwrap();
    assert!(!pede(&mut app), "reabrir já pediu");
    let _ = update(&mut app, Message::WindowClosed(janela));
    assert!(pede(&mut app));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_hud_recebe_o_passo_o_monitor_e_o_lugar() {
    let (app, palco, dir) = app_jogando("hud-retrato");
    let visto = palco.visto().expect("jogando a campanha, o HUD aparece");
    assert_eq!(visto.monitor, "DP-1");
    assert_eq!(visto.place, HudFrame::place_for(app.overlays.screen, &app.config.hud));
    assert!(!visto.snap.step_title.is_empty());
    assert!(!visto.snap.clicks_blocked);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_hud_espera_saber_o_monitor_mas_nao_para_sempre() {
    assert!(waiting_for_place(true, false, 0));
    assert!(!waiting_for_place(true, true, 0), "já se sabe");
    assert!(!waiting_for_place(false, false, 0), "ninguém vai responder");
    assert!(!waiting_for_place(true, false, PLACE_GRACE), "o prazo acabou");
}

/// Só o que muda atravessa: HUD parado não redesenha por cima do jogo.
#[test]
fn retrato_igual_nao_e_mandado_de_novo() {
    let (mut app, palco, dir) = app_jogando("hud-parado");
    for _ in 0..8 {
        app.sync_hud();
    }
    assert_eq!(palco.mandados().len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_hud_some_quando_o_jogo_sai_da_frente_e_volta_com_ele() {
    let (mut app, palco, dir) = app_jogando("hud-foco");
    app.game.foreground.poe_focused = false;
    app.sync_hud();
    assert!(palco.visto().is_none());
    app.game.foreground.poe_focused = true;
    app.sync_hud();
    assert!(palco.visto().is_some());
    // Sem conseguir ler o log o app não sabe onde o personagem está.
    app.game.state.status = LogStatus::Error;
    app.sync_hud();
    assert!(palco.visto().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn os_botoes_do_hud_andam_no_guia_e_o_hud_mostra_o_passo_novo() {
    let (mut app, palco, dir) = app_jogando("hud-botoes");
    let primeiro = palco.visto().unwrap().snap.step_title;
    pelo_hud(&mut app, HudCommand::Next);
    let segundo = palco.visto().unwrap().snap;
    assert_ne!(segundo.step_title, primeiro);
    assert!(segundo.has_prev);
    pelo_hud(&mut app, HudCommand::Prev);
    assert_eq!(palco.visto().unwrap().snap.step_title, primeiro);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fechar_o_hud_desliga_a_chave_e_o_atalho_liga_de_novo() {
    let (mut app, palco, dir) = app_jogando("hud-fecha");
    pelo_hud(&mut app, HudCommand::Close);
    assert!(palco.visto().is_none());
    assert!(!gravado(&app).hud.enabled, "a escolha vai para o arquivo");
    let _ = update(&mut app, Message::Outside(Outside::ToggleHud));
    assert!(palco.visto().is_some());
    assert!(gravado(&app).hud.enabled);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ver_a_rota_abre_a_janela_na_campanha() {
    let (mut app, _, dir) = app_jogando("hud-rota");
    app.window.visible = false;
    assert_eq!(app.tab, Tab::Settings);
    pelo_hud(&mut app, HudCommand::OpenRoute);
    assert_eq!(app.tab, Tab::Campaign);
    assert!(app.window.visible);
    assert!(app.main_window().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// As chaves que vão para o arquivo são as que o app em Electron lê (`pos`, `posH`, `posV`).
#[test]
fn a_posicao_arrastada_vai_para_o_arquivo_e_o_retrato_a_devolve() {
    let (mut app, palco, dir) = app_jogando("hud-posicao");
    let (width, height) = overlay::hud_size(app.overlays.screen, 1.0);
    let lugar = overlay::Rect { x: 100, y: 300, width, height };
    let _ = update(&mut app, Message::Outside(Outside::Overlay(overlays::Event::Moved(lugar))));
    let hud = &app.store.read().unwrap()["hud"];
    assert_eq!(hud["pos"]["x"], 100);
    assert_eq!(hud["pos"]["y"], 300);
    assert_eq!(hud["posH"], height);
    assert_eq!(hud["posV"], 3);
    assert_eq!(palco.visto().unwrap().place, lugar, "é a confirmação que o processo espera");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_hud_perdido_abre_de_novo_no_proximo_pulso() {
    let (mut app, palco, dir) = app_jogando("hud-perdido");
    let _ = update(&mut app, Message::Outside(Outside::Overlay(overlays::Event::Lost)));
    assert_eq!(palco.mandados().len(), 1, "não na hora: sem monitor, viraria um laço sem freio");
    app.sync_hud();
    assert_eq!(palco.mandados().len(), 2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O retrato que não chegou é mandado de novo: o HUD volta sozinho quando o castigo acaba.
#[test]
fn o_que_nao_foi_entregue_e_tentado_no_proximo_pulso() {
    let (mut app, _, dir) = app_jogando("hud-castigo");
    let tentativas = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    app.overlays.process = Some(Box::new(Castigo(tentativas.clone())));
    app.overlays.hud_sent = None;
    for _ in 0..3 {
        app.sync_hud();
    }
    assert_eq!(tentativas.load(std::sync::atomic::Ordering::Relaxed), 3);
    assert!(app.overlays.hud_sent.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sem_clique_o_hud_avisa_que_o_clique_nao_chega() {
    let (mut app, palco, dir) = app_jogando("hud-cheia");
    app.game.place = Some(GamePlace { monitor: "DP-1".into(), screen: app.overlays.screen, clicks_blocked: true });
    app.sync_hud();
    assert!(palco.visto().unwrap().snap.clicks_blocked);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_idioma_novo_chega_ao_hud_na_hora() {
    let (mut app, palco, dir) = app_jogando("hud-idioma");
    let antes = palco.visto().unwrap().snap.progress;
    ajuste(&mut app, settings::Message::SetLang(UiLang::En));
    assert_ne!(palco.visto().unwrap().snap.progress, antes);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sair_fecha_os_overlays_e_nada_mais_aparece() {
    let (mut app, palco, dir) = app_jogando("hud-sair");
    let _ = update(&mut app, Message::Outside(Outside::Quit));
    assert!(palco.visto().is_none());
    assert!(app.overlays.process.is_none());
    assert!(app.hud_frame().is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Toda ação importante do HUD existe também como atalho: em tela cheia é o único jeito.
#[test]
fn os_atalhos_do_compositor_fazem_o_que_os_botoes_fazem() {
    use overlays::Event::Command;
    for (id, esperado) in [
        ("prev", Outside::Overlay(Command(HudCommand::Prev))),
        ("next", Outside::Overlay(Command(HudCommand::Next))),
        ("pause", Outside::Overlay(Command(HudCommand::Pause))),
        ("toggleHud", Outside::ToggleHud),
        ("omnikey", Outside::Omnikey),
        ("hideout", Outside::Hideout),
        ("macroMenu", Outside::MacroMenu),
        ("regexMenu", Outside::RegexMenu),
        ("macro1", Outside::Macro(0)),
        ("macro9", Outside::Macro(8)),
        ("itemWiki", Outside::Item(ItemLink::Wiki)),
        ("itemDb", Outside::Item(ItemLink::Db)),
        ("itemMods", Outside::Item(ItemLink::Mods)),
        ("itemCraft", Outside::Item(ItemLink::Craft)),
        ("priceCheck", Outside::PriceCheck),
        ("priceLocked", Outside::PriceLocked),
        ("pobCompare", Outside::PobCompare),
        ("followBuild", Outside::FollowBuild),
    ] {
        assert_eq!(Outside::from_action(id), Some(esperado), "{id}");
    }
    // Um nome estranho não faz nada.
    for id in ["", "quit", "show", "macro", "macro0", "macro10", "macro-1", "macrox"] {
        assert_eq!(Outside::from_action(id), None, "{id}");
    }
}

fn gravado(app: &App) -> AppConfig {
    serde_json::from_value(app.store.read().expect("config gravada")).expect("config válida")
}

#[test]
fn trocar_o_idioma_grava_e_traduz_os_nomes_prontos() {
    let (mut app, dir) = app_de_teste("idioma");
    assert_eq!(app.dict.t("nav.campaign"), "Campanha");

    ajuste(&mut app, settings::Message::SetLang(UiLang::En));

    assert_eq!(app.config.ui.lang, UiLang::En);
    assert_eq!(app.dict.t("nav.campaign"), "Campaign");
    let em_disco = gravado(&app);
    assert_eq!(em_disco.ui.lang, UiLang::En, "o idioma tem de ir para o arquivo");
    let labels: Vec<_> = em_disco.macros.items.iter().map(|m| m.label.as_str()).collect();
    assert!(labels.contains(&"Exit to character select"), "{labels:?}");
    assert!(em_disco.regex.saved.iter().all(|s| s.category == "Vendor"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn os_ajustes_da_fase_1_vao_para_o_arquivo() {
    let (mut app, dir) = app_de_teste("ajustes");

    ajuste(&mut app, settings::Message::SetAppScale(1.25));
    ajuste(&mut app, settings::Message::SetStartMinimized(false));
    ajuste(&mut app, settings::Message::SetEscMenu(false));
    ajuste(&mut app, settings::Message::SetGameNames(GameNames::Pt));

    let em_disco = gravado(&app);
    assert_eq!(em_disco.ui.app_scale, Some(1.25));
    assert!(!em_disco.window.start_minimized);
    assert!(!em_disco.window.esc_menu);
    assert_eq!(em_disco.ui.game_names, GameNames::Pt);
    // Escolher o idioma do jogo à mão desliga a detecção automática, como no app em Electron.
    assert_eq!(em_disco.ui.game_names_manual, Some(true));

    let _ = std::fs::remove_dir_all(&dir);
}

/// Guias saiu do cabeçalho em 02/12/2026, sem sumir do app: abre por dentro e guarda o que guardava. Builds saiu junto,
/// voltou em 10/12/2026 (com a "Minha build", aba própria como no `upstream`, logo antes dela) e saiu de novo em
/// 18/12/2026. Em 10/12/2026 a Regex saiu do cabeçalho para dentro das Ferramentas, e em 18/12/2026 o PoB2 foi
/// para dentro da Minha build.
#[test]
fn guias_e_builds_ficam_fora_do_cabecalho() {
    assert_eq!(
        Tab::NAV,
        [Tab::Campaign, Tab::Maps, Tab::MyBuild, Tab::Craft, Tab::Economy, Tab::Tools],
        "Minha build depois de Mapas; o Craft depois dela; o PoB2 mora dentro da Minha build"
    );
    assert_eq!(Tab::HIDDEN, [Tab::Guides, Tab::Builds]);
    assert_eq!(Tab::Pob.header(), Tab::MyBuild, "o atalho do comparador acende a Minha build");
    assert!(Tab::NAV.iter().all(|tab| tab.header() == *tab));
    assert!(!Tab::catalog_shown(), "a Minha build não leva à aba Builds escondida");
    assert!(Tab::HIDDEN.iter().all(|tab| !Tab::NAV.contains(tab)));
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for tab in Tab::HIDDEN {
            assert!(dict.has(tab.label_key()), "a aba oculta guarda o nome para quando voltar");
        }
    }

    let (mut app, dir) = app_de_teste("abas-ocultas");
    for tab in Tab::HIDDEN {
        let _ = update(&mut app, Message::Go(tab));
        assert_eq!(app.tab, tab, "por dentro, a aba ainda abre");
        let _ = main_view(&app);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A "Minha build" e a aba Builds conversam: o "Escolher na aba Builds" vai para o catálogo, o "Seguir" de uma build do
/// catálogo vai para a Minha build (e pede a build ao site, fora da thread da interface), e o "Ajustes" volta para ela.
/// Com a aba Builds escondida (18/12/2026), o botão não aparece, mas o caminho fica pronto para quando ela voltar.
#[test]
fn minha_build_e_builds_levam_uma_a_outra() {
    let (mut app, dir) = app_de_teste("minha-build");
    let _ = update(&mut app, Message::Go(Tab::MyBuild));
    assert_eq!(app.tab, Tab::MyBuild);
    let _ = main_view(&app);
    let _ = update(&mut app, Message::Mine(mine::Message::Library));
    assert_eq!(app.tab, Tab::Builds, "o convite leva ao catálogo");
    let _ = main_view(&app);

    // A build do catálogo já seguida: o "Seguir" (que diz "Seguindo") só leva à Minha build, sem pedir nada ao site (o
    // teste não sai para a rede).
    let catalog = gde_core::builds::Catalog::load();
    let url = catalog.builds.iter().find_map(builds::follow_url).expect("há uma build que o Guia sabe seguir").to_owned();
    let source = gde_core::follow::Source { kind: gde_core::follow::SourceKind::Maxroll, url: url.clone() };
    let xml = include_str!("../../examples/dados/build-exemplo.xml");
    app.config.follow.active_id = app.my_build.import(xml, source, None, 1.0).expect("a build de exemplo entra");
    let _ = update(&mut app, Message::Builds(builds::Message::Follow(url)));
    assert_eq!(app.tab, Tab::MyBuild, "o Seguir leva à Minha build");
    assert!(!app.mine.is_busy(), "já seguida: não busca de novo");
    let _ = main_view(&app);
    let _ = update(&mut app, Message::Builds(builds::Message::Follow("https://mobalytics.gg/poe-2/builds/x".into())));

    let _ = update(&mut app, Message::Mine(mine::Message::Settings));
    assert_eq!(app.tab, Tab::Settings);
    let _ = update(&mut app, Message::Settings(settings::Message::Back));
    assert_eq!(app.tab, Tab::MyBuild, "o Voltar das Configurações volta à Minha build");
    let _ = std::fs::remove_dir_all(&dir);
}

/// As três subabas da Minha build (18/12/2026) usam a mesma build: a seguida do PoB2 é a das contas; a colada, pelo XML
/// guardado; a do planner não tem arquivo, e as contas pedem uma. Daí, os caminhos entre as subabas.
#[test]
fn as_subabas_da_minha_build_usam_a_build_seguida() {
    let (mut app, dir) = app_de_teste("subabas-da-build");
    let xml = include_str!("../../examples/dados/build-exemplo.xml");
    let pasta = dir.join("pob");
    let salvas = pasta.join("userdata/Path of Building (PoE2)/Builds");
    std::fs::create_dir_all(&salvas).unwrap();
    std::fs::write(pasta.join("Launch.lua"), "-- PoB2").unwrap();
    for nome in ["Antiga", "Nova"] {
        std::fs::write(salvas.join(format!("{nome}.xml")), xml).unwrap();
    }
    app.config.pob.pob_path = pasta.display().to_string();
    let _ = update(&mut app, Message::Go(Tab::MyBuild));
    assert_eq!(app.pob.compare.builds().len(), 2);
    let da_lista = |app: &App, nome: &str| app.pob.compare.builds().iter().find(|b| b.path.ends_with(format!("{nome}.xml"))).unwrap().path.clone();

    // Seguir a da pasta do PoB2: é ela nas contas, e a config guarda para quando nenhuma for seguida.
    let antiga = da_lista(&app, "Antiga");
    let _ = update(&mut app, Message::Mine(mine::Message::PickFile(antiga.clone())));
    assert_eq!(app.pob.compare.build_path(), Some(antiga.as_path()));
    assert_eq!(app.config.pob.build_path, antiga.to_string_lossy());
    assert!(app.pob.compare.own_build());
    let primeira = app.config.follow.active_id.clone();
    let nova = da_lista(&app, "Nova");
    let _ = update(&mut app, Message::Mine(mine::Message::PickFile(nova.clone())));
    assert_eq!(app.pob.compare.build_path(), Some(nova.as_path()));
    // De novo a primeira: a guardada volta, sem duplicar.
    let _ = update(&mut app, Message::Mine(mine::Message::PickFile(antiga.clone())));
    assert_eq!((app.config.follow.active_id.as_str(), app.my_build.saved.len()), (primeira.as_str(), 2));

    // A colada: o PoB2 abre o XML que o Guia guardou.
    let fonte = |kind, url: &str| gde_core::follow::Source { kind, url: url.into() };
    let colada = app.my_build.import(xml, fonte(gde_core::follow::SourceKind::Paste, ""), None, 5.0).unwrap();
    let _ = update(&mut app, Message::Mine(mine::Message::Follow(colada.clone())));
    let guardado = app.my_build.pob_file(app.my_build.get(&colada).unwrap()).expect("o XML da colada");
    assert_eq!(app.pob.compare.build_path(), Some(guardado.as_path()));

    // A do planner não tem arquivo do PoB2 (aqui, sem o XML que o teste guardou): as contas pedem uma build, e a escolhida
    // vale para elas.
    let planner = fonte(gde_core::follow::SourceKind::Maxroll, "https://maxroll.gg/poe2/planner/x");
    let planner = app.my_build.import(xml, planner, None, 6.0).unwrap();
    std::fs::remove_file(app.my_build.pob_file(app.my_build.get(&planner).unwrap()).unwrap()).unwrap();
    let _ = update(&mut app, Message::Mine(mine::Message::Follow(planner)));
    assert!(app.pob.compare.build_path().is_none() && app.config.pob.build_path.is_empty());
    let _ = update(&mut app, Message::Mine(mine::Message::Open(Some(pob::Sub::Compare))));
    assert_eq!((app.tab, app.pob.sub()), (Tab::Pob, pob::Sub::Compare));
    let _ = main_view(&app);
    let escolhe = pob::Message::Compare(pob::compare::Message::PickBuild(nova.clone()));
    let _ = update(&mut app, Message::Mine(mine::Message::Pob(escolhe)));
    assert_eq!(app.pob.compare.build_path(), Some(nova.as_path()));
    assert!(!app.pob.compare.own_build(), "a das contas não é a seguida");
    let _ = main_view(&app);

    // De um item das Etapas à busca, e ao Comparar com o slot à espera; e do Comparar de volta ao item.
    let _ = update(&mut app, Message::Go(Tab::MyBuild));
    let _ = update(&mut app, Message::Mine(mine::Message::Upgrade("Ring 1".into())));
    assert_eq!((app.tab, app.pob.sub()), (Tab::Pob, pob::Sub::Upgrade));
    let _ = update(&mut app, Message::Mine(mine::Message::TestHere("Ring 2".into())));
    assert_eq!((app.tab, app.pob.sub()), (Tab::Pob, pob::Sub::Compare));
    let _ = update(&mut app, Message::Pob(pob::Message::Compare(pob::compare::Message::Stage("Ring 2".into()))));
    assert_eq!(app.tab, Tab::MyBuild);
    let _ = main_view(&app);

    // Parar de seguir no Comparar volta ao convite, e as contas voltam à build da config.
    let _ = update(&mut app, Message::Mine(mine::Message::Open(Some(pob::Sub::Compare))));
    let _ = update(&mut app, Message::Mine(mine::Message::Unfollow));
    let _ = update(&mut app, Message::Mine(mine::Message::Unfollow));
    assert_eq!(app.tab, Tab::MyBuild);
    assert!(app.config.follow.active_id.is_empty());
    assert_eq!(app.pob.compare.build_path(), Some(nova.as_path()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A bancada de Craft virou aba própria em 02/12/2026: saiu das Ferramentas, pede as cotações do gasto ao abrir
/// (e de novo só quando elas passam de 30 min), e o Esc e o Ctrl+Z só valem com ela aberta.
#[test]
fn o_craft_e_uma_aba_propria() {
    let (mut app, dir) = app_de_teste("craft-aba");
    assert!(Tab::NAV.contains(&Tab::Craft));
    assert!(tools::Tab::ALL.iter().all(|tab| !tab.label_key().contains("craft")), "saiu das Ferramentas");
    for lang in UiLang::ALL {
        assert_eq!(Dictionary::new(lang).t("nav.craft"), "Craft");
    }

    let _ = update(&mut app, Message::Go(Tab::Craft));
    assert_eq!(app.tab, Tab::Craft);
    assert!(!app.craft.wants_prices(Instant::now(), true), "a primeira abertura já pediu as cotações");
    let _ = update(&mut app, Message::Craft(craft::Message::Pick("alchemy".into())));
    let _ = update(&mut app, Message::Craft(craft::Message::Apply));
    assert_eq!(app.craft.steps(), 1);

    let _ = update(&mut app, Message::Go(Tab::Maps));
    let _ = update(&mut app, Message::CraftKey(craft::Key::Undo));
    assert_eq!(app.craft.steps(), 1, "com outra aba aberta, o Ctrl+Z não mexe na bancada");
    let _ = update(&mut app, Message::Go(Tab::Craft));
    let _ = update(&mut app, Message::CraftKey(craft::Key::Undo));
    assert_eq!(app.craft.steps(), 0);
    let _ = main_view(&app);

    let _ = std::fs::remove_dir_all(&dir);
}

/// A Ajuda leva aos atalhos, e a tecla capturada e o modo dos atalhos vão para o arquivo.
#[test]
fn as_configuracoes_levam_aos_ajustes_e_gravam_os_atalhos() {
    let (mut app, dir) = app_de_teste("configuracoes-5c");

    ajuste(&mut app, settings::Message::Help(true));
    assert!(app.settings.help_open());
    ajuste(&mut app, settings::Message::HelpCustomize);
    assert_eq!((app.tab, app.settings.section()), (Tab::Settings, settings::Section::Hotkeys));
    assert!(!app.settings.help_open());

    ajuste(&mut app, settings::Message::Arm("hideout"));
    let f9 = settings::KeyPress { key: "F9".into(), ctrl: false, alt: false, shift: false };
    ajuste(&mut app, settings::Message::Key(f9));
    let antes = gde_platform::hotkey_setup::chosen_mode(&gravado(&app));
    ajuste(&mut app, settings::Message::SetHotkeyMode(gde_platform::HotkeyMode::Evdev));
    let em_disco = gravado(&app);
    assert_eq!(em_disco.hotkeys.hideout, "F9");
    // Onde o sistema oferece o modo, ele vai para o disco; onde não oferece, nada muda (no Windows, o modo é sempre
    // o registrado no sistema).
    let oferecido = gde_platform::hotkey_setup::describe(&em_disco)
        .route(gde_platform::HotkeyMode::Evdev)
        .map(|route| route.mode);
    assert_eq!(gde_platform::hotkey_setup::chosen_mode(&em_disco), oferecido.or(antes));

    let _ = std::fs::remove_dir_all(&dir);
}

/// Um ícone de bandeja que só existe.
struct Bandeja;

impl TrayIcon for Bandeja {
    fn set_lang(&self, _: UiLang) {}
    fn set_update(&self, _: Option<gde_platform::platform::TrayUpdate>) {}
}

/// O app com a janela principal à vista e o ícone na bandeja.
fn app_com_janela(name: &str) -> (App, window::Id, std::path::PathBuf) {
    let (mut app, dir) = app_de_teste(name);
    app.tray = Some(Box::new(Bandeja));
    let janela = window::Id::unique();
    app.window.ids.insert(janela);
    let _ = update(&mut app, Message::Focus(janela, true));
    (app, janela, dir)
}

/// O pedido do autor: o X fecha a janela e o Guia continua em segundo plano. Só o "Sair" encerra.
#[test]
fn o_x_fecha_a_janela_e_o_guia_continua() {
    let (mut app, _, dir) = app_com_janela("x");
    let tarefa = update(&mut app, Message::HideToTray);
    // No Windows vai junto a pergunta de onde a janela estava.
    assert!(tarefa.units() >= 1, "fechar a janela é um pedido de verdade");
    assert!(app.window.ids.is_empty(), "não sobra janela");
    assert!(!app.window.visible && !app.window.focused);
    assert!(!app.quitting, "e o app não encerra");

    // Em segundo plano ele segue vivo: lê o log, conta o tempo e mostra o HUD.
    let _ = update(&mut app, Message::Pulse);
    assert!(!app.quitting);

    let _ = update(&mut app, Message::Outside(Outside::Quit));
    assert!(app.quitting, "quem encerra é o Sair da bandeja");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O HUD é de outro processo: fechar a janela não mexe nele.
#[test]
fn o_hud_continua_com_a_janela_fechada() {
    let (mut app, palco, dir) = app_jogando("x-hud");
    app.tray = Some(Box::new(Bandeja));
    app.window.ids.insert(window::Id::unique());
    let _ = update(&mut app, Message::HideToTray);
    app.sync_hud();
    assert!(palco.visto().is_some(), "fechar a janela não fecha o HUD");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sem ícone na bandeja não haveria como voltar nem como sair.
#[test]
fn sem_bandeja_o_x_encerra() {
    let (mut app, _, dir) = app_com_janela("x-sem-bandeja");
    app.tray = None;
    let _ = update(&mut app, Message::HideToTray);
    assert!(app.quitting);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_janela_volta_do_tamanho_que_estava() {
    let (mut app, primeira, dir) = app_com_janela("x-tamanho");
    let deixou = Size::new(1500.0, 900.0);
    let _ = update(&mut app, Message::Resized(deixou));
    // O sistema confirma que ela não está maximizada (a pergunta que o `Resized` faz).
    let _ = update(&mut app, Message::Maximized(false));
    // Uma janela se fechando pode avisar tamanho zero.
    let _ = update(&mut app, Message::Resized(Size::ZERO));
    let _ = update(&mut app, Message::HideToTray);
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert_ne!(app.main_window().unwrap(), primeira, "é outra janela");
    assert_eq!(main_window_settings(&app.config, app.window.size).size, deixou);
    assert_eq!(app.main_settings().size, deixou, "e é com ele que ela abre");
    // Nunca menor que o mínimo, e de fábrica o tamanho de sempre.
    let min = main_window_settings(&app.config, Some(Size::new(10.0, 10.0)));
    assert_eq!(Some(min.size), min.min_size);
    assert_eq!(main_window_settings(&app.config, None).size, WINDOW_SIZE * (1.0 / 1.1));
    let _ = std::fs::remove_dir_all(&dir);
}

/// O defeito: maximizar (ou crescer a janela até o tamanho da tela), fechar e abrir de novo trazia a janela do tamanho
/// da tela, mas sem maximizar e um pouco abaixo e à direita, passando da borda. Agora o tamanho de maximizada não
/// conta, e a janela que fechou maximizada volta maximizada.
#[test]
fn maximizar_nao_troca_o_tamanho_de_voltar_e_a_janela_volta_maximizada() {
    let (mut app, _, dir) = app_com_janela("x-maximizada");
    let deixou = Size::new(1500.0, 900.0);
    let _ = update(&mut app, Message::Resized(deixou));
    let _ = update(&mut app, Message::Maximized(false));
    // Maximizando, o sistema diz o tamanho novo antes de dizer que maximizou.
    let _ = update(&mut app, Message::Resized(Size::new(2560.0, 1400.0)));
    let _ = update(&mut app, Message::Maximized(true));
    assert_eq!(app.window.size, Some(deixou), "o tamanho da tela não é o de voltar");

    let _ = update(&mut app, Message::HideToTray);
    let _ = update(&mut app, Message::Outside(Outside::Show));
    let nova = app.main_settings();
    assert_eq!(nova.size, deixou);
    assert!(nova.maximized && nova.visible, "fechou maximizada, abre maximizada");
    assert!(!app.window.maximized, "quem diz que ela maximizou é o sistema, pelo `Resized`");

    // Voltando ao tamanho de antes, o sistema diz os dois; daí em diante ela abre comum.
    let _ = update(&mut app, Message::Resized(Size::new(2560.0, 1400.0)));
    let _ = update(&mut app, Message::Maximized(true));
    let _ = update(&mut app, Message::Resized(deixou));
    let _ = update(&mut app, Message::Maximized(false));
    let _ = update(&mut app, Message::HideToTray);
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert!(!app.main_settings().maximized);
    assert_eq!(app.main_settings().size, deixou);
    let _ = std::fs::remove_dir_all(&dir);
}

/// No Windows a janela volta ao lugar onde estava: o sistema diz onde, antes de ela fechar; a nova nasce escondida, vai
/// para lá, maximiza se a anterior estava maximizada e só então aparece.
#[test]
fn com_o_lugar_guardado_a_janela_nasce_escondida_e_vai_para_la() {
    let (mut app, _, dir) = app_com_janela("x-lugar");
    let _ = update(&mut app, Message::Maximized(true));
    let _ = update(&mut app, Message::HideToTray);
    // Fora do Windows ninguém diz onde ela estava: nada muda.
    let _ = update(&mut app, Message::Placed(None));
    assert_eq!(app.window.placement, None);
    let lugar = machine::Placement { x: 1940, y: 80, width: 1320, height: 820 };
    let _ = update(&mut app, Message::Placed(Some(lugar)));

    let _ = update(&mut app, Message::Outside(Outside::Show));
    let nova = app.main_window().unwrap();
    let ajustes = app.main_settings();
    assert!(!ajustes.visible, "nasce escondida, para não pular de lugar à vista");
    assert!(!ajustes.maximized, "maximiza depois de ir para o monitor de antes");
    assert_eq!(app.window.placing, Some((nova, lugar)));

    // Ir para o lugar, maximizar e aparecer vêm antes do foco e da medida.
    let sem_lugar = {
        let (mut outro, outra, dir_outro) = app_com_janela("x-lugar-sem");
        let tarefas = update(&mut outro, Message::Opened(outra)).units();
        let _ = std::fs::remove_dir_all(&dir_outro);
        tarefas
    };
    assert!(update(&mut app, Message::Opened(nova)).units() > sem_lugar);
    assert_eq!(app.window.placing, None, "uma vez só");
    assert_eq!(app.window.placement, Some(lugar), "e fica guardado para a próxima");
    let _ = std::fs::remove_dir_all(&dir);
}

/// As bordas de puxar: pegar uma é um pedido ao sistema, e mudar de tamanho pergunta se a janela ficou
/// maximizada, que é quando elas somem. Escondida na bandeja maximizada, a janela nova nasce maximizada, mas as bordas só
/// somem quando o sistema disser que ela maximizou.
#[test]
fn as_bordas_de_puxar_somem_so_com_a_janela_maximizada() {
    let (mut sem_janela, dir_vazio) = app_de_teste("x-bordas-sem-janela");
    assert_eq!(update(&mut sem_janela, Message::ResizeWindow(window::Direction::East)).units(), 0);
    let _ = std::fs::remove_dir_all(&dir_vazio);

    let (mut app, _, dir) = app_com_janela("x-bordas");
    assert_eq!(update(&mut app, Message::ResizeWindow(window::Direction::SouthEast)).units(), 1);
    assert_eq!(update(&mut app, Message::Resized(Size::new(1500.0, 900.0))).units(), 1, "pergunta se maximizou");
    assert!(!app.window.maximized);
    let _ = update(&mut app, Message::Maximized(true));
    assert!(app.window.maximized);
    let _ = update(&mut app, Message::Maximized(false));
    assert!(!app.window.maximized);

    // O botão de maximizar só pede; quem diz como a janela ficou é o sistema, pelo `Resized`.
    assert_eq!(update(&mut app, Message::ToggleMaximize).units(), 1);
    assert!(!app.window.maximized, "o pedido sozinho não maximiza");

    let _ = update(&mut app, Message::Maximized(true));
    let _ = update(&mut app, Message::HideToTray);
    assert_eq!(update(&mut app, Message::ToggleMaximize).units(), 0, "sem janela, nada a pedir");
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert!(!app.window.maximized, "a janela nova espera o sistema dizer que maximizou");
    assert!(app.main_settings().maximized, "mas nasce maximizada, como a anterior");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O aviso de que a janela velha fechou chega depois: não pode mexer na nova.
#[test]
fn o_aviso_atrasado_da_janela_velha_nao_mexe_na_nova() {
    let (mut app, primeira, dir) = app_com_janela("x-atrasado");
    let _ = update(&mut app, Message::HideToTray);
    let _ = update(&mut app, Message::Outside(Outside::Show));
    let segunda = app.main_window().unwrap();
    let _ = update(&mut app, Message::WindowClosed(primeira));
    let _ = update(&mut app, Message::Focus(primeira, true));
    assert_eq!(app.main_window(), Some(segunda));
    assert!(app.window.visible);
    assert!(!app.window.focused, "o foco da janela velha não é o da nova");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Fechada antes de terminar de nascer, a janela não pode aparecer depois sem dono (dois cliques
/// rápidos no ícone deixavam uma na tela).
#[test]
fn a_janela_que_nasce_indesejada_e_fechada() {
    let (mut app, _, dir) = app_com_janela("x-nascendo");
    let _ = update(&mut app, Message::HideToTray);
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    let nascendo = app.main_window().unwrap();
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    assert!(app.window.ids.is_empty());

    // Só agora ela termina de abrir: um pedido sai, e é o de fechá-la.
    assert_eq!(update(&mut app, Message::Opened(nascendo)).units(), 1);
    assert!(app.window.ids.is_empty() && !app.window.visible);

    // A desejada é posta em foco e medida.
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    let desejada = app.main_window().unwrap();
    assert_eq!(update(&mut app, Message::Opened(desejada)).units(), 3);
    assert_eq!(app.main_window(), Some(desejada));
    let _ = std::fs::remove_dir_all(&dir);
}

/// No Wayland não dá para trazer uma janela para a frente: abre-se outra.
#[test]
fn abrir_o_guia_traz_a_janela_que_esta_atras_do_jogo() {
    let (mut app, primeira, dir) = app_com_janela("x-atras");
    let _ = update(&mut app, Message::Focus(primeira, false));
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert_ne!(app.main_window().unwrap(), primeira);
    assert_eq!(app.window.ids.len(), 1, "a velha saiu do mapa");

    // Já na frente, não há o que fazer.
    let segunda = app.main_window().unwrap();
    let _ = update(&mut app, Message::Focus(segunda, true));
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert_eq!(app.main_window(), Some(segunda));

    // Onde o sistema deixa, a mesma janela vem para a frente.
    app.window.can_raise = true;
    let _ = update(&mut app, Message::Focus(segunda, false));
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert_eq!(app.main_window(), Some(segunda));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Quem minimizou e clica no ícone quer ver a janela, não escondê-la.
#[test]
fn clicar_no_icone_com_a_janela_minimizada_mostra() {
    let (mut app, primeira, dir) = app_com_janela("x-minimizada");
    let _ = update(&mut app, Message::Minimize);
    let _ = update(&mut app, Message::Focus(primeira, false));
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    assert!(app.window.visible);
    assert_ne!(app.main_window().expect("uma janela à vista"), primeira);
    assert!(!app.window.minimized);

    // Trazida de volta pela barra do sistema, o clique volta a esconder.
    let atual = app.main_window().unwrap();
    let _ = update(&mut app, Message::Minimize);
    let _ = update(&mut app, Message::Focus(atual, true));
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    assert!(!app.window.visible);
    assert!(app.window.ids.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_bandeja_mostra_e_esconde_a_janela() {
    let (mut app, _, dir) = app_com_janela("bandeja");
    assert!(app.window.visible);
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    assert!(!app.window.visible, "clicar no ícone com a janela à vista esconde");
    let _ = update(&mut app, Message::Outside(Outside::Toggle));
    assert!(app.window.visible, "clicar de novo mostra");
    let _ = update(&mut app, Message::HideToTray);
    assert!(!app.window.visible, "fechar no X fecha só a janela");
    let _ = update(&mut app, Message::Outside(Outside::Show));
    assert!(app.window.visible, "a 2ª abertura do app manda mostrar");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Com o `daemon` o app **nunca** termina sozinho: fechar a última janela não encerra o
/// processo. Então toda saída tem de passar pelo [`App::quit`], e é isto que este teste cobra,
/// percorrendo todos os pedidos de fora: o que diz encerrar encerra (devolve o `iced::exit()`,
/// que é uma unidade de trabalho, e marca o app como saindo), e o que não diz deixa o app vivo.
///
/// A saída do Windows, quando ele entrar, também: o `match` de [`Outside::quits`] não compila sem
/// classificá-la, e aí ela cai aqui.
#[test]
fn toda_saida_passa_pelo_exit() {
    for pedido in Outside::ALL {
        let (mut app, dir) = app_de_teste(&format!("saida-{pedido:?}"));
        let tarefa = update(&mut app, Message::Outside(pedido.clone()));

        assert_eq!(app.quitting, pedido.quits(), "{pedido:?}: classificação e efeito divergem");
        if pedido.quits() {
            assert_eq!(tarefa.units(), 1, "{pedido:?}: a saída tem de devolver o iced::exit()");
            assert!(!app.window.visible, "quem está saindo não fica 'à vista'");
            // E, depois do pedido de saída, mostrar não abre janela nenhuma.
            let _ = update(&mut app, Message::Outside(Outside::Show));
            assert!(app.window.ids.is_empty(), "nada de abrir janela depois do Sair");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// O "Sair" no instante em que uma janela está nascendo espera ela nascer: antes disso o iced entra em pânico.
#[test]
fn com_uma_janela_nascendo_o_sair_espera() {
    let (mut app, dir) = app_de_teste("sair-nascendo");
    let _ = update(&mut app, Message::Outside(Outside::Show));
    let (id, _) = app.window.opening.expect("a janela está nascendo");
    let tarefa = update(&mut app, Message::Outside(Outside::Quit));
    assert!(app.quitting);
    assert_eq!(tarefa.units(), 0, "ainda não sai");
    assert_eq!(update(&mut app, Message::Pulse).units(), 0, "nem no pulso");
    let outra = window::Id::unique();
    assert_eq!(update(&mut app, Message::Opened(outra)).units(), 0, "não era esta");
    assert_eq!(update(&mut app, Message::Opened(id)).units(), 1, "nasceu: sai");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A janela que não nasce (o compositor a recusou, ou demorou demais) não prende o app para sempre.
#[test]
fn a_janela_que_nao_nasce_nao_prende_a_saida() {
    let (mut app, dir) = app_de_teste("sair-sem-nascer");
    let id = window::Id::unique();
    app.window.opening = Some((id, Instant::now()));
    assert_eq!(update(&mut app, Message::Outside(Outside::Quit)).units(), 0);
    assert_eq!(update(&mut app, Message::WindowClosed(id)).units(), 1, "fechou antes de nascer");

    let (mut app, outro) = app_de_teste("sair-prazo");
    app.window.opening = Some((id, Instant::now().checked_sub(BIRTH).unwrap()));
    assert_eq!(update(&mut app, Message::Outside(Outside::Quit)).units(), 1, "o prazo já passou");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&outro);
}

/// O `iced::exit()` mora em um lugar só: o [`App::leave`]. Um caminho de saída novo que chame o
/// `exit()` por fora dele escapa do teste de cima, e aí a saída volta a ser combinada em vários
/// lugares — que é exatamente o que não pode com o `daemon`.
///
/// Conta só as linhas que **são** a chamada, então comentário e doc não entram. Lê todos os arquivos de `app/`, para
/// que um arquivo novo não fique de fora.
#[test]
fn o_iced_exit_mora_em_um_lugar_so() {
    let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/app");
    let fontes: Vec<String> = std::fs::read_dir(&pasta)
        .expect("a pasta do app")
        .map(|entrada| std::fs::read_to_string(entrada.expect("um arquivo").path()).expect("texto"))
        .collect();
    assert!(fontes.len() > 1, "a pasta tem os arquivos do app");
    let chamadas = fontes.iter().flat_map(|fonte| fonte.lines()).filter(|linha| linha.trim() == "iced::exit()").count();
    assert_eq!(chamadas, 1, "o iced::exit() só pode estar no App::leave");
}

/// A janela principal segue a "Escala da interface" do jogador. Os overlays têm o zoom deles no processo deles
/// (a conta da altura da tela, do `gde-core`), e um id que o app não conhece também desenha com a escala do app.
#[test]
fn a_janela_segue_a_escala_da_interface() {
    let (mut app, dir) = app_de_teste("zoom");
    app.config.ui.app_scale = Some(1.25);

    let principal = window::Id::unique();
    app.window.ids.insert(principal);
    assert_eq!(app_scale(&app, principal), 1.25);
    assert_eq!(app_scale(&app, window::Id::unique()), 1.25);

    let _ = std::fs::remove_dir_all(&dir);
}

/// O app em Rust desenha sempre com a placa de vídeo (decisão de 01/12/2026): o ajuste do app em
/// Electron não existe aqui. Mas a escolha do jogador lá é dele — a chave volta intacta.
#[test]
fn o_ajuste_de_placa_de_video_do_outro_app_volta_intacto() {
    let (mut app, dir) = app_de_teste("placa");
    app.config.window.disable_gpu = Some(true);
    ajuste(&mut app, settings::Message::SetEscMenu(false));
    assert_eq!(gravado(&app).window.disable_gpu, Some(true));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Só o foco da janela principal move os enfeites: o de uma janela que o app não conhece (a velha, fechando), não.
#[test]
fn o_movimento_continuo_segue_o_foco_da_janela_principal() {
    use crate::motion::Ambient;
    let (mut app, dir) = app_de_teste("foco");
    let principal = window::Id::unique();
    let outra = window::Id::unique();
    app.window.ids.insert(principal);
    assert_eq!(app.pace().ambient, Ambient::Frozen, "sem foco ainda");

    let _ = update(&mut app, Message::Focus(outra, true));
    assert_eq!(app.pace().ambient, Ambient::Frozen, "o foco de outra janela não mexe a principal");
    let _ = update(&mut app, Message::Focus(principal, true));
    assert_eq!(app.pace().ambient, Ambient::Live);

    // O jogo em foco para tudo, mesmo que o compositor não tenha avisado a perda de foco.
    app.game.foreground = gde_platform::Foreground { available: true, poe_focused: true, ..Default::default() };
    assert_eq!(app.pace().ambient, Ambient::Frozen);
    app.game.foreground = gde_platform::Foreground::default();

    // E janela fechada não fica "em foco" para sempre.
    let _ = update(&mut app, Message::WindowClosed(principal));
    assert!(!app.window.focused);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_ajuste_de_animacoes_vai_para_o_arquivo() {
    use gde_core::config::Motion;
    let (mut app, dir) = app_de_teste("animacoes");
    ajuste(&mut app, settings::Message::SetMotion(Motion::Off));
    assert_eq!(gravado(&app).motion(), Motion::Off);
    assert_eq!(app.pace(), Pace::STILL);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A captura sai igual toda vez: enfeites à vista e parados, qualquer que seja o ajuste.
#[test]
fn no_modo_captura_nada_se_mexe() {
    let (mut app, dir) = app_de_teste("captura");
    app.capture.dir = Some(dir.clone());
    app.window.focused = true;
    assert_eq!(app.pace(), Pace::POSED);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Janela fechada sai do mapa, e mostrar depois **abre outra**. Sem isto o id morto ficaria no
/// mapa e a bandeja não teria mais como trazer o app de volta: o `set_mode` iria para uma
/// janela que não existe, e o jogador ficaria com um Guia rodando sem nenhuma forma de abrir.
#[test]
fn fechar_a_janela_tira_ela_do_mapa_e_a_bandeja_abre_outra() {
    let (mut app, dir) = app_de_teste("fechada");
    let primeira = window::Id::unique();
    app.window.ids.insert(primeira);
    assert_eq!(app.main_window(), Some(primeira));

    let _ = update(&mut app, Message::WindowClosed(primeira));
    assert!(app.window.ids.is_empty(), "a janela fechada sai do mapa");
    assert!(!app.window.visible);

    let _ = update(&mut app, Message::Outside(Outside::Show));
    let segunda = app.main_window().expect("a bandeja abre outra janela");
    assert_ne!(segunda, primeira, "é uma janela nova, não o id morto");
    assert!(app.window.visible);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_escala_de_texto_acompanha_a_largura_da_janela() {
    let (mut app, dir) = app_de_teste("largura");
    let estreita = app.theme;
    let _ = update(&mut app, Message::Resized(Size::new(2400.0, 900.0)));
    assert!(app.theme != estreita, "janela mais larga, texto maior");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_barra_de_estado_mostra_o_que_o_log_contou() {
    let (mut app, dir) = app_de_teste("log");
    // Um `Client.txt` de mentira, no formato que o jogo escreve (CRLF).
    let arquivo = dir.join("Client.txt");
    let linhas = [
        "2026/11/30 21:00:00 1 a [INFO Client 316] : Exilado (Infernalist) is now level 42\r\n",
        "2026/11/30 21:00:01 1 a [DEBUG Client 316] Generating level 12 area \"g1_2\" with seed 7\r\n",
    ];
    std::fs::write(&arquivo, linhas.concat()).unwrap();
    app.config.log.file = Some(arquivo.to_string_lossy().into_owned());

    app.start_watching();

    assert_eq!(app.game.state.status, gde_platform::LogStatus::Ok);
    assert_eq!(app.game.state.character, "Exilado");
    assert_eq!(app.game.state.level, Some(42));
    assert_eq!(app.game.state.area_id.as_deref(), Some("g1_2"));

    let status = system_status(&app);
    assert_eq!(status.log, gde_platform::LogStatus::Ok);
    assert_eq!(status.level, Some(42));
    assert_eq!(status.class_name, "Infernalist");
    // Sem camada de sistema no teste: a barra diz "sem detecção de foco", não "jogo fechado".
    assert!(!status.focus_available);
    assert!(!status.poe_focused);

    // O pulso tem de ser inofensivo sem plataforma, e ler o que o jogo acrescentar.
    let mut texto = std::fs::read_to_string(&arquivo).unwrap();
    texto.push_str("2026/11/30 21:00:02 1 a [INFO Client 316] : Exilado (Infernalist) is now level 43\r\n");
    std::fs::write(&arquivo, texto).unwrap();
    app.pulse();
    assert_eq!(app.game.state.level, Some(43), "o pulso leu o que foi acrescentado");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sem_client_txt_a_barra_avisa_que_nao_achou() {
    let (mut app, dir) = app_de_teste("semlog");
    // Um caminho que não existe **e** nenhuma busca possível: a barra fica em "não encontrado"
    // ou no arquivo de verdade desta máquina, se houver um.
    app.config.log.file = Some(dir.join("nao-existe.txt").to_string_lossy().into_owned());
    app.start_watching();
    assert_ne!(app.game.state.status, gde_platform::LogStatus::Waiting);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn os_estados_da_barra_tem_texto_nos_dois_idiomas() {
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for key in [
            "log.status",
            "log.watching",
            "log.notFound",
            "log.error",
            "level.char",
            "status.game.focused",
            "status.game.open",
            "status.game.closed",
            "status.focus.none",
        ] {
            assert!(dict.has(key), "falta {key} em {}", lang.tag());
        }
    }
}

#[test]
fn toda_aba_tem_nome_nos_dois_idiomas() {
    for lang in UiLang::ALL {
        let dict = Dictionary::new(lang);
        for tab in Tab::NAV.iter().chain([Tab::Settings].iter()) {
            let key = tab.label_key();
            assert!(dict.has(key), "falta {key} em {}", lang.tag());
        }
    }
}

// ── por cima do jogo ──

const ARMADURA: &str = include_str!("../../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");
const WAYSTONE: &str = include_str!("../../../gde-core/tests/itens/waystone-t15-barren-frontier.txt");

/// O app com o jogo em foco e um sistema de mentira no lugar do X11, do teclado e da área de
/// transferência.
fn app_no_jogo(name: &str) -> (App, Palco, crate::ingame::testes::Mentira, std::path::PathBuf) {
    let (mut app, palco, dir) = app_jogando(name);
    let sistema = crate::ingame::testes::Mentira::default();
    sistema.com(|e| {
        e.focado = true;
        e.copias = Some(gde_platform::Copies { all: 1, game_side: 1 });
        e.cursor = Some(overlay::Point { x: 1000, y: 700 });
    });
    app.platform = Some(Box::new(sistema.clone()));
    let _ = update(&mut app, Message::Quick);
    (app, palco, sistema, dir)
}

fn visto<T: Clone>(mandados: &std::sync::Arc<Mutex<Vec<Option<T>>>>) -> Option<T> {
    mandados.lock().unwrap().last().cloned().flatten()
}

fn espera(app: &mut App, ms: u64) {
    let fim = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < fim {
        std::thread::sleep(Duration::from_millis(20));
        let _ = update(app, Message::Quick);
    }
}

fn evento(app: &mut App, evento: overlays::Event) {
    let _ = update(app, Message::Outside(Outside::Overlay(evento)));
}

#[test]
fn copiar_um_item_mostra_o_popup_e_afastar_o_mouse_esconde() {
    let (mut app, palco, sistema, dir) = app_no_jogo("popup");
    assert!(visto(&palco.item).is_none());
    sistema.copia(ARMADURA);
    espera(&mut app, 200);
    let frame = visto(&palco.item).expect("o popup abre");
    assert_eq!(frame.spot.screen, overlay::Screen::new(2560, 1440));
    let mandados = palco.item.lock().unwrap().len();
    espera(&mut app, 120);
    assert_eq!(palco.item.lock().unwrap().len(), mandados, "parado, nada atravessa");

    sistema.com(|e| e.cursor = Some(overlay::Point { x: 10, y: 10 }));
    espera(&mut app, 60);
    assert!(visto(&palco.item).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A nota mudada no popup vai para o arquivo, nas chaves que o app em Electron também lê.
#[test]
fn a_nota_mudada_no_popup_vai_para_o_arquivo() {
    let (mut app, palco, sistema, dir) = app_no_jogo("nota");
    sistema.copia(WAYSTONE);
    espera(&mut app, 200);
    evento(&mut app, overlays::Event::Item(ItemCommand::Rank("030".into())));
    assert_eq!(gravado(&app).map_info.ranks.get("030"), Some(&1));
    evento(&mut app, overlays::Event::Item(ItemCommand::Fold));
    let item_card::ItemCard::Waystone(card) = visto(&palco.item).unwrap().card else { panic!("waystone") };
    assert!(card.expanded, "o popup à vista acompanha");
    let _ = std::fs::remove_dir_all(&dir);
}

/// O item em português liga os nomes em português, e só se o jogador nunca escolheu.
#[test]
fn o_item_em_portugues_muda_o_idioma_do_jogo_uma_vez() {
    let (mut app, _palco, sistema, dir) = app_no_jogo("portugues");
    let item = "Classe do Item: Pedras-guia\nRaridade: Raro\nX\nPedra-guia (Nível 15)\n--------\n";
    app.config.ui.game_names = GameNames::En;
    app.config.ui.game_names_manual = None;
    sistema.copia(item);
    espera(&mut app, 200);
    assert_eq!(gravado(&app).ui.game_names, GameNames::Pt);

    app.config.ui.game_names = GameNames::En;
    app.config.ui.game_names_manual = Some(true);
    sistema.copia(item);
    espera(&mut app, 400);
    assert_eq!(app.config.ui.game_names, GameNames::En);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O menu com o teclado na mão não pode fazer o HUD sumir nem o cronômetro pausar.
#[test]
fn com_o_menu_a_vista_o_hud_continua() {
    let (mut app, palco, sistema, dir) = app_no_jogo("menu-hud");
    app.game.pulses = PLACE_GRACE;
    app.game.place = None;
    let _ = update(&mut app, Message::Pulse);
    assert!(palco.visto().is_some(), "o HUD está à vista");
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    assert!(visto(&palco.menu).is_some());
    // O teclado é do menu: para o sistema, o jogo perdeu o foco.
    sistema.com(|e| e.focado = false);
    let _ = update(&mut app, Message::Pulse);
    assert!(palco.visto().is_some(), "o HUD não pisca a cada menu");
    assert!(app.game.foreground.poe_focused);

    evento(&mut app, overlays::Event::MenuClose);
    assert!(visto(&palco.menu).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Uma janela do Guia na frente, com classe e título, não fecha o menu. Onde o menu pega o teclado (fora do
/// Windows), uma janela de outro programa na frente o fecha.
#[test]
fn o_menu_na_frente_continua_e_outra_janela_o_fecha() {
    let (mut app, palco, sistema, dir) = app_no_jogo("menu-janela");
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    assert!(app.ingame.holds_focus());
    sistema.com(|e| {
        e.focado = false;
        e.classe = "Window Class".into();
        e.nossa = true;
    });
    let _ = update(&mut app, Message::Pulse);
    assert!(app.ingame.holds_focus(), "a janela da frente é a do menu");
    assert!(app.game.foreground.poe_focused);
    assert!(visto(&palco.menu).is_some());

    sistema.com(|e| {
        e.classe = "Chrome_WidgetWin_1".into();
        e.nossa = false;
    });
    let _ = update(&mut app, Message::Pulse);
    assert!(!app.ingame.holds_focus(), "outro programa tomou a frente");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No Windows as teclas do menu acompanham o foco sozinhas: com outro programa na frente elas já são dele, e o menu
/// continua à vista (decisão do mantenedor, 06/12/2026). O jogador saiu do jogo de verdade, e o app sabe disso.
#[test]
fn no_windows_outro_programa_na_frente_deixa_o_menu_a_vista() {
    let (mut app, palco, sistema, dir) = app_no_jogo("menu-outro-programa");
    sistema.com(|e| e.teclas_seguem_o_foco = true);
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    sistema.com(|e| {
        e.focado = false;
        e.classe = "Notepad".into();
    });
    let _ = update(&mut app, Message::Pulse);
    assert!(visto(&palco.menu).is_some(), "o menu continua à vista");
    assert!(!app.game.foreground.poe_focused, "o jogador está no outro programa");

    sistema.com(|e| {
        e.focado = true;
        e.classe.clear();
    });
    let _ = update(&mut app, Message::Pulse);
    assert!(visto(&palco.menu).is_some(), "de volta ao jogo, o menu continua");
    let _ = std::fs::remove_dir_all(&dir);
}

/// No Windows o menu não pega o teclado: com ele à vista, as teclas dele ficam registradas e chegam a ele; fechado,
/// saem do registro antes de a macro ir ao jogo (o Enter dela cairia no próprio Guia).
#[test]
fn as_teclas_do_menu_acompanham_o_menu_a_vista() {
    use overlays::menu::Key;
    let (mut app, palco, sistema, dir) = app_no_jogo("menu-teclas");
    let registradas = || sistema.0.lock().unwrap().teclas_do_menu;
    let _ = update(&mut app, Message::Outside(Outside::MenuKey(Key::Digit(2))));
    assert!(palco.teclas.lock().unwrap().is_empty(), "sem menu, a tecla não vai a lugar nenhum");
    assert!(!registradas());

    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    assert!(registradas(), "o menu à vista");
    let _ = update(&mut app, Message::Outside(Outside::MenuKey(Key::Down)));
    let _ = update(&mut app, Message::Outside(Outside::MenuKey(Key::Digit(2))));
    assert_eq!(*palco.teclas.lock().unwrap(), [Key::Down, Key::Digit(2)]);

    evento(&mut app, overlays::Event::Macro(1));
    assert!(!registradas(), "fechou: as teclas voltam ao jogo na hora");
    espera(&mut app, 1000);
    assert!(sistema.feito().contains(&"cola /exit".to_owned()), "{:?}", sistema.feito());

    app.config.regex.saved[2].fav = Some(true);
    let _ = update(&mut app, Message::Outside(Outside::RegexMenu));
    assert!(registradas(), "o menu de regex também");
    evento(&mut app, overlays::Event::MenuClose);
    assert!(!registradas());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Escolher manda a mensagem, e o que estava copiado volta.
#[test]
fn escolher_no_menu_manda_a_macro() {
    let (mut app, palco, sistema, dir) = app_no_jogo("escolha");
    sistema.com(|e| e.area = Some("do jogador".into()));
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    evento(&mut app, overlays::Event::Macro(1));
    assert!(visto(&palco.menu).is_none(), "o menu fecha na hora");
    espera(&mut app, 1000);
    assert_eq!(sistema.feito(), ["leu", "pôs /exit", "cola /exit", "pôs do jogador"]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O menu de regex: abre com as favoritas, cola no vendedor e lembra a escolha no arquivo.
#[test]
fn escolher_no_menu_de_regex_cola_e_lembra() {
    let (mut app, palco, sistema, dir) = app_no_jogo("regex");
    app.config.regex.saved[2].fav = Some(true);
    let _ = update(&mut app, Message::Outside(Outside::RegexMenu));
    let Some(MenuFrame::Regex(frame)) = visto(&palco.menu) else { panic!("abre") };
    assert_eq!(frame.items.len(), 1);
    let id = frame.items[0].id.clone();
    evento(&mut app, overlays::Event::Regex { id: id.clone(), variant: 0 });
    assert!(visto(&palco.menu).is_none());
    assert_eq!(gravado(&app).regex.quick.last_id, Some(id));
    espera(&mut app, 600);
    assert_eq!(sistema.feito(), ["pôs \"to maximum life\"", "procura \"to maximum life\""]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sem quem desenhe o menu (GNOME), o atalho dele não faz nada; o direto da macro continua valendo.
#[test]
fn sem_overlays_o_menu_nao_abre_mas_a_macro_direta_vale() {
    let (mut app, _palco, sistema, dir) = app_no_jogo("sem-overlays");
    app.overlays.process = None;
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    assert!(!app.ingame.holds_focus());
    let _ = update(&mut app, Message::Outside(Outside::Macro(0)));
    espera(&mut app, 400);
    assert!(sistema.feito().contains(&"cola /hideout".to_owned()), "{:?}", sistema.feito());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A queda do processo fecha o que estava à vista, e não deixa o app achando que ainda está.
#[test]
fn a_queda_do_processo_fecha_o_popup_e_o_menu() {
    let (mut app, palco, sistema, dir) = app_no_jogo("queda");
    sistema.copia(ARMADURA);
    espera(&mut app, 200);
    let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
    evento(&mut app, overlays::Event::Lost);
    assert!(app.ingame.item_frame().is_none() && app.ingame.macro_frame().is_none());
    espera(&mut app, 60);
    // E o próximo item abre de novo.
    sistema.copia(WAYSTONE);
    espera(&mut app, 200);
    assert!(visto(&palco.item).is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sem conseguir entregar, o app tenta de novo na volta seguinte, e não a perde de vista.
#[test]
fn popup_nao_entregue_fica_por_mandar() {
    let (mut app, _palco, sistema, dir) = app_no_jogo("castigo-popup");
    let conta = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    app.overlays.process = Some(Box::new(Castigo(conta.clone())));
    sistema.copia(ARMADURA);
    espera(&mut app, 200);
    let antes = conta.load(std::sync::atomic::Ordering::Relaxed);
    espera(&mut app, 100);
    assert!(conta.load(std::sync::atomic::Ordering::Relaxed) > antes);
    assert!(app.overlays.item_sent.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Sair no meio de uma macro devolve o que o jogador tinha copiado.
#[test]
fn sair_no_meio_de_uma_macro_devolve_a_area_de_transferencia() {
    let (mut app, _palco, sistema, dir) = app_no_jogo("sair-macro");
    sistema.com(|e| e.area = Some("do jogador".into()));
    let _ = update(&mut app, Message::Outside(Outside::Hideout));
    let _ = update(&mut app, Message::Outside(Outside::Quit));
    assert_eq!(sistema.feito().last().map(String::as_str), Some("pôs do jogador"));
    let _ = std::fs::remove_dir_all(&dir);
}

/// O relógio rápido só existe com algo em andamento.
#[test]
fn parado_o_relogio_rapido_nao_existe() {
    let (mut app, _palco, sistema, dir) = app_no_jogo("relogio");
    assert!(!app.ingame.busy());
    sistema.copia(ARMADURA);
    let _ = update(&mut app, Message::Pulse);
    assert!(app.ingame.busy(), "o pulso acorda o relógio");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── os ajustes dos overlays ──

#[test]
fn restaurar_a_posicao_do_hud_volta_para_o_lugar_de_fabrica() {
    let (mut app, palco, dir) = app_jogando("posicao");
    app.config.hud.pos = Some(config::Position { x: 3, y: 5 });
    app.config.hud.pos_h = Some(360);
    app.config.hud.pos_v = Some(overlay::HUD_POS_VERSION);
    app.sync_hud();
    let arrastado = palco.visto().unwrap().place;
    assert_eq!((arrastado.x, arrastado.y), (3, 5));

    ajuste(&mut app, settings::Message::Campaign(settings::campaign::Message::ResetHud));
    let fabrica = overlay::default_hud_position(app.overlays.screen, 1.0);
    let agora = palco.visto().unwrap().place;
    assert_eq!((agora.x, agora.y), (fabrica.x, fabrica.y), "muda na hora");
    let salvo = gravado(&app).hud;
    assert_eq!(salvo.pos, Some(fabrica), "e vai para o arquivo, como no app em Electron");
    assert_eq!(salvo.pos_v, Some(overlay::HUD_POS_VERSION));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn o_tamanho_dos_overlays_muda_o_hud_na_hora() {
    let (mut app, palco, dir) = app_jogando("tamanho");
    app.sync_hud();
    let antes = palco.visto().unwrap().place;
    ajuste(&mut app, settings::Message::SetOverlayScale(1.5));
    let depois = palco.visto().unwrap().place;
    assert_eq!(depois.width, antes.width * 3 / 2);
    assert!((gravado(&app).hud.scale - 1.5).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&dir);
}

/// O idioma do jogo troca, nos Ajustes, os termos do jogo dos textos da janela na hora.
#[test]
fn o_idioma_do_jogo_troca_os_termos_na_janela() {
    let (mut app, dir) = app_de_teste("termos");
    ajuste(&mut app, settings::Message::SetGameNames(GameNames::En));
    assert_eq!(app.dict.t("map.sum.pack"), "pack size");
    ajuste(&mut app, settings::Message::SetGameNames(GameNames::Pt));
    assert_eq!(app.dict.t("map.sum.pack"), "tamanho do grupo");
    assert_eq!(app.dict.t("map.type.props"), app.dict.tp("map.type.props", &[]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Todo texto que o porte mostra marca o termo do jogo com `{game:...}` em vez de escrevê-lo direto, para seguir
/// o idioma do jogo. Procura no código as chaves usadas (inteiras ou montadas, como `camp.cat.{id}`).
#[test]
fn os_textos_usados_marcam_os_termos_do_jogo() {
    // Os termos marcados, como aparecem escritos direto: em inglês e no português oficial.
    const DIRETOS: &[&str] = &[
        "waystone", "waystones", "pack size", "spirit", "omen", "omens", "rune", "runes", "charm", "charms", "flask",
        "flasks", "pedra-guia", "pedras-guia", "tamanho do grupo", "espírito", "presságio", "presságios", "patuá",
        "patuás", "frasco", "frascos", "book of specialisation", "livro de especialização",
        // Não é do jogo: a interface dizia "soquete" até 07/12/2026, e o nome do PoE2DB é "encaixe".
        "soquete", "soquetes",
    ];
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut fontes = String::new();
    let mut pastas = vec![raiz.join("gde-ui/src"), raiz.join("gde-core/src")];
    while let Some(pasta) = pastas.pop() {
        for entrada in std::fs::read_dir(&pasta).expect("a pasta do código").flatten() {
            let caminho = entrada.path();
            if caminho.is_dir() {
                pastas.push(caminho);
            } else if caminho.extension().is_some_and(|ext| ext == "rs") {
                fontes.push_str(&std::fs::read_to_string(&caminho).expect("o arquivo"));
            }
        }
    }
    let pt = Dictionary::new(UiLang::PtBr);
    let mut usadas: std::collections::HashSet<&str> = std::collections::HashSet::new();
    // Todo trecho entre aspas, sem contar par e ímpar: uma aspa como caractere (`'"'`) desalinharia a conta.
    let todas: Vec<&str> = fontes.split('"').collect();
    for literal in &todas {
        if pt.has(literal) {
            usadas.insert(literal);
        }
    }
    // Chave montada: o pedaço antes do primeiro `{` (`camp.cat.{id}Sub` → `camp.cat.`).
    let prefixos: Vec<&str> = todas
        .iter()
        .filter_map(|literal| literal.split_once('{').map(|(antes, _)| antes))
        .filter(|antes| antes.contains('.') && antes.ends_with('.'))
        .collect();
    let mut fora = Vec::new();
    for lang in UiLang::ALL {
        let (ingles, portugues) = (Dictionary::new(lang), Dictionary::new(lang).with_game(GameNames::Pt));
        for chave in gde_core::i18n::keys(lang) {
            if !usadas.contains(&chave) && !prefixos.iter().any(|p| chave.starts_with(p)) {
                continue;
            }
            // Escrito direto, o termo sai igual nos dois idiomas do jogo; marcado, muda.
            let (a, b) = (ingles.t(chave).to_lowercase(), portugues.t(chave).to_lowercase());
            for termo in DIRETOS {
                let tem = |texto: &str| {
                    texto.match_indices(termo).any(|(i, _)| {
                        let antes = texto[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
                        let depois = texto[i + termo.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric());
                        antes && depois
                    })
                };
                if tem(&a) && tem(&b) {
                    fora.push(format!("{} {chave}: \"{termo}\" em \"{}\"", lang.tag(), ingles.t(chave)));
                }
            }
        }
    }
    assert!(usadas.len() > 400, "achou poucas chaves no código: {}", usadas.len());
    assert!(fora.is_empty(), "termo do jogo escrito direto:\n{}", fora.join("\n"));
}

// ── rede ──

/// A Economia pede as ligas na primeira vez que a aba abre, e só nela.
#[test]
fn abrir_a_economia_pede_as_ligas_uma_vez() {
    let (mut app, dir) = app_de_teste("economia");
    let _ = update(&mut app, Message::Go(Tab::Economy));
    assert_eq!(app.tab, Tab::Economy);
    assert!(
        matches!(app.economy.update(economy::Message::Opened, &mut app.config), economy::Action::None),
        "já tinha aberto: não pede de novo"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Um ícone de bandeja que anota o que lhe contam da versão nova.
struct BandejaAtenta(std::sync::Arc<Mutex<Vec<Option<String>>>>);

impl TrayIcon for BandejaAtenta {
    fn set_lang(&self, _: UiLang) {}
    fn set_update(&self, update: Option<gde_platform::platform::TrayUpdate>) {
        self.0.lock().unwrap().push(update.map(|update| update.version));
    }
}

/// Versão nova achada: a faixa abre e a bandeja fica sabendo, uma vez por versão. O "Depois" recolhe a faixa e vai para
/// a config, para valer na próxima abertura; o item da bandeja a traz de volta, com a janela.
#[test]
fn versao_nova_abre_a_faixa_avisa_a_bandeja_e_o_depois_fica_guardado() {
    let (mut app, dir) = app_de_teste("atualizacao");
    let contado = std::sync::Arc::new(Mutex::new(Vec::new()));
    app.tray = Some(Box::new(BandejaAtenta(std::sync::Arc::clone(&contado))));
    assert_eq!(app.updates.newer(), None);
    let achada = || {
        let release = gde_net::updater::Release { version: "9.9.9".into(), notes: String::new(), assets: vec![] };
        Message::Updates(updates::Message::Checked(Ok(Some(release))))
    };
    let _ = update(&mut app, achada());
    assert_eq!(app.updates.newer(), Some("9.9.9"));
    assert!(!app.updates.later(), "a faixa abre");
    let _ = update(&mut app, achada());
    assert_eq!(*contado.lock().unwrap(), [Some("9.9.9".to_owned())], "a bandeja ouve uma vez por versão");

    let _ = update(&mut app, Message::Updates(updates::Message::Later));
    assert!(app.updates.later(), "o Depois recolhe a faixa no selo");
    assert_eq!(app.config.updates.dismissed_version, "9.9.9");
    let gravado: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(app.store.path()).unwrap()).unwrap();
    assert_eq!(gravado["updates"]["dismissedVersion"], "9.9.9", "e fica no config.json");

    let _ = update(&mut app, Message::Outside(Outside::ShowUpdate));
    assert!(!app.updates.later(), "o item da bandeja traz a faixa de volta");
    assert!(app.window.visible, "e mostra a janela");
    assert!(!app.quitting, "sem instalar nem sair: a decisão é do jogador, na faixa");

    let _ = update(&mut app, Message::Updates(updates::Message::Checked(Ok(None))));
    assert_eq!(contado.lock().unwrap().last(), Some(&None), "em dia, o ícone volta ao normal");
    let _ = std::fs::remove_dir_all(&dir);
}

// ── Ferramentas: os alarmes no HUD e os widgets ──

#[test]
fn o_alarme_chega_ao_hud_e_ao_widget_e_o_botao_do_widget_volta() {
    use gde_core::tools::{AlarmState, WidgetCommand, WidgetKind};
    use tools::alarms::Message as Alarme;
    let (mut app, palco, dir) = app_jogando("alarme-hud");
    let _ = update(&mut app, Message::Tools(tools::Message::Alarms(Alarme::Quick(1))));
    let _ = update(&mut app, Message::Tools(tools::Message::Alarms(Alarme::Start)));
    app.sync_overlays();
    let visto = palco.visto().expect("o HUD continua");
    assert_eq!(visto.snap.alarms.len(), 1, "o alarme aparece no rodapé do HUD");
    assert!(visto.snap.alarms[0].time.ends_with(":00") || visto.snap.alarms[0].time.starts_with("00:5"));
    let frame = app.desk.sent.clone().expect("o widget do alarme aparece com o jogo em foco");
    assert!(frame.alarm && !frame.note);
    assert_eq!(frame.monitor, "DP-1");

    let id = app.desk.tools.alarms[0].id.clone();
    evento(&mut app, overlays::Event::Widget(WidgetCommand::AlarmPause(id)));
    assert_eq!(app.desk.tools.alarms[0].state, AlarmState::Paused);
    assert_eq!(app.desk.sent.as_ref().unwrap().snap.alarms[0].state, AlarmState::Paused, "o widget vê na hora");

    evento(&mut app, overlays::Event::WidgetMoved(WidgetKind::Alarm, overlay::Point { x: 10, y: 20 }));
    app.sync_overlays();
    assert_eq!(app.desk.sent.as_ref().unwrap().alarm_at, Some(overlay::Point { x: 10, y: 20 }));
    let gravado = std::fs::read_to_string(dir.join("widgets.json")).unwrap();
    assert!(gravado.contains("\"alarm\""), "{gravado}");

    // Fora do jogo o widget some; o X o fecha até o próximo alarme.
    app.game.foreground.poe_focused = false;
    app.sync_overlays();
    assert!(app.desk.sent.is_none());
    app.game.foreground.poe_focused = true;
    evento(&mut app, overlays::Event::Widget(WidgetCommand::AlarmClose));
    assert!(app.desk.sent.is_none(), "fechado no X");
    let _ = update(&mut app, Message::Tools(tools::Message::Alarms(Alarme::Start)));
    app.sync_overlays();
    assert!(app.desk.sent.is_some(), "o alarme novo traz o widget de volta");
    // A queda do processo faz o retrato atravessar de novo.
    evento(&mut app, overlays::Event::Lost);
    assert!(app.desk.sent.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn mexer_nas_macros_pela_aba_grava_a_config() {
    let (mut app, dir) = app_de_teste("macros-aba");
    let _ = update(&mut app, Message::Tools(tools::Message::Macros(tools::macros::Message::Move(0, false))));
    assert_eq!(gravado(&app).macros.items[1].id, "m-hideout");
    let _ = std::fs::remove_dir_all(&dir);
}
