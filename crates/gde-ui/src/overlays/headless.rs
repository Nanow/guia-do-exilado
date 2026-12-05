//! O layout e o desenho de verdade, sem janela: as fontes do app e a placa de vídeo de fora. É o que deixa
//! os testes medirem um overlay e clicarem nele, e o exemplo `popups` salvar um PNG.

use iced::advanced::graphics::text::font_system;
use iced::advanced::renderer::{self, Headless};
use iced::advanced::{clipboard, layout, mouse, widget::Tree, Layout, Renderer as _, Shell};
use iced::mouse::{Button, Event as Mouse};
use iced::{Element, Event, Point, Rectangle, Renderer, Size};

use super::measure::{self, Report};
use crate::theme as tk;

/// Um desenhista em software, com as fontes do app.
fn renderer() -> Renderer {
    use std::sync::OnceLock;

    static FONTS: OnceLock<()> = OnceLock::new();
    FONTS.get_or_init(|| {
        for font in [tk::CINZEL, tk::EB_GARAMOND] {
            if let Ok(mut system) = font_system().write() {
                system.load_font(std::borrow::Cow::Borrowed(font));
            }
        }
    });
    iced::futures::executor::block_on(<Renderer as Headless>::new(
        tk::body_font(),
        iced::Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("o desenho em software existe em qualquer máquina")
}

fn redraw() -> Event {
    Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now()))
}

/// O que o widget de medida conta de um overlay desta largura.
pub fn measured<M: 'static>(content: Element<'_, M>, width: f32) -> Report {
    let renderer = renderer();
    let window = Size::new(width, 300.0);
    let mut element: Element<'_, Option<Report>> = measure::measure(content.map(|_| None), Some).into();
    let mut tree = Tree::new(&element);
    let node = element.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, window));
    let mut messages = Vec::new();
    element.as_widget_mut().update(
        &mut tree,
        &redraw(),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clipboard::Null,
        &mut Shell::new(&mut messages),
        &Rectangle::with_size(window),
    );
    messages.into_iter().flatten().next().expect("o primeiro desenho conta as medidas")
}

/// Põe o mouse neste ponto, clica, e devolve o que o overlay pediu.
pub fn click<M: 'static>(content: Element<'_, M>, width: f32, height: f32, at: Point) -> Vec<M> {
    let renderer = renderer();
    let window = Size::new(width, height);
    let mut element = content;
    let mut tree = Tree::new(&element);
    let node = element.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, window));
    let mut messages = Vec::new();
    for event in [
        redraw(),
        Event::Mouse(Mouse::CursorMoved { position: at }),
        Event::Mouse(Mouse::ButtonPressed(Button::Left)),
        Event::Mouse(Mouse::ButtonReleased(Button::Left)),
    ] {
        element.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &renderer,
            &mut clipboard::Null,
            &mut Shell::new(&mut messages),
            &Rectangle::with_size(window),
        );
    }
    messages
}

/// O desenho do overlay em pixels RGBA, na escala pedida, sobre uma cor de fundo.
pub fn picture<M: 'static>(
    content: Element<'_, M>,
    size: Size,
    scale: f32,
    background: iced::Color,
) -> (u32, u32, Vec<u8>) {
    let mut renderer = renderer();
    let mut element = content;
    let mut tree = Tree::new(&element);
    let node = element.as_widget_mut().layout(&mut tree, &renderer, &layout::Limits::new(Size::ZERO, size));
    let theme = tk::iced_theme();
    let viewport = Rectangle::with_size(size);
    // Sem um primeiro evento os botões se desenham como desligados.
    let mut messages = Vec::new();
    element.as_widget_mut().update(
        &mut tree,
        &redraw(),
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &renderer,
        &mut clipboard::Null,
        &mut Shell::new(&mut messages),
        &viewport,
    );
    renderer.reset(viewport);
    element.as_widget().draw(
        &tree,
        &mut renderer,
        &theme,
        &renderer::Style { text_color: tk::TEXT },
        Layout::new(&node),
        mouse::Cursor::Unavailable,
        &viewport,
    );
    let (w, h) = ((size.width * scale).ceil() as u32, (size.height * scale).ceil() as u32);
    if scale >= 1.0 {
        return (w, h, renderer.screenshot(Size::new(w, h), scale, background));
    }
    // Abaixo de 1 o desenho em software corta o que passa da escala (achado ao fazer os overlays: é dele, o motor dos
    // overlays não tem). A foto sai com o dobro e é reduzida.
    let big = Size::new(w * 2, h * 2);
    let pixels = renderer.screenshot(big, scale * 2.0, background);
    let Some(image) = image::RgbaImage::from_raw(big.width, big.height, pixels) else {
        return (0, 0, Vec::new());
    };
    let small = image::imageops::resize(&image, w, h, image::imageops::FilterType::Triangle);
    (w, h, small.into_raw())
}
