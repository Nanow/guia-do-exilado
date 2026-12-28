//! O processo dos overlays: um motor só para eles, que abre as janelas por um de dois caminhos ([`Engine`]).
//!
//! Este arquivo é o motor, igual nos dois: as contas, a conversa com o app, o `update`, o `view` e as assinaturas. As
//! contas (onde, que tamanho, quando mudar) estão na [`HudWindow`], no [`Popup`] e nos widgets, que devolvem uma lista
//! de [`Step`] e se testam sem janela nenhuma. Quem traduz os passos é o caminho em uso: o
//! [`layer`](super::layer), para o `wlr-layer-shell` do Wayland, e o [`windowed`](super::windowed), para uma janela
//! comum, sem borda e sempre por cima (o Windows, e o X11 do Linux). Os dois caminhos rodam o mesmo motor do iced:
//! só o laço de eventos é de um pacote ou do outro.
//!
//! Quatro regras que não podem se perder aqui:
//!
//! - **O teclado é do jogo.** O HUD e o popup de item nascem sem pedir o teclado: o foco
//!   continua no jogo, e nenhuma tecla do jogador passa por este processo. A exceção são os **menus**, que o
//!   jogador abre para escolher com uma tecla: enquanto um está à vista o compositor entrega as teclas a ele
//!   (e não ao jogo), e ao fechar o foco volta sozinho. Só as teclas do menu são olhadas, e nenhuma é
//!   guardada, registrada ou mandada ao app: o que sai daqui é "escolheu a 3" ou "fechou". A outra exceção é a
//!   **janela de preço com o campo de número aberto** (o jogador clicou no número para digitar): só enquanto ele está
//!   aberto ela pede o teclado ([`Step::Keyboard`]), e só as teclas de um número saem daqui (0 a 9, a vírgula, o menos,
//!   o Backspace, o Enter e o Esc), como o comando que o app guarda.
//! - **O clique é do jogo**, menos em cima das partes que o overlay marcou ([`measure::hit`]). Na janela comum não há
//!   parte: a janela inteira recebe o clique, ou nenhuma parte dela.
//! - **Só se fala com superfície viva.** O `iced_layershell` guarda para sempre o pedido feito a uma
//!   superfície que não existe e o tenta de novo a cada evento; por isso quem manda é a [`HudWindow`],
//!   que sabe se a janela está aberta.
//! - **A conexão gráfica fica de pé entre um HUD e outro.** O motor a larga quando a última superfície
//!   fecha, e o HUD some a cada alt-tab: numa noite de jogo seriam centenas de conexões criadas e
//!   destruídas, num driver que já mostrou não lidar bem com isso. A âncora ([`anchored`]) segura uma só,
//!   e de quebra o HUD volta mais depressa.
//!   Na janela comum a âncora não abre nada: o iced segura a conexão sozinho enquanto o processo vive.

use std::io::{BufRead, Write};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use iced::futures::channel::mpsc::{unbounded, UnboundedReceiver, UnboundedSender};
use iced::futures::{stream, Stream, StreamExt};
use iced::widget::Space;
use iced::{event, keyboard, mouse, window, Element, Point, Subscription, Task};

use gde_core::overlay::{self, Overlay, Rect, Screen};
use gde_core::Dictionary;

use crate::motion::Pace;
use crate::overlays::measure::{self, Report};
use crate::overlays::popup::Popup;
use crate::overlays::wire::{self, Reply, Request};
use crate::overlays::quick::{self, Choice};
use crate::overlays::{
    hud, item, macros, menu, Engine, Event, HudFrame, ItemFrame, MenuFrame, PopupFrame,
};
use crate::overlays::price::{self, window::TipWindow, PriceFrame};
use crate::theme::Theme;
// Os widgets de alarme e de nota.
use crate::overlays::widget::{self, WidgetsFrame};
use crate::overlays::widget_window::Widgets;
use crate::overlays::{widget_alarm, widget_build, widget_note};

/// Nome da superfície no compositor, e da janela no X11. Serve a quem escreve regra de janela (sway, Hyprland).
pub(super) const NAMESPACE: &str = "guia-do-exilado";

/// Quadros que o arrasto espera depois de mover a janela.
///
/// A posição do mouse chega **relativa à janela**, que está andando: movimento medido antes de o
/// compositor aplicar o lugar novo somaria o mesmo deslocamento duas vezes. O primeiro quadro pode ser
/// resposta a um desenho anterior ao pedido; o segundo, não.
const DRAG_SETTLE: u8 = 2;

/// De quanto em quanto tempo o arrasto do HUD ou de um widget pergunta ao sistema pelo mouse, no Windows (cerca de 120
/// vezes por segundo: o overlay acompanha a mão sem degraus). Só enquanto o botão está apertado nele.
const HELD_TICK: Duration = Duration::from_millis(8);

// ───────────────────────── o que o HUD faz (sem Wayland) ─────────────────────────

/// A região de clique durante o arrasto: a superfície inteira, qualquer que seja o tamanho dela. Encostado
/// na borda o HUD para e o ponteiro continua, saindo da alça; fora da região o movimento poderia se perder.
const EVERYWHERE: (i32, i32, i32, i32) = (0, 0, 1 << 14, 1 << 14);

/// Margens da superfície, ancorada embaixo à esquerda. Assim a altura muda sem a borda de baixo sair
/// do lugar, e sem depender de dois pedidos chegarem juntos. (A janela comum se posiciona pelo canto de cima, e o
/// pega do motor: [`Stage::rect`].)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Margins {
    pub bottom: i32,
    pub left: i32,
}

impl Margins {
    /// As margens de `rect` dentro da tela do monitor.
    pub(super) fn of(screen: Screen, rect: Rect) -> Self {
        Self { bottom: screen.bottom() - rect.bottom(), left: rect.x - screen.x }
    }
}

/// Um pedido ao compositor.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Step {
    /// A superfície invisível que segura a conexão gráfica.
    Anchor { id: window::Id, monitor: String },
    /// `keyboard`: enquanto ela existir, as teclas são dela.
    Open { id: window::Id, size: (u32, u32), margins: Margins, monitor: String, keyboard: bool },
    Size(window::Id, (u32, u32)),
    Move(window::Id, Margins),
    /// As partes que recebem clique, em pixels da superfície.
    Region(window::Id, Vec<(i32, i32, i32, i32)>),
    /// A superfície já aberta pede (`true`) ou solta o teclado: a janela de preço, só enquanto o campo de número está
    /// aberto. Só o Wayland atende; na janela comum não faz nada (no Windows as teclas chegam ao app como atalhos).
    Keyboard(window::Id, bool),
    Close(window::Id),
}

/// O jogador está arrastando o HUD.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Drag {
    /// Onde ele pegou, em pixels da superfície. Só se sabe no primeiro movimento, e muda quando o HUD bate
    /// na borda: o que o mouse andou a mais é esquecido, senão o HUD só voltaria a obedecer depois de o
    /// mouse desfazer tudo (na borda direita, mais de 600 px).
    grab: Option<(f64, f64)>,
    /// Quadros que faltam para a posição do mouse voltar a valer.
    settling: u8,
    /// No Windows: onde a mão segura o HUD, contado do canto de cima (o mouse na tela menos o canto). Ver
    /// [`HudWindow::follow`].
    hold: Option<overlay::Point>,
    moved: bool,
}

/// O HUD à vista.
#[derive(Debug)]
struct Shown {
    id: window::Id,
    frame: HudFrame,
    /// Onde ele mora, com a altura fixa do arquivo.
    place: Rect,
    /// Onde ele está de fato, com a altura do conteúdo.
    rect: Rect,
    regions: Vec<(i32, i32, i32, i32)>,
    drag: Option<Drag>,
    /// Lugar arrastado que a janela principal ainda não devolveu. Até lá, o lugar que vem dela é o
    /// antigo, e segui-lo faria o HUD pular de volta.
    pending: Option<Rect>,
}

impl Shown {
    fn margins(&self) -> Margins {
        Margins::of(self.frame.screen, self.rect)
    }
}

/// A janela do HUD: o que mostrar, onde e em que tamanho.
#[derive(Debug, Default)]
struct HudWindow {
    shown: Option<Shown>,
    /// A última altura medida, em unidades: o HUD reaparece do tamanho que tinha, sem um salto.
    height: Option<f32>,
}

pub(super) fn size_of(rect: Rect) -> (u32, u32) {
    (rect.width.max(1) as u32, rect.height.max(1) as u32)
}

impl HudWindow {
    fn is(&self, id: window::Id) -> bool {
        self.at(id).is_some()
    }

    /// O HUD desta janela, se for este.
    fn at(&self, id: window::Id) -> Option<&Shown> {
        self.shown.as_ref().filter(|shown| shown.id == id)
    }

    fn dragging(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| shown.drag.is_some())
    }

    fn content_height(&self, frame: &HudFrame) -> i32 {
        match self.height {
            Some(height) => Report { height, ..Report::default() }.pixels(frame.zoom()),
            None => frame.place.height,
        }
    }

    /// A janela principal mandou um retrato novo (ou mandou esconder).
    fn update(&mut self, frame: Option<HudFrame>) -> Vec<Step> {
        let Some(frame) = frame else { return self.hide() };
        let Some(shown) = &mut self.shown else { return self.open(frame) };

        // Outro monitor, outra resolução, outro tamanho: a superfície não troca de monitor, nasce outra.
        let moved_house = shown.frame.monitor != frame.monitor
            || shown.frame.screen != frame.screen
            || shown.frame.place.width != frame.place.width;
        if moved_house {
            let mut steps = self.hide();
            steps.extend(self.open(frame));
            return steps;
        }

        if shown.pending == Some(frame.place) {
            shown.pending = None;
        }
        if shown.pending.is_none() && shown.drag.is_none() {
            shown.place = frame.place;
        }
        shown.frame = frame;
        self.settle()
    }

    fn open(&mut self, frame: HudFrame) -> Vec<Step> {
        let rect = overlay::hud_fit(frame.screen, frame.place, self.content_height(&frame));
        let shown = Shown {
            id: window::Id::unique(),
            place: frame.place,
            rect,
            regions: Vec::new(),
            drag: None,
            pending: None,
            frame,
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
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let before = (shown.rect, shown.margins());
        // No meio do arrasto quem manda no lugar é o mouse: só a altura acompanha o conteúdo.
        let place = if shown.drag.is_some() { shown.rect } else { shown.place };
        shown.rect = overlay::hud_fit(shown.frame.screen, place, height);
        let mut steps = Vec::new();
        if size_of(before.0) != size_of(shown.rect) {
            steps.push(Step::Size(shown.id, size_of(shown.rect)));
        }
        if before.1 != shown.margins() {
            steps.push(Step::Move(shown.id, shown.margins()));
        }
        steps
    }

    /// O layout mudou: a altura e as partes clicáveis são estas.
    fn measured(&mut self, id: window::Id, report: &Report) -> Vec<Step> {
        if !self.is(id) {
            return Vec::new();
        }
        self.height = Some(report.height);
        let mut steps = self.settle();
        if let Some(shown) = &mut self.shown {
            let regions = report.regions(shown.frame.zoom());
            // Depois de um tamanho novo a região vai de novo, mesmo igual. No arrasto vale a superfície
            // inteira: a medida fica guardada para quando ele acabar.
            let stale = regions != shown.regions || !steps.is_empty();
            shown.regions = regions;
            if stale && shown.drag.is_none() {
                steps.push(Step::Region(shown.id, shown.regions.clone()));
            }
        }
        steps
    }

    /// O jogador pegou a alça.
    fn grab(&mut self) -> Vec<Step> {
        let Some(shown) = &mut self.shown else { return Vec::new() };
        shown.drag = Some(Drag::default());
        vec![Step::Region(shown.id, vec![EVERYWHERE])]
    }

    /// O mouse andou, em unidades do HUD.
    fn pointer(&mut self, at: Point) -> Vec<Step> {
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let zoom = shown.frame.zoom();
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
        let wanted = Rect { x: shown.rect.x + pulled.0, y: shown.rect.y + pulled.1, ..shown.rect };
        // Preso à tela já durante o arrasto: soltar fora dela não pode perder o HUD.
        let wanted = overlay::hud_fit(shown.frame.screen, wanted, wanted.height);
        // Bateu na borda: a mão passa a segurar o HUD por onde ela está agora, em cada direção por si.
        let moved = (wanted.x - shown.rect.x, wanted.y - shown.rect.y);
        let held = |at: f64, grab: f64, pulled: i32, moved: i32| {
            if pulled == moved { grab } else { at - f64::from(moved) }
        };
        drag.grab = Some((
            held(at.0, grab.0, pulled.0, moved.0),
            held(at.1, grab.1, pulled.1, moved.1),
        ));
        if wanted == shown.rect {
            return Vec::new();
        }
        drag.settling = DRAG_SETTLE;
        drag.moved = true;
        shown.rect = wanted;
        vec![Step::Move(shown.id, shown.margins())]
    }

    /// O mouse está em `cursor`, na tela, em pixels de verdade: o arrasto do Windows, onde a janela só recebe o mouse
    /// enquanto ele está em cima dela ([`super::windowed::POLL_DRAG`]). A primeira vez só marca onde a mão segura o HUD;
    /// depois ele vai para onde a mão está, sem quadros para esperar (a posição não depende da janela, que anda). Preso à
    /// tela, e ao bater na borda a mão passa a segurá-lo por onde ela está, como no [`pointer`](Self::pointer).
    fn follow(&mut self, cursor: overlay::Point) -> Vec<Step> {
        let Some(shown) = &mut self.shown else { return Vec::new() };
        let Some(drag) = &mut shown.drag else { return Vec::new() };
        let Some(hold) = drag.hold else {
            drag.hold = Some(overlay::Point { x: cursor.x - shown.rect.x, y: cursor.y - shown.rect.y });
            return Vec::new();
        };
        let wanted = Rect { x: cursor.x - hold.x, y: cursor.y - hold.y, ..shown.rect };
        let wanted = overlay::hud_fit(shown.frame.screen, wanted, wanted.height);
        drag.hold = Some(overlay::Point { x: cursor.x - wanted.x, y: cursor.y - wanted.y });
        if wanted == shown.rect {
            return Vec::new();
        }
        drag.moved = true;
        shown.rect = wanted;
        vec![Step::Move(shown.id, shown.margins())]
    }

    /// Um quadro foi desenhado.
    fn frame(&mut self) {
        if let Some(drag) = self.shown.as_mut().and_then(|shown| shown.drag.as_mut()) {
            drag.settling = drag.settling.saturating_sub(1);
        }
    }

    /// O jogador soltou. Devolve o lugar novo, se o HUD saiu de onde estava, e o que pedir: a região volta a
    /// ser só a dos botões, e a altura pode ter mudado no caminho.
    fn release(&mut self) -> (Option<Rect>, Vec<Step>) {
        let Some(shown) = &mut self.shown else { return (None, Vec::new()) };
        let Some(drag) = shown.drag.take() else { return (None, Vec::new()) };
        let mut place = None;
        if drag.moved {
            let new = overlay::hud_unfit(shown.frame.screen, shown.rect, shown.frame.scale);
            shown.place = new;
            shown.pending = Some(new);
            place = Some(new);
        }
        let region = Step::Region(shown.id, shown.regions.clone());
        let mut steps = self.settle();
        steps.push(region);
        (place, steps)
    }

    /// A superfície deixou de existir. `true` = era o HUD, e ninguém pediu.
    fn closed(&mut self, id: window::Id) -> bool {
        let lost = self.is(id);
        if lost {
            self.shown = None;
        }
        lost
    }
}

/// Garante a âncora antes do primeiro HUD: uma superfície de 1×1, transparente, atrás de tudo, sem mouse
/// e sem teclado, que fica até o processo acabar. Só nasce quando há o que segurar.
fn anchored(anchor: &mut Option<window::Id>, steps: Vec<Step>) -> Vec<Step> {
    let monitor = steps.iter().find_map(|step| match step {
        Step::Open { monitor, .. } => Some(monitor.clone()),
        _ => None,
    });
    let Some(monitor) = monitor.filter(|_| anchor.is_none()) else { return steps };
    let id = *anchor.insert(window::Id::unique());
    std::iter::once(Step::Anchor { id, monitor }).chain(steps).collect()
}

// ───────────────────────── a conversa com o app ─────────────────────────

/// A caixa por onde os pedidos entram no motor: a assinatura do iced não aceita nada capturado, então
/// ela pega daqui, uma vez só.
static REQUESTS: OnceLock<Mutex<Option<UnboundedReceiver<Request>>>> = OnceLock::new();

fn requests() -> impl Stream<Item = Message> {
    let receiver = REQUESTS.get().and_then(|slot| slot.lock().ok()?.take());
    match receiver {
        Some(receiver) => receiver.map(Message::Request).left_stream(),
        None => stream::empty().right_stream(),
    }
}

/// Lê os pedidos até o app fechar o cano. Cano fechado é o app saindo **ou caindo**: nos dois casos este
/// processo termina junto, e nenhum HUD fica órfão na tela.
fn listen(input: impl BufRead, sender: &UnboundedSender<Request>) {
    for line in input.split(b'\n') {
        let Ok(line) = line else { break };
        if let Some(request) = wire::parse::<Request>(&String::from_utf8_lossy(&line)) {
            if sender.unbounded_send(request).is_err() {
                return;
            }
        }
    }
    let _ = sender.unbounded_send(Request::Quit);
}

/// Manda um recado ao app. Com o app morto não há a quem contar, e não há o que tratar.
fn reply(message: &Reply) {
    if let Some(text) = wire::line(message) {
        let mut out = std::io::stdout().lock();
        let _ = out.write_all(text.as_bytes()).and_then(|()| out.flush());
    }
}

/// Uma linha para o `debug.log`, que quem escreve é o app.
fn log(text: impl Into<String>) {
    reply(&Reply::Log(text.into()));
}

/// O processo dos overlays inteiro: é isto que o executável faz quando recebe
/// [`ARGUMENT`](super::ARGUMENT), seguido do caminho ([`Engine::from_arg`]). Devolve o código de saída.
///
/// Não abre bandeja, não lê a config, não toca no teclado e não escreve arquivo nenhum: só desenha o que o
/// app mandar e conta o que o jogador clicou.
pub fn child() -> i32 {
    let engine = Engine::from_arg(std::env::args().nth(2).as_deref());
    let (sender, receiver) = unbounded();
    if let Ok(mut slot) = REQUESTS.get_or_init(|| Mutex::new(None)).lock() {
        *slot = Some(receiver);
    }
    let reader = std::thread::Builder::new()
        .name("gde-pedidos".into())
        .spawn(move || listen(std::io::stdin().lock(), &sender));
    if let Err(err) = reader {
        log(format!("overlays: sem a thread dos pedidos ({err})"));
        return 1;
    }
    // O pacote tem `unwrap` no caminho. Sem isto o motivo da queda se perderia.
    log(format!("overlays: motor {}", engine.name()));
    match std::panic::catch_unwind(move || run(engine)) {
        Ok(Ok(())) => 0,
        Ok(Err(err)) => {
            log(format!("overlays: o motor parou ({err})"));
            1
        }
        Err(panic) => {
            log(format!("overlays: o motor entrou em pânico ({})", panic_text(&*panic)));
            101
        }
    }
}

/// O texto de um pânico, quando ele tem um.
fn panic_text(panic: &(dyn std::any::Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("sem motivo")
}

// ───────────────────────── o motor ─────────────────────────

/// Quanto um popup espera pelo tamanho antes de aparecer assim mesmo.
const SETTLE: Duration = Duration::from_millis(250);

#[derive(Default)]
pub(super) struct Stage {
    /// O caminho que traduz os passos.
    engine: Engine,
    hud: HudWindow,
    item: Popup<ItemFrame>,
    menu: Popup<MenuFrame>,
    /// A busca cujas variações estão à vista, no menu de regex.
    open: Option<usize>,
    anchor: Option<window::Id>,
    /// O último lugar do popup de item que o app ficou sabendo.
    told: Option<(window::Id, Rect)>,
    /// Quando o HUD foi pedido, até o primeiro desenho dele.
    opening: Option<Instant>,
    /// A janela de preço e a prévia do anúncio ao lado dela.
    price: Popup<PriceFrame>,
    tip: TipWindow,
    /// O último lugar da janela de preço que o app ficou sabendo.
    price_told: Option<(window::Id, Rect)>,
    /// O meio do olho da linha com a prévia (em unidades da janela de preço), para alinhar a prévia à linha.
    price_pointer: f32,
    /// A linha cujo olho o mouse acabou de achar: a posição dele vem numa pergunta ([`Message::TipAt`]).
    tip_wanted: Option<usize>,
    /// Os widgets de alarme e de nota.
    widgets: Widgets,
    /// As janelas que nascem encobertas (os popups e a prévia do anúncio) e já estão à mostra: ver [`Stage::curtain`].
    unveiled: Vec<window::Id>,
}

impl Stage {
    pub(super) fn new(engine: Engine) -> Self {
        Self { engine, ..Self::default() }
    }

    /// A própria janela de preço pede o teclado ao compositor enquanto o campo de número está aberto: o Wayland.
    fn keys_by_surface(&self) -> bool {
        #[cfg(target_os = "linux")]
        return self.engine == Engine::Layer;
        #[cfg(not(target_os = "linux"))]
        false
    }

    /// O teclado chega à janela de preço com o campo de número aberto? No Wayland pela própria superfície; no Windows
    /// pelo app, como atalhos. No X11 a janela nasce fora do gerenciador de janelas e nunca recebe o foco: o clique no
    /// número não abre campo nenhum.
    fn price_keys(&self) -> bool {
        cfg!(target_os = "windows") || self.keys_by_surface()
    }

    /// A janela de preço à vista, com o campo de número aberto.
    fn price_typing(&self) -> Option<window::Id> {
        let shown = self.price.shown.as_ref()?;
        let typing = shown.frame.pob.is_none() && shown.frame.view.plan.as_ref().is_some_and(|plan| plan.typing.is_some());
        typing.then_some(shown.id)
    }

    /// Onde a janela `id` está, na tela inteira. A janela comum se posiciona e cresce por aqui: quando o HUD cresce
    /// para cima, as margens não mudam, mas o canto de cima muda.
    pub(super) fn rect(&self, id: window::Id) -> Option<Rect> {
        self.hud
            .at(id)
            .map(|shown| shown.rect)
            .or_else(|| self.item.at(id).map(|shown| shown.rect))
            .or_else(|| self.menu.at(id).map(|shown| shown.rect))
            .or_else(|| self.price.at(id).map(|shown| shown.rect))
            .or_else(|| self.tip.at(id).map(|shown| shown.rect))
            .or_else(|| self.widgets.at(id).map(|(_, shown)| shown.rect))
    }

    /// O item da linha que a prévia do anúncio mostra agora. `None`: sem linha sob o mouse, ou a linha não tem prévia.
    fn tip_item(&self) -> Option<&gde_core::price::tip::TipItem> {
        let row = self.tip.shown.as_ref()?.row?;
        self.price.shown.as_ref()?.frame.view.result.rows.get(row)?.tip.as_ref()
    }

    /// A janela `id` está sem nada a mostrar? É o popup (de item, de menu, de preço) escondido até assentar, e a prévia
    /// do anúncio sem linha sob o mouse ou ainda medindo a linha nova. `None`: a janela não é das que se escondem (o
    /// HUD e os widgets desenham desde o primeiro quadro) ou o motor não é mais dono dela.
    ///
    /// É a mesma conta do [`view`]: o que aqui é "sem nada a mostrar", lá não desenha.
    fn blank(&self, id: window::Id) -> Option<bool> {
        let popup = self
            .item
            .at(id)
            .map(|shown| shown.settled)
            .or_else(|| self.menu.at(id).map(|shown| shown.settled))
            .or_else(|| self.price.at(id).map(|shown| shown.settled));
        let tip = || self.tip.at(id).map(|shown| shown.settled && self.tip_item().is_some());
        popup.or_else(tip).map(|shows| !shows)
    }

    /// A cortina da janela comum no Windows: o que encobrir e o que descobrir depois de uma mensagem, como
    /// `(janela, encobrir?)`. Quem traduz é o [`windowed::veil`](super::windowed::veil).
    ///
    /// Lá a janela não tem transparência (`overlays/windowed.rs`), e a que não desenha nada é um retângulo preto por
    /// cima do jogo. Por isso toda janela que pode ficar sem nada a mostrar ([`Stage::blank`]) nasce encoberta, e:
    ///
    /// - é **descoberta** quando chega dela a medida de um conteúdo já desenhado (`drawn`): a medida sai junto com o
    ///   desenho, então a janela aparece com o conteúdo pronto, e nunca antes de nascer (o iced esqueceria o pedido);
    /// - é **encoberta** de novo quando volta a não ter o que mostrar: outro item no mesmo popup, o mouse fora do olho.
    ///
    /// A janela que fechou só sai da lista: não há mais o que encobrir.
    fn curtain(&mut self, drawn: Option<window::Id>) -> Vec<(window::Id, bool)> {
        let mut changes = Vec::new();
        let mut unveiled = std::mem::take(&mut self.unveiled);
        unveiled.retain(|&id| match self.blank(id) {
            Some(false) => true,
            Some(true) => {
                changes.push((id, true));
                false
            }
            None => false,
        });
        if let Some(id) = drawn.filter(|id| self.blank(*id) == Some(false) && !unveiled.contains(id)) {
            unveiled.push(id);
            changes.push((id, false));
        }
        self.unveiled = unveiled;
        changes
    }
}

#[derive(Debug, Clone)]
pub(super) enum Message {
    Request(Request),
    Hud(hud::Message),
    Item(item::Message),
    Menu(menu::Message),
    Price(price::Message),
    /// Onde está o olho da linha com a prévia (`None`: fora da janela, ou todo fora da rolagem).
    TipAt(usize, Option<iced::Rectangle>),
    /// Uma tecla, com um menu à vista.
    Key(menu::Key),
    /// Uma tecla de número numa janela, com o campo de número da janela de preço aberto (Wayland).
    PriceKey(window::Id, price::TypeKey),
    Measured(window::Id, Report),
    /// Um popup está esperando o tamanho há tempo demais.
    Overdue,
    Pointer(Point),
    Released,
    Frame,
    Closed(window::Id),
    /// Uma janela comum acabou de abrir (o iced já a conhece): ver [`Stage::opened`].
    Opened(window::Id),
    /// Um pedido ao compositor. Quem trata é o motor, não o `update`.
    #[cfg(target_os = "linux")]
    Layer(iced_layershell::actions::LayerShellCustomActionWithId),
    /// Um widget: a alça ou um botão.
    Widget(window::Id, widget::Message),
    /// O mouse andou durante o arrasto de um widget.
    WidgetPointer(window::Id, Point),
    WidgetReleased(window::Id),
    /// Hora de perguntar ao sistema pelo mouse, durante o arrasto do HUD ou de um widget no Windows
    /// ([`windowed::POLL_DRAG`]).
    ///
    /// [`windowed::POLL_DRAG`]: super::windowed::POLL_DRAG
    Held,
}

/// Os passos, na ordem em que foram pedidos, pelo caminho em uso. A janela comum precisa, de cada janela, do lugar
/// na tela, do zoom (o iced multiplica por ele o tamanho que recebe) e de saber se ela nasce encoberta
/// ([`Stage::curtain`]).
fn perform(stage: &Stage, steps: Vec<Step>) -> Task<Message> {
    match stage.engine {
        #[cfg(target_os = "linux")]
        Engine::Layer => super::layer::perform(steps),
        _ => super::windowed::perform(steps, |id| super::windowed::Place {
            rect: stage.rect(id),
            zoom: scale(stage, id),
            veiled: stage.blank(id).is_some(),
        }),
    }
}

/// O nome de cada overlay no `debug.log`.
const fn name_of(kind: Overlay) -> &'static str {
    match kind {
        Overlay::Hud => "HUD",
        Overlay::Item => "popup de item",
        Overlay::MacroMenu => "menu de macros",
        Overlay::RegexMenu => "menu de regex",
        Overlay::Price => "janela de preço",
        Overlay::AlarmWidget => "alarme",
        Overlay::NoteWidget => "nota",
        Overlay::BuildCard => "card da build",
        Overlay::BuildNotice => "aviso de etapa",
    }
}

impl Stage {
    fn note(&mut self, kind: Overlay, steps: &[Step]) {
        let name = name_of(kind);
        for step in steps {
            match step {
                Step::Open { size, margins, monitor, .. } => {
                    if kind == Overlay::Hud {
                        self.opening = Some(Instant::now());
                    }
                    log(format!(
                        "overlays: {name} à vista em {} ({}x{}, {} da esquerda, {} de baixo)",
                        if monitor.is_empty() { "(monitor do compositor)" } else { monitor },
                        size.0,
                        size.1,
                        margins.left,
                        margins.bottom
                    ));
                }
                Step::Close(_) => log(format!("overlays: {name} escondido")),
                // Só que pediu ou soltou: nenhuma tecla passa por aqui.
                Step::Keyboard(_, on) => {
                    log(format!("overlays: {name} {}", if *on { "com o teclado (campo de número)" } else { "soltou o teclado" }));
                }
                Step::Anchor { .. } | Step::Size(..) | Step::Move(..) | Step::Region(..) => {}
            }
        }
    }

    /// O que uma tecla faz, com um menu à vista.
    fn key(&mut self, key: menu::Key) {
        let Some(shown) = &mut self.menu.shown else { return };
        let rows = match &shown.frame {
            MenuFrame::Macros(frame) => frame.rows.len(),
            MenuFrame::Regex(frame) => quick::rows(&frame.items, self.open),
        };
        match key.act(shown.selected, rows) {
            menu::Act::Nothing => {}
            menu::Act::Select(row) => shown.selected = row,
            menu::Act::Run(row) => self.pick(row),
            menu::Act::Close => reply(&Reply::Event(Event::MenuClose)),
        }
    }

    /// O jogador escolheu uma linha do menu.
    fn pick(&mut self, row: usize) {
        let Some(shown) = &mut self.menu.shown else { return };
        match &shown.frame {
            MenuFrame::Macros(_) => reply(&Reply::Event(Event::Macro(row))),
            MenuFrame::Regex(frame) => match quick::choose(&frame.items, self.open, row) {
                Choice::Nothing => {}
                Choice::Open(item) => {
                    self.open = Some(item);
                    shown.selected = 0;
                }
                Choice::Pick { id, variant } => reply(&Reply::Event(Event::Regex { id, variant })),
            },
        }
    }

    /// O layout de uma das janelas mudou.
    fn measured(&mut self, id: window::Id, report: &Report) -> Vec<Step> {
        if self.hud.is(id) {
            if let Some(since) = self.opening.take() {
                log(format!("overlays: primeiro desenho do HUD em {} ms", since.elapsed().as_millis()));
            }
            return self.hud.measured(id, report);
        }
        if self.item.at(id).is_some() {
            let steps = self.item.measured(id, report);
            // O app precisa saber onde ele está: com o mouse em cima, ele não some.
            let place = self.item.at(id).map(|shown| (id, shown.rect));
            if place != self.told {
                self.told = place;
                if let Some((_, rect)) = place {
                    reply(&Reply::Event(Event::ItemPlaced(rect)));
                }
            }
            return steps;
        }
        if self.price.at(id).is_some() {
            let steps = self.price.measured(id, report);
            let place = self.price.at(id).map(|shown| (id, shown.rect));
            if place != self.price_told {
                self.price_told = place;
                if let Some((_, rect)) = place {
                    reply(&Reply::Event(Event::PricePlaced(rect)));
                }
            }
            return steps;
        }
        if self.tip.at(id).is_some() {
            let Some(shown) = &self.price.shown else { return Vec::new() };
            let (screen, zoom) = (shown.frame.spot.screen, shown.frame.zoom());
            return self.tip.measured(id, report, shown.rect, screen, zoom);
        }
        if let Some(steps) = self.widgets.measured(id, report) {
            return steps;
        }
        self.menu.measured(id, report)
    }

    /// O mouse entrou (ou saiu) no olho de uma linha da janela de preço.
    fn tip(&mut self, row: Option<usize>) -> Vec<Step> {
        let Some(shown) = &self.price.shown else { return Vec::new() };
        let zoom = shown.frame.zoom();
        let row_top = (f64::from(self.price_pointer) * zoom).round() as i32 - (10.0 * zoom).round() as i32;
        let spot = &shown.frame.spot;
        self.tip.point(row, shown.frame.serial, shown.rect, spot.screen, zoom, row_top, &spot.monitor)
    }

    /// De quem é esta janela.
    fn owner(&self, id: window::Id) -> Overlay {
        if self.hud.is(id) {
            Overlay::Hud
        } else if self.item.at(id).is_some() {
            Overlay::Item
        } else if self.price.at(id).is_some() || self.tip.at(id).is_some() {
            Overlay::Price
        } else if let Some((kind, _)) = self.widgets.at(id) {
            WidgetsFrame::overlay(kind)
        } else {
            self.menu.at(id).map_or(Overlay::MacroMenu, |shown| shown.frame.kind())
        }
    }

    /// A superfície deixou de existir. O nome do overlay, se ninguém tinha pedido.
    fn closed(&mut self, id: window::Id) -> Option<Overlay> {
        if self.anchor == Some(id) {
            self.anchor = None;
        }
        if self.hud.closed(id) {
            return Some(Overlay::Hud);
        }
        if self.item.closed(id) {
            return Some(Overlay::Item);
        }
        if self.price.closed(id) || self.tip.closed(id) {
            return Some(Overlay::Price);
        }
        if let Some(kind) = self.widgets.closed(id) {
            return Some(WidgetsFrame::overlay(kind));
        }
        let menu = self.menu.at(id).map(|shown| shown.frame.kind());
        self.menu.closed(id);
        menu
    }

    /// Uma janela comum acabou de abrir. Se nenhum overlay é mais dono dela, ela fecha agora.
    ///
    /// Abrir uma janela no iced é um pedido que a biblioteca de janelas atende depois, e o fechar de uma janela que
    /// ainda não nasceu é esquecido em silêncio. O app pode mandar mostrar e esconder no mesmo instante (o popup de um
    /// waystone pela omnikey, com o mouse já saindo: visto em 18/12/2026): o motor esquecia a janela ao pedir o fechar, e
    /// ela nascia em seguida, sem dono, um quadrado preto por cima do jogo até o processo acabar.
    fn opened(&self, id: window::Id) -> Vec<Step> {
        if self.rect(id).is_some() || self.anchor == Some(id) {
            return Vec::new();
        }
        vec![Step::Close(id)]
    }
}

pub(super) fn update(stage: &mut Stage, message: Message) -> Task<Message> {
    // A medida de um conteúdo já desenhado: a janela dela acabou de pôr na tela o que tem a mostrar.
    let drawn = match &message {
        Message::Measured(id, report) if !report.hidden => Some(*id),
        _ => None,
    };
    let task = react(stage, message);
    stage.curtain(drawn).into_iter().map(|(id, veiled)| super::windowed::veil(id, veiled)).fold(task, Task::chain)
}

/// O que cada mensagem faz. A cortina da janela comum vem depois, no [`update`].
fn react(stage: &mut Stage, message: Message) -> Task<Message> {
    let (kind, steps) = match message {
        Message::Request(Request::Quit) => return iced::exit(),
        Message::Request(Request::Ping(number)) => {
            reply(&Reply::Pong(number));
            return Task::none();
        }
        Message::Request(Request::Hud(frame)) => {
            (Overlay::Hud, stage.hud.update(frame.map(|frame| *frame)))
        }
        Message::Request(Request::Item(frame)) => {
            (Overlay::Item, stage.item.update(frame.map(|frame| *frame)))
        }
        Message::Request(Request::Price(frame)) => {
            let mut steps = Vec::new();
            // Outra checagem, ou nenhuma: a prévia da anterior não serve.
            let serial = frame.as_ref().map(|frame| frame.serial);
            if serial.is_none() {
                steps.extend(stage.tip.hide());
            } else if stage.price.shown.as_ref().map(|shown| shown.frame.serial) != serial {
                if let Some(tip) = &mut stage.tip.shown {
                    tip.row = None;
                }
            }
            let before = stage.price_typing();
            steps.extend(stage.price.update(frame.map(|frame| *frame)));
            steps.extend(price_keyboard(stage, before));
            (Overlay::Price, steps)
        }
        Message::PriceKey(id, key) => {
            if stage.price_typing() == Some(id) {
                reply(&Reply::Event(Event::Price(price::PriceCommand::Type(key))));
            }
            return Task::none();
        }
        Message::Price(price::Message::Command(command)) => {
            reply(&Reply::Event(Event::Price(command)));
            return Task::none();
        }
        // O mouse entrou no olho de uma linha: pergunta onde ele está e só então mostra a prévia. Até 10/12/2026 a
        // janela ouvia cada movimento do mouse em cima dela, e cada um refazia todas as janelas dos overlays.
        Message::Price(price::Message::Tip(Some(row))) => {
            stage.tip_wanted = Some(row);
            return measure::visible_bounds(price::eye_id(row)).map(move |bounds| Message::TipAt(row, bounds));
        }
        Message::Price(price::Message::Tip(None)) => {
            stage.tip_wanted = None;
            (Overlay::Price, stage.tip(None))
        }
        Message::TipAt(row, bounds) => {
            // O mouse já saiu do olho (ou foi para outro) antes da resposta chegar.
            if stage.tip_wanted != Some(row) {
                return Task::none();
            }
            // Sem o olho à vista (a lista mudou antes da resposta: chegaram resultados, a linha rolou para fora),
            // não há altura certa para a prévia: ela não aparece, em vez de abrir na altura da linha de antes (ou no
            // alto da janela). O mouse voltando ao olho pergunta de novo.
            let Some(bounds) = bounds else {
                stage.tip_wanted = None;
                return Task::none();
            };
            stage.price_pointer = bounds.center_y();
            (Overlay::Price, stage.tip(Some(row)))
        }
        Message::Request(Request::Menu(frame)) => {
            // Menu novo começa na lista, e não nas variações de quem o jogador abriu da última vez.
            let serial = |frame: &MenuFrame| frame.serial();
            let before = stage.menu.shown.as_ref().map(|shown| serial(&shown.frame));
            if frame.as_deref().map(serial) != before {
                stage.open = None;
            }
            let kind = |frame: &MenuFrame| frame.kind();
            let shown = stage.menu.shown.as_ref().map(|shown| kind(&shown.frame));
            let kind = frame.as_deref().map(kind).or(shown).unwrap_or(Overlay::MacroMenu);
            // Um menu que vira o outro não abre janela: sem isto a troca não apareceria no registro.
            if frame.is_some() && shown.is_some_and(|shown| shown != kind) {
                log(format!("overlays: o menu virou o {}", name_of(kind)));
            }
            (kind, stage.menu.update(frame.map(|frame| *frame)))
        }
        Message::Hud(message) => match message.command() {
            Some(command) => {
                reply(&Reply::Event(Event::Command(command)));
                return Task::none();
            }
            None => {
                let mut steps = stage.hud.grab();
                // No Windows a mão já marca onde segura o HUD, com o botão ainda apertado em cima dele (fora do
                // Windows o `held` responde sempre `None`).
                if let Some(cursor) = super::windowed::held() {
                    steps.extend(stage.hud.follow(cursor));
                }
                (Overlay::Hud, steps)
            }
        },
        Message::Item(message) => {
            reply(&Reply::Event(Event::Item(message)));
            return Task::none();
        }
        Message::Menu(menu::Message::Run(row)) => {
            stage.pick(row);
            return Task::none();
        }
        Message::Menu(menu::Message::Hover(row)) => {
            if let Some(shown) = &mut stage.menu.shown {
                shown.selected = row;
            }
            return Task::none();
        }
        Message::Key(key) | Message::Request(Request::MenuKey(key)) => {
            stage.key(key);
            return Task::none();
        }
        Message::Measured(id, report) => {
            (stage.owner(id), stage.measured(id, &report))
        }
        Message::Overdue => {
            stage.item.give_up_settling();
            stage.menu.give_up_settling();
            stage.price.give_up_settling();
            stage.tip.give_up_settling();
            return Task::none();
        }
        Message::Pointer(at) => (Overlay::Hud, stage.hud.pointer(at)),
        Message::Released => hud_released(stage),
        Message::Frame => {
            stage.hud.frame();
            stage.widgets.frame();
            return Task::none();
        }
        Message::Closed(id) => {
            if let Some(kind) = stage.closed(id) {
                log(format!("overlays: o compositor fechou o {}", name_of(kind)));
                reply(&Reply::Event(Event::Lost));
            }
            return Task::none();
        }
        Message::Opened(id) => {
            let steps = stage.opened(id);
            if !steps.is_empty() {
                log("overlays: uma janela terminou de abrir já sem dono e foi fechada");
            }
            return perform(stage, steps);
        }
        // O motor já atendeu antes de chegar aqui.
        #[cfg(target_os = "linux")]
        Message::Layer(_) => return Task::none(),
        Message::Request(Request::Widgets(frame)) => {
            let mut all = Vec::new();
            for (kind, steps) in stage.widgets.update(frame.map(|frame| *frame)) {
                let steps = anchored(&mut stage.anchor, steps);
                stage.note(WidgetsFrame::overlay(kind), &steps);
                all.extend(steps);
            }
            return perform(stage, all);
        }
        Message::Widget(id, widget::Message::Grab) => {
            let mut steps = stage.widgets.grab(id);
            // No Windows a mão já marca onde segura o widget, com o botão ainda apertado em cima dele. Fora do Windows o
            // `held` responde sempre `None`, e o arrasto segue pelo mouse que chega à janela.
            if let Some(cursor) = super::windowed::held() {
                steps.extend(stage.widgets.follow(id, cursor));
            }
            (stage.owner(id), steps)
        }
        Message::Widget(_, widget::Message::Do(command)) => {
            reply(&Reply::Event(Event::Widget(command)));
            return Task::none();
        }
        Message::WidgetPointer(id, at) => (stage.owner(id), stage.widgets.pointer(id, at)),
        Message::WidgetReleased(id) => widget_released(stage, id),
        Message::Held => {
            let cursor = super::windowed::held();
            if stage.hud.dragging() {
                match cursor {
                    Some(cursor) => (Overlay::Hud, stage.hud.follow(cursor)),
                    None => hud_released(stage),
                }
            } else {
                let Some(id) = stage.widgets.dragged() else { return Task::none() };
                match cursor {
                    Some(cursor) => (stage.owner(id), stage.widgets.follow(id, cursor)),
                    None => widget_released(stage, id),
                }
            }
        }
    };
    let steps = anchored(&mut stage.anchor, steps);
    stage.note(kind, &steps);
    perform(stage, steps)
}

/// O jogador soltou o HUD: o lugar novo vai para a janela principal, se ele saiu de onde estava.
fn hud_released(stage: &mut Stage) -> (Overlay, Vec<Step>) {
    let (place, steps) = stage.hud.release();
    if let Some(place) = place {
        log(format!("overlays: HUD arrastado para {},{}", place.x, place.y));
        reply(&Reply::Event(Event::Moved(place)));
    }
    (Overlay::Hud, steps)
}

/// O jogador soltou o widget: o canto novo vai para a janela principal, se ele saiu do lugar.
fn widget_released(stage: &mut Stage, id: window::Id) -> (Overlay, Vec<Step>) {
    let (place, steps) = stage.widgets.release(id);
    if let Some((kind, at)) = place {
        log(format!("overlays: {} arrastado para {},{}", name_of(WidgetsFrame::overlay(kind)), at.x, at.y));
        reply(&Reply::Event(Event::WidgetMoved(kind, at)));
    }
    (stage.owner(id), steps)
}

/// A janela de preço pede ou solta o teclado quando o campo de número abre ou fecha (só no Wayland). `before`: a janela
/// que estava com o campo aberto antes do retrato novo. Janela que fechou leva o teclado junto; janela nova nasce sem.
fn price_keyboard(stage: &Stage, before: Option<window::Id>) -> Option<Step> {
    if !stage.keys_by_surface() {
        return None;
    }
    let id = stage.price.shown.as_ref()?.id;
    let now = stage.price_typing() == Some(id);
    (now != (before == Some(id))).then_some(Step::Keyboard(id, now))
}

/// O tema de um overlay: a escala de texto sai da largura dele, e os ícones do tamanho de um pixel.
fn theme_for(rect: Rect, zoom: f64) -> Theme {
    let zoom = zoom as f32;
    Theme::for_width(rect.width as f32 / zoom).at(zoom)
}

pub(super) fn view(stage: &Stage, id: window::Id) -> Element<'_, Message> {
    if let Some(shown) = stage.hud.at(id) {
        let frame = &shown.frame;
        let theme = theme_for(frame.place, frame.zoom());
        let pace = Pace::overlay(frame.motion);
        let content = hud::view(theme, frame.dict(), pace, &frame.snap).map(Message::Hud);
        return measure::measure(content, move |report| Message::Measured(id, report)).into();
    }
    if let Some(shown) = stage.item.at(id) {
        let frame = &shown.frame;
        let theme = theme_for(shown.rect, frame.zoom());
        let content = item::view(theme, frame.dict(), Pace::overlay(frame.motion), frame)
            .map(Message::Item);
        return measure::measure(content, move |report| Message::Measured(id, report))
            .hidden(!shown.settled)
            .key(frame.serial)
            .into();
    }
    if let Some(shown) = stage.price.at(id) {
        let frame = &shown.frame;
        let theme = theme_for(shown.rect, frame.zoom());
        let content =
            price::view(theme, frame.dict(), Pace::overlay(frame.motion), frame, stage.price_keys()).map(Message::Price);
        return measure::measure(content, move |report| Message::Measured(id, report))
            .hidden(!shown.settled)
            .key(frame.serial)
            .into();
    }
    if let Some(shown) = stage.tip.at(id) {
        let (Some(price), Some(item)) = (&stage.price.shown, stage.tip_item()) else { return Space::new().into() };
        let theme = theme_for(shown.rect, price.frame.zoom());
        return measure::measure(price::tip(theme, item), move |report| Message::Measured(id, report))
            .hidden(!shown.settled)
            .key(shown.key())
            .into();
    }
    if let Some(shown) = stage.menu.at(id) {
        let zoom = shown.frame.zoom();
        let theme = theme_for(shown.rect, zoom);
        let content = match &shown.frame {
            MenuFrame::Macros(frame) => {
                macros::view(theme, Dictionary::new(frame.lang), frame, shown.selected)
            }
            MenuFrame::Regex(frame) => {
                quick::view(theme, Dictionary::new(frame.lang), frame, stage.open, shown.selected)
            }
        };
        return measure::measure(content.map(Message::Menu), move |report| Message::Measured(id, report))
            .hidden(!shown.settled)
            .key(shown.frame.serial())
            .into();
    }
    if let Some((kind, shown)) = stage.widgets.at(id) {
        let frame = &shown.frame;
        let theme = theme_for(shown.rect, frame.zoom(kind));
        let content = match kind {
            gde_core::tools::WidgetKind::Alarm => {
                widget_alarm::view(theme, frame.dict(), Pace::overlay(frame.motion), frame)
            }
            gde_core::tools::WidgetKind::Note => widget_note::view(theme, frame.dict(), frame),
            gde_core::tools::WidgetKind::Build => widget_build::view(theme, frame.dict(), frame),
            gde_core::tools::WidgetKind::Notice => {
                widget_build::notice(theme, frame.dict(), Pace::overlay(frame.motion), frame)
            }
        };
        return measure::measure(content.map(move |message| Message::Widget(id, message)), move |report| {
            Message::Measured(id, report)
        })
        .into();
    }
    Space::new().into()
}

pub(super) fn scale(stage: &Stage, id: window::Id) -> f32 {
    let hud = stage.hud.at(id).map(|shown| shown.frame.zoom());
    let item = stage.item.at(id).map(|shown| shown.frame.zoom());
    let menu = stage.menu.at(id).map(|shown| shown.frame.zoom());
    let price = stage.price.shown.as_ref().filter(|_| stage.price.at(id).is_some() || stage.tip.at(id).is_some());
    let widget = stage.widgets.at(id).map(|(kind, shown)| shown.frame.zoom(kind));
    let zoom = hud.or(item).or(menu).or(price.map(|shown| shown.frame.zoom())).or(widget).unwrap_or(1.0) as f32;
    // No Windows o iced ainda multiplica pela escala de tela do sistema: ela sai daqui (`windowed::os_scale`).
    zoom / super::windowed::os_scale(stage.rect(id))
}

pub(super) fn subscription(stage: &Stage) -> Subscription<Message> {
    let mut subscriptions =
        vec![Subscription::run(requests), window::close_events().map(Message::Closed)];
    // O mouse e os quadros só interessam durante o arrasto: fora dele o HUD não pede nada à placa. No Windows, o
    // arrasto (do HUD ou de um widget) pergunta ao sistema pelo mouse, num relógio que só corre enquanto ele dura.
    if super::windowed::POLL_DRAG {
        if stage.hud.dragging() || stage.widgets.dragging() {
            subscriptions.push(iced::time::every(HELD_TICK).map(|_| Message::Held));
        }
    } else if stage.hud.dragging() {
        subscriptions.push(event::listen_with(pointer));
        subscriptions.push(window::frames().map(|_| Message::Frame));
    }
    // As teclas, só com o menu à vista.
    if stage.menu.shown.is_some() {
        subscriptions.push(event::listen_with(key));
    }
    // As teclas de número, só com o campo da janela de preço aberto, onde a própria janela pega o teclado.
    if stage.keys_by_surface() && stage.price_typing().is_some() {
        subscriptions.push(event::listen_with(price_key));
    }
    // O arrasto de um widget fora do Windows, como o do HUD.
    if !super::windowed::POLL_DRAG && stage.widgets.dragging() {
        subscriptions.push(event::listen_with(widget_pointer));
        subscriptions.push(window::frames().map(|_| Message::Frame));
    }
    if stage.item.settling() || stage.menu.settling() || stage.price.settling() || stage.tip.settling() {
        subscriptions.push(iced::time::every(SETTLE).map(|_| Message::Overdue));
    }
    Subscription::batch(subscriptions)
}

/// Uma tecla apertada, se for uma das do menu. Nenhuma outra sai daqui.
fn key(event: iced::Event, _: event::Status, _: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, modifiers, repeat, .. }) = event
    else {
        return None;
    };
    menu::Key::of(&key, physical_key, modifiers)
        .filter(|key| !repeat || key.repeats())
        .map(Message::Key)
}

/// Uma tecla apertada, se for uma das do campo de número. Nenhuma outra sai daqui, e nenhuma é guardada.
fn price_key(event: iced::Event, _: event::Status, id: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, physical_key, modifiers, repeat, .. }) = event
    else {
        return None;
    };
    price::TypeKey::of(&key, physical_key, modifiers)
        .filter(|key| !repeat || key.repeats())
        .map(|key| Message::PriceKey(id, key))
}

fn pointer(event: iced::Event, _: event::Status, _: window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::Pointer(position)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::Released),
        // Com o botão apertado o ponteiro não sai da superfície: se saiu, o botão foi solto e o aviso se
        // perdeu. Sem isto o HUD ficaria grudado no mouse, recebendo todos os cliques.
        iced::Event::Mouse(mouse::Event::CursorLeft) => Some(Message::Released),
        _ => None,
    }
}

/// O mouse durante o arrasto de um widget, com a janela de onde veio.
fn widget_pointer(event: iced::Event, _: event::Status, id: window::Id) -> Option<Message> {
    match event {
        iced::Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::WidgetPointer(id, position)),
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left) | mouse::Event::CursorLeft) => {
            Some(Message::WidgetReleased(id))
        }
        _ => None,
    }
}

/// Roda o motor pelo caminho escolhido até o app fechar o cano.
fn run(engine: Engine) -> Result<(), String> {
    match engine {
        #[cfg(target_os = "linux")]
        Engine::Layer => super::layer::run().map_err(|err| err.to_string()),
        _ => super::windowed::run().map_err(|err| err.to_string()),
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::{Hud, Motion};
    use gde_core::hud::HudSnapshot;
    use gde_core::overlay::Screen;
    use gde_core::UiLang;

    use crate::overlays::{MacroFrame, RegexFrame, Spot};

    const QHD: Screen = Screen::new(2560, 1440);

    fn quadro() -> HudFrame {
        HudFrame {
            snap: HudSnapshot::default(),
            lang: UiLang::PtBr,
            names: Default::default(),
            motion: Motion::Full,
            monitor: "DP-1".into(),
            screen: QHD,
            scale: 1.0,
            place: HudFrame::place_for(QHD, &Hud::default()),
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

    /// O HUD aberto e já medido.
    fn aberto(height: f32) -> (HudWindow, window::Id) {
        let mut hud = HudWindow::default();
        hud.update(Some(quadro()));
        let id = hud.shown.as_ref().unwrap().id;
        hud.measured(id, &medida(height));
        (hud, id)
    }

    fn rect(hud: &HudWindow) -> Rect {
        hud.shown.as_ref().unwrap().rect
    }

    /// Leva o HUD `(dx, dy)` pixels, como o mouse faria.
    fn arrasta(hud: &mut HudWindow, dx: f32, dy: f32) {
        let zoom = quadro().zoom() as f32;
        hud.grab();
        hud.pointer(Point::new(10.0, 10.0));
        hud.pointer(Point::new(10.0 + dx / zoom, 10.0 + dy / zoom));
    }

    #[test]
    fn o_hud_nasce_embaixo_no_meio_e_no_monitor_do_jogo() {
        let mut hud = HudWindow::default();
        let passos = hud.update(Some(quadro()));
        let [Step::Open { size, margins, monitor, .. }] = passos.as_slice() else { panic!("{passos:?}") };
        assert_eq!(*size, (528, 360), "o tamanho de 1440p");
        assert_eq!(*margins, Margins { bottom: 0, left: (2560 - 528) / 2 });
        assert_eq!(monitor, "DP-1");
    }

    /// Retrato novo com a mesma altura não pede nada ao compositor.
    #[test]
    fn retrato_novo_nao_reposiciona() {
        let (mut hud, _) = aberto(250.0);
        let outro = HudFrame { snap: HudSnapshot { area_name: "x".into(), ..Default::default() }, ..quadro() };
        assert!(hud.update(Some(outro)).is_empty());
    }

    /// A altura segue o conteúdo, e a borda de baixo não se mexe: o passo que antes seria cortado cabe.
    #[test]
    fn a_altura_segue_o_conteudo_sem_mexer_a_borda_de_baixo() {
        let (mut hud, id) = aberto(250.0);
        assert_eq!(rect(&hud).height, 300, "250 × 1,2");
        let passos = hud.measured(id, &medida(351.0));
        assert!(matches!(passos[0], Step::Size(_, (528, 422))), "{passos:?}");
        assert!(!passos.iter().any(|p| matches!(p, Step::Move(..))), "só a altura muda: {passos:?}");
        assert!(matches!(passos.last(), Some(Step::Region(..))), "a região vai depois do tamanho");
        assert_eq!(rect(&hud).bottom(), 1440);
    }

    #[test]
    fn a_regiao_so_vai_quando_muda() {
        let (mut hud, id) = aberto(250.0);
        assert!(hud.measured(id, &medida(250.0)).is_empty());
        let outra = Report { hits: Vec::new(), ..medida(250.0) };
        assert_eq!(hud.measured(id, &outra), vec![Step::Region(id, Vec::new())]);
    }

    /// O pacote guarda para sempre o pedido feito a uma superfície morta: nenhum pode sair.
    #[test]
    fn superficie_fechada_nao_recebe_pedido_nenhum() {
        let (mut hud, id) = aberto(250.0);
        assert_eq!(hud.update(None), vec![Step::Close(id)]);
        assert!(hud.update(None).is_empty(), "esconder duas vezes é uma só");
        assert!(hud.measured(id, &medida(300.0)).is_empty(), "medida atrasada");
        assert!(hud.settle().is_empty());
        assert!(hud.pointer(Point::ORIGIN).is_empty());
        assert!(hud.follow(overlay::Point::default()).is_empty());
        assert!(hud.grab().is_empty());
        assert_eq!(hud.release(), (None, Vec::new()));
        assert!(!hud.closed(id), "o fechamento que nós pedimos não é perda");
    }

    #[test]
    fn o_compositor_fechar_o_hud_e_contado() {
        let (mut hud, id) = aberto(250.0);
        assert!(hud.closed(id));
        // E a janela principal pode mandar abrir de novo.
        assert!(matches!(hud.update(Some(quadro())).as_slice(), [Step::Open { .. }]));
    }

    /// O HUD que reaparece nasce da altura que tinha.
    #[test]
    fn o_hud_reaparece_do_tamanho_que_tinha() {
        let (mut hud, _) = aberto(250.0);
        hud.update(None);
        let passos = hud.update(Some(quadro()));
        assert!(matches!(passos.as_slice(), [Step::Open { size: (528, 300), .. }]), "{passos:?}");
    }

    /// Superfície não troca de monitor: fecha uma e abre outra.
    #[test]
    fn outro_monitor_abre_outra_superficie() {
        let (mut hud, id) = aberto(250.0);
        let tela = Screen { x: 2560, y: 0, width: 1920, height: 1080 };
        let outro = HudFrame {
            monitor: "HDMI-A-1".into(),
            screen: tela,
            place: HudFrame::place_for(tela, &Hud::default()),
            ..quadro()
        };
        let passos = hud.update(Some(outro));
        assert_eq!(passos[0], Step::Close(id));
        let Step::Open { margins, size, .. } = &passos[1] else { panic!("{passos:?}") };
        // As margens são da tela, não da área de trabalho inteira.
        assert_eq!((margins.left, size.0), ((1920 - 396) / 2, 396));
    }

    #[test]
    fn arrastar_leva_o_hud_e_avisa_o_lugar_novo() {
        let (mut hud, _) = aberto(250.0);
        let antes = rect(&hud);
        arrasta(&mut hud, -100.0, -60.0);
        let depois = rect(&hud);
        assert_eq!((depois.x, depois.y), (antes.x - 100, antes.y - 60));
        let lugar = hud.release().0.expect("saiu do lugar");
        assert_eq!((lugar.x, lugar.bottom()), (depois.x, depois.bottom()));
        assert_eq!(lugar.height, 360, "o lugar vai para o arquivo com a altura fixa");
        assert!(!hud.dragging());
    }

    /// Um mouse de verdade segurando a alça: ele tem um lugar na tela e não sabe do HUD. O que o HUD recebe é
    /// a posição dele **relativa à superfície**, e a superfície só chega ao lugar novo depois dos quadros.
    struct Mao {
        x: f32,
        y: f32,
    }

    impl Mao {
        fn pega(hud: &mut HudWindow) -> Self {
            let onde = rect(hud);
            let mao = Self { x: onde.x as f32 + 28.0, y: onde.y as f32 + 20.0 };
            hud.grab();
            mao.conta(hud);
            mao
        }

        fn conta(&self, hud: &mut HudWindow) {
            let onde = rect(hud);
            let zoom = quadro().zoom() as f32;
            hud.pointer(Point::new((self.x - onde.x as f32) / zoom, (self.y - onde.y as f32) / zoom));
        }

        /// Anda até um ponto, aos poucos. O ponteiro para na borda do monitor, como o de verdade.
        fn vai(&mut self, hud: &mut HudWindow, x: f32, y: f32) {
            let (de_x, de_y) = (self.x, self.y);
            for passo in 1..=20 {
                let t = passo as f32 / 20.0;
                self.x = (de_x + (x - de_x) * t).clamp(0.0, 2559.0);
                self.y = (de_y + (y - de_y) * t).clamp(0.0, 1439.0);
                self.conta(hud);
                hud.frame();
                hud.frame();
            }
            self.conta(hud);
        }
    }

    /// O HUD encosta na borda, o mouse passa dela, e o jogador puxa de volta **sem soltar**: o HUD tem de
    /// desgrudar na hora, em vez de esperar o mouse desfazer tudo o que andou a mais (relato do autor, no
    /// jogo: "quando ele colide com a borda da tela, não consigo remover mais enquanto seguro").
    #[test]
    fn puxar_de_volta_desgruda_o_hud_da_borda_na_hora() {
        let longe = 9000.0;
        for (nome, x, y, volta_x, volta_y) in [
            ("direita", longe, 900.0, -60.0, 0.0),
            ("esquerda", -longe, 900.0, 60.0, 0.0),
            ("em cima", 1200.0, -longe, 0.0, 60.0),
            ("embaixo", 1200.0, longe, 0.0, -60.0),
            ("canto de baixo à direita", longe, longe, -60.0, -60.0),
            ("canto de cima à esquerda", -longe, -longe, 60.0, 60.0),
        ] {
            let (mut hud, _) = aberto(180.0);
            let mut mao = Mao::pega(&mut hud);
            mao.vai(&mut hud, 1200.0, 700.0);
            mao.vai(&mut hud, x, y);
            let grudado = rect(&hud);
            // Continua empurrando contra a borda mais um pouco.
            mao.vai(&mut hud, x, y);
            assert_eq!(rect(&hud), grudado, "{nome}: empurrar a borda não move");
            let (mx, my) = (mao.x + volta_x, mao.y + volta_y);
            mao.vai(&mut hud, mx, my);
            let solto = rect(&hud);
            let (dx, dy) = ((solto.x - grudado.x) as f32, (solto.y - grudado.y) as f32);
            assert!((dx - volta_x).abs() <= 2.0, "{nome}: puxou {volta_x} em x e o HUD andou {dx}");
            assert!((dy - volta_y).abs() <= 2.0, "{nome}: puxou {volta_y} em y e o HUD andou {dy}");
        }
    }

    /// Longe das bordas nada muda: o HUD segue a mão, sem escorregar.
    #[test]
    fn longe_da_borda_o_hud_segue_a_mao() {
        let (mut hud, _) = aberto(180.0);
        let antes = rect(&hud);
        let mut mao = Mao::pega(&mut hud);
        let (x, y) = (mao.x, mao.y);
        mao.vai(&mut hud, x - 300.0, y - 400.0);
        mao.vai(&mut hud, x + 150.0, y - 600.0);
        mao.vai(&mut hud, x - 200.0, y - 250.0);
        let depois = rect(&hud);
        assert!((depois.x - (antes.x - 200)).abs() <= 2, "{antes:?} {depois:?}");
        assert!((depois.y - (antes.y - 250)).abs() <= 2, "{antes:?} {depois:?}");
    }

    /// Entre mover e o compositor aplicar, a posição do mouse é da janela no lugar velho.
    #[test]
    fn o_arrasto_espera_a_janela_chegar_antes_de_andar_de_novo() {
        let (mut hud, _) = aberto(250.0);
        arrasta(&mut hud, -100.0, 0.0);
        let chegou = rect(&hud);
        assert!(hud.pointer(Point::new(-500.0, 10.0)).is_empty(), "movimento velho não conta");
        hud.frame();
        assert!(hud.pointer(Point::new(-500.0, 10.0)).is_empty(), "um quadro só não basta");
        hud.frame();
        // O mouse parado em cima da alça, com a janela já embaixo dele: nada a fazer.
        assert!(hud.pointer(Point::new(10.0, 10.0)).is_empty());
        assert_eq!(rect(&hud), chegou);
    }

    #[test]
    fn clicar_na_alca_sem_arrastar_nao_grava_nada() {
        let (mut hud, _) = aberto(250.0);
        hud.grab();
        assert_eq!(hud.release().0, None);
    }

    /// Enquanto a mão segura, o painel inteiro ouve o mouse; solto, volta a ser só dos botões. Se ficasse, o
    /// clique no meio do painel nunca mais chegaria ao jogo.
    #[test]
    fn o_painel_inteiro_ouve_o_mouse_so_durante_o_arrasto() {
        let (mut hud, id) = aberto(250.0);
        let botoes = medida(250.0).regions(quadro().zoom());
        assert_eq!(hud.grab(), vec![Step::Region(id, vec![EVERYWHERE])]);

        // Uma medida no meio do arrasto muda o tamanho, e não devolve a região antes da hora.
        let passos = hud.measured(id, &medida(300.0));
        assert!(passos.iter().any(|p| matches!(p, Step::Size(..))), "{passos:?}");
        assert!(!passos.iter().any(|p| matches!(p, Step::Region(..))), "{passos:?}");

        let (_, passos) = hud.release();
        assert_eq!(passos.last(), Some(&Step::Region(id, botoes)));
        assert!(!hud.dragging());
        assert_eq!(hud.release(), (None, Vec::new()), "soltar duas vezes é uma só");
    }

    #[test]
    fn arrastar_para_fora_para_na_borda() {
        let (mut hud, _) = aberto(250.0);
        arrasta(&mut hud, -9000.0, -9000.0);
        assert_eq!((rect(&hud).x, rect(&hud).y), (0, 0));
        let lugar = hud.release().0.unwrap();
        // E volta para o mesmo lugar na próxima abertura.
        assert_eq!(overlay::hud_fit(QHD, lugar, rect(&hud).height), rect(&hud));
    }

    /// Depois de soltar, o retrato que já vinha a caminho traz o lugar velho: o HUD não pode pular.
    #[test]
    fn o_retrato_atrasado_nao_devolve_o_hud_ao_lugar_velho() {
        let (mut hud, _) = aberto(250.0);
        arrasta(&mut hud, -100.0, -60.0);
        let lugar = hud.release().0.unwrap();
        let solto = rect(&hud);
        assert!(hud.update(Some(quadro())).is_empty(), "retrato com o lugar velho");
        assert_eq!(rect(&hud), solto);
        // A janela principal confirmou: daí em diante quem manda no lugar é ela de novo.
        assert!(hud.update(Some(HudFrame { place: lugar, ..quadro() })).is_empty());
        let passos = hud.update(Some(quadro()));
        assert!(matches!(passos.as_slice(), [Step::Move(..)]), "voltar à posição inicial: {passos:?}");
    }

    #[test]
    fn o_conteudo_pode_crescer_no_meio_do_arrasto() {
        let (mut hud, id) = aberto(250.0);
        arrasta(&mut hud, 0.0, -200.0);
        let embaixo = rect(&hud).bottom();
        hud.measured(id, &medida(300.0));
        assert_eq!(rect(&hud).bottom(), embaixo, "cresce para cima, sem sair da mão do jogador");
        assert!(hud.dragging());
    }

    /// O arrasto do Windows: o mouse na tela, e não relativo à janela. O HUD vai junto mesmo num salto grande (o
    /// mouse já fora dele), sem esperar quadro, e solto conta o lugar novo.
    #[test]
    fn seguir_o_mouse_na_tela_leva_o_hud() {
        let (mut hud, _) = aberto(250.0);
        let antes = rect(&hud);
        hud.grab();
        let mao = overlay::Point { x: antes.x + 50, y: antes.y + 10 };
        assert!(hud.follow(mao).is_empty(), "o primeiro só marca onde a mão segura");
        assert!(hud.follow(mao).is_empty(), "o mouse parado não move");
        let passos = hud.follow(overlay::Point { x: mao.x - 700, y: mao.y - 400 });
        assert!(matches!(passos.as_slice(), [Step::Move(..)]), "{passos:?}");
        assert_eq!((rect(&hud).x, rect(&hud).y), (antes.x - 700, antes.y - 400));
        hud.follow(overlay::Point { x: mao.x - 690, y: mao.y - 400 });
        assert_eq!(rect(&hud).x, antes.x - 690, "logo em seguida, sem esperar a janela chegar");
        let (lugar, passos) = hud.release();
        assert!(lugar.is_some(), "solto, o lugar novo vai para a janela principal");
        assert!(matches!(passos.last(), Some(Step::Region(..))));
        assert!(!hud.dragging());
        assert!(hud.follow(mao).is_empty(), "solto, o mouse não leva mais o HUD");
    }

    #[test]
    fn seguir_o_mouse_para_na_borda_do_hud_e_volta_logo() {
        let (mut hud, _) = aberto(250.0);
        let antes = rect(&hud);
        hud.grab();
        let mao = overlay::Point { x: antes.x + 50, y: antes.y + 10 };
        hud.follow(mao);
        hud.follow(overlay::Point { x: mao.x - 9000, y: mao.y });
        assert_eq!(rect(&hud).x, 0, "encosta na borda");
        // Voltando 100 px ele volta 100 px, sem esperar o mouse desfazer o que andou além da borda.
        hud.follow(overlay::Point { x: mao.x - 8900, y: mao.y });
        assert_eq!(rect(&hud).x, 100);
        assert_eq!(rect(&hud).y, antes.y, "na outra direção, nada muda");
    }

    /// O cano fechar é o app saindo ou caindo: o processo termina junto, sem deixar HUD órfão.
    #[test]
    fn o_cano_fechado_encerra_o_processo() {
        let (sender, mut receiver) = unbounded();
        let recados = [
            wire::line(&Request::Hud(Some(Box::new(quadro())))).unwrap().into_bytes(),
            b"texto solto\n\xff\xfe\n".to_vec(),
            wire::line(&Request::Hud(None)).unwrap().into_bytes(),
        ];
        listen(recados.concat().as_slice(), &sender);
        let mut chegou = Vec::new();
        while let Ok(request) = receiver.try_recv() {
            chegou.push(request);
        }
        assert_eq!(
            chegou,
            vec![Request::Hud(Some(Box::new(quadro()))), Request::Hud(None), Request::Quit]
        );
    }

    /// Esconder, mostrar e trocar de monitor não criam nem destroem a conexão gráfica.
    #[test]
    fn a_ancora_nasce_com_o_primeiro_hud_e_nunca_e_fechada() {
        let mut hud = HudWindow::default();
        let mut ancora = None;
        assert!(anchored(&mut ancora, hud.update(None)).is_empty());
        assert_eq!(ancora, None, "sem HUD não há o que segurar");

        let passos = anchored(&mut ancora, hud.update(Some(quadro())));
        assert!(matches!(passos.as_slice(), [Step::Anchor { .. }, Step::Open { .. }]), "{passos:?}");
        let id = ancora.unwrap();

        // Esconder, mostrar e trocar de monitor não mexem nela.
        let outro = HudFrame { monitor: "HDMI-A-1".into(), ..quadro() };
        for quadro in [None, Some(quadro()), Some(outro), None, Some(quadro())] {
            for passo in anchored(&mut ancora, hud.update(quadro)) {
                assert!(!matches!(passo, Step::Anchor { .. }), "uma só");
                assert_ne!(passo, Step::Close(id));
            }
        }
        assert_eq!(ancora, Some(id));
    }

    #[test]
    fn o_motivo_da_queda_vai_para_o_registro() {
        assert_eq!(panic_text(&"texto fixo"), "texto fixo");
        assert_eq!(panic_text(&String::from("montado")), "montado");
        assert_eq!(panic_text(&42), "sem motivo");
    }

    /// A janela comum se posiciona pelo lugar que o motor guarda de cada janela.
    #[test]
    fn o_motor_sabe_onde_cada_janela_esta() {
        let mut stage = Stage::default();
        let _ = update(&mut stage, Message::Request(Request::Hud(Some(Box::new(quadro())))));
        let shown = stage.hud.shown.as_ref().unwrap();
        assert_eq!(stage.rect(shown.id), Some(shown.rect));
        assert_eq!(shown.rect.bottom(), 1440, "embaixo");
        assert_eq!(stage.rect(window::Id::unique()), None);
    }

    /// Nenhuma tecla do jogador passa pelo HUD: ele nasce sem pedir o teclado, nos dois caminhos.
    #[test]
    fn o_hud_nasce_sem_teclado() {
        let passo = HudWindow::default().update(Some(quadro())).remove(0);
        assert!(matches!(passo, Step::Open { keyboard: false, .. }), "{passo:?}");
    }

    fn lugar() -> Spot {
        Spot {
            monitor: "DP-1".into(),
            screen: QHD,
            scale: 1.0,
            cursor: gde_core::overlay::Point { x: 900, y: 700 },
        }
    }

    fn popup() -> ItemFrame {
        ItemFrame {
            serial: 1,
            card: gde_core::item::card::ItemCard::Links(Vec::new()),
            lang: UiLang::PtBr,
            names: Default::default(),
            motion: Motion::Full,
            spot: lugar(),
            clicks_blocked: false,
            build: None,
        }
    }

    fn menu() -> MenuFrame {
        MenuFrame::Macros(MacroFrame {
            serial: 1,
            rows: gde_core::macros::menu_rows(&Default::default()),
            key: "F3".into(),
            lang: UiLang::PtBr,
            motion: Motion::Full,
            spot: lugar(),
        })
    }

    /// **Só o menu fica com o teclado.** O popup de item abre no meio da luta: se pedisse as teclas, o
    /// personagem pararia de andar.
    #[test]
    fn so_o_menu_de_macros_fica_com_o_teclado() {
        let item = Popup::default().update(Some(popup())).remove(0);
        assert!(matches!(item, Step::Open { keyboard: false, .. }), "{item:?}");
        let menu = Popup::default().update(Some(menu())).remove(0);
        assert!(matches!(menu, Step::Open { keyboard: true, .. }), "{menu:?}");
    }

    /// A janela de preço nasce sem o teclado. Com o campo de número aberto, no Wayland ela o pede, e o solta quando ele
    /// fecha; na janela comum, nunca (no Windows as teclas vão ao app como atalhos; no X11 o campo nem abre).
    #[test]
    fn a_janela_de_preco_pede_o_teclado_so_com_o_campo_aberto() {
        let retrato = |typing: bool| {
            let mut frame = crate::overlays::price::testes::quadro();
            frame.locked = true;
            if let Some(plan) = &mut frame.view.plan {
                let campo = price::TypingView { target: price::Target::StatMin(0), text: "4".into(), fresh: false };
                plan.typing = typing.then_some(campo);
            }
            frame
        };
        let passos = |stage: &mut Stage, typing: bool| {
            let before = stage.price_typing();
            let mut steps = stage.price.update(Some(retrato(typing)));
            steps.extend(price_keyboard(stage, before));
            steps
        };
        let teclado = |steps: &[Step]| steps.iter().any(|step| matches!(step, Step::Keyboard(..)));
        let mut janela = Stage::new(Engine::Window);
        assert!(matches!(passos(&mut janela, false).as_slice(), [Step::Open { keyboard: false, .. }]));
        assert!(!teclado(&passos(&mut janela, true)), "a janela comum nunca pede");
        assert_eq!(janela.price_keys(), cfg!(target_os = "windows"), "no X11 o clique não abre o campo");

        #[cfg(target_os = "linux")]
        {
            let mut wayland = Stage::new(Engine::Layer);
            assert!(!teclado(&passos(&mut wayland, false)), "nasce sem");
            let id = wayland.price.shown.as_ref().unwrap().id;
            assert_eq!(passos(&mut wayland, true), [Step::Keyboard(id, true)]);
            assert!(passos(&mut wayland, true).is_empty(), "só quando muda");
            assert_eq!(passos(&mut wayland, false), [Step::Keyboard(id, false)]);
            assert!(wayland.price_keys());
        }
    }

    /// Uma tecla qualquer não sai daqui nem com o menu à vista.
    #[test]
    fn so_as_teclas_do_menu_viram_mensagem() {
        use iced::keyboard::key::{Code, Physical};
        let aperta = |code, repeat| {
            let tecla = iced::Event::Keyboard(keyboard::Event::KeyPressed {
                key: keyboard::Key::Unidentified,
                modified_key: keyboard::Key::Unidentified,
                physical_key: Physical::Code(code),
                location: keyboard::Location::Standard,
                modifiers: keyboard::Modifiers::empty(),
                text: Some("x".into()),
                repeat,
            });
            key(tecla, event::Status::Ignored, window::Id::unique())
        };
        assert!(matches!(aperta(Code::Digit2, false), Some(Message::Key(menu::Key::Digit(2)))));
        assert!(aperta(Code::Digit2, true).is_none(), "segurar não manda de novo");
        for nada in [Code::KeyP, Code::KeyW, Code::Space, Code::Digit0] {
            assert!(aperta(nada, false).is_none(), "{nada:?}");
        }
    }

    fn buscas() -> MenuFrame {
        let item = |id: &str, n: usize| gde_core::regex_tools::saved::QuickItem {
            id: id.into(),
            name: id.into(),
            icon: Default::default(),
            variants: vec!["\"x\"".into(); n],
        };
        MenuFrame::Regex(RegexFrame {
            serial: 2,
            items: vec![item("a", 1), item("b", 3)],
            first: 1,
            key: "F6".into(),
            lang: UiLang::PtBr,
            motion: Motion::Full,
            spot: lugar(),
        })
    }

    fn pede(stage: &mut Stage, frame: Option<MenuFrame>) {
        let _ = update(stage, Message::Request(Request::Menu(frame.map(Box::new))));
    }

    /// O menu de regex também fica com o teclado, abre na última escolhida e tem um submenu só dele.
    #[test]
    fn o_menu_de_regex_abre_na_ultima_e_tem_submenu() {
        let passo = Popup::default().update(Some(buscas())).remove(0);
        assert!(matches!(passo, Step::Open { keyboard: true, .. }), "{passo:?}");

        let mut stage = Stage::default();
        pede(&mut stage, Some(buscas()));
        let linha = |stage: &Stage| stage.menu.shown.as_ref().unwrap().selected;
        assert_eq!(linha(&stage), 1, "a última escolhida");
        stage.key(menu::Key::Enter);
        assert_eq!((stage.open, linha(&stage)), (Some(1), 0), "abre as variações, na primeira");
        stage.key(menu::Key::Up);
        assert_eq!(linha(&stage), 2, "são três variações");

        // O mesmo menu com outro conteúdo fica nas variações; um novo volta para a lista.
        pede(&mut stage, Some(buscas()));
        assert_eq!(stage.open, Some(1));
        let MenuFrame::Regex(outro) = buscas() else { panic!("regex") };
        pede(&mut stage, Some(MenuFrame::Regex(RegexFrame { serial: 3, ..outro })));
        assert_eq!((stage.open, linha(&stage)), (None, 1));
        pede(&mut stage, None);
        assert_eq!(stage.open, None);
        stage.key(menu::Key::Digit(1));
    }

    /// Com as variações abertas, o menu de macros entra no lugar: as teclas passam a ser dele.
    #[test]
    fn trocar_de_menu_fecha_as_variacoes() {
        let mut stage = Stage::default();
        pede(&mut stage, Some(buscas()));
        stage.key(menu::Key::Enter);
        pede(&mut stage, Some(menu()));
        assert_eq!(stage.open, None);
        assert_eq!(stage.owner(stage.menu.shown.as_ref().unwrap().id), Overlay::MacroMenu);
        stage.key(menu::Key::Up);
        assert_eq!(stage.menu.shown.as_ref().unwrap().selected, 5, "as seis macros, e não as três variações");
    }

    /// Cada janela é uma: medir, fechar ou perder uma não mexe nas outras.
    #[test]
    fn as_tres_janelas_nao_se_confundem() {
        let mut stage = Stage::default();
        stage.hud.update(Some(quadro()));
        stage.item.update(Some(popup()));
        pede(&mut stage, Some(menu()));
        let hud = stage.hud.shown.as_ref().unwrap().id;
        let item = stage.item.shown.as_ref().unwrap().id;
        let janela = stage.menu.shown.as_ref().unwrap().id;
        let medido = Report { key: 1, ..medida(150.0) };
        let passos = stage.item.measured(item, &medido);
        assert!(!passos.is_empty());
        assert!(passos.iter().all(|p| !matches!(p, Step::Open { .. } | Step::Close(_))), "{passos:?}");
        assert!(stage.menu.measured(item, &medido).is_empty());
        assert!(stage.hud.measured(item, &medido).is_empty());
        assert!(!stage.measured(janela, &medido).is_empty(), "a medida chega a quem é dela");

        assert_eq!(stage.closed(item), Some(Overlay::Item));
        assert!(stage.hud.is(hud) && stage.menu.at(janela).is_some());
        assert_eq!(stage.closed(window::Id::unique()), None);
        pede(&mut stage, Some(buscas()));
        assert_eq!(stage.closed(janela), Some(Overlay::RegexMenu), "o que estava à vista");
        assert_eq!(stage.closed(hud), Some(Overlay::Hud));
    }

    /// Mostrar e esconder no mesmo instante: o fechar chega ao iced antes de a janela nascer, e ele o esquece. Quando ela
    /// termina de abrir, já sem dono, o motor a fecha. A que está à vista, e a âncora, ficam.
    #[test]
    fn a_janela_que_nasce_sem_dono_fecha_ao_abrir() {
        let mut stage = Stage::default();
        let _ = update(&mut stage, Message::Request(Request::Item(Some(Box::new(popup())))));
        let velha = stage.item.shown.as_ref().unwrap().id;
        assert!(stage.opened(velha).is_empty(), "à vista: fica");
        let _ = update(&mut stage, Message::Request(Request::Item(None)));
        assert_eq!(stage.opened(velha), vec![Step::Close(velha)], "sem dono: fecha agora, que ela existe");

        // Outro popup logo depois: a janela velha, que só agora terminou de abrir, fecha; a nova fica.
        let _ = update(&mut stage, Message::Request(Request::Item(Some(Box::new(popup())))));
        let nova = stage.item.shown.as_ref().unwrap().id;
        assert_ne!(nova, velha);
        assert!(stage.opened(nova).is_empty());
        assert_eq!(stage.opened(velha), vec![Step::Close(velha)]);
        let _ = update(&mut stage, Message::Opened(velha));
        assert_eq!(stage.item.shown.as_ref().map(|shown| shown.id), Some(nova), "fechar a velha não mexe na nova");

        let ancora = stage.anchor.expect("nasceu com o primeiro popup");
        assert!(stage.opened(ancora).is_empty(), "a âncora não tem lugar na tela, mas é do motor");
    }

    /// A âncora nasce com o primeiro overlay, seja ele qual for, e é uma só.
    #[test]
    fn a_ancora_nasce_com_qualquer_overlay() {
        let mut ancora = None;
        let passos = anchored(&mut ancora, Popup::default().update(Some(popup())));
        assert!(matches!(passos.as_slice(), [Step::Anchor { .. }, Step::Open { .. }]), "{passos:?}");
        let passos = anchored(&mut ancora, HudWindow::default().update(Some(quadro())));
        assert!(matches!(passos.as_slice(), [Step::Open { .. }]), "{passos:?}");
    }

    #[test]
    fn as_setas_andam_pelo_menu_e_dao_a_volta() {
        let mut stage = Stage::default();
        pede(&mut stage, Some(menu()));
        let linha = |stage: &Stage| stage.menu.shown.as_ref().unwrap().selected;
        stage.key(menu::Key::Up);
        assert_eq!(linha(&stage), 5, "são seis de fábrica");
        stage.key(menu::Key::Down);
        stage.key(menu::Key::Down);
        assert_eq!(linha(&stage), 1);
        // Sem menu à vista, tecla atrasada não faz nada.
        pede(&mut stage, None);
        stage.key(menu::Key::Digit(1));
    }

    /// A medida do olho voltou vazia (a lista mudou antes da resposta): a prévia não aparece na altura de antes, e a
    /// próxima pergunta vale. Com a medida, a prévia vai para o meio do olho.
    #[test]
    fn a_previa_sem_o_olho_a_vista_nao_usa_a_altura_velha() {
        let mut stage = Stage { price_pointer: 40.0, tip_wanted: Some(2), ..Stage::default() };
        let _ = update(&mut stage, Message::TipAt(2, None));
        assert_eq!(stage.tip_wanted, None, "a pergunta acabou");
        assert!((stage.price_pointer - 40.0).abs() < f32::EPSILON, "nada mexeu na altura");
        stage.tip_wanted = Some(3);
        let olho = iced::Rectangle::new(iced::Point::new(0.0, 100.0), iced::Size::new(16.0, 20.0));
        let _ = update(&mut stage, Message::TipAt(3, Some(olho)));
        assert!((stage.price_pointer - 110.0).abs() < f32::EPSILON, "{}", stage.price_pointer);
    }

    /// A cortina da janela comum no Windows, onde a janela sem nada a mostrar seria um retângulo preto: o popup nasce
    /// encoberto, só aparece com a medida do conteúdo já desenhado, e outro item na mesma janela o encobre de novo.
    #[test]
    fn o_popup_nasce_encoberto_e_aparece_com_o_conteudo_desenhado() {
        let mut stage = Stage::default();
        stage.hud.update(Some(quadro()));
        let hud = stage.hud.shown.as_ref().unwrap().id;
        assert_eq!(stage.blank(hud), None, "o HUD desenha desde o primeiro quadro: não nasce encoberto");

        stage.item.update(Some(popup()));
        let id = stage.item.shown.as_ref().unwrap().id;
        assert_eq!(stage.blank(id), Some(true), "escondido até assentar");
        assert!(stage.curtain(Some(id)).is_empty(), "o desenho que chegou era de antes: continua encoberto");
        stage.item.measured(id, &Report { key: 1, ..medida(150.0) });
        assert_eq!(stage.blank(id), Some(false));
        assert!(stage.curtain(None).is_empty(), "assentou, mas o conteúdo ainda não foi desenhado");
        assert_eq!(stage.curtain(Some(id)), vec![(id, false)], "desenhou: descobre");
        assert!(stage.curtain(Some(id)).is_empty(), "uma vez só");

        // Outro item na mesma janela: escondido de novo até a medida nova.
        stage.item.update(Some(ItemFrame { serial: 2, ..popup() }));
        assert_eq!(stage.item.shown.as_ref().unwrap().id, id, "a mesma janela");
        assert_eq!(stage.curtain(None), vec![(id, true)], "sem nada a mostrar: encobre");
        assert!(stage.curtain(None).is_empty());
        stage.item.measured(id, &Report { key: 2, ..medida(150.0) });
        assert_eq!(stage.curtain(Some(id)), vec![(id, false)]);

        // Fechou: não há mais o que encobrir, e a lista não guarda a janela.
        stage.item.update(None);
        assert!(stage.curtain(None).is_empty());
        assert!(stage.unveiled.is_empty());
    }

    /// Quem move a cortina é o `update`: a medida do conteúdo escondido não descobre a janela, a do desenhado descobre.
    #[test]
    fn a_medida_do_conteudo_desenhado_descobre_a_janela() {
        let mut stage = Stage::default();
        let _ = update(&mut stage, Message::Request(Request::Item(Some(Box::new(popup())))));
        let id = stage.item.shown.as_ref().unwrap().id;
        let _ = update(&mut stage, Message::Measured(id, Report { key: 1, hidden: true, ..medida(150.0) }));
        assert!(stage.item.shown.as_ref().unwrap().settled, "a medida assentou a janela");
        assert!(stage.unveiled.is_empty(), "mas veio sem desenho: continua encoberta");
        let _ = update(&mut stage, Message::Measured(id, Report { key: 1, ..medida(150.0) }));
        assert_eq!(stage.unveiled, vec![id]);
        let _ = update(&mut stage, Message::Request(Request::Item(None)));
        assert!(stage.unveiled.is_empty());
    }

    /// A prévia do anúncio da janela de preço fica de pé enquanto a janela de preço estiver à vista. Sem linha sob o
    /// mouse ela não desenha nada: no Windows era um retângulo preto ao lado da janela (21/12/2026). Fica encoberta até
    /// desenhar o item, e de novo quando o mouse sai do olho.
    #[test]
    fn a_previa_sem_linha_sob_o_mouse_fica_encoberta() {
        let item = gde_core::price::tip::TipItem {
            icon: String::new(),
            title: vec!["Pain Guardian".into()],
            rarity: Default::default(),
            sections: Vec::new(),
        };
        let linha = price::RowView {
            price: "40".into(),
            currency: "Exalted Orb".into(),
            icon: None,
            presence: Default::default(),
            instant: false,
            count: 1,
            level: None,
            quality: None,
            dps: None,
            ilvl: None,
            uses: None,
            corrupted: false,
            seller: None,
            ago: String::new(),
            tip: Some(item),
        };
        let mut frame = crate::overlays::price::testes::quadro();
        frame.view.result.rows = vec![linha];
        let mut stage = Stage::default();
        let _ = update(&mut stage, Message::Request(Request::Price(Some(Box::new(frame)))));

        // O mouse entrou no olho da linha: a prévia abre, ainda sem tamanho.
        let olho = iced::Rectangle::new(iced::Point::new(0.0, 100.0), iced::Size::new(16.0, 20.0));
        stage.tip_wanted = Some(0);
        let _ = update(&mut stage, Message::TipAt(0, Some(olho)));
        let id = stage.tip.shown.as_ref().expect("a prévia abriu").id;
        assert_eq!(stage.blank(id), Some(true), "medindo: nasce encoberta");
        let key = stage.tip.shown.as_ref().unwrap().key();
        let medida = |hidden: bool| Report { height: 200.0, window: 200.0, key, hits: Vec::new(), hidden };
        let _ = update(&mut stage, Message::Measured(id, medida(true)));
        assert_eq!(stage.blank(id), Some(false), "assentou");
        assert!(stage.unveiled.is_empty(), "o item ainda não foi desenhado");
        let _ = update(&mut stage, Message::Measured(id, medida(false)));
        assert_eq!(stage.unveiled, vec![id], "desenhou o item: aparece");

        // O mouse saiu do olho: a janela fica, vazia, e some da tela.
        let _ = update(&mut stage, Message::Price(price::Message::Tip(None)));
        assert_eq!(stage.tip.shown.as_ref().map(|shown| shown.id), Some(id), "a mesma janela, de pé");
        assert_eq!(stage.blank(id), Some(true));
        assert!(stage.unveiled.is_empty(), "sem linha: encoberta");

        // Voltou ao olho: mede de novo e só então reaparece.
        stage.tip_wanted = Some(0);
        let _ = update(&mut stage, Message::TipAt(0, Some(olho)));
        assert!(stage.unveiled.is_empty());
        let _ = update(&mut stage, Message::Measured(id, medida(true)));
        let _ = update(&mut stage, Message::Measured(id, medida(false)));
        assert_eq!(stage.unveiled, vec![id]);
    }
}
