//! Os dois desenhos da Economia: o mini-gráfico da linha da tabela e o gráfico de 7 dias do painel de detalhes.
//!
//! As contas (escala, grade, dias com rótulo) são do `gde_core::economy`; aqui só se desenha. O mini-gráfico guarda o
//! desenho ([`SparkDrawn`]): a tabela inteira era refeita a cada quadro da tela, um desenho por linha.

use std::cell::RefCell;

use iced::advanced::text::Alignment as TextAlign;
use iced::alignment::Vertical;
use iced::widget::canvas::{self, Frame, Geometry, LineDash, Path, Stroke};
use iced::{mouse, Color, Element, Length, Pixels, Point, Rectangle, Renderer};

use gde_core::economy::{labeled_days, spark_points, Scale};

use crate::theme::{self as tk, Fs, Theme};

/// A cor de quem subiu e de quem caiu.
pub fn trend(up: bool) -> Color {
    if up {
        tk::OK
    } else {
        tk::DANGER
    }
}

/// O mini-gráfico: a linha dos últimos dias, sem eixo.
#[derive(Debug, Clone)]
struct Spark {
    points: Vec<f64>,
    color: Color,
    width: f32,
}

/// O desenho guardado de um mini-gráfico, e de que ele é. A árvore do iced guarda um destes por lugar na tabela: quando
/// a busca ou a ordem põem outra linha naquele lugar, os pontos mudam e o desenho é refeito; o tamanho, o próprio
/// [`canvas::Cache`] confere.
#[derive(Default)]
pub struct SparkDrawn {
    of: RefCell<Option<(Vec<f64>, Color, f32)>>,
    cache: canvas::Cache,
}

impl<M> canvas::Program<M> for Spark {
    type State = SparkDrawn;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        {
            let mut of = state.of.borrow_mut();
            let same = of
                .as_ref()
                .is_some_and(|(points, color, width)| *points == self.points && *color == self.color && *width == self.width);
            if !same {
                state.cache.clear();
                *of = Some((self.points.clone(), self.color, self.width));
            }
        }
        let geometry = state.cache.draw(renderer, bounds.size(), |frame| {
            let (w, h) = (bounds.width, bounds.height);
            let last = (self.points.len().max(2) - 1) as f32;
            let path = Path::new(|path| {
                for (index, value) in self.points.iter().enumerate() {
                    let point = Point::new(index as f32 / last * w, h - 1.0 - *value as f32 * (h - 2.0));
                    if index == 0 {
                        path.move_to(point);
                    } else {
                        path.line_to(point);
                    }
                }
            });
            frame.stroke(&path, Stroke::default().with_color(self.color).with_width(self.width));
        });
        vec![geometry]
    }
}

/// O mini-gráfico de uma linha da tabela, ou nada quando não há histórico.
pub fn spark<'a, M: 'a>(theme: Theme, series: &[f64], up: bool) -> Option<Element<'a, M>> {
    let points = spark_points(series);
    if points.is_empty() {
        return None;
    }
    let spark = Spark { points, color: trend(up), width: theme.px(1.6) };
    Some(canvas::Canvas::new(spark).width(Length::Fixed(theme.px(70.0))).height(Length::Fixed(theme.px(22.0))).into())
}

/// O gráfico do painel: grade com os preços à direita, a área, a linha, o ponto de hoje e três dias embaixo.
#[derive(Debug, Clone)]
struct Week {
    series: Vec<f64>,
    scale: Scale,
    up: bool,
    /// O rótulo de cada valor da grade, já no formato do idioma.
    grid: [String; 4],
    /// Os dias com rótulo: (posição na série, texto).
    days: Vec<(usize, String)>,
    theme: Theme,
}

impl<M> canvas::Program<M> for Week {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let theme = self.theme;
        let mut frame = Frame::new(renderer, bounds.size());
        let font = tk::body_font();
        let label = theme.fs(Fs::Xs);
        // As margens do desenho do app em Electron (8 à esquerda, 54 à direita para os preços).
        let (left, right, top) = (theme.px(8.0), theme.px(54.0), theme.px(12.0));
        let bottom_band = label * 1.8;
        let plot_w = (bounds.width - left - right).max(1.0);
        let plot_h = (bounds.height - top - bottom_band - theme.px(8.0)).max(1.0);
        let base = top + plot_h;
        let last = (self.series.len().max(2) - 1) as f32;
        let x = |index: usize| left + index as f32 / last * plot_w;
        let y = |value: f64| top + (1.0 - self.scale.at(value) as f32) * plot_h;

        // A grade, tracejada, com o preço de cada linha à direita.
        let dash = [theme.px(4.0), theme.px(5.0)];
        for (value, text) in self.scale.grid().iter().zip(&self.grid) {
            let gy = y(*value);
            let line = Path::line(Point::new(left, gy), Point::new(left + plot_w, gy));
            let stroke = Stroke {
                line_dash: LineDash { segments: &dash, offset: 0 },
                ..Stroke::default().with_color(tk::LINE_2).with_width(1.0)
            };
            frame.stroke(&line, stroke);
            frame.fill_text(canvas::Text {
                content: text.clone(),
                position: Point::new(left + plot_w + theme.px(6.0), gy),
                color: tk::MUTED,
                size: Pixels(label),
                font,
                align_y: Vertical::Center,
                ..canvas::Text::default()
            });
        }

        let color = trend(self.up);
        let points: Vec<Point> = self.series.iter().enumerate().map(|(i, v)| Point::new(x(i), y(*v))).collect();
        let line = Path::new(|path| {
            for (index, point) in points.iter().enumerate() {
                if index == 0 {
                    path.move_to(*point);
                } else {
                    path.line_to(*point);
                }
            }
        });
        if let (Some(first), Some(end)) = (points.first(), points.last()) {
            let area = Path::new(|path| {
                for (index, point) in points.iter().enumerate() {
                    if index == 0 {
                        path.move_to(*point);
                    } else {
                        path.line_to(*point);
                    }
                }
                path.line_to(Point::new(end.x, base));
                path.line_to(Point::new(first.x, base));
                path.close();
            });
            frame.fill(&area, tk::with_alpha(color, 0.12));
            frame.stroke(&line, Stroke::default().with_color(color).with_width(theme.px(2.4)));
            frame.fill(&Path::circle(*end, theme.px(4.5)), color);
        }

        // Três dias embaixo: o primeiro, o do meio e hoje. As pontas alinham para dentro, para não sair do desenho.
        let end = self.series.len().saturating_sub(1);
        for (index, text) in &self.days {
            let align_x = match *index {
                0 => TextAlign::Left,
                i if i == end => TextAlign::Right,
                _ => TextAlign::Center,
            };
            frame.fill_text(canvas::Text {
                content: text.clone(),
                position: Point::new(x(*index), base + theme.px(8.0)),
                color: tk::MUTED,
                size: Pixels(label),
                font,
                align_x,
                align_y: Vertical::Top,
                ..canvas::Text::default()
            });
        }
        vec![frame.into_geometry()]
    }
}

/// O gráfico de 7 dias, ou `None` sem histórico. `price` escreve um preço; `day` o rótulo do dia `index`.
pub fn week<'a, M: 'a>(
    theme: Theme,
    series: &[f64],
    up: bool,
    price: impl Fn(f64) -> String,
    day: impl Fn(usize) -> String,
) -> Option<Element<'a, M>> {
    let scale = Scale::of(series)?;
    let grid = scale.grid().map(&price);
    let days = labeled_days(series.len()).into_iter().map(|index| (index, day(index))).collect();
    let week = Week { series: series.to_vec(), scale, up, grid, days, theme };
    Some(canvas::Canvas::new(week).width(Length::Fill).height(Length::Fixed(theme.px(190.0))).into())
}
