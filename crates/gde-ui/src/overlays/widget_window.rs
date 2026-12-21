//! A janela de cada widget: onde fica, com que altura e o arrasto pelo cabeçalho.
//!
//! Como a do HUD ([`super::stage`]), ela não fala com o compositor: devolve uma lista de [`Step`] e se testa
//! sem Wayland. A diferença é o lugar: o widget guarda o canto **de cima** (o `widgets.json` do app em Electron), e
//! a altura cresce para baixo. Ancorado embaixo, como os outros, o lugar vai antes do tamanho.
//!
//! O arrasto tem duas contas. No Linux o mouse chega pela janela, **relativo a ela**, que está andando ([`pointer`]).
//! No Windows a janela só recebe o mouse enquanto ele está em cima dela: o jogo está na frente, e o Windows só deixa a
//! janela da frente prender o mouse. Ao sair do card, o arrasto acabava. Lá o motor pergunta ao sistema onde o mouse
//! está na tela, e o widget segue o mouse como uma janela comum pela barra de título ([`follow`]).
//!
//! [`pointer`]: WidgetWindow::pointer
//! [`follow`]: WidgetWindow::follow

use iced::window;

use gde_core::overlay::{Point, Rect};
use gde_core::tools::WidgetKind;

use super::measure::Report;
use super::stage::{size_of, Margins, Step};
use super::widget::WidgetsFrame;

/// A região de clique durante o arrasto: a superfície inteira. Ver o `EVERYWHERE` do HUD.
const EVERYWHERE: (i32, i32, i32, i32) = (0, 0, 1 << 14, 1 << 14);

/// Quadros que o arrasto espera depois de mover a janela. Ver o `DRAG_SETTLE` do HUD.
const DRAG_SETTLE: u8 = 2;

#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Drag {
    /// Onde a mão pegou, em pixels da superfície ([`WidgetWindow::pointer`]).
    grab: Option<(f64, f64)>,
    settling: u8,
    /// Onde a mão segura o widget, contado do canto de cima: o mouse na tela menos o canto ([`WidgetWindow::follow`]).
    hold: Option<Point>,
    moved: bool,
}

/// Um widget à vista.
#[derive(Debug)]
pub(super) struct Shown {
    pub id: window::Id,
    pub frame: WidgetsFrame,
    /// Onde ele está, com a altura do conteúdo.
    pub rect: Rect,
    /// Onde ele mora (o canto de cima). `None` = o de fábrica.
    at: Option<Point>,
    regions: Vec<(i32, i32, i32, i32)>,
    drag: Option<Drag>,
    /// Lugar arrastado que a janela principal ainda não devolveu: até lá o que vem dela é o velho.
    pending: Option<Point>,
}

impl Shown {
    fn margins(&self) -> Margins {
        Margins::of(self.frame.screen, self.rect)
    }
}

#[derive(Debug)]
pub(super) struct WidgetWindow {
    kind: WidgetKind,
    pub shown: Option<Shown>,
    /// A última altura medida, em unidades: o widget reaparece do tamanho que tinha.
    height: Option<f32>,
}

impl WidgetWindow {
    const fn new(kind: WidgetKind) -> Self {
        Self { kind, shown: None, height: None }
    }

    fn content_height(&self, frame: &WidgetsFrame) -> i32 {
        let overlay = WidgetsFrame::overlay(self.kind);
        match self.height {
            Some(height) => Report { height, ..Report::default() }.pixels(frame.zoom(self.kind)),
            None => overlay.start_height(frame.screen, frame.scale),
        }
    }

    fn update(&mut self, frame: Option<WidgetsFrame>) -> Vec<Step> {
        let Some(frame) = frame.filter(|frame| frame.shows(self.kind)) else { return self.hide() };
        let Some(shown) = &mut self.shown else { return self.open(frame) };
        // Outro monitor, outra resolução, outro tamanho: a superfície não troca de monitor, nasce outra.
        if shown.frame.monitor != frame.monitor
            || shown.frame.screen != frame.screen
            || shown.frame.scale != frame.scale
        {
            let mut steps = self.hide();
            steps.extend(self.open(frame));
            return steps;
        }
        let at = frame.at(self.kind);
        if shown.pending.is_some() && shown.pending == at {
            shown.pending = None;
        }
        if shown.pending.is_none() && shown.drag.is_none() {
            shown.at = at;
        }
        shown.frame = frame;
        self.settle()
    }

    fn open(&mut self, frame: WidgetsFrame) -> Vec<Step> {
        let at = frame.at(self.kind);
        let rect = frame.place(self.kind, at, self.content_height(&frame));
        let shown = Shown {
            id: window::Id::unique(),
            frame,
            rect,
            at,
            regions: Vec::new(),
            drag: None,
            pending: None,
        };
        let step = Step::Open {
            id: shown.id,
            size: size_of(rect),
            margins: shown.margins(),
            monitor: shown.frame.monitor.clone(),
            keyboard: false,
        };
        self.shown = Some(shown);
        vec![step]
    }

    fn hide(&mut self) -> Vec<Step> {
        self.shown.take().map(|shown| Step::Close(shown.id)).into_iter().collect()
    }

    /// Põe a superfície no lugar e no tamanho que ela devia ter agora.
    fn settle(&mut self) -> Vec<Step> {
        let Some(shown) = &self.shown else { return Vec::new() };
        let height = self.content_height(&shown.frame);
        let kind = self.kind;
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let before = (shown.rect, shown.margins());
        // No meio do arrasto quem manda no lugar é o mouse: só a altura acompanha o conteúdo.
        let at = if shown.drag.is_some() { Some(Point { x: shown.rect.x, y: shown.rect.y }) } else { shown.at };
        shown.rect = shown.frame.place(kind, at, height);
        let mut steps = Vec::new();
        // O lugar vai antes do tamanho: ancorado embaixo, crescer sem mover desceria o canto de cima.
        if before.1 != shown.margins() {
            steps.push(Step::Move(shown.id, shown.margins()));
        }
        if size_of(before.0) != size_of(shown.rect) {
            steps.push(Step::Size(shown.id, size_of(shown.rect)));
        }
        steps
    }

    fn measured(&mut self, report: &Report) -> Vec<Step> {
        self.height = Some(report.height);
        let mut steps = self.settle();
        if let Some(shown) = &mut self.shown {
            let regions = report.regions(shown.frame.zoom(self.kind));
            let stale = regions != shown.regions || !steps.is_empty();
            shown.regions = regions;
            if stale && shown.drag.is_none() {
                steps.push(Step::Region(shown.id, shown.regions.clone()));
            }
        }
        steps
    }

    fn grab(&mut self) -> Vec<Step> {
        let Some(shown) = &mut self.shown else { return Vec::new() };
        shown.drag = Some(Drag::default());
        vec![Step::Region(shown.id, vec![EVERYWHERE])]
    }

    /// O mouse andou, em unidades do widget. A mesma conta do HUD: preso à tela, e ao bater na borda a mão
    /// passa a segurar o widget por onde ela está.
    fn pointer(&mut self, at: iced::Point) -> Vec<Step> {
        let kind = self.kind;
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let zoom = shown.frame.zoom(kind);
        let at = (f64::from(at.x) * zoom, f64::from(at.y) * zoom);
        let Some(drag) = &mut shown.drag else { return Vec::new() };
        if drag.settling > 0 {
            return Vec::new();
        }
        let Some(grab) = drag.grab else {
            drag.grab = Some(at);
            return Vec::new();
        };
        let pulled = ((at.0 - grab.0).round() as i32, (at.1 - grab.1).round() as i32);
        let wanted = Point { x: shown.rect.x + pulled.0, y: shown.rect.y + pulled.1 };
        let wanted = shown.frame.place(kind, Some(wanted), shown.rect.height);
        let moved = (wanted.x - shown.rect.x, wanted.y - shown.rect.y);
        let held = |at: f64, grab: f64, pulled: i32, moved: i32| {
            if pulled == moved { grab } else { at - f64::from(moved) }
        };
        drag.grab = Some((held(at.0, grab.0, pulled.0, moved.0), held(at.1, grab.1, pulled.1, moved.1)));
        if wanted == shown.rect {
            return Vec::new();
        }
        drag.settling = DRAG_SETTLE;
        drag.moved = true;
        shown.rect = wanted;
        vec![Step::Move(shown.id, shown.margins())]
    }

    /// O mouse está em `cursor`, na tela, em pixels de verdade. A primeira vez só marca onde a mão segura o widget;
    /// depois ele vai para onde a mão está. Sem quadros para esperar: a posição não depende da janela, que anda. Preso à
    /// tela, como no [`pointer`](Self::pointer): ao bater na borda a mão passa a segurá-lo por onde ela está.
    fn follow(&mut self, cursor: Point) -> Vec<Step> {
        let kind = self.kind;
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let Some(drag) = &mut shown.drag else { return Vec::new() };
        let Some(hold) = drag.hold else {
            drag.hold = Some(Point { x: cursor.x - shown.rect.x, y: cursor.y - shown.rect.y });
            return Vec::new();
        };
        let wanted = Point { x: cursor.x - hold.x, y: cursor.y - hold.y };
        let wanted = shown.frame.place(kind, Some(wanted), shown.rect.height);
        drag.hold = Some(Point { x: cursor.x - wanted.x, y: cursor.y - wanted.y });
        if wanted == shown.rect {
            return Vec::new();
        }
        drag.moved = true;
        shown.rect = wanted;
        vec![Step::Move(shown.id, shown.margins())]
    }

    fn frame(&mut self) {
        if let Some(drag) = self.shown.as_mut().and_then(|shown| shown.drag.as_mut()) {
            drag.settling = drag.settling.saturating_sub(1);
        }
    }

    /// O jogador soltou: o canto novo, se o widget saiu do lugar, e a região volta a ser só a dos botões.
    fn release(&mut self) -> (Option<Point>, Vec<Step>) {
        let Some(shown) = &mut self.shown else { return (None, Vec::new()) };
        let Some(drag) = shown.drag.take() else { return (None, Vec::new()) };
        let mut place = None;
        if drag.moved {
            let at = Point { x: shown.rect.x, y: shown.rect.y };
            shown.at = Some(at);
            shown.pending = Some(at);
            place = Some(at);
        }
        let region = Step::Region(shown.id, shown.regions.clone());
        let mut steps = self.settle();
        steps.push(region);
        (place, steps)
    }
}

/// Os widgets: o alarme, a nota, o card da "Minha build" e o aviso de etapa nova.
#[derive(Debug)]
pub(super) struct Widgets {
    pub alarm: WidgetWindow,
    pub note: WidgetWindow,
    pub build: WidgetWindow,
    pub notice: WidgetWindow,
}

impl Default for Widgets {
    fn default() -> Self {
        Self {
            alarm: WidgetWindow::new(WidgetKind::Alarm),
            note: WidgetWindow::new(WidgetKind::Note),
            build: WidgetWindow::new(WidgetKind::Build),
            notice: WidgetWindow::new(WidgetKind::Notice),
        }
    }
}

impl Widgets {
    fn of(&mut self, id: window::Id) -> Option<&mut WidgetWindow> {
        [&mut self.alarm, &mut self.note, &mut self.build, &mut self.notice]
            .into_iter()
            .find(|window| window.shown.as_ref().is_some_and(|shown| shown.id == id))
    }

    /// A janela principal mandou um retrato novo (ou mandou esconder).
    pub fn update(&mut self, frame: Option<WidgetsFrame>) -> Vec<(WidgetKind, Vec<Step>)> {
        vec![
            (WidgetKind::Alarm, self.alarm.update(frame.clone())),
            (WidgetKind::Note, self.note.update(frame.clone())),
            (WidgetKind::Build, self.build.update(frame.clone())),
            (WidgetKind::Notice, self.notice.update(frame)),
        ]
    }

    /// O widget desta janela, se for um deles.
    pub fn at(&self, id: window::Id) -> Option<(WidgetKind, &Shown)> {
        [&self.alarm, &self.note, &self.build, &self.notice].into_iter().find_map(|window| {
            window.shown.as_ref().filter(|shown| shown.id == id).map(|shown| (window.kind, shown))
        })
    }

    pub fn measured(&mut self, id: window::Id, report: &Report) -> Option<Vec<Step>> {
        self.of(id).map(|window| window.measured(report))
    }

    pub fn grab(&mut self, id: window::Id) -> Vec<Step> {
        self.of(id).map(WidgetWindow::grab).unwrap_or_default()
    }

    pub fn pointer(&mut self, id: window::Id, at: iced::Point) -> Vec<Step> {
        self.of(id).map(|window| window.pointer(at)).unwrap_or_default()
    }

    /// O mouse está em `cursor`, na tela, durante o arrasto (o do Windows, [`WidgetWindow::follow`]).
    pub fn follow(&mut self, id: window::Id, cursor: Point) -> Vec<Step> {
        self.of(id).map(|window| window.follow(cursor)).unwrap_or_default()
    }

    pub fn release(&mut self, id: window::Id) -> (Option<(WidgetKind, Point)>, Vec<Step>) {
        let Some(window) = self.of(id) else { return (None, Vec::new()) };
        let kind = window.kind;
        let (place, steps) = window.release();
        (place.map(|place| (kind, place)), steps)
    }

    pub fn frame(&mut self) {
        self.alarm.frame();
        self.note.frame();
        self.build.frame();
        self.notice.frame();
    }

    pub fn dragging(&self) -> bool {
        self.dragged().is_some()
    }

    /// A janela do widget que o jogador está arrastando (um de cada vez: há um mouse só).
    pub fn dragged(&self) -> Option<window::Id> {
        [&self.alarm, &self.note, &self.build, &self.notice]
            .into_iter()
            .find_map(|window| window.shown.as_ref().filter(|shown| shown.drag.is_some()).map(|shown| shown.id))
    }

    /// A superfície deixou de existir. Qual widget era, se ninguém pediu.
    pub fn closed(&mut self, id: window::Id) -> Option<WidgetKind> {
        let window = self.of(id)?;
        window.shown = None;
        Some(window.kind)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::{GameNames, Motion};
    use gde_core::overlay::Screen;
    use gde_core::tools::WidgetSnapshot;
    use gde_core::UiLang;

    const QHD: Screen = Screen::new(2560, 1440);

    fn quadro(at: Option<Point>) -> WidgetsFrame {
        WidgetsFrame {
            snap: WidgetSnapshot::default(),
            alarm: true,
            note: false,
            lang: UiLang::PtBr,
            names: GameNames::En,
            motion: Motion::Full,
            monitor: "DP-1".into(),
            screen: QHD,
            scale: 1.0,
            alarm_at: at,
            note_at: None,
            build: None,
            notice: None,
            build_at: None,
        }
    }

    fn medida(height: f32) -> Report {
        Report {
            height,
            window: height,
            key: 0,
            hits: vec![iced::Rectangle { x: 10.0, y: 5.0, width: 20.0, height: 20.0 }],
            hidden: false,
        }
    }

    fn aberto(at: Option<Point>) -> (Widgets, window::Id) {
        let mut widgets = Widgets::default();
        let passos = widgets.update(Some(quadro(at)));
        assert!(matches!(passos[0].1.as_slice(), [Step::Open { keyboard: false, .. }]), "{passos:?}");
        assert!(passos[1].1.is_empty(), "a nota não está à vista");
        let id = widgets.alarm.shown.as_ref().unwrap().id;
        (widgets, id)
    }

    #[test]
    fn nasce_no_lugar_guardado_e_cresce_para_baixo() {
        let (mut widgets, id) = aberto(Some(Point { x: 300, y: 200 }));
        let antes = widgets.alarm.shown.as_ref().unwrap().rect;
        assert_eq!((antes.x, antes.y), (300, 200));
        let passos = widgets.measured(id, &medida(300.0)).unwrap();
        let depois = widgets.alarm.shown.as_ref().unwrap().rect;
        assert_eq!((depois.x, depois.y), (300, 200), "o canto de cima não sai do lugar");
        assert!(depois.height > antes.height);
        assert!(matches!(passos.as_slice(), [Step::Move(..), Step::Size(..), Step::Region(..)]), "{passos:?}");
        assert!(widgets.measured(id, &medida(300.0)).unwrap().is_empty(), "medida igual não pede nada");
    }

    #[test]
    fn arrastar_move_e_conta_o_lugar_novo_ao_soltar() {
        let (mut widgets, id) = aberto(None);
        widgets.measured(id, &medida(150.0));
        assert!(matches!(widgets.grab(id).as_slice(), [Step::Region(_, r)] if r == &vec![EVERYWHERE]));
        assert!(widgets.dragging());
        assert!(widgets.pointer(id, iced::Point::new(10.0, 10.0)).is_empty(), "o primeiro só marca onde pegou");
        let antes = widgets.alarm.shown.as_ref().unwrap().rect;
        let passos = widgets.pointer(id, iced::Point::new(-90.0, 60.0));
        assert!(matches!(passos.as_slice(), [Step::Move(..)]));
        let depois = widgets.alarm.shown.as_ref().unwrap().rect;
        assert!(depois.x < antes.x && depois.y > antes.y);
        assert!(widgets.pointer(id, iced::Point::new(-200.0, 60.0)).is_empty(), "espera o quadro assentar");
        let (lugar, passos) = widgets.release(id);
        assert_eq!(lugar, Some((WidgetKind::Alarm, Point { x: depois.x, y: depois.y })));
        assert!(matches!(passos.last(), Some(Step::Region(..))));
        // O retrato que já vinha a caminho traz o lugar velho: o widget não pula de volta.
        widgets.update(Some(quadro(None)));
        assert_eq!(widgets.alarm.shown.as_ref().unwrap().rect.x, depois.x);
        widgets.update(Some(quadro(Some(Point { x: depois.x, y: depois.y }))));
        widgets.update(Some(quadro(Some(Point { x: 5, y: 6 }))));
        assert_eq!(widgets.alarm.shown.as_ref().unwrap().rect.x, 5, "confirmado, o lugar volta a ser do app");
    }

    #[test]
    fn soltar_sem_mexer_nao_conta_lugar_e_nao_sai_da_tela() {
        let (mut widgets, id) = aberto(Some(Point { x: 2400, y: 10 }));
        widgets.grab(id);
        assert_eq!(widgets.release(id).0, None);
        widgets.grab(id);
        widgets.pointer(id, iced::Point::new(0.0, 0.0));
        widgets.pointer(id, iced::Point::new(500.0, -500.0));
        let rect = widgets.alarm.shown.as_ref().unwrap().rect;
        assert_eq!((rect.right(), rect.y), (2560, 0), "preso à tela: {rect:?}");
    }

    /// O arrasto do Windows: o mouse na tela, e não relativo à janela. O widget vai junto mesmo num salto grande (o
    /// mouse já fora dele), sem esperar quadro, e solto conta o canto novo.
    #[test]
    fn seguir_o_mouse_na_tela_anda_junto_e_conta_ao_soltar() {
        let (mut widgets, id) = aberto(Some(Point { x: 300, y: 200 }));
        widgets.measured(id, &medida(150.0));
        assert_eq!(widgets.dragged(), None);
        widgets.grab(id);
        assert_eq!(widgets.dragged(), Some(id));
        // A mão pegou o cabeçalho 40 px à direita e 10 abaixo do canto.
        assert!(widgets.follow(id, Point { x: 340, y: 210 }).is_empty(), "o primeiro só marca onde a mão segura");
        assert!(widgets.follow(id, Point { x: 340, y: 210 }).is_empty(), "o mouse parado não move");
        let passos = widgets.follow(id, Point { x: 1340, y: 710 });
        assert!(matches!(passos.as_slice(), [Step::Move(..)]), "{passos:?}");
        let rect = widgets.alarm.shown.as_ref().unwrap().rect;
        assert_eq!((rect.x, rect.y), (1300, 700));
        widgets.follow(id, Point { x: 1350, y: 715 });
        let rect = widgets.alarm.shown.as_ref().unwrap().rect;
        assert_eq!((rect.x, rect.y), (1310, 705), "logo em seguida, sem esperar a janela chegar");
        let (lugar, passos) = widgets.release(id);
        assert_eq!(lugar, Some((WidgetKind::Alarm, Point { x: 1310, y: 705 })));
        assert!(matches!(passos.last(), Some(Step::Region(..))));
        assert_eq!(widgets.dragged(), None);
        assert!(widgets.follow(id, Point { x: 0, y: 0 }).is_empty(), "solto, o mouse não leva mais o widget");
    }

    #[test]
    fn seguir_o_mouse_para_na_borda_e_volta_logo() {
        let (mut widgets, id) = aberto(Some(Point { x: 300, y: 200 }));
        widgets.measured(id, &medida(150.0));
        let largura = widgets.alarm.shown.as_ref().unwrap().rect.width;
        widgets.grab(id);
        widgets.follow(id, Point { x: 340, y: 210 });
        widgets.follow(id, Point { x: 9000, y: 210 });
        assert_eq!(widgets.alarm.shown.as_ref().unwrap().rect.right(), 2560, "encosta na borda");
        // Voltando 100 px ele volta 100 px, sem esperar o mouse desfazer o que andou além da borda.
        widgets.follow(id, Point { x: 8900, y: 210 });
        assert_eq!(widgets.alarm.shown.as_ref().unwrap().rect.x, 2560 - largura - 100);
    }

    #[test]
    fn esconder_trocar_de_monitor_e_queda() {
        let (mut widgets, id) = aberto(None);
        let mut outro = quadro(None);
        outro.monitor = "HDMI-1".into();
        let passos = widgets.update(Some(outro));
        assert!(matches!(passos[0].1.as_slice(), [Step::Close(velho), Step::Open { .. }] if *velho == id));
        let novo = widgets.alarm.shown.as_ref().unwrap().id;
        assert_eq!(widgets.closed(novo), Some(WidgetKind::Alarm));
        assert!(widgets.alarm.shown.is_none());
        assert_eq!(widgets.closed(novo), None, "já foi");
        aberto(None);
        let (mut widgets, id) = aberto(None);
        let passos = widgets.update(None);
        assert!(matches!(passos[0].1.as_slice(), [Step::Close(fechado)] if *fechado == id));
    }
}
