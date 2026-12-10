//! O widget das notas fixadas — porte de `widget-note.component.ts`.
//!
//! O título, o progresso (`1/4`) e o soltar na mesma linha, a barra fina embaixo, o texto e os objetivos de
//! cada nota fixada; um clique no círculo marca o objetivo, que fica riscado; o X de cada nota a solta do jogo,
//! e o X de cima solta todas. Arrasta-se pelo cabeçalho, como uma janela pela barra de título. Só o cabeçalho e os
//! botões recebem clique. Desenho do canvas "Overlays — redesenho" (03/12/2026).

use iced::border::Radius;
use iced::widget::{button, column, container, rich_text, row, span, text, Column, Space};
use iced::{Background, Border, Element, Length, Padding, Size};

use gde_core::tools::{NoteTask, WidgetCommand, WidgetNote};
use gde_core::Dictionary;

use crate::overlays::measure;
use crate::overlays::widget::{u, Message, WidgetsFrame};
use crate::overlays::widget_alarm::{bar, card, head};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

pub fn view<'a>(theme: Theme, dict: Dictionary, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let mut body = Column::new()
        .spacing(u(12.0))
        .padding(Padding { top: u(10.0), right: u(14.0), bottom: u(14.0), left: u(14.0) });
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
    let done = note.tasks.iter().filter(|task| task.done).count();
    let mut top = row![container(text(title).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TITLE)).width(Length::Fill)]
        .spacing(u(8.0))
        .align_y(iced::Alignment::Center);
    if !note.tasks.is_empty() {
        top = top.push(
            text(format!("{done}/{}", note.tasks.len())).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        );
    }
    let mut lines = Column::new().spacing(u(6.0)).push(top.push(measure::hit(unpin)));
    if !note.tasks.is_empty() {
        let pct = ((done as f64 / note.tasks.len() as f64) * 100.0).round() as u32;
        lines = lines.push(container(bar(pct, tk::OK)).padding(Padding { bottom: u(2.0), ..Padding::ZERO }));
    }
    if !note.text.is_empty() {
        lines = lines.push(text(note.text.as_str()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2));
    }
    for task in &note.tasks {
        lines = lines.push(task_line(theme, &note.id, task));
    }
    lines.into()
}

/// Um objetivo: o círculo (que recebe clique) e o texto, riscado e apagado quando feito.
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
    let words = rich_text([span::<(), _>(task.text.as_str())
        .font(tk::body_font())
        .size(theme.fs(Fs::Sm))
        .color(if done { tk::MUTED } else { tk::TEXT })
        .strikethrough(done)])
    .width(Length::Fill);
    row![measure::hit(circle), words].spacing(u(10.0)).align_y(iced::Alignment::Center).into()
}
