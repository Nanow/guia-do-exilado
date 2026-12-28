//! Junta tudo: estado, mensagens e a volta da janela principal.
//!
//! O que se resolve aqui: abrir a janela, trocar de aba, trocar o idioma, gravar os ajustes
//! no mesmo `config.json` do app em Electron, viver na bandeja e aceitar uma instância só.
//!
//! **Cada tela é dona das suas mensagens e do seu estado.** Aqui ficam só as mensagens do app
//! inteiro — janela, abas, bandeja, pulso — e a raiz embrulha as das telas
//! (`Message::Settings(settings::Message)`), atendendo o que a tela não pode fazer sozinha
//! (`settings::Action`). Sem isso, a raiz teria centenas de mensagens numa lista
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
//! O app roda em `iced::daemon`, não em `iced::application`: nenhuma janela nasce sozinha (começar escondido na
//! bandeja é não abrir janela) e fechar a última não encerra o processo. Em troca, **o app nunca termina por conta
//! própria**: toda saída passa pelo [`App::quit`], e o `iced::exit()` só existe no [`App::leave`] que ele chama.
//!
//! **Onde está cada coisa.** Este arquivo tem as mensagens, o estado ([`App`]) e o que é de todas as telas (gravar a
//! config, o idioma, os atalhos). O resto, por assunto: `update.rs` (o `update` da raiz), `view.rs`, `start.rs` (a
//! abertura e as assinaturas), `main_window.rs` (a janela principal), `game.rs` (o pulso, o `Client.txt` e as ações no
//! jogo), `overlay_sync.rs` (os retratos mandados aos overlays), `trade.rs` (a checagem de preço e o site de trade),
//! `pob_engine.rs` (o comparador com o PoB2) e `tests.rs`. Cada grupo de campos do [`App`] mora no arquivo que cuida
//! dele.
//!
//! Os overlays **não** são janelas deste motor: rodam em outro, em outro processo, e daqui só se vê o
//! contrato ([`Overlays`]). O app monta o retrato do HUD e manda; o que o jogador clica lá volta como
//! [`Outside`], pelo mesmo caminho da bandeja.

use std::collections::HashSet;
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::futures::{Stream, StreamExt};
use iced::widget::{container, stack, Column};
use iced::{window, Element, Length, Size, Subscription, Task};

use gde_core::config::{self, AppConfig};
use gde_core::hud::{self, HudCommand, HudGate};
use gde_core::item::card::{self as item_card, ItemCommand, ItemLink};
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
use crate::screens::{builds, campaign, craft, economy, guides, help, maps, mine, pob, settings, tools};
use crate::shell;
use crate::theme::{self as tk, Theme};
use crate::updates;

mod game;
mod main_window;
mod my_build;
mod overlay_sync;
mod pob_engine;
mod start;
mod trade;
mod update;
mod view;

#[cfg(test)]
mod tests;

pub use start::run;
use game::GameLink;
use main_window::{measure, MainWindow};
use overlay_sync::OverlaySync;
use pob_engine::ComparatorLink;
use start::Capture;
use update::update;
use view::{app_scale, app_style, app_theme, title, view};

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

/// As abas do cabeçalho, na ordem do app em Electron (`shell.component.ts`). A Regex, que vinha logo depois da Campanha,
/// virou um item das Ferramentas em 10/12/2026 ([`tools::Tab::Regex`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Campaign,
    Maps,
    Guides,
    /// A "Minha build": a build que o jogador segue, com o card do Alt+B (desde 10/12/2026, aba própria, como no
    /// `upstream`).
    MyBuild,
    Builds,
    /// A bancada de craft: até 02/12/2026 morava nas Ferramentas, como "Craft (BETA)".
    Craft,
    /// As subabas do PoB2 (o Comparar e a Buscar upgrade) da "Minha build": aba própria no cabeçalho da C4 até 18/12/2026,
    /// quando foi para dentro dela. Continua sendo um lugar do app (o atalho, o popup e as Configurações levam até ele);
    /// no cabeçalho, quem acende é a Minha build ([`Tab::header`]).
    Pob,
    Economy,
    Tools,
    /// Fica na engrenagem, fora da fila de abas.
    Settings,
}

impl Tab {
    /// As abas que aparecem no cabeçalho. Guias e Builds estão em [`Tab::HIDDEN`]. A Regex saiu em 10/12/2026, para
    /// dentro das Ferramentas, e o PoB2 em 18/12/2026, para dentro da Minha build.
    pub const NAV: [Self; 6] = [Self::Campaign, Self::Maps, Self::MyBuild, Self::Craft, Self::Economy, Self::Tools];

    /// Abas ocultas a pedido do autor: saem do cabeçalho, mas o código, os dados e o que o jogador guardou (favoritos,
    /// guias lidos) ficam. Guias saiu em 02/12/2026; Builds saiu junto, voltou em 10/12/2026 e saiu de novo em
    /// 18/12/2026. Voltar = devolver a aba ao [`Tab::NAV`], na posição de antes (Guias vinha depois de Mapas; Builds,
    /// logo depois da Minha build). O `GDE_TAB` ainda as abre, para captura e depuração.
    pub const HIDDEN: [Self; 2] = [Self::Guides, Self::Builds];

    /// A aba Builds está no cabeçalho? Sem ela, a Minha build não leva ao catálogo nem o cita no "Como seguir".
    pub fn catalog_shown() -> bool {
        Self::NAV.contains(&Self::Builds)
    }

    /// A aba do cabeçalho em que esta tela mora.
    pub const fn header(self) -> Self {
        match self {
            Self::Pob => Self::MyBuild,
            tab => tab,
        }
    }

    pub fn label_key(self) -> &'static str {
        match self {
            Self::Campaign => "nav.campaign",
            Self::Maps => "nav.maps",
            Self::Guides => "nav.guides",
            Self::MyBuild => "nav.myBuild",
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
            Self::Maps,
            Self::Guides,
            Self::MyBuild,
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
    /// "Atualizar para a X" no menu da bandeja: abre o Guia com a faixa da versão nova à vista. Não instala nada.
    ShowUpdate,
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
    /// Abre e fecha o card da "Minha build" por cima do jogo (o atalho `followBuild`).
    FollowBuild,
    /// Uma tecla para o menu à vista. No Windows o menu não pega o teclado: as teclas dele chegam como atalho.
    MenuKey(overlays::menu::Key),
    /// O que um overlay contou: clique num botão, posição nova.
    Overlay(overlays::Event),
}

impl Outside {
    /// Todos os pedidos, para o teste da saída conseguir percorrê-los.
    pub const ALL: [Self; 33] = [
        Self::Toggle,
        Self::Show,
        Self::Quit,
        Self::ShowUpdate,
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
        Self::FollowBuild,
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
            "followBuild" => Some(Self::FollowBuild),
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
            | Self::ShowUpdate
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
            | Self::FollowBuild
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
    /// Onde a janela principal estava quando fechou, sem maximizar (só o Windows diz: [`machine::placement_of`]).
    Placed(Option<machine::Placement>),
    Minimize,
    HideToTray,
    Outside(Outside),
    /// Mensagem da tela de Configurações. A raiz só embrulha e repassa.
    Settings(settings::Message),
    /// Mensagem da tela Mapas.
    Maps(maps::Message),
    /// Mensagem da Campanha. Idem: quem anda com o guia é o [`Progress`].
    Campaign(campaign::Message),
    /// Mensagem da aba Guias.
    Guides(guides::Message),
    /// Mensagem da aba Minha build.
    Mine(mine::Message),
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
    /// A busca de pedras-guia da aba Mapas voltou do site de trade: o endereço para abrir, ou o erro.
    MapTrade(Result<String, gde_net::NetError>),
    /// A busca de tábuas (Ferramentas › Regex) voltou do site de trade: o endereço para abrir, ou o erro.
    TabletTrade(Result<String, gde_net::NetError>),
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

/// O estado do app inteiro. As telas guardam o delas (`settings`, `campaign`…); o resto vai agrupado por assunto, cada
/// grupo no arquivo que cuida dele: a janela principal ([`MainWindow`]), a ligação com o jogo ([`GameLink`]), o que vai
/// para o processo dos overlays ([`OverlaySync`]), o comparador com o PoB2 ([`ComparatorLink`]) e o modo captura
/// ([`Capture`]).
pub struct App {
    config: AppConfig,
    dict: Dictionary,
    theme: Theme,
    tab: Tab,
    /// O estado da tela de Configurações, que é dela e não da raiz.
    settings: settings::State,
    /// O estado da tela da Campanha: o que é dela, não o guia.
    campaign: campaign::State,
    /// O estado da tela Mapas.
    maps: maps::State,
    /// O estado da aba Guias.
    guides: guides::State,
    /// O estado da aba Minha build (o campo, o que está aberto).
    mine: mine::State,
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
    /// O comparador com o PoB2: o card por cima do jogo e o motor.
    comparator: ComparatorLink,
    /// A rede: site de trade e poe.ninja, pelo contrato. Bloqueante — os pedidos saem por
    /// [`crate::net_task::blocking`], fora da thread da interface.
    net: std::sync::Arc<dyn gde_net::TradeApi>,
    /// O atualizador: a última Release do GitHub e, no AppImage, a troca no lugar.
    updates: updates::State,
    /// As passadas pelos mapas e as opções da busca.
    map_log: MapLog,
    /// Os alarmes, as notas e as trocas da aba Ferramentas, e os widgets por cima do jogo.
    desk: crate::tools_desk::Desk,
    /// A "Minha build": as builds guardadas, a seguida, o card do Alt+B e o aviso de etapa nova.
    my_build: crate::follow_desk::FollowDesk,
    /// Onde a planilha das campanhas é gravada.
    exports: std::path::PathBuf,
    /// O guia, o cronômetro e o `state.json`.
    progress: Progress,
    /// O processo dos overlays e os últimos retratos mandados a ele.
    overlays: OverlaySync,
    /// O popup de item, o menu e as macros: o que está em andamento por cima do jogo.
    ingame: InGame,
    /// A checagem de preço (a janela, a liga, as listas do site).
    price: crate::price::State,
    /// As teclas do campo de número estão com a janela de preço (no Windows, registradas como atalhos).
    price_typing: bool,
    /// O campo de número fechou, e o compositor está devolvendo o foco ao jogo (o Linux).
    price_return: Option<Instant>,
    /// A janela principal: se existe, como está e o tamanho em que o jogador a deixou.
    window: MainWindow,
    /// Pedido de saída já dado: o `iced::exit()` está a caminho e nada mais abre janela.
    quitting: bool,
    store: JsonStore,
    log: DebugLog,
    /// O ícone na bandeja, pelo contrato. `None` onde o ambiente não tem suporte a SNI.
    tray: Option<Box<dyn TrayIcon>>,
    /// A camada de sistema, pelo contrato. `None` onde ela não subiu — o app roda sem,
    /// só sem saber do jogo.
    platform: Option<Box<dyn Platform>>,
    /// O que o app sabe do jogo: o `Client.txt`, o foco, a janela e o pulso.
    game: GameLink,
    /// O modo captura (`GDE_SNAPSHOT_DIR`) e o ritmo forçado das animações (`GDE_MOTION`).
    capture: Capture,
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

    /// Conta à bandeja a versão nova que o atualizador achou (ou que ela não existe mais): o ponto no ícone, a dica e o
    /// item do menu. A cor do ponto sai do tema; a camada de sistema não tem cores.
    fn tell_tray(&self) {
        let Some(tray) = &self.tray else { return };
        let [red, green, blue, _] = tk::EMBER.into_rgba8();
        tray.set_update(self.updates.newer().map(|version| gde_platform::platform::TrayUpdate {
            version: version.to_owned(),
            dot: [red, green, blue],
        }));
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
            settings::Action::Back(origin) => {
                // A Regex é um item das Ferramentas: o "Voltar" reabre o item, e não o que estiver aberto lá.
                if origin == settings::Origin::Regex {
                    self.tools.show(tools::Tab::Regex);
                }
                return update(self, Message::Go(Self::tab_of(origin)));
            }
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
            settings::Origin::Regex => Tab::Tools,
            settings::Origin::Maps => Tab::Maps,
            settings::Origin::Pob => Tab::Pob,
            settings::Origin::Tools => Tab::Tools,
            settings::Origin::Economy => Tab::Economy,
            settings::Origin::MyBuild => Tab::MyBuild,
        }
    }

    /// As cotações do gasto da bancada de Craft: as categorias do poe.ninja com material de craft (`KINDS`), na liga da
    /// checagem de preço (vazia = a sugerida). Roda fora da interface; sem rede, a bancada fica com as que tinha (ou
    /// "sem cotação"). Categoria pedida há menos de 30 min, por esta ou por outra tela, vem do cache do `gde-net`, sem
    /// pedido novo.
    fn craft_prices(&self) -> Task<Message> {
        use gde_core::craft::prices::{CraftPrices, KINDS};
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
            // Nas Ferramentas, quem copia é a Regex.
            _ => self.tools.copied(done, self.dict, Instant::now()),
        }
        task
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
}
