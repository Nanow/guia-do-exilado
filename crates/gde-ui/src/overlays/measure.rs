//! Quanto um overlay ocupa e **onde ele recebe clique**.
//!
//! A janela do overlay tem de ter a altura do conteúdo (passo comprido sairia cortado por baixo) e só
//! pode roubar o mouse em cima dos botões: no resto o clique é do jogo. As duas coisas só existem
//! depois do layout, então quem as mede é um widget em volta do overlay, que avisa quando elas mudam.
//!
//! É o `hud:rects` do app em Electron. Lá a página mandava os retângulos e o app conferia o cursor várias
//! vezes por segundo; aqui a região vai para o compositor, que faz essa conta sozinho.

use iced::advanced::widget::operation::Scrollable;
use iced::advanced::widget::{tree, Operation, Tree};
use iced::advanced::{layout, mouse, overlay, renderer, Clipboard, Layout, Shell, Widget};
use iced::widget::container;
use iced::widget::Id;
use iced::{Element, Event, Length, Point, Rectangle, Renderer, Size, Vector};

use crate::motion;

/// A marca das partes clicáveis. É uma só para todas: o que importa é onde elas estão.
const HIT: &str = "gde.overlay.hit";

/// O conteúdo mede o quanto quiser; isto só impede o infinito de entrar nas contas.
const TALLEST: f32 = 4000.0;

/// Marca um pedaço do overlay como clicável. O que não for marcado deixa o clique passar para o jogo.
pub fn hit<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    let content = content.into();
    // O `container` trocaria largura fixa por "encolhe", e a linha do iced só estica na altura quem tem
    // largura fixa: as setas do HUD ficariam com altura zero.
    let size = content.as_widget().size();
    container(content).width(size.width).height(size.height).id(Id::new(HIT)).into()
}

/// O que o layout decidiu, em unidades do overlay.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Report {
    /// A altura que o conteúdo pede, caiba ele na janela ou não.
    pub height: f32,
    /// A altura que a janela tem. Diferente da pedida, ela ainda não chegou ao tamanho certo.
    pub window: f32,
    /// De que conteúdo é a medida. Conteúdo novo do mesmo tamanho também tem de ser contado: é o que diz à
    /// janela reaproveitada que ela já pode aparecer.
    pub key: u64,
    /// As partes que recebem clique, com a origem no canto de cima da janela.
    pub hits: Vec<Rectangle>,
    /// O conteúdo foi medido sem ser desenhado ([`Measure::hidden`]). A primeira medida sem isto sai junto com o desenho
    /// do conteúdo: é ela que diz que a janela já tem o que mostrar (`Stage::curtain`).
    pub hidden: bool,
}

impl Report {
    /// As partes clicáveis em pixels inteiros `(x, y, largura, altura)`, arredondadas **para fora**: a
    /// borda do botão não pode perder o clique por meio pixel.
    pub fn regions(&self, zoom: f64) -> Vec<(i32, i32, i32, i32)> {
        let low = |value: f32| (f64::from(value) * zoom).floor() as i32;
        let high = |value: f32| (f64::from(value) * zoom).ceil() as i32;
        self.hits
            .iter()
            // Antes de arredondar: para fora, um retângulo vazio viraria um pixel que rouba o clique.
            .filter(|r| r.width > 0.0 && r.height > 0.0)
            .map(|r| {
                let (x, y) = (low(r.x), low(r.y));
                (x, y, high(r.x + r.width) - x, high(r.y + r.height) - y)
            })
            .collect()
    }

    /// A altura do conteúdo em pixels inteiros.
    pub fn pixels(&self, zoom: f64) -> i32 {
        // O desconto evita que um erro de arredondamento do f32 vire um pixel a mais.
        ((f64::from(self.height) * zoom) - 0.01).ceil().max(1.0) as i32
    }
}

/// Junta os retângulos marcados com [`hit`].
#[derive(Default)]
struct Hits(Vec<Rectangle>);

impl Operation for Hits {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id.is_some_and(|id| *id == Id::new(HIT)) {
            self.0.push(bounds);
        }
    }

    /// Uma rolagem que tem o que rolar recebe o mouse inteira: fora da região a roda iria para o jogo, e o corpo do card
    /// da "Minha build" com tudo aberto não rolaria. A que cabe sem rolar não conta, e o clique no que não é botão
    /// continua passando. As partes marcadas dentro dela vêm sem a rolagem descontada, mas a região dela já as cobre.
    fn scrollable(&mut self, _: Option<&Id>, bounds: Rectangle, content: Rectangle, _: Vector, _: &mut dyn Scrollable) {
        if content.height - bounds.height > 0.5 || content.width - bounds.width > 0.5 {
            self.0.push(bounds);
        }
    }
}

/// Onde o `container` com este `id` aparece na janela dele, já descontada a rolagem (só o pedaço visível), em unidades
/// do overlay. `None` quando ele não está em janela nenhuma ou está todo fora da rolagem.
///
/// É uma pergunta só, quando a resposta interessa: a janela de preço perguntava ao mouse a cada movimento onde ele
/// estava, para pôr a prévia na altura da linha, e cada movimento refazia todas as janelas dos overlays. Adaptado do
/// `container::visible_bounds` do iced 0.13 (MIT), que a 0.14 deixou só atrás do recurso `selector`.
pub fn visible_bounds(id: Id) -> iced::Task<Option<Rectangle>> {
    use iced::advanced::widget::operation::Outcome;

    struct Find {
        target: Id,
        depth: usize,
        /// As rolagens em volta de onde a busca está: o deslocamento somado, o pedaço visível e a profundidade dela.
        scrollables: Vec<(Vector, Rectangle, usize)>,
        bounds: Option<Rectangle>,
    }

    impl Operation<Option<Rectangle>> for Find {
        fn scrollable(&mut self, _: Option<&Id>, bounds: Rectangle, _: Rectangle, translation: Vector, _: &mut dyn Scrollable) {
            let entry = match self.scrollables.last() {
                Some((outer, viewport, _)) => (
                    translation + *outer,
                    viewport.intersection(&(bounds - *outer)).unwrap_or(Rectangle::new(Point::ORIGIN, Size::ZERO)),
                    self.depth,
                ),
                None => (translation, bounds, self.depth),
            };
            self.scrollables.push(entry);
        }

        fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
            if self.bounds.is_some() || id != Some(&self.target) {
                return;
            }
            self.bounds = match self.scrollables.last() {
                Some((translation, viewport, _)) => viewport.intersection(&(bounds - *translation)),
                None => Some(bounds),
            };
        }

        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<Rectangle>>)) {
            self.depth += 1;
            operate(self);
            self.depth -= 1;
            if self.scrollables.last().is_some_and(|(_, _, depth)| *depth == self.depth) {
                self.scrollables.pop();
            }
        }

        fn finish(&self) -> Outcome<Option<Rectangle>> {
            Outcome::Some(self.bounds)
        }
    }

    iced::advanced::widget::operate(Find { target: id, depth: 0, scrollables: Vec::new(), bounds: None })
}

/// Envolve o overlay inteiro. Manda `on_change` quando a altura ou as partes clicáveis mudam.
pub fn measure<'a, M>(
    content: impl Into<Element<'a, M>>,
    on_change: impl Fn(Report) -> M + 'a,
) -> Measure<'a, M> {
    Measure { content: content.into(), on_change: Box::new(on_change), hidden: false, key: 0 }
}

pub struct Measure<'a, M> {
    content: Element<'a, M>,
    on_change: Box<dyn Fn(Report) -> M + 'a>,
    hidden: bool,
    key: u64,
}

impl<M> Measure<'_, M> {
    /// Mede sem desenhar. Um overlay que abre junto ao mouse só sabe onde fica depois de saber a altura:
    /// desenhado antes, ele apareceria num lugar e pularia para outro na frente do jogador.
    pub fn hidden(mut self, hidden: bool) -> Self {
        self.hidden = hidden;
        self
    }

    /// De que conteúdo é este. Mudou, a medida é contada de novo, mesmo igual.
    pub fn key(mut self, key: u64) -> Self {
        self.key = key;
        self
    }

    fn report(&mut self, tree: &mut Tree, layout: Layout<'_>, renderer: &Renderer) -> Option<Report> {
        let content = layout.children().next()?;
        let mut hits = Hits::default();
        self.content.as_widget_mut().operate(&mut tree.children[0], content, renderer, &mut hits);
        Some(Report {
            height: content.bounds().height,
            window: layout.bounds().height,
            key: self.key,
            hits: hits.0,
            hidden: self.hidden,
        })
    }
}

impl<M> Widget<M, iced::Theme, Renderer> for Measure<'_, M> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Option<Report>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(None::<Report>)
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Fill, Length::Fill)
    }

    /// O conteúdo é medido **sem** o limite de altura da janela: preso a ela, ele nunca pediria mais do
    /// que já tem. E encosta embaixo, que é a borda que não se mexe na tela: no quadro entre pedir a
    /// altura nova e recebê-la, o que sobra ou falta é em cima.
    fn layout(&mut self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node {
        let window = limits.max();
        let free = layout::Limits::new(Size::ZERO, Size::new(window.width, TALLEST));
        let content = self.content.as_widget_mut().layout(&mut tree.children[0], renderer, &free);
        let top = window.height - content.size().height;
        layout::Node::with_children(window, vec![content.move_to(Point::new(0.0, top))])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(content) = layout.children().next() {
            self.content.as_widget_mut().operate(&mut tree.children[0], content, renderer, operation);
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
        shell: &mut Shell<'_, M>,
        viewport: &Rectangle,
    ) {
        // Todo layout novo acaba num desenho: é o momento em que as medidas estão prontas.
        if motion::redraw(event).is_some() {
            let report = self.report(tree, layout, renderer);
            let last = tree.state.downcast_mut::<Option<Report>>();
            if let Some(report) = report.filter(|report| last.as_ref() != Some(report)) {
                *last = Some(report.clone());
                shell.publish((self.on_change)(report));
            }
        }
        if let Some(content) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                content,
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
        layout.children().next().map_or(mouse::Interaction::None, |content| {
            self.content.as_widget().mouse_interaction(&tree.children[0], content, cursor, viewport, renderer)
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
        if self.hidden {
            return;
        }
        if let Some(content) = layout.children().next() {
            self.content
                .as_widget()
                .draw(&tree.children[0], renderer, theme, style, content, cursor, viewport);
        }
    }

    /// O que o conteúdo abre por cima dele (a ficha de um item no card da "Minha build"): sem isto, nada abria, porque o
    /// iced só desenha essa camada quando cada widget no caminho a passa adiante (até 10/12/2026 a medida não passava).
    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, M, iced::Theme, Renderer>> {
        if self.hidden {
            return None;
        }
        let content = layout.children().next()?;
        self.content.as_widget_mut().overlay(&mut tree.children[0], content, renderer, viewport, translation)
    }
}

impl<'a, M: 'a> From<Measure<'a, M>> for Element<'a, M> {
    fn from(measure: Measure<'a, M>) -> Self {
        Self::new(measure)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn a_regiao_arredonda_para_fora() {
        let report = Report {
            height: 257.0,
            window: 257.0,
            key: 0,
            hits: vec![Rectangle { x: 1.2, y: 2.0, width: 10.1, height: 5.0 }],
            hidden: false,
        };
        // 1,2 × 1,6 = 1,92 → 1; (1,2 + 10,1) × 1,6 = 18,08 → 19.
        assert_eq!(report.regions(1.6), vec![(1, 3, 18, 9)]);
        assert_eq!(report.pixels(1.6), 412, "257 × 1,6 = 411,2");
        assert_eq!(report.pixels(1.0), 257, "número redondo não ganha pixel");
    }

    #[test]
    fn retangulo_vazio_nao_vira_regiao() {
        let vazio = Report {
            hits: vec![Rectangle { x: 4.0, y: 4.0, width: 0.0, height: 9.0 }],
            ..Report::default()
        };
        assert!(vazio.regions(1.2).is_empty());
        assert_eq!(vazio.pixels(1.2), 1, "janela de altura zero o compositor recusa");
    }

    /// A rolagem que tem o que rolar recebe o mouse (a roda); a que cabe sem rolar deixa o clique passar.
    #[test]
    fn rolagem_que_rola_recebe_o_mouse() {
        let rolagem = |alto: f32| -> Element<'static, ()> {
            container(iced::widget::scrollable(iced::widget::Space::new().width(Length::Fill).height(alto)))
                .max_height(100.0)
                .into()
        };
        let rola = crate::overlays::headless::measured(rolagem(400.0), 200.0);
        assert_eq!(rola.hits.len(), 1, "{rola:?}");
        assert_eq!((rola.hits[0].width, rola.hits[0].height), (200.0, 100.0));
        let cabe = crate::overlays::headless::measured(rolagem(60.0), 200.0);
        assert!(cabe.hits.is_empty(), "{cabe:?}");
    }
}
