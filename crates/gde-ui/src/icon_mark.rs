//! O desenho de um ícone na tela, sempre em pixel inteiro.
//!
//! O `svg` pronto do iced não serve para ícone pequeno de traço reto. Ele rasteriza o arquivo com o
//! tamanho arredondado **para cima**, a placa de vídeo mostra com as bordas arredondadas **para o mais
//! perto**, e a amostragem é sem suavização. Quando os dois números divergem por um pixel, uma linha
//! inteira do meio do ícone é descartada — e é no meio que moram o traço do `−` e os do `+`: em 115%,
//! 125% e 130% de escala eles sumiam (visto em 01/12/2026).
//!
//! Este componente desenha o mesmo SVG numa caixa escolhida para os dois arredondamentos darem o mesmo
//! número: lado inteiro, e canto a um quarto de pixel da grade, longe do meio termo.

use iced::advanced::layout::{self, Layout};
use iced::advanced::svg::{self, Renderer as _};
use iced::advanced::widget::{Tree, Widget};
use iced::advanced::{mouse, renderer};
use iced::{Color, Element, Length, Rectangle, Renderer, Size};

/// Folga para o arredondamento para cima não pular um pixel por causa da vírgula flutuante.
const SLACK: f32 = 1.0 / 256.0;
/// Distância do canto à grade de pixels: assim nenhum arredondamento cai no empate.
const OFF_GRID: f32 = 0.25;

/// Um ícone centrado na sua caixa. A cor muda com o mouse em cima **da caixa**, não do desenho.
pub struct IconMark {
    pub handle: svg::Handle,
    /// Lado do desenho, em unidades de interface.
    pub side: f32,
    pub width: Length,
    pub height: Length,
    pub base: Color,
    pub lit: Color,
    /// Quantos pixels da tela vale uma unidade.
    pub pixel: f32,
}

/// Onde desenhar um ícone de lado `side` no meio de `bounds`.
fn placed(bounds: Rectangle, side: f32, pixel: f32) -> Rectangle {
    let count = (side * pixel).round().max(1.0);
    let corner = |center: f32| ((center * pixel - count / 2.0).round() + OFF_GRID) / pixel;
    let exact = (count - SLACK) / pixel;
    Rectangle {
        x: corner(bounds.center_x()),
        y: corner(bounds.center_y()),
        width: exact,
        height: exact,
    }
}

impl<M> Widget<M, iced::Theme, Renderer> for IconMark {
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(&mut self, _tree: &mut Tree, _renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        layout::atomic(limits, self.width, self.height)
    }

    fn draw(
        &self,
        _tree: &Tree,
        renderer: &mut Renderer,
        _theme: &iced::Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let color = if cursor.is_over(bounds) { self.lit } else { self.base };
        let area = placed(bounds, self.side, self.pixel);
        // A cor só troca o tom: a transparência dela o iced joga fora, e o ícone desligado sairia aceso. Quem
        // apaga é a opacidade do desenho.
        let icon = svg::Svg::new(self.handle.clone())
            .color(Color { a: 1.0, ..color })
            .opacity(color.a);
        renderer.draw_svg(icon, area, area.expand(2.0));
    }
}

impl<'a, M: 'a> From<IconMark> for Element<'a, M> {
    fn from(mark: IconMark) -> Self {
        Self::new(mark)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Em toda escala que o jogador pode escolher, em monitores comuns, e em qualquer lugar da tela: o
    /// tamanho com que o iced desenha é o tamanho com que a placa mostra.
    #[test]
    fn o_icone_cai_sempre_em_pixel_inteiro() {
        for step in 0..=14 {
            for monitor in [1.0, 1.25, 1.5, 1.75, 2.0] {
                let pixel = (0.9 + 0.05 * step as f32) * monitor;
                for place in 0..200 {
                    let at = 100.0 + place as f32 * 1.618_034;
                    for side in [14.0, 16.0, 18.0, 20.0, 44.0, 112.0f32] {
                        let bounds = Rectangle { x: at, y: at * 0.5, width: 44.0, height: 44.0 };
                        let area = placed(bounds, side, pixel);
                        let drawn = (area.height * pixel).ceil();
                        for (start, size) in [(area.x, area.width), (area.y, area.height)] {
                            let shown = ((start + size) * pixel).round() - (start * pixel).round();
                            assert_eq!(drawn, shown, "lado {side}, escala {pixel}, em {start}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn o_icone_fica_no_meio_da_caixa() {
        let bounds = Rectangle { x: 10.0, y: 20.0, width: 44.0, height: 60.0 };
        let area = placed(bounds, 20.0, 1.1);
        assert!((area.center_x() - bounds.center_x()).abs() < 0.8, "{area:?}");
        assert!((area.center_y() - bounds.center_y()).abs() < 0.8, "{area:?}");
        assert!((area.width - 20.0).abs() < 0.6);
    }

    /// O ícone desligado tem de **aparecer** apagado: o iced ignora a transparência da cor de um SVG, e por um
    /// tempo a seta da primeira etapa do HUD saiu tão acesa quanto a outra. Mede o desenho de verdade.
    #[test]
    fn o_icone_apagado_sai_mais_escuro() {
        use crate::overlays::headless;
        use crate::theme::{self as tk, Theme};
        use crate::widgets::{self, Icon};
        let brilho = |alpha: f32| {
            let color = tk::with_alpha(tk::TITLE, alpha);
            let mark: Element<'_, ()> = widgets::glyph(Theme::for_width(1000.0).at(1.0), Icon::StarFull, 40.0, color);
            let (_, _, pixels) = headless::picture(mark, Size::new(40.0, 40.0), 1.0, Color::BLACK);
            pixels.iter().step_by(4).map(|red| u64::from(*red)).sum::<u64>()
        };
        let (aceso, apagado) = (brilho(1.0), brilho(0.3));
        assert!(aceso > 0, "o ícone desenha");
        let parte = apagado as f64 / aceso as f64;
        assert!((parte - 0.3).abs() < 0.06, "30% de opacidade deu {parte:.2} do brilho");
        assert_eq!(brilho(0.0), 0);
    }
}
