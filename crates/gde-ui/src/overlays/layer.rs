//! O caminho do Wayland: os passos do motor ([`Step`]) viram pedidos do `wlr-layer-shell`.
//!
//! É o protocolo que deixa um app escolher onde a superfície fica e se ela recebe teclado e clique. A superfície nasce
//! ancorada embaixo à esquerda, por cima das barras do sistema; o clique só vale nas partes que o motor marcou (a região
//! de entrada); o teclado só vai a quem o pediu (os menus, e a janela de preço com o campo de número aberto), e com
//! exclusividade enquanto ele está à vista. Só compila no Linux.

use iced::{window, Color, Task};
use iced_layershell::actions::{ActionCallback, LayerShellCustomAction, LayerShellCustomActionWithId};
use iced_layershell::build_pattern::daemon;
use iced_layershell::reexport::{
    Anchor, KeyboardInteractivity, Layer, NewLayerShellSettings, OutputOption, WlRegion,
};
use iced_layershell::settings::{LayerShellSettings, Settings, StartMode};

use super::stage::{scale, subscription, update, view, Margins, Message, Stage, Step, NAMESPACE};
use super::Engine;
use crate::theme as tk;

impl TryInto<LayerShellCustomActionWithId> for Message {
    type Error = Self;

    fn try_into(self) -> Result<LayerShellCustomActionWithId, Self> {
        match self {
            Self::Layer(action) => Ok(action),
            other => Err(other),
        }
    }
}

/// Traduz um passo para o protocolo.
fn action(step: Step) -> LayerShellCustomActionWithId {
    use LayerShellCustomAction as Action;
    let edges = |margins: Margins| (0, 0, margins.bottom, margins.left);
    let output = |monitor: String| match monitor.as_str() {
        "" => OutputOption::Active,
        _ => OutputOption::OutputName(monitor),
    };
    let (id, action) = match step {
        Step::Anchor { id, monitor } => {
            let settings = NewLayerShellSettings {
                size: Some((1, 1)),
                layer: Layer::Background,
                anchor: Anchor::Bottom | Anchor::Left,
                exclusive_zone: Some(-1),
                margin: None,
                keyboard_interactivity: KeyboardInteractivity::None,
                output_option: output(monitor),
                events_transparent: true,
                namespace: Some(NAMESPACE.to_owned()),
            };
            return LayerShellCustomActionWithId::new(None, Action::NewLayerShell { settings, id });
        }
        Step::Open { id, size, margins, monitor, keyboard } => {
            let settings = NewLayerShellSettings {
                size: Some(size),
                layer: Layer::Overlay,
                anchor: Anchor::Bottom | Anchor::Left,
                // Por cima das barras do sistema: a posição é a da tela inteira, como no app em Electron.
                exclusive_zone: Some(-1),
                margin: Some(edges(margins)),
                keyboard_interactivity: if keyboard {
                    KeyboardInteractivity::Exclusive
                } else {
                    KeyboardInteractivity::None
                },
                output_option: output(monitor),
                // Até a primeira medida nada aqui recebe clique.
                events_transparent: true,
                namespace: Some(NAMESPACE.to_owned()),
            };
            return LayerShellCustomActionWithId::new(None, Action::NewLayerShell { settings, id });
        }
        Step::Size(id, size) => (id, Action::SizeChange(size)),
        Step::Move(id, margins) => (id, Action::MarginChange(edges(margins))),
        Step::Region(id, rects) => (id, Action::SetInputRegion(ActionCallback::new(region(rects)))),
        // A janela de preço com o campo de número aberto: as teclas são dela, como as do menu, até ele fechar.
        Step::Keyboard(id, on) => (
            id,
            Action::KeyboardInteractivityChange(if on { KeyboardInteractivity::Exclusive } else { KeyboardInteractivity::None }),
        ),
        Step::Close(id) => (id, Action::RemoveWindow),
    };
    LayerShellCustomActionWithId::new(Some(id), action)
}

/// Desenha a região de clique. O objeto do pacote é **um só para todas as superfícies** e ele limpa
/// apenas o tamanho da de agora; por isso a limpeza aqui é da área inteira.
fn region(rects: Vec<(i32, i32, i32, i32)>) -> impl Fn(&WlRegion) + Send + Sync + 'static {
    move |region: &WlRegion| {
        const ALL: i32 = 1 << 15;
        region.subtract(-ALL, -ALL, 2 * ALL, 2 * ALL);
        for (x, y, width, height) in &rects {
            region.add(*x, *y, *width, *height);
        }
    }
}

/// Os passos, na ordem em que foram pedidos.
pub(super) fn perform(steps: Vec<Step>) -> Task<Message> {
    steps
        .into_iter()
        .map(|step| Task::done(Message::Layer(action(step))))
        .fold(Task::none(), Task::chain)
}

/// O motor sobre o `wlr-layer-shell`.
pub(super) fn run() -> Result<(), iced_layershell::Error> {
    // Sem isto o pacote sobe uma thread que fica de olho na área de transferência.
    iced_layershell::disable_clipboard();

    daemon(|| Stage::new(Engine::Layer), || NAMESPACE.to_owned(), update, view)
        .subscription(subscription)
        .scale_factor(scale)
        .theme(|_: &Stage, _: window::Id| tk::iced_theme())
        .style(|_: &Stage, _: &iced::Theme| iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: tk::TEXT,
        })
        .settings(Settings {
            layer_settings: LayerShellSettings {
                start_mode: StartMode::Background,
                keyboard_interactivity: KeyboardInteractivity::None,
                events_transparent: true,
                ..Default::default()
            },
            ..Default::default()
        })
        .antialiasing(true)
        .font(tk::CINZEL)
        .font(tk::EB_GARAMOND)
        .default_font(tk::body_font())
        .run()
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::overlays::stage::Margins;

    /// O que o compositor recebe quando uma superfície nasce.
    fn superficie(passo: Step) -> NewLayerShellSettings {
        match action(passo) {
            LayerShellCustomActionWithId(_, LayerShellCustomAction::NewLayerShell { settings, .. }) => settings,
            outro => panic!("abrir cria uma superfície: {outro:?}"),
        }
    }

    fn abrir(keyboard: bool) -> Step {
        Step::Open {
            id: window::Id::unique(),
            size: (528, 360),
            margins: Margins { bottom: 0, left: 1016 },
            monitor: "DP-1".into(),
            keyboard,
        }
    }

    #[test]
    fn a_ancora_nao_recebe_mouse_nem_teclado_e_fica_atras_de_tudo() {
        let passo = Step::Anchor { id: window::Id::unique(), monitor: String::new() };
        let settings = superficie(passo);
        assert_eq!(settings.keyboard_interactivity, KeyboardInteractivity::None);
        assert!(settings.events_transparent);
        assert_eq!(settings.layer, Layer::Background);
        assert_eq!(settings.size, Some((1, 1)));
        assert_eq!(settings.output_option, OutputOption::Active, "sem monitor, o compositor escolhe");
    }

    /// Nenhuma tecla do jogador passa pelo HUD, e nada recebe clique antes da primeira medida.
    #[test]
    fn toda_superficie_nasce_sem_teclado_e_sem_clique() {
        let settings = superficie(abrir(false));
        assert_eq!(settings.keyboard_interactivity, KeyboardInteractivity::None);
        assert!(settings.events_transparent);
        assert_eq!(settings.layer, Layer::Overlay);
        assert_eq!(settings.output_option, OutputOption::OutputName("DP-1".into()));
        assert_eq!(settings.size, Some((528, 360)));
        assert_eq!(settings.margin, Some((0, 0, 0, 1016)), "a posição vai pelas margens");
    }

    /// O menu fica com o teclado enquanto está à vista, e também não recebe clique antes de medir.
    #[test]
    fn so_quem_pede_o_teclado_fica_com_ele() {
        let menu = superficie(abrir(true));
        assert_eq!(menu.keyboard_interactivity, KeyboardInteractivity::Exclusive);
        assert!(menu.events_transparent);
    }

    /// A janela de preço pede o teclado com o campo de número aberto, e o solta quando ele fecha.
    #[test]
    fn a_janela_aberta_pede_e_solta_o_teclado() {
        let id = window::Id::unique();
        for (on, esperado) in [(true, KeyboardInteractivity::Exclusive), (false, KeyboardInteractivity::None)] {
            match action(Step::Keyboard(id, on)) {
                LayerShellCustomActionWithId(Some(quem), LayerShellCustomAction::KeyboardInteractivityChange(modo)) => {
                    assert_eq!((quem, modo), (id, esperado));
                }
                outro => panic!("{outro:?}"),
            }
        }
    }
}
