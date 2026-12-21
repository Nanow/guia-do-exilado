//! O caminho da janela comum: os passos do motor ([`Step`]) viram janelas do iced (`winit`), sem borda, transparentes
//! e sempre por cima. É o do Windows e, no Linux, o do X11 (o XWayland do GNOME, que não tem o `wlr-layer-shell`).
//!
//! O que muda do [`layer`](super::layer):
//!
//! - **a posição** vai pelo canto de cima à esquerda na tela inteira, que o motor sabe ([`Stage::rect`]), e não por
//!   margens no monitor. Por isso a janela também anda quando só a altura muda: o HUD cresce para cima;
//! - **o clique** vale na janela inteira ou em parte nenhuma: com alguma parte marcada a janela recebe o clique, sem
//!   nenhuma ele atravessa até o jogo. Até a primeira medida, atravessa;
//! - **o teclado**: no X11, a janela sem teclado nasce fora do gerenciador de janelas (`override_redirect`), e assim
//!   nunca recebe o foco; a do menu é uma janela comum, que pega o foco ao abrir. No Windows **nenhuma** pega o foco,
//!   nem a do menu: não roubar o foco do jogo pede um ajuste que o iced não oferece (`WS_EX_NOACTIVATE`), e toda janela
//!   nasce escondida e quem a mostra é o `gde-win32`, sem ativá-la. As teclas do menu chegam ao app como atalhos
//!   (`Platform::set_menu_keys`), e as do campo de número da janela de preço também (`Platform::set_typing_keys`), e não
//!   pela janela: trazê-la para a frente, o winit só faz mandando um Alt falso ao
//!   jogo. O clique que atravessa também vai pelo `gde-win32`, porque a biblioteca de janelas reescreve o estilo
//!   inteiro (e esconderia de novo a janela que ela não mostrou) a cada troca dela;
//! - **a âncora** não abre nada: o iced segura a conexão gráfica enquanto o processo vive;
//! - **o fechar que chega antes da janela**: abrir é um pedido que a biblioteca de janelas atende depois, e o iced
//!   esquece em silêncio o fechar de uma janela que ainda não nasceu. Mostrar e esconder no mesmo instante deixava a
//!   janela na tela, sem dono e preta (o popup de um waystone, em 18/12/2026). Ao terminar de abrir, o motor confere se
//!   ainda é dono dela (`Stage::opened`) e, se não é, fecha;
//! - **a janela sem nada a mostrar**, no Windows, fica encoberta ([`veil`]). Com o DirectX 12 (o padrão do Guia lá desde
//!   10/12/2026) a janela do iced não tem transparência: o que o desenho deixa vazio sai preto. O popup escondido até
//!   assentar e a prévia do anúncio sem linha sob o mouse seriam um retângulo preto por cima do jogo (a prévia, em
//!   21/12/2026). Eles nascem encobertos, e o motor descobre cada um quando chega a medida do conteúdo já desenhado
//!   (`Stage::curtain`), e encobre de novo quando ele volta a não ter o que mostrar. Fora do Windows nada disso
//!   acontece: lá quem desenha não é o DirectX 12;
//! - **o arrasto** do HUD e dos widgets, no Windows, não vem pela janela ([`POLL_DRAG`]): ela só recebe o mouse enquanto
//!   ele está em cima dela, porque o Windows só deixa a janela da frente (o jogo) prender o mouse. Durante o arrasto o
//!   motor pergunta ao sistema onde o mouse está e se o botão continua apertado ([`held`]), e o overlay vai junto, como
//!   uma janela comum pela barra de título. Até 10/12/2026 o card da "Minha build" parava assim que o mouse saía dele.
//!
//! O iced multiplica pelo zoom da janela o tamanho que recebe, então o tamanho vai dividido por ele. As medidas são as
//! da tela como o sistema as dá ao iced (no X11, pixels). No Windows, lugar e tamanho não passam pelo iced: vão em
//! pixels de verdade pelo `gde-win32` ([`native::place`]), porque a conversão dele usa a escala do monitor onde a janela
//! está, e não a do monitor para onde ela vai (com 125%, o HUD saía 25% maior; medido em 06/12/2026).

use iced::{window, Color, Point, Size, Task};

use gde_core::overlay::Rect;

use super::stage::{scale, subscription, update, view, Message, Stage, Step, NAMESPACE};
use super::Engine;
use crate::theme as tk;

/// O que um passo precisa saber da janela dele.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Place {
    /// Onde ela está agora, já com o passo. `None`: o motor não é mais dono dela.
    pub rect: Option<Rect>,
    pub zoom: f32,
    /// Ela nasce encoberta ([`veil`]): é das que abrem sem nada a mostrar (um popup, a prévia do anúncio).
    pub veiled: bool,
}

/// Os passos, na ordem em que foram pedidos. `place` diz, de cada janela, onde ela está, o zoom dela e se nasce
/// encoberta.
pub(super) fn perform(steps: Vec<Step>, place: impl Fn(window::Id) -> Place) -> Task<Message> {
    steps
        .into_iter()
        .map(|step| {
            let place = step_id(&step).map_or(Place { rect: None, zoom: 1.0, veiled: false }, &place);
            task(step, place)
        })
        .fold(Task::none(), Task::chain)
}

/// Encobre ou descobre uma janela que já nasceu. Só no Windows: lá, com o DirectX 12, a janela do iced não tem
/// transparência, e a que não desenha nada (o popup escondido até assentar, a prévia do anúncio sem linha sob o mouse)
/// é um retângulo preto por cima do jogo (a prévia, em 21/12/2026). Encoberta, ela continua medindo e desenhando, e só
/// não aparece. Nos outros sistemas quem desenha não é o DirectX 12, e isto não faz nada.
pub(super) fn veil(id: window::Id, veiled: bool) -> Task<Message> {
    #[cfg(target_os = "windows")]
    {
        native::veil(id, veiled)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (id, veiled);
        Task::none()
    }
}

const fn step_id(step: &Step) -> Option<window::Id> {
    match step {
        Step::Anchor { .. } => None,
        Step::Open { id, .. }
        | Step::Size(id, _)
        | Step::Move(id, _)
        | Step::Region(id, _)
        | Step::Keyboard(id, _)
        | Step::Close(id) => Some(*id),
    }
}

/// Um passo, para a janela que está em `place.rect` (o lugar de agora, já com o passo) e tem zoom `place.zoom`.
fn task(step: Step, place: Place) -> Task<Message> {
    let Place { rect, zoom, veiled } = place;
    match step {
        Step::Anchor { .. } => Task::none(),
        Step::Open { id, size, keyboard, .. } => {
            let open = open(id, settings(size, rect, keyboard, zoom));
            // No fim o motor fica sabendo que ela abriu: se o fechar veio antes, o iced o esqueceu (`Stage::opened`).
            let opened = Task::done(Message::Opened(id));
            // No Windows: vai ao lugar ainda escondida, e aparece sem tirar o foco do jogo, com o clique atravessando.
            // O menu também: o `gain_focus` de lá manda um Alt ao jogo antes de trazer a janela para a frente. A que
            // abre sem nada a mostrar aparece encoberta, até o motor mandar descobrir ([`veil`]).
            #[cfg(target_os = "windows")]
            return open.chain(native::place(id, rect)).chain(native::show_quietly(id, veiled)).chain(opened);
            // Até a primeira medida nada aqui recebe clique. Nada nasce encoberto: aqui não é o DirectX 12 que desenha.
            #[cfg(not(target_os = "windows"))]
            {
                let _ = veiled;
                let through = click_through(id, true);
                let focus = if keyboard { window::gain_focus(id) } else { Task::none() };
                open.chain(through).chain(focus).chain(opened)
            }
        }
        // O canto de cima vai junto: com a borda de baixo parada, crescer é subir.
        Step::Size(id, size) => resize(id, size, rect, zoom),
        Step::Move(id, _) => move_to(id, rect),
        Step::Region(id, rects) => click_through(id, rects.is_empty()),
        // No Windows as teclas do campo de número chegam ao app como atalhos; no X11 a janela de preço nunca recebe o
        // foco, e o campo nem abre.
        Step::Keyboard(..) => Task::none(),
        Step::Close(id) => window::close(id),
    }
}

/// O tamanho novo, com o canto de cima junto. No Windows, os dois de uma vez, em pixels de verdade ([`native::place`]).
fn resize(id: window::Id, size: (u32, u32), rect: Option<Rect>, zoom: f32) -> Task<Message> {
    #[cfg(target_os = "windows")]
    {
        let _ = (size, zoom);
        native::place(id, rect)
    }
    #[cfg(not(target_os = "windows"))]
    {
        window::resize(id, logical(size, zoom)).chain(move_to(id, rect))
    }
}

/// O canto de cima à esquerda vai para o de `rect`.
fn move_to(id: window::Id, rect: Option<Rect>) -> Task<Message> {
    #[cfg(target_os = "windows")]
    {
        native::place(id, rect)
    }
    #[cfg(not(target_os = "windows"))]
    {
        rect.map_or_else(Task::none, |rect| window::move_to(id, corner(rect)))
    }
}

/// No Windows toda janela nasce escondida e aparece sem ser ativada ([`native::show_quietly`]), a do menu também.
const QUIET: bool = cfg!(target_os = "windows");

/// O arrasto do HUD e dos widgets pergunta ao sistema pelo mouse ([`held`]), em vez de esperar o movimento pela janela:
/// no Windows. No Linux o mouse chega pela superfície (no X11, preso a ela enquanto o botão está apertado).
pub(super) const POLL_DRAG: bool = cfg!(target_os = "windows");

/// Onde o mouse está na tela, em pixels de verdade, enquanto o botão principal continua apertado. `None`: foi solto.
/// São as duas perguntas pontuais que os atalhos já fazem (`gde_win32::input`): nenhum clique é lido nem guardado, e o
/// clique segue para quem ele ia. Fora do Windows não é usado ([`POLL_DRAG`]) e responde sempre `None`.
pub(super) fn held() -> Option<gde_core::overlay::Point> {
    #[cfg(target_os = "windows")]
    {
        if !gde_win32::input::primary_button_down() {
            return None;
        }
        gde_win32::input::cursor().map(|(x, y)| gde_core::overlay::Point { x, y })
    }
    #[cfg(not(target_os = "windows"))]
    None
}

/// O clique atravessa a janela (`true`) ou para nela.
fn click_through(id: window::Id, through: bool) -> Task<Message> {
    #[cfg(target_os = "windows")]
    return native::click_through(id, through);
    #[cfg(not(target_os = "windows"))]
    if through {
        window::enable_mouse_passthrough(id)
    } else {
        window::disable_mouse_passthrough(id)
    }
}

/// O que o iced não oferece no Windows, pelo `gde-win32`. A janela chega pelo `HWND` que a biblioteca de janelas dá.
#[cfg(target_os = "windows")]
mod native {
    use iced::window::raw_window_handle::RawWindowHandle;
    use iced::{window, Task};

    use super::{Message, Rect};

    fn on_window(id: window::Id, change: impl FnOnce(isize) + Send + 'static) -> Task<Message> {
        window::run(id, move |janela| {
            if let Ok(handle) = janela.window_handle() {
                if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                    change(win32.hwnd.get());
                }
            }
        })
        .discard()
    }

    /// Mostra sem tirar o foco do jogo, com o clique atravessando até a primeira medida. `veiled`: encoberta.
    pub(super) fn show_quietly(id: window::Id, veiled: bool) -> Task<Message> {
        on_window(id, move |janela| {
            gde_win32::window::show_overlay(janela, veiled);
        })
    }

    pub(super) fn veil(id: window::Id, veiled: bool) -> Task<Message> {
        on_window(id, move |janela| {
            gde_win32::window::set_veiled(janela, veiled);
        })
    }

    pub(super) fn click_through(id: window::Id, through: bool) -> Task<Message> {
        on_window(id, move |janela| {
            gde_win32::window::set_click_through(janela, through);
        })
    }

    /// Lugar e tamanho em pixels de verdade, que são as medidas das contas. Pelo iced (`window::move_to`, `resize`) eles
    /// passariam pela escala de tela do monitor onde a janela está, e não do monitor para onde ela vai: acima de 100%
    /// o HUD saía maior e esticado (125%, medido em 06/12/2026), e entre monitores de escalas diferentes, fora do lugar.
    pub(super) fn place(id: window::Id, rect: Option<Rect>) -> Task<Message> {
        let Some(rect) = rect else { return Task::none() };
        let bounds = gde_win32::window::Bounds { x: rect.x, y: rect.y, width: rect.width, height: rect.height };
        on_window(id, move |janela| {
            gde_win32::window::place_overlay(janela, bounds);
        })
    }
}

/// Abre a janela com o id que o motor escolheu. O `window::open` do iced inventa um id novo, e o motor já anotou o
/// dele nas contas; o pedido de baixo aceita o id pronto.
fn open(id: window::Id, settings: window::Settings) -> Task<Message> {
    iced_runtime::task::oneshot(move |channel| {
        iced_runtime::Action::Window(iced_runtime::window::Action::Open(id, settings, channel))
    })
    .discard()
}

/// O tamanho que o iced recebe: em pixels da tela divididos pelo zoom, que ele multiplica de volta.
fn logical((width, height): (u32, u32), zoom: f32) -> Size {
    let zoom = if zoom > 0.0 { zoom } else { 1.0 };
    Size::new(width as f32 / zoom, height as f32 / zoom)
}

/// O canto de cima à esquerda, na posição "lógica" que o iced pede: os pixels da tela divididos pela escala do sistema
/// ([`os_scale`]).
fn corner(rect: Rect) -> Point {
    let os = os_scale(Some(rect));
    Point::new(rect.x as f32 / os, rect.y as f32 / os)
}

/// A escala de tela do sistema no monitor do retângulo: no Windows, a que o jogador escolheu (150%, 200%); nos outros,
/// 1,0. O iced multiplica por ela a posição e o tamanho de cada janela, e as contas dos overlays já vêm em pixels da
/// tela: sem dividir, o overlay sairia maior e fora do lugar. O zoom de cada janela também vai dividido por ela
/// ([`super::stage::scale`]), e o desenho fica com o zoom das contas, como no Linux.
pub(super) fn os_scale(rect: Option<Rect>) -> f32 {
    #[cfg(target_os = "windows")]
    return rect.map_or(1.0, |rect| gde_win32::system::scale_at(rect.x + rect.width / 2, rect.y + rect.height / 2));
    #[cfg(not(target_os = "windows"))]
    {
        let _ = rect;
        1.0
    }
}

/// Os ajustes de uma janela nova. Sem lugar conhecido, o sistema escolhe.
fn settings(size: (u32, u32), rect: Option<Rect>, keyboard: bool, zoom: f32) -> window::Settings {
    window::Settings {
        size: logical(size, zoom),
        position: rect.map_or(window::Position::Default, |rect| window::Position::Specific(corner(rect))),
        visible: !QUIET,
        resizable: false,
        closeable: false,
        minimizable: false,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        exit_on_close_request: false,
        platform_specific: platform(keyboard),
        ..window::Settings::default()
    }
}

#[cfg(target_os = "linux")]
fn platform(keyboard: bool) -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific { application_id: NAMESPACE.to_owned(), override_redirect: !keyboard }
}

#[cfg(target_os = "windows")]
fn platform(_keyboard: bool) -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific { skip_taskbar: true, ..window::settings::PlatformSpecific::default() }
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn platform(_keyboard: bool) -> window::settings::PlatformSpecific {
    window::settings::PlatformSpecific::default()
}

/// O motor sobre janelas comuns.
pub(super) fn run() -> iced::Result {
    iced::daemon(|| Stage::new(Engine::Window), update, view)
        .title(|_: &Stage, _: window::Id| NAMESPACE.to_owned())
        .subscription(subscription)
        .scale_factor(scale)
        .theme(|_: &Stage, _: window::Id| tk::iced_theme())
        .style(|_: &Stage, _: &iced::Theme| iced::theme::Style { background_color: Color::TRANSPARENT, text_color: tk::TEXT })
        .antialiasing(true)
        .font(tk::CINZEL)
        .font(tk::EB_GARAMOND)
        .default_font(tk::body_font())
        .run()
}

#[cfg(test)]
mod testes {
    use super::*;

    const LUGAR: Option<Rect> = Some(Rect { x: 1016, y: 1080, width: 528, height: 360 });

    #[test]
    fn a_janela_nasce_sem_borda_por_cima_e_no_canto_certo() {
        let ajustes = settings((528, 360), LUGAR, false, 1.0);
        assert!(matches!(ajustes.position, window::Position::Specific(canto) if canto == Point::new(1016.0, 1080.0)));
        assert_eq!(ajustes.size, Size::new(528.0, 360.0));
        assert!(!ajustes.decorations && ajustes.transparent && !ajustes.resizable);
        assert_eq!(ajustes.level, window::Level::AlwaysOnTop);
        assert!(!ajustes.exit_on_close_request, "quem fecha é o motor");
    }

    #[test]
    fn sem_lugar_conhecido_o_sistema_escolhe() {
        assert!(matches!(settings((1, 1), None, false, 1.0).position, window::Position::Default));
    }

    /// O iced multiplica o tamanho pelo zoom da janela: o que vai é o tamanho dividido.
    #[test]
    fn o_tamanho_vai_dividido_pelo_zoom() {
        assert_eq!(settings((528, 360), LUGAR, false, 1.5).size, Size::new(352.0, 240.0));
        assert_eq!(logical((10, 10), 0.0), Size::new(10.0, 10.0), "zoom estranho não divide por zero");
    }

    /// No X11, a janela sem teclado fica fora do gerenciador de janelas e nunca recebe o foco; a do menu, não.
    #[cfg(target_os = "linux")]
    #[test]
    fn so_o_menu_entra_no_gerenciador_de_janelas() {
        assert!(settings((1, 1), LUGAR, false, 1.0).platform_specific.override_redirect);
        assert!(!settings((1, 1), LUGAR, true, 1.0).platform_specific.override_redirect);
        assert_eq!(settings((1, 1), LUGAR, false, 1.0).platform_specific.application_id, NAMESPACE);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn no_windows_o_overlay_nao_vai_para_a_barra_de_tarefas() {
        assert!(settings((1, 1), LUGAR, false, 1.0).platform_specific.skip_taskbar);
        assert!(!settings((1, 1), LUGAR, false, 1.0).visible, "nasce escondida: quem mostra, sem ativar, é o gde-win32");
        assert!(!settings((1, 1), LUGAR, true, 1.0).visible, "o menu também: as teclas dele chegam como atalho");
    }

    #[test]
    fn a_ancora_nao_tem_janela() {
        assert_eq!(step_id(&Step::Anchor { id: window::Id::unique(), monitor: String::new() }), None);
        let id = window::Id::unique();
        assert_eq!(step_id(&Step::Close(id)), Some(id));
    }
}
