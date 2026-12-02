//! Desempenho: o tempo de cada ato, comparado com a melhor campanha concluída.

use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::campaign::{performance, signed, ActRow, Performance};
use gde_core::guide_engine::Pages;
use gde_core::timer::{format_seconds, TimerReason, TimerStatus};
use gde_core::Dictionary;

use super::{page, say, short_act, Message, Scene};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

const WIDTH: f32 = 1040.0;
/// Altura das barras do gráfico.
const CHART: f32 = 150.0;
/// Um travessão: não há tempo a mostrar.
const NONE: &str = "—";

/// Verde é mais rápido que o recorde; vermelho, mais lento.
fn verdict(diff: f64) -> Color {
    if diff < 0.0 {
        tk::OK
    } else if diff > 0.0 {
        tk::DANGER
    } else {
        tk::TEXT_2
    }
}

pub(super) fn view<'a>(scene: Scene<'_>, pages: &Pages<'_>, confirming: bool) -> Element<'a, Message> {
    let theme = scene.theme;
    let perf = performance(pages, scene.progress.timer());
    let mut body = column![stats(scene, &perf), actions(scene, confirming), table(scene, pages, &perf)]
        .spacing(theme.px(30.0));
    if perf.acts.iter().any(|row| row.secs > 0.0 || row.record > 0.0) {
        body = body.push(chart(theme, scene.dict, &perf));
    } else {
        body = body.push(say(theme, scene.dict.t("camp.perf.empty"), Fs::Md, tk::MUTED));
    }
    page(theme, body, WIDTH)
}

// ───────────────── os números ─────────────────

fn stats<'a>(scene: Scene<'_>, perf: &Performance) -> Element<'a, Message> {
    let Scene { theme, dict, progress, .. } = scene;
    let timer = progress.timer();
    let card = |label: String, value: String, color: Color| {
        widgets::panel(
            column![
                say(theme, label, Fs::Sm, tk::MUTED),
                text(value).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.15).color(color),
            ]
            .spacing(theme.px(4.0))
            .width(Length::Fill),
        )
        .width(Length::FillPortion(1))
    };
    let (label, value) = match perf.best {
        Some(best) => (dict.t("camp.bestRun"), format_seconds(best)),
        None => (dict.t("camp.progress"), format!("{:.0}%", perf.progress * 100.0)),
    };
    let mut cards = row![
        card(dict.t("camp.totalTime"), format_seconds(timer.total_seconds()), tk::TITLE),
        card(dict.t("camp.actTime"), format_seconds(timer.act_seconds()), tk::TITLE),
        card(label, value, tk::COPPER_2),
    ]
    .spacing(theme.px(16.0));
    if let Some(overall) = perf.overall {
        cards = cards.push(card(dict.t("camp.compare"), signed(overall), verdict(overall)));
    }
    cards.into()
}

// ───────────────── o cronômetro ─────────────────

fn state_label(scene: Scene<'_>) -> (String, Color) {
    let Scene { dict, config, progress, env, .. } = scene;
    let timer = progress.timer();
    match progress.timer_status(config, env) {
        TimerStatus::Idle => (dict.t("timer.idle"), tk::MUTED),
        TimerStatus::Running => (dict.t("timer.running"), tk::OK),
        TimerStatus::Finished => (dict.t("timer.finished"), tk::COPPER_2),
        TimerStatus::Paused => {
            let reason = timer.pause_reason(&config.timer, env, progress.data());
            let label = match reason {
                TimerReason::Running => dict.t("timer.paused"),
                reason => format!("{} — {}", dict.t("timer.paused"), dict.t(reason.key())),
            };
            (label, tk::WARN)
        }
    }
}

fn actions<'a>(scene: Scene<'_>, confirming: bool) -> Element<'a, Message> {
    let Scene { theme, dict, config, progress, env, .. } = scene;
    let timer = progress.timer();
    let line = Row::new().spacing(theme.px(12.0)).align_y(Alignment::Center);
    if confirming {
        return line
            .push(say(theme, dict.t("timer.resetConfirm"), Fs::Md, tk::TEXT).width(Length::Fill))
            .push(widgets::btn(theme, dict.t("tools.cancel"), Message::CancelTimerReset, false))
            .push(widgets::btn(theme, dict.t("timer.reset"), Message::TimerReset, true))
            .into();
    }
    let (label, color) = state_label(scene);
    let (icon, act) = match progress.timer_status(config, env) {
        TimerStatus::Idle | TimerStatus::Finished => (Icon::Play, "timer.start"),
        // Parado pelo sistema (fora do jogo, por exemplo) o botão ainda pausa: quem retoma sozinho é o jogo.
        _ if timer.manual_pause => (Icon::Play, "timer.resume"),
        _ => (Icon::Pause, "timer.pause"),
    };
    let reset = timer.run.is_some().then_some(Message::AskTimerReset);
    line.push(say(theme, label, Fs::Lg, color).width(Length::Fill))
        .push(widgets::action_btn(theme, icon, Some(dict.t(act)), Some(Message::Timer)))
        .push(widgets::action_btn(theme, Icon::Reset, Some(dict.t("timer.reset")), reset))
        .push(widgets::action_btn(theme, Icon::Download, Some(dict.t("timer.exportCsv")), Some(Message::Export)))
        .push(widgets::tool(theme, Icon::Folder, tk::TEXT_2, dict.t("timer.openFolder"), Some(Message::OpenFolder)))
        .into()
}

// ───────────────── a tabela ─────────────────

/// As três colunas de tempo, em pixels do desenho.
const TIME: f32 = 104.0;

fn table<'a>(scene: Scene<'_>, pages: &Pages<'_>, perf: &Performance) -> Element<'a, Message> {
    let Scene { theme, dict, .. } = scene;
    let time = |content: String, color: Color| {
        say(theme, content, Fs::Md, color)
            .width(Length::Fixed(theme.px(TIME)))
            .align_x(iced::alignment::Horizontal::Right)
    };
    let name = |content: String, color: Color| {
        say(theme, content, Fs::Md, color).width(Length::Fixed(theme.px(150.0)))
    };
    let head = row![
        name(dict.t("camp.col.act"), tk::MUTED),
        say(theme, dict.t("camp.col.progress"), Fs::Md, tk::MUTED).width(Length::Fill),
        time(dict.t("camp.col.current"), tk::MUTED),
        time(dict.t("camp.col.record"), tk::MUTED),
        time(dict.t("camp.col.diff"), tk::MUTED),
    ]
    .spacing(theme.px(20.0))
    .padding(Padding::from([theme.px(8.0), theme.px(14.0)]));

    perf.acts
        .iter()
        .fold(Column::new().push(head), |rows, act| {
            rows.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(act_row(scene, pages, act, &name, &time))
        })
        .into()
}

fn act_row<'a>(
    scene: Scene<'_>,
    pages: &Pages<'_>,
    act: &ActRow,
    name: &dyn Fn(String, Color) -> text::Text<'a>,
    time: &dyn Fn(String, Color) -> text::Text<'a>,
) -> Element<'a, Message> {
    let Scene { theme, dict, pace, .. } = scene;
    let clock = |secs: f64| if secs > 0.0 { format_seconds(secs) } else { NONE.to_owned() };
    let diff = act.diff().map_or((NONE.to_owned(), tk::MUTED), |diff| (signed(diff), verdict(diff)));
    let steps = dict.tp("acts.steps", &[("done", &act.done.to_string()), ("total", &act.total.to_string())]);
    let current = act.current;
    let face = row![
        name(dict.act_label(act.act as u8, false), if current { tk::TITLE } else { tk::TEXT_2 }),
        column![ornaments::ingot(theme, pace, act.progress(), current), say(theme, steps, Fs::Xs, tk::MUTED)]
            .spacing(theme.px(2.0))
            .width(Length::Fill),
        time(clock(act.secs), tk::TEXT),
        time(clock(act.record), tk::MUTED),
        time(diff.0, diff.1),
    ]
    .spacing(theme.px(20.0))
    .align_y(Alignment::Center);
    let first = pages.visible.iter().find(|step| step.act == act.act).map(|step| step.step.id.clone());
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(10.0), theme.px(14.0)]))
        .on_press_maybe(first.map(Message::Open))
        .style(move |_, status| button::Style {
            background: if current {
                Some(tk::here())
            } else {
                Some(Background::Color(widgets::veil(Touch::of(status), 0.03)))
            },
            text_color: tk::TEXT,
            border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

// ───────────────── o gráfico ─────────────────

/// A cor da campanha de agora e a do recorde: cobre quente e metal apagado.
const NOW: Color = tk::COPPER_2;
const RECORD: Color = tk::COPPER_DIM;

fn chart<'a>(theme: Theme, dict: Dictionary, perf: &Performance) -> Element<'a, Message> {
    let scale = perf.scale();
    let height = theme.px(CHART);
    let bar = |secs: f64, color: Color| {
        // Um tempo que existe nunca some: a barra menor tem dois pontos.
        let tall = if secs > 0.0 { (height * (secs / scale) as f32).max(2.0) } else { 0.0 };
        container(Space::new().width(theme.px(26.0)).height(tall)).style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border {
                radius: iced::border::Radius { top_left: 3.0, top_right: 3.0, bottom_right: 0.0, bottom_left: 0.0 },
                ..Default::default()
            },
            ..Default::default()
        })
    };
    let acts: Vec<&ActRow> = perf.acts.iter().filter(|row| row.secs > 0.0 || row.record > 0.0).collect();
    let bars = acts.iter().fold(Row::new().width(Length::Fill), |bars, act| {
        let pair = container(
            row![bar(act.secs, NOW), bar(act.record, RECORD)]
                .spacing(theme.px(4.0))
                .align_y(Alignment::End),
        )
        .height(Length::Fixed(height))
        .align_y(iced::alignment::Vertical::Bottom);
        bars.push(container(pair).width(Length::FillPortion(1)).align_x(iced::alignment::Horizontal::Center))
    });
    let labels = acts.iter().fold(Row::new().width(Length::Fill), |labels, act| {
        labels.push(
            say(theme, short_act(dict, act.act), Fs::Sm, tk::MUTED)
                .width(Length::FillPortion(1))
                .align_x(iced::alignment::Horizontal::Center),
        )
    });
    let key = |color: Color, label: String| {
        let swatch = container(Space::new().width(theme.px(12.0)).height(theme.px(12.0))).style(move |_| {
            container::Style { background: Some(Background::Color(color)), ..Default::default() }
        });
        row![swatch, say(theme, label, Fs::Sm, tk::TEXT_2)].spacing(theme.px(8.0)).align_y(Alignment::Center)
    };
    column![
        row![
            container(widgets::eyebrow(theme, &dict.t("camp.chart"))).width(Length::Fill),
            key(NOW, dict.t("camp.col.current")),
            key(RECORD, dict.t("camp.col.record")),
        ]
        .spacing(theme.px(20.0))
        .align_y(Alignment::Center),
        Space::new().height(theme.px(14.0)),
        bars,
        widgets::hairline(tk::LINE_2),
        Space::new().height(theme.px(6.0)),
        labels,
    ]
    .into()
}
