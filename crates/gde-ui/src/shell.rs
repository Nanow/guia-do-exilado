//! O quadro da janela principal: cabeçalho com a marca e as abas, e a barra de estado embaixo.
//!
//! Porte de `shell.component.html` / `.scss`, no desenho aprovado em 01/12/2026: cabeçalho de 64
//! (eram 126), com o estandarte pendurado por cima do conteúdo em vez de empurrá-lo para baixo. A
//! janela é desenhada pelo app (como no Windows, onde o app em Electron usa `titleBarStyle: 'hidden'`),
//! então os botões de minimizar, maximizar e esconder são nossos — e a área vazia do cabeçalho arrasta a janela,
//! igual ao `-webkit-app-region: drag` de hoje. As bordas de puxar também são nossas ([`resize_grips`]).

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::widget::{button, column, container, mouse_area, row, text, Row, Space};
use iced::window::Direction;
use iced::{mouse, Background, Border, Color, Element, Event, Length, Padding, Rectangle, Renderer, Size, Vector};

use gde_core::Dictionary;
use gde_platform::LogStatus;

use crate::app::{Message, Tab};
use crate::motion::{self, Look, Pace};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, DotState};

/// Altura do cabeçalho, em pixels do desenho.
const HEADER: f32 = 64.0;
/// Margem esquerda da página.
pub const PAGE_LEFT: f32 = 34.0;
/// Largura das faixas de puxar nas bordas da janela ([`resize_grips`]), em pixels do desenho. Ficam do lado de
/// dentro, por cima do conteúdo: finas, para não tomar a barra de rolagem que encosta na borda direita.
const GRIP: f32 = 5.0;

/// Recuo de cada lado do nome de uma aba; as 14 entre duas abas são dois destes (eram 22 até 10/12/2026, quando a
/// "Minha build" fez das abas nove e a Ferramentas deixou de caber na janela padrão). Com menos lugar (escala da
/// interface em 150%, por exemplo) as abas se juntam, para caberem inteiras ao lado dos botões da janela.
fn tab_inset(theme: Theme) -> f32 {
    theme.px(motion::lerp(3.5, 7.0, roomy(theme)))
}

/// De 0 (apertado) a 1 (a janela padrão ou maior).
fn roomy(theme: Theme) -> f32 {
    ((theme.room() - 0.72) / 0.24).clamp(0.0, 1.0)
}

/// Cabeçalho: marca, abas, Ajuda, engrenagem e os botões da janela. O estandarte não está aqui: ele fica
/// por cima de tudo ([`banner_layer`]). `help_open` acende o botão da Ajuda enquanto ela está aberta; `alert` é o texto
/// do aviso vermelho (!) — atalho que não funciona, jogo não encontrado —, que leva às Configurações → Atalhos. `maximized`
/// troca o quadrado do botão de maximizar pelo de voltar ao tamanho de antes. `seal` é o selo da versão nova (a faixa de
/// aviso recolhida, [`crate::updates::State::seal`]), que entra na frente dos botões.
#[expect(clippy::too_many_arguments, reason = "cada argumento é uma parte do cabeçalho, ou o estado de uma")]
pub fn topbar<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    current: Tab,
    help_open: bool,
    alert: Option<String>,
    seal: Option<Element<'a, Message>>,
    maximized: bool,
) -> Element<'a, Message> {
    let tabs = Tab::NAV
        .iter()
        .fold(Row::new(), |nav, tab| nav.push(nav_item(theme, dict.t(tab.label_key()), *tab, *tab == current)));
    let selected = Tab::NAV.iter().position(|tab| *tab == current);
    let look = Look::Wire { inset: tab_inset(theme) };

    // Os botões da janela são medidos antes de tudo (a fila da esquerda é `Fill`, e o iced mede o `Fill` por último):
    // ficam sempre inteiros na ponta. A marca e as abas ficam com o que sobra; no aperto extremo (escala alta e janela
    // estreita), as abas que não cabem são cortadas ([`Cede`]), em vez de empurrarem o botão de fechar para fora.
    let left = row![
        drag(brand(theme, dict)),
        Space::new().width(theme.px(motion::lerp(3.0, 20.0, roomy(theme)))),
        Cede::new(motion::marker(pace, look, selected, tabs)),
        drag(Space::new().width(Length::Fill).height(Length::Fill)),
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .align_y(iced::Alignment::Center);
    let line = row![left, window_tools(theme, dict, pace, current, help_open, alert, seal, maximized)]
        .height(Length::Fixed(theme.px(HEADER)))
        .align_y(iced::Alignment::Center)
        .padding(Padding { top: 0.0, right: theme.px(motion::lerp(4.0, 16.0, roomy(theme))), bottom: 0.0, left: 0.0 });

    column![line, widgets::hairline(tk::LINE)].into()
}

/// O lugar que o cabeçalho ocupa embaixo da camada dele: a altura e o fio.
pub fn topbar_space<'a>(theme: Theme) -> Element<'a, Message> {
    Space::new().height(theme.px(HEADER) + 1.0).into()
}

/// O que arrasta a janela (o `-webkit-app-region: drag` de hoje).
fn drag<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    mouse_area(content).on_press(Message::DragWindow).into()
}

/// As abas, que cedem lugar aos botões da janela. Ocupa a largura das abas, ou só o lugar que sobrou quando ela não
/// cabe; aí o que passa da borda direita não aparece nem ouve o mouse, e quem está ali (os botões da janela) continua
/// inteiro e clicável. O corte é só dos lados: a marca da aba aberta passa da borda de baixo do cabeçalho, de propósito.
///
/// O iced não tem isto pronto: um `container` com `clip` cortaria também a marca, e numa fila o que não cabe empurra
/// para fora o que vem depois — o botão de fechar, que é o último.
struct Cede<'a> {
    content: Element<'a, Message>,
}

impl<'a> Cede<'a> {
    fn new(content: impl Into<Element<'a, Message>>) -> Self {
        Self { content: content.into() }
    }
}

/// O mouse só conta para as abas dentro do lugar que elas têm: em cima de uma aba cortada está um botão da janela.
fn within(layout: Layout<'_>, cursor: mouse::Cursor) -> mouse::Cursor {
    if cursor.is_over(layout.bounds()) {
        cursor
    } else {
        mouse::Cursor::Unavailable
    }
}

impl Widget<Message, iced::Theme, Renderer> for Cede<'_> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, self.content.as_widget().size().height)
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        // As abas se medem sem limite de largura, para não quebrarem nem se espremerem; quem fica com o limite é o
        // lugar delas.
        let room = limits.max();
        let free = layout::Limits::new(Size::ZERO, Size::new(f32::INFINITY, room.height));
        let tabs = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &free);
        let size = tabs.size();
        layout::Node::with_children(Size::new(size.width.min(room.width), size.height), vec![tabs])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(tabs) = layout.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], tabs, renderer, operation);
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(tabs) = layout.children().next() {
            let cursor = within(layout, cursor);
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                tabs,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        layout.children().next().map_or(mouse::Interaction::None, |tabs| {
            self.content.as_widget().mouse_interaction(
                &tree.children[0],
                tabs,
                within(layout, cursor),
                viewport,
                renderer,
            )
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &iced::Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(tabs) = layout.children().next() else { return };
        let cursor = within(layout, cursor);
        let place = layout.bounds();
        // Cabendo, nada muda: nem camada nova.
        if tabs.bounds().width <= place.width {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, tabs, cursor, viewport);
            return;
        }
        // Corta à direita e deixa folga de uma altura de cabeçalho para cima e para baixo, por onde a marca passa.
        let sides = Rectangle { y: place.y - place.height, height: place.height * 3.0, ..place };
        renderer.with_layer(sides, |renderer| {
            self.content.as_widget().draw(&tree.children[0], renderer, theme, style, tabs, cursor, viewport);
        });
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, iced::Theme, Renderer>> {
        let tabs = layout.children().next()?;
        self.content.as_widget_mut().overlay(&mut tree.children[0], tabs, renderer, viewport, translation)
    }
}

impl<'a> From<Cede<'a>> for Element<'a, Message> {
    fn from(cede: Cede<'a>) -> Self {
        Self::new(cede)
    }
}

/// As bordas de puxar: faixas invisíveis nos quatro lados e nos quatro cantos, numa camada por cima de tudo.
/// Pegar uma delas entrega a janela ao sistema, que muda o tamanho enquanto o botão estiver apertado. O meio
/// fica vazio e não segura o mouse: o que está embaixo continua clicável.
///
/// Sem elas a janela não muda de tamanho pelo mouse. Ela não tem moldura, e no Windows o winit estica a área de
/// desenho até a ponta: o sistema não acha borda nenhuma para puxar. A janela sem moldura do Wayland também não
/// tem. O app em Electron não tinha o problema, porque lá a biblioteca deixava as bordas.
pub fn resize_grips<'a>(theme: Theme) -> Element<'a, Message> {
    let edge = Length::Fixed(theme.px(GRIP));
    let grip = |width: Length, height: Length, direction: Direction| -> Element<'a, Message> {
        mouse_area(Space::new().width(width).height(height))
            .on_press(Message::ResizeWindow(direction))
            .interaction(grip_cursor(direction))
            .into()
    };
    column![
        row![
            grip(edge, edge, Direction::NorthWest),
            grip(Length::Fill, edge, Direction::North),
            grip(edge, edge, Direction::NorthEast),
        ],
        row![
            grip(edge, Length::Fill, Direction::West),
            Space::new().width(Length::Fill).height(Length::Fill),
            grip(edge, Length::Fill, Direction::East),
        ]
        .height(Length::Fill),
        row![
            grip(edge, edge, Direction::SouthWest),
            grip(Length::Fill, edge, Direction::South),
            grip(edge, edge, Direction::SouthEast),
        ],
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}

/// O cursor de cada faixa: a seta que aponta para onde ela puxa.
fn grip_cursor(direction: Direction) -> mouse::Interaction {
    match direction {
        Direction::North | Direction::South => mouse::Interaction::ResizingVertically,
        Direction::East | Direction::West => mouse::Interaction::ResizingHorizontally,
        // Os nomes do iced: "para cima" é a diagonal que sobe para a direita.
        Direction::NorthEast | Direction::SouthWest => mouse::Interaction::ResizingDiagonallyUp,
        Direction::NorthWest | Direction::SouthEast => mouse::Interaction::ResizingDiagonallyDown,
    }
}

/// O nome do app em duas linhas, à direita do estandarte.
fn brand<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let name = text(dict.t("app.nameWrapped"))
        .font(tk::body_font())
        .size(theme.fs(Fs::Lg))
        .color(tk::BRAND_TEXT)
        .line_height(1.1);
    container(name)
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding { left: theme.px(PAGE_LEFT + 66.0), ..Padding::ZERO })
        .into()
}

/// A camada do estandarte: pendurado na borda de cima, por cima do cabeçalho e do conteúdo. O
/// desenho não captura o mouse, então o que está embaixo dele continua clicável.
pub fn banner_layer<'a, M: 'a>(theme: Theme, pace: Pace) -> Element<'a, M> {
    // A caixa do desenho tem 10 de sobra de cada lado, por onde o pano balança.
    container(ornaments::banner(theme, pace))
        .padding(Padding { left: theme.px(PAGE_LEFT - 10.0), ..Padding::ZERO })
        .into()
}

/// `.nav-item` — aba em versal com letras espaçadas. O fio da aba aberta é da fila inteira: ele
/// desliza de uma para a outra ([`motion::marker`]).
fn nav_item<'a>(theme: Theme, label: String, tab: Tab, active: bool) -> Element<'a, Message> {
    // Sem `.color()` aqui: a cor sai do estilo do botão, lá embaixo. Texto com cor própria não
    // ouve o estado do mouse, e era por isso que a aba era o único botão que não acendia no hover.
    let title = text(tk::spaced(&label.to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Xs))
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center);
    button(title)
        .height(Length::Fixed(theme.px(HEADER)))
        .padding(Padding::from([0.0, tab_inset(theme)]))
        .on_press(Message::Go(tab))
        .style(move |_, status| button::Style {
            background: None,
            text_color: if active {
                tk::NAV_ACTIVE
            } else if widgets::Touch::of(status).lit() {
                tk::EMBER
            } else {
                tk::TEXT_2
            },
            ..Default::default()
        })
        .into()
}

/// O cabeçalho está apertado demais para o selo da versão nova por extenso: fica só a marca, e a dica diz o resto.
/// Por extenso ele só cabe com folga na janela padrão ou maior.
pub fn seal_compact(theme: Theme) -> bool {
    roomy(theme) < 1.0
}

/// `.tools` — o selo da versão nova, a Ajuda, a engrenagem das Configurações e os botões da janela.
#[expect(clippy::too_many_arguments, reason = "cada argumento é um botão do cabeçalho, ou o estado de um")]
fn window_tools<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    current: Tab,
    help_open: bool,
    alert: Option<String>,
    seal: Option<Element<'a, Message>>,
    maximized: bool,
) -> Element<'a, Message> {
    let in_settings = current == Tab::Settings;
    // Cada botão diz o nome ao passar o mouse, como o `title` do app em Electron. A dica vai para baixo: em cima é a
    // borda da janela. No aperto os botões se estreitam junto com as abas ([`tab_inset`]), para as abas caberem inteiras
    // até 160% de escala na janela padrão. O desenho do ícone não muda de tamanho.
    let width = theme.px(motion::lerp(28.0, 44.0, roomy(theme)));
    let tool = |icon, label: String, message, base, height: f32| {
        let size = Size::new(width, theme.px(height));
        let face = widgets::ghost_btn(theme, icon, theme.px(20.0), size, base, Some(message));
        widgets::hint(theme, face, label, iced::widget::tooltip::Position::Bottom)
    };
    let gear = tool(
        widgets::Icon::Gear,
        dict.t("nav.settings"),
        Message::Go(Tab::Settings),
        if in_settings { tk::NAV_ACTIVE } else { tk::TEXT_2 },
        HEADER,
    );
    // A Ajuda: o "?" do app em Electron, que abre o painel por cima do conteúdo.
    let help = tool(
        widgets::Icon::Info,
        dict.t("help.btn"),
        Message::Settings(crate::screens::settings::Message::Help(!help_open)),
        if help_open { tk::NAV_ACTIVE } else { tk::TEXT_2 },
        HEADER,
    );
    let look = Look::Wire { inset: 0.0 };
    // O (!) do app em Electron: só existe quando há o que resolver, e o nome dele diz o quê.
    let alert: Element<'a, Message> = match alert {
        Some(text) => widgets::tool(
            theme,
            widgets::Icon::Danger,
            tk::WARN,
            text,
            Some(Message::Settings(crate::screens::settings::Message::HelpCustomize)),
        ),
        None => Space::new().width(0).height(0).into(),
    };
    // Como na barra do Windows: maximizada, o mesmo botão devolve a janela ao tamanho de antes.
    let (resize_icon, resize_label) = if maximized {
        (widgets::Icon::Restore, dict.t("win.restore"))
    } else {
        (widgets::Icon::Maximize, dict.t("win.maximize"))
    };
    // O selo fica um pouco afastado dos botões: é um aviso, não mais um deles.
    let seal: Element<'a, Message> = match seal {
        Some(seal) => container(seal).padding(Padding { right: theme.px(motion::lerp(2.0, 8.0, roomy(theme))), ..Padding::ZERO }).into(),
        None => Space::new().width(0).height(0).into(),
    };
    row![
        seal,
        alert,
        help,
        motion::marker(pace, look, in_settings.then_some(0), row![gear]),
        tool(widgets::Icon::Minimize, dict.t("win.minimize"), Message::Minimize, tk::TEXT_2, 44.0),
        tool(resize_icon, resize_label, Message::ToggleMaximize, tk::TEXT_2, 44.0),
        tool(widgets::Icon::Hide, dict.t("win.hide"), Message::HideToTray, tk::TEXT_2, 44.0),
    ]
    .spacing(theme.px(motion::lerp(1.0, 4.0, roomy(theme))))
    .align_y(iced::Alignment::Center)
    .into()
}

/// O que a camada de sistema sabe agora. É o que a barra de estado mostra, e vem inteiro do
/// `gde-platform`: leitura do `Client.txt` e foco do jogo.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemStatus<'a> {
    pub log: LogStatus,
    pub character: &'a str,
    pub class_name: &'a str,
    pub level: Option<i64>,
    /// `false` = esta máquina não sabe dizer quem está em foco (sem XWayland, por exemplo).
    pub focus_available: bool,
    pub poe_focused: bool,
    /// Janela do jogo aberta, mesmo sem foco. `None` = não deu para consultar.
    pub game_open: Option<bool>,
}

/// `.statusbar` — estado da leitura do log, do jogo, versão e assinatura.
///
/// Os três primeiros itens são os mesmos do `shell.component.html`, com as mesmas chaves de
/// dicionário; o item do jogo é do porte (no Windows o app em Electron não precisa mostrar isso, porque
/// a detecção de foco sempre funciona lá).
pub fn statusbar<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    version: &str,
    status: SystemStatus<'_>,
) -> Element<'a, Message> {
    let (dot, chave) = match status.log {
        LogStatus::Ok => (DotState::On, "log.watching"),
        LogStatus::NotFound => (DotState::Bad, "log.notFound"),
        LogStatus::Error => (DotState::Bad, "log.error"),
        // Ainda procurando: o app em Electron escreve "Client.txt…".
        LogStatus::Waiting => (DotState::Idle, "log.status"),
    };
    let rotulo = match status.log {
        LogStatus::Waiting => format!("{}…", dict.t(chave)),
        _ => dict.t(chave),
    };

    // Log não achado ou com erro: o aviso leva ao campo onde se diz onde o jogo foi instalado.
    let log_item = match status.log {
        LogStatus::NotFound | LogStatus::Error => mouse_area(dot_item(theme, pace, dot, rotulo))
            .on_press(Message::Settings(crate::screens::settings::Message::ShowLog))
            .interaction(iced::mouse::Interaction::Pointer)
            .into(),
        _ => dot_item(theme, pace, dot, rotulo),
    };
    let mut line = Row::new()
        .spacing(theme.px(22.0))
        .height(Length::Fill)
        .align_y(iced::Alignment::Center)
        .push(log_item);
    if let Some(level) = status.level {
        line = line.push(character_item(theme, dict, status.character, status.class_name, level));
    }
    let (dot, chave) = game_state(status);
    line = line.push(dot_item(theme, pace, dot, dict.t(chave))).push(Space::new().width(Length::Fill));
    // A versão nova não mora mais aqui (era um texto pequeno, que passava batido): é a faixa debaixo do cabeçalho.
    line = line
        .push(small(theme, dict.t("app.by"), tk::MUTED))
        .push(small(theme, format!("v{version}"), tk::MUTED));

    let bar = container(line)
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(33.0)))
        .padding(Padding::from([0.0, theme.px(PAGE_LEFT)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border::default(),
            ..Default::default()
        });
    column![widgets::hairline(tk::LINE), bar].into()
}

/// Um texto da barra de estado.
fn small<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Message> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color).into()
}

/// Bolinha e texto.
fn dot_item<'a>(theme: Theme, pace: Pace, dot: DotState, label: String) -> Element<'a, Message> {
    row![widgets::status_dot(theme, pace, dot), small(theme, label, tk::TEXT_2)]
        .spacing(theme.px(7.0))
        .align_y(iced::Alignment::Center)
        .into()
}

/// Personagem, classe e nível, como no `.st-item` do app em Electron.
fn character_item<'a>(
    theme: Theme,
    dict: Dictionary,
    character: &str,
    class_name: &str,
    level: i64,
) -> Element<'a, Message> {
    row![
        small(theme, character.to_string(), tk::TEXT),
        small(theme, format!("{class_name} · {} {level}", dict.t("level.char")), tk::MUTED),
    ]
    .spacing(theme.px(6.0))
    .align_y(iced::Alignment::Center)
    .into()
}

/// O jogo: em foco, aberto, fechado — ou "não sei dizer" onde não há detecção de foco.
fn game_state(status: SystemStatus<'_>) -> (DotState, &'static str) {
    if !status.focus_available {
        (DotState::Idle, "status.focus.none")
    } else if status.poe_focused {
        (DotState::On, "status.game.focused")
    } else if status.game_open == Some(true) {
        (DotState::Idle, "status.game.open")
    } else {
        (DotState::Idle, "status.game.closed")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada faixa mostra a seta da direção em que puxa. Trocar uma diagonal pela outra é o erro fácil.
    #[test]
    fn cada_borda_mostra_a_seta_de_puxar_dela() {
        use mouse::Interaction::{
            ResizingDiagonallyDown, ResizingDiagonallyUp, ResizingHorizontally, ResizingVertically,
        };
        let casos = [
            (Direction::North, ResizingVertically),
            (Direction::South, ResizingVertically),
            (Direction::East, ResizingHorizontally),
            (Direction::West, ResizingHorizontally),
            (Direction::NorthEast, ResizingDiagonallyUp),
            (Direction::SouthWest, ResizingDiagonallyUp),
            (Direction::NorthWest, ResizingDiagonallyDown),
            (Direction::SouthEast, ResizingDiagonallyDown),
        ];
        for (direcao, seta) in casos {
            assert_eq!(grip_cursor(direcao), seta, "{direcao:?}");
        }
    }
}
