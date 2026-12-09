//! Junta tudo: estado, mensagens e a volta da janela principal.
//!
//! O que se resolve aqui: abrir a janela, trocar de aba, trocar o idioma, gravar os ajustes
//! no mesmo `config.json` do app em Electron, viver na bandeja e aceitar uma instância só.
//!
//! **Cada tela é dona das suas mensagens e do seu estado.** Aqui ficam só as mensagens do app
//! inteiro — janela, abas, bandeja, pulso — e a raiz embrulha as das telas
//! (`Message::Settings(settings::Message)`), atendendo o que a tela não pode fazer sozinha
//! (`settings::Action`). Sem isso, `app.rs` teria centenas de mensagens numa lista
//! só, um `update` de milhares de linhas, e toda tela recompilando a cada mexida em qualquer outra.
//!
//! **A bandeja e a camada de sistema são guardadas pelo contrato** ([`TrayIcon`], [`Platform`]),
//! não pela implementação. Este arquivo não sabe em qual sistema está rodando: quem sabe é o [`crate::machine`], e o
//! Windows entra lá sem mexer aqui.
//!
//! A camada Linux acrescentou o **pulso**: a cada 250 ms o app pergunta ao `gde-platform` quem está em
//! foco e o que o `Client.txt` escreveu, e a barra de estado mostra o resultado. As ações que
//! dependem disso são o HUD, as macros e o preço.
//!
//! Os overlays trocaram o **motor**: o app roda em `iced::daemon`, não em `iced::application`. Lá dentro
//! a única diferença entre os dois é o que `Program::window()` devolve (`None` no daemon), e dela
//! saem as três coisas que os overlays precisam: o `view`, o `title` e o **zoom** passam a receber
//! o id da janela — o zoom do HUD não é o do popup de item —, nenhuma janela nasce sozinha e
//! fechar a última não encerra o processo. Em troca, **o app nunca termina por conta própria**:
//! toda saída passa pelo [`App::quit`], e o `iced::exit()` só existe no [`App::leave`] que ele chama.
//!
//! Os overlays **não** são janelas deste motor: rodam em outro, em outro processo, e daqui só se vê o
//! contrato ([`Overlays`]). O app monta o retrato do HUD e manda; o que o jogador clica lá volta como
//! [`Outside`], pelo mesmo caminho da bandeja.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::futures::{Stream, StreamExt};
use iced::widget::{container, stack, Column};
use iced::{window, Element, Length, Size, Subscription, Task};

use gde_core::config::{self, AppConfig};
use gde_core::hud::{self, HudCommand, HudGate};
use gde_core::item_card::{self, ItemCommand, ItemLink};
use gde_core::{macros, overlay};
use gde_core::{Dictionary, UiLang};
use gde_platform::{
    exports, paths, poe_paths, system, DebugLog, GamePlace, JsonStore, LogState, LogStatus, LogWatcher,
    Platform, TrayIcon,
};

use crate::motion::{Conditions, Pace};
use crate::art;
use crate::ingame::{Effect, InGame, Scene};
use crate::machine;
use crate::map_log::MapLog;
use crate::overlays::{self, HudFrame, ItemFrame, MenuFrame, Overlays};
use crate::progress::{now_ms, Progress};
use crate::screens::{builds, campaign, craft, economy, guides, help, maps, pob, regex, settings, tools};
use crate::shell;
use crate::theme::{self as tk, Theme};
use crate::updates;

/// Ritmo do pulso. 250 ms é o mesmo do app em Electron para o foco (`focusTimer` em `main.cjs`), que é o
/// que abre e fecha o filtro dos atalhos. O log é lido a cada 2 pulsos (os 500 ms do
/// `log-watcher.cjs`) e a procura da janela do jogo acontece a cada 4 (1 s, como o `pollEnv`).
const PULSE: Duration = Duration::from_millis(250);

/// Ritmo do relógio rápido, que só existe com algo em andamento por cima do jogo (uma cópia a caminho, um
/// popup ou um menu à vista). É o dos 40 ms com que o app em Electron espera o item.
const QUICK: Duration = Duration::from_millis(40);

/// Quanto o jogo tem de ficar fechado para o processo dos overlays ser dispensado. Uma janela que some por um
/// instante (troca de modo de tela, o jogo reiniciando) não pode custar a abertura dele de novo.
const GAME_GONE: Duration = Duration::from_secs(30);

/// Quanto o compositor tem para devolver o foco ao jogo depois de o campo de número da janela de preço fechar (o mesmo
/// do menu de macros).
const PRICE_RETURN: Duration = Duration::from_millis(900);

/// Quanto o "Sair" espera por uma janela que está nascendo.
const BIRTH: Duration = Duration::from_secs(2);

/// Tamanho da janela principal, igual ao do app em Electron (`main.cjs:570`).
const WINDOW_SIZE: Size = Size::new(1320.0, 820.0);
const MIN_WINDOW_SIZE: Size = Size::new(1200.0, 680.0);

/// Tela assumida quando a camada de sistema não sabe dizer o tamanho do monitor. 1080p é a base das
/// contas do [`gde_core::overlay`].
const DEFAULT_SCREEN: overlay::Screen = overlay::Screen::new(1920, 1080);

/// Quantos pulsos o HUD espera para saber em que monitor o jogo está (2 s). O XWayland sobe com o
/// primeiro cliente X11 e leva um instante para listar os monitores: sem esperar, o HUD nasceria no
/// tamanho de 1080p e trocaria na frente do jogador.
const PLACE_GRACE: u64 = 8;

/// O HUD ainda espera pela resposta da camada de sistema? Sem camada, não há o que esperar; e quem não
/// respondeu até o fim do prazo não vai responder — o HUD aparece com a tela suposta.
const fn waiting_for_place(has_platform: bool, has_place: bool, pulses: u64) -> bool {
    has_platform && !has_place && pulses < PLACE_GRACE
}

/// As abas do cabeçalho, na ordem do app em Electron (`shell.component.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Campaign,
    Regex,
    Maps,
    Guides,
    Builds,
    /// A bancada de craft: até 02/12/2026 morava nas Ferramentas, como "Craft (BETA)".
    Craft,
    /// O comparador com o Path of Building 2 (Fase C4): até a C2 morava nas Ferramentas, como "PoB2 (Alpha)".
    Pob,
    Economy,
    Tools,
    /// Fica na engrenagem, fora da fila de abas.
    Settings,
}

impl Tab {
    /// As abas que aparecem no cabeçalho. Guias e Builds estão em [`Tab::HIDDEN`].
    pub const NAV: [Self; 7] =
        [Self::Campaign, Self::Regex, Self::Maps, Self::Craft, Self::Pob, Self::Economy, Self::Tools];

    /// Abas ocultas a pedido do autor (02/12/2026): saem do cabeçalho, mas o código, os dados e o que o jogador
    /// guardou (favoritos, guias lidos) ficam. Voltar = devolver a aba ao [`Tab::NAV`], na posição de antes
    /// (Guias e Builds vinham depois de Mapas). O `GDE_TAB` ainda as abre, para captura e depuração.
    pub const HIDDEN: [Self; 2] = [Self::Guides, Self::Builds];

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Campaign => "nav.campaign",
            Self::Regex => "nav.regex",
            Self::Maps => "nav.maps",
            Self::Guides => "nav.guides",
            Self::Builds => "nav.builds",
            Self::Craft => "nav.craft",
            Self::Pob => "nav.pob",
            Self::Economy => "nav.economy",
            Self::Tools => "nav.tools",
            Self::Settings => "nav.settings",
        }
    }

    /// Aba pedida por `GDE_TAB` (só serve ao modo captura e à depuração).
    fn from_env() -> Option<Self> {
        let name = std::env::var("GDE_TAB").ok()?;
        [
            Self::Campaign,
            Self::Regex,
            Self::Maps,
            Self::Guides,
            Self::Builds,
            Self::Craft,
            Self::Pob,
            Self::Economy,
            Self::Tools,
            Self::Settings,
        ]
        .into_iter()
        .find(|tab| tab.label_key().ends_with(name.as_str()))
    }
}

/// Pedido que chegou de fora da janela: bandeja, uma segunda tentativa de abrir o app, um atalho do
/// compositor ou um overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outside {
    Toggle,
    Show,
    Quit,
    /// Liga e desliga o HUD (o atalho `toggleHud`).
    ToggleHud,
    /// Copia o item debaixo do mouse (o atalho `omnikey`).
    Omnikey,
    /// Manda `/hideout` (o atalho `hideout`).
    Hideout,
    /// Abre ou fecha o menu de macros (o atalho `macroMenu`).
    MacroMenu,
    /// Abre ou fecha o menu rápido de regex (o atalho `regexMenu`).
    RegexMenu,
    /// Manda a macro desta posição sem abrir o menu (`macro1` a `macro9`). É o que funciona em qualquer modo
    /// de tela, inclusive quando o jogo prende o mouse.
    Macro(usize),
    /// O botão do popup de item que está à vista (`itemWiki`, `itemDb`, `itemMods`, `itemCraft`).
    Item(ItemLink),
    /// Checagem de preço que fecha sozinha ao afastar o mouse (o atalho `priceCheck`).
    PriceCheck,
    /// Checagem de preço que fica aberta; de novo, fecha (o atalho `priceLocked`).
    PriceLocked,
    /// Compara o item debaixo do mouse com a build no PoB2 (o atalho `pobCompare`).
    PobCompare,
    /// Uma tecla para o menu à vista. No Windows o menu não pega o teclado: as teclas dele chegam como atalho.
    MenuKey(overlays::menu::Key),
    /// O que um overlay contou: clique num botão, posição nova.
    Overlay(overlays::Event),
}

impl Outside {
    /// Todos os pedidos, para o teste da saída conseguir percorrê-los.
    pub const ALL: [Self; 31] = [
        Self::Toggle,
        Self::Show,
        Self::Quit,
        Self::ToggleHud,
        Self::Omnikey,
        Self::Hideout,
        Self::MacroMenu,
        Self::RegexMenu,
        Self::Macro(0),
        Self::Item(ItemLink::Wiki),
        Self::Item(ItemLink::Db),
        Self::Item(ItemLink::Mods),
        Self::Item(ItemLink::Craft),
        Self::PriceCheck,
        Self::PriceLocked,
        Self::PobCompare,
        Self::MenuKey(overlays::menu::Key::Enter),
        Self::Overlay(overlays::Event::Price(overlays::price::PriceCommand::Close)),
        Self::Overlay(overlays::Event::PricePlaced(overlay::Rect { x: 0, y: 6, width: 518, height: 700 })),
        Self::Overlay(overlays::Event::Item(ItemCommand::Fold)),
        Self::Overlay(overlays::Event::ItemPlaced(overlay::Rect { x: 0, y: 0, width: 378, height: 90 })),
        Self::Overlay(overlays::Event::Macro(0)),
        Self::Overlay(overlays::Event::Regex { id: String::new(), variant: 0 }),
        Self::Overlay(overlays::Event::MenuClose),
        Self::Overlay(overlays::Event::Command(HudCommand::Prev)),
        Self::Overlay(overlays::Event::Command(HudCommand::Next)),
        Self::Overlay(overlays::Event::Command(HudCommand::Pause)),
        Self::Overlay(overlays::Event::Command(HudCommand::OpenRoute)),
        Self::Overlay(overlays::Event::Command(HudCommand::Close)),
        Self::Overlay(overlays::Event::Moved(overlay::Rect { x: 10, y: 20, width: 528, height: 360 })),
        Self::Overlay(overlays::Event::Lost),
    ];

    /// O pedido de um atalho que o jogador registrou no compositor (`--acao <id>`). `None` = a ação é
    /// de uma fase que ainda não chegou.
    pub(crate) fn from_action(id: &str) -> Option<Self> {
        let command = |command| Some(Self::Overlay(overlays::Event::Command(command)));
        match id {
            "prev" => command(HudCommand::Prev),
            "next" => command(HudCommand::Next),
            "pause" => command(HudCommand::Pause),
            "toggleHud" => Some(Self::ToggleHud),
            "omnikey" => Some(Self::Omnikey),
            "hideout" => Some(Self::Hideout),
            "macroMenu" => Some(Self::MacroMenu),
            "regexMenu" => Some(Self::RegexMenu),
            "itemWiki" => Some(Self::Item(ItemLink::Wiki)),
            "itemDb" => Some(Self::Item(ItemLink::Db)),
            "itemMods" => Some(Self::Item(ItemLink::Mods)),
            "itemCraft" => Some(Self::Item(ItemLink::Craft)),
            "priceCheck" => Some(Self::PriceCheck),
            "priceLocked" => Some(Self::PriceLocked),
            "pobCompare" => Some(Self::PobCompare),
            _ => {
                let row: usize = id.strip_prefix("macro")?.parse().ok()?;
                (1..=macros::MAX_ITEMS).contains(&row).then(|| Self::Macro(row - 1))
            }
        }
    }

    /// Este pedido encerra o app?
    ///
    /// Com o `daemon` o processo não morre quando a última janela fecha, então quem responde `true`
    /// aqui **tem** de passar pelo [`App::quit`]. O `match` é fechado de propósito: a saída do
    /// Windows, quando ele entrar, não compila sem ser classificada aqui.
    pub const fn quits(&self) -> bool {
        match self {
            Self::Quit => true,
            Self::Toggle
            | Self::Show
            | Self::ToggleHud
            | Self::Omnikey
            | Self::Hideout
            | Self::MacroMenu
            | Self::RegexMenu
            | Self::Macro(_)
            | Self::Item(_)
            | Self::PriceCheck
            | Self::PriceLocked
            | Self::PobCompare
            | Self::MenuKey(_)
            | Self::Overlay(_) => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// A janela principal existe (ou a abertura terminou sem janela): pode começar a ler o
    /// `Client.txt`.
    ///
    /// Com o `daemon` o id **não** vem por aqui: ele nasce junto com o pedido de abrir
    /// (`window::open` devolve o id na hora), então o `App` já o conhece antes de a janela abrir.
    Ready,
    /// Uma janela terminou de abrir.
    Opened(window::Id),
    Resized(Size),
    /// Uma janela deixou de existir: sai do mapa, para ninguém falar com um id morto.
    WindowClosed(window::Id),
    /// Uma janela ganhou ou perdeu o foco. É o que liga e para o movimento contínuo.
    Focus(window::Id, bool),
    /// Tab: o próximo campo de texto (com Shift, o anterior).
    FocusField { back: bool },
    /// A escala do monitor em que a janela está. Com a do app, diz quanto vale um pixel.
    Monitor(window::Id, f32),
    Go(Tab),
    DragWindow,
    /// O jogador pegou uma borda ou um canto da janela (as faixas de [`shell::resize_grips`]).
    ResizeWindow(window::Direction),
    /// A janela principal está maximizada ou não. Maximizada, ela não tem borda para puxar.
    Maximized(bool),
    /// O botão de maximizar: maximiza a janela principal ou, maximizada, a devolve ao tamanho de antes.
    ToggleMaximize,
    Minimize,
    HideToTray,
    Outside(Outside),
    /// Mensagem da tela de Configurações. A raiz só embrulha e repassa.
    Settings(settings::Message),
    /// Mensagem da tela Regex.
    Regex(regex::Message),
    /// Mensagem da tela Mapas.
    Maps(maps::Message),
    /// Mensagem da Campanha. Idem: quem anda com o guia é o [`Progress`].
    Campaign(campaign::Message),
    /// Mensagem da aba Guias.
    Guides(guides::Message),
    /// Mensagem da aba Builds.
    Builds(builds::Message),
    /// Mensagem da aba Economia.
    Economy(economy::Message),
    /// Mensagem da aba Craft.
    Craft(craft::Message),
    /// Esc ou Ctrl+Z que nenhum campo usou: valem para a bancada de Craft, quando ela está aberta. Nas Configurações, o
    /// Esc limpa a busca.
    CraftKey(craft::Key),
    /// Ctrl+F que nenhum campo usou: nas Configurações, o cursor vai para a busca.
    Find,
    /// Esc que um campo usou (para soltar o cursor): no campo da busca das Configurações, também limpa a busca.
    FieldEscape,
    /// Mensagem da aba Ferramentas.
    Tools(tools::Message),
    /// Resposta da rede para a checagem de preço (ou o clique na janela dela, pelo app).
    Price(crate::price::Message),
    /// Mensagem da aba PoB2.
    Pob(pob::Message),
    /// A resposta do PoB2: do card no jogo (`card` = o número do pedido) ou do item colado na aba (`None`).
    PobAnswer { card: Option<u64>, answer: Option<crate::comparator::Answer> },
    /// O PoB2 parado fechou (ou não, porque voltou a ser usado).
    PobClosed(bool),
    /// A busca de upgrades acabou (ou parou).
    UpgradeDone(Option<Box<crate::upgrade_search::Outcome>>),
    /// A busca de um anúncio no site (o "Buscar por") voltou com o endereço.
    UpgradeUrl(Option<Result<String, gde_net::NetError>>),
    /// A busca de pedras-guia da aba Mapas voltou do site de trade: o endereço para abrir, ou o erro.
    MapTrade(Result<String, gde_net::NetError>),
    /// Mensagem do atualizador.
    Updates(updates::Message),
    /// Pulso da camada de sistema: foco do jogo e leitura do `Client.txt`.
    Pulse,
    /// O relógio rápido do que está em andamento por cima do jogo.
    Quick,
    /// Modo captura (`GDE_SNAPSHOT_DIR`): contagem de quadros até a tela estar pronta.
    Frame,
    Captured(window::Screenshot),
}

/// O que cada janela deste app desenha.
///
/// Com o `iced::daemon` o `view`, o `title` e o zoom recebem o id da janela; é este mapa que diz o
/// que aquele id é. Só a [`Surface::Main`] é criada: os overlays são de outro motor, em outro processo
/// ([`crate::overlays`]), também no Windows (pela janela comum, desde a revisão para o Windows). A
/// [`Surface::Overlay`] sobrou do plano antigo, em que no Windows eles seriam janelas deste motor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// A janela principal: cabeçalho, abas, conteúdo e barra de estado.
    Main,
    /// Um dos sete overlays (HUD, item, macros, regex, preço, alarme, nota).
    Overlay(overlay::Overlay),
}

pub struct App {
    config: AppConfig,
    dict: Dictionary,
    theme: Theme,
    tab: Tab,
    /// O estado da tela de Configurações, que é dela e não da raiz.
    settings: settings::State,
    /// O estado da tela da Campanha: o que é dela, não o guia.
    campaign: campaign::State,
    /// O estado da tela Regex: a seleção, os campos e o que está aberto.
    regex: regex::State,
    /// O estado da tela Mapas.
    maps: maps::State,
    /// O estado da aba Guias.
    guides: guides::State,
    /// O estado da aba Builds.
    builds: builds::State,
    /// O estado da aba Economia.
    economy: economy::State,
    /// O estado da aba Craft (a bancada).
    craft: craft::State,
    /// O estado da aba Ferramentas.
    tools: tools::State,
    /// O estado da aba PoB2.
    pob: pob::State,
    /// O card do comparador por cima do jogo (mora na janela de preço).
    card: crate::comparator::Card,
    /// O motor do PoB2 (o processo `--pob`), dividido entre as threads dos pedidos.
    motor: crate::comparator::Motor,
    /// A última vez que o motor foi usado; `None` = fechado.
    motor_used: Option<Instant>,
    /// Um pedido para fechar o motor parado está a caminho.
    motor_closing: bool,
    /// A rede: site de trade e poe.ninja, pelo contrato. Bloqueante — os pedidos saem por
    /// [`crate::net_task::blocking`], fora da thread da interface.
    net: std::sync::Arc<dyn gde_net::TradeApi>,
    /// O atualizador: a última Release do GitHub e, no AppImage, a troca no lugar.
    updates: updates::State,
    /// As passadas pelos mapas e as opções da busca.
    map_log: MapLog,
    /// Os alarmes, as notas e as trocas da aba Ferramentas, e os widgets por cima do jogo.
    desk: crate::tools_desk::Desk,
    /// Onde a planilha das campanhas é gravada.
    exports: std::path::PathBuf,
    /// O guia, o cronômetro e o `state.json`.
    progress: Progress,
    /// Que janela desenha o quê — a única lista de janelas do app. Começando escondido ele nasce
    /// **vazio**, porque o `daemon` não abre janela nenhuma sozinho.
    windows: HashMap<window::Id, Surface>,
    /// Tamanho da tela, de onde sai o zoom dos overlays. Ver [`DEFAULT_SCREEN`].
    screen: overlay::Screen,
    /// Onde o jogo está, pela última consulta.
    place: Option<GamePlace>,
    /// O processo dos overlays, pelo contrato. `None` onde o compositor não tem como mostrá-los.
    overlays: Option<Box<dyn Overlays>>,
    /// O último retrato mandado ao HUD: só o que muda atravessa, e HUD parado não redesenha.
    hud_sent: Option<HudFrame>,
    /// O popup de item, o menu e as macros: o que está em andamento por cima do jogo.
    ingame: InGame,
    item_sent: Option<ItemFrame>,
    menu_sent: Option<MenuFrame>,
    /// A checagem de preço (a janela, a liga, as listas do site) e o último retrato mandado.
    price: crate::price::State,
    price_sent: Option<overlays::price::PriceFrame>,
    /// As teclas do campo de número estão com a janela de preço (no Windows, registradas como atalhos).
    price_typing: bool,
    /// O campo de número fechou, e o compositor está devolvendo o foco ao jogo (o Linux).
    price_return: Option<Instant>,
    visible: bool,
    /// A janela principal está em foco. Fora de foco, nada se mexe sozinho nela.
    focused: bool,
    /// O jogador minimizou a janela pelo botão dela.
    minimized: bool,
    /// A janela principal está maximizada (Win+↑, ou arrastada até o alto da tela): as faixas de puxar somem.
    maximized: bool,
    /// O tamanho em que o jogador deixou a janela: ela é fechada e aberta de novo, e volta igual.
    size: Option<Size>,
    /// O sistema deixa o app trazer uma janela para a frente. Ver [`system::can_raise_windows`].
    can_raise: bool,
    /// A escala do monitor da janela principal (1 enquanto o sistema não disser).
    monitor: f32,
    /// Pedido de saída já dado: o `iced::exit()` está a caminho e nada mais abre janela.
    quitting: bool,
    /// A janela que foi pedida e ainda não nasceu, e quando. Enquanto isso não se pode sair ([`App::leave`]).
    opening: Option<(window::Id, Instant)>,
    store: JsonStore,
    log: DebugLog,
    /// O ícone na bandeja, pelo contrato. `None` onde o ambiente não tem suporte a SNI.
    tray: Option<Box<dyn TrayIcon>>,
    /// A camada de sistema, pelo contrato. `None` onde ela não subiu — o app roda sem,
    /// só sem saber do jogo.
    platform: Option<Box<dyn Platform>>,
    /// Leitura do `Client.txt` e o que ela conta sobre o personagem.
    watcher: LogWatcher,
    game: LogState,
    foreground: gde_platform::Foreground,
    /// Janela do jogo aberta, mesmo sem foco. `None` = não deu para consultar.
    game_open: Option<bool>,
    /// Desde quando o jogo está fechado **e** não há nada por cima dele. Ver [`App::rest_overlays`].
    idle_overlays: Option<Instant>,
    /// Segundos sem teclado nem mouse, pelo último pulso.
    idle: f64,
    /// Pulsos já dados (decide o que é lido em qual volta).
    pulses: u64,
    /// Pasta das capturas, quando `GDE_SNAPSHOT_DIR` está definida.
    snapshot: Option<std::path::PathBuf>,
    /// Em que quadro a captura acontece (`GDE_SNAPSHOT_FRAME`).
    snapshot_frame: u32,
    /// Em que quadro a Campanha avança uma etapa (`GDE_SNAPSHOT_STEP`).
    snapshot_step: Option<u32>,
    /// Ritmo forçado por `GDE_MOTION`, para medir e capturar as animações sem depender do foco.
    forced_pace: Option<Pace>,
    frames: u32,
}

impl App {
    /// Grava a config na mesma pasta e no mesmo formato do app em Electron.
    fn save(&self) {
        if let Err(err) = self.store.write(&self.config) {
            self.log.line(&format!("não deu para gravar a config: {err}"));
        }
    }

    /// O dicionário acompanha o idioma da interface e o do jogo, que decide os termos do jogo nos textos.
    fn sync_dict(&mut self) {
        self.dict = Dictionary::new(self.config.ui.lang).with_game(self.config.ui.game_names);
    }

    fn set_lang(&mut self, lang: UiLang) {
        if self.config.ui.lang == lang {
            return;
        }
        self.config.ui.lang = lang;
        // Os nomes que o app criou sozinho acompanham o idioma; o que o jogador renomeou fica.
        config::translate_defaults(&mut self.config, lang);
        self.sync_dict();
        if let Some(tray) = &self.tray {
            tray.set_lang(lang);
        }
        self.log.line(&format!("idioma da interface: {}", lang.tag()));
        self.save();
    }

    /// Registra de novo os atalhos da config na camada de sistema e conta às Configurações o que valeu. Chamado na
    /// abertura e a cada mudança que mexe nos atalhos — como o `registerHotkeys()` do app em Electron.
    fn register_hotkeys(&mut self) {
        let Some(platform) = self.platform.as_mut() else { return };
        let report = platform.set_hotkeys(&gde_platform::platform::bindings_from_config(&self.config));
        self.settings.set_hotkey_report(report);
    }

    /// Atende o que a tela de Configurações não resolve sozinha.
    fn settings_action(&mut self, action: settings::Action) -> Task<Message> {
        match action {
            settings::Action::None => {}
            settings::Action::Save => self.save(),
            settings::Action::Lang(lang) => self.set_lang(lang),
            // O lugar de fábrica depende do monitor, que é da raiz. Vai gravado, e não apagado: é o que o app em
            // Electron faz, e os dois leem o mesmo arquivo.
            settings::Action::ResetHud => self.reset_hud(),
            settings::Action::Hotkeys => {
                self.save();
                self.register_hotkeys();
            }
            settings::Action::Log => {
                self.save();
                self.start_watching();
            }
            settings::Action::ReloadLog => {
                self.start_watching();
                self.settings.set_logs(poe_paths::find_client_logs());
            }
            settings::Action::FindLogs => {
                self.settings.set_logs(poe_paths::find_client_logs());
                // Jogo pede duas coisas (os arquivos do log e as ligas): uma de cada vez.
                let next = self.settings.needs();
                return self.settings_action(next);
            }
            settings::Action::GameTitle => {
                self.save();
                let title = self.config.window.game_title.clone().unwrap_or_default();
                if let Some(platform) = self.platform.as_mut() {
                    platform.set_extra_title(&title);
                }
            }
            settings::Action::CheckAccess => self.settings.set_access(gde_platform::access::probe()),
            settings::Action::LoadLeagues => {
                let net = std::sync::Arc::clone(&self.net);
                return crate::net_task::blocking(
                    move || net.leagues(),
                    |answer| Message::Settings(settings::Message::Leagues(answer)),
                );
            }
            settings::Action::Show => {
                let next = self.settings.needs();
                return Task::batch([update(self, Message::Go(Tab::Settings)), self.settings_action(next)]);
            }
            settings::Action::Back(origin) => return update(self, Message::Go(Self::tab_of(origin))),
            settings::Action::OpenProject => self.open_url(gde_net::updater::PROJECT_PAGE),
        }
        Task::none()
    }

    /// O botão "Ajustes" de uma aba: abre as Configurações na seção dela, com o "‹ Voltar para {aba}".
    fn open_settings(&mut self, origin: settings::Origin) -> Task<Message> {
        let next = self.settings.open(origin.section(), Some(origin));
        Task::batch([update(self, Message::Go(Tab::Settings)), self.settings_action(next)])
    }

    /// A seção PoB2 das Configurações mostra o PoB2 achado: se ninguém procurou ainda (a aba PoB2 nunca abriu),
    /// procura agora, para a seção não dizer "não encontrado" sem ter olhado.
    fn scan_pob_for_settings(&mut self) {
        if self.tab == Tab::Settings && self.settings.section() == settings::Section::Pob {
            self.pob.ensure_scanned(&self.config);
        }
    }

    /// A aba de onde as Configurações foram abertas.
    const fn tab_of(origin: settings::Origin) -> Tab {
        match origin {
            settings::Origin::Campaign => Tab::Campaign,
            settings::Origin::Regex => Tab::Regex,
            settings::Origin::Maps => Tab::Maps,
            settings::Origin::Pob => Tab::Pob,
            settings::Origin::Tools => Tab::Tools,
            settings::Origin::Economy => Tab::Economy,
        }
    }

    /// As cotações do gasto da bancada de Craft: as oito categorias do poe.ninja, na liga da checagem de preço (vazia =
    /// a sugerida). Roda fora da interface; sem rede, a bancada fica com as que tinha (ou "sem cotação"). Categoria
    /// pedida há menos de 30 min, por esta ou por outra tela, vem do cache do `gde-net`, sem pedido novo.
    fn craft_prices(&self) -> Task<Message> {
        use gde_core::craft_prices::{CraftPrices, KINDS};
        let net = std::sync::Arc::clone(&self.net);
        let league = self.config.price.league.trim().to_owned();
        crate::net_task::blocking(
            move || {
                let league = if league.is_empty() { net.leagues().ok()?.suggested } else { league };
                let mut prices = CraftPrices::default();
                for kind in KINDS {
                    if let Ok(Some(ninja)) = net.ninja(&league, kind) {
                        let rate = ninja.rates.get("exalted").copied();
                        prices.add(kind, rate, ninja.lines.values().map(|line| (line.name.clone(), line.value)));
                    }
                }
                Some(prices)
            },
            |prices: Option<Option<CraftPrices>>| {
                Message::Craft(craft::Message::Prices(prices.flatten().unwrap_or_default()))
            },
        )
    }

    /// Começa a acompanhar o `Client.txt`: o escolhido nas Configurações, ou o mais recente que a
    /// busca achar (bibliotecas Steam e, como reserva, prefixo Proton).
    fn start_watching(&mut self) {
        let escolhido = self.config.log.file.clone();
        let arquivo = poe_paths::pick_client_log(escolhido.as_deref());
        match &arquivo {
            Some(caminho) => self.log.line(&format!("acompanhando o log: {}", caminho.display())),
            None => self.log.line("nenhum Client.txt encontrado; defina o arquivo nas Configurações"),
        }
        self.watcher.set_character(&self.config.log.character);
        let eventos = self.watcher.start(arquivo);
        self.apply_log(eventos);
    }

    /// Repassa os eventos do log para o estado do jogo e para o progresso.
    ///
    /// O guia, o cronômetro e o contador de mapas agem sobre eles.
    fn apply_log(&mut self, eventos: Vec<gde_platform::LogEvent>) {
        let personagem = self.config.log.character.clone();
        let agora = now_ms();
        for evento in eventos {
            let Some(sinal) = self.game.handle(&evento, &personagem) else { continue };
            self.map_log.signal(&sinal, &self.progress.data().atlas_maps, agora);
            if sinal == gde_platform::Signal::StatusChanged {
                self.log.line(&format!("leitura do log: {:?}", self.game.status));
            }
            if self.progress.signal(&sinal, &self.game, &self.config, agora) {
                self.log.line("o log mexeu no progresso (guia ou cronômetro)");
            }
            // Virou o ato ou acabou a campanha: a planilha acompanha, como no app em Electron.
            if self.progress.take_export() {
                let _ = self.export_csv();
            }
        }
    }

    /// O que o cronômetro precisa saber: foco, inatividade e onde o personagem está.
    fn timer_env(&self) -> gde_core::timer::TimerEnv {
        self.game.timer_env(&self.foreground, self.idle)
    }

    /// O guia pode ter andado: traz a etapa à vista e abre a ilustração do ato, se for preciso.
    ///
    /// Só com a Campanha aberta: rolar uma lista que não está na tela não faz efeito, e ela ficaria
    /// fora do lugar quando aparecesse. E só com a janela aberta: na bandeja a ilustração seria memória à toa.
    fn follow(&mut self) -> Task<Message> {
        if self.tab != Tab::Campaign || self.main_window().is_none() {
            return Task::none();
        }
        let follow = self.campaign.follow(self.theme, &self.progress.pages(&self.config));
        let mut tasks = Vec::new();
        if let Some(y) = follow.scroll {
            let offset = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y };
            tasks.push(iced::widget::operation::scroll_to(campaign::list_id(), offset));
        }
        if let Some(scene) = follow.art {
            tasks.push(Task::perform(async move { art::decode(scene) }, move |handle| {
                Message::Campaign(campaign::Message::Art(scene, handle))
            }));
        }
        Task::batch(tasks)
    }

    /// Quanto a janela principal pode se mexer agora.
    fn pace(&self) -> Pace {
        if let Some(forced) = self.forced_pace {
            return forced;
        }
        // A captura tem de sair igual toda vez: os enfeites aparecem parados e nada toca.
        if self.snapshot.is_some() {
            return Pace::POSED;
        }
        Pace::main(Conditions {
            choice: self.config.motion(),
            focused: self.focused,
            game_focused: self.foreground.available && self.foreground.poe_focused,
        })
    }

    /// Uma volta da camada de sistema.
    fn pulse(&mut self) {
        if let Some(plataforma) = &mut self.platform {
            // O foco em todo pulso: é ele que abre e fecha o filtro dos atalhos, e quem registra a
            // estratégia no `debug.log` (só quando muda) é a própria camada.
            self.foreground = plataforma.foreground();
            // Com o menu de macros à vista o teclado é dele: para o sistema, a janela da frente é a do Guia (no
            // Windows) ou nenhuma (no Linux). O jogador continua no jogo, e o HUD e o cronômetro não podem achar que
            // ele saiu. O mesmo com o campo de número da janela de preço aberto (no Linux ele pega o teclado), e
            // logo depois de ele fechar, enquanto o compositor devolve o foco: sem isto, a janela de preço fecharia.
            // Com outro programa na frente, o jogador saiu de verdade. No Windows o menu continua à vista: as teclas
            // dele já voltaram ao outro programa.
            let now = Instant::now();
            let price_holds = self.price.typing() || self.price_return.is_some_and(|until| now < until);
            if (self.ingame.holds_focus() || price_holds) && !self.foreground.poe_focused {
                if self.foreground.someone_else() {
                    self.ingame.other_window(plataforma.menu_keys_follow_focus());
                } else {
                    self.foreground.poe_focused = true;
                }
            }
            if self.pulses.is_multiple_of(4) {
                self.game_open = plataforma.game_window_exists();
                // Sem resposta do sistema vale 0: o cronômetro nunca pausa por inatividade.
                self.idle = plataforma.idle_seconds().unwrap_or(0.0);
            }
            // Sem resposta, a pergunta se repete em todo pulso: o HUD está esperando por ela.
            if self.pulses.is_multiple_of(4) || self.place.is_none() {
                self.place = plataforma.game_place();
                self.screen = self.place.as_ref().map_or(DEFAULT_SCREEN, |place| place.screen);
            }
        }

        if self.pulses.is_multiple_of(2) {
            let eventos = self.watcher.poll();
            if !eventos.is_empty() {
                self.apply_log(eventos);
            }
        }
        if self.pulses.is_multiple_of(4) {
            let env = self.timer_env();
            self.progress.pass(&self.config, &env, now_ms());
        }
        self.pulses = self.pulses.wrapping_add(1);
        self.quick();
        if let Some(overlays) = &mut self.overlays {
            overlays.watch();
        }
        self.rest_overlays(Instant::now());
    }

    /// Com o jogo fechado há [`GAME_GONE`] e nada por cima dele, o processo dos overlays é dispensado: parado,
    /// ele segura memória e placa de vídeo à toa. Sem saber se o jogo está aberto, ele fica.
    fn rest_overlays(&mut self, now: Instant) {
        let showing = self.hud_sent.is_some()
            || self.item_sent.is_some()
            || self.menu_sent.is_some()
            || self.price_sent.is_some()
            || self.desk.sent.is_some();
        if showing || self.game_open != Some(false) {
            self.idle_overlays = None;
            return;
        }
        let since = *self.idle_overlays.get_or_insert(now);
        if now.saturating_duration_since(since) >= GAME_GONE {
            self.idle_overlays = None;
            if let Some(overlays) = &mut self.overlays {
                overlays.rest();
            }
        }
    }

    // ── por cima do jogo ──

    /// Faz alguma coisa por cima do jogo, cumpre o que ela pedir e manda o que mudou aos overlays. Sem a
    /// camada de sistema não há o que fazer.
    fn play(&mut self, act: impl FnOnce(&mut InGame, &mut dyn Platform, &Scene<'_>)) {
        // Sem overlays não há onde mostrar, e o app nem olha a área de transferência; as macros, que não
        // mostram nada, seguem valendo.
        let Some(platform) = &mut self.platform else { return };
        let scene = Scene {
            now: Instant::now(),
            config: &self.config,
            view: self.progress.view(&self.config),
            screen: self.screen,
            monitor: self.place.as_ref().map_or("", |place| place.monitor.as_str()),
            clicks_blocked: self.place.as_ref().is_some_and(|place| place.clicks_blocked),
            focused: self.foreground.poe_focused,
        };
        act(&mut self.ingame, platform.as_mut(), &scene);
        for effect in self.ingame.take_effects() {
            self.carry_out(effect);
        }
        self.sync_overlays();
    }

    /// Uma volta do relógio rápido.
    fn quick(&mut self) {
        self.play(|ingame, platform, scene| ingame.tick(platform, scene));
        self.price_tick();
        self.card_tick();
        self.sync_overlays();
    }

    fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::Open(address) => {
                if let Err(err) = system::open_url(&address) {
                    self.log.line(&format!("não deu para abrir a página do item: {err}"));
                }
            }
            // O item copiado é de um cliente em português, e o jogador nunca escolheu o idioma do jogo.
            Effect::Portuguese => {
                self.config.ui.game_names = gde_core::config::GameNames::Pt;
                self.sync_dict();
                self.log.line("idioma do jogo detectado: português");
                self.save();
                // O popup que acabou de abrir já sai com os nomes em português.
                self.refresh_ingame();
            }
            Effect::LastRegex(id) => {
                self.config.regex.quick.last_id = Some(id);
                self.save();
            }
            Effect::Log(line) => self.log.line(line),
            Effect::Price { text, locked, spot, blocked } => {
                // A checagem de preço e o card do PoB2 dividem a janela: um nunca aparece junto com o outro.
                self.card.close();
                let names = self.progress.view(&self.config).data.names_reverse.clone();
                let ask = crate::price::Ask { text, locked, spot, blocked };
                let effects = self.price.start(ask, &self.config, &names, Instant::now());
                self.log.line(if locked { "checagem de preço aberta (sem fechar sozinha)" } else { "checagem de preço aberta" });
                self.price_effects(effects);
            }
            Effect::Pob { text, spot, blocked } => {
                self.price.close();
                self.pob.ensure_scanned(&self.config);
                let setup = self.pob.compare.setup();
                let warm = self.motor_used.is_some() && self.motor.running();
                self.card.start(&text, spot, blocked, setup, warm, Instant::now());
                self.log.line("comparador: card do PoB2 aberto");
            }
            Effect::Upgrade { text, class } => {
                self.card.close();
                self.tab = Tab::Pob;
                self.pob.ensure_scanned(&self.config);
                self.pob.upgrade_item(text, &class);
                self.log.line("comparador: busca de upgrade pedida pelo popup");
            }
        }
    }

    // ── o comparador com o PoB2 ──

    /// O atalho do comparador: copia o item debaixo do mouse; o card abre quando a cópia chegar (`Effect::Pob`).
    fn pob_key(&mut self) -> Task<Message> {
        if self.overlays.is_none() || self.card.just_opened(Instant::now()) {
            return Task::none();
        }
        self.play(|ingame, platform, scene| ingame.pob_compare(platform, scene));
        Task::none()
    }

    /// O pedido ao motor, com o que ele precisa para traduzir o item em português.
    fn pob_ask(&self, program: std::path::PathBuf, build: std::path::PathBuf, text: String) -> crate::comparator::Ask {
        let names = if gde_core::item_lang::is_pt_item_text(&text) {
            self.progress.view(&self.config).data.names_reverse.clone()
        } else {
            gde_core::data::ReverseNames::default()
        };
        crate::comparator::Ask {
            program,
            build,
            text,
            pt: self.price.pt_dicts(),
            api: self.net.clone(),
            names: std::sync::Arc::new(names),
        }
    }

    /// O pedido que o card deixou, numa thread. A resposta volta como mensagem.
    fn pob_jobs(&mut self) -> Task<Message> {
        let Some(job) = self.card.take_job() else { return Task::none() };
        let (program, build) = job.setup;
        let ask = self.pob_ask(program, build, job.text);
        let motor = self.motor.clone();
        let token = job.token;
        self.motor_used = Some(Instant::now());
        crate::net_task::blocking(move || motor.compare(ask), move |answer| Message::PobAnswer { card: Some(token), answer })
    }

    /// O item colado na aba PoB2: o mesmo motor, a resposta vai para a aba.
    fn pob_test(&mut self, text: String) -> Task<Message> {
        use crate::comparator::{Problem, Setup};
        match self.pob.compare.setup() {
            Setup::NoPob => {
                self.pob.compare.show(Err(Problem::NoPob), None);
                Task::none()
            }
            Setup::NoBuild(count) => {
                self.pob.compare.show(Err(Problem::NoBuild(count)), None);
                Task::none()
            }
            Setup::Ready { program, build } => {
                let ask = self.pob_ask(program, build, text);
                let motor = self.motor.clone();
                self.motor_used = Some(Instant::now());
                crate::net_task::blocking(move || motor.compare(ask), |answer| Message::PobAnswer { card: None, answer })
            }
        }
    }

    /// A resposta do PoB2.
    fn pob_answer(&mut self, card: Option<u64>, answer: Option<crate::comparator::Answer>) {
        use crate::comparator::{Answer, Problem};
        self.motor_used = Some(Instant::now());
        let answer = answer.unwrap_or_else(|| Answer {
            result: Err(Problem::Failed(gde_pob::Failure::new(gde_pob::Code::WorkerDied, "a thread do pedido caiu"))),
            pt: None,
        });
        if let Some(pt) = answer.pt {
            self.price.keep_pt(pt);
        }
        // Só o código vai para o registro: a mensagem do motor pode trazer caminhos da máquina.
        if let Err(Problem::Failed(failure)) = &answer.result {
            self.log.line(&format!("comparador: o PoB2 não comparou ({:?})", failure.code));
        }
        match card {
            Some(token) => {
                if self.card.done(token, answer.result.clone()) {
                    self.pob.compare.show(answer.result, Some(now_ms()));
                }
                self.sync_overlays();
            }
            None => self.pob.compare.show(answer.result, None),
        }
    }

    /// Um pedido da busca de upgrades.
    fn upgrade_action(&mut self, action: pob::upgrade::Action) -> Task<Message> {
        use pob::upgrade::Action;
        match action {
            Action::None | Action::Stop => Task::none(),
            Action::Start(ask) => self.upgrade_start(*ask),
            Action::Open(url) => {
                self.open_url(&url);
                Task::none()
            }
            Action::Copy(text) => {
                let task = self.copy(text);
                self.pob.upgrade.notice(self.dict.t("pob.trade.copied"));
                task
            }
            Action::Compare(text) => self.pob_test(text),
            Action::BuyFor { body, league } => {
                let api = self.net.clone();
                crate::net_task::blocking(
                    move || crate::upgrade_search::listing_url(api.as_ref(), &league, &body),
                    Message::UpgradeUrl,
                )
            }
        }
    }

    /// Abre a thread da busca de upgrades (o PoB2, o site e o PoB2 de novo); o progresso vai pelo `Shared`.
    fn upgrade_start(&mut self, ask: pob::upgrade::Ask) -> Task<Message> {
        use crate::comparator::{Problem, Setup};
        use crate::upgrade_search::SearchProblem;
        let (program, build) = match self.pob.compare.setup() {
            Setup::Ready { program, build } => (program, build),
            Setup::NoPob => {
                self.pob.upgrade.finished(Err(SearchProblem::Motor(Problem::NoPob)));
                return Task::none();
            }
            Setup::NoBuild(count) => {
                self.pob.upgrade.finished(Err(SearchProblem::Motor(Problem::NoBuild(count))));
                return Task::none();
            }
        };
        let names = match &ask.item {
            Some(text) if gde_core::item_lang::is_pt_item_text(text) => {
                self.progress.view(&self.config).data.names_reverse.clone()
            }
            _ => gde_core::data::ReverseNames::default(),
        };
        let request = crate::upgrade_search::Request {
            program,
            build,
            slot: ask.slot,
            item: ask.item,
            weights: ask.weights,
            options: ask.options,
            filters: ask.filters,
            wearable: ask.wearable,
            league: self.config.price.league.clone(),
            pt: self.price.pt_dicts(),
            api: self.net.clone(),
            names: std::sync::Arc::new(names),
        };
        let shared = std::sync::Arc::new(crate::upgrade_search::Shared::default());
        self.pob.upgrade.started(shared.clone());
        self.motor_used = Some(Instant::now());
        self.log.line("comparador: busca de upgrades começou");
        let motor = self.motor.clone();
        crate::net_task::blocking(
            move || Box::new(crate::upgrade_search::run(&motor, request, &shared, &std::thread::sleep)),
            Message::UpgradeDone,
        )
    }

    /// A busca de upgrades voltou. Só os números e os códigos vão para o registro.
    fn upgrade_done(&mut self, outcome: Option<Box<crate::upgrade_search::Outcome>>) {
        use crate::comparator::Problem;
        use crate::upgrade_search::SearchProblem;
        self.motor_used = Some(Instant::now());
        let outcome = outcome.map(|outcome| *outcome).unwrap_or_else(|| crate::upgrade_search::Outcome {
            result: Err(SearchProblem::Motor(Problem::Failed(gde_pob::Failure::new(
                gde_pob::Code::WorkerDied,
                "a thread da busca caiu",
            )))),
            pt: None,
        });
        if let Some(pt) = outcome.pt {
            self.price.keep_pt(pt);
        }
        match &outcome.result {
            Ok(found) => self.log.line(&format!(
                "comparador: busca de upgrades com {} anúncios simulados de {} achados (parou: {}, cortada: {}, ajustes: {})",
                found.candidates.len(),
                found.total,
                found.stopped,
                found.shrunk,
                found.adjusted
            )),
            Err(SearchProblem::Motor(Problem::Failed(failure))) => {
                self.log.line(&format!("comparador: a busca de upgrades não saiu ({:?})", failure.code));
            }
            Err(SearchProblem::Net(err)) => self.log.line(&format!("comparador: a busca de upgrades não saiu ({err})")),
            Err(other) => self.log.line(&format!("comparador: a busca de upgrades não saiu ({other:?})")),
        }
        self.pob.upgrade.finished(outcome.result);
    }

    /// O PoB2 parado há [`crate::comparator::IDLE`] fecha sozinho, numa thread (o fechamento espera o processo sair).
    fn pob_idle(&mut self) -> Task<Message> {
        let Some(used) = self.motor_used else { return Task::none() };
        if self.motor_closing
            || used.elapsed() < crate::comparator::IDLE
            || self.card.busy()
            || self.pob.upgrade.running()
        {
            return Task::none();
        }
        self.motor_closing = true;
        let motor = self.motor.clone();
        crate::net_task::blocking(
            move || motor.close_if_idle(crate::comparator::IDLE),
            |closed| Message::PobClosed(closed.unwrap_or(false)),
        )
    }

    /// Em quantos minutos o PoB2 fecha sozinho (`None`: fechado).
    fn pob_closes_in(&self) -> Option<u64> {
        let used = self.motor_used?;
        let left = crate::comparator::IDLE.saturating_sub(used.elapsed());
        Some(left.as_secs().div_ceil(60))
    }

    /// Um clique no card (o ×, um slot, todas as diferenças, abrir a janela).
    fn card_command(&mut self, command: overlays::price::PriceCommand) -> Task<Message> {
        use overlays::price::PriceCommand;
        let task = match command {
            PriceCommand::Close => {
                self.card.close();
                Task::none()
            }
            PriceCommand::Pob(command) => match self.card.command(command) {
                Some(crate::comparator::CardEffect::OpenWindow) => {
                    if let Some(outcome) = self.card.outcome() {
                        self.pob.compare.show(Ok(outcome.clone()), Some(now_ms()));
                    }
                    self.card.close();
                    self.tab = Tab::Pob;
                    self.pob.show(pob::Sub::Compare);
                    self.pob.opened(&self.config);
                    self.show()
                }
                None => Task::none(),
            },
            _ => Task::none(),
        };
        self.sync_overlays();
        task
    }

    /// O card some sozinho? O mesmo da janela de preço que fecha sozinha.
    fn card_tick(&mut self) {
        if !self.card.is_open() {
            return;
        }
        let cursor = self.platform.as_mut().and_then(|platform| platform.cursor());
        let focused = !self.foreground.available || self.foreground.poe_focused;
        let accel = &self.config.hotkeys.pob_compare;
        let holding = self.platform.as_mut().is_some_and(|platform| platform.holding(accel));
        if self.card.tick(Instant::now(), cursor, focused, holding) {
            self.log.line("comparador: card fechado (mouse longe ou outra janela na frente)");
        }
    }

    // ── a checagem de preço ──

    /// O atalho da checagem de preço. O de "sem fechar sozinha" com ela aberta assim fecha; senão, o item
    /// debaixo do mouse é copiado e a janela abre quando a cópia chegar (`Effect::Price`).
    fn price_key(&mut self, locked: bool) -> Task<Message> {
        if !self.config.price.enabled || self.overlays.is_none() {
            return Task::none();
        }
        // A tecla segurada se repete: logo depois de abrir, o atalho não conta.
        if self.price.just_opened(Instant::now()) {
            return Task::none();
        }
        if locked && self.price.is_locked() {
            self.price.close();
            self.sync_overlays();
            return Task::none();
        }
        self.play(|ingame, platform, scene| ingame.price_check(locked, platform, scene));
        Task::none()
    }

    /// O que a checagem de preço pediu ao app.
    fn price_effects(&mut self, effects: Vec<crate::price::Effect>) {
        for effect in effects {
            match effect {
                // O pedido já está guardado no estado; sai pelo `price_jobs`.
                crate::price::Effect::Run(_) => {}
                crate::price::Effect::Open(address) => {
                    if let Err(err) = system::open_url(&address) {
                        self.log.line(&format!("não deu para abrir o site de trade: {err}"));
                    }
                }
                crate::price::Effect::Log(line) => self.log.line(line),
            }
        }
    }

    /// Os pedidos à rede que a checagem de preço deixou, cada um numa thread. A resposta volta como mensagem.
    fn price_jobs(&mut self) -> Task<Message> {
        let jobs = self.price.take_jobs();
        Task::batch(jobs.into_iter().map(|job| {
            let api = self.net.clone();
            let token = crate::price::token_of(&job);
            crate::net_task::blocking(
                move || crate::price::run(job, api.as_ref()),
                move |answer| Message::Price(answer.unwrap_or(crate::price::Message::Lost(token))),
            )
        }))
    }

    /// A janela de preço some sozinha? O mouse longe (no modo comum) ou outra janela na frente do jogo.
    fn price_tick(&mut self) {
        if !self.price.is_open() {
            return;
        }
        let cursor = self.platform.as_mut().and_then(|platform| platform.cursor());
        let focused = !self.foreground.available || self.foreground.poe_focused;
        // Segurar um modificador do atalho (o Ctrl ou o Alt do Ctrl+Alt+D) mantém aberta a que fecha sozinha.
        let accel = &self.config.hotkeys.price_check;
        let holding =
            !self.price.is_locked() && self.platform.as_mut().is_some_and(|platform| platform.holding(accel));
        if self.price.tick(Instant::now(), cursor, focused, holding) {
            self.log.line("checagem de preço fechada (mouse longe ou outra janela na frente)");
        }
    }

    // ── a busca de pedras-guia no site de trade (aba Mapas) ──

    /// Manda ao site a busca com os critérios da regex, numa thread, e a resposta volta como `MapTrade`. Liga e tipo de
    /// anúncio são os dos ajustes da checagem de preço (liga vazia: a sugerida pelo site, como lá).
    fn map_trade(&mut self) -> Task<Message> {
        let trade = gde_core::maps::trade_search_by(
            &self.progress.data().map_mods,
            &self.config.map_info,
            self.map_log.search(),
            self.config.price.listing,
        );
        if trade.is_empty() {
            return Task::none();
        }
        // A regex da aba vai junto para a área de transferência: no vendedor, o jogador cola na busca e acha de uma vez
        // as pedras-guia que comprou (ideia do `upstream`). O aviso de "copiado" é o mesmo do botão Copiar.
        let copy = match self.map_trade_regex() {
            Some(regex) => self.copy(regex),
            None => Task::none(),
        };
        self.maps.trade_sent();
        let league = self.config.price.league.trim().to_owned();
        let api = std::sync::Arc::clone(&self.net);
        let search = crate::net_task::blocking(
            move || {
                let league = if league.is_empty() { api.leagues()?.suggested } else { league };
                let found = api.search(&league, &trade.query)?;
                let url = gde_core::price_check::trade_url(&league, &found.id);
                if url.is_empty() {
                    return Err(gde_net::NetError::new(gde_net::NetErrorKind::Parse));
                }
                Ok(url)
            },
            |answer| {
                Message::MapTrade(answer.unwrap_or_else(|| Err(gde_net::NetError::new(gde_net::NetErrorKind::Parse))))
            },
        );
        Task::batch([copy, search])
    }

    /// A busca da aba Mapas (a mesma da subaba Busca), quando há uma e ela cabe no campo do jogo.
    fn map_trade_regex(&self) -> Option<String> {
        let data = self.progress.data();
        let text =
            gde_core::maps::search_by(&data.map_mods, data.map_tokens(), &self.config.map_info, self.map_log.search())
                .text;
        (!text.is_empty() && text.chars().count() <= gde_core::regex_tools::SEARCH_LIMIT).then_some(text)
    }

    /// A resposta do site: abre o navegador e conta à aba Mapas como foi.
    fn map_trade_done(&mut self, answer: Result<String, gde_net::NetError>) {
        let outcome = match answer {
            Ok(url) => match system::open_url(&url) {
                Ok(()) => {
                    self.log.line("busca de pedras-guia aberta no site de trade");
                    Ok(())
                }
                Err(err) => {
                    self.log.line(&format!("não deu para abrir o site de trade: {err}"));
                    Err((self.dict.t("mp.trade.noBrowser"), None))
                }
            },
            Err(err) => {
                self.log.line(&format!("busca de pedras-guia no site de trade falhou: {:?}", err.kind));
                Err((crate::net_text::error_text(self.dict, &err), err.retry))
            }
        };
        self.maps.trade_done(outcome, Instant::now());
    }

    /// Abre no navegador um endereço que uma tela pediu (o guia de uma build, uma fonte de um guia).
    fn open_url(&self, url: &str) {
        if let Err(err) = system::open_url(url) {
            self.log.line(&format!("não deu para abrir o endereço: {err}"));
        }
    }

    /// Põe um texto na área de transferência, a pedido de uma tela, e conta a ela se deu certo.
    ///
    /// Quem escreve é a camada de sistema. Sem ela (ou se recusar), sobra a da janela, que não diz se conseguiu.
    fn copy(&mut self, text: String) -> Task<Message> {
        let written = self.platform.as_mut().map(|platform| platform.set_clipboard_text(&text));
        let (done, task) = match written {
            Some(done) => (done, Task::none()),
            None => (true, iced::clipboard::write(text)),
        };
        match self.tab {
            Tab::Maps => self.maps.copied(done, self.dict, Instant::now()),
            Tab::Guides => self.guides.copied(done, self.dict, Instant::now()),
            Tab::Craft => self.craft.copied(done, self.dict, Instant::now()),
            _ => self.regex.copied(done, self.dict, Instant::now()),
        }
        task
    }

    /// Um ajuste mudou: o que está à vista por cima do jogo acompanha na hora.
    fn refresh_ingame(&mut self) {
        self.play(|ingame, _, scene| ingame.refresh(scene));
        self.sync_overlays();
    }

    /// Manda aos overlays o que mudou.
    fn sync_overlays(&mut self) {
        self.sync_hud();
        self.sync_widgets();
        let Some(overlays) = &mut self.overlays else { return };
        // Saindo, nada novo aparece. Não entregue fica por mandar: a próxima volta tenta de novo.
        let item = self.ingame.item_frame().filter(|_| !self.quitting);
        if item != self.item_sent.as_ref() && overlays.item(item.cloned()) {
            self.item_sent = item.cloned();
        }
        let menu = self.ingame.menu_frame().filter(|_| !self.quitting);
        if menu != self.menu_sent.as_ref() && overlays.menu(menu.cloned()) {
            self.menu_sent = menu.cloned();
        }
        // No Windows o menu não pega o teclado: as teclas dele ficam registradas como atalhos enquanto ele está à vista.
        // Fechado, elas saem do registro aqui mesmo, antes de qualquer tecla ir ao jogo (o Enter da macro de chat).
        let menu_keys = menu.is_some() && self.menu_sent.is_some();
        if let Some(platform) = &mut self.platform {
            platform.set_menu_keys(menu_keys);
        }
        // O card do PoB2 mora na janela de preço: aberto, é ele que vai.
        let price = self
            .card
            .frame(&self.config)
            .or_else(|| self.price.frame(&self.config, self.progress.data(), now_ms()))
            .filter(|_| !self.quitting);
        if price != self.price_sent && overlays.price(price.clone()) {
            self.price_sent = price;
        }
        // O campo de número aberto: no Windows as teclas dele ficam registradas como atalhos enquanto ele está aberto, e
        // saem na hora em que ele fecha. Com um menu à vista, as teclas são do menu.
        let typing = self.price.typing() && self.price_sent.is_some() && !menu_keys;
        if self.price_typing && !typing {
            self.price_return = Some(Instant::now() + PRICE_RETURN);
        }
        self.price_typing = typing;
        if let Some(platform) = &mut self.platform {
            platform.set_typing_keys(typing);
        }
    }

    /// Manda aos widgets de alarme e de nota o que mudou.
    fn sync_widgets(&mut self) {
        let Some(overlays) = &mut self.overlays else { return };
        // Porte do `evalWidgets`: com o jogo ou o Guia em primeiro plano (sem saber, aparecem).
        let in_game = !self.foreground.available || self.foreground.poe_focused || self.focused;
        let monitor = self.place.as_ref().map_or("", |place| place.monitor.as_str());
        let frame = self
            .desk
            .frame(&self.config, monitor, self.screen, in_game, now_ms() as f64)
            .filter(|_| !self.quitting && !waiting_for_place(self.platform.is_some(), self.place.is_some(), self.pulses));
        if frame != self.desk.sent && overlays.widgets(frame.clone()) {
            self.desk.sent = frame;
        }
    }

    // ── o HUD ──

    /// O HUD deve estar à vista agora?
    fn hud_gate(&self) -> HudGate<'_> {
        HudGate {
            enabled: self.config.hud.enabled,
            only_with_game: self.config.hud.only_with_game,
            hide_outside_campaign: self.config.hud.hide_outside_campaign,
            // Sem conseguir ler o log o app não sabe onde o personagem está: área velha não vale.
            area_id: self.game.area_id.as_deref().filter(|_| self.game.status == LogStatus::Ok),
            at_login: self.game.on_login_screen,
            focus_available: self.foreground.available,
            game_focused: self.foreground.poe_focused,
        }
    }

    /// O que o HUD deve mostrar. `None` = nada.
    fn hud_frame(&self) -> Option<HudFrame> {
        let waiting = waiting_for_place(self.platform.is_some(), self.place.is_some(), self.pulses);
        if self.quitting || waiting || !self.hud_gate().visible() {
            return None;
        }
        let pages = self.progress.pages(&self.config);
        let env = self.timer_env();
        let mut snap = hud::snapshot(hud::HudInput {
            view: self.progress.view(&self.config),
            dict: self.dict,
            cfg: &self.config,
            pages: &pages,
            timer: self.progress.timer(),
            timer_env: &env,
            level: self.progress.level(&self.game),
            area_id: self.game.area_id.as_deref(),
            // Os alarmes da aba Ferramentas: até três, no rodapé.
            alarms: self.desk.hud_alarms(now_ms() as f64),
        });
        snap.clicks_blocked = self.place.as_ref().is_some_and(|place| place.clicks_blocked);
        Some(HudFrame {
            snap,
            lang: self.config.ui.lang,
            names: self.config.ui.game_names,
            motion: self.config.motion(),
            monitor: self.place.as_ref().map_or_else(String::new, |place| place.monitor.clone()),
            screen: self.screen,
            scale: self.config.hud.scale,
            place: HudFrame::place_for(self.screen, &self.config.hud),
        })
    }

    /// Manda o retrato do HUD, se ele mudou.
    fn sync_hud(&mut self) {
        if self.overlays.is_none() {
            return;
        }
        let frame = self.hud_frame();
        if frame == self.hud_sent {
            return;
        }
        // Não entregue (o processo caiu vezes demais) fica por mandar: o próximo pulso tenta de novo.
        let delivered = self.overlays.as_mut().is_some_and(|overlays| overlays.hud(frame.clone()));
        if delivered {
            self.hud_sent = frame;
        }
    }

    /// Grava a planilha das campanhas e devolve onde ela ficou.
    fn export_csv(&self) -> Result<String, String> {
        let done = exports::save_csv(&self.exports, exports::CAMPAIGNS, &self.progress.csv(&self.config));
        match done {
            Ok(file) => Ok(file.display().to_string()),
            Err(err) => {
                self.log.line(&format!("não deu para gravar a planilha das campanhas: {err}"));
                Err(err.to_string())
            }
        }
    }

    /// Devolve o HUD ao lugar de fábrica. O lugar depende do monitor, e vai gravado, e não apagado: é o que o
    /// app em Electron faz, e os dois leem o mesmo arquivo.
    fn reset_hud(&mut self) {
        let size = overlay::hud_size(self.screen, self.config.hud.scale);
        let home = overlay::default_hud_position(self.screen, self.config.hud.scale);
        self.place_hud(overlay::Rect { x: home.x, y: home.y, width: size.0, height: size.1 });
    }

    /// Grava onde o HUD mora.
    fn place_hud(&mut self, rect: overlay::Rect) {
        let (pos, height, version) = overlay::hud_saved_position(rect);
        self.config.hud.pos = Some(pos);
        self.config.hud.pos_h = Some(height);
        self.config.hud.pos_v = Some(version);
        self.save();
    }

    /// Liga ou desliga o HUD, como a chave das Configurações.
    fn set_hud(&mut self, on: bool) {
        self.config.hud.enabled = on;
        self.log.line(if on { "HUD ligado" } else { "HUD desligado" });
        self.save();
    }

    /// O que o jogador pediu num overlay (ou por um atalho, que faz o mesmo que o botão).
    fn overlay_event(&mut self, event: overlays::Event) -> Task<Message> {
        let agora = now_ms();
        let task = match event {
            overlays::Event::Command(HudCommand::Prev) => {
                self.progress.prev(&self.config, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::Next) => {
                self.progress.next(&self.config, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::Pause) => {
                let env = self.timer_env();
                self.progress.toggle_timer(&self.config, &env, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::OpenRoute) => {
                let open = self.show();
                Task::batch([open, update(self, Message::Go(Tab::Campaign))])
            }
            overlays::Event::Command(HudCommand::Close) => {
                self.set_hud(false);
                Task::none()
            }
            overlays::Event::Moved(rect) => {
                self.place_hud(rect);
                Task::none()
            }
            overlays::Event::Item(command) => {
                if let ItemCommand::Rank(id) = &command {
                    item_card::cycle_rank(&mut self.config, id);
                    self.save();
                }
                self.play(|ingame, _, scene| ingame.item_command(&command, scene));
                // "Comparar no PoB2" deixa o pedido do card; "Buscar upgrade" pede a janela do Guia.
                let reveal = if self.pob.take_reveal() { self.show() } else { Task::none() };
                return Task::batch([self.pob_jobs(), reveal]);
            }
            overlays::Event::ItemPlaced(rect) => {
                self.ingame.item_placed(rect);
                return Task::none();
            }
            overlays::Event::Macro(row) => {
                self.play(|ingame, _, scene| ingame.choose(row, scene));
                return Task::none();
            }
            overlays::Event::Regex { id, variant } => {
                self.play(|ingame, platform, scene| ingame.choose_regex(&id, variant, platform, scene));
                return Task::none();
            }
            overlays::Event::MenuClose => {
                self.play(|ingame, _, scene| ingame.close_menu(scene.now));
                return Task::none();
            }
            overlays::Event::Price(command) if self.card.is_open() => return self.card_command(command),
            overlays::Event::Price(command) => {
                return update(self, Message::Price(crate::price::Message::Command(command)));
            }
            overlays::Event::PricePlaced(rect) => {
                if self.card.is_open() {
                    self.card.placed(rect);
                } else {
                    self.price.placed(rect);
                }
                return Task::none();
            }
            overlays::Event::Lost => {
                // Esquecer o que foi mandado faz o próximo pulso abrir o HUD de novo. O popup e o menu não
                // voltam: eram uma resposta a algo que o jogador fez agora.
                self.hud_sent = None;
                self.item_sent = None;
                self.menu_sent = None;
                self.price_sent = None;
                self.price.close();
                self.card.close();
                self.desk.sent = None;
                self.ingame.lost(Instant::now());
                return Task::none();
            }
            overlays::Event::Widget(command) => {
                self.desk.command(&command, agora as f64);
                self.sync_overlays();
                return Task::none();
            }
            overlays::Event::WidgetMoved(kind, at) => {
                self.desk.moved(kind, at);
                return Task::none();
            }
        };
        self.sync_hud();
        Task::batch([task, self.follow()])
    }

    /// A janela principal, se ela existir agora.
    fn main_window(&self) -> Option<window::Id> {
        self.windows.iter().find(|(_, surface)| **surface == Surface::Main).map(|(id, _)| *id)
    }

    /// O que esta janela desenha. Id fora do mapa cai na principal: é melhor desenhar o app do que
    /// uma janela em branco.
    fn surface(&self, window: window::Id) -> Surface {
        self.windows.get(&window).copied().unwrap_or(Surface::Main)
    }

    /// Abre a janela principal e registra o id no mapa.
    ///
    /// O id vem **na hora** — `window::open` devolve `(Id, Task<Id>)` —, então o `App` já sabe qual
    /// é a janela principal antes de ela existir; o `Task` só avisa quando ela abriu de fato.
    fn open_main(&mut self) -> Task<window::Id> {
        let (id, opened) = window::open(main_window_settings(&self.config, self.size));
        self.windows.insert(id, Surface::Main);
        self.opening = Some((id, Instant::now()));
        opened
    }

    /// Abre uma janela principal nova. Quem a deixa pronta é o [`Message::Opened`].
    fn open_new(&mut self) -> Task<Message> {
        // Janela nova, lista nova: ela nasce no topo.
        self.campaign.reopened();
        let opened = self.open_main().map(Message::Opened);
        // As capas soltas ao fechar voltam, se a janela reabrir na aba delas.
        let art = match self.tab {
            Tab::Guides => self.guides.load_art().map(Message::Guides),
            Tab::Builds => self.builds.load_art().map(Message::Builds),
            _ => Task::none(),
        };
        Task::batch([opened, self.follow(), art])
    }

    /// A janela principal fechou: o que só serve para a tela sai da memória (a ilustração do ato, as capas dos
    /// Guias e das Builds, a prévia das Configurações). Tudo volta a ser aberto quando a tela aparecer de novo.
    fn release_art(&mut self) {
        self.campaign.release_art();
        self.guides.release_art();
        self.builds.release_art();
        self.settings.release_art();
    }

    /// Tira a janela principal do mapa, para ninguém mais falar com ela, e devolve o id para fechar.
    fn forget_main(&mut self) -> Option<window::Id> {
        let id = self.main_window()?;
        self.windows.remove(&id);
        self.focused = false;
        self.minimized = false;
        self.maximized = false;
        Some(id)
    }

    /// A única saída do app.
    ///
    /// Com o `daemon` o processo não morre quando a última janela fecha: um caminho de saída que
    /// esqueça o `exit()` deixa o Guia rodando invisível depois de o jogador fechar tudo.
    fn quit(&mut self, reason: &str) -> Task<Message> {
        self.quitting = true;
        self.visible = false;
        // Os últimos segundos do cronômetro e da passada aberta ainda podem estar só na memória.
        self.progress.flush(now_ms());
        self.map_log.leave(now_ms());
        // O que era do jogador na área de transferência volta para lá antes de o app acabar.
        if let Some(platform) = &mut self.platform {
            self.ingame.finish(platform.as_mut());
        }
        // O HUD some antes de o app acabar.
        if let Some(mut overlays) = self.overlays.take() {
            overlays.close();
        }
        self.log.line(&format!("saindo: {reason}"));
        self.leave()
    }

    /// Encerra o laço do iced, quando pode. É o único `iced::exit()` deste arquivo, e só o [`App::quit`] (agora
    /// ou quando a janela que o segurava nascer) chega aqui.
    ///
    /// **Com uma janela nascendo não se sai.** O iced 0.14 cria a janela no meio de uma volta do laço e, se a
    /// ordem de sair chega nessa mesma volta, ele usa um laço já terminado: o app entraria em pânico em vez de
    /// encerrar (visto com cliques seguidos na bandeja e o "Sair" logo depois).
    fn leave(&mut self) -> Task<Message> {
        if self.opening.is_some_and(|(_, since)| since.elapsed() < BIRTH) {
            return Task::none();
        }
        self.opening = None;
        machine::before_exit();
        iced::exit()
    }

    /// Uma janela nasceu ou deixou de existir. Se era ela que segurava a saída, o app sai agora.
    fn born(&mut self, id: window::Id) -> Task<Message> {
        self.opening.take_if(|(opening, _)| *opening == id);
        if self.quitting { self.leave() } else { Task::none() }
    }

    fn show(&mut self) -> Task<Message> {
        // Depois do "Sair" não se abre mais janela: ela nasceria num app que está encerrando.
        if self.quitting {
            return Task::none();
        }
        self.visible = true;
        match self.main_window() {
            // Já está na frente do jogador.
            Some(_) if self.focused => Task::none(),
            Some(id) if self.can_raise => {
                self.minimized = false;
                Task::batch([window::minimize(id, false), window::gain_focus(id)])
            }
            // Minimizada ou atrás do jogo, e o sistema não deixa trazê-la: abre outra e fecha esta. Nessa
            // ordem, para a conexão gráfica não ser desfeita e refeita no caminho.
            Some(_) => {
                let old = self.forget_main();
                let open = self.open_new();
                open.chain(old.map_or_else(Task::none, window::close))
            }
            // Com o `daemon`, "mostrar" às vezes quer dizer **criar**: escondido não existe janela
            // nenhuma até o jogador pedir pela bandeja.
            None => self.open_new(),
        }
    }

    /// Fecha a janela e continua em segundo plano, na bandeja — como um programa de torrent.
    ///
    /// A janela é **fechada de verdade**, não escondida: no Wayland esconder não existe (a função da
    /// biblioteca é vazia, e a janela ficava na tela). De quebra, a placa de vídeo fica livre para o jogo.
    /// Só o "Sair" da bandeja encerra o app ([`App::quit`]).
    fn hide(&mut self) -> Task<Message> {
        self.visible = false;
        match self.forget_main() {
            Some(id) => {
                self.release_art();
                self.log.line("janela fechada; o Guia segue na bandeja");
                window::close(id)
            }
            None => Task::none(),
        }
    }

    /// O X da janela. Sem ícone na bandeja não haveria como voltar nem como sair: aí ele encerra.
    fn close_window(&mut self) -> Task<Message> {
        if self.tray.is_none() {
            return self.quit("janela fechada, e não há bandeja para onde ir");
        }
        self.hide()
    }
}

/// Pergunta o tamanho e a escala de uma janela que acabou de abrir.
fn measure(id: window::Id) -> Task<Message> {
    Task::batch([
        window::size(id).map(Message::Resized),
        window::scale_factor(id).map(move |scale| Message::Monitor(id, scale)),
    ])
}

/// O que a aba Craft pede à raiz.
///
/// - Copiar: o item da bancada vai para a área de transferência.
/// - Colar (o botão Colar ou o Ctrl+V do Planejador): **uma** leitura da área de transferência pela janela do Guia, que
///   está em foco porque o clique ou a tecla vieram dela (docs/POLITICAS_GGG.md). Não passa pela camada de sistema, que só
///   lê com o jogo em foco, para a consulta de preço.
/// - Uma conta do Planejador: roda numa thread fora da interface e volta como mensagem.
fn craft_action(app: &mut App, action: craft::Action) -> Task<Message> {
    match action {
        craft::Action::None => Task::none(),
        craft::Action::Copy(text) => app.copy(text),
        craft::Action::Paste => iced::clipboard::read().map(|text| Message::Craft(craft::Message::pasted(text))),
        craft::Action::Work(job) => {
            let lost = job.lost();
            crate::net_task::blocking(move || job.run(), move |done| Message::Craft(done.unwrap_or(lost)))
        }
    }
}

fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Ready => {
            // No app em Electron a leitura do log começa quando a interface avisa que está pronta
            // (`log:restart`); aqui o aviso é a janela existir — ou, começando escondido, a
            // abertura ter terminado sem janela nenhuma.
            app.start_watching();
            // Os atalhos da config, no modo que a camada de sistema abriu (Configurações → Atalhos), e se o Guia tem
            // acesso ao teclado (só abre e fecha os dispositivos, sem ler nada).
            app.register_hotkeys();
            app.settings.set_access(gde_platform::access::probe());
            let follow = app.follow();
            let measured = app.main_window().map_or_else(Task::none, measure);
            // O atualizador olha a última Release 8 s depois de abrir (e a cada 6 h, pela assinatura).
            let check = if app.config.updates.auto_check && app.snapshot.is_none() {
                crate::net_task::blocking(
                    || std::thread::sleep(updates::FIRST_CHECK),
                    |_| Message::Updates(updates::Message::Check),
                )
            } else {
                Task::none()
            };
            // As listas do site de trade, a liga e as moedas chegam antes da primeira checagem de preço (o `warmUp`
            // do app em Electron, 4 s depois de abrir). Quem joga em português já leva as listas do site br.
            let warm = if app.config.price.enabled && app.snapshot.is_none() {
                let net = std::sync::Arc::clone(&app.net);
                let league = app.config.price.league.clone();
                let pt = app.config.ui.game_names == gde_core::config::GameNames::Pt;
                crate::net_task::blocking(
                    move || {
                        std::thread::sleep(Duration::from_secs(4));
                        net.warm_up(&league, pt);
                    },
                    |_| (),
                )
                .discard()
            } else {
                Task::none()
            };
            Task::batch([measured, follow, check, warm])
        }
        // Pedir para fechar uma janela que ainda está nascendo não faz nada, e ela apareceria depois, sem
        // dono: com dois cliques rápidos no ícone sobrava uma na tela. A que nasce indesejada fecha aqui.
        Message::Opened(id) => {
            let leave = app.born(id);
            if app.quitting {
                leave
            } else if app.windows.contains_key(&id) {
                Task::batch([window::gain_focus(id), measure(id)])
            } else {
                window::close(id)
            }
        }
        Message::Resized(size) => {
            // Janela no meio de abrir ou de fechar pode dizer zero: não é um tamanho.
            if size.width >= 1.0 && size.height >= 1.0 {
                // A escala de texto acompanha a largura, como o `clamp()` do styles.scss.
                app.theme = Theme::for_width(size.width);
                app.size = Some(size);
            }
            // Maximizar e voltar também mudam o tamanho, e o iced não tem aviso próprio para isso: pergunta-se aqui.
            match app.main_window() {
                Some(id) => window::is_maximized(id).map(Message::Maximized),
                None => Task::none(),
            }
        }
        // Fechada por fora (o compositor a derrubou): sai do mapa, ou a bandeja falaria com um id morto. A
        // que o próprio app fechou já saiu, e o aviso atrasado dela não mexe na que está à vista.
        Message::WindowClosed(id) => {
            if app.windows.remove(&id) == Some(Surface::Main) {
                app.release_art();
                app.visible = false;
                app.focused = false;
                app.minimized = false;
                app.maximized = false;
            }
            app.born(id)
        }
        // Só a principal conta: o foco indo para um overlay é justamente o que para os enfeites.
        Message::Focus(id, focused) => {
            if app.windows.get(&id) == Some(&Surface::Main) {
                app.focused = focused;
                // Em foco, não está minimizada: o jogador a trouxe de volta pela barra do sistema.
                app.minimized &= !focused;
            }
            Task::none()
        }
        Message::FocusField { back } => {
            if back {
                iced::widget::operation::focus_previous()
            } else {
                iced::widget::operation::focus_next()
            }
        }
        Message::Monitor(id, scale) => {
            if app.windows.get(&id) == Some(&Surface::Main) && scale.is_finite() && scale > 0.0 {
                app.monitor = scale;
            }
            Task::none()
        }
        Message::Go(tab) => {
            if app.tab != tab {
                app.tab = tab;
                // A lista da rota nasce de novo, no topo: a etapa de agora volta a ser procurada.
                app.campaign.reopened();
            }
            // O "‹ Voltar para {aba}" só vale enquanto o jogador não sai das Configurações por outro caminho.
            if tab != Tab::Settings {
                app.settings.forget_origin();
            }
            // As capas dos guias e as imagens das builds abrem fora da interface, na primeira visita; a Economia pede
            // as ligas e os preços na primeira vez que abre (o `ngOnInit` do app em Electron).
            let opened = match tab {
                Tab::Guides => app.guides.load_art().map(Message::Guides),
                Tab::Builds => app.builds.load_art().map(Message::Builds),
                Tab::Economy => update(app, Message::Economy(economy::Message::Opened)),
                Tab::Settings => {
                    app.scan_pob_for_settings();
                    Task::none()
                }
                Tab::Pob => {
                    app.pob.opened(&app.config);
                    Task::none()
                }
                // Como o `loadPrices()` do Craft de lá: na primeira vez que a bancada abre, as cotações do gasto; depois,
                // de novo quando elas passam de 30 min (o pulso também renova, com a aba aberta).
                Tab::Craft if app.craft.wants_prices(Instant::now(), true) => app.craft_prices(),
                _ => Task::none(),
            };
            Task::batch([app.follow(), opened])
        }
        Message::DragWindow => match app.main_window() {
            Some(id) => window::drag(id),
            None => Task::none(),
        },
        // O sistema muda o tamanho enquanto o botão estiver apertado; o tamanho novo chega pelo `Resized`.
        Message::ResizeWindow(direction) => match app.main_window() {
            Some(id) => window::drag_resize(id, direction),
            None => Task::none(),
        },
        Message::Maximized(maximized) => {
            app.maximized = maximized;
            Task::none()
        }
        // Só o pedido: o `maximized` muda quando o tamanho novo chega pelo `Resized`, que pergunta ao sistema. Se ele
        // recusar, o botão e as bordas de puxar continuam dizendo a verdade.
        Message::ToggleMaximize => match app.main_window() {
            Some(id) => window::maximize(id, !app.maximized),
            None => Task::none(),
        },
        Message::Minimize => match app.main_window() {
            Some(id) => {
                app.minimized = true;
                window::minimize(id, true)
            }
            None => Task::none(),
        },
        // Fechar no X fecha a janela e não o app, que segue na bandeja.
        Message::HideToTray => app.close_window(),
        // A tela resolve o que é dela e diz o que falta; quem grava e quem fala com a bandeja
        // é a raiz. É só isto que cada tela nova acrescenta aqui.
        // O cartão do atualizador nas Configurações é o mesmo atualizador da barra de estado.
        Message::Settings(settings::Message::Updates(message)) => update(app, Message::Updates(message)),
        // A pasta do PoB2 e os alarmes moram nas Configurações, mas o estado é das abas: o pedido segue para elas.
        Message::Settings(settings::Message::Pob(folder)) => {
            update(app, Message::Pob(pob::Message::Compare(folder.message())))
        }
        Message::Settings(settings::Message::Alarm(message)) => update(app, Message::Tools(tools::Message::Alarms(message))),
        Message::Settings(message) => {
            let action = app.settings.update(message, &mut app.config);
            app.scan_pob_for_settings();
            let task = app.settings_action(action);
            // O idioma do jogo muda os termos do jogo nos textos da própria janela.
            app.sync_dict();
            // Idioma, animações, tamanho, ligar e desligar: os overlays seguem o ajuste na hora; o HUD também (os
            // ajustes da Campanha e das buscas do vendedor moram aqui desde 09/12/2026).
            app.refresh_ingame();
            app.sync_hud();
            task
        }
        Message::Regex(message) => {
            match app.regex.update(message, &mut app.config, app.dict) {
                regex::Action::None => {}
                regex::Action::Save => {
                    app.save();
                    // As favoritas aparecem na dica do vendedor do HUD.
                    app.sync_hud();
                }
                regex::Action::Copy(text) => return app.copy(text),
                regex::Action::Settings => return app.open_settings(settings::Origin::Regex),
            }
            Task::none()
        }
        Message::Maps(message) => {
            match app.maps.update(message, &mut app.config, app.dict, app.map_log.search()) {
                maps::Action::None => {}
                maps::Action::Save => {
                    app.save();
                    // As notas aparecem no popup do waystone, que pode estar à vista.
                    app.refresh_ingame();
                }
                maps::Action::Copy(text) => return app.copy(text),
                maps::Action::Search(options) => app.map_log.set_search(options),
                maps::Action::ClearRuns => app.map_log.clear(),
                maps::Action::Trade => return app.map_trade(),
                maps::Action::Settings => return app.open_settings(settings::Origin::Maps),
            }
            Task::none()
        }
        Message::MapTrade(answer) => {
            app.map_trade_done(answer);
            Task::none()
        }
        Message::Guides(message) => {
            match app.guides.update(message, &mut app.config) {
                guides::Action::None => {}
                guides::Action::Copy(text) => return app.copy(text),
                guides::Action::Open(url) => app.open_url(&url),
            }
            Task::none()
        }
        Message::Builds(message) => {
            match app.builds.update(message, &mut app.config) {
                builds::Action::None => {}
                builds::Action::Open(url) => app.open_url(&url),
            }
            Task::none()
        }
        Message::Economy(message) => {
            match app.economy.update(message, &mut app.config) {
                economy::Action::None => {}
                economy::Action::Load(loads) => return economy::load(&app.net, loads).map(Message::Economy),
                economy::Action::Settings => return app.open_settings(settings::Origin::Economy),
                economy::Action::Open(address) => {
                    if let Err(err) = system::open_url(&address) {
                        app.log.line(&format!("não deu para abrir a página do poe.ninja: {err}"));
                    }
                }
            }
            Task::none()
        }
        Message::Tools(message) => {
            let view = app.progress.view(&app.config);
            let ctx = tools::Ctx {
                config: &mut app.config,
                desk: &mut app.desk,
                view,
                now: now_ms() as f64,
                instant: Instant::now(),
            };
            match app.tools.update(message, ctx) {
                tools::Action::None => {}
                tools::Action::SaveConfig => app.save(),
                tools::Action::Settings => return app.open_settings(settings::Origin::Tools),
            }
            Task::none()
        }
        Message::Craft(message) => {
            let view = app.progress.view(&app.config);
            let action = app.craft.update(message, view, Instant::now());
            craft_action(app, action)
        }
        // Como o `@HostListener('window:keydown')` do Craft de lá: as teclas só valem com a aba aberta.
        // Com a busca aberta, as linhas da seção não estão na tela: o Esc, solto ou do campo, é da busca. Com a Ajuda
        // aberta, o Esc é dela.
        Message::CraftKey(craft::Key::Escape) | Message::FieldEscape
            if app.tab == Tab::Settings && !app.settings.query().is_empty() && !app.settings.help_open() =>
        {
            update(app, Message::Settings(settings::Message::Search(String::new())))
        }
        Message::FieldEscape => Task::none(),
        Message::Find => {
            if app.tab == Tab::Settings {
                settings::focus_search()
            } else {
                Task::none()
            }
        }
        Message::CraftKey(key) => {
            if app.tab != Tab::Craft {
                return Task::none();
            }
            let view = app.progress.view(&app.config);
            let action = app.craft.key(key, view, Instant::now());
            craft_action(app, action)
        }
        Message::Updates(message) => {
            if let updates::Message::Checked(result) = &message {
                let found = match result {
                    Ok(Some(release)) => format!("versão nova {}", release.version),
                    Ok(None) => "em dia".to_owned(),
                    Err(err) => format!("erro ({})", err.key()),
                };
                app.log.line(&format!("atualização: v{} — {found}", system::version()));
            }
            match app.updates.update(message) {
                updates::Action::None => Task::none(),
                updates::Action::Run(task) => task.map(Message::Updates),
                updates::Action::Quit => app.quit("atualização instalada: o AppImage novo abre em seguida"),
            }
        }
        Message::Campaign(message) => {
            let agora = now_ms();
            match app.campaign.update(message) {
                campaign::Action::None => {}
                campaign::Action::Next => {
                    app.progress.next(&app.config, agora);
                }
                campaign::Action::Prev => {
                    app.progress.prev(&app.config, agora);
                }
                campaign::Action::Go(id) => {
                    app.progress.go_to(&id, &app.config, agora);
                }
                campaign::Action::Restart => {
                    app.progress.restart(&app.config, agora);
                }
                campaign::Action::Timer => {
                    let env = app.timer_env();
                    app.progress.toggle_timer(&app.config, &env, agora);
                }
                campaign::Action::OpenRegex => {
                    app.regex.show_saved();
                    return update(app, Message::Go(Tab::Regex));
                }
                campaign::Action::TimerReset => app.progress.reset_timer(agora),
                campaign::Action::Export => {
                    let done = app.export_csv();
                    app.campaign.exported(done, app.dict, Instant::now());
                }
                campaign::Action::OpenFolder => {
                    if let Err(err) = system::open_folder(&app.exports) {
                        app.log.line(&format!("não deu para abrir a pasta das planilhas: {err}"));
                    }
                }
                campaign::Action::Settings => return app.open_settings(settings::Origin::Campaign),
            }
            app.sync_hud();
            app.follow()
        }
        Message::Outside(Outside::Show) => app.show(),
        Message::Outside(Outside::Toggle) => {
            // Minimizada conta como escondida: quem clica no ícone quer vê-la.
            if app.visible && !app.minimized {
                app.hide()
            } else {
                app.show()
            }
        }
        Message::Outside(Outside::Quit) => app.quit("pela bandeja"),
        Message::Outside(Outside::ToggleHud) => {
            app.set_hud(!app.config.hud.enabled);
            app.sync_hud();
            Task::none()
        }
        Message::Outside(Outside::Omnikey) => {
            app.play(|ingame, platform, scene| ingame.omnikey(platform, scene));
            Task::none()
        }
        Message::Outside(Outside::Hideout) => {
            app.play(|ingame, platform, scene| ingame.hideout(platform, scene));
            Task::none()
        }
        // Sem quem desenhe o menu, abri-lo só tomaria o foco do jogo.
        Message::Outside(Outside::MacroMenu) => {
            if app.overlays.is_some() {
                app.play(|ingame, platform, scene| ingame.toggle_macros(platform, scene));
            }
            Task::none()
        }
        Message::Outside(Outside::RegexMenu) => {
            if app.overlays.is_some() {
                app.play(|ingame, platform, scene| ingame.toggle_regex(platform, scene));
            }
            Task::none()
        }
        Message::Outside(Outside::Macro(row)) => {
            app.play(|ingame, platform, scene| ingame.run_macro(row, platform, scene));
            Task::none()
        }
        Message::Outside(Outside::Item(link)) => {
            app.play(|ingame, _, _| ingame.open_link(link));
            Task::none()
        }
        Message::Outside(Outside::PriceCheck) => app.price_key(false),
        Message::Outside(Outside::PriceLocked) => app.price_key(true),
        Message::Outside(Outside::PobCompare) => app.pob_key(),
        Message::Pob(message) => match app.pob.update(message, &mut app.config) {
            pob::Action::None => Task::none(),
            pob::Action::SaveConfig => {
                app.save();
                Task::none()
            }
            pob::Action::Compare(text) => app.pob_test(text),
            pob::Action::Upgrade(action) => app.upgrade_action(action),
            pob::Action::Open(url) => {
                app.open_url(&url);
                Task::none()
            }
            // O Colar do "Testar um item": **uma** leitura da área de transferência pela janela do Guia, que está em foco
            // porque o clique veio dela (como o Colar do Craft).
            pob::Action::Settings => app.open_settings(settings::Origin::Pob),
            pob::Action::Paste => iced::clipboard::read()
                .map(|text| Message::Pob(pob::Message::Compare(pob::compare::Message::Pasted(text)))),
        },
        Message::UpgradeDone(outcome) => {
            app.upgrade_done(outcome);
            Task::none()
        }
        Message::UpgradeUrl(answer) => {
            match answer {
                Some(Ok(url)) => app.open_url(&url),
                Some(Err(err)) => {
                    let error = crate::net_text::error_text(app.dict, &err);
                    app.pob.upgrade.notice(app.dict.tp("pob.trade.buyFor.fail", &[("error", &error)]));
                }
                None => {}
            }
            Task::none()
        }
        Message::PobAnswer { card, answer } => {
            app.pob_answer(card, answer);
            Task::none()
        }
        Message::PobClosed(closed) => {
            app.motor_closing = false;
            if closed || !app.motor.running() {
                if closed {
                    app.log.line("comparador: PoB2 fechado (parado)");
                }
                app.motor_used = None;
            }
            Task::none()
        }
        Message::Price(message) => {
            let effects = app.price.update(message, &app.config);
            app.price_effects(effects);
            app.sync_overlays();
            app.price_jobs()
        }
        Message::Outside(Outside::Overlay(event)) => app.overlay_event(event),
        // Só com o menu à vista: uma tecla atrasada de um menu que já fechou não vai a lugar nenhum.
        Message::Outside(Outside::MenuKey(key)) => {
            if let Some(overlays) = app.overlays.as_mut().filter(|_| app.menu_sent.is_some()) {
                overlays.menu_key(key);
            }
            Task::none()
        }
        Message::Quick => {
            app.quick();
            Task::batch([app.price_jobs(), app.pob_jobs()])
        }
        // Saindo, só falta a janela que está nascendo. Se ela não nascer, o prazo acaba aqui.
        Message::Pulse if app.quitting => app.leave(),
        Message::Pulse => {
            app.pulse();
            app.regex.tick(Instant::now());
            app.campaign.tick(Instant::now());
            app.maps.tick(Instant::now());
            app.guides.tick(Instant::now());
            app.craft.tick(Instant::now());
            app.desk.tick(now_ms() as f64);
            app.pob.upgrade.tick();
            // As cotações do Craft passam de 30 min com a aba aberta: renova. Só com a janela à vista, para o app
            // escondido na bandeja não ficar pedindo ao poe.ninja durante a partida.
            let craft_prices = if app.tab == Tab::Craft
                && app.main_window().is_some()
                && app.craft.wants_prices(Instant::now(), false)
            {
                app.craft_prices()
            } else {
                Task::none()
            };
            Task::batch([app.follow(), app.price_jobs(), app.pob_jobs(), app.pob_idle(), craft_prices])
        }
        // Modo captura: espera a tela assentar (fontes e primeiro desenho) e salva o PNG.
        Message::Frame => {
            app.frames += 1;
            // `GDE_SNAPSHOT_STEP`: em que quadro avançar uma etapa, para capturar a animação no meio.
            if app.snapshot_step == Some(app.frames) {
                return update(app, Message::Campaign(campaign::Message::Next));
            }
            if app.frames != app.snapshot_frame {
                return Task::none();
            }
            match app.main_window() {
                Some(id) => window::screenshot(id).map(Message::Captured),
                None => Task::none(),
            }
        }
        Message::Captured(shot) => {
            let Some(dir) = app.snapshot.clone() else { return app.quit("captura sem pasta") };
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join(format!("{}.png", app.tab.label_key().replace('.', "-")));
            let (width, height) = (shot.size.width, shot.size.height);
            match image::RgbaImage::from_raw(width, height, shot.rgba.to_vec()) {
                Some(image) => match image.save(&file) {
                    Ok(()) => app.log.line(&format!("captura salva: {} ({width}x{height})", file.display())),
                    Err(err) => app.log.line(&format!("captura falhou: {err}")),
                },
                None => app.log.line("captura: os bytes não formaram imagem"),
            }
            app.quit("captura pronta")
        }
    }
}

fn view(app: &App, window: window::Id) -> Element<'_, Message> {
    match app.surface(window) {
        Surface::Main => main_view(app),
        // No Linux os overlays são de outro motor; aqui eles só existem no Windows, quando ele entrar.
        Surface::Overlay(_) => container(Column::new()).into(),
    }
}

/// A janela principal: cabeçalho, aba escolhida e barra de estado — e, por cima de tudo, o
/// estandarte pendurado na borda.
fn main_view(app: &App) -> Element<'_, Message> {
    // Quanto vale um pixel muda sem a janela mudar de tamanho: a escala vem na hora de desenhar.
    let theme = app.theme.at(app.config.app_scale() as f32 * app.monitor);
    let (dict, pace) = (app.dict, app.pace());
    let content: Element<'_, Message> = match app.tab {
        Tab::Settings => {
            let facts = settings::Facts {
                version: system::version(),
                log_status: app.game.status,
                log_file: app.watcher.file(),
                game_open: app.game_open,
                updates: Some(&app.updates),
                data: Some(app.progress.data()),
                focus_detection: app.timer_env().focus_detection,
                pob: Some(&app.pob.compare),
                tools: Some(&app.desk.tools),
            };
            app.settings.view(theme, dict, pace, &app.config, facts).map(Message::Settings)
        }
        Tab::Regex => {
            let scene = regex::Scene { theme, dict, pace, config: &app.config };
            app.regex.view(scene).map(Message::Regex)
        }
        Tab::Maps => {
            let view = app.progress.view(&app.config);
            let scene = maps::Scene { theme, dict, pace, config: &app.config, view, log: &app.map_log };
            app.maps.view(scene).map(Message::Maps)
        }
        Tab::Campaign => {
            let env = app.timer_env();
            let scene = campaign::Scene {
                theme,
                dict,
                pace,
                config: &app.config,
                progress: &app.progress,
                game: &app.game,
                env: &env,
            };
            app.campaign.view(scene).map(Message::Campaign)
        }
        Tab::Guides => {
            let view = app.progress.view(&app.config);
            let scene = guides::Scene { theme, dict, pace, config: &app.config, view };
            app.guides.view(scene).map(Message::Guides)
        }
        Tab::Builds => {
            let scene = builds::Scene { theme, dict, pace, config: &app.config };
            app.builds.view(scene).map(Message::Builds)
        }
        Tab::Economy => {
            let game = app.progress.view(&app.config);
            let scene = economy::Scene { theme, dict, pace, config: &app.config, game };
            app.economy.view(scene).map(Message::Economy)
        }
        Tab::Craft => {
            let view = app.progress.view(&app.config);
            let scene = craft::Scene { theme, dict, pace, view };
            app.craft.view(scene).map(Message::Craft)
        }
        Tab::Pob => {
            let scene = pob::Scene {
                theme,
                dict,
                pace,
                config: &app.config,
                closes_in: app.pob_closes_in(),
                data: app.progress.view(&app.config).data,
            };
            app.pob.view(scene).map(Message::Pob)
        }
        Tab::Tools => {
            let view = app.progress.view(&app.config);
            let scene = tools::Scene { theme, dict, pace, config: &app.config, view, desk: &app.desk, now: now_ms() as f64 };
            app.tools.view(scene).map(Message::Tools)
        }
    };

    // O cabeçalho é uma camada por cima do conteúdo, e não a primeira linha dele: o losango da aba
    // aberta passa da borda, e o fundo das telas o cobriria pela metade.
    let layout = Column::new()
        .push(shell::topbar_space(theme))
        .push(container(content).height(Length::Fill))
        .push(shell::statusbar(theme, dict, pace, system::version(), system_status(app)));

    let mut layers = stack![
        container(layout).height(Length::Fill),
        shell::topbar(
            theme,
            dict,
            pace,
            app.tab,
            app.settings.help_open(),
            app.settings.problem(&app.config, app.game_open).map(|key| dict.t(key)),
            app.maximized,
        ),
        shell::banner_layer(theme, pace),
    ];
    // A Ajuda é um painel por cima de tudo, como o diálogo do app em Electron.
    if app.settings.help_open() {
        layers = layers.push(help::view(
            theme,
            dict,
            &app.config,
            system::version(),
            Message::Settings(settings::Message::Help(false)),
            Message::Settings(settings::Message::HelpCustomize),
            Message::Settings(settings::Message::HelpProject),
        ));
    }
    // As bordas de puxar ficam por cima até da Ajuda. Maximizada, a janela não tem borda.
    if !app.maximized {
        layers = layers.push(shell::resize_grips(theme));
    }
    layers.into()
}

/// O que a barra de estado mostra, montado do que a camada de sistema contou no último pulso.
fn system_status(app: &App) -> shell::SystemStatus<'_> {
    shell::SystemStatus {
        log: app.game.status,
        character: &app.game.character,
        class_name: &app.game.class_name,
        level: app.game.level,
        focus_available: app.foreground.available,
        poe_focused: app.foreground.available && app.foreground.poe_focused,
        game_open: app.game_open,
        update: app.updates.newer(),
    }
}

/// Título da janela (acompanha o idioma). Cada overlay ganha o seu quando a janela dele nascer.
fn title(app: &App, _window: window::Id) -> String {
    app.dict.t("app.name")
}

fn app_theme(_app: &App, _window: window::Id) -> iced::Theme {
    tk::iced_theme()
}

fn app_style(_app: &App, _theme: &iced::Theme) -> iced::theme::Style {
    iced::theme::Style { background_color: tk::BG, text_color: tk::TEXT }
}

/// O zoom de **cada** janela — o que o `iced::application` não deixava fazer, porque lá o id é
/// descartado e todas as janelas compartilhariam um número só.
///
/// A principal usa a "Escala da interface" que o jogador escolhe (o equivalente do
/// `setZoomFactor()` do app em Electron); cada overlay usa a conta da altura da tela do `gde-core`, e o
/// do HUD não é o do popup de item.
fn app_scale(app: &App, window: window::Id) -> f32 {
    match app.surface(window) {
        Surface::Main => app.config.app_scale() as f32,
        Surface::Overlay(which) => which.zoom(app.screen, app.config.hud.scale) as f32,
    }
}

fn subscription(app: &App) -> Subscription<Message> {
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
    if app.config.updates.auto_check && app.snapshot.is_none() {
        subscriptions.push(iced::time::every(updates::EVERY).map(|_| Message::Updates(updates::Message::Check)));
    }
    if app.ingame.busy() || app.price.is_open() || app.card.is_open() {
        subscriptions.push(iced::time::every(QUICK).map(|_| Message::Quick));
    }
    if app.snapshot.is_some() {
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
fn window_event(event: iced::Event, status: iced::event::Status, id: window::Id) -> Option<Message> {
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
        // O Ctrl+V do Planejador do Craft, quando nenhum campo usou a tecla (num campo, o Ctrl+V cola no campo).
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

fn park_outside(receiver: Receiver<Outside>) {
    let slot = OUTSIDE.get_or_init(|| Mutex::new(None));
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(receiver);
    }
}

fn take_outside() -> Option<Receiver<Outside>> {
    OUTSIDE.get()?.lock().ok()?.take()
}

/// Lê os pedidos em uma thread (o `recv` bloqueia) e entrega ao iced sem travar o laço.
fn outside_events() -> impl Stream<Item = Message> {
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

    let parts = Mutex::new(Some((config, store, log, tray, platform, overlays, progress, map_log, desk)));

    let boot = move || {
        let mut slot = parts.lock().expect("abertura sem concorrência");
        let (config, store, log, tray, platform, overlays, progress, map_log, desk) =
            slot.take().expect("a abertura roda uma vez");

        let mut app = App {
            dict: Dictionary::new(config.ui.lang).with_game(config.ui.game_names),
            theme: Theme::for_width(WINDOW_SIZE.width / scale),
            tab: Tab::from_env().unwrap_or(Tab::Campaign),
            settings: settings::State::from_env(),
            campaign: campaign::State::from_env(),
            regex: regex::State::from_env(&config),
            maps: maps::State::from_env(),
            // Favoritos e o que foi lido: arquivos próprios, ao lado do `config.json` (no app em Electron,
            // `localStorage`).
            guides: store
                .path()
                .parent()
                .map(|dir| guides::State::open_store(JsonStore::new(dir, "guias")))
                .unwrap_or_default(),
            builds: store
                .path()
                .parent()
                .map(|dir| builds::State::open_store(JsonStore::new(dir, "builds-favoritas")))
                .unwrap_or_default(),
            economy: economy::State::open(economy_store.clone()),
            craft: craft::State::from_env(),
            tools: tools::State::from_env(&config),
            pob: pob::State::from_env(),
            card: crate::comparator::Card::default(),
            motor: crate::comparator::Motor::default(),
            motor_used: None,
            motor_closing: false,
            net: std::sync::Arc::clone(&net),
            updates: updates::State::new(gde_net::updater::Updater::new(system::version())),
            map_log,
            desk,
            exports: exports::dir(),
            progress,
            windows: HashMap::new(),
            screen: DEFAULT_SCREEN,
            place: None,
            overlays,
            hud_sent: None,
            ingame: InGame::default(),
            item_sent: None,
            menu_sent: None,
            price: crate::price::State::default(),
            price_sent: None,
            price_typing: false,
            price_return: None,
            visible: !start_hidden,
            focused: false,
            minimized: false,
            maximized: false,
            size: None,
            can_raise: system::can_raise_windows(),
            monitor: 1.0,
            quitting: false,
            opening: None,
            store,
            log,
            config,
            tray,
            platform,
            watcher: LogWatcher::new(),
            game: LogState::new(),
            foreground: gde_platform::Foreground::default(),
            game_open: None,
            idle_overlays: None,
            idle: 0.0,
            pulses: 0,
            snapshot: snapshot.clone(),
            snapshot_frame: std::env::var("GDE_SNAPSHOT_FRAME")
                .ok()
                .and_then(|n| n.parse().ok())
                .unwrap_or(60),
            snapshot_step: std::env::var("GDE_SNAPSHOT_STEP").ok().and_then(|n| n.parse().ok()),
            forced_pace: Pace::from_env(),
            frames: 0,
        };
        if app.tab == Tab::Pob {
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

/// Os ajustes da janela principal, montados da config na hora de abrir.
///
/// O iced cria a janela em unidades de interface, que a escala do app multiplica para virar pixel
/// na tela. Dividindo aqui, a janela nasce com os mesmos 1320x820 do app em Electron, e a área de desenho
/// fica igual à da janela em Electron com zoom de 110%.
///
/// `size` é o tamanho em que o jogador deixou a janela da última vez, já nessas unidades.
///
/// `exit_on_close_request: false` porque quem decide o que o X faz é o app ([`App::close_window`]), e não
/// a biblioteca. Quem encerra é o [`App::quit`].
fn main_window_settings(config: &AppConfig, size: Option<Size>) -> window::Settings {
    let scale = config.app_scale() as f32;
    let min = MIN_WINDOW_SIZE * (1.0 / scale);
    let size = size.unwrap_or(WINDOW_SIZE * (1.0 / scale));
    window::Settings {
        size: Size::new(size.width.max(min.width), size.height.max(min.height)),
        min_size: Some(min),
        decorations: false,
        exit_on_close_request: false,
        icon: window_icon(),
        platform_specific: machine::window_specific(),
        ..Default::default()
    }
}

/// O ícone da janela: o que a barra de tarefas do Windows e os painéis do X11 mostram. No Wayland o painel ignora
/// este e acha o ícone pelo `.desktop` instalado, cujo nome é o `application_id` da janela (`machine::DESKTOP_ID`).
fn window_icon() -> Option<window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../assets/icones/app/256.png");
    let rgba = image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = rgba.dimensions();
    window::icon::from_rgba(rgba.into_raw(), width, height).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            regex: regex::State::default(),
            maps: maps::State::default(),
            guides: guides::State::default(),
            builds: builds::State::default(),
            economy: economy::State::default(),
            craft: craft::State::default(),
            tools: tools::State::default(),
            pob: pob::State::default(),
            card: crate::comparator::Card::default(),
            motor: crate::comparator::Motor::default(),
            motor_used: None,
            motor_closing: false,
            // Nenhum pedido de verdade sai do `cargo test`.
            net: std::sync::Arc::new(gde_net::TradeClient::offline()),
            updates: updates::State::new(gde_net::updater::Updater::offline(system::version())),
            map_log: MapLog::open(JsonStore::new(&dir, "mapas")),
            desk: crate::tools_desk::Desk::open(&dir),
            exports: dir.join("planilhas"),
            progress: Progress::open(gde_core::GameData::load().unwrap(), JsonStore::new(&dir, "state")),
            // Sem janela nenhuma, como o app começando escondido na bandeja.
            windows: HashMap::new(),
            screen: DEFAULT_SCREEN,
            place: None,
            // Nenhuma superfície nasce dentro do `cargo test`. Quem quiser olhar põe um `Palco`.
            overlays: None,
            hud_sent: None,
            ingame: InGame::default(),
            item_sent: None,
            menu_sent: None,
            price: crate::price::State::default(),
            price_sent: None,
            price_typing: false,
            price_return: None,
            visible: true,
            focused: false,
            minimized: false,
            maximized: false,
            size: None,
            // Como no Wayland, que é onde o app roda hoje.
            can_raise: false,
            monitor: 1.0,
            quitting: false,
            opening: None,
            store,
            log: DebugLog::new(&dir),
            config: prepared.config,
            tray: None,
            // Sem camada de sistema nos testes: nada de abrir X11, teclado virtual ou `/dev/input`
            // dentro do `cargo test`.
            platform: None,
            watcher: LogWatcher::new(),
            game: LogState::new(),
            foreground: gde_platform::Foreground::default(),
            game_open: None,
            idle_overlays: None,
            idle: 0.0,
            pulses: 0,
            snapshot: None,
            snapshot_frame: 60,
            snapshot_step: None,
            forced_pace: None,
            frames: 0,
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
        app.overlays = Some(Box::new(palco.clone()));
        app.game.status = LogStatus::Ok;
        app.game.area_id = Some("g1_1".into());
        app.foreground = gde_platform::Foreground {
            available: true,
            poe_focused: true,
            ..Default::default()
        };
        app.screen = overlay::Screen::new(2560, 1440);
        app.place = Some(GamePlace { monitor: "DP-1".into(), screen: app.screen, clicks_blocked: false });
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
        app.game_open = Some(false);
        app.rest_overlays(em(0));
        app.rest_overlays(em(600));
        assert_eq!(vezes(), 0);

        // O jogo saiu da frente e o HUD sumiu, mas o jogo segue aberto.
        app.foreground.poe_focused = false;
        app.sync_hud();
        assert!(palco.visto().is_none());
        app.game_open = Some(true);
        app.rest_overlays(em(601));
        app.rest_overlays(em(1200));
        assert_eq!(vezes(), 0);

        // Sem saber se o jogo está aberto, ele fica.
        app.game_open = None;
        app.rest_overlays(em(1201));
        app.rest_overlays(em(1800));
        assert_eq!(vezes(), 0);

        // Uma ausência curta não conta, e a conta recomeça.
        app.game_open = Some(false);
        app.rest_overlays(em(2000));
        app.rest_overlays(em(2029));
        app.game_open = Some(true);
        app.rest_overlays(em(2030));
        app.game_open = Some(false);
        app.rest_overlays(em(2031));
        app.rest_overlays(em(2060));
        assert_eq!(vezes(), 0);
        app.rest_overlays(em(2061));
        assert_eq!(vezes(), 1, "fechado há 30 s");
        app.rest_overlays(em(2062));
        assert_eq!(vezes(), 1, "uma vez só, e não a cada pulso");

        // O jogo voltou: o HUD é mandado de novo, e é isso que abre outro processo.
        app.game_open = Some(true);
        app.foreground.poe_focused = true;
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
        assert!(texto.contains("\"Interlúdio 1\""), "{texto}");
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
            (Tab::Regex, Message::Regex(regex::Message::Settings), settings::Section::Regex),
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
        app.foreground =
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
        app.apply_log(vec![entrou("g1_1", "1"), entrou("p3_1", "2"), entrou("G_Endgame_Town", "3")]);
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
        let switch = maps::Message::Switch(gde_core::map_profiles::Kind::Farm, "Outro".into());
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
        let da_aba =
            gde_core::maps::search_by(&data.map_mods, data.map_tokens(), &app.config.map_info, app.map_log.search())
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
        assert_eq!(visto.place, HudFrame::place_for(app.screen, &app.config.hud));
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
        app.foreground.poe_focused = false;
        app.sync_hud();
        assert!(palco.visto().is_none());
        app.foreground.poe_focused = true;
        app.sync_hud();
        assert!(palco.visto().is_some());
        // Sem conseguir ler o log o app não sabe onde o personagem está.
        app.game.status = LogStatus::Error;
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
        app.visible = false;
        assert_eq!(app.tab, Tab::Settings);
        pelo_hud(&mut app, HudCommand::OpenRoute);
        assert_eq!(app.tab, Tab::Campaign);
        assert!(app.visible);
        assert!(app.main_window().is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// As chaves que vão para o arquivo são as que o app em Electron lê (`pos`, `posH`, `posV`).
    #[test]
    fn a_posicao_arrastada_vai_para_o_arquivo_e_o_retrato_a_devolve() {
        let (mut app, palco, dir) = app_jogando("hud-posicao");
        let (width, height) = overlay::hud_size(app.screen, 1.0);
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
        app.overlays = Some(Box::new(Castigo(tentativas.clone())));
        app.hud_sent = None;
        for _ in 0..3 {
            app.sync_hud();
        }
        assert_eq!(tentativas.load(std::sync::atomic::Ordering::Relaxed), 3);
        assert!(app.hud_sent.is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sem_clique_o_hud_avisa_que_o_clique_nao_chega() {
        let (mut app, palco, dir) = app_jogando("hud-cheia");
        app.place = Some(GamePlace { monitor: "DP-1".into(), screen: app.screen, clicks_blocked: true });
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
        assert!(app.overlays.is_none());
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

    /// Guias e Builds saíram do cabeçalho em 02/12/2026, sem sumir do app: abrem por dentro e guardam o que guardavam.
    #[test]
    fn guias_e_builds_ficam_fora_do_cabecalho() {
        assert_eq!(
            Tab::NAV,
            [Tab::Campaign, Tab::Regex, Tab::Maps, Tab::Craft, Tab::Pob, Tab::Economy, Tab::Tools],
            "o Craft fica onde estava, depois de Mapas; o PoB2 (C4), entre o Craft e a Economia"
        );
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
    }

    /// O app com a janela principal à vista e o ícone na bandeja.
    fn app_com_janela(name: &str) -> (App, window::Id, std::path::PathBuf) {
        let (mut app, dir) = app_de_teste(name);
        app.tray = Some(Box::new(Bandeja));
        let janela = window::Id::unique();
        app.windows.insert(janela, Surface::Main);
        let _ = update(&mut app, Message::Focus(janela, true));
        (app, janela, dir)
    }

    /// O pedido do autor: o X fecha a janela e o Guia continua em segundo plano. Só o "Sair" encerra.
    #[test]
    fn o_x_fecha_a_janela_e_o_guia_continua() {
        let (mut app, _, dir) = app_com_janela("x");
        let tarefa = update(&mut app, Message::HideToTray);
        assert_eq!(tarefa.units(), 1, "fechar a janela é um pedido de verdade");
        assert!(app.windows.is_empty(), "não sobra janela");
        assert!(!app.visible && !app.focused);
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
        app.windows.insert(window::Id::unique(), Surface::Main);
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
        // Uma janela se fechando pode avisar tamanho zero.
        let _ = update(&mut app, Message::Resized(Size::ZERO));
        let _ = update(&mut app, Message::HideToTray);
        let _ = update(&mut app, Message::Outside(Outside::Show));
        assert_ne!(app.main_window().unwrap(), primeira, "é outra janela");
        assert_eq!(main_window_settings(&app.config, app.size).size, deixou);
        // Nunca menor que o mínimo, e de fábrica o tamanho de sempre.
        let min = main_window_settings(&app.config, Some(Size::new(10.0, 10.0)));
        assert_eq!(Some(min.size), min.min_size);
        assert_eq!(main_window_settings(&app.config, None).size, WINDOW_SIZE * (1.0 / 1.1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// As bordas de puxar: pegar uma é um pedido ao sistema, e mudar de tamanho pergunta se a janela ficou
    /// maximizada, que é quando elas somem. Escondida na bandeja maximizada, a janela nova nasce comum, com bordas.
    #[test]
    fn as_bordas_de_puxar_somem_so_com_a_janela_maximizada() {
        let (mut sem_janela, dir_vazio) = app_de_teste("x-bordas-sem-janela");
        assert_eq!(update(&mut sem_janela, Message::ResizeWindow(window::Direction::East)).units(), 0);
        let _ = std::fs::remove_dir_all(&dir_vazio);

        let (mut app, _, dir) = app_com_janela("x-bordas");
        assert_eq!(update(&mut app, Message::ResizeWindow(window::Direction::SouthEast)).units(), 1);
        assert_eq!(update(&mut app, Message::Resized(Size::new(1500.0, 900.0))).units(), 1, "pergunta se maximizou");
        assert!(!app.maximized);
        let _ = update(&mut app, Message::Maximized(true));
        assert!(app.maximized);
        let _ = update(&mut app, Message::Maximized(false));
        assert!(!app.maximized);

        // O botão de maximizar só pede; quem diz como a janela ficou é o sistema, pelo `Resized`.
        assert_eq!(update(&mut app, Message::ToggleMaximize).units(), 1);
        assert!(!app.maximized, "o pedido sozinho não maximiza");

        let _ = update(&mut app, Message::Maximized(true));
        let _ = update(&mut app, Message::HideToTray);
        assert_eq!(update(&mut app, Message::ToggleMaximize).units(), 0, "sem janela, nada a pedir");
        let _ = update(&mut app, Message::Outside(Outside::Show));
        assert!(!app.maximized, "a janela nova nasce sem maximizar");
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
        assert!(app.visible);
        assert!(!app.focused, "o foco da janela velha não é o da nova");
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
        assert!(app.windows.is_empty());

        // Só agora ela termina de abrir: um pedido sai, e é o de fechá-la.
        assert_eq!(update(&mut app, Message::Opened(nascendo)).units(), 1);
        assert!(app.windows.is_empty() && !app.visible);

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
        assert_eq!(app.windows.len(), 1, "a velha saiu do mapa");

        // Já na frente, não há o que fazer.
        let segunda = app.main_window().unwrap();
        let _ = update(&mut app, Message::Focus(segunda, true));
        let _ = update(&mut app, Message::Outside(Outside::Show));
        assert_eq!(app.main_window(), Some(segunda));

        // Onde o sistema deixa, a mesma janela vem para a frente.
        app.can_raise = true;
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
        assert!(app.visible);
        assert_ne!(app.main_window().expect("uma janela à vista"), primeira);
        assert!(!app.minimized);

        // Trazida de volta pela barra do sistema, o clique volta a esconder.
        let atual = app.main_window().unwrap();
        let _ = update(&mut app, Message::Minimize);
        let _ = update(&mut app, Message::Focus(atual, true));
        let _ = update(&mut app, Message::Outside(Outside::Toggle));
        assert!(!app.visible);
        assert!(app.windows.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_bandeja_mostra_e_esconde_a_janela() {
        let (mut app, _, dir) = app_com_janela("bandeja");
        assert!(app.visible);
        let _ = update(&mut app, Message::Outside(Outside::Toggle));
        assert!(!app.visible, "clicar no ícone com a janela à vista esconde");
        let _ = update(&mut app, Message::Outside(Outside::Toggle));
        assert!(app.visible, "clicar de novo mostra");
        let _ = update(&mut app, Message::HideToTray);
        assert!(!app.visible, "fechar no X fecha só a janela");
        let _ = update(&mut app, Message::Outside(Outside::Show));
        assert!(app.visible, "a 2ª abertura do app manda mostrar");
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
                assert!(!app.visible, "quem está saindo não fica 'à vista'");
                // E, depois do pedido de saída, mostrar não abre janela nenhuma.
                let _ = update(&mut app, Message::Outside(Outside::Show));
                assert!(app.windows.is_empty(), "nada de abrir janela depois do Sair");
            }
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// O "Sair" no instante em que uma janela está nascendo espera ela nascer: antes disso o iced entra em pânico.
    #[test]
    fn com_uma_janela_nascendo_o_sair_espera() {
        let (mut app, dir) = app_de_teste("sair-nascendo");
        let _ = update(&mut app, Message::Outside(Outside::Show));
        let (id, _) = app.opening.expect("a janela está nascendo");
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
        app.opening = Some((id, Instant::now()));
        assert_eq!(update(&mut app, Message::Outside(Outside::Quit)).units(), 0);
        assert_eq!(update(&mut app, Message::WindowClosed(id)).units(), 1, "fechou antes de nascer");

        let (mut app, outro) = app_de_teste("sair-prazo");
        app.opening = Some((id, Instant::now().checked_sub(BIRTH).unwrap()));
        assert_eq!(update(&mut app, Message::Outside(Outside::Quit)).units(), 1, "o prazo já passou");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outro);
    }

    /// O `iced::exit()` mora em um lugar só: o [`App::leave`]. Um caminho de saída novo que chame o
    /// `exit()` por fora dele escapa do teste de cima, e aí a saída volta a ser combinada em vários
    /// lugares — que é exatamente o que não pode com o `daemon`.
    ///
    /// Conta só as linhas que **são** a chamada, então comentário e doc não entram.
    #[test]
    fn o_iced_exit_mora_em_um_lugar_so() {
        let fonte = include_str!("app.rs");
        let chamadas = fonte.lines().filter(|linha| linha.trim() == "iced::exit()").count();
        assert_eq!(chamadas, 1, "o iced::exit() só pode estar no App::leave");
    }

    /// O zoom é **por janela** — o que o `iced::application` não deixava fazer, porque lá o id da
    /// janela é descartado e as sete superfícies compartilhariam um número só.
    #[test]
    fn cada_janela_tem_o_seu_zoom() {
        let (mut app, dir) = app_de_teste("zoom");
        app.config.ui.app_scale = Some(1.25);

        let principal = window::Id::unique();
        let hud = window::Id::unique();
        let item = window::Id::unique();
        app.windows.insert(principal, Surface::Main);
        app.windows.insert(hud, Surface::Overlay(overlay::Overlay::Hud));
        app.windows.insert(item, Surface::Overlay(overlay::Overlay::Item));

        // A principal segue a "Escala da interface" do jogador.
        assert_eq!(app_scale(&app, principal), 1.25);
        // Cada overlay segue a conta da altura da tela do `gde-core`.
        let esperado = overlay::Overlay::Hud.zoom(app.screen, app.config.hud.scale) as f32;
        assert_eq!(app_scale(&app, hud), esperado);
        // E o do HUD não é o do popup de item, que é 30% menor.
        assert!(app_scale(&app, item) < app_scale(&app, hud));
        // Id que não está no mapa desenha o app, não uma janela em branco.
        assert_eq!(app.surface(window::Id::unique()), Surface::Main);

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

    /// Só o foco da janela principal move os enfeites: o de um overlay, não.
    #[test]
    fn o_movimento_continuo_segue_o_foco_da_janela_principal() {
        use crate::motion::Ambient;
        let (mut app, dir) = app_de_teste("foco");
        let principal = window::Id::unique();
        let hud = window::Id::unique();
        app.windows.insert(principal, Surface::Main);
        app.windows.insert(hud, Surface::Overlay(overlay::Overlay::Hud));
        assert_eq!(app.pace().ambient, Ambient::Frozen, "sem foco ainda");

        let _ = update(&mut app, Message::Focus(hud, true));
        assert_eq!(app.pace().ambient, Ambient::Frozen, "o foco do HUD não mexe a principal");
        let _ = update(&mut app, Message::Focus(principal, true));
        assert_eq!(app.pace().ambient, Ambient::Live);

        // O jogo em foco para tudo, mesmo que o compositor não tenha avisado a perda de foco.
        app.foreground = gde_platform::Foreground { available: true, poe_focused: true, ..Default::default() };
        assert_eq!(app.pace().ambient, Ambient::Frozen);
        app.foreground = gde_platform::Foreground::default();

        // E janela fechada não fica "em foco" para sempre.
        let _ = update(&mut app, Message::WindowClosed(principal));
        assert!(!app.focused);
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
        app.snapshot = Some(dir.clone());
        app.focused = true;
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
        app.windows.insert(primeira, Surface::Main);
        assert_eq!(app.main_window(), Some(primeira));

        let _ = update(&mut app, Message::WindowClosed(primeira));
        assert!(app.windows.is_empty(), "a janela fechada sai do mapa");
        assert!(!app.visible);

        let _ = update(&mut app, Message::Outside(Outside::Show));
        let segunda = app.main_window().expect("a bandeja abre outra janela");
        assert_ne!(segunda, primeira, "é uma janela nova, não o id morto");
        assert!(app.visible);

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

        assert_eq!(app.game.status, gde_platform::LogStatus::Ok);
        assert_eq!(app.game.character, "Exilado");
        assert_eq!(app.game.level, Some(42));
        assert_eq!(app.game.area_id.as_deref(), Some("g1_2"));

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
        assert_eq!(app.game.level, Some(43), "o pulso leu o que foi acrescentado");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sem_client_txt_a_barra_avisa_que_nao_achou() {
        let (mut app, dir) = app_de_teste("semlog");
        // Um caminho que não existe **e** nenhuma busca possível: a barra fica em "não encontrado"
        // ou no arquivo de verdade desta máquina, se houver um.
        app.config.log.file = Some(dir.join("nao-existe.txt").to_string_lossy().into_owned());
        app.start_watching();
        assert_ne!(app.game.status, gde_platform::LogStatus::Waiting);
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

    const ARMADURA: &str = include_str!("../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");
    const WAYSTONE: &str = include_str!("../../gde-core/tests/itens/waystone-t15-barren-frontier.txt");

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
        app.pulses = PLACE_GRACE;
        app.place = None;
        let _ = update(&mut app, Message::Pulse);
        assert!(palco.visto().is_some(), "o HUD está à vista");
        let _ = update(&mut app, Message::Outside(Outside::MacroMenu));
        assert!(visto(&palco.menu).is_some());
        // O teclado é do menu: para o sistema, o jogo perdeu o foco.
        sistema.com(|e| e.focado = false);
        let _ = update(&mut app, Message::Pulse);
        assert!(palco.visto().is_some(), "o HUD não pisca a cada menu");
        assert!(app.foreground.poe_focused);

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
        assert!(app.foreground.poe_focused);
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
        assert!(!app.foreground.poe_focused, "o jogador está no outro programa");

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
        app.overlays = None;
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
        app.overlays = Some(Box::new(Castigo(conta.clone())));
        sistema.copia(ARMADURA);
        espera(&mut app, 200);
        let antes = conta.load(std::sync::atomic::Ordering::Relaxed);
        espera(&mut app, 100);
        assert!(conta.load(std::sync::atomic::Ordering::Relaxed) > antes);
        assert!(app.item_sent.is_none());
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
        let fabrica = overlay::default_hud_position(app.screen, 1.0);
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

    /// Versão nova achada: a barra de estado mostra o aviso.
    #[test]
    fn versao_nova_aparece_na_barra_de_estado() {
        let (mut app, dir) = app_de_teste("atualizacao");
        assert_eq!(system_status(&app).update, None);
        let release = gde_net::updater::Release { version: "9.9.9".into(), notes: String::new(), assets: vec![] };
        let _ = update(&mut app, Message::Updates(updates::Message::Checked(Ok(Some(release)))));
        assert_eq!(system_status(&app).update, Some("9.9.9"));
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
        app.foreground.poe_focused = false;
        app.sync_overlays();
        assert!(app.desk.sent.is_none());
        app.foreground.poe_focused = true;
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
}
