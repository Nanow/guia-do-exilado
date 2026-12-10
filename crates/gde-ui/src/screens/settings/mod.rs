//! Configurações — porte de `pages/settings`, completo desde 02/12/2026, reorganizado em 09/12/2026 (canvas
//! "Configurações — reorganização"): **cada ajuste mora num lugar só**. Antes, os ajustes de várias funções ficavam
//! também numa subaba "Ajustes" da própria aba (Campanha, Mapas, Regex), alguns repetidos aqui; agora as abas têm só um
//! botão "Ajustes", que abre a seção da função aqui, com um link de volta ([`Origin`]).
//!
//! O menu tem dois grupos: **O Guia** (o que vale para o app inteiro) e **Por função** (uma seção por função do jogo),
//! e o Sobre no fim. A Transmissão (OBS) do app em Electron saiu do escopo da migração.
//!
//! | Arquivo | Seção |
//! | --- | --- |
//! | `appearance` | Geral: idioma, tela e a janela do Guia (ESC e bandeja), com a prévia |
//! | `game` | Jogo: a liga, o `Client.txt`, o personagem e o título da janela |
//! | `hotkeys` | Atalhos: o modo (se o sistema oferece mais de um), a captura de tecla, os conflitos e os avisos de acesso |
//! | `overlays` | Por cima do jogo: o tamanho de todos os overlays e o que cada um mostra, com o link para a seção dele |
//! | `campaign` | Campanha: o guia, o cronômetro e o HUD |
//! | `regex` | Regex: o menu rápido |
//! | `items` | Itens e waystones: o popup do item (e a omnikey) e o do waystone |
//! | `pob` | PoB2: onde está o Path of Building 2 |
//! | `price` | Preço e trade: anúncio, folga, moeda e vendedor |
//! | `tools` | Ferramentas: o som e o widget dos alarmes |
//! | `about` | Sobre: versão, atualizações, licença e créditos |
//!
//! **As teclas só mudam nos Atalhos.** As seções de função mostram as teclas delas, só para ver, com o "Mudar em
//! Atalhos" ([`keys_group`]).
//!
//! **A tela é dona do que é dela.** As mensagens ([`Message`]) e o estado ([`State`]) ficam aqui, não na raiz do
//! app: a raiz só embrulha (`app::Message::Settings`) e atende o que a tela não pode fazer sozinha ([`Action`]) —
//! gravar, falar com a bandeja, registrar os atalhos de novo, reler o `Client.txt`, perguntar à rede. O que a camada de
//! sistema sabe chega pronto em [`Facts`] (a cada desenho) ou pelos `set_*` (quando a raiz pergunta).
//!
//! A busca (Ctrl+F) mora em `search`: um índice das linhas, e o resultado leva à seção.
//!
//! A Ajuda (o "?" do cabeçalho) mora em `screens::help`; o estado dela (aberta ou não) fica aqui, porque o "Personalizar
//! atalhos" dela abre esta tela na seção de atalhos.

mod about;
mod appearance;
pub mod campaign;
mod game;
mod hotkeys;
pub mod items;
mod overlays;
mod pob;
mod price;
pub mod regex;
mod search;
mod tools;

pub use pob::Folder as PobFolder;

use std::cell::OnceCell;
use std::path::Path;

use iced::widget::{container, row, scrollable, text, Column, Space};
use iced::{Color, Element, Length, Padding};

use gde_core::config::{AppConfig, CoreCurrency, GameNames, Listing, Motion};
use gde_core::hotkeys::{self as keys, Captured, Pressed};
use gde_core::{Dictionary, GameData, UiLang};
use gde_net::{Leagues, NetError};
use gde_platform::access::Access;
use gde_platform::hotkey_setup;
use gde_platform::poe_paths::{self, ClientLog};
use gde_platform::{HotkeyMode, HotkeyReport, LogStatus};

use crate::motion::{self, Pace};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Qual seção das Configurações está aberta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    General,
    Game,
    Hotkeys,
    Overlays,
    Campaign,
    Regex,
    Items,
    Pob,
    Price,
    Tools,
    About,
}

impl Section {
    /// O grupo "O Guia" do menu: o que vale para o app inteiro.
    pub const GUIDE: [Self; 4] = [Self::General, Self::Game, Self::Hotkeys, Self::Overlays];
    /// O grupo "Por função": uma seção por função do jogo, na ordem das abas.
    pub const FEATURES: [Self; 6] = [Self::Campaign, Self::Regex, Self::Items, Self::Pob, Self::Price, Self::Tools];
    /// Todas, na ordem do menu (o Sobre fica no fim, fora dos dois grupos).
    pub const READY: [Self; 11] = [
        Self::General,
        Self::Game,
        Self::Hotkeys,
        Self::Overlays,
        Self::Campaign,
        Self::Regex,
        Self::Items,
        Self::Pob,
        Self::Price,
        Self::Tools,
        Self::About,
    ];

    /// O nome curto da seção: o fim das chaves do dicionário e o valor da `GDE_SECTION`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::General => "general",
            Self::Game => "game",
            Self::Hotkeys => "hotkeys",
            Self::Overlays => "overlays",
            Self::Campaign => "campaign",
            Self::Regex => "regex",
            Self::Items => "items",
            Self::Pob => "pob",
            Self::Price => "price",
            Self::Tools => "tools",
            Self::About => "about",
        }
    }

    /// Chave do nome no dicionário.
    pub fn label_key(self) -> &'static str {
        match self {
            Self::General => "set.sec.general",
            Self::Game => "set.sec.game",
            Self::Hotkeys => "set.sec.hotkeys",
            Self::Overlays => "set.sec.overlays",
            Self::Campaign => "set.sec.campaign",
            Self::Regex => "set.sec.regex",
            Self::Items => "set.sec.items",
            Self::Pob => "set.sec.pob",
            Self::Price => "set.sec.price",
            Self::Tools => "set.sec.tools",
            Self::About => "set.sec.about",
        }
    }

    /// O ícone da seção no menu lateral.
    pub fn icon(self) -> Icon {
        match self {
            Self::General => Icon::Globe,
            Self::Game => Icon::Sword,
            Self::Hotkeys => Icon::Bolt,
            Self::Overlays => Icon::Pin,
            Self::Campaign => Icon::Route,
            Self::Regex => Icon::Search,
            Self::Items => Icon::Bag,
            Self::Pob => Icon::Layers,
            Self::Price => Icon::Diamond,
            Self::Tools => Icon::Timer,
            Self::About => Icon::Info,
        }
    }

    /// Chave do subtítulo da seção.
    pub fn sub_key(self) -> &'static str {
        match self {
            Self::General => "set.sec.general.sub",
            Self::Game => "set.sec.game.sub",
            Self::Hotkeys => "set.sec.hotkeys.sub",
            Self::Overlays => "set.sec.overlays.sub",
            Self::Campaign => "set.sec.campaign.sub",
            Self::Regex => "set.sec.regex.sub",
            Self::Items => "set.sec.items.sub",
            Self::Pob => "set.sec.pob.sub",
            Self::Price => "set.sec.price.sub",
            Self::Tools => "set.sec.tools.sub",
            Self::About => "set.sec.about.sub",
        }
    }

    /// A seção da função de um grupo de atalhos (o link no título do grupo, nos Atalhos).
    pub fn of_keys(group: keys::Group) -> Self {
        match group {
            keys::Group::Campaign => Self::Campaign,
            keys::Group::Regex => Self::Regex,
            keys::Group::Items => Self::Items,
            keys::Group::Pob => Self::Pob,
            keys::Group::Price => Self::Price,
            keys::Group::Tools => Self::Tools,
        }
    }
}

/// A aba de onde as Configurações foram abertas, pelo botão "Ajustes" dela: abre a seção da função, e um link no topo
/// leva de volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Campaign,
    Regex,
    /// Mapas: os popups do item e do waystone.
    Maps,
    Pob,
    Tools,
    /// Economia: o "Mudar a sua liga", que mora em Jogo.
    Economy,
    /// Minha build: o card (o Alt+B e o aviso), que mora em PoB2.
    MyBuild,
}

impl Origin {
    /// A seção que o "Ajustes" da aba abre.
    pub const fn section(self) -> Section {
        match self {
            Self::Campaign => Section::Campaign,
            Self::Regex => Section::Regex,
            Self::Maps => Section::Items,
            Self::Pob => Section::Pob,
            Self::Tools => Section::Tools,
            Self::Economy => Section::Game,
            Self::MyBuild => Section::Pob,
        }
    }

    /// O nome da aba (o do menu do topo), para o "Voltar para". A Regex, desde 10/12/2026 um item das Ferramentas, volta
    /// com o nome do item: o "Voltar" leva a ele, e não ao Macros que as Ferramentas abririam.
    pub const fn tab_key(self) -> &'static str {
        match self {
            Self::Campaign => "nav.campaign",
            Self::Regex => "tools.tab.regex",
            Self::Maps => "nav.maps",
            Self::Pob => "nav.pob",
            Self::Tools => "nav.tools",
            Self::Economy => "nav.economy",
            Self::MyBuild => "nav.myBuild",
        }
    }
}

/// Uma tecla apertada com o campo de atalho esperando, já com o nome que o navegador daria a ela.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyPress {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// O que acontece nesta tela. Fica aqui, e não na raiz: acrescentar um ajuste não mexe na raiz (`app/`) nem faz as outras
/// telas recompilarem.
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    SetSection(Section),
    /// O texto da busca. Vazio = a seção aberta volta.
    Search(String),
    // ── aparência ──
    SetLang(UiLang),
    SetGameNames(GameNames),
    SetAppScale(f64),
    SetMotion(Motion),
    /// O "Voltar para" do topo: a aba de onde as Configurações foram abertas.
    Back,
    // ── a janela do Guia (Geral) ──
    SetStartMinimized(bool),
    SetEscMenu(bool),
    // ── por cima do jogo ──
    /// O tamanho de todos os overlays (`hud.scale`).
    SetOverlayScale(f64),
    // ── as seções de função ──
    Campaign(campaign::Message),
    Regex(regex::Message),
    Items(items::Message),
    /// A pasta do PoB2. A raiz atende antes de chegar aqui: quem sabe do PoB2 achado é a aba PoB2.
    Pob(PobFolder),
    /// O som e o widget dos alarmes. A raiz atende antes de chegar aqui: quem grava o `ferramentas.json` é a aba
    /// Ferramentas.
    Alarm(crate::screens::tools::alarms::Message),
    // ── jogo ──
    /// `None` = detectar sozinho; `Some` = este arquivo.
    SetLogFile(Option<String>),
    /// Detecção automática desligada sem arquivo conhecido: o campo do caminho aparece.
    ManualLog,
    /// O campo do caminho: a pasta onde o jogo foi instalado, a pasta `logs` ou o próprio `Client.txt`.
    LogDraft(String),
    /// Enter ou "Salvar" no campo do caminho: grava o `Client.txt` achado nele.
    CommitLog,
    ReloadLog,
    /// O "Client.txt não encontrado" da barra de estado: abre esta tela em Jogo.
    ShowLog,
    CharacterDraft(String),
    CommitCharacter,
    TitleDraft(String),
    CommitTitle,
    // ── atalhos ──
    SetHotkeyMode(HotkeyMode),
    /// O campo deste atalho passa a esperar a tecla (clicar de novo cancela).
    Arm(&'static str),
    Key(KeyPress),
    ClearKey(&'static str),
    DefaultKey(&'static str),
    CheckAccess,
    // ── liga (Jogo) ──
    SetLeague(String),
    LoadLeagues,
    /// A resposta da rede. `None` = o trabalho morreu no meio.
    Leagues(Option<Result<Leagues, NetError>>),
    // ── preço ──
    SetPrice(bool),
    SetListing(Listing),
    SetStatRange(u32),
    SetCoreCurrency(CoreCurrency),
    SetShowSeller(bool),
    // ── a "Minha build" (PoB2) ──
    /// O card do Alt+B e o aviso de etapa nova (`follow.enabled`).
    SetFollow(bool),
    /// O aviso de etapa nova (`follow.notify`).
    SetFollowNotify(bool),
    // ── versão (Sobre) ──
    /// O cartão do atualizador. A raiz atende antes de chegar aqui: é o mesmo `Message::Updates` dela.
    Updates(crate::updates::Message),
    SetAutoCheck(bool),
    // ── ajuda ──
    Help(bool),
    /// "Personalizar atalhos", da Ajuda.
    HelpCustomize,
    /// O link do GitHub do projeto, no suporte da Ajuda.
    HelpProject,
}

/// O que a tela pede ao app depois de tratar a mensagem.
///
/// O que é só dela já ficou no [`State`]; aqui vai o que depende do app inteiro. É o que evita a tela conhecer a
/// bandeja, o arquivo de config, a camada de sistema ou a rede.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Nada além do que a tela resolveu sozinha.
    None,
    /// A config mudou: grave.
    Save,
    /// O idioma mudou: refaça o dicionário e a bandeja, e grave.
    Lang(UiLang),
    /// O HUD volta para o lugar de fábrica, que depende do monitor.
    ResetHud,
    /// Os atalhos mudaram (tecla, ou ajuste que liga e desliga um deles): grave e registre de novo.
    Hotkeys,
    /// O arquivo do log ou o personagem mudou: grave e recomece a leitura.
    Log,
    /// Recomece a leitura do `Client.txt` (Reconectar) e procure os arquivos de novo.
    ReloadLog,
    /// Procure os `Client.txt` no disco e entregue em [`State::set_logs`].
    FindLogs,
    /// O título extra da janela do jogo mudou: grave e avise a camada de sistema.
    GameTitle,
    /// Pergunte ao sistema se o Guia tem acesso ao teclado e entregue em [`State::set_access`].
    CheckAccess,
    /// Peça as ligas ao site de trade; a resposta volta em [`Message::Leagues`].
    LoadLeagues,
    /// Mostre esta tela (vinda da Ajuda ou da barra de estado, já na seção certa).
    Show,
    /// Volte para a aba de onde as Configurações foram abertas.
    Back(Origin),
    /// Abra a página do projeto no GitHub, no navegador (o suporte da Ajuda).
    OpenProject,
}

/// O que a camada de sistema sabe agora, entregue pela raiz a cada desenho.
#[derive(Debug, Clone, Copy)]
pub struct Facts<'a> {
    /// A versão do app.
    pub version: &'a str,
    /// Como vai a leitura do `Client.txt`.
    pub log_status: LogStatus,
    /// O arquivo que está sendo lido.
    pub log_file: Option<&'a Path>,
    /// Janela do jogo aberta. `None` = não deu para consultar.
    pub game_open: Option<bool>,
    /// O atualizador, para o cartão da seção Versão. `None` nos testes e exemplos sem atualizador.
    pub updates: Option<&'a crate::updates::State>,
    /// Os dados do jogo que o app já tem abertos: os nomes oficiais no idioma do jogo (prévia, moedas do preço).
    /// Antes a tela abria uma segunda cópia, que ficava até o app sair. `None` = os nomes saem em inglês.
    pub data: Option<&'a GameData>,
    /// O sistema sabe dizer qual janela está em foco (sem isso, o cronômetro não pausa fora do jogo).
    pub focus_detection: bool,
    /// O PoB2 achado e a pasta escolhida, da aba PoB2. `None` nos testes e exemplos.
    pub pob: Option<&'a crate::screens::pob::compare::State>,
    /// O som e o widget dos alarmes, do `ferramentas.json`. `None` nos testes e exemplos.
    pub tools: Option<&'a gde_core::tools::Tools>,
}

impl Default for Facts<'_> {
    fn default() -> Self {
        Self {
            version: "",
            log_status: LogStatus::Waiting,
            log_file: None,
            game_open: None,
            updates: None,
            data: None,
            focus_detection: true,
            pob: None,
            tools: None,
        }
    }
}

/// As ligas do site de trade, do jeito que estão agora.
#[derive(Debug, Clone, Default, PartialEq)]
enum LeagueList {
    /// Ninguém pediu ainda.
    #[default]
    Idle,
    Loading,
    Ready(Leagues),
    Failed(Option<NetError>),
}

/// O que a captura de tecla está dizendo ao jogador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Hint {
    /// Letra, número e espaço sozinhos são do jogo.
    NeedsModifier,
    /// Tecla que o Guia não sabe vigiar.
    Unsupported,
}

/// O estado só desta tela.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct State {
    section: Section,
    /// A aba de onde a tela foi aberta pelo "Ajustes" dela: o "Voltar para" aparece no topo até o jogador sair daqui.
    back: Option<Origin>,
    /// A pergunta de voltar as notas dos waystones ao padrão está aberta (Itens e waystones).
    resetting: bool,
    /// Rascunhos dos campos de texto. `None` = igual ao gravado. Só vão para a config com Enter ou "Salvar".
    character: Option<String>,
    title: Option<String>,
    log_path: Option<String>,
    /// A detecção automática foi desligada sem arquivo conhecido: o campo do caminho aparece.
    manual_log: bool,
    /// O caminho escrito não tem `Client.txt`: o aviso aparece embaixo do campo, até o jogador mexer nele.
    log_missing: bool,
    /// O atalho cujo campo espera a tecla.
    armed: Option<&'static str>,
    hint: Option<Hint>,
    /// O que valeu e o que não valeu na última vez que a raiz registrou os atalhos.
    report: Option<HotkeyReport>,
    /// O acesso ao teclado, na última vez que a raiz perguntou.
    access: Option<Access>,
    /// Os `Client.txt` achados no disco. `None` = ainda não procurou.
    logs: Option<Vec<ClientLog>>,
    leagues: LeagueList,
    /// A Ajuda está aberta por cima do conteúdo.
    help: bool,
    /// O texto da busca (Ctrl+F). Com palavras, o lugar da seção mostra os resultados.
    query: String,
    /// A arte da prévia (2,3 MB aberta), aberta no primeiro desenho e solta quando a janela fecha.
    preview: OnceCell<Option<iced::widget::image::Handle>>,
}

impl State {
    /// A janela fechou: solta a arte da prévia, que volta a ser aberta quando a seção aparecer de novo.
    pub fn release_art(&mut self) {
        self.preview = OnceCell::new();
    }

    /// A arte da prévia, aberta no primeiro pedido.
    fn preview_art(&self) -> Option<iced::widget::image::Handle> {
        self.preview.get_or_init(appearance::open_preview_art).clone()
    }

    /// O estado de partida. `GDE_SECTION=hotkeys` abre direto nos Atalhos (o nome é o de [`Section::name`]),
    /// `GDE_FROM=campaign` põe o "Voltar para" da Campanha e `GDE_HELP=1` abre a Ajuda — só servem ao modo captura, como
    /// a `GDE_TAB`.
    pub fn from_env() -> Self {
        let wanted = std::env::var("GDE_SECTION").unwrap_or_default();
        let section = Section::READY.into_iter().find(|section| section.name() == wanted).unwrap_or_default();
        let from = std::env::var("GDE_FROM").unwrap_or_default();
        let back = [Origin::Campaign, Origin::Regex, Origin::Maps, Origin::Pob, Origin::Tools, Origin::Economy, Origin::MyBuild]
            .into_iter()
            .find(|origin| origin.tab_key().ends_with(from.as_str()) && !from.is_empty());
        let help = std::env::var("GDE_HELP").is_ok_and(|value| value == "1");
        Self { section, back, help, ..Self::default() }
    }

    /// Qual seção está aberta.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Abre esta seção, vinda (ou não) do "Ajustes" de uma aba. Devolve o que a seção precisa saber do sistema ou da
    /// rede ao abrir.
    pub fn open(&mut self, section: Section, from: Option<Origin>) -> Action {
        self.place(section, from);
        self.needs()
    }

    /// Põe a tela nesta seção, sem pedir nada: quem abre pede depois ([`State::needs`]).
    fn place(&mut self, section: Section, from: Option<Origin>) {
        self.disarm();
        self.section = section;
        self.back = from;
        // A pergunta das notas padrão é do clique seguinte: quem chega de outra aba não a encontra aberta.
        self.resetting = false;
        self.help = false;
        self.query.clear();
    }

    /// A aba de onde a tela foi aberta, se foi pelo "Ajustes" de uma aba.
    pub fn origin(&self) -> Option<Origin> {
        self.back
    }

    /// O jogador saiu das Configurações: o "Voltar para" não vale mais.
    pub fn forget_origin(&mut self) {
        self.back = None;
    }

    /// O que a seção aberta precisa saber do sistema ou da rede e ainda não sabe — uma coisa de cada vez: a raiz pede
    /// de novo depois de entregar ([`Action::FindLogs`]).
    pub fn needs(&mut self) -> Action {
        match self.section {
            Section::Game if self.logs.is_none() => Action::FindLogs,
            Section::Game if self.leagues == LeagueList::Idle => self.load_leagues(),
            Section::Hotkeys if self.access.is_none() => Action::CheckAccess,
            _ => Action::None,
        }
    }

    /// A Ajuda está aberta?
    pub fn help_open(&self) -> bool {
        self.help
    }

    /// Algum campo de atalho espera a tecla, ou a Ajuda está aberta? Enquanto isso, a raiz entrega o teclado da janela
    /// ([`key_event`]).
    pub fn wants_keys(&self) -> bool {
        self.capturing() || self.help
    }

    /// Algum campo de atalho espera a tecla? A raiz só entrega o teclado para isso com esta tela à vista: um campo
    /// armado não pode pegar a tecla apertada em outra aba.
    pub fn capturing(&self) -> bool {
        self.armed.is_some()
    }

    /// O aviso vermelho (!) do cabeçalho, como no app em Electron: a chave do texto, ou `None` quando não há problema.
    /// Clicar nele abre esta tela nos atalhos ([`Message::HelpCustomize`]). A ordem é a de lá: o que impede os atalhos
    /// de funcionar (o acesso, no modo que está no ar), depois atalho em conflito ou recusado, depois o jogo não
    /// encontrado. O que conta como problema de acesso e como recusa, e o texto do aviso de acesso (o teclado no Linux,
    /// o jogo como administrador no Windows), é o sistema que diz ([`hotkey_setup`]).
    pub fn problem(&self, config: &AppConfig, game_open: Option<bool>) -> Option<&'static str> {
        let setup = hotkey_setup::describe(config);
        if let Some(access) = &self.access {
            if !hotkey_setup::access_warnings(running_mode(self), access).is_empty() {
                return Some(setup.access_alert);
            }
        }
        let refused = self.report.as_ref().is_some_and(|report| {
            setup.registers_keys(report.mode)
                && report.rejected.iter().any(|rejected| {
                    !matches!(rejected.reason, gde_platform::platform::RejectReason::Empty)
                })
        });
        if refused || !keys::conflicts(config).is_empty() {
            return Some("alert.hotkeys.linux");
        }
        (game_open == Some(false)).then_some("alert.nogame")
    }

    /// A raiz registrou os atalhos: o que valeu e o que foi recusado aparece na seção de atalhos.
    pub fn set_hotkey_report(&mut self, report: HotkeyReport) {
        self.report = Some(report);
    }

    /// A raiz perguntou ao sistema se o Guia tem acesso ao teclado.
    pub fn set_access(&mut self, access: Access) {
        self.access = Some(access);
    }

    /// A raiz procurou os `Client.txt` no disco.
    pub fn set_logs(&mut self, logs: Vec<ClientLog>) {
        self.logs = Some(logs);
    }

    /// Trata uma mensagem da tela. A config vem emprestada porque é do app, não da tela: o que muda aqui é gravado
    /// pela raiz quando a [`Action`] pedir.
    pub fn update(&mut self, message: Message, config: &mut AppConfig) -> Action {
        // Qualquer outra coisa que o jogador faça desarma o campo de atalho, menos a própria tecla. A resposta da rede
        // não é o jogador: chega quando chega, e não pode desarmar o campo no meio da escolha.
        if !matches!(message, Message::Key(_) | Message::Arm(_) | Message::Leagues(_)) {
            self.disarm();
        }
        // A pergunta das notas padrão só vale para o clique seguinte (a resposta da rede não é clique).
        let asked_reset =
            if matches!(message, Message::Leagues(_)) { self.resetting } else { std::mem::take(&mut self.resetting) };
        match message {
            Message::SetSection(section) => {
                self.section = section;
                // Escolher uma seção (no menu ou num resultado) fecha a busca.
                self.query.clear();
                // Entrar na seção já traz o que ela precisa saber do sistema ou da rede.
                self.needs()
            }
            Message::Back => self.back.map_or(Action::None, Action::Back),
            // O idioma mexe no dicionário e na bandeja, que são do app: só a raiz dá conta.
            Message::SetLang(lang) => Action::Lang(lang),
            Message::SetGameNames(mode) => {
                config.ui.game_names = mode;
                // Escolha à mão: a detecção automática não mexe mais (igual ao app em Electron).
                config.ui.game_names_manual = Some(true);
                Action::Save
            }
            Message::SetAppScale(scale) => {
                config.ui.app_scale = Some((scale * 20.0).round() / 20.0);
                Action::Save
            }
            Message::SetMotion(choice) => {
                config.ui.motion = Some(choice);
                Action::Save
            }
            Message::SetStartMinimized(on) => {
                config.window.start_minimized = on;
                Action::Save
            }
            Message::SetEscMenu(on) => {
                config.window.esc_menu = on;
                // O ESC é um atalho como os outros: ligar e desligar mexe no que está no ar.
                Action::Hotkeys
            }
            Message::SetOverlayScale(scale) => overlays::set_scale(config, scale),
            Message::Campaign(message) => campaign::update(message, config),
            Message::Regex(message) => regex::update(message, config),
            Message::Items(message) => match items::update(message, config, asked_reset) {
                items::Outcome::Ask => {
                    self.resetting = true;
                    Action::None
                }
                items::Outcome::Done(action) => action,
            },
            // A raiz atende os dois antes de chegarem aqui (`app/update.rs`).
            Message::Pob(_) | Message::Alarm(_) => Action::None,
            Message::SetLogFile(file) => {
                self.manual_log = false;
                self.log_path = None;
                self.log_missing = false;
                config.log.file = file.filter(|path| !path.trim().is_empty());
                Action::Log
            }
            Message::ManualLog => {
                self.manual_log = true;
                Action::None
            }
            Message::LogDraft(path) => {
                self.log_path = Some(path);
                self.log_missing = false;
                Action::None
            }
            Message::CommitLog => self.commit_log(config),
            Message::ReloadLog => {
                // Reconectar também procura de novo: o jogador pode ter acabado de instalar ou mover o jogo.
                self.logs = None;
                Action::ReloadLog
            }
            Message::CharacterDraft(name) => {
                self.character = Some(name);
                Action::None
            }
            Message::CommitCharacter => match self.character.take() {
                Some(name) => {
                    config.log.character = name.trim().to_owned();
                    Action::Log
                }
                None => Action::None,
            },
            Message::TitleDraft(title) => {
                self.title = Some(title);
                Action::None
            }
            Message::CommitTitle => match self.title.take() {
                Some(title) => {
                    let title = title.trim();
                    // Vazio volta a ser "automático", como no arquivo de fábrica (sem a chave).
                    config.window.game_title = (!title.is_empty()).then(|| title.to_owned());
                    Action::GameTitle
                }
                None => Action::None,
            },
            Message::SetHotkeyMode(mode) => {
                hotkey_setup::store_mode(config, mode);
                // O modo vale na próxima abertura (ver `hotkeys`): aqui só grava.
                Action::Save
            }
            Message::Arm(id) => {
                self.hint = None;
                self.armed = if self.armed == Some(id) { None } else { Some(id) };
                Action::None
            }
            Message::Key(press) => self.key(&press, config),
            Message::ClearKey(id) => set_key(config, id, ""),
            Message::DefaultKey(id) => set_key(config, id, &keys::default_value(id)),
            Message::CheckAccess => Action::CheckAccess,
            Message::SetPrice(on) => {
                config.price.enabled = on;
                // Os dois atalhos de preço só ficam no ar com a checagem ligada.
                Action::Hotkeys
            }
            Message::SetLeague(league) => {
                config.price.league = league;
                Action::Save
            }
            Message::LoadLeagues => self.load_leagues(),
            // A raiz atende o cartão do atualizador antes de a mensagem chegar aqui (`app/update.rs`).
            Message::Updates(_) => Action::None,
            Message::Leagues(answer) => {
                self.leagues = match answer {
                    Some(Ok(list)) => LeagueList::Ready(list),
                    Some(Err(err)) => LeagueList::Failed(Some(err)),
                    None => LeagueList::Failed(None),
                };
                Action::None
            }
            Message::SetListing(listing) => {
                config.price.listing = listing;
                Action::Save
            }
            Message::SetStatRange(range) => {
                config.price.stat_range = range.min(price::RANGE_MAX);
                Action::Save
            }
            Message::SetCoreCurrency(currency) => {
                config.price.core_currency = currency;
                Action::Save
            }
            Message::SetShowSeller(on) => {
                config.price.show_seller = on;
                Action::Save
            }
            Message::SetFollow(on) => {
                config.follow.enabled = on;
                // O Alt+B só fica no ar com a função ligada.
                Action::Hotkeys
            }
            Message::SetFollowNotify(on) => {
                config.follow.notify = on;
                Action::Save
            }
            Message::SetAutoCheck(on) => {
                config.updates.auto_check = on;
                Action::Save
            }
            Message::Help(open) => {
                self.help = open;
                Action::None
            }
            Message::HelpCustomize => {
                self.place(Section::Hotkeys, None);
                Action::Show
            }
            // A Ajuda fica aberta: a página vai para o navegador, e o jogador volta para onde estava.
            Message::HelpProject => Action::OpenProject,
            Message::ShowLog => {
                self.place(Section::Game, None);
                Action::Show
            }
            Message::Search(query) => {
                self.query = query;
                Action::None
            }
        }
    }

    /// O texto da busca (vazio quando não há busca).
    pub fn query(&self) -> &str {
        &self.query
    }

    /// Grava o `Client.txt` do caminho escrito. Vale a pasta onde o jogo foi instalado, e não só o arquivo: é o que o
    /// jogador sabe dizer quando a busca sozinha não acha o jogo. Na config vai sempre o arquivo, que é o que a 0.6.0
    /// em Electron lê no mesmo `log.file`. Sem log no caminho, nada é gravado e o aviso aparece embaixo do campo.
    fn commit_log(&mut self, config: &mut AppConfig) -> Action {
        // O "Copiar como caminho" do Explorador do Windows põe aspas em volta.
        let typed = self.log_path.as_deref().map(|path| path.trim().trim_matches('"').trim()).unwrap_or_default();
        if typed.is_empty() {
            self.log_path = None;
            return Action::None;
        }
        match poe_paths::client_log_at(Path::new(typed)) {
            Some(file) => {
                self.log_path = None;
                self.manual_log = false;
                self.log_missing = false;
                config.log.file = Some(file.to_string_lossy().into_owned());
                Action::Log
            }
            None => {
                self.log_missing = true;
                Action::None
            }
        }
    }

    fn disarm(&mut self) {
        self.armed = None;
        self.hint = None;
    }

    fn load_leagues(&mut self) -> Action {
        if self.leagues == LeagueList::Loading {
            return Action::None;
        }
        self.leagues = LeagueList::Loading;
        Action::LoadLeagues
    }

    /// Uma tecla chegou. Com um campo armado ela vira o atalho; com a Ajuda aberta, o Esc a fecha.
    fn key(&mut self, press: &KeyPress, config: &mut AppConfig) -> Action {
        let Some(id) = self.armed else {
            if self.help && press.key == "Escape" {
                self.help = false;
            }
            return Action::None;
        };
        let pressed = Pressed { key: &press.key, ctrl: press.ctrl, alt: press.alt, shift: press.shift };
        match keys::capture(pressed) {
            Captured::Clear => {
                self.disarm();
                set_key(config, id, "")
            }
            Captured::Set(text) => {
                self.disarm();
                set_key(config, id, &text)
            }
            Captured::Wait => Action::None,
            Captured::NeedsModifier => {
                self.hint = Some(Hint::NeedsModifier);
                Action::None
            }
            Captured::Unsupported => {
                self.hint = Some(Hint::Unsupported);
                Action::None
            }
        }
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, config: &'a AppConfig, facts: Facts<'a>) -> Element<'a, Message> {
        // Os dois grupos com o nome em cima, e o Sobre no fim, sozinho.
        let item = |section: Section| {
            widgets::side_item(
                theme,
                section.icon(),
                dict.t(section.label_key()),
                Message::SetSection(section),
                section == self.section && self.query.trim().is_empty(),
            )
        };
        let eyebrow = |key: &str, top: f32| {
            container(widgets::eyebrow(theme, &dict.t(key)))
                .padding(Padding { top: theme.px(top), bottom: theme.px(4.0), left: theme.px(14.0), right: 0.0 })
        };
        let mut menu = Column::new().spacing(theme.px(4.0)).width(Length::Fill).push(eyebrow("set.menu.guide", 0.0));
        menu = Section::GUIDE.into_iter().fold(menu, |menu, section| menu.push(item(section)));
        menu = menu.push(eyebrow("set.menu.features", 14.0));
        menu = Section::FEATURES.into_iter().fold(menu, |menu, section| menu.push(item(section)));
        menu = menu
            .push(container(widgets::hairline(tk::LINE)).padding(Padding::from([theme.px(10.0), theme.px(14.0)])))
            .push(item(Section::About));
        // A folga de cima é onde a ponta do estandarte pende. A busca fica em cima do menu, fora da rolagem.
        let side_width = motion::lerp(230.0, 300.0, ((theme.room() - 0.75) / 0.2).clamp(0.0, 1.0));
        let find = widgets::search_field_with_id(theme, &dict.t("set.search.ph"), &self.query, Message::Search, SEARCH_ID);
        let side = container(
            Column::new()
                .spacing(theme.px(14.0))
                .push(find)
                .push(scrollable(menu).direction(widgets::slim_bar()).style(widgets::slim_rail)),
        )
        .width(Length::Fixed(theme.px(side_width)))
        .padding(Padding { top: theme.px(64.0), right: theme.px(14.0), bottom: theme.px(20.0), left: theme.px(26.0) });

        let scene = Scene { theme, dict, pace, config, facts, state: self };
        let searching = !self.query.trim().is_empty();
        let body = match self.section {
            _ if searching => results(scene, &self.query),
            Section::General => appearance::view(scene),
            Section::Game => game::view(scene),
            Section::Hotkeys => hotkeys::view(scene),
            Section::Overlays => overlays::view(scene),
            Section::Campaign => campaign::view(scene),
            Section::Regex => regex::view(scene),
            Section::Items => items::view(scene),
            Section::Pob => pob::view(scene),
            Section::Price => price::view(scene),
            Section::Tools => tools::view(scene),
            Section::About => about::view(scene),
        };
        // Vinda do "Ajustes" de uma aba, o caminho de volta fica em cima de tudo.
        let body: Element<'a, Message> = match self.back.filter(|_| !searching) {
            Some(origin) => {
                let back = dict.tp("set.back", &[("tab", &dict.t(origin.tab_key()))]);
                Column::new().spacing(theme.px(18.0)).push(widgets::accent_link(theme, back, Message::Back)).push(body).into()
            }
            None => body,
        };
        let page = container(body).width(Length::Fill).padding(Padding {
            top: theme.px(40.0),
            right: theme.px(34.0),
            bottom: theme.px(34.0),
            left: theme.px(48.0),
        });
        // Trocar de seção: o conteúdo sobe de trás de um véu da cor do fundo. A busca não sobe a cada letra.
        let shown = if searching { "set.search.title" } else { self.section.label_key() };
        let page = motion::reveal(pace, motion::key(shown), page).rise(theme.px(12.0)).veil(tk::BG);

        row![side, vertical_line(), container(scrollable(page).height(Length::Fill)).width(Length::Fill)]
            .height(Length::Fill)
            .into()
    }
}

/// O campo da busca, que o Ctrl+F da janela procura ([`focus_search`]).
const SEARCH_ID: &str = "settings-search";

/// O Ctrl+F nas Configurações: o cursor vai para a busca, com o texto dela selecionado.
pub fn focus_search<T: Send + 'static>() -> iced::Task<T> {
    use iced::widget::operation;
    iced::Task::batch([operation::focus(SEARCH_ID), operation::select_all(SEARCH_ID)])
}

/// Os resultados da busca, no lugar da seção: o caminho (seção › grupo), o rótulo e a explicação de cada linha. O clique
/// abre a seção dela.
fn results<'a>(scene: Scene<'_>, query: &str) -> Element<'a, Message> {
    let Scene { theme, dict, .. } = scene;
    let hits = search::find(query, dict);
    let count = match hits.len() {
        0 => dict.tp("set.search.none", &[("q", query.trim())]),
        1 => dict.t("set.search.count.1"),
        n => dict.tp("set.search.count.n", &[("n", &n.to_string())]),
    };
    let head = widgets::section_head(theme, dict.t("set.search.title"), count);
    let list = hits.into_iter().fold(Column::new().spacing(theme.px(4.0)), |list, hit| {
        let mut words = Column::new().spacing(theme.px(3.0)).width(Length::Fill);
        if let Some(path) = hit.path {
            words = words.push(say(theme, path, Fs::Xs, tk::MUTED));
        }
        words = words.push(text(hit.label).font(tk::body_font()).size(theme.fs(Fs::Md)));
        if let Some(about) = hit.about {
            words = words.push(say(theme, about, Fs::Sm, tk::TEXT_2).line_height(1.4));
        }
        let line = iced::widget::button(words)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(10.0), theme.px(14.0)]))
            .on_press(Message::SetSection(hit.section))
            .style(|_, status| {
                let touch = widgets::Touch::of(status);
                iced::widget::button::Style {
                    background: Some(iced::Background::Color(widgets::veil(touch, 0.03))),
                    text_color: if touch.lit() { tk::EMBER } else { tk::TEXT },
                    border: iced::Border { radius: iced::border::Radius::new(tk::RADIUS_SM), ..Default::default() },
                    ..Default::default()
                }
            });
        list.push(line)
    });
    sheet(theme, vec![head, list.into()])
}

/// O que os Ajustes das outras abas mostram no lugar de um atalho: no modo em que as teclas não são escolhidas no Guia,
/// o comando que o jogador liga a uma tecla nos atalhos do sistema; no outro, a tecla escolhida aqui (ou "nenhum").
/// Trocar, só nas Configurações.
pub fn shortcut_text(config: &AppConfig, dict: Dictionary, id: &str) -> String {
    if !hotkey_setup::describe(config).keys_in_app() {
        return hotkey_setup::action_command(id);
    }
    match keys::value(&config.hotkeys, id).map(str::trim) {
        Some(accel) if !accel.is_empty() => keys::pretty(accel),
        _ => dict.t("settings.hk.none"),
    }
}

/// Grava o atalho e pede para registrar de novo.
fn set_key(config: &mut AppConfig, id: &str, accel: &str) -> Action {
    if keys::set(&mut config.hotkeys, id, accel) {
        Action::Hotkeys
    } else {
        Action::None
    }
}

/// O que cada seção recebe para se desenhar.
#[derive(Clone, Copy)]
struct Scene<'a> {
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    config: &'a AppConfig,
    facts: Facts<'a>,
    state: &'a State,
}

/// Converte o evento do iced no nome que o navegador daria à tecla — é o que a regra de captura do `gde-core`
/// recebe. Só o aperto conta, e a repetição automática não (uma tecla do jogador = uma ação).
pub fn key_event(event: iced::keyboard::Event) -> Option<Message> {
    use iced::keyboard::{key::Named, Event, Key};
    let Event::KeyPressed { key, modifiers, repeat: false, .. } = event else { return None };
    let name = match key.as_ref() {
        Key::Character(text) => text.to_owned(),
        Key::Named(named) => match named {
            Named::Escape => "Escape".into(),
            Named::Backspace => "Backspace".into(),
            Named::Delete => "Delete".into(),
            Named::Control => "Control".into(),
            Named::Shift => "Shift".into(),
            Named::Alt => "Alt".into(),
            Named::AltGraph => "AltGraph".into(),
            Named::Meta | Named::Super => "Meta".into(),
            Named::CapsLock => "CapsLock".into(),
            Named::Space => " ".into(),
            Named::Enter => "Enter".into(),
            Named::Tab => "Tab".into(),
            Named::ArrowUp => "ArrowUp".into(),
            Named::ArrowDown => "ArrowDown".into(),
            Named::ArrowLeft => "ArrowLeft".into(),
            Named::ArrowRight => "ArrowRight".into(),
            Named::PageUp => "PageUp".into(),
            Named::PageDown => "PageDown".into(),
            Named::Home => "Home".into(),
            Named::End => "End".into(),
            Named::Insert => "Insert".into(),
            other => function_key(other)?,
        },
        Key::Unidentified => return None,
    };
    Some(Message::Key(KeyPress { key: name, ctrl: modifiers.control(), alt: modifiers.alt(), shift: modifiers.shift() }))
}

/// F1 a F24 pelo nome do iced (`F6` → `"F6"`). Outra tecla nomeada não é atalho que o Guia vigie.
fn function_key(named: iced::keyboard::key::Named) -> Option<String> {
    let name = format!("{named:?}");
    let digits = name.strip_prefix('F')?;
    (!digits.is_empty() && digits.len() <= 2 && digits.chars().all(|c| c.is_ascii_digit())).then_some(name)
}

// ───────────────────────── peças comuns às seções ─────────────────────────

/// O fio que separa o menu do conteúdo.
fn vertical_line<'a>() -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::with_alpha(tk::LINE, 0.7))),
            ..Default::default()
        })
        .into()
}

/// Um texto da tela, na fonte do corpo.
fn say<'a>(theme: Theme, content: String, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// O cabeçalho da seção: nome e subtítulo.
fn head<'a>(scene: Scene<'_>, section: Section) -> Element<'a, Message> {
    widgets::section_head(scene.theme, scene.dict.t(section.label_key()), scene.dict.t(section.sub_key()))
}

/// Um grupo: o título e as linhas, com um fio entre elas.
fn group<'a>(theme: Theme, title: String, rows: Vec<Element<'a, Message>>) -> Column<'a, Message> {
    let mut list = Column::new().push(widgets::group_head(theme, &title));
    for (index, line) in rows.into_iter().enumerate() {
        if index > 0 {
            list = list.push(widgets::hairline(tk::LINE));
        }
        list = list.push(line);
    }
    list
}

/// Uma nota embaixo de uma linha.
fn note<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Message> {
    container(say(theme, content, Fs::Sm, color).line_height(1.45))
        .padding(Padding { top: theme.px(6.0), bottom: theme.px(10.0), ..Padding::ZERO })
        .into()
}

/// Um aviso em destaque (o `.callout` do app em Electron): ícone, título e o texto.
fn callout<'a>(theme: Theme, icon: Icon, title: String, lines: Vec<String>, tone: Color) -> Element<'a, Message> {
    let mut words = Column::new()
        .spacing(theme.px(6.0))
        .push(say(theme, title, Fs::Md, tk::TEXT));
    for line in lines {
        words = words.push(say(theme, line, Fs::Sm, tk::TEXT_2).line_height(1.45));
    }
    container(row![widgets::glyph(theme, icon, theme.px(20.0), tone), words.width(Length::Fill)].spacing(theme.px(14.0)))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(14.0), theme.px(18.0)]))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(tk::with_alpha(tone, 0.06))),
            border: iced::Border { color: tk::with_alpha(tone, 0.45), width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// A coluna de uma seção, na largura de leitura.
fn sheet<'a>(theme: Theme, parts: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    Column::with_children(parts).spacing(theme.px(36.0)).max_width(theme.px(720.0)).into()
}

/// As teclas de uma função, só para ver: trocar é nos Atalhos, o único lugar onde as teclas mudam. Cada linha é o
/// atalho (o `id` dos [`keys::FIELDS`]), o nome e, se houver, a explicação. No modo em que as teclas não são escolhidas
/// no Guia, aparece o comando que o jogador liga a uma tecla no sistema ([`shortcut_text`]).
fn keys_group<'a>(scene: Scene<'_>, rows: Vec<(&'static str, String, Option<String>)>) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let mut lines: Vec<Element<'a, Message>> = rows
        .into_iter()
        .map(|(id, label, about)| {
            let set = keys::value(&config.hotkeys, id).is_some_and(|accel| !accel.trim().is_empty());
            let color = if set || !hotkey_setup::describe(config).keys_in_app() { tk::COPPER_2 } else { tk::MUTED };
            widgets::setting_row(theme, label, about, say(theme, shortcut_text(config, dict, id), Fs::Md, color))
        })
        .collect();
    if !hotkey_setup::describe(config).keys_in_app() {
        lines.push(note(theme, dict.t("set.ovKeys.d"), tk::MUTED));
    }
    let change = container(widgets::accent_link(theme, dict.t("set.keys.change"), Message::SetSection(Section::Hotkeys)))
        .padding(Padding { top: theme.px(10.0), ..Padding::ZERO });
    group(theme, dict.t("set.keys"), lines).push(change).into()
}

/// O caminho para outra seção, no fim de uma linha: "Campanha ›".
fn go_to<'a>(theme: Theme, dict: Dictionary, section: Section) -> Element<'a, Message> {
    widgets::accent_link(theme, dict.tp("set.go", &[("name", &dict.t(section.label_key()))]), Message::SetSection(section))
}

/// O modo dos atalhos que vale nesta abertura do app, pelo que a raiz registrou.
fn running_mode(state: &State) -> Option<HotkeyMode> {
    state.report.as_ref().map(|report| report.mode)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O ganho do Message por tela: dá para conferir a tela sem montar o app e sem abrir janela.
    pub(super) fn config_de_teste() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    pub(super) fn tecla(key: &str, ctrl: bool, alt: bool, shift: bool) -> Message {
        Message::Key(KeyPress { key: key.into(), ctrl, alt, shift })
    }

    #[test]
    fn trocar_de_secao_e_assunto_da_tela_so() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.section(), Section::General);

        let acao = tela.update(Message::SetSection(Section::Campaign), &mut config);

        assert_eq!(acao, Action::None, "mudar de seção não precisa gravar nada");
        assert_eq!(tela.section(), Section::Campaign);
    }

    /// A busca não grava nada nem troca de seção; escolher uma seção (o clique num resultado) a fecha.
    #[test]
    fn a_busca_e_da_tela_e_o_resultado_leva_a_secao() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let antes = config.clone();

        assert_eq!(tela.update(Message::Search("bandeja".into()), &mut config), Action::None);
        assert_eq!(tela.query(), "bandeja");
        assert_eq!(tela.section(), Section::General, "buscar não troca de seção");
        for pace in [Pace::STILL, Pace::POSED] {
            for lang in UiLang::ALL {
                let _ = tela.view(Theme::default(), Dictionary::new(lang), pace, &config, Facts::default());
            }
        }
        // Sem resultado também monta.
        tela.update(Message::Search("zzzz".into()), &mut config);
        let _ = tela.view(Theme::default(), Dictionary::new(UiLang::PtBr), Pace::STILL, &config, Facts::default());

        tela.update(Message::SetSection(Section::Campaign), &mut config);
        assert_eq!(tela.query(), "", "o resultado abre a seção e fecha a busca");
        assert_eq!(tela.section(), Section::Campaign);
        assert_eq!(config, antes, "a busca não mexe na config");
    }

    /// Entrar numa seção pede à raiz o que ela precisa saber — uma vez só.
    #[test]
    fn entrar_na_secao_pede_o_que_ela_precisa() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        // Jogo precisa de duas coisas: os arquivos do log e, depois de entregues, as ligas.
        assert_eq!(tela.update(Message::SetSection(Section::Game), &mut config), Action::FindLogs);
        tela.set_logs(Vec::new());
        assert_eq!(tela.needs(), Action::LoadLeagues, "a raiz pede de novo depois de entregar");
        assert_eq!(tela.update(Message::SetSection(Section::Game), &mut config), Action::None, "já está pedindo");

        assert_eq!(tela.update(Message::SetSection(Section::Hotkeys), &mut config), Action::CheckAccess);
        tela.set_access(Access::default());
        assert_eq!(tela.update(Message::SetSection(Section::Hotkeys), &mut config), Action::None);
        assert_eq!(tela.update(Message::SetSection(Section::Price), &mut config), Action::None, "a liga saiu do Preço");
    }

    /// Cada seção aparece uma vez no menu: nos dois grupos ou, o Sobre, no fim.
    #[test]
    fn toda_secao_esta_no_menu_uma_vez() {
        let mut menu: Vec<Section> = Section::GUIDE.into_iter().chain(Section::FEATURES).collect();
        menu.push(Section::About);
        assert_eq!(menu, Section::READY.to_vec());
        for group in keys::Group::ALL {
            assert!(Section::FEATURES.contains(&Section::of_keys(group)), "{group:?}");
        }
    }

    /// O "Ajustes" de uma aba abre a seção dela, com o "Voltar para"; sair das Configurações apaga o caminho de volta.
    #[test]
    fn o_ajustes_da_aba_abre_a_secao_com_o_caminho_de_volta() {
        let mut config = config_de_teste();
        for origin in [Origin::Campaign, Origin::Regex, Origin::Maps, Origin::Pob, Origin::Tools, Origin::Economy, Origin::MyBuild] {
            let mut tela = State::default();
            tela.update(Message::Search("hud".into()), &mut config);
            tela.open(origin.section(), Some(origin));
            assert_eq!((tela.section(), tela.query()), (origin.section(), ""));
            assert_eq!(tela.update(Message::Back, &mut config), Action::Back(origin));
            for lang in UiLang::ALL {
                assert!(Dictionary::new(lang).has(origin.tab_key()), "{origin:?}");
                let _ = tela.view(Theme::default(), Dictionary::new(lang), Pace::STILL, &config, Facts::default());
            }
            tela.forget_origin();
            assert_eq!(tela.update(Message::Back, &mut config), Action::None);
        }
        assert_eq!(Origin::Maps.section(), Section::Items);
        assert_eq!(Origin::Economy.section(), Section::Game, "a liga mora em Jogo");
    }

    #[test]
    fn os_ajustes_mexem_na_config_e_pedem_para_gravar() {
        let mut tela = State::default();
        let mut config = config_de_teste();

        assert_eq!(tela.update(Message::SetAppScale(1.25), &mut config), Action::Save);
        assert_eq!(config.ui.app_scale, Some(1.25));

        assert_eq!(tela.update(Message::SetEscMenu(false), &mut config), Action::Hotkeys, "o ESC é um atalho");
        assert!(!config.window.esc_menu);

        assert_eq!(tela.update(Message::SetStartMinimized(false), &mut config), Action::Save);
        assert!(!config.window.start_minimized);

        assert_eq!(tela.update(Message::SetAutoCheck(false), &mut config), Action::Save);
        assert!(!config.updates.auto_check);
    }

    /// Quem fecha o HUD no X precisa de onde abrir de novo: a seção Campanha.
    #[test]
    fn a_chave_do_hud_liga_e_desliga() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert!(config.hud.enabled);
        assert_eq!(tela.update(Message::Campaign(campaign::Message::Hud(false)), &mut config), Action::Save);
        assert!(!config.hud.enabled);
    }

    #[test]
    fn as_chaves_do_item_e_do_waystone_gravam() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::Items(items::Message::ItemInfo(false)), &mut config), Action::Save);
        assert_eq!(tela.update(Message::Items(items::Message::Enabled(false)), &mut config), Action::Save);
        assert!(!config.item_info.enabled && !config.map_info.enabled);
    }

    /// O lugar de fábrica depende do monitor: a tela só pede, quem sabe é a raiz.
    #[test]
    fn restaurar_a_posicao_e_pedido_para_a_raiz() {
        let mut config = config_de_teste();
        let antes = config.clone();
        assert_eq!(State::default().update(Message::Campaign(campaign::Message::ResetHud), &mut config), Action::ResetHud);
        assert_eq!(config, antes);
    }

    #[test]
    fn a_escala_pula_de_cinco_em_cinco() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        tela.update(Message::SetAppScale(1.1749), &mut config);
        assert_eq!(config.ui.app_scale, Some(1.15));
    }

    #[test]
    fn escolher_o_idioma_do_jogo_a_mao_desliga_a_deteccao() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::SetGameNames(GameNames::Pt), &mut config), Action::Save);
        assert_eq!(config.ui.game_names, GameNames::Pt);
        assert_eq!(config.ui.game_names_manual, Some(true));
    }

    /// O idioma da interface não é da tela: ela devolve o pedido e a raiz refaz dicionário e bandeja.
    #[test]
    fn o_idioma_da_interface_volta_como_pedido_para_a_raiz() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let acao = tela.update(Message::SetLang(UiLang::En), &mut config);
        assert_eq!(acao, Action::Lang(UiLang::En));
        assert_eq!(config.ui.lang, UiLang::PtBr, "a tela não mexe no idioma por conta própria");
    }

    #[test]
    fn escolher_as_animacoes_pede_para_gravar() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        for escolha in [Motion::Subtle, Motion::Off, Motion::Full] {
            assert_eq!(tela.update(Message::SetMotion(escolha), &mut config), Action::Save);
            assert_eq!(config.motion(), escolha);
        }
    }

    /// A captura de tecla de ponta a ponta: armar, apertar, gravar no formato do Electron e desarmar.
    #[test]
    fn a_captura_grava_a_tecla_e_desarma() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert!(!tela.wants_keys());
        assert_eq!(tela.update(Message::Arm("next"), &mut config), Action::None);
        assert!(tela.wants_keys(), "com o campo armado, a raiz entrega o teclado");

        // Só o modificador: continua esperando.
        assert_eq!(tela.update(tecla("Control", true, false, false), &mut config), Action::None);
        assert!(tela.wants_keys());
        // Letra sozinha: espera, com a explicação.
        assert_eq!(tela.update(tecla("n", false, false, false), &mut config), Action::None);
        assert_eq!(tela.hint, Some(Hint::NeedsModifier));

        assert_eq!(tela.update(tecla("n", true, false, true), &mut config), Action::Hotkeys);
        assert_eq!(config.hotkeys.next, "Ctrl+Shift+N");
        assert!(!tela.wants_keys(), "gravou, desarmou");

        // Esc limpa, como no app em Electron.
        tela.update(Message::Arm("next"), &mut config);
        assert_eq!(tela.update(tecla("Escape", false, false, false), &mut config), Action::Hotkeys);
        assert_eq!(config.hotkeys.next, "");
    }

    #[test]
    fn clicar_de_novo_no_campo_cancela_e_tecla_sem_campo_nao_faz_nada() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let antes = config.clone();
        tela.update(Message::Arm("hideout"), &mut config);
        tela.update(Message::Arm("hideout"), &mut config);
        assert!(!tela.wants_keys());
        assert_eq!(tela.update(tecla("F9", false, false, false), &mut config), Action::None);
        assert_eq!(config, antes);

        // A resposta da rede não desarma; armar outro campo troca o armado; mexer em outro ajuste desarma.
        tela.update(Message::Arm("hideout"), &mut config);
        tela.update(Message::Leagues(None), &mut config);
        assert!(tela.capturing());
        tela.update(Message::Arm("hideout"), &mut config);
        tela.update(Message::Arm("omnikey"), &mut config);
        assert_eq!(tela.armed, Some("omnikey"));
        tela.update(Message::Campaign(campaign::Message::Hud(true)), &mut config);
        assert!(!tela.wants_keys());
    }

    #[test]
    fn limpar_e_voltar_ao_padrao() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        assert_eq!(tela.update(Message::ClearKey("omnikey"), &mut config), Action::Hotkeys);
        assert_eq!(config.hotkeys.omnikey, "");
        assert_eq!(tela.update(Message::DefaultKey("omnikey"), &mut config), Action::Hotkeys);
        assert_eq!(config.hotkeys.omnikey, "Capslock");
    }

    /// Com a Ajuda aberta, o Esc a fecha (e não apaga atalho nenhum).
    #[test]
    fn o_esc_fecha_a_ajuda() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        tela.update(Message::Help(true), &mut config);
        assert!(tela.help_open() && tela.wants_keys());
        assert_eq!(tela.update(tecla("Escape", false, false, false), &mut config), Action::None);
        assert!(!tela.help_open());
        assert_eq!(config.hotkeys, config_de_teste().hotkeys);

        tela.update(Message::Help(true), &mut config);
        assert_eq!(tela.update(Message::HelpCustomize, &mut config), Action::Show);
        assert!(!tela.help_open());
        assert_eq!(tela.section(), Section::Hotkeys);

        tela.update(Message::Help(true), &mut config);
        assert_eq!(tela.update(Message::HelpProject, &mut config), Action::OpenProject);
        assert!(tela.help_open(), "o link vai para o navegador, e a Ajuda fica aberta");
    }

    #[test]
    fn o_modo_dos_atalhos_grava() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let antes = hotkey_setup::chosen_mode(&config);
        assert_eq!(tela.update(Message::SetHotkeyMode(HotkeyMode::Evdev), &mut config), Action::Save);
        // Onde o sistema oferece o modo, ele fica gravado; onde não oferece, nada muda (no Windows, o modo é sempre o
        // registrado no sistema).
        let oferecido = hotkey_setup::describe(&config).route(HotkeyMode::Evdev).map(|route| route.mode);
        assert_eq!(hotkey_setup::chosen_mode(&config), oferecido.or(antes));
    }

    /// O evento do iced vira o nome que a regra de captura espera; repetição automática e soltura não contam.
    #[test]
    fn o_evento_do_teclado_vira_o_nome_do_navegador() {
        use iced::keyboard::key::{Code, Named, Physical};
        use iced::keyboard::{Event, Key, Location, Modifiers};
        let aperto = |key: Key, modifiers: Modifiers, repeat: bool| Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: Physical::Code(Code::KeyA),
            location: Location::Standard,
            modifiers,
            text: None,
            repeat,
        };
        let nome = |event| match key_event(event) {
            Some(Message::Key(press)) => Some(press),
            _ => None,
        };
        let f6 = nome(aperto(Key::Named(Named::F6), Modifiers::empty(), false)).unwrap();
        assert_eq!((f6.key.as_str(), f6.ctrl), ("F6", false));
        let ctrl_d = nome(aperto(Key::Character("d".into()), Modifiers::CTRL, false)).unwrap();
        assert_eq!((ctrl_d.key.as_str(), ctrl_d.ctrl, ctrl_d.alt), ("d", true, false));
        assert_eq!(nome(aperto(Key::Named(Named::Space), Modifiers::ALT, false)).unwrap().key, " ");
        assert_eq!(nome(aperto(Key::Named(Named::CapsLock), Modifiers::empty(), false)).unwrap().key, "CapsLock");
        assert_eq!(nome(aperto(Key::Named(Named::F6), Modifiers::empty(), true)), None, "repetição não conta");
        assert_eq!(nome(aperto(Key::Named(Named::MediaPlayPause), Modifiers::empty(), false)), None);
        assert_eq!(function_key(Named::F24).as_deref(), Some("F24"));
        assert_eq!(function_key(Named::Fn), None);
    }

    #[test]
    fn a_tela_monta_em_toda_secao_e_em_todo_ritmo() {
        let config = config_de_teste();
        for section in Section::READY {
            let mut tela = State::default();
            tela.update(Message::SetSection(section), &mut config.clone());
            for pace in [Pace::STILL, Pace::POSED, Pace::overlay(Motion::Full)] {
                for lang in UiLang::ALL {
                    let _ = tela.view(Theme::default(), Dictionary::new(lang), pace, &config, Facts::default());
                }
            }
        }
    }

    #[test]
    fn toda_secao_tem_nome_e_subtitulo_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for section in Section::READY {
                assert!(dict.has(section.label_key()), "falta {} em {}", section.label_key(), lang.tag());
                assert!(dict.has(section.sub_key()), "falta {} em {}", section.sub_key(), lang.tag());
            }
        }
    }

    /// O (!) do cabeçalho segue a ordem do app em Electron, e some quando não há nada a resolver. Com os modos e as
    /// portas do Linux, que é onde o sistema descreve modos e avisos de acesso.
    #[cfg(target_os = "linux")]
    #[test]
    fn o_aviso_do_cabecalho_aponta_o_problema_mais_grave() {
        use gde_platform::access::Door;
        use gde_platform::platform::{RejectReason, Rejected};
        let mut config = config_de_teste();
        let mut tela = State::default();
        assert_eq!(tela.problem(&config, None), None);
        assert_eq!(tela.problem(&config, Some(true)), None);
        assert_eq!(tela.problem(&config, Some(false)), Some("alert.nogame"));

        config.hotkeys.next = "Ctrl+D".into();
        assert_eq!(tela.problem(&config, Some(false)), Some("alert.hotkeys.linux"));
        config.hotkeys.next = String::new();
        tela.set_hotkey_report(HotkeyReport {
            mode: HotkeyMode::Evdev,
            accepted: vec![],
            rejected: vec![Rejected { id: "omnikey".into(), accel: "Capslock".into(), reason: RejectReason::NoDevice }],
        });
        assert_eq!(tela.problem(&config, None), Some("alert.hotkeys.linux"));

        // Sem ler o teclado, o /dev/input fechado não atrapalha nada; o /dev/uinput fechado sempre atrapalha.
        tela.set_hotkey_report(HotkeyReport { mode: HotkeyMode::Compositor, ..HotkeyReport::default() });
        tela.set_access(Access { input: Door::Denied, uinput: Door::Open });
        assert_eq!(tela.problem(&config, None), None);
        tela.set_access(Access { input: Door::Open, uinput: Door::Denied });
        assert_eq!(tela.problem(&config, Some(false)), Some("alert.access"));
        for lang in UiLang::ALL {
            for chave in ["alert.access", "alert.hotkeys.linux", "alert.nogame"] {
                assert!(Dictionary::new(lang).has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// No Windows o aviso de acesso é o jogo como administrador: os atalhos chegam, quem falha é a tecla mandada ao jogo.
    #[cfg(target_os = "windows")]
    #[test]
    fn no_windows_o_aviso_do_cabecalho_e_o_do_administrador() {
        use gde_platform::access::Door;
        let config = config_de_teste();
        let mut tela = State::default();
        tela.set_access(Access { input: Door::Unknown, uinput: Door::Denied });
        assert_eq!(tela.problem(&config, None), Some("alert.admin"));
        for lang in UiLang::ALL {
            assert!(Dictionary::new(lang).has("alert.admin"), "falta alert.admin em {}", lang.tag());
        }
    }

    /// Os Ajustes das abas mostram o comando no modo do sistema e a tecla no modo que lê o teclado (os dois do Linux).
    #[cfg(target_os = "linux")]
    #[test]
    fn os_ajustes_das_abas_mostram_o_atalho_do_modo_escolhido() {
        let mut config = config_de_teste();
        let dict = Dictionary::new(UiLang::PtBr);
        assert_eq!(shortcut_text(&config, dict, "omnikey"), "guia-do-exilado --acao omnikey");
        hotkey_setup::store_mode(&mut config, HotkeyMode::Evdev);
        assert_eq!(shortcut_text(&config, dict, "omnikey"), "Caps Lock");
        assert_eq!(shortcut_text(&config, dict, "next"), dict.t("settings.hk.none"));
    }

    /// A Transmissão (OBS) saiu do escopo da migração: não pode voltar por engano.
    #[test]
    fn a_transmissao_nao_volta() {
        assert!(Section::READY.iter().all(|section| !section.label_key().contains("obs")));
    }
}
