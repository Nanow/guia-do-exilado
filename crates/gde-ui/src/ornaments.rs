//! Os enfeites desenhados: brasas, estandarte, selo, fio com losango, faíscas, varredura.
//!
//! Tudo aqui é desenho livre (`canvas`), só com as cores do tema. Cada enfeite tem o seu estado na
//! árvore do iced, pede o próprio quadro seguinte e **não devolve mensagem nenhuma**: quem usa só
//! diz o [`Pace`] e, quando há acontecimento, a chave dele.
//!
//! O tipo do estado é **um por enfeite**, de propósito: o iced reconhece o estado de um `canvas` pelo
//! tipo, e dois enfeites com o mesmo estado no mesmo lugar da tela herdariam o relógio um do outro.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use iced::advanced::graphics::geometry::Renderer as _;
use iced::advanced::Renderer as _;
use iced::time::Instant;
use iced::widget::canvas::{self, gradient, Canvas, Frame, Geometry, Path, Stroke};
use iced::{mouse, Color, Element, Event, Length, Point, Radians, Rectangle, Renderer, Size, Vector};

use crate::motion::{self, Ambient, Clock, First, Pace, FRAME};
use crate::theme::{self as tk, Theme};

/// Para onde o movimento contínuo olha quando nasce parado: um instante em que há brasas na tela.
const POSE: f32 = 7.3;

/// Quando um enfeite quer ser desenhado de novo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Next {
    /// Está parado: só se alguém mexer.
    Still,
    /// No quadro seguinte.
    Now,
    /// Neste instante.
    At(Instant),
}

impl Next {
    fn now_if(wanted: bool) -> Self {
        if wanted { Self::Now } else { Self::Still }
    }
}

/// Um enfeite: o que ele guarda, quando anda e como se desenha.
trait Ornament: std::fmt::Debug {
    type State: Default + 'static;

    /// Um evento da janela. É aqui que os relógios andam.
    fn step(&self, state: &mut Self::State, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Next;

    /// O desenho. Não pede quadro nem guarda nada.
    fn paint(&self, state: &Self::State, frame: &mut Frame, bounds: Rectangle);

    /// Quanto o desenho pode passar da caixa, para cada lado.
    fn spill(&self, _bounds: Rectangle) -> f32 {
        0.0
    }

    /// O que no estado muda o desenho sem ser movimento (o mouse em cima, por exemplo).
    fn mood(&self, _state: &Self::State) -> u64 {
        0
    }
}

/// Liga um [`Ornament`] ao `canvas` do iced, **guardando o desenho enquanto ele não muda**.
///
/// O pulso de 250 ms remonta a tela inteira. Sem o cache, cada enfeite parado viraria triângulos de
/// novo quatro vezes por segundo — são mais de quarenta na Campanha — para dar o mesmo desenho.
#[derive(Debug)]
struct Drawn<O>(O);

#[derive(Default)]
struct DrawnState<S> {
    inner: S,
    cache: canvas::Cache,
    moving: bool,
    signature: u64,
}

/// O que identifica um desenho parado: os campos do enfeite, escritos pelo `Debug` direto num hash.
fn signature<O: Ornament>(ornament: &O, state: &O::State) -> u64 {
    use std::fmt::Write;
    use std::hash::{DefaultHasher, Hasher};

    struct Ink(DefaultHasher);
    impl Write for Ink {
        fn write_str(&mut self, text: &str) -> std::fmt::Result {
            self.0.write(text.as_bytes());
            Ok(())
        }
    }
    let mut ink = Ink(DefaultHasher::new());
    let _ = write!(ink, "{ornament:?}");
    ink.0.write_u64(ornament.mood(state));
    ink.0.finish()
}

impl<O: Ornament, M> canvas::Program<M> for Drawn<O> {
    type State = DrawnState<O::State>;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<M>> {
        let next = self.0.step(&mut state.inner, event, bounds, cursor);
        if motion::redraw(event).is_some() {
            let signature = signature(&self.0, &state.inner);
            let was_moving = std::mem::replace(&mut state.moving, next != Next::Still);
            // Parou agora, ou mudou parado: o desenho guardado não vale mais.
            if was_moving || state.signature != signature {
                state.cache.clear();
                state.signature = signature;
            }
        }
        match next {
            Next::Still => None,
            Next::Now => Some(canvas::Action::request_redraw()),
            Next::At(at) => Some(canvas::Action::request_redraw_at(at)),
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &iced::Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        // O quadro comum corta na borda da caixa; o brilho de um ponto pequeno sairia quadrado.
        let by = self.0.spill(bounds);
        let area = Rectangle {
            x: -by,
            y: -by,
            width: bounds.width + 2.0 * by,
            height: bounds.height + 2.0 * by,
        };
        // Em movimento o desenho muda a cada quadro: guardar só daria trabalho.
        if state.moving {
            let mut frame = Frame::with_bounds(renderer, area);
            self.0.paint(&state.inner, &mut frame, bounds);
            return vec![frame.into_geometry()];
        }
        vec![state.cache.draw_with_bounds(renderer, area, |frame| self.0.paint(&state.inner, frame, bounds))]
    }
}

/// O relógio do movimento contínuo de um enfeite.
#[derive(Debug, Clone, Copy, Default)]
struct Breath(Option<f32>);

impl Breath {
    /// Um quadro: em movimento anda e pede o próximo; parado fica onde está.
    fn step(&mut self, event: &Event, ambient: Ambient) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        if ambient != Ambient::Live {
            return Next::Still;
        }
        self.0 = Some(motion::seconds(now) + POSE);
        Next::At(now + FRAME)
    }

    fn at(self) -> f32 {
        self.0.unwrap_or(POSE)
    }
}

/// O losango da marca: um quadrado em pé sobre a ponta, com `half` do centro a cada vértice.
fn diamond_path(center: Point, half: f32) -> Path {
    Path::new(|path| {
        path.move_to(Point::new(center.x, center.y - half));
        path.line_to(Point::new(center.x + half, center.y));
        path.line_to(Point::new(center.x, center.y + half));
        path.line_to(Point::new(center.x - half, center.y));
        path.close();
    })
}

/// Desenha um losango cheio direto na tela, para os invólucros que não são `canvas`.
pub fn diamond(renderer: &mut Renderer, center: Point, half: f32, color: Color) {
    let mut frame = Frame::new(renderer, Size::new(half * 2.0, half * 2.0));
    frame.fill(&diamond_path(frame.center(), half), color);
    let geometry = frame.into_geometry();
    renderer.with_translation(Vector::new(center.x - half, center.y - half), |renderer| {
        renderer.draw_geometry(geometry);
    });
}

/// O meio da caixa. (O `center()` de um quadro que transborda conta a sobra, então não serve.)
fn middle(bounds: Rectangle) -> Point {
    Point::new(bounds.width / 2.0, bounds.height / 2.0)
}

/// Um brilho: o iced não tem degradê redondo, então são camadas de círculo somando transparência.
fn glow(frame: &mut Frame, center: Point, radius: f32, color: Color, strength: f32) {
    const LAYERS: u8 = 9;
    // A soma dos pesos 1 + 2 + … + LAYERS. De fora para dentro a camada pesa mais: com pesos iguais a
    // borda do círculo de fora aparece como um disco.
    let total = f32::from(LAYERS) * f32::from(LAYERS + 1) / 2.0;
    for layer in 0..LAYERS {
        let size = radius * f32::from(LAYERS - layer) / f32::from(LAYERS);
        let weight = f32::from(layer + 1) / total;
        frame.fill(&Path::circle(center, size), tk::with_alpha(color, strength * weight));
    }
}

/// Um ponto a `radius` do centro, no ângulo dado (0 = para cima, sentido do relógio).
fn around(center: Point, radius: f32, angle: f32) -> Point {
    Point::new(center.x + radius * angle.sin(), center.y - radius * angle.cos())
}

// ───────────────────────── brasas ─────────────────────────

/// Brasas subindo da borda de baixo. Não aparecem com as animações discretas ou desligadas.
#[derive(Debug)]
struct Embers {
    pace: Pace,
    /// Quanto vale um pixel do desenho.
    unit: f32,
    count: usize,
    /// Onde começa a faixa, de 0 a 1 da largura.
    from: f32,
    /// Altura que a brasa sobe, em pixels do desenho.
    climb: f32,
}

#[derive(Debug, Default)]
struct EmbersState(Breath);

/// Onde a brasa `i` está no instante `t`: posição (0 a 1 na faixa; subida de 0 a 1; desvio) e brilho.
fn ember(i: usize, t: f32) -> (f32, f32, f32, f32) {
    let x = ((i * 37 + 11) % 97) as f32 / 97.0;
    let life = 6.0 + ((i * 7) % 6) as f32;
    let born = ((i * 13) % 11) as f32;
    let phase = ((t + born) / life).fract();
    let shine = if phase < 0.1 {
        0.95 * phase / 0.1
    } else if phase < 0.55 {
        motion::lerp(0.95, 0.6, (phase - 0.1) / 0.45)
    } else {
        motion::lerp(0.6, 0.0, (phase - 0.55) / 0.45)
    };
    // Metade deriva para a direita, metade para a esquerda, com um balanço próprio.
    let side = if i.is_multiple_of(2) { 1.0 } else { -0.65 };
    let drift = side * phase + 0.12 * (t * 1.3 + i as f32).sin();
    (x, phase, drift, shine)
}

impl Ornament for Embers {
    type State = EmbersState;

    fn step(&self, state: &mut EmbersState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        state.0.step(event, self.pace.ambient)
    }

    fn paint(&self, state: &EmbersState, frame: &mut Frame, bounds: Rectangle) {
        if self.pace.ambient == Ambient::Hidden {
            return;
        }
        let t = state.0.at();
        let left = bounds.width * self.from;
        for i in 0..self.count {
            let (x, rise, drift, shine) = ember(i, t);
            if shine <= 0.01 {
                continue;
            }
            let climb = self.climb * if i.is_multiple_of(2) { 1.0 } else { 0.82 };
            let at = Point::new(
                left + (bounds.width - left) * x + drift * 46.0 * self.unit,
                bounds.height - rise * climb * self.unit,
            );
            let radius = (2 + i % 3) as f32 / 2.0 * self.unit;
            glow(frame, at, radius * 4.0, tk::COPPER_GLOW, 0.5 * shine);
            frame.fill(&Path::circle(at, radius), tk::with_alpha(tk::EMBER, shine));
        }
    }
}

/// A camada de brasas, do tamanho de quem a contém. `from` é onde a faixa começa (0 a 1).
pub fn embers<'a, M: 'a>(theme: Theme, pace: Pace, count: usize, from: f32, climb: f32) -> Element<'a, M> {
    Canvas::new(Drawn(Embers { pace, unit: theme.px(1.0), count, from, climb }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ───────────────────────── estandarte ─────────────────────────

/// O estandarte da marca, com o pano ao vento. O desenho é o de `assets/marca/estandarte.svg`.
#[derive(Debug)]
struct Banner {
    pace: Pace,
}

#[derive(Debug, Default)]
struct BannerState(Breath);

/// O tecido rasgado, em pontos do desenho original (caixa de 80×160). As laterais têm vértices no
/// meio do caminho: é por eles que o pano dobra.
const CLOTH: [(f32, f32); 20] = [
    (10.0, 18.0),
    (70.0, 18.0),
    (70.0, 43.0),
    (70.0, 68.0),
    (70.0, 93.0),
    (70.0, 118.0),
    (64.0, 126.0),
    (60.0, 116.0),
    (54.0, 140.0),
    (48.0, 122.0),
    (40.0, 152.0),
    (33.0, 124.0),
    (26.0, 138.0),
    (21.0, 118.0),
    (15.0, 128.0),
    (10.0, 116.0),
    (10.0, 93.0),
    (10.0, 68.0),
    (10.0, 43.0),
    (10.0, 18.0),
];

/// Quanto o pano se desvia na altura `y`: preso em cima, solto embaixo.
fn sway(y: f32, t: f32) -> f32 {
    let loose = ((y - 18.0) / 134.0).clamp(0.0, 1.0);
    let wave = (TAU * t / 6.4 - loose * 1.9).sin() + 0.35 * (TAU * t / 2.9 - loose * 3.1).sin();
    4.2 * loose.powf(1.35) * wave
}

impl Ornament for Banner {
    type State = BannerState;

    fn step(&self, state: &mut BannerState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        state.0.step(event, self.pace.ambient)
    }

    fn paint(&self, state: &BannerState, frame: &mut Frame, bounds: Rectangle) {
        // A caixa do original tem 80 de largura; a sobra de cada lado é por onde o pano balança.
        let scale = bounds.height / 160.0;
        frame.translate(Vector::new((bounds.width - 80.0 * scale) / 2.0, 0.0));
        frame.scale(scale);

        let shift = |y: f32| match self.pace.ambient {
            Ambient::Hidden => 0.0,
            Ambient::Frozen | Ambient::Live => sway(y, state.0.at()),
        };

        let cloth = Path::new(|path| {
            for (i, (x, y)) in CLOTH.into_iter().enumerate() {
                let at = Point::new(x + shift(y), y);
                if i == 0 {
                    path.move_to(at);
                } else {
                    path.line_to(at);
                }
            }
            path.close();
        });
        let dye = gradient::Linear::new(Point::new(40.0, 18.0), Point::new(40.0, 152.0))
            .add_stop(0.0, tk::CLOTH_TOP)
            .add_stop(0.6, tk::CLOTH_MID)
            .add_stop(1.0, tk::CLOTH_END);
        frame.fill(&cloth, dye);
        frame.stroke(&cloth, Stroke::default().with_color(tk::CLOTH_EDGE).with_width(0.8));

        // A dobra de luz que corre pelo pano e a sombra embaixo da haste.
        let fold = Path::new(|path| {
            for (i, y) in [30.0, 60.0, 90.0, 114.0].into_iter().enumerate() {
                let x = 25.0 + shift(y) * 1.7;
                if i == 0 {
                    path.move_to(Point::new(x, y));
                } else {
                    path.line_to(Point::new(x, y));
                }
            }
        });
        frame.stroke(
            &fold,
            Stroke::default().with_color(tk::with_alpha(tk::ROSE, 0.06)).with_width(9.0),
        );
        frame.fill_rectangle(
            Point::new(10.0, 18.0),
            Size::new(60.0, 12.0),
            tk::with_alpha(Color::BLACK, 0.25),
        );

        // A rosa-dos-ventos, que vai com o pano.
        let center = Point::new(40.0 + shift(66.0), 66.0);
        let line = |alpha: f32| {
            Stroke::default().with_color(tk::with_alpha(tk::ROSE, alpha)).with_width(1.1)
        };
        frame.stroke(&Path::circle(center, 17.0), line(0.75));
        frame.stroke(&Path::circle(center, 9.0), line(0.5));
        for quarter in 0..4u8 {
            let angle = f32::from(quarter) * PI / 2.0;
            let blade = Path::new(|path| {
                path.move_to(around(center, 27.0, angle));
                path.line_to(around(center, 5.66, angle + FRAC_PI_4));
                path.line_to(center);
                path.line_to(around(center, 5.66, angle - FRAC_PI_4));
                path.close();
            });
            frame.fill(&blade, tk::with_alpha(tk::ROSE, 0.25));
            frame.stroke(&blade, line(1.0));
            if quarter < 2 {
                let cross = Path::line(
                    around(center, 17.0, angle + FRAC_PI_4),
                    around(center, 17.0, angle + FRAC_PI_4 + PI),
                );
                frame.stroke(&cross, line(0.55));
            }
        }

        // A haste, que não se mexe: é ela que segura o pano.
        let metal = || {
            gradient::Linear::new(Point::new(6.0, 16.0), Point::new(74.0, 16.0))
                .add_stop(0.0, tk::ROD_DARK)
                .add_stop(0.5, tk::ROD_LIGHT)
                .add_stop(1.0, tk::ROD_DARK)
        };
        frame.fill(&Path::rounded_rectangle(Point::new(6.0, 14.0), Size::new(68.0, 4.0), 2.0.into()), metal());
        let spear = Path::new(|path| {
            path.move_to(Point::new(40.0, 2.0));
            path.line_to(Point::new(36.0, 10.0));
            path.line_to(Point::new(40.0, 8.0));
            path.line_to(Point::new(44.0, 10.0));
            path.close();
        });
        frame.fill(&spear, tk::ROD_LIGHT);
        for x in [6.0, 74.0] {
            frame.fill(&Path::circle(Point::new(x, 16.0), 3.2), tk::ROD_KNOB);
        }
    }
}

/// O estandarte. A caixa é mais larga que o pano (72 contra 52) para ele balançar sem ser cortado.
pub fn banner<'a, M: 'a>(theme: Theme, pace: Pace) -> Element<'a, M> {
    Canvas::new(Drawn(Banner { pace }))
        .width(Length::Fixed(theme.px(72.0)))
        .height(Length::Fixed(theme.px(104.0)))
        .into()
}

// ───────────────────────── selo ─────────────────────────

/// O selo rúnico das abas que ainda não existem: anéis que giram devagar e metal derretido correndo
/// por eles. Trocar de aba acende o anel do meio.
#[derive(Debug)]
struct Seal {
    pace: Pace,
    key: u64,
    unit: f32,
}

#[derive(Debug, Default)]
struct SealState {
    breath: Breath,
    flash: Clock,
}

/// Um arco que começa forte e some para trás: o metal correndo pelo anel.
fn molten(frame: &mut Frame, center: Point, radius: f32, head: f32, length: f32, width: f32) {
    const PIECES: u8 = 28;
    for piece in 0..PIECES {
        let back = f32::from(piece) / f32::from(PIECES);
        let step = length / f32::from(PIECES);
        let end = head - length * back - PI / 2.0;
        // Pedaço encostado em pedaço: com sobra, a transparência somaria e a emenda viraria um ponto.
        let start = end - step;
        let (from, to) = if step >= 0.0 { (start, end) } else { (end, start) };
        let arc = Path::new(|path| {
            path.arc(canvas::path::Arc {
                center,
                radius,
                start_angle: Radians(from),
                end_angle: Radians(to),
            });
        });
        let heat = (1.0 - back).powi(2);
        let color = tk::with_alpha(motion::mix(tk::COPPER, tk::EMBER, heat), heat);
        frame.stroke(&arc, Stroke::default().with_color(color).with_width(width));
    }
}

impl Ornament for Seal {
    type State = SealState;

    fn step(&self, state: &mut SealState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        let flashing = state.flash.tick(self.key, now, motion::COOL, self.pace.events, First::Plays);
        let next = state.breath.step(event, self.pace.ambient);
        if flashing {
            Next::Now
        } else {
            next
        }
    }

    fn paint(&self, state: &SealState, frame: &mut Frame, bounds: Rectangle) {
        // O desenho tem 720 de lado; o centro fica à direita, com a borda saindo um pouco da janela.
        let scale = self.unit;
        frame.translate(Vector::new(bounds.width - 320.0 * scale, bounds.height / 2.0));
        frame.scale(scale);

        let t = state.breath.at();
        let turn = |seconds: f32| if self.pace.ambient == Ambient::Hidden { 0.0 } else { TAU * t / seconds };
        let center = Point::ORIGIN;
        let ink = |color: Color, width: f32| Stroke::default().with_color(color).with_width(width);

        // Os anéis parados.
        for (radius, color, width) in [
            (345.0, tk::LINE_2, 1.0),
            (330.0, tk::LINE, 10.0),
            (315.0, tk::LINE_2, 1.0),
            (220.0, tk::LINE_2, 1.0),
            (130.0, tk::COPPER_DIM, 1.0),
            (122.0, tk::LINE_2, 1.0),
        ] {
            frame.stroke(&Path::circle(center, radius), ink(color, width));
        }

        // O anel de fora: a estrela e os oito losangos.
        let slow = turn(140.0);
        for i in 0..8u8 {
            let angle = slow + f32::from(i) * FRAC_PI_4;
            let chord = Path::line(around(center, 285.0, angle), around(center, 285.0, angle + 3.0 * FRAC_PI_4));
            frame.stroke(&chord, ink(tk::LINE, 1.0));
        }
        for i in 0..8u8 {
            let angle = slow + f32::from(i) * FRAC_PI_4;
            let mark = diamond_path(around(center, 300.0, angle), if i.is_multiple_of(2) { 14.0 } else { 10.0 });
            frame.fill(&mark, tk::BG);
            frame.stroke(&mark, ink(tk::COPPER_DIM, 1.2));
        }

        // O anel de dentro, ao contrário: as marcas e as quatro lâminas.
        let back = -turn(90.0);
        for i in 0..48u8 {
            let angle = back + f32::from(i) * TAU / 48.0;
            let tick = Path::line(around(center, 200.0, angle), around(center, 210.0, angle));
            frame.stroke(&tick, ink(tk::with_alpha(tk::COPPER_DIM, 0.75), 2.0));
        }
        for i in 0..4u8 {
            let angle = back + f32::from(i) * PI / 2.0;
            let blade = Path::new(|path| {
                path.move_to(around(center, 220.0, angle));
                path.line_to(around(center, 208.0, angle + 0.029));
                path.line_to(around(center, 130.0, angle));
                path.line_to(around(center, 208.0, angle - 0.029));
                path.close();
            });
            frame.fill(&blade, tk::with_alpha(tk::COPPER_DIM, 0.25));
            frame.stroke(&blade, ink(tk::COPPER_DIM, 1.0));
        }

        // O metal derretido, um anel em cada sentido.
        if self.pace.ambient != Ambient::Hidden {
            molten(frame, center, 330.0, turn(11.0), 1.05, 2.5);
            molten(frame, center, 220.0, -turn(8.0), -0.7, 2.0);
        }

        // O anel do meio, que acende quando a aba troca e esfria até o cobre.
        let cooled = state.flash.progress(std::time::Duration::ZERO, motion::COOL);
        let heat = 1.0 - cooled;
        if heat > 0.001 {
            for (width, alpha) in [(26.0, 0.05), (14.0, 0.09), (6.0, 0.18)] {
                let halo = ink(tk::with_alpha(tk::COPPER_GLOW, alpha * heat), width);
                frame.stroke(&Path::circle(center, 130.0), halo);
            }
        }
        let ring = motion::cooling(cooled, tk::COPPER_DIM);
        frame.stroke(&Path::circle(center, 130.0), ink(ring, 2.0));
    }
}

/// O selo, do tamanho de quem o contém, encostado na direita. `key` muda quando a aba muda.
pub fn seal<'a, M: 'a>(theme: Theme, pace: Pace, key: u64) -> Element<'a, M> {
    Canvas::new(Drawn(Seal { pace, key, unit: theme.px(1.0) }))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

// ───────────────────────── o fio com o losango ─────────────────────────

/// O fio de cobre com o losango, que se desenha da esquerda para a direita.
#[derive(Debug)]
struct Wire {
    pace: Pace,
    key: u64,
    unit: f32,
}

#[derive(Debug, Default)]
struct WireState(Clock);

impl Ornament for Wire {
    type State = WireState;

    fn step(&self, state: &mut WireState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        Next::now_if(state.0.tick(self.key, now, motion::WIRE, self.pace.events, First::Plays))
    }

    fn paint(&self, state: &WireState, frame: &mut Frame, bounds: Rectangle) {
        let grown = motion::glide(state.0.progress(std::time::Duration::ZERO, motion::WIRE));
        frame.scale_nonuniform(Vector::new(grown.max(0.001), 1.0));

        // Um terço de fio, o losango, e dois terços sumindo — a régua da marca.
        let half = 4.5 * self.unit;
        let gap = 8.0 * self.unit;
        let middle = bounds.height / 2.0;
        let knot = (bounds.width - 2.0 * (half + gap)) / 3.0;
        let after = knot + 2.0 * (half + gap);
        let thin = Size::new(knot, 1.0);
        frame.fill_rectangle(Point::new(0.0, middle - 0.5), thin, tk::COPPER);
        frame.stroke(
            &diamond_path(Point::new(knot + gap + half, middle), half),
            Stroke::default().with_color(tk::COPPER).with_width(1.0),
        );
        let fade = gradient::Linear::new(Point::new(after, middle), Point::new(bounds.width, middle))
            .add_stop(0.0, tk::COPPER)
            .add_stop(1.0, tk::with_alpha(tk::COPPER, 0.0));
        frame.fill_rectangle(Point::new(after, middle - 0.5), Size::new(bounds.width - after, 1.0), fade);
    }
}

/// O fio com o losango, na largura do desenho. `key` muda quando o título que ele sublinha muda.
pub fn wire<'a, M: 'a>(theme: Theme, pace: Pace, key: u64, width: f32) -> Element<'a, M> {
    Canvas::new(Drawn(Wire { pace, key, unit: theme.px(1.0) }))
        .width(Length::Fixed(theme.px(width)))
        .height(Length::Fixed(theme.px(11.0)))
        .into()
}

// ───────────────────────── o ponto de estado ─────────────────────────

/// A bolinha verde da barra de estado, que respira enquanto o log está sendo lido.
#[derive(Debug)]
struct Pulse {
    pace: Pace,
    color: Color,
    lit: bool,
    unit: f32,
}

#[derive(Debug, Default)]
struct PulseState(Breath);

impl Ornament for Pulse {
    type State = PulseState;

    fn step(&self, state: &mut PulseState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        if self.lit {
            state.0.step(event, self.pace.ambient)
        } else {
            Next::Still
        }
    }

    fn spill(&self, _bounds: Rectangle) -> f32 {
        8.0 * self.unit
    }

    fn paint(&self, state: &PulseState, frame: &mut Frame, bounds: Rectangle) {
        let center = middle(bounds);
        if self.lit {
            let beat = match self.pace.ambient {
                Ambient::Hidden => 0.5,
                Ambient::Frozen | Ambient::Live => 0.5 + 0.5 * (TAU * state.0.at() / 3.2).sin(),
            };
            let reach = motion::lerp(6.0, 10.0, beat) * self.unit;
            glow(frame, center, reach, self.color, motion::lerp(0.35, 0.7, beat));
        }
        frame.fill(&Path::circle(center, 4.0 * self.unit), self.color);
    }
}

/// O ponto de estado: aceso respira, apagado é só a bolinha.
pub fn pulse<'a, M: 'a>(theme: Theme, pace: Pace, color: Color, lit: bool) -> Element<'a, M> {
    Canvas::new(Drawn(Pulse { pace, color, lit, unit: theme.px(1.0) }))
        .width(Length::Fixed(theme.px(10.0)))
        .height(Length::Fixed(theme.px(20.0)))
        .into()
}

// ───────────────────────── o losango aceso ─────────────────────────

/// O losango da marca aceso: o sinal de novidade (a versão nova, na faixa de aviso e no selo do cabeçalho). Respira
/// como o ponto de estado; com as animações discretas ou desligadas fica aceso, parado.
#[derive(Debug)]
struct Gem {
    pace: Pace,
    color: Color,
    half: f32,
}

#[derive(Debug, Default)]
struct GemState(Breath);

impl Ornament for Gem {
    type State = GemState;

    fn step(&self, state: &mut GemState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        state.0.step(event, self.pace.ambient)
    }

    fn spill(&self, _bounds: Rectangle) -> f32 {
        1.6 * self.half
    }

    fn paint(&self, state: &GemState, frame: &mut Frame, bounds: Rectangle) {
        let center = middle(bounds);
        let beat = match self.pace.ambient {
            Ambient::Hidden => 0.5,
            Ambient::Frozen | Ambient::Live => 0.5 + 0.5 * (TAU * state.0.at() / 3.2).sin(),
        };
        let reach = motion::lerp(1.6, 2.4, beat) * self.half;
        glow(frame, center, reach, self.color, motion::lerp(0.35, 0.7, beat));
        frame.fill(&diamond_path(center, self.half), self.color);
    }
}

/// O losango aceso, com `half` (em pixels do desenho) do centro a cada ponta.
pub fn gem<'a, M: 'a>(theme: Theme, pace: Pace, color: Color, half: f32) -> Element<'a, M> {
    let half = theme.px(half);
    Canvas::new(Drawn(Gem { pace, color, half }))
        .width(Length::Fixed(half * 2.0))
        .height(Length::Fixed(half * 2.0))
        .into()
}

// ───────────────────────── a chave liga/desliga ─────────────────────────

/// O interruptor: trilho em pílula e o losango da marca como pino, que rola e acende.
#[derive(Debug)]
struct Toggle {
    on: bool,
    pace: Pace,
}

#[derive(Debug, Default)]
struct ToggleState {
    clock: Clock,
    hover: bool,
}

impl Ornament for Toggle {
    type State = ToggleState;

    fn step(&self, state: &mut ToggleState, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Next {
        let hover = cursor.is_over(bounds);
        let changed = std::mem::replace(&mut state.hover, hover) != hover;
        let Some(now) = motion::redraw(event) else {
            return Next::now_if(changed);
        };
        let key = u64::from(self.on);
        Next::now_if(state.clock.tick(key, now, motion::VEIN, self.pace.events, First::Waits))
    }

    fn spill(&self, bounds: Rectangle) -> f32 {
        bounds.height / 2.0
    }

    fn mood(&self, state: &ToggleState) -> u64 {
        u64::from(state.hover)
    }

    fn paint(&self, state: &ToggleState, frame: &mut Frame, bounds: Rectangle) {
        let moved = motion::glide(state.clock.progress(std::time::Duration::ZERO, motion::TOGGLE));
        // Onde o pino está entre desligado (0) e ligado (1).
        let at = if self.on { moved } else { 1.0 - moved };

        let height = bounds.height;
        let pill = Path::rounded_rectangle(
            Point::new(0.5, 0.5),
            Size::new(bounds.width - 1.0, height - 1.0),
            (height / 2.0).into(),
        );
        frame.fill(&pill, motion::mix(tk::PANEL, tk::FORGE_TOP, at));
        let rest = if state.hover { tk::COPPER_DIM } else { tk::LINE_2 };
        let border = motion::mix(rest, tk::COPPER, at);
        frame.stroke(&pill, Stroke::default().with_color(border).with_width(1.0));

        let margin = height * 0.58;
        let center = Point::new(motion::lerp(margin, bounds.width - margin, at), height / 2.0);
        if at > 0.01 {
            glow(frame, center, height * 0.95, tk::COPPER_GLOW, 0.42 * at);
        }
        let heat = if self.on { state.clock.progress(std::time::Duration::ZERO, motion::VEIN) } else { 1.0 };
        let hot = motion::cooling(heat, tk::COPPER_2);
        let half = height * 0.36;
        frame.with_save(|frame| {
            frame.translate(Vector::new(center.x, center.y));
            // Um quarto de volta enquanto atravessa: o losango termina em pé nos dois lados.
            frame.rotate(Radians(at * PI / 2.0));
            let off = if state.hover { tk::TEXT } else { tk::MUTED };
            frame.fill(&diamond_path(Point::ORIGIN, half), motion::mix(off, hot, at));
        });
    }
}

/// O desenho do interruptor. O clique é de quem o contém: a linha inteira liga e desliga.
pub fn toggle<'a, M: 'a>(theme: Theme, pace: Pace, on: bool) -> Element<'a, M> {
    Canvas::new(Drawn(Toggle { on, pace }))
        .width(Length::Fixed(theme.px(56.0)))
        .height(Length::Fixed(theme.px(24.0)))
        .into()
}

// ───────────────────────── o veio do botão principal ─────────────────────────

/// O veio de metal que corre na borda de baixo do botão principal quando o mouse entra.
#[derive(Debug)]
struct Vein {
    pace: Pace,
}

#[derive(Debug, Default)]
struct VeinState {
    over: bool,
    start: Option<Instant>,
    now: Option<Instant>,
}

impl Ornament for Vein {
    type State = VeinState;

    fn step(&self, state: &mut VeinState, event: &Event, bounds: Rectangle, cursor: mouse::Cursor) -> Next {
        let over = cursor.is_over(bounds);
        let entered = over && !std::mem::replace(&mut state.over, over);
        if entered && self.pace.events {
            let at = Instant::now();
            state.start = Some(at);
            state.now = Some(at);
        }
        let Some(now) = motion::redraw(event) else {
            return Next::now_if(entered);
        };
        state.now = Some(now);
        let running = state.start.is_some_and(|start| now.saturating_duration_since(start) < motion::VEIN);
        if !running {
            state.start = None;
        }
        Next::now_if(running)
    }

    fn paint(&self, state: &VeinState, frame: &mut Frame, bounds: Rectangle) {
        let (Some(start), Some(now)) = (state.start, state.now) else { return };
        let t = now.saturating_duration_since(start).as_secs_f32() / motion::VEIN.as_secs_f32();
        streak(frame, bounds.size(), bounds.height - 2.0, 2.0, motion::glide(t), t);
    }
}

/// Um clarão que atravessa uma faixa da esquerda para a direita, aparecendo e sumindo nas pontas.
/// `at` é onde ele está (0 a 1) e `t` em que ponto do acontecimento estamos.
fn streak(frame: &mut Frame, size: Size, y: f32, height: f32, at: f32, t: f32) {
    let alpha = (t / 0.15).min(1.0) * ((1.0 - t) / 0.2).clamp(0.0, 1.0);
    let head = size.width * motion::lerp(-0.1, 1.5, at);
    let tail = head - size.width * 0.55;
    let (from, to) = (tail.clamp(0.0, size.width), head.clamp(0.0, size.width));
    if to - from < 0.5 || alpha <= 0.0 {
        return;
    }
    let clear = tk::with_alpha(tk::EMBER, 0.0);
    let fire = gradient::Linear::new(Point::new(tail, y), Point::new(head, y))
        .add_stop(0.0, clear)
        .add_stop(0.6, tk::with_alpha(tk::EMBER, alpha))
        .add_stop(1.0, clear);
    frame.fill_rectangle(Point::new(from, y), Size::new(to - from, height), fire);
}

/// A camada do veio, por cima do botão principal.
pub fn vein<'a, M: 'a>(pace: Pace) -> Element<'a, M> {
    Canvas::new(Drawn(Vein { pace })).width(Length::Fill).height(Length::Fill).into()
}

// ───────────────────────── os acontecimentos do HUD ─────────────────────────

/// O fio do topo do HUD. Área nova: um clarão de brasa atravessa a borda, uma vez.
#[derive(Debug)]
struct Sweep {
    pace: Pace,
    key: u64,
}

#[derive(Debug, Default)]
struct SweepState(Clock);

impl Ornament for Sweep {
    type State = SweepState;

    fn step(&self, state: &mut SweepState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        Next::now_if(state.0.tick(self.key, now, motion::SWEEP, self.pace.events, First::Waits))
    }

    fn paint(&self, state: &SweepState, frame: &mut Frame, bounds: Rectangle) {
        let clear = tk::with_alpha(tk::COPPER_DIM, 0.0);
        let cold = gradient::Linear::new(Point::ORIGIN, Point::new(bounds.width, 0.0))
            .add_stop(0.0, clear)
            .add_stop(0.2, tk::COPPER_DIM)
            .add_stop(0.8, tk::COPPER_DIM)
            .add_stop(1.0, clear);
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), cold);
        if state.0.running() {
            let t = state.0.progress(std::time::Duration::ZERO, motion::SWEEP);
            streak(frame, bounds.size(), 0.0, bounds.height, motion::glide(t), t);
        }
    }
}

/// O fio do topo, em toda a largura. `key` muda quando a área muda.
pub fn sweep<'a, M: 'a>(pace: Pace, key: u64, height: f32) -> Element<'a, M> {
    Canvas::new(Drawn(Sweep { pace, key })).width(Length::Fill).height(Length::Fixed(height)).into()
}

/// O losango do objetivo no HUD. Etapa nova: acende, solta faíscas e esfria.
#[derive(Debug)]
struct Node {
    pace: Pace,
    key: u64,
}

#[derive(Debug, Default)]
struct NodeState(Clock);

impl Ornament for Node {
    type State = NodeState;

    fn step(&self, state: &mut NodeState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        Next::now_if(state.0.tick(self.key, now, motion::COOL, self.pace.events, First::Waits))
    }

    fn spill(&self, bounds: Rectangle) -> f32 {
        bounds.width.min(bounds.height)
    }

    fn paint(&self, state: &NodeState, frame: &mut Frame, bounds: Rectangle) {
        let side = bounds.width.min(bounds.height);
        let center = middle(bounds);
        let cooled = state.0.progress(std::time::Duration::ZERO, motion::COOL);
        let heat = 1.0 - cooled;

        if state.0.running() {
            glow(frame, center, side * 0.95, tk::COPPER_GLOW, 0.7 * heat);
        }
        let shape = diamond_path(center, side * 0.49);
        frame.fill(&shape, motion::mix(tk::FORGE_BOTTOM, tk::EMBER, heat * heat));
        let edge = motion::cooling(cooled, tk::COPPER);
        frame.stroke(
            &shape,
            Stroke::default().with_color(edge).with_width(1.0).with_line_join(canvas::LineJoin::Round),
        );

        if state.0.running() {
            for i in 0..10u8 {
                let angle = f32::from(i) * TAU / 10.0 + f32::from(i % 3) * 0.16;
                let life = motion::SPARK.mul_f32(0.6 + 0.13 * f32::from(i % 4));
                let t = state.0.progress(std::time::Duration::ZERO, life);
                if t >= 1.0 {
                    continue;
                }
                let head = side * motion::lerp(0.3, 1.15, motion::settle(t));
                let spark = Path::line(
                    around(center, head - side * 0.2 * (1.0 - t), angle),
                    around(center, head, angle),
                );
                frame.stroke(
                    &spark,
                    Stroke::default().with_color(tk::with_alpha(tk::EMBER, 1.0 - t)).with_width(1.6),
                );
            }
        }
    }
}

/// O losango do objetivo, do lado pedido. `key` muda quando a etapa muda.
pub fn node<'a, M: 'a>(pace: Pace, key: u64, side: f32) -> Element<'a, M> {
    Canvas::new(Drawn(Node { pace, key })).width(Length::Fixed(side)).height(Length::Fixed(side)).into()
}

/// A moldura do HUD com o alarme tocando: três batidas e fica acesa.
#[derive(Debug)]
struct Alarm {
    pace: Pace,
    ringing: bool,
}

#[derive(Debug, Default)]
struct AlarmState(Clock);

/// O brilho da moldura ao longo das três batidas (0 a 1). No fim ela fica acesa, sem piscar.
fn beat(t: f32) -> f32 {
    if t >= 1.0 {
        0.3
    } else {
        ((t * 3.0).fract() * PI).sin().powi(2).max(0.15)
    }
}

impl Ornament for Alarm {
    type State = AlarmState;

    fn step(&self, state: &mut AlarmState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        let plays = self.pace.events && self.ringing;
        Next::now_if(state.0.tick(u64::from(self.ringing), now, motion::ALARM, plays, First::Plays))
    }

    fn paint(&self, state: &AlarmState, frame: &mut Frame, bounds: Rectangle) {
        if !self.ringing {
            return;
        }
        let light = beat(state.0.progress(std::time::Duration::ZERO, motion::ALARM));
        // A janela acaba na borda do HUD, então o brilho vai para dentro, em camadas.
        for ring in 0..8u8 {
            let inset = 0.5 + f32::from(ring);
            let frame_path = Path::rounded_rectangle(
                Point::new(inset, inset),
                Size::new(bounds.width - 2.0 * inset, bounds.height - 2.0 * inset),
                (tk::RADIUS - inset).max(1.0).into(),
            );
            let fade = 1.0 - f32::from(ring) / 8.0;
            let alpha = if ring == 0 { 1.0 } else { 0.4 * light * fade * fade };
            frame.stroke(
                &frame_path,
                Stroke::default().with_color(tk::with_alpha(tk::WARN, alpha)).with_width(1.0),
            );
        }
    }
}

/// A moldura do alarme, por cima do HUD inteiro.
pub fn alarm<'a, M: 'a>(pace: Pace, ringing: bool) -> Element<'a, M> {
    Canvas::new(Drawn(Alarm { pace, ringing })).width(Length::Fill).height(Length::Fill).into()
}

// ───────────────────────── o anel do tempo que falta ─────────────────────────

/// O anel de um alarme em Ferramentas › Alarmes (desde 11/12/2026): o trilho apagado e, por cima, o arco do tempo que
/// falta, que encolhe no sentido do relógio a partir do alto. Não anda sozinho: muda quando a tela é desenhada de novo,
/// a cada segundo do relógio da raiz.
#[derive(Debug)]
struct Ring {
    /// Quanto falta, de 0 a 1.
    left: f32,
    color: Color,
    unit: f32,
}

#[derive(Debug, Default)]
struct RingState;

impl Ornament for Ring {
    type State = RingState;

    fn step(&self, _state: &mut RingState, _event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        Next::Still
    }

    fn paint(&self, _state: &RingState, frame: &mut Frame, bounds: Rectangle) {
        let center = middle(bounds);
        let width = 5.0 * self.unit;
        let radius = ((bounds.width.min(bounds.height) - width) / 2.0).max(1.0);
        let track = Stroke::default().with_color(tk::with_alpha(Color::WHITE, 0.06)).with_width(width);
        frame.stroke(&Path::circle(center, radius), track);
        let left = self.left.clamp(0.0, 1.0);
        if left > 0.0 {
            let top = -PI / 2.0;
            let arc = Path::new(|path| {
                path.arc(canvas::path::Arc {
                    center,
                    radius,
                    start_angle: Radians(top),
                    end_angle: Radians(top + TAU * left),
                });
            });
            let lit = Stroke::default().with_color(self.color).with_width(width).with_line_cap(canvas::LineCap::Round);
            frame.stroke(&arc, lit);
        }
    }
}

/// O anel de um alarme, de lado `side` (medida do desenho): `left` é quanto falta, de 0 a 1.
pub fn ring<'a, M: 'a>(theme: Theme, side: f32, left: f32, color: Color) -> Element<'a, M> {
    let side = theme.px(side);
    Canvas::new(Drawn(Ring { left, color, unit: theme.px(1.0) }))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .into()
}

// ───────────────────────── Campanha: a corrente da rota ─────────────────────────

/// Em que pé está uma etapa da rota. A ordem importa: é por ela que se sabe se foi adiante.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Link {
    /// Ainda vem.
    Ahead,
    /// É a de agora.
    Here,
    /// Já foi.
    Done,
}

/// Um elo da corrente: o losango da etapa e o fio que o liga ao de cima e ao de baixo. O fio já
/// percorrido está quente; a etapa que acaba de ser concluída solta faíscas.
#[derive(Debug)]
struct Chain {
    pace: Pace,
    link: Link,
    first: bool,
    last: bool,
    unit: f32,
}

#[derive(Debug, Default)]
struct ChainState {
    /// Como a etapa estava, e como estava antes disso.
    link: Option<Link>,
    from: Option<Link>,
    clock: Clock,
    breath: Breath,
}

/// Quanto de cada metade do fio está quente: a de cima e a de baixo, de 0 a 1.
fn heat(link: Link) -> (f32, f32) {
    match link {
        Link::Ahead => (0.0, 0.0),
        Link::Here => (1.0, 0.0),
        Link::Done => (1.0, 1.0),
    }
}

impl Ornament for Chain {
    type State = ChainState;

    fn step(&self, state: &mut ChainState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        if state.link != Some(self.link) {
            state.from = state.link;
            state.link = Some(self.link);
        }
        // Voltar uma etapa não é acontecimento: o fio esfria sem cerimônia.
        let forward = state.from.is_some_and(|from| self.link > from);
        let plays = self.pace.events && forward;
        let running = state.clock.tick(self.link as u64, now, motion::COOL, plays, First::Waits);
        // Só o elo de agora tem movimento contínuo (o anel); os outros vinte não pedem quadro.
        let ring = if self.link == Link::Here { state.breath.step(event, self.pace.ambient) } else { Next::Still };
        if running {
            Next::Now
        } else {
            ring
        }
    }

    fn spill(&self, _bounds: Rectangle) -> f32 {
        26.0 * self.unit
    }

    fn paint(&self, state: &ChainState, frame: &mut Frame, bounds: Rectangle) {
        let center = middle(bounds);
        let zero = std::time::Duration::ZERO;
        let running = state.clock.running();
        let cooled = state.clock.progress(zero, motion::COOL);

        // ── o fio ──
        let thick = 2.0 * self.unit;
        let (mut top, mut bottom) = heat(self.link);
        if running {
            let (from_top, from_bottom) = heat(state.from.unwrap_or(self.link));
            // O calor desce: primeiro sai do elo concluído, depois chega ao de agora.
            let wait = if self.link == Link::Here { motion::SLIDE / 2 } else { zero };
            let t = motion::glide(state.clock.progress(wait, motion::SLIDE));
            top = motion::lerp(from_top, top, t);
            bottom = motion::lerp(from_bottom, bottom, t);
        }
        let mut wire = |y: f32, length: f32, filled: f32, from: Color, to: Color| {
            let left = center.x - thick / 2.0;
            frame.fill_rectangle(Point::new(left, y), Size::new(thick, length), tk::LINE);
            if filled > 0.001 {
                let hot = gradient::Linear::new(Point::new(left, y), Point::new(left, y + length))
                    .add_stop(0.0, from)
                    .add_stop(1.0, to);
                frame.fill_rectangle(Point::new(left, y), Size::new(thick, length * filled), hot);
            }
        };
        let warm = motion::mix(tk::COPPER, tk::EMBER, if running { 1.0 - cooled } else { 0.0 });
        if !self.first {
            wire(0.0, center.y, top, tk::COPPER_DIM, warm);
        }
        if !self.last {
            wire(center.y, bounds.height - center.y, bottom, warm, tk::COPPER_DIM);
        }

        // ── o losango ──
        let half = 17.0 * self.unit;
        if self.link == Link::Here {
            glow(frame, center, half * 1.6, tk::COPPER_GLOW, 0.4);
            if self.pace.ambient != Ambient::Hidden {
                let t = (state.breath.at() / 2.6).fract();
                let ring = diamond_path(center, half * motion::lerp(0.9, 1.75, t));
                let ink = tk::with_alpha(tk::EMBER, 0.7 * (1.0 - t));
                frame.stroke(&ring, Stroke::default().with_color(ink).with_width(1.0));
            }
        }
        let flash = if running { (1.0 - cooled).powi(2) } else { 0.0 };
        if flash > 0.01 {
            glow(frame, center, half * 2.0, tk::COPPER_GLOW, 0.8 * flash);
        }
        let (fill, edge) = match self.link {
            Link::Ahead => (tk::PANEL, tk::LINE_2),
            Link::Here => (tk::FORGE_TOP, tk::EMBER),
            Link::Done => (tk::FORGE_BOTTOM, tk::COPPER_DIM),
        };
        let shape = diamond_path(center, half);
        frame.fill(&shape, motion::mix(fill, tk::EMBER, flash * 0.8));
        frame.stroke(
            &shape,
            Stroke::default().with_color(edge).with_width(1.0).with_line_join(canvas::LineJoin::Round),
        );

        // ── as faíscas, só de quem era a etapa de agora e foi concluída ──
        if running && self.link == Link::Done && state.from == Some(Link::Here) {
            for i in 0..10u8 {
                let angle = f32::from(i) * TAU / 10.0 + f32::from(i % 3) * 0.16;
                let life = motion::SPARK.mul_f32(0.6 + 0.13 * f32::from(i % 4));
                let t = state.clock.progress(zero, life);
                if t >= 1.0 {
                    continue;
                }
                let head = half * motion::lerp(0.6, 2.3, motion::settle(t));
                let spark = Path::line(
                    around(center, head - half * 0.4 * (1.0 - t), angle),
                    around(center, head, angle),
                );
                let ink = tk::with_alpha(tk::EMBER, 1.0 - t);
                frame.stroke(&spark, Stroke::default().with_color(ink).with_width(1.6));
            }
        }
    }
}

/// Um elo da corrente da rota, na altura da linha. O ícone do tipo de etapa vai por cima, por quem usa.
pub fn chain<'a, M: 'a>(theme: Theme, pace: Pace, link: Link, first: bool, last: bool) -> Element<'a, M> {
    Canvas::new(Drawn(Chain { pace, link, first, last, unit: theme.px(1.0) }))
        .width(Length::Fixed(theme.px(34.0)))
        .height(Length::Fixed(theme.px(56.0)))
        .into()
}

// ───────────────────────── Campanha: o lingote do ato ─────────────────────────

/// Quanto do ato já foi: um fio de metal que enche, com o losango na ponta.
#[derive(Debug)]
struct Ingot {
    pace: Pace,
    /// De 0 a 1.
    done: f32,
    current: bool,
    unit: f32,
}

#[derive(Debug, Default)]
struct IngotState {
    clock: Clock,
    from: f32,
    shown: f32,
    started: bool,
}

impl Ornament for Ingot {
    type State = IngotState;

    fn step(&self, state: &mut IngotState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        let Some(now) = motion::redraw(event) else { return Next::Still };
        // A chave é em milésimos: o bastante para cada etapa mudar o número.
        let key = (self.done * 1000.0).round() as u64;
        let before = state.shown;
        let was_running = state.clock.running();
        let running = state.clock.tick(key, now, motion::RISE, self.pace.events, First::Waits);
        if running && !was_running {
            state.from = before;
        }
        state.started = true;
        let t = motion::glide(state.clock.progress(std::time::Duration::ZERO, motion::RISE));
        state.shown = if running { motion::lerp(state.from, self.done, t) } else { self.done };
        Next::now_if(running)
    }

    fn spill(&self, _bounds: Rectangle) -> f32 {
        6.0 * self.unit
    }

    fn paint(&self, state: &IngotState, frame: &mut Frame, bounds: Rectangle) {
        let thick = 3.0 * self.unit;
        let y = (bounds.height - thick) / 2.0;
        let shown = if state.started { state.shown } else { self.done }.clamp(0.0, 1.0);
        frame.fill_rectangle(Point::new(0.0, y), Size::new(bounds.width, thick), tk::LINE);
        let end = bounds.width * shown;
        if end > 0.5 {
            let metal = gradient::Linear::new(Point::new(0.0, y), Point::new(end, y))
                .add_stop(0.0, tk::COPPER_DIM)
                .add_stop(1.0, tk::COPPER_2);
            frame.fill_rectangle(Point::new(0.0, y), Size::new(end, thick), metal);
        }
        let tip = if self.current || shown > 0.0 { tk::COPPER_2 } else { tk::LINE_2 };
        frame.fill(&diamond_path(Point::new(end, bounds.height / 2.0), 5.0 * self.unit), tip);
    }
}

/// O progresso de um ato, na largura de quem o contém. `done` vai de 0 a 1.
pub fn ingot<'a, M: 'a>(theme: Theme, pace: Pace, done: f32, current: bool) -> Element<'a, M> {
    Canvas::new(Drawn(Ingot { pace, done, current, unit: theme.px(1.0) }))
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(11.0)))
        .into()
}

// ───────────────────────── Campanha: luz de tocha ─────────────────────────

/// A luz de tocha que treme sobre a ilustração do ato, vinda da direita.
#[derive(Debug)]
struct Torch {
    pace: Pace,
}

#[derive(Debug, Default)]
struct TorchState(Breath);

/// A força da luz no instante `t`: três ondas fora de compasso, para o olho não achar o ciclo.
fn flicker(t: f32) -> f32 {
    let wave = 0.5 + 0.22 * (t * 1.21).sin() + 0.17 * (t * 2.87 + 1.0).sin() + 0.11 * (t * 6.3 + 2.0).sin();
    wave.clamp(0.0, 1.0)
}

impl Ornament for Torch {
    type State = TorchState;

    fn step(&self, state: &mut TorchState, event: &Event, _bounds: Rectangle, _cursor: mouse::Cursor) -> Next {
        state.0.step(event, self.pace.ambient)
    }

    fn paint(&self, state: &TorchState, frame: &mut Frame, bounds: Rectangle) {
        if self.pace.ambient == Ambient::Hidden {
            return;
        }
        let power = 0.16 * flicker(state.0.at());
        let light = gradient::Linear::new(
            Point::new(bounds.width, bounds.height * 0.25),
            Point::new(bounds.width * 0.4, bounds.height * 0.5),
        )
        .add_stop(0.0, tk::with_alpha(tk::COPPER_GLOW, power))
        .add_stop(1.0, tk::with_alpha(tk::COPPER_GLOW, 0.0));
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), light);
    }
}

/// A camada de luz de tocha, do tamanho de quem a contém.
pub fn torch<'a, M: 'a>(pace: Pace) -> Element<'a, M> {
    Canvas::new(Drawn(Torch { pace })).width(Length::Fill).height(Length::Fill).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_brasas_nascem_e_morrem_apagadas() {
        for i in 0..30 {
            for passo in 0..400 {
                let (x, subida, _, brilho) = ember(i, passo as f32 * 0.05);
                assert!((0.0..=1.0).contains(&x));
                assert!((0.0..=1.0).contains(&subida));
                assert!((0.0..=0.951).contains(&brilho), "brasa {i}: {brilho}");
                // Sem salto: perto de nascer e de morrer ela está quase apagada.
                if !(0.01..0.99).contains(&subida) {
                    assert!(brilho < 0.12, "brasa {i} a {subida} com brilho {brilho}");
                }
            }
        }
    }

    #[test]
    fn na_pose_da_captura_ha_brasas_na_tela() {
        let acesas = (0..18).filter(|i| ember(*i, POSE).3 > 0.2).count();
        assert!(acesas > 6, "só {acesas} acesas");
    }

    #[test]
    fn o_pano_fica_preso_na_haste() {
        for passo in 0..200 {
            let t = passo as f32 * 0.1;
            assert_eq!(sway(18.0, t), 0.0, "na haste o pano não se mexe");
            // A caixa do estandarte tem 20 px de folga para os 80 do desenho: o pano não sai dela.
            assert!(sway(152.0, t).abs() < 10.0, "a ponta foi longe demais: {}", sway(152.0, t));
        }
    }

    #[test]
    fn o_alarme_bate_tres_vezes_e_sossega() {
        let picos = (1..300)
            .map(|i| i as f32 / 300.0)
            .filter(|t| beat(*t) > 0.97 && beat(*t) >= beat(t - 1.0 / 300.0) && beat(*t) >= beat(t + 1.0 / 300.0))
            .fold((0, -1.0f32), |(n, ultimo), t| if t - ultimo > 0.1 { (n + 1, t) } else { (n, ultimo) })
            .0;
        assert_eq!(picos, 3);
        assert_eq!(beat(1.0), 0.3, "no fim fica acesa, sem piscar");
    }

    fn quadro(at: Instant) -> Event {
        Event::Window(iced::window::Event::RedrawRequested(at))
    }

    /// Um quadro num enfeite, como o iced faria. Devolve se ele pediu outro.
    fn anda<O: Ornament>(enfeite: &Drawn<O>, estado: &mut DrawnState<O::State>, at: Instant) -> bool {
        let caixa = Rectangle::with_size(Size::new(34.0, 56.0));
        let acao: Option<canvas::Action<()>> =
            canvas::Program::update(enfeite, estado, &quadro(at), caixa, mouse::Cursor::Unavailable);
        acao.is_some()
    }

    fn elo(link: Link, pace: Pace) -> Drawn<Chain> {
        Drawn(Chain { pace, link, first: false, last: false, unit: 1.0 })
    }

    const TOCA: Pace = Pace { ambient: Ambient::Hidden, events: true };

    /// O que faz a tela parada não custar nada: sem mudança, a assinatura é a mesma e o desenho
    /// guardado serve.
    #[test]
    fn o_desenho_parado_so_muda_quando_o_enfeite_muda() {
        let t0 = Instant::now();
        let mut estado = DrawnState::default();
        assert!(!anda(&elo(Link::Ahead, TOCA), &mut estado, t0));
        let antes = estado.signature;
        for i in 1..5 {
            assert!(!anda(&elo(Link::Ahead, TOCA), &mut estado, t0 + FRAME * i), "parado não pede quadro");
            assert_eq!(estado.signature, antes);
        }
        anda(&elo(Link::Done, Pace::STILL), &mut estado, t0 + FRAME * 6);
        assert_ne!(estado.signature, antes, "mudou de estado, muda o desenho");
    }

    /// A etapa concluída anima e depois sossega; voltar uma etapa não é acontecimento.
    #[test]
    fn o_elo_anima_para_a_frente_e_para() {
        let t0 = Instant::now();
        let mut estado = DrawnState::default();
        anda(&elo(Link::Here, TOCA), &mut estado, t0);
        assert!(anda(&elo(Link::Done, TOCA), &mut estado, t0 + FRAME), "concluída: faíscas");
        assert!(estado.moving);
        let fim = t0 + FRAME + motion::COOL + FRAME;
        assert!(!anda(&elo(Link::Done, TOCA), &mut estado, fim), "esfriou: não pede mais quadro");
        assert!(!estado.moving);
        assert!(!anda(&elo(Link::Here, TOCA), &mut estado, fim + FRAME), "voltar não solta faísca");
    }

    #[test]
    fn com_as_animacoes_desligadas_nenhum_elo_anima() {
        let t0 = Instant::now();
        let mut estado = DrawnState::default();
        anda(&elo(Link::Here, Pace::STILL), &mut estado, t0);
        assert!(!anda(&elo(Link::Done, Pace::STILL), &mut estado, t0 + FRAME));
    }

    /// Só o elo da etapa de agora respira: os outros vinte não pedem quadro nenhum.
    #[test]
    fn so_o_elo_de_agora_tem_movimento_continuo() {
        let viva = Pace { ambient: Ambient::Live, events: true };
        let t0 = Instant::now();
        for (link, respira) in [(Link::Ahead, false), (Link::Here, true), (Link::Done, false)] {
            let mut estado = DrawnState::default();
            anda(&elo(link, viva), &mut estado, t0);
            assert_eq!(anda(&elo(link, viva), &mut estado, t0 + FRAME), respira, "{link:?}");
        }
    }

    /// O lingote do ato vai de onde estava até o novo lugar, sem pular.
    #[test]
    fn o_lingote_enche_de_onde_estava() {
        let t0 = Instant::now();
        let lingote = |done| Drawn(Ingot { pace: TOCA, done, current: true, unit: 1.0 });
        let mut estado = DrawnState::default();
        anda(&lingote(0.2), &mut estado, t0);
        assert_eq!(estado.inner.shown, 0.2, "nasce no lugar");
        anda(&lingote(0.6), &mut estado, t0 + FRAME);
        assert!((estado.inner.shown - 0.2).abs() < 1e-4, "começa de onde estava");
        anda(&lingote(0.6), &mut estado, t0 + FRAME + motion::RISE / 2);
        assert!((estado.inner.shown - 0.4).abs() < 0.02, "no meio: {}", estado.inner.shown);
        anda(&lingote(0.6), &mut estado, t0 + FRAME + motion::RISE);
        assert_eq!(estado.inner.shown, 0.6);
    }

    #[test]
    fn a_corrente_so_esquenta_para_a_frente() {
        assert!(Link::Ahead < Link::Here && Link::Here < Link::Done);
        assert_eq!(heat(Link::Ahead), (0.0, 0.0));
        assert_eq!(heat(Link::Here), (1.0, 0.0), "o fio chega até a etapa de agora e para nela");
        assert_eq!(heat(Link::Done), (1.0, 1.0));
    }

    #[test]
    fn a_tocha_treme_sem_apagar_nem_estourar() {
        let valores: Vec<f32> = (0..600).map(|i| flicker(i as f32 * 0.05)).collect();
        assert!(valores.iter().all(|v| (0.0..=1.0).contains(v)));
        let (min, max) = valores.iter().fold((1.0f32, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(max - min > 0.4, "tremor de {min} a {max}");
    }

    #[test]
    fn o_angulo_zero_aponta_para_cima() {
        let p = around(Point::ORIGIN, 10.0, 0.0);
        assert!(p.x.abs() < 1e-5 && (p.y + 10.0).abs() < 1e-5);
        let direita = around(Point::ORIGIN, 10.0, PI / 2.0);
        assert!((direita.x - 10.0).abs() < 1e-4);
    }
}
