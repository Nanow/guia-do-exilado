//! O widget dos alarmes — porte de `widget-alarm.component.ts`.
//!
//! O nome, o tempo que falta e os botões (pausar, repetir, tirar), numa linha só, com a barra fina embaixo.
//! Tocando, vira um bloco na cor de aviso com "Tempo encerrado", o nome e dois botões de verdade (dispensar e
//! repetir). Arrasta-se pelo cabeçalho, como uma janela pela barra de título (até 10/12/2026, por uma alça à
//! esquerda); o X fecha até o próximo alarme. Só o cabeçalho e os botões recebem clique: o resto do cartão deixa o
//! clique passar para o jogo. Desenho do canvas "Overlays — redesenho" (03/12/2026).

use iced::border::Radius;
use iced::widget::{button, column, container, mouse_area, row, stack, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding, Size};

use gde_core::tools::{AlarmState, WidgetAlarm, WidgetCommand};
use gde_core::Dictionary;

use crate::motion::Pace;
use crate::ornaments;
use crate::overlays::measure;
use crate::overlays::widget::{u, Message, WidgetsFrame};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

pub fn view<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let ringing = frame.snap.alarms.iter().any(|alarm| alarm.state == AlarmState::Ringing);
    let body = frame.snap.alarms.iter().fold(Column::new().spacing(u(12.0)), |body, alarm| {
        body.push(if alarm.state == AlarmState::Ringing { finished(theme, dict, alarm) } else { running(theme, dict, alarm) })
    });
    let card = card(
        column![
            head(theme, Icon::Timer, dict.t("widget.alarms"), Message::Do(WidgetCommand::AlarmClose)),
            widgets::hairline(tk::LINE),
            body.padding(Padding { top: u(12.0), right: u(14.0), bottom: u(14.0), left: u(14.0) }),
        ],
        if ringing { tk::WARN } else { tk::LINE_2 },
    );
    stack![card, ornaments::alarm(pace, ringing)].into()
}

/// O cartão de um widget: o painel do HUD, com a borda que esquenta quando o alarme toca.
pub(super) fn card<'a>(content: impl Into<Element<'a, Message>>, edge: Color) -> Element<'a, Message> {
    container(content)
        .clip(true)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::PANEL, 0.96))),
            border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// A altura do cabeçalho de um widget, em pixels de uma tela de 1080p (a régua do [`u`]).
pub(super) const HEAD: f32 = 36.0;

/// Ícone, título e fechar, numa linha só. A linha toda, menos o fechar, arrasta o widget, como a barra de título de uma
/// janela (até 10/12/2026 era uma alça à esquerda, como a do HUD).
pub(super) fn head<'a>(theme: Theme, icon: Icon, title: String, close: Message) -> Element<'a, Message> {
    let title = container(
        text(tk::spaced(&title.to_uppercase()))
            .font(tk::title_font())
            .size(theme.fs(Fs::Xs))
            .color(tk::COPPER_2)
            .wrapping(text::Wrapping::None),
    )
    .width(Length::Fill)
    .clip(true);
    // A faixa que arrasta, com o recuo da esquerda dentro dela: pegar rente à borda também arrasta.
    let bar = container(row![widgets::glyph(theme, icon, u(17.0), tk::COPPER_2), title].spacing(u(10.0)).align_y(iced::Alignment::Center))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding { left: u(14.0), ..Padding::ZERO })
        .align_y(iced::alignment::Vertical::Center);
    let bar = measure::hit(mouse_area(bar).on_press(Message::Grab).interaction(iced::mouse::Interaction::Grab));
    let close = widgets::ghost_btn(theme, Icon::Hide, u(15.0), Size::new(u(36.0), u(32.0)), tk::MUTED, Some(close));
    row![bar, measure::hit(close)]
        .spacing(u(10.0))
        .height(Length::Fixed(u(HEAD)))
        .padding(Padding { right: u(4.0), ..Padding::ZERO })
        .align_y(iced::Alignment::Center)
        .into()
}

/// Uma barra de progresso de 0 a 100, fina.
pub(super) fn bar<'a>(pct: u32, color: Color) -> Element<'a, Message> {
    let pct = pct.min(100) as u16;
    let fill: Element<'a, Message> = if pct == 0 {
        Space::new().width(Length::FillPortion(1)).into()
    } else {
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::FillPortion(pct))
            .style(move |_| container::Style {
                background: Some(Background::Color(color)),
                border: Border { radius: Radius::new(999.0), ..Default::default() },
                ..Default::default()
            })
            .into()
    };
    let rest = Space::new().width(Length::FillPortion((100 - pct).max(1)));
    container(Row::new().push(fill).push(rest))
        .height(Length::Fixed(u(4.0)))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.06))),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Um botão de ícone do widget, que recebe clique.
fn tool<'a>(theme: Theme, icon: Icon, command: WidgetCommand) -> Element<'a, Message> {
    measure::hit(widgets::ghost_btn(
        theme,
        icon,
        u(16.0),
        Size::new(u(32.0), u(32.0)),
        tk::TEXT_2,
        Some(Message::Do(command)),
    ))
}

/// Rodando ou pausado: o nome e o tempo na mesma linha que os botões, a barra embaixo. Pausado, tudo apaga e a
/// palavra "Pausado" vai embaixo do nome.
fn running<'a>(theme: Theme, dict: Dictionary, alarm: &'a WidgetAlarm) -> Element<'a, Message> {
    let paused = alarm.state == AlarmState::Paused;
    let (name, time) = if paused { (tk::MUTED, tk::MUTED) } else { (tk::TEXT_2, tk::TITLE) };
    let toggle = if paused {
        tool(theme, Icon::Play, WidgetCommand::AlarmResume(alarm.id.clone()))
    } else {
        tool(theme, Icon::Pause, WidgetCommand::AlarmPause(alarm.id.clone()))
    };
    let mut label = Column::new().push(
        text(alarm.label.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(name).wrapping(text::Wrapping::None),
    );
    if paused {
        label = label.push(text(dict.t("timer.paused")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED));
    }
    column![
        row![
            container(label).width(Length::Fill).clip(true),
            container(text(alarm.time.as_str()).font(tk::body_font()).size(theme.fs(Fs::Xl)).color(time))
                .padding(Padding { right: u(4.0), ..Padding::ZERO }),
            toggle,
            tool(theme, Icon::Reset, WidgetCommand::AlarmRestart(alarm.id.clone())),
            tool(theme, Icon::Trash, WidgetCommand::AlarmRemove(alarm.id.clone())),
        ]
        .spacing(u(2.0))
        .align_y(iced::Alignment::Center),
        bar(alarm.pct, if paused { tk::MUTED } else { tk::COPPER }),
    ]
    .spacing(u(6.0))
    .into()
}

/// Um botão de texto do alarme tocando. O primeiro é o que se espera (dispensar), aceso em cobre.
fn answer<'a>(theme: Theme, label: String, primary: bool, command: WidgetCommand) -> Element<'a, Message> {
    measure::hit(
        button(
            container(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)))
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Center),
        )
        .width(Length::FillPortion(1))
        .height(Length::Fixed(u(38.0)))
        .padding(Padding::from([u(6.0), u(8.0)]))
        .on_press(Message::Do(command))
        .style(move |_, status| {
            let lit = widgets::Touch::of(status).lit();
            button::Style {
                background: primary.then_some(Background::Color(tk::COPPER_DIM)),
                text_color: if primary {
                    tk::TITLE
                } else if lit {
                    tk::EMBER
                } else {
                    tk::TEXT_2
                },
                border: Border {
                    color: match (primary, lit) {
                        (true, true) => tk::EMBER,
                        (true, false) => tk::COPPER,
                        (false, true) => tk::COPPER_DIM,
                        (false, false) => tk::LINE_2,
                    },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        }),
    )
}

/// Tocando: um bloco na cor de aviso, com o nome em destaque e os dois botões.
fn finished<'a>(theme: Theme, dict: Dictionary, alarm: &'a WidgetAlarm) -> Element<'a, Message> {
    let title = row![
        widgets::glyph(theme, Icon::Timer, u(18.0), tk::WARN),
        text(tk::spaced(&dict.t("widget.finished").to_uppercase()))
            .font(tk::title_font())
            .size(theme.fs(Fs::Xs))
            .color(tk::WARN)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(u(8.0))
    .align_y(iced::Alignment::Center);
    let block = column![
        title,
        text(alarm.label.as_str()).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
        row![
            answer(theme, dict.t("widget.dismiss"), true, WidgetCommand::AlarmSilence),
            answer(theme, dict.t("widget.repeat"), false, WidgetCommand::AlarmRestart(alarm.id.clone())),
        ]
        .spacing(u(8.0)),
    ]
    .spacing(u(8.0));
    container(block)
        .width(Length::Fill)
        .padding(Padding { top: u(10.0), right: u(12.0), bottom: u(12.0), left: u(12.0) })
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::WARN, 0.10))),
            border: Border { color: tk::with_alpha(tk::WARN, 0.55), width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}
