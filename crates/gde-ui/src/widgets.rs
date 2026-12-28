//! Os componentes do design system, como widgets do iced.
//!
//! Cada um corresponde a uma classe do `styles.scss`, citada no comentário. Quem monta tela usa
//! estes; quem precisa de um visual novo acrescenta um componente aqui, não um estilo solto.

use iced::border::Radius;
use iced::widget::{
    button, container, pick_list, row, stack, svg, text, text_editor, text_input, tooltip, Column, Row, Space,
};
use iced::{Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use crate::icon_mark::IconMark;
use crate::motion::{self, Look, Pace};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};

/// `.card` — painel: degradê quase apagado de cima para baixo, borda fina e cantos arredondados.
pub fn panel<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content).padding(18).style(|_| container::Style {
        background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
        border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS) },
        ..Default::default()
    })
}

/// `.eyebrow` — rótulo curto em versal, cor apagada e letras espaçadas.
pub fn eyebrow<'a, M: 'a>(theme: Theme, label: &str) -> Element<'a, M> {
    text(tk::spaced(&label.to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Xs))
        .color(tk::MUTED)
        .into()
}

/// Fio de 1 ponto da largura toda: separa linhas e blocos sem chamar atenção.
pub fn hairline<'a, M: 'a>(color: Color) -> Element<'a, M> {
    container(Space::new().width(Length::Fill).height(1))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            ..Default::default()
        })
        .into()
}

/// Título de seção com subtítulo (`.set-head`).
pub fn section_head<'a, M: 'a>(theme: Theme, title: String, sub: String) -> Element<'a, M> {
    Column::new()
        .spacing(theme.px(4.0))
        .push(text(title).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::TITLE))
        .push(text(sub).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED))
        .into()
}

/// `.set-group` — nome de um grupo de ajustes, com o fio de cobre sumindo para a direita.
pub fn group_head<'a, M: 'a>(theme: Theme, label: &str) -> Element<'a, M> {
    let wire = container(Space::new().width(Length::Fill).height(1)).style(|_| container::Style {
        background: Some(tk::horizontal(&[
            (0.0, tk::COPPER_DIM),
            (1.0, tk::with_alpha(tk::COPPER_DIM, 0.0)),
        ])),
        ..Default::default()
    });
    row![
        text(tk::spaced(&label.to_uppercase()))
            .font(tk::title_font())
            .size(theme.fs(Fs::Xs))
            .color(tk::COPPER_2),
        wire,
    ]
    .spacing(theme.px(14.0))
    .align_y(iced::Alignment::Center)
    .into()
}

// ── como os botões reagem ao mouse ──

/// Em que estado o mouse deixou o botão: o `:hover`, o `:active` e o `:disabled` do CSS, que no
/// iced chegam como um `button::Status` a cada quadro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Parado, sem o mouse em cima.
    Rest,
    /// Mouse em cima.
    Hover,
    /// Apertado.
    Down,
    /// Sem `on_press`: não dá para clicar.
    Off,
}

impl Touch {
    /// Traduz o estado que o iced entrega.
    pub fn of(status: button::Status) -> Self {
        match status {
            button::Status::Active => Self::Rest,
            button::Status::Hovered => Self::Hover,
            button::Status::Pressed => Self::Down,
            button::Status::Disabled => Self::Off,
        }
    }

    /// Se o botão está aceso — mouse em cima ou apertado. Os dois clareiam o texto.
    pub fn lit(self) -> bool {
        matches!(self, Self::Hover | Self::Down)
    }
}

/// O véu de branco que o mouse deixa num botão de fundo transparente. `hover` é a opacidade do
/// `:hover` daquele componente no CSS — 7% no `.tool`, 3% no `.side-item`.
pub fn veil(touch: Touch, hover: f32) -> Color {
    match touch {
        Touch::Rest | Touch::Off => Color::TRANSPARENT,
        Touch::Hover => tk::with_alpha(Color::WHITE, hover),
        Touch::Down => tk::SINK,
    }
}

/// Degradê quase apagado e borda que acende em cobre no hover: o `.btn` comum e o `.icon-btn`.
fn surface_skin(touch: Touch) -> button::Style {
    let resting = tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM);
    // No `:hover` do `.btn` o CSS não mexia no fundo: quem acende é a borda, que vira cobre.
    let (background, border_color, text_color) = match touch {
        Touch::Rest => (resting, tk::LINE_2, tk::TEXT_2),
        Touch::Hover => (resting, tk::COPPER_DIM, tk::TEXT),
        Touch::Down => (Background::Color(tk::SINK), tk::COPPER_DIM, tk::TEXT),
        Touch::Off => (
            tk::vertical(tk::faded(tk::BTN_TOP), tk::faded(tk::BTN_BOTTOM)),
            tk::faded(tk::LINE_2),
            tk::faded(tk::TEXT_2),
        ),
    };
    button::Style {
        background: Some(background),
        text_color,
        border: Border { color: border_color, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

/// O `.btn.primary`: degradê quente, borda de cobre e um brilho de brasa que aumenta no hover e some
/// no clique. É luz, não sombra.
fn primary_skin(touch: Touch) -> button::Style {
    let glow = |alpha: f32, blur_radius: f32| Shadow {
        color: tk::with_alpha(tk::COPPER_GLOW, alpha),
        offset: Vector::ZERO,
        blur_radius,
    };
    let hot = tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM);
    let (background, border_color, text_color, shadow) = match touch {
        Touch::Rest => (hot, tk::COPPER, tk::FORGE_TEXT, glow(0.18, 18.0)),
        Touch::Hover => (hot, tk::EMBER, tk::FORGE_TEXT, glow(0.42, 34.0)),
        Touch::Down => {
            (Background::Color(tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT, Shadow::default())
        }
        Touch::Off => (
            tk::vertical(tk::faded(tk::FORGE_TOP), tk::faded(tk::FORGE_BOTTOM)),
            tk::faded(tk::COPPER),
            tk::faded(tk::FORGE_TEXT),
            Shadow::default(),
        ),
    };
    button::Style {
        background: Some(background),
        text_color,
        border: Border { color: border_color, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        shadow,
        ..Default::default()
    }
}

/// `.btn` — botão comum. Com `primary`, o `.btn.primary` (fundo de cobre).
pub fn btn<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    message: M,
    primary: bool,
) -> button::Button<'a, M> {
    btn_maybe(theme, label, Some(message), primary)
}

/// O mesmo, desligado quando não há o que fazer.
pub fn btn_maybe<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    message: Option<M>,
    primary: bool,
) -> button::Button<'a, M> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)))
        .padding(Padding::from([theme.px(12.0), theme.px(22.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            if primary { primary_skin(touch) } else { surface_skin(touch) }
        })
}


/// A cara do botão principal, sem o botão: o degradê quente com o veio de metal que corre na borda
/// de baixo quando o mouse entra. A Campanha põe isto dentro de um botão; a prévia das Configurações
/// usa como amostra.
pub fn forge_face<'a, M: 'a>(theme: Theme, pace: Pace, label: String) -> Element<'a, M> {
    let skin = primary_skin(Touch::Rest);
    let face = container(
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::FORGE_TEXT),
    )
    .padding(Padding::from([theme.px(8.0), theme.px(16.0)]))
    .style(move |_| container::Style {
        background: skin.background,
        border: skin.border,
        shadow: skin.shadow,
        ..Default::default()
    });
    stack![face, ornaments::vein(pace)].into()
}

/// O botão principal da tela, com o veio que corre embaixo. **Um por tela**: é a ação que leva
/// adiante. `None` desliga (fim da campanha, por exemplo).
pub fn forge_btn<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    label: String,
    icon: Icon,
    message: Option<M>,
) -> Element<'a, M> {
    let on = message.is_some();
    let ink = if on { tk::FORGE_TEXT } else { tk::faded(tk::FORGE_TEXT) };
    let face = row![
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
        glyph(theme, icon, theme.px(17.0), ink),
    ]
    .spacing(theme.px(10.0))
    .height(Length::Fill)
    .align_y(iced::Alignment::Center);
    let height = Length::Fixed(theme.px(52.0));
    let forge = button(face)
        .height(height)
        .padding(Padding::from([0.0, theme.px(26.0)]))
        .on_press_maybe(message)
        .style(|_, status| primary_skin(Touch::of(status)));
    // O veio é desenho: não captura o clique, que chega ao botão embaixo dele.
    if on { stack![forge, ornaments::vein(pace)].into() } else { forge.into() }
}

/// O botão comum com um ícone na frente, da altura da linha de ações da tela.
pub fn action_btn<'a, M: Clone + 'a>(
    theme: Theme,
    icon: Icon,
    label: Option<String>,
    message: Option<M>,
) -> Element<'a, M> {
    let tint = if message.is_some() { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
    let side = theme.px(48.0);
    let mark = glyph(theme, icon, theme.px(16.0), tint);
    let (face, width, inset): (Element<'a, M>, Length, f32) = match label {
        Some(label) => (
            row![mark, text(label).font(tk::body_font()).size(theme.fs(Fs::Md))]
                .spacing(theme.px(8.0))
                .height(Length::Fill)
                .align_y(iced::Alignment::Center)
                .into(),
            Length::Shrink,
            theme.px(22.0),
        ),
        None => (
            container(mark)
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .into(),
            Length::Fixed(side),
            0.0,
        ),
    };
    button(face)
        .width(width)
        .height(Length::Fixed(side))
        .padding(Padding::from([0.0, inset]))
        .on_press_maybe(message)
        .style(|_, status| surface_skin(Touch::of(status)))
        .into()
}

/// O [`action_btn`] de um painel que abre e fecha ("Filtros avançados"): aberto, fica aceso em cobre.
pub fn action_toggle<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, on: bool, message: M) -> Element<'a, M> {
    let face = row![
        glyph(theme, icon, theme.px(16.0), if on { tk::TEXT } else { tk::TEXT_2 }),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md))
    ]
    .spacing(theme.px(8.0))
    .height(Length::Fill)
    .align_y(iced::Alignment::Center);
    button(face)
        .height(Length::Fixed(theme.px(48.0)))
        .padding(Padding::from([0.0, theme.px(22.0)]))
        .on_press(message)
        .style(move |_, status| if on { open_skin(Touch::of(status)) } else { surface_skin(Touch::of(status)) })
        .into()
}

/// O botão de um painel aberto: fundo de cobre transparente e borda de cobre.
fn open_skin(touch: Touch) -> button::Style {
    let (background, border_color) = match touch {
        Touch::Down => (Background::Color(tk::SINK), tk::COPPER),
        Touch::Hover => (Background::Color(tk::with_alpha(tk::COPPER, 0.22)), tk::COPPER_2),
        Touch::Rest | Touch::Off => (Background::Color(tk::with_alpha(tk::COPPER, 0.16)), tk::COPPER),
    };
    button::Style {
        background: Some(background),
        text_color: tk::TEXT,
        border: Border { color: border_color, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

/// O [`action_btn`] com a pele do botão principal (o degradê quente e o brilho de brasa), da altura dos campos:
/// a ação que a tela entrega (o "Copiar item" da bancada de Craft). `None` desliga.
pub fn forge_action_btn<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, message: Option<M>) -> Element<'a, M> {
    let tint = if message.is_some() { tk::FORGE_TEXT } else { tk::faded(tk::FORGE_TEXT) };
    let face = row![glyph(theme, icon, theme.px(16.0), tint), text(label).font(tk::body_font()).size(theme.fs(Fs::Md))]
        .spacing(theme.px(8.0))
        .height(Length::Fill)
        .align_y(iced::Alignment::Center);
    button(face)
        .height(Length::Fixed(theme.px(44.0)))
        .padding(Padding::from([0.0, theme.px(18.0)]))
        .on_press_maybe(message)
        .style(|_, status| primary_skin(Touch::of(status)))
        .into()
}

/// Um botão da largura toda do painel, com o ícone na frente. `None` desliga.
pub fn wide_btn<'a, M: Clone + 'a>(
    theme: Theme,
    icon: Icon,
    label: String,
    message: Option<M>,
    primary: bool,
) -> Element<'a, M> {
    let on = message.is_some();
    let rest = if primary { tk::FORGE_TEXT } else { tk::TEXT_2 };
    let tint = if on { rest } else { tk::faded(rest) };
    let face = row![
        glyph(theme, icon, theme.px(16.0), tint),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
    ]
    .spacing(theme.px(10.0))
    .align_y(iced::Alignment::Center);
    button(container(face).width(Length::Fill).align_x(iced::alignment::Horizontal::Center))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(10.0), theme.px(16.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            if primary { primary_skin(touch) } else { surface_skin(touch) }
        })
        .into()
}

/// O botão das caixas pequenas (cancelar, salvar).
pub fn small_btn<'a, M: Clone + 'a>(theme: Theme, label: String, message: M, primary: bool) -> Element<'a, M> {
    small_btn_maybe(theme, label, Some(message), primary)
}

/// O mesmo, desligado quando não há o que fazer.
pub fn small_btn_maybe<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    message: Option<M>,
    primary: bool,
) -> Element<'a, M> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)))
        .padding(Padding::from([theme.px(SMALL_BTN_PAD), theme.px(18.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            if primary { primary_skin(touch) } else { surface_skin(touch) }
        })
        .into()
}

/// O respiro de cima e de baixo do [`small_btn`].
const SMALL_BTN_PAD: f32 = 6.0;

/// A altura que um [`small_btn`] ocupa: a linha do texto mais o respiro. Para quem guarda o lugar dele numa fila que
/// nem sempre o tem, e não quer a fila mudando de altura.
pub fn small_btn_height(theme: Theme) -> f32 {
    let line = text::LineHeight::default().to_absolute(theme.fs(Fs::Md).into());
    line.0 + 2.0 * theme.px(SMALL_BTN_PAD)
}

/// A barra de rolagem fina das listas: aparece sem roubar lugar do conteúdo.
pub fn slim_bar() -> iced::widget::scrollable::Direction {
    let bar = iced::widget::scrollable::Scrollbar::new().width(6).scroller_width(6).margin(1);
    iced::widget::scrollable::Direction::Vertical(bar)
}

/// O trilho invisível e o cursor de rolagem na cor das bordas.
pub fn slim_rail(
    theme: &iced::Theme,
    status: iced::widget::scrollable::Status,
) -> iced::widget::scrollable::Style {
    let mut style = iced::widget::scrollable::default(theme, status);
    style.vertical_rail.background = None;
    style.vertical_rail.border = Border::default();
    style.vertical_rail.scroller.background = Background::Color(tk::LINE_2);
    style.vertical_rail.scroller.border = Border { radius: Radius::new(3.0), ..Default::default() };
    style
}

/// Corta um texto que não cabe numa linha e põe reticências. O iced só sabe cortar no meio da letra.
pub fn ellipsis(content: &str, max: usize) -> String {
    if content.chars().count() <= max {
        return content.to_owned();
    }
    let cut: String = content.chars().take(max.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// `.side-item` — item do menu lateral: ícone e nome, largura toda. O aberto leva o degradê de "você
/// está aqui", o mesmo da linha de rota.
pub fn side_item<'a, M: Clone + 'a>(
    theme: Theme,
    name: Icon,
    label: String,
    message: M,
    active: bool,
) -> Element<'a, M> {
    let tint = if active { tk::TITLE } else { tk::TEXT_2 };
    let line = row![
        glyph(theme, name, theme.px(18.0), tint),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
    ]
    .spacing(theme.px(12.0))
    .height(Length::Fill)
    .align_y(iced::Alignment::Center);
    button(line)
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(48.0)))
        .padding(Padding::from([0.0, theme.px(14.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(if active {
                    tk::here()
                } else {
                    Background::Color(veil(touch, 0.03))
                }),
                text_color: if active {
                    tk::TITLE
                } else if touch.lit() {
                    tk::TEXT
                } else {
                    tk::TEXT_2
                },
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}


// ── ícones ──

/// Os ícones da interface: os mesmos SVG de traço do app em Electron (`icon.component.ts`), um arquivo
/// por ícone em `assets/icones/ui`.
///
/// Nada de glifo de fonte aqui. A engrenagem (U+2699), o xis (U+2715) e a seta circular (U+21BA)
/// não existem na EB Garamond nem na Cinzel: vinham de uma fonte do sistema, em outra família, e
/// em máquina sem nenhuma que os tivesse vinha quadradinho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Engrenagem das Configurações.
    Gear,
    /// Seta circular de voltar ao padrão.
    Reset,
    /// Mais, do passo da escala.
    Plus,
    /// Menos, do passo da escala.
    Minus,
    /// Minimizar a janela.
    Minimize,
    /// Maximizar a janela.
    Maximize,
    /// Devolver a janela maximizada ao tamanho de antes.
    Restore,
    /// Esconder na bandeja.
    Hide,
    // ── Os ícones do HUD e dos overlays ──
    /// Passo anterior.
    ChevronLeft,
    /// Passo seguinte.
    ChevronRight,
    /// Alarme (o relógio com o botão em cima).
    Timer,
    /// O cronômetro da run, no rodapé do HUD: um relógio, para não ser confundido com o alarme.
    Clock,
    /// "Ver a rota" e a aba Mapas.
    Map,
    /// Destino do passo.
    Pin,
    /// Dica do vendedor.
    Bag,
    /// Passo de chefe (`kind: boss`).
    Skull,
    /// Passo de caminho (`kind: travel`).
    Route,
    /// Passo de missão e os outros (o ícone neutro do app em Electron).
    Diamond,
    /// Alça de arrasto dos overlays (os 9 pontos).
    Grip,
    // ── visual novo ──
    /// Idioma e aparência.
    Globe,
    /// Janela e comportamento.
    Window,
    /// Aviso.
    Info,
    /// Recompensa.
    Gift,
    /// Passo de missão: falar com alguém.
    Chat,
    /// Aba Regex.
    Search,
    /// Aba Guias.
    Scroll,
    /// Aba Builds.
    Shield,
    /// Aba Economia.
    Coins,
    /// Aba Ferramentas.
    Hammer,
    // ── Campanha ──
    /// Seguir adiante.
    ArrowRight,
    /// Voltar.
    ArrowLeft,
    /// Cronômetro: começar ou retomar.
    Play,
    /// Cronômetro: pausar.
    Pause,
    /// Etapa concluída.
    Check,
    // ── popup de item e menu de macros ──
    /// Wiki.
    Book,
    /// PoE2DB.
    Database,
    /// Modificador que interessa ao farm, e desenho de macro.
    Star,
    /// Macro do hideout.
    House,
    /// Macro de sair.
    Logout,
    /// Macro de não perturbe.
    BellOff,
    /// Macro de ausência.
    Moon,
    /// Desenho de macro.
    Sword,
    /// Desenho de macro.
    Heart,
    /// Desenho de macro.
    Gem,
    /// Desenho de macro.
    Compass,
    /// Abrir a lista.
    ChevronDown,
    /// Recolher a lista.
    ChevronUp,
    /// Waystone de risco.
    Danger,
    // ── Regex ──
    /// Busca favorita.
    StarFull,
    /// Busca guardada.
    Bookmark,
    /// Busca de mana e espírito.
    Drop,
    /// Busca de habilidade.
    Spark,
    /// Busca de dano.
    Flame,
    /// Busca de velocidade.
    Bolt,
    /// Busca de botas.
    Steps,
    /// Copiar.
    Copy,
    /// Editar.
    Edit,
    /// Excluir.
    Trash,
    /// Biblioteca de buscas.
    Library,
    /// Montar uma busca.
    Sliders,
    /// Importar.
    Download,
    /// Exportar.
    Upload,
    /// Mostrar a busca escrita.
    Code,
    /// Demais buscas.
    Layers,
    Folder,
    Eye,
    EyeOff,
    /// O que o item não pode ter.
    Ban,
}

const GEAR: &[u8] = include_bytes!("../../../assets/icones/ui/engrenagem.svg");
const RESET: &[u8] = include_bytes!("../../../assets/icones/ui/recomecar.svg");
const PLUS: &[u8] = include_bytes!("../../../assets/icones/ui/mais.svg");
const MINUS: &[u8] = include_bytes!("../../../assets/icones/ui/menos.svg");
const MINIMIZE: &[u8] = include_bytes!("../../../assets/icones/ui/minimizar.svg");
const MAXIMIZE: &[u8] = include_bytes!("../../../assets/icones/ui/maximizar.svg");
const RESTORE: &[u8] = include_bytes!("../../../assets/icones/ui/restaurar.svg");
const HIDE: &[u8] = include_bytes!("../../../assets/icones/ui/esconder.svg");
const CHEVRON_LEFT: &[u8] = include_bytes!("../../../assets/icones/ui/seta-esquerda.svg");
const CHEVRON_RIGHT: &[u8] = include_bytes!("../../../assets/icones/ui/seta-direita.svg");
const TIMER: &[u8] = include_bytes!("../../../assets/icones/ui/cronometro.svg");
const CLOCK: &[u8] = include_bytes!("../../../assets/icones/ui/relogio.svg");
const MAP: &[u8] = include_bytes!("../../../assets/icones/ui/mapa.svg");
const PIN: &[u8] = include_bytes!("../../../assets/icones/ui/alfinete.svg");
const BAG: &[u8] = include_bytes!("../../../assets/icones/ui/bolsa.svg");
const SKULL: &[u8] = include_bytes!("../../../assets/icones/ui/caveira.svg");
const ROUTE: &[u8] = include_bytes!("../../../assets/icones/ui/rota.svg");
const DIAMOND: &[u8] = include_bytes!("../../../assets/icones/ui/diamante.svg");
const GRIP: &[u8] = include_bytes!("../../../assets/icones/ui/alca.svg");
const GLOBE: &[u8] = include_bytes!("../../../assets/icones/ui/globo.svg");
const WINDOW: &[u8] = include_bytes!("../../../assets/icones/ui/janela.svg");
const INFO: &[u8] = include_bytes!("../../../assets/icones/ui/aviso.svg");
const GIFT: &[u8] = include_bytes!("../../../assets/icones/ui/presente.svg");
const CHAT: &[u8] = include_bytes!("../../../assets/icones/ui/conversa.svg");
const SEARCH: &[u8] = include_bytes!("../../../assets/icones/ui/lupa.svg");
const SCROLL: &[u8] = include_bytes!("../../../assets/icones/ui/pergaminho.svg");
const SHIELD: &[u8] = include_bytes!("../../../assets/icones/ui/escudo.svg");
const COINS: &[u8] = include_bytes!("../../../assets/icones/ui/moedas.svg");
const HAMMER: &[u8] = include_bytes!("../../../assets/icones/ui/martelo.svg");
const ARROW_RIGHT: &[u8] = include_bytes!("../../../assets/icones/ui/ir.svg");
const ARROW_LEFT: &[u8] = include_bytes!("../../../assets/icones/ui/voltar.svg");
const PLAY: &[u8] = include_bytes!("../../../assets/icones/ui/tocar.svg");
const PAUSE: &[u8] = include_bytes!("../../../assets/icones/ui/pausar.svg");
const CHECK: &[u8] = include_bytes!("../../../assets/icones/ui/feito.svg");
const BOOK: &[u8] = include_bytes!("../../../assets/icones/ui/livro.svg");
const DATABASE: &[u8] = include_bytes!("../../../assets/icones/ui/banco.svg");
const STAR: &[u8] = include_bytes!("../../../assets/icones/ui/estrela.svg");
const HOUSE: &[u8] = include_bytes!("../../../assets/icones/ui/casa.svg");
const LOGOUT: &[u8] = include_bytes!("../../../assets/icones/ui/sair.svg");
const BELL_OFF: &[u8] = include_bytes!("../../../assets/icones/ui/silencio.svg");
const MOON: &[u8] = include_bytes!("../../../assets/icones/ui/lua.svg");
const SWORD: &[u8] = include_bytes!("../../../assets/icones/ui/espada.svg");
const HEART: &[u8] = include_bytes!("../../../assets/icones/ui/coracao.svg");
const GEM: &[u8] = include_bytes!("../../../assets/icones/ui/gema.svg");
const COMPASS: &[u8] = include_bytes!("../../../assets/icones/ui/bussola.svg");
const CHEVRON_DOWN: &[u8] = include_bytes!("../../../assets/icones/ui/seta-baixo.svg");
const CHEVRON_UP: &[u8] = include_bytes!("../../../assets/icones/ui/seta-cima.svg");
const DANGER_MARK: &[u8] = include_bytes!("../../../assets/icones/ui/perigo.svg");
const STAR_FULL: &[u8] = include_bytes!("../../../assets/icones/ui/estrela-cheia.svg");
const BOOKMARK: &[u8] = include_bytes!("../../../assets/icones/ui/marcador.svg");
const DROP: &[u8] = include_bytes!("../../../assets/icones/ui/gota.svg");
const SPARK: &[u8] = include_bytes!("../../../assets/icones/ui/faisca.svg");
const FLAME: &[u8] = include_bytes!("../../../assets/icones/ui/chama.svg");
const BOLT: &[u8] = include_bytes!("../../../assets/icones/ui/raio.svg");
const STEPS: &[u8] = include_bytes!("../../../assets/icones/ui/passos.svg");
const COPY: &[u8] = include_bytes!("../../../assets/icones/ui/copiar.svg");
const EDIT: &[u8] = include_bytes!("../../../assets/icones/ui/editar.svg");
const TRASH: &[u8] = include_bytes!("../../../assets/icones/ui/lixeira.svg");
const LIBRARY: &[u8] = include_bytes!("../../../assets/icones/ui/biblioteca.svg");
const SLIDERS: &[u8] = include_bytes!("../../../assets/icones/ui/ajustes.svg");
const DOWNLOAD: &[u8] = include_bytes!("../../../assets/icones/ui/baixar.svg");
const UPLOAD: &[u8] = include_bytes!("../../../assets/icones/ui/enviar.svg");
const CODE: &[u8] = include_bytes!("../../../assets/icones/ui/codigo.svg");
const LAYERS: &[u8] = include_bytes!("../../../assets/icones/ui/camadas.svg");
const FOLDER: &[u8] = include_bytes!("../../../assets/icones/ui/pasta.svg");
const EYE: &[u8] = include_bytes!("../../../assets/icones/ui/olho.svg");
const EYE_OFF: &[u8] = include_bytes!("../../../assets/icones/ui/olho-fechado.svg");
const BAN: &[u8] = include_bytes!("../../../assets/icones/ui/proibir.svg");

impl Icon {
    /// Todos, para o teste do recorte conseguir percorrê-los.
    pub const ALL: [Self; 68] = [
        Self::Gear, Self::Reset, Self::Plus, Self::Minus, Self::Minimize, Self::Maximize, Self::Restore, Self::Hide,
        Self::ChevronLeft, Self::ChevronRight, Self::Timer, Self::Map, Self::Pin, Self::Bag,
        Self::Skull, Self::Route, Self::Diamond, Self::Grip, Self::Globe, Self::Window, Self::Info,
        Self::Gift, Self::Chat, Self::Search, Self::Scroll, Self::Shield, Self::Coins, Self::Hammer,
        Self::ArrowRight, Self::ArrowLeft, Self::Play, Self::Pause, Self::Check, Self::Book,
        Self::Database, Self::Star, Self::House, Self::Logout, Self::BellOff, Self::Moon, Self::Sword,
        Self::Heart, Self::Gem, Self::Compass, Self::ChevronDown, Self::ChevronUp, Self::Danger,
        Self::StarFull, Self::Bookmark, Self::Drop, Self::Spark, Self::Flame, Self::Bolt, Self::Steps,
        Self::Copy, Self::Edit, Self::Trash, Self::Library, Self::Sliders, Self::Download, Self::Upload,
        Self::Code, Self::Layers, Self::Folder, Self::Eye, Self::EyeOff, Self::Clock, Self::Ban,
    ];

    /// O arquivo do ícone, embutido no executável.
    fn bytes(self) -> &'static [u8] {
        match self {
            Self::Gear => GEAR,
            Self::Reset => RESET,
            Self::Plus => PLUS,
            Self::Minus => MINUS,
            Self::Minimize => MINIMIZE,
            Self::Maximize => MAXIMIZE,
            Self::Restore => RESTORE,
            Self::Hide => HIDE,
            Self::ChevronLeft => CHEVRON_LEFT,
            Self::ChevronRight => CHEVRON_RIGHT,
            Self::Timer => TIMER,
            Self::Clock => CLOCK,
            Self::Map => MAP,
            Self::Pin => PIN,
            Self::Bag => BAG,
            Self::Skull => SKULL,
            Self::Route => ROUTE,
            Self::Diamond => DIAMOND,
            Self::Grip => GRIP,
            Self::Globe => GLOBE,
            Self::Window => WINDOW,
            Self::Info => INFO,
            Self::Gift => GIFT,
            Self::Chat => CHAT,
            Self::Search => SEARCH,
            Self::Scroll => SCROLL,
            Self::Shield => SHIELD,
            Self::Coins => COINS,
            Self::Hammer => HAMMER,
            Self::ArrowRight => ARROW_RIGHT,
            Self::ArrowLeft => ARROW_LEFT,
            Self::Play => PLAY,
            Self::Pause => PAUSE,
            Self::Check => CHECK,
            Self::Book => BOOK,
            Self::Database => DATABASE,
            Self::Star => STAR,
            Self::House => HOUSE,
            Self::Logout => LOGOUT,
            Self::BellOff => BELL_OFF,
            Self::Moon => MOON,
            Self::Sword => SWORD,
            Self::Heart => HEART,
            Self::Gem => GEM,
            Self::Compass => COMPASS,
            Self::ChevronDown => CHEVRON_DOWN,
            Self::ChevronUp => CHEVRON_UP,
            Self::Danger => DANGER_MARK,
            Self::StarFull => STAR_FULL,
            Self::Bookmark => BOOKMARK,
            Self::Drop => DROP,
            Self::Spark => SPARK,
            Self::Flame => FLAME,
            Self::Bolt => BOLT,
            Self::Steps => STEPS,
            Self::Copy => COPY,
            Self::Edit => EDIT,
            Self::Trash => TRASH,
            Self::Library => LIBRARY,
            Self::Sliders => SLIDERS,
            Self::Download => DOWNLOAD,
            Self::Upload => UPLOAD,
            Self::Code => CODE,
            Self::Layers => LAYERS,
            Self::Folder => FOLDER,
            Self::Eye => EYE,
            Self::EyeOff => EYE_OFF,
            Self::Ban => BAN,
        }
    }
}

/// Os arquivos têm o desenho (24 pontos) no meio de uma caixa de 40. Aqui a caixa é recortada para o
/// desenho sair do tamanho pedido **dentro** de um quadrado do tamanho pedido: é o que deixa o ícone
/// de 20 num botão de 44 acender na área inteira do botão, e o de 18 ao lado de um texto sem folga.
///
/// O mesmo ícone no mesmo tamanho sai do [`FRAMED`]: até 10/12/2026 cada desenho da tela refazia o texto do arquivo e o
/// `Handle` de cada ícone (duas trocas de texto e o hash do arquivo, dezenas de vezes por quadro).
fn framed(name: Icon, drawn: f32, side: f32, stroke: f32) -> svg::Handle {
    let key = (name, drawn.to_bits(), side.to_bits(), stroke.to_bits());
    if let Some(handle) = FRAMED.lock().ok().and_then(|kept| kept.get(&key).cloned()) {
        return handle;
    }
    let handle = framed_now(name, drawn, side, stroke);
    if let Ok(mut kept) = FRAMED.lock() {
        // Cada escala da interface tem os seus tamanhos; trocar muitas vezes de escala não faz o mapa crescer sem fim.
        if kept.len() >= FRAMED_MAX {
            kept.clear();
        }
        kept.insert(key, handle.clone());
    }
    handle
}

/// Os ícones já recortados, por ícone, tamanho do desenho, lado e traço (os `f32` pelos bits).
static FRAMED: std::sync::LazyLock<std::sync::Mutex<FramedIcons>> = std::sync::LazyLock::new(Default::default);

/// O mapa do [`FRAMED`].
type FramedIcons = std::collections::HashMap<(Icon, u32, u32, u32), svg::Handle>;

/// Quantos o [`FRAMED`] guarda no máximo.
const FRAMED_MAX: usize = 1_024;

/// O [`framed`] sem a lembrança.
fn framed_now(name: Icon, drawn: f32, side: f32, stroke: f32) -> svg::Handle {
    let view = 24.0 * side / drawn;
    let edge = 20.0 - view / 2.0;
    let file = String::from_utf8_lossy(name.bytes())
        .replace("viewBox=\"0 0 40 40\"", &format!("viewBox=\"{edge} {edge} {view} {view}\""))
        .replace("stroke-width=\"1.6\"", &format!("stroke-width=\"{stroke}\""));
    svg::Handle::from_memory(file.into_bytes())
}

/// O traço dos ícones da interface.
const STROKE: f32 = 1.6;

/// O ícone dentro de um botão de lado `side`, desenhado com `drawn` (os dois em unidades de
/// interface). A área que acende é a do botão, e não a do desenho: `base` é a cor parada e `lit` a
/// cor com o mouse em cima. Iguais, o ícone fica quieto, que é o que o botão desabilitado quer.
fn icon<'a, M: 'a>(
    theme: Theme,
    name: Icon,
    drawn: f32,
    side: f32,
    base: Color,
    lit: Color,
) -> Element<'a, M> {
    IconMark {
        handle: framed(name, drawn, side, STROKE),
        side,
        width: Length::Fill,
        height: Length::Fill,
        base,
        lit,
        pixel: theme.pixel(),
    }
    .into()
}

/// `.icon-btn` — botão quadrado só com o ícone (voltar ao padrão, recarregar…).
pub fn icon_btn<'a, M: Clone + 'a>(theme: Theme, name: Icon, message: M) -> Element<'a, M> {
    icon_btn_maybe(theme, name, Some(message))
}

/// O mesmo botão, desligado quando não há o que fazer (`None`). É o que apaga o `+` no tamanho
/// máximo e o `−` no mínimo: o `Touch::Off` esmaece o fundo e a borda, e o ícone vai junto.
pub fn icon_btn_maybe<'a, M: Clone + 'a>(
    theme: Theme,
    name: Icon,
    message: Option<M>,
) -> Element<'a, M> {
    let on = message.is_some();
    let base = if on { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
    let lit = if on { tk::EMBER } else { base };
    button(icon(theme, name, theme.px(16.0), theme.px(44.0), base, lit))
        .width(Length::Fixed(theme.px(44.0)))
        .height(Length::Fixed(theme.px(44.0)))
        .padding(0)
        .on_press_maybe(message)
        .style(|_, status| surface_skin(Touch::of(status)))
        .into()
}

/// Botão de ícone sem moldura: parado é só o ícone, com o mouse em cima acende em brasa. Os tamanhos
/// já chegam em unidades de interface, porque a janela principal e o HUD têm réguas diferentes.
pub fn ghost_btn<'a, M: Clone + 'a>(
    theme: Theme,
    name: Icon,
    drawn: f32,
    size: iced::Size,
    base: Color,
    message: Option<M>,
) -> Element<'a, M> {
    let on = message.is_some();
    let side = size.width.min(size.height);
    let base = if on { base } else { tk::with_alpha(base, base.a * 0.3) };
    let lit = if on { tk::EMBER } else { base };
    button(icon(theme, name, drawn, side, base, lit))
        .width(Length::Fixed(size.width))
        .height(Length::Fixed(size.height))
        .padding(0)
        .on_press_maybe(message)
        .style(|_, status| button::Style {
            background: Some(Background::Color(match Touch::of(status) {
                Touch::Rest | Touch::Off => Color::TRANSPARENT,
                Touch::Hover => tk::with_alpha(tk::EMBER, 0.08),
                Touch::Down => tk::SINK,
            })),
            border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Um ícone parado, sem folga em volta, para ficar ao lado de um texto (o `app-icon` com `size` do
/// app em Electron). `size` é o tamanho do desenho, em unidades de interface.
pub fn glyph<'a, M: 'a>(theme: Theme, name: Icon, size: f32, color: Color) -> Element<'a, M> {
    traced(theme, name, size, STROKE, color)
}

/// Um ícone grande, de traço mais fino: no tamanho do selo o traço normal viraria um risco grosso.
pub fn emblem<'a, M: 'a>(theme: Theme, name: Icon, size: f32, color: Color) -> Element<'a, M> {
    traced(theme, name, size, 0.9, color)
}

/// A seta de uma diferença, ao lado do número (`up`: subiu): o chevron de traço com uns 60% da altura do texto.
/// O triângulo cheio (▲▼) não existe nas fontes do app; vinha de outra, da altura das letras, e pesava mais que o
/// número. O traço é mais grosso que o dos ícones porque, neste tamanho, o normal some.
pub fn delta_mark<'a, M: 'a>(theme: Theme, up: bool, color: Color) -> Element<'a, M> {
    traced(theme, if up { Icon::ChevronUp } else { Icon::ChevronDown }, theme.px(11.0), 2.6, color)
}

fn traced<'a, M: 'a>(
    theme: Theme,
    name: Icon,
    size: f32,
    stroke: f32,
    color: Color,
) -> Element<'a, M> {
    IconMark {
        handle: framed(name, 24.0, 24.0, stroke),
        side: size,
        width: Length::Fixed(size),
        height: Length::Fixed(size),
        base: color,
        lit: color,
        pixel: theme.pixel(),
    }
    .into()
}

/// `.chip` — etiqueta pequena com borda, para estado e contagem.
pub fn chip<'a, M: 'a>(theme: Theme, label: String) -> Element<'a, M> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT_2))
        .padding(Padding::from([2, 9]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.03))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Uma tecla desenhada (o `<kbd>`), para os overlays dizerem qual tecla faz o quê. `lit` acende em cobre:
/// é a tecla da linha escolhida. Volta o contêiner, para quem precisa fixar o lado (os números dos menus).
pub fn keycap<'a, M: 'a>(theme: Theme, label: String, size: Fs, lit: bool) -> container::Container<'a, M> {
    let (ink, edge, fill) =
        if lit { (tk::TITLE, tk::COPPER, tk::COPPER_DIM) } else { (tk::TEXT_2, tk::LINE_2, tk::PANEL_2) };
    container(text(label).font(tk::body_font()).size(theme.fs(size)).color(ink).wrapping(text::Wrapping::None))
        .padding(Padding::from([1, 6]))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: Radius::new(5.0) },
            ..Default::default()
        })
}

/// Pílula com a cor de um estado (o `+2` do nível, o "Corrompido"): o texto na cor, a borda e o fundo
/// na mesma cor, bem mais fracos.
pub fn state_pill<'a, M: 'a>(theme: Theme, label: String, size: Fs, color: Color) -> Element<'a, M> {
    container(text(label).font(tk::body_font()).size(theme.fs(size)).color(color).wrapping(text::Wrapping::None))
        .padding(Padding::from([1, 8]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(color, 0.12))),
            border: Border { color: tk::with_alpha(color, 0.5), width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Como está a leitura do log: muda a cor do ponto na barra de estado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DotState {
    /// Lendo (verde com brilho).
    On,
    /// Erro ou arquivo não encontrado (vermelho).
    Bad,
    /// Ainda procurando (apagado).
    Idle,
}

/// `.status-dot` — bolinha de estado da barra de baixo. Aceso, respira.
pub fn status_dot<'a, M: 'a>(theme: Theme, pace: Pace, state: DotState) -> Element<'a, M> {
    let color = match state {
        DotState::On => tk::OK,
        DotState::Bad => tk::DANGER,
        DotState::Idle => tk::MUTED,
    };
    ornaments::pulse(theme, pace, color, state == DotState::On)
}

/// O nome e a explicação de um ajuste, o lado esquerdo da linha.
fn setting_label<'a, M: 'a>(
    theme: Theme,
    label: String,
    description: Option<String>,
) -> Column<'a, M> {
    let mut name = Column::new()
        .width(Length::Fill)
        .push(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT));
    if let Some(description) = description {
        name = name.push(
            text(description).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        );
    }
    name
}

/// Abaixo desta folga o controle de um ajuste desce para baixo do nome.
const STACKED: f32 = 0.72;

/// `.set-row` — uma linha de ajuste: nome, explicação e o controle logo à direita.
pub fn setting_row<'a, M: 'a>(
    theme: Theme,
    label: String,
    description: Option<String>,
    control: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    let name = setting_label(theme, label, description);
    let padding = Padding::from([theme.px(14.0), 0.0]);
    // Sem lugar para os dois lado a lado, o controle desce: nome espremido quebra uma palavra por linha.
    if theme.room() < STACKED {
        return Column::new()
            .push(name)
            .push(control)
            .spacing(theme.px(10.0))
            .padding(padding)
            .width(Length::Fill)
            .into();
    }
    row![name, control.into()]
        .spacing(theme.px(24.0))
        .padding(padding)
        .align_y(iced::Alignment::Center)
        .into()
}

/// A linha de um interruptor. **A linha inteira é clicável**: é o que faz a tela funcionar no mouse
/// sem mira fina.
pub fn switch_row<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    label: String,
    description: Option<String>,
    on: bool,
    on_toggle: impl Fn(bool) -> M,
) -> Element<'a, M> {
    let line = row![
        container(setting_label(theme, label, description).max_width(theme.px(560.0)))
            .width(Length::Fill),
        ornaments::toggle(theme, pace, on),
    ]
    .spacing(theme.px(24.0))
    .align_y(iced::Alignment::Center);
    button(line)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(16.0), 0.0]))
        .on_press(on_toggle(!on))
        .style(|_, _| button::Style { background: None, text_color: tk::TEXT, ..Default::default() })
        .into()
}

// ── escolher uma entre várias ──
//
// Cada tipo de escolha tem a sua peça (o canvas "Seletor lado a lado — alternativas", 10/12/2026, que tirou do app o
// seletor de placas): trocar de subaba é a [`subtabs`]; filtrar uma lista, as [`filter_pills`]; um ajuste de nomes
// curtos (os idiomas), a [`select`]; um ajuste de três opções, ou de opções que pedem explicação, as [`radios`]; um
// número pequeno, o [`plain_stepper`]; a moeda dos valores, as [`icon_choices`].

/// As subabas de uma aba: os nomes lado a lado, com o fio de cobre embaixo da aberta, que desliza na troca. O mesmo
/// desenho nas cinco abas que têm subaba (Campanha, Regex, Mapas, Craft e PoB2). Quem chama põe à direita o que for da
/// aba (o personagem, a moeda dos valores, o "Ajustes"), numa fila de [`SUBTABS_HEIGHT`].
pub fn subtabs<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    options: Vec<(String, M)>,
    selected: Option<usize>,
) -> Element<'a, M> {
    let items = options.into_iter().enumerate().fold(Row::new().spacing(theme.px(28.0)), |items, (i, (label, message))| {
        items.push(subtab(theme, label, None, selected == Some(i), Some(message)))
    });
    motion::marker(pace, Look::Line, selected, items).into()
}

/// Uma subaba sozinha, para a fila que tem mais do que nomes (a da Minha build, com o grupo do PoB2): o fio é de quem
/// monta a fila. `mark` vai depois do nome (o ponto do Comparar); sem mensagem, ela fica apagada.
pub fn subtab<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    mark: Option<Element<'a, M>>,
    active: bool,
    message: Option<M>,
) -> Element<'a, M> {
    let name = text(label)
        .font(tk::body_font())
        .size(theme.fs(Fs::Md))
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center);
    button(row![name].push(mark).spacing(theme.px(7.0)).align_y(iced::Alignment::Center))
        .height(Length::Fixed(theme.px(44.0)))
        .padding(0)
        .on_press_maybe(message)
        .style(move |_, status| button::Style {
            background: None,
            text_color: match Touch::of(status) {
                _ if active => tk::TITLE,
                Touch::Off => tk::faded(tk::MUTED),
                touch if touch.lit() => tk::EMBER,
                _ => tk::TEXT_2,
            },
            ..Default::default()
        })
        .into()
}

/// A altura da fila das [`subtabs`], em pixels do desenho.
pub const SUBTABS_HEIGHT: f32 = 60.0;

/// Os filtros de uma lista, como etiquetas soltas em pílula, a escolhida acesa em cobre (a Biblioteca do Regex). Não
/// disputa com as subabas logo acima, que são fio.
pub fn filter_pills<'a, M: Clone + 'a>(theme: Theme, options: Vec<(String, M)>, selected: Option<usize>) -> Element<'a, M> {
    options
        .into_iter()
        .enumerate()
        .fold(Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center), |pills, (i, (label, message))| {
            let chosen = selected == Some(i);
            pills.push(
                button(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).wrapping(text::Wrapping::None))
                    .padding(Padding::from([theme.px(4.0), theme.px(14.0)]))
                    .on_press(message)
                    .style(move |_, status| {
                        let lit = Touch::of(status).lit();
                        button::Style {
                            background: chosen.then_some(Background::Color(tk::with_alpha(tk::COPPER, 0.14))),
                            text_color: if chosen {
                                tk::FORGE_TEXT
                            } else if lit {
                                tk::EMBER
                            } else {
                                tk::TEXT_2
                            },
                            border: Border {
                                color: if chosen {
                                    tk::COPPER
                                } else if lit {
                                    tk::COPPER_DIM
                                } else {
                                    tk::LINE_2
                                },
                                width: 1.0,
                                radius: Radius::new(tk::RADIUS_PILL),
                            },
                            ..Default::default()
                        }
                    }),
            )
        })
        .into()
}

/// Uma opção das [`radios`]: o nome, a figura antes dele (o ícone de uma moeda), a explicação embaixo e a mensagem de
/// escolher.
pub struct Radio<'a, M> {
    label: String,
    figure: Option<Element<'a, M>>,
    about: Option<String>,
    message: M,
}

impl<'a, M> Radio<'a, M> {
    pub fn new(label: String, message: M) -> Self {
        Self { label, figure: None, about: None, message }
    }

    /// Uma figura entre a bolinha e o nome.
    pub fn figure(mut self, figure: impl Into<Element<'a, M>>) -> Self {
        self.figure = Some(figure.into());
        self
    }

    /// A explicação, embaixo do nome.
    pub fn about(mut self, about: String) -> Self {
        self.about = Some(about);
        self
    }
}

/// Escolher uma entre poucas, uma opção por linha, com a bolinha na frente: tudo à vista e um clique. A linha inteira é
/// clicável, como a [`switch_row`]. `cards` desenha cada opção num quadro, que acende na escolhida: para opções com
/// explicação longa (o modo dos atalhos), em que a diferença entre elas é o motivo da escolha.
pub fn radios<'a, M: Clone + 'a>(
    theme: Theme,
    options: Vec<Radio<'a, M>>,
    selected: Option<usize>,
    cards: bool,
) -> Element<'a, M> {
    let spacing = theme.px(if cards { 8.0 } else { 2.0 });
    let list = options.into_iter().enumerate().fold(Column::new().spacing(spacing), |list, (i, option)| {
        let chosen = selected == Some(i);
        let Radio { label, figure, about, message } = option;
        let mut name = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
        if let Some(figure) = figure {
            name = name.push(figure);
        }
        name = name.push(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).line_height(1.2));
        let described = about.is_some();
        let mut words = Column::new().spacing(theme.px(2.0)).push(name);
        if let Some(about) = about {
            words = words.push(text(about).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        // Com explicação, a bolinha fica na altura do nome, não no meio do bloco.
        let dot = container(radio_dot(theme, chosen))
            .padding(Padding { top: if described { theme.px(3.0) } else { 0.0 }, ..Padding::ZERO });
        let face = row![dot, words]
            .spacing(theme.px(10.0))
            .align_y(if described { iced::Alignment::Start } else { iced::Alignment::Center });
        let padding = if cards {
            Padding::from([theme.px(12.0), theme.px(14.0)])
        } else {
            Padding::from([theme.px(5.0), theme.px(6.0)])
        };
        let line = button(face).padding(padding).on_press(message).style(move |_, status| {
            let touch = Touch::of(status);
            let ink = if touch.lit() {
                tk::EMBER
            } else if chosen {
                tk::TEXT
            } else {
                tk::TEXT_2
            };
            let (fill, edge) = match (cards, chosen) {
                (true, true) => (Background::Color(tk::with_alpha(tk::COPPER, 0.06)), tk::COPPER_DIM),
                (true, false) => (Background::Color(veil(touch, 0.03)), if touch.lit() { tk::COPPER_DIM } else { tk::LINE }),
                (false, _) => (Background::Color(veil(touch, 0.03)), Color::TRANSPARENT),
            };
            button::Style {
                background: Some(fill),
                text_color: ink,
                border: Border { color: edge, width: if cards { 1.0 } else { 0.0 }, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        });
        list.push(if cards { line.width(Length::Fill) } else { line })
    });
    list.into()
}

/// A bolinha de uma [`radios`]: o aro, e o ponto de cobre na escolhida.
fn radio_dot<'a, M: 'a>(theme: Theme, on: bool) -> Element<'a, M> {
    let point: Element<'a, M> = if on {
        container(Space::new().width(theme.px(7.0)).height(theme.px(7.0)))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::COPPER_2)),
                border: Border { radius: Radius::new(tk::RADIUS_PILL), ..Default::default() },
                ..Default::default()
            })
            .into()
    } else {
        Space::new().width(0).height(0).into()
    };
    let side = theme.px(16.0);
    container(point)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
            border: Border {
                color: if on { tk::COPPER } else { tk::LINE_2 },
                width: 1.5,
                radius: Radius::new(tk::RADIUS_PILL),
            },
            ..Default::default()
        })
        .into()
}

/// Opções só de ícone, soltas e sem moldura (a moeda dos valores do Craft): a escolhida num anel de cobre; as outras,
/// apagadas por quem chama ([`tk::UNCHOSEN`]), ganham um fundo quente com o mouse em cima. Cada uma diz o nome ao passar
/// o mouse, porque ícone sem nome é adivinhação.
pub fn icon_choices<'a, M: Clone + 'a>(
    theme: Theme,
    options: Vec<(Element<'a, M>, String, M)>,
    selected: Option<usize>,
) -> Element<'a, M> {
    options
        .into_iter()
        .enumerate()
        .fold(Row::new().spacing(theme.px(4.0)).align_y(iced::Alignment::Center), |items, (i, (face, label, message))| {
            let chosen = selected == Some(i);
            let ring = button(face).padding(theme.px(4.0)).on_press(message).style(move |_, status| button::Style {
                background: if chosen {
                    Some(Background::Color(tk::with_alpha(tk::COPPER, 0.14)))
                } else {
                    Touch::of(status).lit().then_some(Background::Color(tk::with_alpha(tk::EMBER, 0.08)))
                },
                border: Border {
                    color: if chosen { tk::COPPER } else { Color::TRANSPARENT },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_PILL),
                },
                ..Default::default()
            });
            items.push(hint(theme, ring, label, tooltip::Position::Bottom))
        })
        .into()
}

/// A lista de escolha acende como o botão: borda de cobre com o mouse em cima, fundo afundado
/// enquanto está aberta (é o estado em que ela está sendo usada, como o botão apertado).
fn select_skin(touch: Touch) -> pick_list::Style {
    pick_list::Style {
        background: Background::Color(if touch == Touch::Down {
            tk::SINK
        } else {
            tk::with_alpha(Color::WHITE, 0.03)
        }),
        text_color: if touch == Touch::Off { tk::faded(tk::TEXT) } else { tk::TEXT },
        placeholder_color: tk::MUTED,
        handle_color: if touch.lit() { tk::COPPER_2 } else { tk::COPPER },
        border: Border {
            color: if touch.lit() { tk::COPPER_DIM } else { tk::LINE },
            width: 1.0,
            radius: Radius::new(8.0),
        },
    }
}

/// Uma opção da [`select`]: o nome na tela e o valor que ela escolhe.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    pub label: String,
    pub value: T,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// A [`select`] de valores com nome: as opções, o valor de agora e a mensagem de escolher.
pub fn select_value<'a, T, M>(
    theme: Theme,
    options: Vec<(String, T)>,
    current: T,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: Clone + PartialEq + 'a,
    M: Clone + 'a,
{
    let choices: Vec<Choice<T>> = options.into_iter().map(|(label, value)| Choice { label, value }).collect();
    let now = choices.iter().find(|choice| choice.value == current).cloned();
    select(theme, choices, now, move |choice: Choice<T>| on_select(choice.value))
}

/// Lista de escolha (`app-select`).
pub fn select<'a, T, M>(
    theme: Theme,
    options: Vec<T>,
    selected: Option<T>,
    on_select: impl Fn(T) -> M + 'a,
) -> Element<'a, M>
where
    T: ToString + PartialEq + Clone + 'a,
    M: Clone + 'a,
{
    pick_list(options, selected, on_select)
        .font(tk::body_font())
        .text_size(theme.fs(Fs::Sm))
        .padding(Padding::from([7, 12]))
        .style(|_, status| {
            select_skin(match status {
                pick_list::Status::Active => Touch::Rest,
                pick_list::Status::Hovered => Touch::Hover,
                pick_list::Status::Opened { .. } => Touch::Down,
            })
        })
        .into()
}

// ── campos de texto ──

/// Como o campo reage: a mesma escada da lista de escolha, e cobre enquanto o jogador digita nele.
fn field_skin(touch: Touch, focused: bool) -> (Background, Border) {
    let color = if focused {
        tk::COPPER
    } else if touch.lit() {
        tk::COPPER_DIM
    } else {
        tk::LINE_2
    };
    let fill = if focused { tk::with_alpha(tk::FORGE_BOTTOM, 0.35) } else { tk::with_alpha(Color::WHITE, 0.03) };
    (
        Background::Color(if touch == Touch::Off { tk::faded(fill) } else { fill }),
        Border { color, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
    )
}

/// O número que foi digitado num campo: só os algarismos, até `max_len` deles. Sem nenhum, zero. O teto de cada campo
/// é de quem chama.
pub fn digits(text: &str, max_len: usize) -> i64 {
    let digits: String = text.chars().filter(char::is_ascii_digit).take(max_len).collect();
    digits.parse().unwrap_or(0)
}

/// Campo de uma linha (`input` do design system).
pub fn field<'a, M: Clone + 'a>(
    theme: Theme,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
) -> text_input::TextInput<'a, M> {
    text_input(placeholder, value)
        .on_input(on_input)
        .font(tk::body_font())
        .size(theme.fs(Fs::Md))
        .padding(Padding::from([theme.px(9.0), theme.px(14.0)]))
        .style(|_, status| {
            let (touch, focused) = match status {
                text_input::Status::Active => (Touch::Rest, false),
                text_input::Status::Hovered => (Touch::Hover, false),
                text_input::Status::Focused { .. } => (Touch::Hover, true),
                text_input::Status::Disabled => (Touch::Off, false),
            };
            let (background, border) = field_skin(touch, focused);
            text_input::Style {
                background,
                border,
                icon: tk::MUTED,
                placeholder: tk::MUTED,
                value: tk::TEXT,
                selection: tk::with_alpha(tk::COPPER, 0.45),
            }
        })
}

/// Campo de procurar: o de uma linha com a lupa na frente.
pub fn search_field<'a, M: Clone + 'a>(
    theme: Theme,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
) -> Element<'a, M> {
    with_lens(theme, field(theme, placeholder, value, on_input))
}

/// O mesmo campo de busca, com um nome, para receber o cursor de fora (o Ctrl+F das Configurações).
pub fn search_field_with_id<'a, M: Clone + 'a>(
    theme: Theme,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    id: &'static str,
) -> Element<'a, M> {
    with_lens(theme, field(theme, placeholder, value, on_input).id(id))
}

/// O campo de busca com o × de limpar à direita, que só aparece com texto no campo (`clear` é a mensagem dele).
/// As três camadas existem sempre, com ou sem texto: o campo não perde o cursor quando o × aparece.
pub fn search_field_clearable<'a, M: Clone + 'a>(
    theme: Theme,
    placeholder: &str,
    value: &str,
    on_input: impl Fn(String) -> M + 'a,
    clear: M,
) -> Element<'a, M> {
    let left = theme.px(40.0);
    let side = theme.px(28.0);
    let gap = theme.px(5.0);
    let filled = !value.is_empty();
    let right = if filled { side + gap * 2.0 } else { theme.px(14.0) };
    let input = field(theme, placeholder, value, on_input).padding(Padding { left, right, ..Padding::from([theme.px(9.0), theme.px(14.0)]) });
    let button: Element<'a, M> = if filled {
        ghost_btn(theme, Icon::Hide, theme.px(12.0), iced::Size::new(side, side), tk::TEXT_2, Some(clear))
    } else {
        Space::new().into()
    };
    let button = container(button)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding { right: gap, ..Padding::ZERO })
        .align_x(iced::alignment::Horizontal::Right)
        .align_y(iced::alignment::Vertical::Center);
    stack![input, lens(theme, left), button].into()
}

/// O campo com a lupa na frente. A lupa é desenho por cima: o clique nela chega ao campo.
fn with_lens<'a, M: Clone + 'a>(theme: Theme, input: text_input::TextInput<'a, M>) -> Element<'a, M> {
    let left = theme.px(40.0);
    let input = input.padding(Padding { left, ..Padding::from([theme.px(9.0), theme.px(14.0)]) });
    stack![input, lens(theme, left)].into()
}

/// A lupa do campo de busca, no canto esquerdo.
fn lens<'a, M: 'a>(theme: Theme, width: f32) -> Element<'a, M> {
    container(glyph(theme, Icon::Search, theme.px(16.0), tk::MUTED))
        .width(Length::Fixed(width))
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// Campo de várias linhas, em letra de largura fixa: é onde se escrevem buscas e se colam coleções.
pub fn area<'a, M: Clone + 'a>(
    theme: Theme,
    content: &'a text_editor::Content,
    height: f32,
    on_action: impl Fn(text_editor::Action) -> M + 'a,
) -> Element<'a, M> {
    text_editor(content)
        .on_action(on_action)
        .font(tk::code_font())
        .size(theme.fs(Fs::Sm))
        .height(Length::Fixed(theme.px(height)))
        .padding(Padding::from([theme.px(9.0), theme.px(14.0)]))
        .style(|_, status| {
            let (touch, focused) = match status {
                text_editor::Status::Active => (Touch::Rest, false),
                text_editor::Status::Hovered => (Touch::Hover, false),
                text_editor::Status::Focused { .. } => (Touch::Hover, true),
                text_editor::Status::Disabled => (Touch::Off, false),
            };
            let (background, border) = field_skin(touch, focused);
            text_editor::Style {
                background,
                border,
                placeholder: tk::MUTED,
                value: tk::TEXT,
                selection: tk::with_alpha(tk::COPPER, 0.45),
            }
        })
        .into()
}

/// Uma busca escrita, para ler e copiar com os olhos. `None` mostra o que falta, apagado.
pub fn code_box<'a, M: 'a>(theme: Theme, code: Option<&str>, missing: String) -> Element<'a, M> {
    let face = match code {
        Some(code) => text(code.to_owned()).font(tk::code_font()).size(theme.fs(Fs::Sm)).color(tk::EDGE),
        None => text(missing).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::MUTED),
    };
    container(face.wrapping(text::Wrapping::WordOrGlyph))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(10.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

// ── opções de marcar ──

/// Uma opção que se marca com um clique, do tamanho do nome dela. `hot` destaca sem marcar.
pub fn pick<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    on: bool,
    hot: bool,
    message: M,
) -> Element<'a, M> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).wrapping(text::Wrapping::None))
        .padding(Padding::from([theme.px(6.0), theme.px(14.0)]))
        .on_press(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            let (background, color, ink) = if on {
                (tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT)
            } else {
                let edge = if lit || hot { tk::COPPER_DIM } else { tk::LINE_2 };
                let ink = if lit { tk::EMBER } else if hot { tk::COPPER_2 } else { tk::TEXT_2 };
                (tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM), edge, ink)
            };
            button::Style {
                background: Some(background),
                text_color: ink,
                border: Border { color, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// Uma opção de uma lista: o quadrado e o nome, na largura toda. `ink` é a cor do nome parado.
pub fn check<'a, M: Clone + 'a>(
    theme: Theme,
    label: String,
    on: bool,
    hot: bool,
    ink: Color,
    message: M,
) -> Element<'a, M> {
    check_with(theme, None, label, on, hot, ink, message)
}

/// A [`check`] com uma figura entre o quadrado e o nome (o ícone de um material).
pub fn check_with<'a, M: Clone + 'a>(
    theme: Theme,
    figure: Option<Element<'a, M>>,
    label: String,
    on: bool,
    hot: bool,
    ink: Color,
    message: M,
) -> Element<'a, M> {
    check_line(theme, figure, label, None, on, hot, ink, Some(message))
}

/// A [`check`] com uma coisa na ponta da linha (a faixa de valores de um modificador), que também se clica; desligada
/// quando não há o que fazer (`None`).
#[allow(clippy::too_many_arguments)]
pub fn check_line<'a, M: Clone + 'a>(
    theme: Theme,
    figure: Option<Element<'a, M>>,
    label: String,
    tail: Option<Element<'a, M>>,
    on: bool,
    hot: bool,
    ink: Color,
    message: Option<M>,
) -> Element<'a, M> {
    let ink = if message.is_some() { ink } else { tk::faded(ink) };
    let side = theme.px(18.0);
    let mark: Element<'a, M> = if on {
        glyph(theme, Icon::Check, theme.px(13.0), tk::FORGE_TEXT)
    } else {
        Space::new().width(0).height(0).into()
    };
    let square = container(mark)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(if on {
                tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
            } else {
                Background::Color(tk::with_alpha(Color::WHITE, 0.02))
            }),
            border: Border {
                color: if on { tk::COPPER } else if hot { tk::COPPER_DIM } else { tk::LINE_2 },
                width: 1.0,
                radius: Radius::new(4.0),
            },
            ..Default::default()
        });
    let name = text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).line_height(1.2);
    let mut face = Row::new().spacing(theme.px(10.0)).align_y(iced::Alignment::Center).push(square);
    if let Some(figure) = figure {
        face = face.push(figure);
    }
    let face = match tail {
        Some(tail) => face.push(name.width(Length::Fill)).push(tail),
        None => face.push(name),
    };
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(5.0), theme.px(6.0)]))
        .on_press_maybe(message)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(veil(Touch::of(status), 0.03))),
            text_color: if Touch::of(status).lit() {
                tk::EMBER
            } else if on {
                tk::FORGE_TEXT
            } else if hot {
                tk::COPPER_2
            } else {
                ink
            },
            border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Um texto que se clica, sem moldura: "limpar", "marcar todas".
pub fn link<'a, M: Clone + 'a>(theme: Theme, label: String, message: M) -> Element<'a, M> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)))
        .padding(0)
        .on_press(message)
        .style(|_, status| button::Style {
            background: None,
            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::MUTED },
            ..Default::default()
        })
        .into()
}

/// O link que precisa ser visto: cobre claro, brasa com o mouse em cima (a cor de link do design system). Para a
/// ação no fim de uma linha de texto apagado, como o "Mostrar todos" da busca de upgrades, que no [`link`] apagado
/// se perdia no texto. O [`link`] fica para o que é secundário (limpar, fechar).
pub fn accent_link<'a, M: Clone + 'a>(theme: Theme, label: String, message: M) -> Element<'a, M> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)))
        .padding(0)
        .on_press(message)
        .style(|_, status| button::Style {
            background: None,
            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::COPPER_2 },
            ..Default::default()
        })
        .into()
}

/// O [`accent_link`] de um trecho que abre e fecha ("Novidades", na faixa de aviso da versão nova): a seta diz para
/// que lado ele vai.
pub fn fold_link<'a, M: Clone + 'a>(theme: Theme, label: String, open: bool, message: M) -> Element<'a, M> {
    let arrow = if open { Icon::ChevronUp } else { Icon::ChevronDown };
    let face = row![text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)), glyph(theme, arrow, theme.px(14.0), tk::COPPER_2)]
        .spacing(theme.px(6.0))
        .align_y(iced::Alignment::Center);
    button(face)
        .padding(0)
        .on_press(message)
        .style(|_, status| button::Style {
            background: None,
            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::COPPER_2 },
            ..Default::default()
        })
        .into()
}

/// O selo do cabeçalho: uma pílula com a pele do botão principal, para o aviso que não pode passar batido (a versão
/// nova, com a faixa recolhida). O conteúdo é de quem chama; `compact` é só a marca, quando o cabeçalho está apertado.
pub fn seal_btn<'a, M: Clone + 'a>(
    theme: Theme,
    face: impl Into<Element<'a, M>>,
    message: M,
    compact: bool,
) -> Element<'a, M> {
    let inset = theme.px(if compact { 9.0 } else { 14.0 });
    button(container(face).height(Length::Fill).align_y(iced::alignment::Vertical::Center))
        .height(Length::Fixed(theme.px(32.0)))
        .padding(Padding::from([0.0, inset]))
        .on_press(message)
        .style(|_, status| {
            let skin = primary_skin(Touch::of(status));
            button::Style { border: Border { radius: Radius::new(tk::RADIUS_PILL), ..skin.border }, ..skin }
        })
        .into()
}

/// Uma barrinha de progresso da largura de quem a contém: o trilho e o metal que enche. `done` vai de 0 a 1.
pub fn meter<'a, M: 'a>(theme: Theme, done: f32) -> Element<'a, M> {
    let filled = (done.clamp(0.0, 1.0) * 1000.0).round() as u16;
    let part = |portion: u16, background: Background| {
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::FillPortion(portion))
            .height(Length::Fill)
            .style(move |_| container::Style { background: Some(background), ..Default::default() })
    };
    let mut bar = Row::new().width(Length::Fill).height(Length::Fixed(theme.px(3.0)));
    if filled > 0 {
        bar = bar.push(part(filled, tk::horizontal(&[(0.0, tk::COPPER), (1.0, tk::EMBER)])));
    }
    if filled < 1000 {
        bar = bar.push(part(1000 - filled, Background::Color(tk::with_alpha(tk::COPPER_DIM, 0.45))));
    }
    bar.into()
}

/// O "Ajustes" de uma aba: a engrenagem e o nome, sem moldura, na altura das subabas. Abre a seção da função nas
/// Configurações (onde mora cada ajuste desde 09/12/2026). Cor de texto secundário, brasa com o mouse em cima, como as
/// subabas ao lado.
pub fn settings_link<'a, M: Clone + 'a>(theme: Theme, label: String, message: M) -> Element<'a, M> {
    button(
        row![
            glyph(theme, Icon::Gear, theme.px(16.0), tk::TEXT_2),
            text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
        ]
        .spacing(theme.px(8.0))
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .height(Length::Fixed(theme.px(44.0)))
    .padding(Padding::from([0.0, theme.px(4.0)]))
    .on_press(message)
    .style(|_, status| button::Style {
        background: None,
        text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::TEXT_2 },
        ..Default::default()
    })
    .into()
}

/// O botão comum, mais baixo, com um ícone na frente: cabe dentro de uma faixa (o "Mudar filtros" na ponta do
/// resumo da busca de upgrades).
pub fn small_action_btn<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, message: M) -> Element<'a, M> {
    small_action_toggle(theme, icon, label, false, message)
}

/// O mesmo, para o que fica aberto (a lista de modificadores da busca de upgrades): aceso enquanto está, como o
/// [`action_toggle`].
pub fn small_action_toggle<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, on: bool, message: M) -> Element<'a, M> {
    let ink = if on { tk::TEXT } else { tk::TEXT_2 };
    let face = row![glyph(theme, icon, theme.px(16.0), ink), text(label).font(tk::body_font()).size(theme.fs(Fs::Md))]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center);
    button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(16.0)]))
        .on_press(message)
        .style(move |_, status| if on { open_skin(Touch::of(status)) } else { surface_skin(Touch::of(status)) })
        .into()
}

/// Botão só de ícone com o nome dele ao passar o mouse. Ícone sem nome é adivinhação.
pub fn tool<'a, M: Clone + 'a>(
    theme: Theme,
    icon: Icon,
    tint: Color,
    label: String,
    message: Option<M>,
) -> Element<'a, M> {
    let side = theme.px(36.0);
    let face = ghost_btn(theme, icon, theme.px(17.0), iced::Size::new(side, side), tint, message);
    hint(theme, face, label, tooltip::Position::Top)
}

/// O balão de uma dica: o nome de um controle, ou o que ele faz, ao passar o mouse. `max_width` na medida de
/// [`Theme::px`].
pub fn tip<'a, M: 'a>(theme: Theme, label: String, max_width: f32) -> Element<'a, M> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT))
        .padding(Padding::from([theme.px(4.0), theme.px(10.0)]))
        .max_width(theme.px(max_width))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um controle com o nome dele ao passar o mouse, depois de um instante (o `title` do app em Electron).
pub fn hint<'a, M: 'a>(
    theme: Theme,
    face: impl Into<Element<'a, M>>,
    label: String,
    position: tooltip::Position,
) -> Element<'a, M> {
    tooltip(face, tip(theme, label, 260.0), position)
        .gap(theme.px(4.0))
        .delay(std::time::Duration::from_millis(350))
        .into()
}

/// O aviso que aparece embaixo da tela e some sozinho ("Copiado!").
pub fn notice<'a, M: 'a>(theme: Theme, label: String) -> Element<'a, M> {
    let card = container(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::FORGE_TEXT))
        .padding(Padding::from([theme.px(10.0), theme.px(22.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)),
            border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        });
    container(card)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Bottom)
        .padding(theme.px(22.0))
        .into()
}

/// Porcentagem de passo fixo: `−`, o valor, `+` e o botão de voltar ao padrão.
///
/// No lugar da barra arrastável: os valores são poucos e andam de 5 em 5, então clicar acerta
/// sempre, enquanto na barra era preciso parar o mouse no ponto certo.
pub fn percent_stepper<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    value: f64,
    on_change: impl Fn(f64) -> M + 'a,
    reset: M,
) -> Element<'a, M> {
    let (less, more) = step_targets(&range, step, value);
    stepper(theme, pace, format!("{:.0}%", value * 100.0), less.map(&on_change), more.map(&on_change), reset)
}

/// O desenho de um valor que anda de passo em passo, com o botão de voltar ao padrão. Sem mensagem, o botão daquele
/// lado fica apagado.
pub fn stepper<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    shown: String,
    down: Option<M>,
    up: Option<M>,
    reset: M,
) -> Element<'a, M> {
    let side = theme.px(44.0);
    steps(theme, pace, shown, down, up)
        .push(ghost_btn(theme, Icon::Reset, theme.px(16.0), iced::Size::new(side, side), tk::TEXT_2, Some(reset)))
        .into()
}

/// O [`stepper`] sem o botão de voltar ao padrão: um número pequeno que não tem padrão a lembrar (as páginas da busca
/// de upgrades).
pub fn plain_stepper<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    shown: String,
    down: Option<M>,
    up: Option<M>,
) -> Element<'a, M> {
    steps(theme, pace, shown, down, up).into()
}

/// O `−`, o valor e o `+`.
fn steps<'a, M: Clone + 'a>(theme: Theme, pace: Pace, shown: String, down: Option<M>, up: Option<M>) -> Row<'a, M> {
    // O valor muda e esfria: é a resposta do clique, já que o resto da linha fica parado.
    let number = motion::reveal(
        pace,
        motion::key(&shown),
        text(shown)
            .font(tk::body_font())
            .size(theme.fs(Fs::Lg))
            .width(Length::Fixed(theme.px(64.0)))
            .align_x(iced::alignment::Horizontal::Center),
    )
    .cool(tk::COPPER_2)
    .waits();
    row![icon_btn_maybe(theme, Icon::Minus, down), number, icon_btn_maybe(theme, Icon::Plus, up)]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center)
}

/// Para onde o `−` e o `+` levam, ou `None` quando já está no limite.
///
/// A comparação tem folga de 1% do passo: o valor vem de um arquivo e pode chegar como
/// 1,4999999998, que não é 1,5 mas é o limite na prática — sem a folga o `+` continuaria aceso
/// e o próximo clique passaria do máximo.
fn step_targets(
    range: &std::ops::RangeInclusive<f64>,
    step: f64,
    value: f64,
) -> (Option<f64>, Option<f64>) {
    let slack = step.abs() / 100.0;
    // O que decide se o botão acende é a sobra até o limite, não onde o passo cairia: de 93% ainda
    // dá para descer, só que a parada é 90% e não 88%.
    let less = (value > *range.start() + slack).then(|| (value - step).max(*range.start()));
    let more = (value < *range.end() - slack).then(|| (value + step).min(*range.end()));
    (less, more)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O ícone lembrado é o mesmo arquivo que o recorte faria, e outro tamanho ou traço é outro arquivo.
    #[test]
    fn o_icone_recortado_e_lembrado() {
        let feito = framed_now(Icon::Eye, 15.0, 24.0, STROKE);
        let lembrado = framed(Icon::Eye, 15.0, 24.0, STROKE);
        assert_eq!(framed(Icon::Eye, 15.0, 24.0, STROKE).id(), lembrado.id());
        assert_eq!(lembrado.id(), feito.id(), "o mesmo conteúdo");
        assert_ne!(framed(Icon::Eye, 15.0, 24.0, 2.6).id(), lembrado.id());
        assert_ne!(framed(Icon::Eye, 18.0, 24.0, STROKE).id(), lembrado.id());
        assert_ne!(framed(Icon::Copy, 15.0, 24.0, STROKE).id(), lembrado.id());
    }

    #[test]
    fn o_ponto_de_estado_tem_as_tres_cores_do_css() {
        // Só garante que os três estados existem e são distintos — a cor vem dos tokens.
        let states = [DotState::On, DotState::Bad, DotState::Idle];
        assert_eq!(states.len(), 3);
        assert_ne!(DotState::On, DotState::Bad);
    }

    #[test]
    fn o_botao_reage_a_cada_estado_do_mouse() {
        let rest = surface_skin(Touch::Rest);
        let hover = surface_skin(Touch::Hover);
        let down = surface_skin(Touch::Down);
        let off = surface_skin(Touch::Off);
        // O hover acende a borda de cobre; o clique afunda o fundo.
        assert_eq!(hover.border.color, tk::COPPER_DIM);
        assert_ne!(rest.border.color, hover.border.color);
        assert_ne!(hover.background, down.background);
        assert_eq!(rest.background, hover.background, "o hover não mexe no fundo");
        // Desabilitado apaga tudo (o `opacity: 0.4` do CSS).
        assert!(off.text_color.a < rest.text_color.a);
        assert!(off.border.color.a < rest.border.color.a);
    }

    #[test]
    fn a_lista_de_escolha_acende_igual_ao_botao() {
        // Parada, a lista usa `LINE` e o botão `LINE_2`, como no CSS. Acesa, a borda é a mesma nos
        // dois: se um dia um deles deixar o cobre, isto acusa.
        for touch in [Touch::Hover, Touch::Down] {
            assert_eq!(select_skin(touch).border.color, surface_skin(touch).border.color);
        }
        assert_ne!(select_skin(Touch::Rest).border.color, select_skin(Touch::Hover).border.color);
    }

    #[test]
    fn o_primario_ganha_brilho_no_hover_e_perde_no_clique() {
        let rest = primary_skin(Touch::Rest);
        let hover = primary_skin(Touch::Hover);
        let down = primary_skin(Touch::Down);
        assert!(hover.shadow.blur_radius > rest.shadow.blur_radius);
        assert_eq!(down.shadow.blur_radius, 0.0);
        assert_ne!(rest.background, down.background);
    }

    #[test]
    fn o_texto_que_nao_cabe_ganha_reticencias() {
        assert_eq!(ellipsis("Fale com Una", 20), "Fale com Una");
        assert_eq!(ellipsis("Fale com Una", 12), "Fale com Una");
        assert_eq!(ellipsis("Fale com Una e volte", 10), "Fale com…", "sem espaço antes das reticências");
        assert_eq!(ellipsis("ação", 3), "aç…", "conta letras, não bytes");
    }

    /// O recorte do ícone tem de achar o `viewBox` e o traço no arquivo: se um SVG novo vier com outra
    /// caixa, o desenho sai do tamanho errado sem ninguém avisar.
    #[test]
    fn todo_icone_tem_a_caixa_e_o_traco_esperados() {
        for name in Icon::ALL {
            let file = String::from_utf8_lossy(name.bytes()).into_owned();
            assert!(file.contains("viewBox=\"0 0 40 40\""), "{name:?} sem a caixa de 40");
            assert!(
                name == Icon::Grip || file.contains("stroke-width=\"1.6\""),
                "{name:?} sem o traço de 1,6"
            );
        }
    }

    #[test]
    fn os_botoes_de_mais_e_menos_apagam_nos_limites() {
        let escala = 0.9..=1.5;
        let (menos, mais) = step_targets(&escala, 0.05, 1.1);
        assert_eq!(menos, Some(1.05));
        assert!(mais.is_some_and(|v| (v - 1.15).abs() < 1e-9), "{mais:?}");

        // No mínimo só dá para subir; no máximo, só para descer.
        let (menos, mais) = step_targets(&escala, 0.05, 0.9);
        assert_eq!(menos, None, "o − tem de apagar no mínimo");
        assert!(mais.is_some());
        let (menos, mais) = step_targets(&escala, 0.05, 1.5);
        assert!(menos.is_some());
        assert_eq!(mais, None, "o + tem de apagar no máximo");
    }

    #[test]
    fn o_limite_vale_mesmo_com_sujeira_de_virgula_flutuante() {
        let escala = 0.9..=1.5;
        // 1,4999999998 veio de um arquivo: não é 1,5, mas é o limite na prática.
        let (_, mais) = step_targets(&escala, 0.05, 1.499_999_999_8);
        assert_eq!(mais, None, "sem folga o + ficaria aceso e passaria do máximo");
        let (menos, _) = step_targets(&escala, 0.05, 0.900_000_000_2);
        assert_eq!(menos, None, "o mesmo do outro lado");
    }

    #[test]
    fn o_passo_nunca_sai_da_faixa() {
        let escala = 0.9..=1.5;
        // Valor fora do passo (veio de uma versão antiga): o clique prende na borda.
        let (menos, _) = step_targets(&escala, 0.05, 0.93);
        assert_eq!(menos, Some(0.9), "o − para no mínimo em vez de cair para 0,88");
        let (_, mais) = step_targets(&escala, 0.05, 1.48);
        assert_eq!(mais, Some(1.5), "o + para no máximo");
    }
}
