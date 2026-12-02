//! O HUD da campanha — porte de `src/app/hud/hud.component.html`, no desenho de 01/12/2026.
//!
//! O overlay não tem estado nem regra: recebe o [`HudSnapshot`] que a janela principal montou e
//! devolve [`Message`], que a raiz traduz em [`HudCommand`]. Tudo o que aparece aqui já chegou
//! pronto e traduzido.
//!
//! **Por cima do jogo nada se mexe sozinho.** O HUD só anima acontecimento, uma vez e para: área nova
//! varre o fio do topo, etapa nova solta faíscas, alarme bate três vezes. Entre um e outro ele não
//! pede quadro nenhum à placa de vídeo.

use iced::border::Radius;
use iced::widget::{column, container, mouse_area, row, stack, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding, Size};

use gde_core::data::StepKind;
use gde_core::hud::{HudCommand, HudSnapshot};
use gde_core::{overlay, Dictionary};

use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::measure;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quantas recompensas e quantos opcionais o HUD mostra. O resto fica para a aba Campanha, igual
/// ao `slice(0, 2)` do app atual.
const MAX_LINHAS: usize = 2;

/// Largura da coluna dos ícones, em pixels do desenho. É ela que põe o título, as notas e todas as
/// linhas na mesma vertical.
const ICONES: f32 = 40.0;

/// Pixels do desenho (tela de 1080p) em unidades do HUD.
///
/// O HUD tem régua **fixa**, diferente da janela principal: ele divide a tela com o jogo, então quem o
/// aumenta é a altura da tela (o zoom do `gde_core::overlay`), nunca a largura dele.
fn u(px: f32) -> f32 {
    px / overlay::DESIGN_SCALE as f32
}

/// O que o jogador pede pelo HUD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    Prev,
    Next,
    OpenRoute,
    Close,
    /// Pegou a alça: a raiz começa a arrastar a janela.
    Drag,
}

impl Message {
    /// O comando que a janela principal executa. `None` para o que é só da janela (o arrasto).
    pub const fn command(self) -> Option<HudCommand> {
        match self {
            Self::Prev => Some(HudCommand::Prev),
            Self::Next => Some(HudCommand::Next),
            Self::OpenRoute => Some(HudCommand::OpenRoute),
            Self::Close => Some(HudCommand::Close),
            Self::Drag => None,
        }
    }
}

/// O ícone do tipo de passo, no losango do objetivo.
const fn kind_icon(kind: StepKind) -> Icon {
    match kind {
        StepKind::Boss => Icon::Skull,
        StepKind::Travel => Icon::Route,
        StepKind::Optional => Icon::Plus,
        // Missão e cidade são conversa com alguém. O losango neutro do app atual sumiria aqui: a
        // moldura já é um losango.
        StepKind::Quest | StepKind::Town => Icon::Chat,
    }
}

/// O HUD. A altura é a do conteúdo: a sobra da janela fica transparente, sem caixa vazia sobre o jogo.
pub fn view<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    snap: &'a HudSnapshot,
) -> Element<'a, Message> {
    // O retrato vazio vem com opacidade 0, e um HUD invisível não serve para nada.
    let opacity = if snap.opacity > 0.0 { snap.opacity.min(1.0) as f32 } else { 1.0 };
    let ringing = snap.alarms.iter().any(|alarm| alarm.ringing);

    let card = container(column![
        ornaments::sweep(pace, motion::key(&snap.area_name), u(2.0)),
        head(theme, pace, snap),
        widgets::hairline(tk::LINE),
        main_row(theme, dict, pace, snap),
        widgets::hairline(tk::LINE),
        footer(theme, dict, snap),
    ])
    .clip(true)
    .width(Length::Fill)
    .style(move |_| container::Style {
        background: Some(Background::Color(tk::with_alpha(tk::PANEL, opacity))),
        border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
        ..Default::default()
    });

    stack![card, ornaments::alarm(pace, ringing)].into()
}

/// Um texto do HUD.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> Element<'a, Message> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color).into()
}

/// Alça, `ATO 1 ◆ Clearfell` e fechar, numa linha só.
fn head<'a>(theme: Theme, pace: Pace, snap: &'a HudSnapshot) -> Element<'a, Message> {
    // A alça é o arrasto da janela, como o `-webkit-app-region: drag` de hoje.
    let grip = container(widgets::glyph(theme, Icon::Grip, u(16.0), tk::MUTED))
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center);
    let grip = measure::hit(
        mouse_area(grip).on_press(Message::Drag).interaction(iced::mouse::Interaction::Grab),
    );

    let mut line = Row::new().spacing(u(10.0)).align_y(iced::Alignment::Center).push(grip);
    if !snap.act_label.is_empty() {
        line = line
            .push(
                text(tk::spaced(&snap.act_label.to_uppercase()))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::Xs))
                    .color(tk::COPPER_2),
            )
            .push(say(theme, "·", Fs::Sm, tk::COPPER_DIM));
    }
    // A área nova entra quente e esfria. Sem cor própria: quem pinta é o invólucro.
    let area = text(&snap.area_name).font(tk::body_font()).size(theme.fs(Fs::Sm));
    line = line.push(
        container(
            motion::reveal(pace, motion::key(&snap.area_name), area).cool(tk::TITLE).waits(),
        )
        .width(Length::Fill),
    );
    let close = Size::new(u(40.0), u(36.0));
    let close = widgets::ghost_btn(theme, Icon::Hide, u(16.0), close, tk::MUTED, Some(Message::Close));
    line.push(measure::hit(close))
        .height(Length::Fixed(u(38.0)))
        .padding(Padding { left: u(14.0), right: u(4.0), ..Padding::ZERO })
        .into()
}

/// A faixa do meio: seta, objetivo e tudo o que vem com ele, seta. As setas tomam a altura inteira:
/// alvo grande, porque o jogador clica nelas no meio da partida.
fn main_row<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    snap: &'a HudSnapshot,
) -> Element<'a, Message> {
    let mut info = Column::new().spacing(u(8.0)).push(objective(theme, dict, pace, snap));

    for group in snap.rewards.iter().take(MAX_LINHAS) {
        info = info.push(reward_line(theme, group));
    }
    for optional in snap.optionals.iter().take(MAX_LINHAS) {
        info = info.push(optional_line(theme, dict, optional));
    }
    if !snap.destination.is_empty() {
        info = info.push(detail(
            theme,
            Icon::Pin,
            tk::COPPER,
            vec![
                say(theme, dict.t("hud.destination"), Fs::Sm, tk::MUTED),
                say(theme, snap.destination.as_str(), Fs::Sm, tk::TEXT),
            ],
        ));
    }
    if let Some(tip) = &snap.vendor_tip {
        info = info.push(vendor_tip(theme, dict, tip));
    }
    for alarm in &snap.alarms {
        info = info.push(alarm_line(theme, dict, alarm));
    }
    if snap.clicks_blocked {
        info = info.push(detail(
            theme,
            Icon::Info,
            tk::MUTED,
            vec![say(theme, dict.t("hud.noClicks"), Fs::Sm, tk::TEXT_2)],
        ));
    }

    // Etapa nova: o conteúdo entra de lado, saindo de trás da cor do painel.
    let step = motion::key((&snap.area_name, &snap.step_title));
    let info = motion::reveal(
        pace,
        step,
        container(info).width(Length::Fill).padding(Padding::from([u(14.0), 0.0])),
    )
    .aside(u(10.0))
    .veil(tk::PANEL)
    .waits();

    row![
        arrow(theme, Icon::ChevronLeft, tk::MUTED, snap.has_prev.then_some(Message::Prev)),
        info,
        arrow(theme, Icon::ChevronRight, tk::COPPER_2, snap.has_next.then_some(Message::Next)),
    ]
    .spacing(u(4.0))
    .height(Length::Shrink)
    .into()
}

/// Uma das setas, da altura da faixa.
fn arrow<'a>(theme: Theme, icon: Icon, color: Color, message: Option<Message>) -> Element<'a, Message> {
    let on = message.is_some();
    let tint = if on { color } else { tk::with_alpha(color, 0.3) };
    let mark = container(widgets::glyph(theme, icon, u(20.0), tint))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);
    let arrow = iced::widget::button(mark)
        .width(Length::Fixed(u(44.0)))
        .height(Length::Fill)
        .padding(0)
        .on_press_maybe(message)
        .style(|_, status| {
            let heat = match widgets::Touch::of(status) {
                widgets::Touch::Hover => 0.10,
                widgets::Touch::Down => 0.18,
                widgets::Touch::Rest | widgets::Touch::Off => 0.0,
            };
            iced::widget::button::Style {
                background: Some(tk::vertical(
                    tk::with_alpha(tk::EMBER, 0.0),
                    tk::with_alpha(tk::EMBER, heat),
                )),
                ..Default::default()
            }
        });
    // Seta apagada não rouba o clique do jogo.
    if on {
        measure::hit(arrow)
    } else {
        arrow.into()
    }
}

/// O objetivo do passo: o losango com o tipo, o título e as notas.
fn objective<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    snap: &'a HudSnapshot,
) -> Element<'a, Message> {
    let side = u(ICONES);
    let mark = container(widgets::glyph(theme, kind_icon(snap.step_kind), u(18.0), tk::FORGE_TEXT))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);
    let step = motion::key((&snap.area_name, &snap.step_title));
    let mark = stack![ornaments::node(pace, step, side), mark];

    let title = text(&snap.step_title)
        .font(tk::body_font())
        .size(theme.fs(Fs::Lg))
        .line_height(1.22)
        .color(tk::TITLE);
    let mut words = Column::new().spacing(u(2.0)).width(Length::Fill);
    if snap.optional_focus {
        words = words.push(optional_tag(theme, dict));
    }
    words = words.push(title);
    for note in &snap.step_notes {
        words = words.push(say(theme, note.as_str(), Fs::Sm, tk::MUTED));
    }
    row![mark, words].spacing(u(14.0)).align_y(iced::Alignment::Center).into()
}

/// `(opcional)`, a marcação em cobre do app atual.
fn optional_tag<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    say(theme, format!("({})", dict.t("hud.optional")), Fs::Sm, tk::COPPER)
}

/// Uma linha de detalhe: ícone na coluna dos ícones e os textos ao lado, quebrando se não couberem.
fn detail<'a>(
    theme: Theme,
    icon: Icon,
    tint: Color,
    parts: Vec<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mark = container(widgets::glyph(theme, icon, u(18.0), tint))
        .width(Length::Fixed(u(ICONES)))
        .align_x(iced::alignment::Horizontal::Center);
    row![mark, container(Row::with_children(parts).spacing(u(10.0)).wrap().vertical_spacing(0)).width(Length::Fill)]
        .spacing(u(14.0))
        .align_y(iced::Alignment::Center)
        .into()
}

/// Os nomes dos itens de uma recompensa, separados por vírgula.
///
/// Os itens chegam com o nome do ícone do jogo (`gem-skill`, `gold`); o conjunto de ícones do jogo
/// ainda não foi portado, então por enquanto vale o nome do item, que é o que o jogador lê.
fn item_names(items: &[gde_core::rewards::RewardItem]) -> String {
    items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>().join(", ")
}

/// Uma recompensa do passo.
fn reward_line<'a>(theme: Theme, group: &'a gde_core::rewards::RewardGroup) -> Element<'a, Message> {
    let mut parts = vec![say(theme, item_names(&group.items), Fs::Sm, tk::BLUE)];
    if let Some(from) = &group.from {
        parts.push(say(theme, from.as_str(), Fs::Sm, tk::MUTED));
    }
    detail(theme, Icon::Gift, tk::COPPER, parts)
}

/// Um conteúdo opcional do passo.
fn optional_line<'a>(
    theme: Theme,
    dict: Dictionary,
    optional: &'a gde_core::rewards::OptionalText,
) -> Element<'a, Message> {
    let mut parts = vec![
        optional_tag(theme, dict),
        say(theme, optional.text.as_str(), Fs::Sm, tk::TEXT_2),
    ];
    if !optional.reward.is_empty() {
        parts.push(say(theme, item_names(&optional.reward), Fs::Sm, tk::BLUE));
    }
    detail(theme, Icon::Plus, tk::COPPER, parts)
}

/// A dica do vendedor, na cidade, com a tecla que abre as buscas.
fn vendor_tip<'a>(
    theme: Theme,
    dict: Dictionary,
    tip: &'a gde_core::hud::VendorTip,
) -> Element<'a, Message> {
    let mut line = row![container(detail(
        theme,
        Icon::Bag,
        tk::COPPER_2,
        vec![
            say(theme, dict.t("campaign.vendorTitle"), Fs::Sm, tk::TEXT),
            say(theme, dict.tp("hud.vendorTip", &[("n", &tip.count.to_string())]), Fs::Sm, tk::MUTED),
        ],
    ))
    .width(Length::Fill)]
    .align_y(iced::Alignment::Center);
    if !tip.key.is_empty() {
        line = line.push(widgets::chip(theme, tip.key.clone()));
    }
    line.into()
}

/// Um alarme ligado: tocando em laranja, pausado apagado.
fn alarm_line<'a>(
    theme: Theme,
    dict: Dictionary,
    alarm: &'a gde_core::hud::HudAlarm,
) -> Element<'a, Message> {
    let tint = if alarm.ringing {
        tk::WARN
    } else if alarm.paused {
        tk::MUTED
    } else {
        tk::TEXT_2
    };
    let mut parts = Vec::new();
    if !alarm.label.is_empty() {
        parts.push(say(theme, alarm.label.as_str(), Fs::Sm, tk::MUTED));
    }
    let value = if alarm.ringing { dict.t("tools.done") } else { alarm.time.clone() };
    parts.push(say(theme, value, Fs::Sm, tint));
    detail(theme, Icon::Timer, tint, parts)
}

/// O rodapé: cronômetro, tempo do ato, nível e "ver a rota".
fn footer<'a>(theme: Theme, dict: Dictionary, snap: &'a HudSnapshot) -> Element<'a, Message> {
    let mut line = Row::new().spacing(u(16.0)).align_y(iced::Alignment::Center);

    if snap.timer.enabled {
        let running = snap.timer.status == gde_core::timer::TimerStatus::Running;
        let (total, act) = if running { (tk::TITLE, tk::TEXT_2) } else { (tk::TEXT_2, tk::MUTED) };
        line = line.push(say(theme, snap.timer.total.as_str(), Fs::Md, total)).push(
            row![
                say(theme, dict.t("timer.act"), Fs::Sm, tk::MUTED),
                say(theme, snap.timer.act.as_str(), Fs::Sm, act),
            ]
            .spacing(u(5.0)),
        );
    }

    if let Some(level) = snap.level.char_level {
        let tint = match snap.level.state {
            gde_core::level::LevelState::Danger => tk::DANGER,
            gde_core::level::LevelState::Warn => tk::WARN,
            gde_core::level::LevelState::Edge => tk::EDGE,
            gde_core::level::LevelState::Ok => tk::OK,
            gde_core::level::LevelState::None => tk::TEXT_2,
        };
        let label = if snap.level.diff.is_empty() {
            format!("{} {level}", dict.t("level.char"))
        } else {
            format!("{} {level} ({})", dict.t("level.char"), snap.level.diff)
        };
        line = line.push(say(theme, label, Fs::Sm, tint));
    }

    let route = iced::widget::button(
        row![
            widgets::glyph(theme, Icon::Map, u(17.0), tk::COPPER),
            text(dict.t("hud.viewRoute")).font(tk::body_font()).size(theme.fs(Fs::Sm)),
        ]
        .spacing(u(8.0))
        .height(Length::Fill)
        .align_y(iced::Alignment::Center),
    )
    .height(Length::Fixed(u(44.0)))
    .padding(Padding::from([0.0, u(12.0)]))
    .on_press(Message::OpenRoute)
    .style(|_, status| iced::widget::button::Style {
        background: None,
        text_color: if widgets::Touch::of(status).lit() { tk::EMBER } else { tk::TEXT_2 },
        ..Default::default()
    });

    container(line.push(Space::new().width(Length::Fill)).push(measure::hit(route)))
        .height(Length::Fixed(u(44.0)))
        .padding(Padding { left: u(14.0), right: u(4.0), ..Padding::ZERO })
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::UiLang;

    #[test]
    fn as_mensagens_viram_comandos() {
        assert_eq!(Message::Prev.command(), Some(HudCommand::Prev));
        assert_eq!(Message::Next.command(), Some(HudCommand::Next));
        assert_eq!(Message::OpenRoute.command(), Some(HudCommand::OpenRoute));
        assert_eq!(Message::Close.command(), Some(HudCommand::Close));
        assert_eq!(Message::Drag.command(), None, "o arrasto é da janela, não do app");
    }

    /// Todo tipo de passo tem ícone — nenhum cai em branco.
    #[test]
    fn todo_tipo_de_passo_tem_icone() {
        for kind in [
            StepKind::Boss,
            StepKind::Quest,
            StepKind::Travel,
            StepKind::Optional,
            StepKind::Town,
        ] {
            let _ = kind_icon(kind);
        }
        assert_eq!(kind_icon(StepKind::Boss), Icon::Skull);
        assert_eq!(kind_icon(StepKind::Travel), Icon::Route);
        assert_eq!(kind_icon(StepKind::Optional), Icon::Plus);
        assert_eq!(kind_icon(StepKind::Quest), Icon::Chat);
    }

    /// Todo texto que o HUD escreve existe nos dois idiomas.
    #[test]
    fn o_hud_tem_todo_o_texto_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in [
                "hud.drag",
                "hud.optional",
                "hud.destination",
                "hud.viewRoute",
                "hud.waiting",
                "hud.noClicks",
                "hud.vendorTip",
                "campaign.vendorTitle",
                "campaign.step",
                "tools.done",
                "timer.act",
                "level.char",
            ] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// O HUD desenha sem travar em qualquer estado — inclusive vazio.
    #[test]
    fn o_hud_monta_em_qualquer_estado() {
        let theme = Theme::default();
        let dict = Dictionary::new(UiLang::PtBr);

        let vazio = HudSnapshot::default();
        let _: Element<'_, Message> = view(theme, dict, Pace::STILL, &vazio);

        let cheio = HudSnapshot {
            act_label: "Ato 1".into(),
            area_name: "Clearfell".into(),
            step_title: "Mate o chefe".into(),
            step_kind: StepKind::Boss,
            step_notes: vec!["uma nota".into()],
            destination: "Hunting Grounds".into(),
            has_prev: true,
            has_next: true,
            optional_focus: true,
            vendor_tip: Some(gde_core::hud::VendorTip { count: 3, key: "F6".into() }),
            alarms: vec![gde_core::hud::HudAlarm {
                label: "chá".into(),
                time: "02:00".into(),
                ringing: true,
                paused: false,
            }],
            timer: gde_core::hud::HudTimer {
                enabled: true,
                total: "01:23:45".into(),
                act: "12:34".into(),
                ..Default::default()
            },
            level: gde_core::hud::HudLevel {
                char_level: Some(42),
                diff: "+2".into(),
                ..Default::default()
            },
            opacity: 0.94,
            clicks_blocked: true,
            ..Default::default()
        };
        let _: Element<'_, Message> = view(theme, dict, Pace::overlay(Default::default()), &cheio);
    }

    /// A régua do desenho não muda com o tamanho do HUD na tela. Se mudasse, encolher o HUD mexeria nos
    /// espaços e nos ícones e não no texto, e ele sairia deformado.
    #[test]
    fn encolher_o_hud_nao_muda_a_regua_do_desenho() {
        assert!((u(120.0) - 100.0).abs() < 1e-4);
        // O mesmo HUD mede o mesmo, em unidades, em qualquer tamanho de tela: quem encolhe é o zoom.
        let report = mede(&passo(true, true), Size::new(440.0, 300.0));
        let maior = report.hits.iter().map(|hit| hit.width).fold(0.0, f32::max);
        assert!(maior > 60.0, "{:?}", report.hits);
        let setas = report.hits.iter().filter(|hit| (hit.width - u(44.0)).abs() < 0.01).count();
        assert_eq!(setas, 2, "as duas setas têm 44 px do desenho: {:?}", report.hits);
    }

    /// O layout de verdade, medido pelo mesmo widget que o processo dos overlays usa.
    fn mede(snap: &HudSnapshot, window: Size) -> measure::Report {
        use iced::advanced::graphics::text::font_system;
        use iced::advanced::renderer::Headless;
        use iced::advanced::{clipboard, layout, mouse, widget::Tree, Layout, Shell};
        use std::sync::OnceLock;

        static FONTS: OnceLock<()> = OnceLock::new();
        FONTS.get_or_init(|| {
            for font in [tk::CINZEL, tk::EB_GARAMOND] {
                font_system().write().unwrap().load_font(std::borrow::Cow::Borrowed(font));
            }
        });
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            tk::body_font(),
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("o desenho em software existe em qualquer máquina");

        let theme = Theme::for_width(window.width);
        let content = view(theme, Dictionary::new(UiLang::PtBr), Pace::STILL, snap).map(|_| None);
        let mut element: Element<'_, Option<measure::Report>> = measure::measure(content, Some).into();
        let mut tree = Tree::new(&element);
        let limits = layout::Limits::new(Size::ZERO, window);
        let node = element.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let mut messages = Vec::new();
        let mut shell = Shell::new(&mut messages);
        element.as_widget_mut().update(
            &mut tree,
            &iced::Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &iced::Rectangle::with_size(window),
        );
        messages.into_iter().flatten().next().expect("o primeiro desenho conta as medidas")
    }

    fn passo(has_prev: bool, has_next: bool) -> HudSnapshot {
        HudSnapshot {
            act_label: "Ato 1".into(),
            area_name: "Clearfell".into(),
            step_title: "Mate o chefe".into(),
            has_prev,
            has_next,
            ..Default::default()
        }
    }

    /// O clique é do jogo, menos em cima da alça, do fechar, das setas acesas e do "ver rota".
    #[test]
    fn so_os_botoes_recebem_clique() {
        let window = Size::new(440.0, 300.0);
        assert_eq!(mede(&passo(true, true), window).hits.len(), 5);
        assert_eq!(mede(&passo(false, true), window).hits.len(), 4, "seta apagada não rouba o clique");
        assert_eq!(mede(&passo(false, false), window).hits.len(), 3);

        let report = mede(&passo(true, true), window);
        for hit in &report.hits {
            assert!(hit.width > 8.0 && hit.height > 8.0, "alvo pequeno demais: {hit:?}");
            assert!(hit.x >= 0.0 && hit.x + hit.width <= 440.01, "{hit:?}");
            // O HUD encosta embaixo da janela: nada clicável na sobra de cima.
            assert!(hit.y >= 300.0 - report.height && hit.y + hit.height <= 300.5, "{hit:?}");
        }
        // E o meio do painel, onde está o texto, fica livre para o jogo.
        let meio = iced::Point::new(220.0, 300.0 - report.height / 2.0);
        assert!(!report.hits.iter().any(|hit| hit.contains(meio)), "{:?}", report.hits);
    }

    /// Clica no meio de cada parte clicável, no layout de verdade, e devolve o que cada clique pediu.
    fn clica_em_tudo(snap: &HudSnapshot, window: Size) -> Vec<Vec<Message>> {
        use iced::advanced::renderer::Headless;
        use iced::advanced::{clipboard, layout, mouse, widget::Tree, Layout, Shell};
        use iced::mouse::{Button, Event as Mouse};
        use iced::{Event, Point};

        let hits = mede(snap, window).hits;
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            tk::body_font(),
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("o desenho em software existe em qualquer máquina");
        let theme = Theme::for_width(window.width);
        let mut clicks = Vec::new();
        for hit in hits {
            let content = view(theme, Dictionary::new(UiLang::PtBr), Pace::overlay(Default::default()), snap);
            let mut element: Element<'_, Option<Message>> =
                measure::measure(content.map(Some), |_| None).into();
            let mut tree = Tree::new(&element);
            let limits = layout::Limits::new(Size::ZERO, window);
            let node = element.as_widget_mut().layout(&mut tree, &renderer, &limits);
            let at = Point::new(hit.x + hit.width / 2.0, hit.y + hit.height / 2.0);
            let mut messages = Vec::new();
            for event in [
                Event::Window(iced::window::Event::RedrawRequested(std::time::Instant::now())),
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
                    &iced::Rectangle::with_size(window),
                );
            }
            clicks.push(messages.into_iter().flatten().collect());
        }
        clicks
    }

    /// A região que recebe o mouse e o botão que está debaixo dela têm de ser a mesma coisa: cada parte
    /// clicável pede exatamente um comando, e os cinco são diferentes. Inclusive com o alarme tocando, que
    /// desenha uma camada por cima de tudo.
    #[test]
    fn cada_parte_clicavel_pede_o_seu_comando() {
        let esperado = [Message::Drag, Message::Close, Message::Prev, Message::Next, Message::OpenRoute];
        let tocando = gde_core::hud::HudAlarm { ringing: true, ..Default::default() };
        let com_alarme = HudSnapshot { alarms: vec![tocando], ..passo(true, true) };
        for snap in [passo(true, true), com_alarme] {
            for window in [Size::new(440.0, 300.0), Size::new(440.0, 140.0), Size::new(440.0, 600.0)] {
                let cliques = clica_em_tudo(&snap, window);
                assert_eq!(cliques.concat(), esperado, "janela {window:?}: {cliques:?}");
                assert!(cliques.iter().all(|clique| clique.len() == 1), "{cliques:?}");
            }
        }
        // Na primeira etapa só há o próximo; na última, só o anterior.
        let primeira = clica_em_tudo(&passo(false, true), Size::new(440.0, 300.0)).concat();
        assert_eq!(primeira, [Message::Drag, Message::Close, Message::Next, Message::OpenRoute]);
        let ultima = clica_em_tudo(&passo(true, false), Size::new(440.0, 300.0)).concat();
        assert_eq!(ultima, [Message::Drag, Message::Close, Message::Prev, Message::OpenRoute]);
    }

    /// O conteúdo pede a altura que precisa mesmo quando a janela é pequena: é por aí que ela cresce.
    /// Na altura fixa, com dois alarmes e o aviso de tela cheia, o rodapé saía cortado.
    #[test]
    fn a_altura_pedida_nao_depende_da_altura_da_janela() {
        let alarme = gde_core::hud::HudAlarm { label: "chá".into(), time: "02:00".into(), ..Default::default() };
        let cheio = HudSnapshot {
            alarms: vec![alarme.clone(), alarme],
            clicks_blocked: true,
            destination: "Hunting Grounds".into(),
            ..passo(true, true)
        };
        let folgada = mede(&cheio, Size::new(440.0, 900.0));
        let apertada = mede(&cheio, Size::new(440.0, 120.0));
        assert_eq!(folgada.height, apertada.height);
        assert!(folgada.height > mede(&passo(true, true), Size::new(440.0, 300.0)).height);
    }

    /// A altura que o HUD pede em **todos** os passos da campanha, nos dois idiomas, medida com o
    /// layout de verdade (as fontes do app, sem janela). É o número que a janela do overlay precisa
    /// respeitar: passo que pedir mais que ela sai cortado por baixo, por cima do jogo.
    #[test]
    fn a_altura_do_hud_em_todos_os_passos_do_guia() {
        use iced::advanced::graphics::text::font_system;
        use iced::advanced::renderer::Headless;
        use iced::advanced::{layout, widget::Tree};

        for font in [tk::CINZEL, tk::EB_GARAMOND] {
            font_system().write().unwrap().load_font(std::borrow::Cow::Borrowed(font));
        }
        let renderer = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(
            tk::body_font(),
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("o desenho em software existe em qualquer máquina");

        let width = 440.0;
        let theme = Theme::for_width(width);
        let data = gde_core::GameData::load().unwrap();
        let mut tallest = (0.0f32, String::new());
        let mut crowded = 0.0f32;
        let mut measured = 0;
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let cfg = gde_core::config::prepare(None, lang).config;
            let view_data = gde_core::GameView { data: &data, lang, names: cfg.ui.game_names };
            let start = gde_core::state::PersistedState::default();
            let timer = gde_core::timer::Timer::from_state(&start);
            let env = gde_core::timer::TimerEnv::default();
            let mut guide = gde_core::guide_engine::GuideEngine::from_state(&start);
            loop {
                let pages = guide.pages(view_data, &cfg.guide);
                let snap = gde_core::hud::snapshot(gde_core::hud::HudInput {
                    view: view_data,
                    dict,
                    cfg: &cfg,
                    pages: &pages,
                    timer: &timer,
                    timer_env: &env,
                    level: gde_core::level::LevelCheck { char_level: Some(12), area_level: Some(10) },
                    area_id: None,
                    alarms: Vec::new(),
                });
                let measure = |snap: &HudSnapshot| {
                    let mut element = view(theme, dict, Pace::STILL, snap);
                    let mut tree = Tree::new(&element);
                    let limits = layout::Limits::new(Size::ZERO, Size::new(width, 2000.0));
                    element.as_widget_mut().layout(&mut tree, &renderer, &limits).size().height
                };
                let height = measure(&snap);
                // O pior caso: dois alarmes ligados e o aviso de tela cheia, tudo junto.
                let alarm = gde_core::hud::HudAlarm {
                    label: "chá".into(),
                    time: "02:00".into(),
                    ringing: true,
                    paused: false,
                };
                let full = HudSnapshot {
                    alarms: vec![alarm.clone(), alarm],
                    clicks_blocked: true,
                    ..snap.clone()
                };
                crowded = crowded.max(measure(&full));
                measured += 1;
                if height > tallest.0 {
                    tallest = (height, format!("{} · {}", snap.area_name, snap.step_title));
                }
                if !guide.next(&pages, true, 0) {
                    break;
                }
            }
        }
        println!("o mais alto: {:.0} unidades — {}", tallest.0, tallest.1);
        println!("com dois alarmes e o aviso de tela cheia: {crowded:.0} unidades");
        assert!(measured > 200, "o guia tem 105 passos em cada idioma; medidos {measured}");
        // A altura da janela do HUD, em unidades: a de um 1080p dividida pelo zoom de 1080p.
        let screen = overlay::Screen::new(1920, 1080);
        let window = overlay::hud_size(screen, 1.0).1 as f32 / overlay::zoom(screen, 1.0) as f32;
        assert!(tallest.0 <= window, "{:.0} de {window:.0} unidades em {}", tallest.0, tallest.1);
    }
}
