//! O widget das notas fixadas — porte de `widget-note.component.ts`.
//!
//! O título, o texto e os objetivos de cada nota fixada; um clique no círculo marca o objetivo, o X de
//! cada nota a solta do jogo, e o X de cima solta todas. Só a alça e os botões recebem clique.

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Space};
use iced::{Background, Border, Element, Length, Padding, Size};

use gde_core::tools::{NoteTask, WidgetCommand, WidgetNote};
use gde_core::Dictionary;

use crate::overlays::measure;
use crate::overlays::widget::{u, Message, WidgetsFrame};
use crate::overlays::widget_alarm::{bar, card, head};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

pub fn view<'a>(theme: Theme, dict: Dictionary, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let mut body = Column::new().spacing(u(12.0)).padding(Padding { bottom: u(12.0), ..Padding::from([u(8.0), u(14.0)]) });
    for (i, note) in frame.snap.notes.iter().enumerate() {
        if i > 0 {
            body = body.push(widgets::hairline(tk::LINE));
        }
        body = body.push(one(theme, dict, note));
    }
    card(
        column![
            head(theme, Icon::Pin, dict.t("widget.notes"), Message::Do(WidgetCommand::NoteClose)),
            widgets::hairline(tk::LINE),
            body,
        ],
        tk::LINE_2,
    )
}

fn one<'a>(theme: Theme, dict: Dictionary, note: &'a WidgetNote) -> Element<'a, Message> {
    let title = if note.title.is_empty() { dict.t("tools.untitled") } else { note.title.clone() };
    let unpin = widgets::ghost_btn(
        theme,
        Icon::Hide,
        u(13.0),
        Size::new(u(30.0), u(26.0)),
        tk::MUTED,
        Some(Message::Do(WidgetCommand::NoteUnpin(note.id.clone()))),
    );
    let mut lines = Column::new().spacing(u(6.0)).push(
        row![
            container(text(title).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TITLE)).width(Length::Fill),
            measure::hit(unpin),
        ]
        .align_y(iced::Alignment::Center),
    );
    if !note.text.is_empty() {
        lines = lines.push(text(note.text.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2));
    }
    if !note.tasks.is_empty() {
        for task in &note.tasks {
            lines = lines.push(task_line(theme, &note.id, task));
        }
        let done = note.tasks.iter().filter(|task| task.done).count();
        let pct = ((done as f64 / note.tasks.len() as f64) * 100.0).round() as u32;
        lines = lines.push(
            row![
                container(bar(pct, tk::OK)).width(Length::Fill),
                text(format!("{done}/{}", note.tasks.len())).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
            ]
            .spacing(u(8.0))
            .align_y(iced::Alignment::Center),
        );
    }
    lines.into()
}

/// Um objetivo: o círculo (que recebe clique) e o texto, riscado quando feito.
fn task_line<'a>(theme: Theme, note: &str, task: &'a NoteTask) -> Element<'a, Message> {
    let side = u(18.0);
    let mark: Element<'a, Message> = if task.done {
        widgets::glyph(theme, Icon::Check, u(12.0), tk::BG)
    } else {
        Space::new().into()
    };
    let done = task.done;
    let circle = button(
        container(mark)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center),
    )
    .width(Length::Fixed(side))
    .height(Length::Fixed(side))
    .padding(0)
    .on_press(Message::Do(WidgetCommand::NoteTask { note: note.to_owned(), task: task.id.clone() }))
    .style(move |_, status| button::Style {
        background: done.then_some(Background::Color(tk::OK)),
        border: Border {
            color: if Touch::of(status).lit() { tk::EMBER } else if done { tk::OK } else { tk::LINE_2 },
            width: 1.0,
            radius: Radius::new(side / 2.0),
        },
        ..Default::default()
    });
    let ink = if task.done { tk::MUTED } else { tk::TEXT };
    row![
        measure::hit(circle),
        text(task.text.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill),
    ]
    .spacing(u(8.0))
    .align_y(iced::Alignment::Center)
    .into()
}
