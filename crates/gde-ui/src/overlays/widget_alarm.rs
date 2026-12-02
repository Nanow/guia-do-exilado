//! O widget dos alarmes — porte de `widget-alarm.component.ts`.
//!
//! O nome, o tempo que falta e os botões (pausar, repetir, tirar). Tocando, vira "tempo encerrado" com
//! "dispensar · repetir". Arrasta-se pela alça; o X fecha até o próximo alarme. Só a alça e os botões
//! recebem clique: o resto do cartão deixa o clique passar para o jogo.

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
    let mut body = Column::new().spacing(u(6.0)).padding(Padding::from([u(4.0), u(14.0)]));
    for alarm in &frame.snap.alarms {
        body = body.push(if alarm.state == AlarmState::Ringing {
            finished(theme, dict, alarm)
        } else {
            running(theme, alarm)
        });
    }
    let card = card(
        column![
            head(theme, Icon::Timer, dict.t("widget.alarms"), Message::Do(WidgetCommand::AlarmClose)),
            widgets::hairline(tk::LINE),
            body.padding(Padding { bottom: u(12.0), ..Padding::from([u(8.0), u(14.0)]) }),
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

/// Ícone, título, alça e fechar, numa linha só — como a cabeça do HUD.
pub(super) fn head<'a>(theme: Theme, icon: Icon, title: String, close: Message) -> Element<'a, Message> {
    let grip = container(widgets::glyph(theme, Icon::Grip, u(16.0), tk::MUTED))
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center);
    let grip = measure::hit(mouse_area(grip).on_press(Message::Grab).interaction(iced::mouse::Interaction::Grab));
    let close = widgets::ghost_btn(theme, Icon::Hide, u(15.0), Size::new(u(36.0), u(32.0)), tk::MUTED, Some(close));
    row![
        widgets::glyph(theme, icon, u(17.0), tk::COPPER_2),
        container(
            text(tk::spaced(&title.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER_2),
        )
        .width(Length::Fill),
        grip,
        measure::hit(close),
    ]
    .spacing(u(10.0))
    .height(Length::Fixed(u(36.0)))
    .padding(Padding { left: u(14.0), right: u(4.0), ..Padding::ZERO })
    .align_y(iced::Alignment::Center)
    .into()
}

/// Uma barra de progresso de 0 a 100.
pub(super) fn bar<'a>(pct: u32, color: Color) -> Element<'a, Message> {
    let pct = pct.min(100) as u16;
    let fill: Element<'a, Message> = if pct == 0 {
        Space::new().width(Length::FillPortion(1)).into()
    } else {
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::FillPortion(pct))
            .style(move |_| container::Style {
                background: Some(Background::Color(color)),
                border: Border { radius: Radius::new(u(3.0)), ..Default::default() },
                ..Default::default()
            })
            .into()
    };
    let rest = Space::new().width(Length::FillPortion((100 - pct).max(1)));
    container(Row::new().push(fill).push(rest))
        .height(Length::Fixed(u(5.0)))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.06))),
            border: Border { radius: Radius::new(u(3.0)), ..Default::default() },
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
        Size::new(u(34.0), u(30.0)),
        tk::TEXT_2,
        Some(Message::Do(command)),
    ))
}

fn running<'a>(theme: Theme, alarm: &'a WidgetAlarm) -> Element<'a, Message> {
    let paused = alarm.state == AlarmState::Paused;
    let tint = if paused { tk::MUTED } else { tk::TITLE };
    let toggle = if paused {
        tool(theme, Icon::Play, WidgetCommand::AlarmResume(alarm.id.clone()))
    } else {
        tool(theme, Icon::Pause, WidgetCommand::AlarmPause(alarm.id.clone()))
    };
    column![
        row![
            widgets::glyph(theme, Icon::Timer, u(15.0), tk::MUTED),
            text(alarm.label.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
        ]
        .spacing(u(6.0))
        .align_y(iced::Alignment::Center),
        row![
            container(text(alarm.time.as_str()).font(tk::body_font()).size(theme.fs(Fs::X2l)).color(tint))
                .width(Length::Fill),
            toggle,
            tool(theme, Icon::Reset, WidgetCommand::AlarmRestart(alarm.id.clone())),
            tool(theme, Icon::Trash, WidgetCommand::AlarmRemove(alarm.id.clone())),
        ]
        .spacing(u(2.0))
        .align_y(iced::Alignment::Center),
        bar(alarm.pct, if paused { tk::MUTED } else { tk::COPPER }),
    ]
    .spacing(u(4.0))
    .padding(Padding::from([u(4.0), 0.0]))
    .into()
}

/// Um link do widget ("dispensar", "repetir"), que recebe clique.
fn link<'a>(theme: Theme, label: String, command: WidgetCommand) -> Element<'a, Message> {
    measure::hit(
        button(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)))
            .padding(Padding::from([u(4.0), u(6.0)]))
            .on_press(Message::Do(command))
            .style(|_, status| button::Style {
                background: None,
                text_color: if widgets::Touch::of(status).lit() { tk::EMBER } else { tk::COPPER_2 },
                ..Default::default()
            }),
    )
}

fn finished<'a>(theme: Theme, dict: Dictionary, alarm: &'a WidgetAlarm) -> Element<'a, Message> {
    column![
        widgets::glyph(theme, Icon::Timer, u(30.0), tk::WARN),
        text(dict.t("widget.finished")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::WARN),
        text(alarm.label.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
        row![
            link(theme, dict.t("widget.dismiss"), WidgetCommand::AlarmSilence),
            text("·").font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_DIM),
            link(theme, dict.t("widget.repeat"), WidgetCommand::AlarmRestart(alarm.id.clone())),
        ]
        .spacing(u(4.0))
        .align_y(iced::Alignment::Center),
    ]
    .spacing(u(4.0))
    .width(Length::Fill)
    .align_x(iced::Alignment::Center)
    .padding(Padding::from([u(6.0), 0.0]))
    .into()
}
