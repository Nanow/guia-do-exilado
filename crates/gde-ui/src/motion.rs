//! O movimento da interface: quando algo se mexe, por quanto tempo, e os três invólucros que fazem
//! um componente qualquer se mexer.
//!
//! **Uma ideia só: o que acabou de acontecer está quente, e esfria.** O fio de cobre e o losango, que
//! já eram a marca do app, são onde o calor aparece.
//!
//! **Quem anima é o próprio componente.** Cada um guarda o seu relógio na árvore do iced e pede o
//! próximo quadro quando ainda tem o que mostrar; a raiz não recebe mensagem nenhuma e a tela não é
//! remontada a cada quadro. Parado, não pede nada: o app volta a custar zero.
//!
//! **Duas famílias, com regras diferentes:**
//! - *movimento contínuo* (brasas, estandarte, selo) — só na janela principal, só com ela em foco, e
//!   nunca com o jogo em foco. É o [`Ambient`].
//! - *acontecimento* (aba trocada, título novo, área nova, alarme) — toca uma vez e para. É o que o
//!   HUD usa: por cima do jogo nada se mexe sozinho.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::{mouse, overlay, renderer, Clipboard, Renderer as _, Shell};
use iced::border::Radius;
use iced::time::{Duration, Instant};
use iced::{window, Border, Color, Element, Event, Length, Rectangle, Renderer, Size, Vector};

use gde_core::config::Motion;

use crate::ornaments;
use crate::theme as tk;

/// O intervalo entre quadros do movimento contínuo: 30 por segundo bastam para brasa e pano.
pub const FRAME: Duration = Duration::from_millis(33);

// ───────────────────────── durações do catálogo ─────────────────────────

/// Aba ou opção trocada: o fio corre até a nova.
pub const SLIDE: Duration = Duration::from_millis(380);
/// Conteúdo que entra.
pub const RISE: Duration = Duration::from_millis(420);
/// Metal que esfria: da brasa à cor de repouso.
pub const COOL: Duration = Duration::from_millis(1100);
/// O fio com o losango se desenhando.
pub const WIRE: Duration = Duration::from_millis(620);
/// A varredura de área nova no topo do HUD.
pub const SWEEP: Duration = Duration::from_millis(720);
/// Faíscas da etapa concluída.
pub const SPARK: Duration = Duration::from_millis(720);
/// O veio de metal no botão principal.
pub const VEIN: Duration = Duration::from_millis(900);
/// As três batidas do alarme.
pub const ALARM: Duration = Duration::from_millis(2400);
/// A chave liga/desliga.
pub const TOGGLE: Duration = Duration::from_millis(320);

// ───────────────────────── o ritmo ─────────────────────────

/// Como está o movimento contínuo agora.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ambient {
    /// Não existe (animações discretas ou desligadas).
    #[default]
    Hidden,
    /// Existe, mas está parado: o jogo tem o foco, ou a janela não tem.
    Frozen,
    /// Em movimento.
    Live,
}

/// Quanto a interface pode se mexer neste instante.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pace {
    pub ambient: Ambient,
    /// Os acontecimentos tocam?
    pub events: bool,
}

/// O que decide o [`Pace`] da janela principal.
#[derive(Debug, Clone, Copy)]
pub struct Conditions {
    /// A escolha do jogador nas Configurações.
    pub choice: Motion,
    /// A janela principal está em foco.
    pub focused: bool,
    /// O jogo está em foco.
    pub game_focused: bool,
}

impl Pace {
    /// Nada se mexe.
    pub const STILL: Self = Self { ambient: Ambient::Hidden, events: false };

    /// O modo captura: os enfeites aparecem, parados sempre no mesmo instante.
    pub const POSED: Self = Self { ambient: Ambient::Frozen, events: false };

    /// O ritmo da janela principal.
    pub fn main(conditions: Conditions) -> Self {
        let Conditions { choice, focused, game_focused } = conditions;
        let ambient = match choice {
            Motion::Full if focused && !game_focused => Ambient::Live,
            Motion::Full => Ambient::Frozen,
            Motion::Subtle | Motion::Off => Ambient::Hidden,
        };
        Self { ambient, events: choice != Motion::Off }
    }

    /// O ritmo forçado por `GDE_MOTION`, só para medir e capturar: `live` (tudo em movimento, com ou
    /// sem foco), `subtle` (só acontecimentos) e `off` (nada).
    pub fn from_env() -> Option<Self> {
        match std::env::var("GDE_MOTION").ok()?.as_str() {
            "live" => Some(Self { ambient: Ambient::Live, events: true }),
            "subtle" => Some(Self { ambient: Ambient::Hidden, events: true }),
            "off" => Some(Self::STILL),
            _ => None,
        }
    }

    /// O ritmo de quem fica por cima do jogo: só acontecimentos.
    pub fn overlay(choice: Motion) -> Self {
        Self { ambient: Ambient::Hidden, events: choice != Motion::Off }
    }
}

// ───────────────────────── contas ─────────────────────────

/// Segundos desde que o app começou a desenhar — a base de tempo do movimento contínuo.
pub fn seconds(now: Instant) -> f32 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    now.saturating_duration_since(*EPOCH.get_or_init(|| now)).as_secs_f32()
}

/// Uma chave para o relógio: mudou o valor, o acontecimento toca.
pub fn key(value: impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

/// Chega rápido e assenta (o `cubic-bezier(.2,.8,.2,1)` do desenho).
pub fn settle(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

/// Sai e chega devagar (o `cubic-bezier(.3,0,.2,1)` do desenho).
pub fn glide(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Mistura duas cores, com a opacidade junto.
pub fn mix(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color { r: lerp(a.r, b.r, t), g: lerp(a.g, b.g, t), b: lerp(a.b, b.b, t), a: lerp(a.a, b.a, t) }
}

/// O metal esfriando: brasa → cobre claro (a 35% do caminho) → a cor de repouso.
pub fn cooling(t: f32, rest: Color) -> Color {
    if t < 0.35 {
        mix(tk::EMBER, tk::COPPER_2, t / 0.35)
    } else {
        mix(tk::COPPER_2, rest, (t - 0.35) / 0.65)
    }
}

// ───────────────────────── o relógio de um acontecimento ─────────────────────────

/// Quando um acontecimento começou, e há quanto tempo. Um por componente animado, na árvore do iced.
#[derive(Debug, Clone, Copy, Default)]
pub struct Clock {
    key: Option<u64>,
    start: Option<Instant>,
    now: Option<Instant>,
}

/// O relógio toca quando o componente aparece pela primeira vez?
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum First {
    /// Sim: aparecer já é o acontecimento (conteúdo que entra).
    Plays,
    /// Não: só a mudança conta (área nova, etapa concluída).
    Waits,
}

impl Clock {
    /// Um quadro. Devolve se ainda há o que mostrar.
    pub fn tick(&mut self, key: u64, now: Instant, total: Duration, plays: bool, first: First) -> bool {
        if self.key != Some(key) {
            let mounting = self.key.is_none();
            let wanted = plays && !(mounting && first == First::Waits);
            self.key = Some(key);
            self.start = wanted.then_some(now);
        }
        if !plays {
            self.start = None;
        }
        self.now = Some(now);
        match self.start {
            Some(start) if now.saturating_duration_since(start) < total => true,
            Some(_) => {
                self.start = None;
                false
            }
            None => false,
        }
    }

    /// De 0 a 1 ao longo de `span`, depois de esperar `delay`. Parado vale 1: o estado final.
    pub fn progress(&self, delay: Duration, span: Duration) -> f32 {
        match (self.start, self.now) {
            (Some(start), Some(now)) => {
                let passed = now.saturating_duration_since(start).saturating_sub(delay);
                (passed.as_secs_f32() / span.as_secs_f32()).clamp(0.0, 1.0)
            }
            _ => 1.0,
        }
    }

    /// Está tocando?
    pub fn running(&self) -> bool {
        self.start.is_some()
    }
}

/// O instante do quadro, quando o evento é o pedido de desenho.
pub fn redraw(event: &Event) -> Option<Instant> {
    match event {
        Event::Window(window::Event::RedrawRequested(now)) => Some(*now),
        _ => None,
    }
}

// ───────────────────────── conteúdo que entra ─────────────────────────

/// Conteúdo que entra: sobe alguns pontos, sai de trás de um véu da cor do fundo e, se pedido,
/// esfria da brasa para a cor de repouso.
///
/// O iced não tem opacidade de grupo; o véu por cima, na cor do fundo, dá o mesmo resultado onde o
/// fundo é liso. Onde não é (por cima do selo, por cima do jogo), o véu fica de fora.
pub struct Reveal<'a, M> {
    content: Element<'a, M>,
    key: u64,
    pace: Pace,
    delay: Duration,
    rise: f32,
    aside: f32,
    veil: Option<Color>,
    tint: Option<Tint>,
    first: First,
}

/// O que a entrada faz com a cor do texto **sem cor própria** dentro do conteúdo.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tint {
    /// Esfria da brasa até esta cor.
    Cool(Color),
    /// Aparece até esta cor.
    Fade(Color),
}

/// Envolve um conteúdo. Quando `key` muda (ou quando ele aparece), a entrada toca.
pub fn reveal<'a, M>(pace: Pace, key: u64, content: impl Into<Element<'a, M>>) -> Reveal<'a, M> {
    Reveal {
        content: content.into(),
        key,
        pace,
        delay: Duration::ZERO,
        rise: 0.0,
        aside: 0.0,
        veil: None,
        tint: None,
        first: First::Plays,
    }
}

impl<M> Reveal<'_, M> {
    /// Espera antes de começar, para os blocos de uma tela entrarem um depois do outro.
    pub fn delay(mut self, millis: u64) -> Self {
        self.delay = Duration::from_millis(millis);
        self
    }

    /// Quanto sobe ao entrar.
    pub fn rise(mut self, points: f32) -> Self {
        self.rise = points;
        self
    }

    /// Quanto vem da direita ao entrar.
    pub fn aside(mut self, points: f32) -> Self {
        self.aside = points;
        self
    }

    /// Sai de trás de um véu desta cor (a do fundo).
    pub fn veil(mut self, background: Color) -> Self {
        self.veil = Some(background);
        self
    }

    /// Esfria até esta cor. Vale para o texto **sem cor própria** dentro do conteúdo.
    pub fn cool(mut self, rest: Color) -> Self {
        self.tint = Some(Tint::Cool(rest));
        self
    }

    /// Aparece até esta cor. É o véu de quem está sobre um fundo que não é liso.
    pub fn fade(mut self, rest: Color) -> Self {
        self.tint = Some(Tint::Fade(rest));
        self
    }

    /// Só toca quando a chave muda, não quando aparece.
    pub fn waits(mut self) -> Self {
        self.first = First::Waits;
        self
    }

    fn total(&self) -> Duration {
        self.delay + if matches!(self.tint, Some(Tint::Cool(_))) { COOL } else { RISE }
    }
}

impl<M> Widget<M, iced::Theme, Renderer> for Reveal<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Clock>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Clock::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(now) = redraw(event) {
            let total = self.total();
            let clock = tree.state.downcast_mut::<Clock>();
            if clock.tick(self.key, now, total, self.pace.events, self.first) {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        let clock = tree.state.downcast_ref::<Clock>();
        let away = 1.0 - settle(clock.progress(self.delay, RISE));
        let style = match self.tint {
            Some(Tint::Cool(rest)) => {
                renderer::Style { text_color: cooling(clock.progress(self.delay, COOL), rest) }
            }
            Some(Tint::Fade(rest)) => renderer::Style { text_color: tk::with_alpha(rest, 1.0 - away) },
            None => *style,
        };

        let content = |renderer: &mut Renderer| {
            self.content
                .as_widget()
                .draw(&tree.children[0], renderer, theme, &style, layout, cursor, viewport);
        };
        if away > 0.001 && (self.rise != 0.0 || self.aside != 0.0) {
            let shift = Vector::new(self.aside * away, self.rise * away);
            renderer.with_translation(shift, content);
        } else {
            content(renderer);
        }

        if let Some(veil) = self.veil.filter(|_| away > 0.001) {
            // Em camada própria: dentro da mesma camada o iced desenha o texto por cima das caixas,
            // e o véu ficaria atrás dele.
            let Some(area) = layout.bounds().expand(self.rise).intersection(viewport) else { return };
            renderer.with_layer(area, |renderer| {
                renderer.fill_quad(
                    renderer::Quad { bounds: area, ..Default::default() },
                    tk::with_alpha(veil, away),
                );
            });
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Reveal<'a, M>> for Element<'a, M> {
    fn from(reveal: Reveal<'a, M>) -> Self {
        Self::new(reveal)
    }
}

// ───────────────────────── a marca que desliza ─────────────────────────

/// O que a marca desenha embaixo do escolhido.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    /// O fio de cobre com o losango, na borda de baixo (as abas). `inset` é o recuo de cada lado.
    Wire { inset: f32 },
    /// A placa quente com o fio embaixo (as opções lado a lado).
    Slab,
    /// Só um fio fino embaixo (as vistas de dentro de uma tela).
    Line,
}

/// Uma fila de itens com uma marca no escolhido. Trocou o escolhido, a marca **desliza** até ele.
///
/// Um invólucro, e não um componente por item, porque só quem vê a fila inteira sabe de onde a marca
/// saiu e aonde tem de chegar.
pub struct Marker<'a, M> {
    content: Element<'a, M>,
    selected: Option<usize>,
    look: Look,
    pace: Pace,
}

/// Envolve uma `Row`; `selected` é o índice do filho marcado (`None` apaga a marca).
pub fn marker<'a, M>(
    pace: Pace,
    look: Look,
    selected: Option<usize>,
    content: impl Into<Element<'a, M>>,
) -> Marker<'a, M> {
    Marker { content: content.into(), selected, look, pace }
}

/// Onde a marca está e de onde ela vem. As posições são relativas ao canto da fila.
#[derive(Debug, Clone, Copy, Default)]
struct Mark {
    index: Option<usize>,
    from: Option<Rectangle>,
    rect: Option<Rectangle>,
    start: Option<Instant>,
}

impl Mark {
    /// Um quadro: recebe onde o escolhido está e devolve se a marca ainda está andando.
    fn step(&mut self, selected: Option<usize>, target: Option<Rectangle>, now: Instant, plays: bool) -> bool {
        if self.index != selected {
            // Sem marca antes (veio das Configurações), ela simplesmente aparece no lugar.
            let moves = plays && self.rect.is_some() && target.is_some();
            self.from = if moves { self.rect } else { None };
            self.start = moves.then_some(now);
            self.index = selected;
        }
        let passed = match self.start {
            Some(start) => now.saturating_duration_since(start).as_secs_f32() / SLIDE.as_secs_f32(),
            None => 1.0,
        };
        if passed >= 1.0 {
            self.start = None;
            self.from = None;
        }
        self.rect = match (self.from, target) {
            (Some(from), Some(to)) => Some(between(from, to, glide(passed))),
            (_, target) => target,
        };
        self.start.is_some()
    }
}

/// O retângulo no meio do caminho entre dois.
fn between(a: Rectangle, b: Rectangle, t: f32) -> Rectangle {
    Rectangle {
        x: lerp(a.x, b.x, t),
        y: lerp(a.y, b.y, t),
        width: lerp(a.width, b.width, t),
        height: lerp(a.height, b.height, t),
    }
}

impl<M> Marker<'_, M> {
    /// O retângulo do escolhido, relativo ao canto da fila.
    fn target(&self, layout: Layout<'_>) -> Option<Rectangle> {
        let origin = layout.position();
        let child = layout.children().nth(self.selected?)?.bounds();
        Some(Rectangle { x: child.x - origin.x, y: child.y - origin.y, ..child })
    }

    fn draw_mark(&self, renderer: &mut Renderer, rect: Rectangle) {
        match self.look {
            Look::Slab => {
                let slab = renderer::Quad {
                    bounds: rect,
                    border: Border {
                        radius: Radius::new(tk::RADIUS_SM - 1.0),
                        ..Default::default()
                    },
                    ..Default::default()
                };
                renderer.fill_quad(slab, tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM));
                let wire = Rectangle { y: rect.y + rect.height - 2.0, height: 2.0, ..rect };
                let wire = renderer::Quad {
                    bounds: wire.shrink(iced::Padding::ZERO.left(6.0).right(6.0)),
                    ..Default::default()
                };
                renderer.fill_quad(wire, tk::COPPER);
            }
            Look::Line => {
                let line = Rectangle { y: rect.y + rect.height - 1.0, height: 1.0, ..rect };
                renderer.fill_quad(renderer::Quad { bounds: line, ..Default::default() }, tk::COPPER);
            }
            Look::Wire { inset } => {
                let area = Rectangle {
                    x: rect.x + inset,
                    y: rect.y + rect.height - 1.0,
                    width: (rect.width - 2.0 * inset).max(0.0),
                    height: 2.0,
                };
                let ends = tk::with_alpha(tk::COPPER_2, 0.0);
                renderer.fill_quad(
                    renderer::Quad { bounds: area, ..Default::default() },
                    tk::horizontal(&[(0.0, ends), (0.3, tk::COPPER_2), (0.7, tk::COPPER_2), (1.0, ends)]),
                );
                ornaments::diamond(renderer, area.center(), 5.0, tk::COPPER_2);
            }
        }
    }
}

impl<M> Widget<M, iced::Theme, Renderer> for Marker<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Mark>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Mark::default())
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        self.content.as_widget_mut().layout(&mut tree.children[0], renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content.as_widget_mut().operate(&mut tree.children[0], layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        if let Some(now) = redraw(event) {
            let target = self.target(layout);
            let mark = tree.state.downcast_mut::<Mark>();
            if mark.step(self.selected, target, now, self.pace.events) {
                shell.request_redraw();
            }
        }
        self.content.as_widget_mut().update(
            &mut tree.children[0],
            event,
            layout,
            cursor,
            renderer,
            clipboard,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content.as_widget().mouse_interaction(&tree.children[0], layout, cursor, viewport, renderer)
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
        let mark = tree.state.downcast_ref::<Mark>();
        // Antes do primeiro quadro a marca ainda não andou: vale o lugar do escolhido.
        if let Some(rect) = mark.rect.or_else(|| self.target(layout)).filter(|_| self.selected.is_some()) {
            let origin = layout.position();
            self.draw_mark(renderer, rect + Vector::new(origin.x, origin.y));
        }
        self.content
            .as_widget()
            .draw(&tree.children[0], renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, Renderer>> {
        self.content
            .as_widget_mut()
            .overlay(&mut tree.children[0], layout, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Marker<'a, M>> for Element<'a, M> {
    fn from(marker: Marker<'a, M>) -> Self {
        Self::new(marker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn condicoes(choice: Motion) -> Conditions {
        Conditions { choice, focused: true, game_focused: false }
    }

    #[test]
    fn o_movimento_continuo_para_com_o_jogo_em_foco() {
        let solto = Pace::main(condicoes(Motion::Full));
        assert_eq!(solto.ambient, Ambient::Live);

        let jogando = Pace::main(Conditions { game_focused: true, ..condicoes(Motion::Full) });
        assert_eq!(jogando.ambient, Ambient::Frozen, "com o jogo em foco nada se mexe sozinho");
        let fora = Pace::main(Conditions { focused: false, ..condicoes(Motion::Full) });
        assert_eq!(fora.ambient, Ambient::Frozen, "janela atrás de outra também para");
    }

    #[test]
    fn o_ajuste_do_jogador_manda() {
        let discretas = Pace::main(condicoes(Motion::Subtle));
        assert_eq!(discretas.ambient, Ambient::Hidden);
        assert!(discretas.events, "discretas mantém o que responde a um acontecimento");
        assert_eq!(Pace::main(condicoes(Motion::Off)), Pace::STILL);
    }

    /// Por cima do jogo nada se mexe sozinho, em nenhum ajuste: é o que impede o HUD de gastar
    /// placa de vídeo no meio da partida.
    #[test]
    fn no_hud_nunca_ha_movimento_continuo() {
        for choice in [Motion::Full, Motion::Subtle, Motion::Off] {
            assert_eq!(Pace::overlay(choice).ambient, Ambient::Hidden, "{choice:?}");
        }
        assert!(Pace::overlay(Motion::Full).events);
        assert!(!Pace::overlay(Motion::Off).events);
    }

    #[test]
    fn o_relogio_toca_uma_vez_e_para() {
        let t0 = Instant::now();
        let mut relogio = Clock::default();
        assert!(relogio.tick(1, t0, RISE, true, First::Plays), "aparecer toca");
        assert_eq!(relogio.progress(Duration::ZERO, RISE), 0.0);
        assert!(relogio.tick(1, t0 + RISE / 2, RISE, true, First::Plays));
        assert!((relogio.progress(Duration::ZERO, RISE) - 0.5).abs() < 0.01);
        assert!(!relogio.tick(1, t0 + RISE, RISE, true, First::Plays), "acabou: não pede mais quadro");
        assert_eq!(relogio.progress(Duration::ZERO, RISE), 1.0);
        assert!(!relogio.running());
        assert!(relogio.tick(2, t0 + RISE, RISE, true, First::Plays), "chave nova toca de novo");
    }

    #[test]
    fn quem_espera_a_mudanca_nao_toca_ao_aparecer() {
        let t0 = Instant::now();
        let mut relogio = Clock::default();
        assert!(!relogio.tick(1, t0, SWEEP, true, First::Waits), "abrir o HUD não é área nova");
        assert!(relogio.tick(2, t0, SWEEP, true, First::Waits));
    }

    #[test]
    fn com_as_animacoes_desligadas_tudo_nasce_no_estado_final() {
        let t0 = Instant::now();
        let mut relogio = Clock::default();
        assert!(!relogio.tick(1, t0, COOL, false, First::Plays));
        assert_eq!(relogio.progress(Duration::ZERO, COOL), 1.0);
        // Desligar no meio encerra na hora.
        let mut andando = Clock::default();
        assert!(andando.tick(1, t0, COOL, true, First::Plays));
        assert!(!andando.tick(1, t0 + COOL / 4, COOL, false, First::Plays));
        assert_eq!(andando.progress(Duration::ZERO, COOL), 1.0);
    }

    #[test]
    fn a_espera_segura_o_comeco() {
        let t0 = Instant::now();
        let espera = Duration::from_millis(200);
        let mut relogio = Clock::default();
        relogio.tick(1, t0, espera + RISE, true, First::Plays);
        relogio.tick(1, t0 + espera / 2, espera + RISE, true, First::Plays);
        assert_eq!(relogio.progress(espera, RISE), 0.0);
    }

    #[test]
    fn a_marca_desliza_do_antigo_para_o_novo() {
        let t0 = Instant::now();
        let em = |x: f32| Some(Rectangle { x, y: 0.0, width: 100.0, height: 40.0 });
        let mut marca = Mark::default();
        assert!(!marca.step(Some(0), em(0.0), t0, true), "a primeira já nasce no lugar");
        assert!(marca.step(Some(1), em(100.0), t0, true), "trocou: começa a andar");
        assert_eq!(marca.rect.unwrap().x, 0.0, "sai de onde estava");
        marca.step(Some(1), em(100.0), t0 + SLIDE / 2, true);
        assert!((marca.rect.unwrap().x - 50.0).abs() < 1.0, "no meio do caminho");
        assert!(!marca.step(Some(1), em(100.0), t0 + SLIDE, true));
        assert_eq!(marca.rect.unwrap().x, 100.0);
    }

    #[test]
    fn a_marca_pula_com_as_animacoes_desligadas_e_some_sem_escolhido() {
        let t0 = Instant::now();
        let em = |x: f32| Some(Rectangle { x, y: 0.0, width: 100.0, height: 40.0 });
        let mut marca = Mark::default();
        marca.step(Some(0), em(0.0), t0, false);
        assert!(!marca.step(Some(1), em(100.0), t0, false));
        assert_eq!(marca.rect.unwrap().x, 100.0);
        marca.step(None, None, t0, true);
        assert!(marca.rect.is_none(), "nas Configurações nenhuma aba está marcada");
    }

    /// A janela mudou de tamanho: a marca segue o item sem animar.
    #[test]
    fn a_marca_acompanha_a_janela_sem_animar() {
        let t0 = Instant::now();
        let mut marca = Mark::default();
        let caixa = |x: f32| Some(Rectangle { x, y: 0.0, width: 10.0, height: 10.0 });
        marca.step(Some(0), caixa(0.0), t0, true);
        assert!(!marca.step(Some(0), caixa(30.0), t0, true));
        assert_eq!(marca.rect.unwrap().x, 30.0);
    }

    #[test]
    fn o_metal_esfria_da_brasa_ate_o_repouso() {
        assert_eq!(cooling(0.0, tk::TITLE), tk::EMBER);
        let fim = cooling(1.0, tk::TITLE);
        assert!((fim.r - tk::TITLE.r).abs() < 1e-5 && (fim.b - tk::TITLE.b).abs() < 1e-5);
        let meio = cooling(0.35, tk::TITLE);
        assert!((meio.g - tk::COPPER_2.g).abs() < 1e-5, "passa pelo cobre claro");
    }

    #[test]
    fn as_curvas_comecam_em_zero_e_terminam_em_um() {
        for curva in [settle, glide] {
            assert_eq!(curva(0.0), 0.0);
            assert_eq!(curva(1.0), 1.0);
            assert!(curva(2.0) <= 1.0 && curva(-1.0) >= 0.0, "fora da faixa prende na borda");
        }
    }
}
