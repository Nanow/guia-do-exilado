//! Os overlays: janelas pequenas, sem borda, por cima do jogo.
//!
//! Cada um é dono das suas mensagens, como as telas da janela principal. A diferença é o estado:
//! quem sabe o que está acontecendo é a janela principal, que manda um **retrato** pronto
//! (`gde_core::hud::HudSnapshot`, por exemplo) e recebe comandos de volta. É o mesmo desenho do
//! app em Electron (`hud-sync.service.ts`), e deixa o overlay sem regra nenhuma dentro.
//!
//! Onde cada overlay aparece e com que tamanho é conta do `gde_core::overlay`, testada sem abrir
//! janela.
//!
//! **Quem abre as janelas é outro motor, em outro processo.** No Wayland só o `wlr-layer-shell` deixa o
//! app escolher onde a janela fica, e o motor que fala esse protocolo ignora, em silêncio, o que a
//! janela principal precisa (abrir, arrastar, minimizar, esconder, focar). Então cada um fica com o que
//! sabe fazer, e os dois conversam por [`Overlays`] e [`Event`]. O processo dos overlays abre as janelas por um de
//! dois caminhos ([`Engine`]): o `wlr-layer-shell` ou a janela comum, que é a do Windows e a do X11. As contas e a
//! conversa são as mesmas nos dois.
//!
//! Outro **processo**, e não outra thread, porque o driver da NVIDIA não aguenta duas conexões Vulkan no
//! mesmo: destruir uma derruba o app no meio do quadro da outra (visto dentro do jogo e reproduzido). E
//! assim uma queda do overlay fica no overlay. Ver `docs/MIGRACAO_RUST.md`, "Decisões que continuam valendo".
//!
//! | Arquivo | Lado | Papel |
//! | --- | --- | --- |
//! | `wire` | os dois | O que atravessa, uma linha de JSON por recado |
//! | `process` | o app | Abre, vigia e reabre o processo |
//! | `stage` | o processo | O motor dos overlays, e a janela do HUD |
//! | `layer` | o processo | O caminho do `wlr-layer-shell` (só no Linux) |
//! | `windowed` | o processo | O caminho da janela comum (o Windows e o X11) |
//! | `popup` | o processo | A janela dos overlays que abrem junto ao mouse |
//! | `hud`, `item`, `macros`, `quick` | o processo | O desenho de cada um |
//! | `menu` | o processo | O desenho e as teclas comuns aos menus |
//! | `headless` | os testes | O layout e o desenho de verdade, sem janela |

pub mod headless;
pub mod hud;
pub mod item;
#[cfg(target_os = "linux")]
mod layer;
pub mod macros;
pub mod measure;
pub mod menu;
pub mod pob_card;
mod popup;
pub mod process;
pub mod price;
pub mod quick;
pub mod stage;
pub mod wire;
// Os widgets de alarme e de nota.
pub mod widget;
pub mod widget_alarm;
pub mod widget_build;
pub mod widget_note;
mod widget_window;
mod windowed;

use serde::{Deserialize, Serialize};

use gde_core::config::{GameNames, Hud, Motion};
use gde_core::hud::{HudCommand, HudSnapshot};
use gde_core::item::card::{ItemCard, ItemCommand};
use gde_core::macros::MacroRow;
use gde_core::overlay::{self, Overlay, Point, Rect, Screen};
use gde_core::regex_tools::saved::QuickItem;
use gde_core::{Dictionary, UiLang};

/// O argumento que faz este executável ser o processo dos overlays. Interno: quem o passa é o app.
pub const ARGUMENT: &str = "--overlays";

/// Este processo é o dos overlays? (O app o abre com [`ARGUMENT`].)
pub fn is_child() -> bool {
    std::env::args().nth(1).as_deref() == Some(ARGUMENT)
}

/// Roda o processo dos overlays e devolve o código de saída.
pub fn child() -> i32 {
    stage::child()
}

/// Por onde o processo dos overlays abre as janelas. Quem escolhe é o app, ao abrir o processo ([`Engine::arg`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Engine {
    /// O `wlr-layer-shell` do Wayland (COSMIC, KDE, sway, Hyprland): o clique só nas partes marcadas, e o teclado só
    /// para quem o pede. Só existe no Linux.
    Layer,
    /// Janela comum, sem borda e sempre por cima: o Windows e, no Linux, o X11 (o XWayland, onde o compositor não tem
    /// o `wlr-layer-shell`, como o GNOME).
    #[default]
    Window,
}

impl Engine {
    /// O argumento que vem depois de [`ARGUMENT`].
    pub const fn arg(self) -> &'static str {
        match self {
            Self::Layer => "layer",
            Self::Window => "janela",
        }
    }

    /// O caminho pedido pelo app. Sem argumento (ou um que não se conhece), o do sistema: o `wlr-layer-shell` no
    /// Linux, como antes, e a janela comum nos outros.
    pub fn from_arg(arg: Option<&str>) -> Self {
        match arg {
            Some("janela") => Self::Window,
            Some("layer") if cfg!(target_os = "linux") => Self::Layer,
            _ if cfg!(target_os = "linux") => Self::Layer,
            _ => Self::Window,
        }
    }

    /// O nome no `debug.log`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Layer => "wlr-layer-shell",
            Self::Window => "janela comum",
        }
    }
}

/// Tudo o que o processo dos overlays precisa para mostrar o HUD.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HudFrame {
    pub snap: HudSnapshot,
    pub lang: UiLang,
    /// O idioma do jogo, para os termos do jogo nos textos.
    #[serde(default)]
    pub names: GameNames,
    pub motion: Motion,
    /// O nome do monitor do jogo. Vazio = o compositor escolhe.
    pub monitor: String,
    pub screen: Screen,
    /// O ajuste de tamanho do jogador (`hud.scale`).
    pub scale: f64,
    /// Onde o HUD mora, com a altura fixa que vai para o arquivo.
    pub place: Rect,
}

impl HudFrame {
    pub fn dict(&self) -> Dictionary {
        Dictionary::new(self.lang).with_game(self.names)
    }

    /// Quantos pixels da tela vale uma unidade do HUD.
    pub fn zoom(&self) -> f64 {
        overlay::Overlay::Hud.zoom(self.screen, self.scale)
    }

    /// O lugar guardado na config, para esta tela.
    pub fn place_for(screen: Screen, hud: &Hud) -> Rect {
        overlay::hud_rect(screen, hud, hud.scale)
    }
}

/// Onde abre um overlay que segue o mouse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Spot {
    /// O nome do monitor do jogo. Vazio = o compositor escolhe.
    pub monitor: String,
    pub screen: Screen,
    /// O ajuste de tamanho do jogador (`hud.scale`).
    pub scale: f64,
    /// Onde o mouse estava quando o jogador pediu.
    pub cursor: Point,
}

/// O que é comum aos overlays que abrem junto ao mouse.
pub trait PopupFrame {
    /// Qual deles é.
    fn kind(&self) -> Overlay;

    /// Pede o teclado enquanto está à vista. Só os **menus**, que o jogador abriu para escolher com uma
    /// tecla: com o foco no jogo, a tecla iria para o jogo.
    fn keyboard(&self) -> bool {
        false
    }

    /// Muda a cada abertura. O mesmo número é o mesmo overlay, com o conteúdo atualizado.
    fn serial(&self) -> u64;
    fn spot(&self) -> &Spot;

    /// A linha destacada ao abrir, nos menus.
    fn first_row(&self) -> usize {
        0
    }

    /// Quantos pixels da tela vale uma unidade deste overlay.
    fn zoom(&self) -> f64 {
        let spot = self.spot();
        self.kind().zoom(spot.screen, spot.scale)
    }
}

/// O popup de item ou de waystone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemFrame {
    pub serial: u64,
    pub card: ItemCard,
    pub lang: UiLang,
    /// O idioma do jogo, para os termos do jogo nos textos (o resumo do waystone).
    #[serde(default)]
    pub names: GameNames,
    pub motion: Motion,
    pub spot: Spot,
    /// O jogo está num modo em que o clique não chega aqui.
    pub clicks_blocked: bool,
    /// Os botões "Na sua build" (comparar no PoB2, buscar upgrade): só em equipamento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub build: Option<BuildTiles>,
}

/// Os botões "Na sua build" do popup (desenho A da C3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildTiles {
    /// A tecla do comparador (`pobCompare`), já escrita; vazia sem tecla.
    pub key: String,
}

impl ItemFrame {
    pub fn dict(&self) -> Dictionary {
        Dictionary::new(self.lang).with_game(self.names)
    }
}

impl PopupFrame for ItemFrame {
    fn kind(&self) -> Overlay {
        Overlay::Item
    }

    fn serial(&self) -> u64 {
        self.serial
    }

    fn spot(&self) -> &Spot {
        &self.spot
    }
}

/// O menu de macros de chat.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroFrame {
    pub serial: u64,
    pub rows: Vec<MacroRow>,
    /// A tecla que abre o menu, para o cabeçalho. Vazia = nenhuma.
    pub key: String,
    pub lang: UiLang,
    pub motion: Motion,
    pub spot: Spot,
}

/// O menu rápido de regex.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RegexFrame {
    pub serial: u64,
    pub items: Vec<QuickItem>,
    /// Em qual linha abrir (a última escolhida).
    pub first: usize,
    /// A tecla que abre o menu, para o cabeçalho. Vazia = nenhuma.
    pub key: String,
    pub lang: UiLang,
    pub motion: Motion,
    pub spot: Spot,
}

/// O menu à vista. **Um de cada vez, e os dois na mesma janela**: os dois querem o teclado, e trocar um pelo
/// outro destruindo uma superfície e criando outra faz a placa de vídeo esperar (ver [`popup`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum MenuFrame {
    Macros(MacroFrame),
    Regex(RegexFrame),
}

impl PopupFrame for MenuFrame {
    fn kind(&self) -> Overlay {
        match self {
            Self::Macros(_) => Overlay::MacroMenu,
            Self::Regex(_) => Overlay::RegexMenu,
        }
    }

    fn keyboard(&self) -> bool {
        true
    }

    fn serial(&self) -> u64 {
        match self {
            Self::Macros(frame) => frame.serial,
            Self::Regex(frame) => frame.serial,
        }
    }

    fn spot(&self) -> &Spot {
        match self {
            Self::Macros(frame) => &frame.spot,
            Self::Regex(frame) => &frame.spot,
        }
    }

    fn first_row(&self) -> usize {
        match self {
            Self::Macros(_) => 0,
            Self::Regex(frame) => frame.first,
        }
    }
}

/// O que os overlays contam à janela principal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Event {
    /// O jogador clicou num botão do HUD.
    Command(HudCommand),
    /// O jogador arrastou o HUD. O retângulo é o de altura fixa, pronto para a config.
    Moved(Rect),
    /// O jogador clicou num pedaço do popup de item.
    Item(ItemCommand),
    /// O popup de item está neste lugar da tela: com o mouse aí, ele não some.
    ItemPlaced(Rect),
    /// O jogador escolheu esta macro (a partir do zero).
    Macro(usize),
    /// O jogador escolheu esta busca, nesta variação.
    Regex { id: String, variant: usize },
    /// O jogador fechou um menu sem escolher.
    MenuClose,
    /// O jogador clicou na janela de preço.
    Price(price::PriceCommand),
    /// A janela de preço está neste lugar da tela: com o mouse aí, ela não some.
    PricePlaced(Rect),
    /// Um overlay sumiu sem ninguém pedir: o compositor o fechou (o monitor foi desligado, por exemplo) ou
    /// o processo deles caiu.
    Lost,
    /// O jogador apertou um botão de um widget (alarme ou nota).
    Widget(gde_core::tools::WidgetCommand),
    /// O jogador arrastou um widget: o canto de cima à esquerda, para o `widgets.json`.
    WidgetMoved(gde_core::tools::WidgetKind, Point),
}

/// Quem mostra os overlays. A janela principal só conhece isto.
pub trait Overlays: Send {
    /// Mostra o HUD, ou atualiza o que já está à vista. `None` esconde.
    ///
    /// Nunca espera. Devolve `false` quando não deu para entregar (o processo caiu vezes demais e está de
    /// castigo): o app tenta de novo no próximo pulso.
    fn hud(&mut self, frame: Option<HudFrame>) -> bool;

    /// O popup de item, com as mesmas regras do HUD.
    fn item(&mut self, frame: Option<ItemFrame>) -> bool;

    /// O menu, com as mesmas regras do HUD.
    fn menu(&mut self, frame: Option<MenuFrame>) -> bool;

    /// Uma tecla para o menu à vista, que chegou ao app como atalho (no Windows o menu não pega o teclado). Nunca abre
    /// o processo: sem ele, não há menu para receber a tecla. Quem não desenha menus não faz nada.
    fn menu_key(&mut self, key: menu::Key) -> bool {
        let _ = key;
        false
    }

    /// A janela de preço, com as mesmas regras do HUD. Quem não desenha a janela de preço (os sistemas de
    /// mentira dos testes antigos) diz que entregou.
    fn price(&mut self, frame: Option<price::PriceFrame>) -> bool {
        let _ = frame;
        true
    }

    /// Os widgets de alarme e de nota, com as mesmas regras do HUD. Quem não tem como mostrá-los não faz nada.
    fn widgets(&mut self, frame: Option<widget::WidgetsFrame>) -> bool {
        let _ = frame;
        true
    }

    /// Confere se quem está com o teclado do jogador continua respondendo, e o encerra se não. O app chama a
    /// cada pulso.
    fn watch(&mut self);

    /// O jogo fechou e não há nada à vista: devolve a memória e a placa de vídeo. Nunca espera, e o próximo
    /// retrato abre tudo de novo.
    fn rest(&mut self);

    /// O app está saindo: fecha tudo, esperando no máximo um instante. Depois disto nada mais aparece.
    fn close(&mut self);
}
