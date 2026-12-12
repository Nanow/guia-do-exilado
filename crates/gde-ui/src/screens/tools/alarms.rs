//! Ferramentas → Alarmes — porte de `alarms.component`, redesenhado em 11/12/2026 (canvas "Alarmes, notas e trocas").
//!
//! No alto, o nome da subtela e o estado do som e do alarme por cima do jogo (que se ajustam nas Configurações ›
//! Ferramentas). O alarme que tocou vira uma faixa com Repetir e Dispensar, os mesmos botões do widget no jogo. À
//! esquerda, o novo alarme e os salvos, que começam com um clique; à direita, os que estão correndo (com o anel do tempo
//! que falta e a hora em que tocam) e o cronômetro. As contas são do `gde_core::tools`; quem guarda e toca é o [`Desk`].

use iced::border::Radius;
use iced::widget::{button, column, container, mouse_area, row, text, text_input, Column, Row};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::tools::{self as rules, Alarm, AlarmPreset, AlarmState, Tools, MAX_MINUTES, PRESET_ICONS};
use gde_core::{Dictionary, UiLang};

use super::{badge, bare_skin, card_label, dot, grid, icon_link, lit_tile, page_head, sheet, status_pill, tool_icon, Ctx};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon, Touch};

/// Os atalhos de minutos, como no app em Electron.
const QUICK: [u32; 5] = [1, 5, 10, 15, 30];

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Quick(u32),
    StepMin(i32),
    StepSec(i32),
    SetMin(String),
    SetSec(String),
    Label(String),
    Start,
    /// Guarda o tempo e o nome de agora em "Meus alarmes".
    SaveCurrent,
    Pause(String),
    Resume(String),
    Restart(String),
    Remove(String),
    Silence,
    /// O "Repetir" da faixa: os que tocaram começam de novo, com a duração inteira.
    RepeatRinging,
    /// "Mostrar no jogo": o widget fechado no X volta.
    ShowWidget,
    SwToggle,
    SwReset,
    NewPreset,
    EditPreset(String),
    PresetLabel(String),
    PresetMin(String),
    PresetIcon(&'static str),
    SavePreset,
    CancelPreset,
    RemovePreset(String),
    StartPreset(String),
    /// O mouse entrou num alarme salvo: aparecem o editar e o apagar.
    Hover(String),
    /// O mouse saiu dele.
    Leave(String),
    Sound(bool),
    Volume(f64),
    Test,
    Overlay(bool),
    /// O "Ajustes" do alto: abre as Configurações › Ferramentas.
    Settings,
}

/// O alarme salvo em edição. `id` vazio = um novo.
#[derive(Debug, Clone, PartialEq)]
struct Draft {
    id: Option<String>,
    label: String,
    minutes: u32,
    icon: String,
}

#[derive(Debug)]
pub struct State {
    minutes: u32,
    seconds: u32,
    label: String,
    draft: Option<Draft>,
    /// O alarme salvo com o mouse em cima.
    hover: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self { minutes: 5, seconds: 0, label: String::new(), draft: None, hover: None }
    }
}

/// O número de um campo: o que não é número vale 0, como o `+v || 0` de lá.
fn number(value: &str) -> u32 {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).map_or(0, |v| v.floor() as u32)
}

/// O nome de um alarme na tela: o que o jogador deu, ou "Alarme sem nome".
fn name_of(dict: Dictionary, alarm: &Alarm) -> String {
    if alarm.label.is_empty() { dict.t("tools.unnamed") } else { alarm.label.clone() }
}

/// O que a faixa diz de um alarme que tocou: o nome e a duração (`Pizza · 25 min`).
fn rang_line(dict: Dictionary, alarm: &Alarm) -> String {
    format!("{} · {}", name_of(dict, alarm), rules::short(alarm.total / 1000.0))
}

/// A hora em que um alarme correndo vai tocar, no relógio do lugar.
fn rings_at(alarm: &Alarm, now: f64, lang: UiLang) -> String {
    let ends = alarm.ends_at.unwrap_or(now + Tools::left_of(alarm, now));
    gde_platform::local_time::local(ends as i64).time(lang)
}

impl State {
    /// A duração escolhida, em segundos.
    pub fn total(&self) -> u32 {
        self.minutes * 60 + self.seconds
    }

    fn step_seconds(&mut self, delta: i32) {
        let (mut minutes, mut seconds) = (self.minutes as i32, self.seconds as i32 + delta);
        if seconds >= 60 {
            seconds -= 60;
            minutes += 1;
        } else if seconds < 0 {
            if minutes > 0 {
                seconds += 60;
                minutes -= 1;
            } else {
                seconds = 0;
            }
        }
        self.minutes = (minutes.max(0) as u32).min(MAX_MINUTES);
        self.seconds = seconds.max(0) as u32;
    }

    pub fn update(&mut self, message: Message, ctx: Ctx<'_>) {
        let Ctx { desk, now, config, .. } = ctx;
        let lang = config.ui.lang;
        match message {
            Message::Quick(minutes) => {
                self.minutes = minutes;
                self.seconds = 0;
            }
            Message::StepMin(delta) => {
                self.minutes = (self.minutes as i32 + delta).clamp(0, MAX_MINUTES as i32) as u32;
            }
            Message::StepSec(delta) => self.step_seconds(delta),
            Message::SetMin(value) => self.minutes = number(&value).min(MAX_MINUTES),
            Message::SetSec(value) => self.seconds = number(&value).min(59),
            Message::Label(value) => self.label = value.chars().take(40).collect(),
            Message::Start => {
                let id = desk.id(now);
                let total = f64::from(self.total()) * 1000.0;
                if desk.change(|tools| tools.add_alarm(total, &self.label, now, id)) {
                    self.label.clear();
                }
            }
            Message::SaveCurrent => {
                if self.total() >= 1 {
                    let id = desk.id(now);
                    let secs = f64::from(self.total());
                    desk.change(|tools| tools.save_preset(None, &self.label, secs, "timer", id));
                }
            }
            Message::Pause(id) => desk.change(|tools| tools.pause_alarm(&id, now)),
            Message::Resume(id) => desk.change(|tools| tools.resume_alarm(&id, now)),
            Message::Restart(id) => desk.change(|tools| tools.restart_alarm(&id, now)),
            Message::Remove(id) => desk.change(|tools| tools.remove_alarm(&id)),
            Message::Silence => desk.change(Tools::dismiss_ringing),
            Message::RepeatRinging => desk.change(|tools| {
                let rang: Vec<String> =
                    tools.alarms.iter().filter(|alarm| alarm.state == AlarmState::Ringing).map(|alarm| alarm.id.clone()).collect();
                for id in rang {
                    tools.restart_alarm(&id, now);
                }
            }),
            Message::ShowWidget => desk.change(|tools| {
                tools.overlay = true;
                tools.overlay_closed = false;
            }),
            Message::SwToggle => desk.change(|tools| tools.sw_toggle(now)),
            Message::SwReset => desk.change(Tools::sw_reset),
            Message::NewPreset => {
                self.draft = Some(Draft { id: None, label: String::new(), minutes: 5, icon: "timer".into() });
            }
            Message::EditPreset(id) => {
                if let Some(preset) = desk.tools.presets.iter().find(|preset| preset.id == id) {
                    self.draft = Some(Draft {
                        id: Some(id),
                        label: Tools::preset_label(preset, lang),
                        minutes: ((preset.secs / 60.0).round() as u32).max(1),
                        icon: preset.icon.clone(),
                    });
                }
            }
            Message::PresetLabel(value) => {
                if let Some(draft) = &mut self.draft {
                    draft.label = value.chars().take(40).collect();
                }
            }
            Message::PresetMin(value) => {
                if let Some(draft) = &mut self.draft {
                    draft.minutes = number(&value).clamp(1, MAX_MINUTES);
                }
            }
            Message::PresetIcon(icon) => {
                if let Some(draft) = &mut self.draft {
                    draft.icon = icon.to_owned();
                }
            }
            Message::SavePreset => {
                if let Some(draft) = self.draft.take() {
                    let id = desk.id(now);
                    let secs = f64::from(draft.minutes.max(1)) * 60.0;
                    desk.change(|tools| tools.save_preset(draft.id.as_deref(), &draft.label, secs, &draft.icon, id));
                }
            }
            Message::CancelPreset => self.draft = None,
            Message::RemovePreset(id) => {
                desk.change(|tools| tools.remove_preset(&id));
                if self.hover.as_deref() == Some(id.as_str()) {
                    self.hover = None;
                }
            }
            Message::StartPreset(id) => {
                let new = desk.id(now);
                desk.change(|tools| tools.start_preset(&id, lang, now, new));
            }
            Message::Hover(id) => self.hover = Some(id),
            // Só apaga se ainda for ele: de um alarme salvo para o vizinho, o "entrou" do outro pode chegar antes.
            Message::Leave(id) => {
                if self.hover.as_deref() == Some(id.as_str()) {
                    self.hover = None;
                }
            }
            Message::Sound(on) => desk.change(|tools| tools.sound = on),
            Message::Volume(volume) => desk.change(|tools| tools.volume = volume.clamp(0.1, 1.0)),
            Message::Test => desk.chime(),
            Message::Overlay(on) => desk.change(|tools| {
                tools.overlay = on;
                tools.overlay_closed = false;
            }),
            // O "Ajustes" leva às Configurações: quem abre é a aba ([`super::State::update`]).
            Message::Settings => {}
        }
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, desk: &'a Desk, now: f64) -> Element<'a, Message> {
        let tools = &desk.tools;
        let head = page_head(theme, dict.t("tools.tab.alarm"), dict.t("tools.alarmHint"), Some(status_line(theme, dict, tools)));
        let mut page = Column::new().spacing(theme.px(20.0)).push(head);
        if tools.ringing() {
            page = page.push(rang(theme, dict, tools));
        }
        let start = self.new_alarm(theme, dict, lang, tools);
        let side = column![running(theme, dict, lang, tools, now), stopwatch(theme, dict, tools, now)].spacing(theme.px(20.0));
        let body: Element<'a, Message> = if theme.room() < 0.9 {
            column![start, side].spacing(theme.px(20.0)).into()
        } else {
            row![container(start).width(Length::FillPortion(13)), container(side).width(Length::FillPortion(10))]
                .spacing(theme.px(20.0))
                .into()
        };
        page.push(body).into()
    }

    fn new_alarm<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, tools: &'a Tools) -> Element<'a, Message> {
        let total = self.total();
        // O tempo grande, que se digita ou se ajusta com a roda do mouse (os minutos).
        let face = mouse_area(
            row![
                digits(theme, format!("{:02}", self.minutes), dict.t("tools.minShort"), Message::SetMin),
                container(text(":").font(tk::title_font()).size(theme.fs(Fs::X3l)).color(tk::COPPER_DIM))
                    .padding(Padding { top: theme.px(6.0), ..Padding::ZERO }),
                digits(theme, format!("{:02}", self.seconds), dict.t("tools.secShort"), Message::SetSec),
            ]
            .spacing(theme.px(4.0)),
        )
        .on_scroll(|delta| {
            let up = match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } | iced::mouse::ScrollDelta::Pixels { y, .. } => y > 0.0,
            };
            Message::StepMin(if up { 1 } else { -1 })
        });
        let quick = QUICK.iter().fold(Row::new().spacing(theme.px(6.0)), |line, minutes| {
            line.push(widgets::pick(theme, rules::short(f64::from(minutes * 60)), total == minutes * 60, false, Message::Quick(*minutes)))
        });
        let side = column![
            quick.wrap().vertical_spacing(theme.px(6.0)),
            text(dict.t("tools.wheelHint")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .spacing(theme.px(10.0))
        .width(Length::Fill);
        let time = row![face, side].spacing(theme.px(28.0)).align_y(iced::Alignment::Center);

        let start_label = if total >= 1 {
            format!("{} · {}", dict.t("tools.startShort"), rules::short(f64::from(total)))
        } else {
            dict.t("tools.startShort")
        };
        let name = row![
            widgets::field(theme, &dict.t("tools.labelPh"), &self.label, Message::Label).on_submit(Message::Start),
            widgets::forge_action_btn(theme, Icon::Play, start_label, (total >= 1).then_some(Message::Start)),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let keep = icon_link(theme, Icon::Bookmark, dict.t("tools.saveCurrent"), (total >= 1).then_some(Message::SaveCurrent));

        let saved_head = row![
            container(card_label(theme, &dict.t("tools.myAlarms"))).width(Length::Fill),
            text(dict.t("tools.oneClick")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .align_y(iced::Alignment::Center);
        let mut body = Column::new()
            .spacing(theme.px(18.0))
            .push(card_label(theme, &dict.t("tools.newAlarm")))
            .push(time)
            .push(name)
            .push(keep)
            .push(widgets::hairline(tk::LINE))
            .push(saved_head);
        if let Some(draft) = &self.draft {
            body = body.push(draft_box(theme, dict, draft));
        }
        if tools.presets.is_empty() {
            body = body.push(text(dict.t("tools.noPresets")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        let mut tiles: Vec<Element<'a, Message>> =
            tools.presets.iter().map(|preset| self.preset_tile(theme, dict, lang, preset)).collect();
        tiles.push(new_tile(theme, dict));
        let columns = if theme.room() < 0.75 { 1 } else { 2 };
        sheet(theme, body.push(grid(theme, columns, tiles)))
    }

    /// Um alarme salvo: o cartão inteiro começa; com o mouse em cima aparecem o editar e o apagar.
    fn preset_tile<'a>(&self, theme: Theme, dict: Dictionary, lang: UiLang, preset: &'a AlarmPreset) -> Element<'a, Message> {
        let lit = self.hover.as_deref() == Some(preset.id.as_str());
        let label = Tools::preset_label(preset, lang);
        let words = column![
            text(widgets::ellipsis(&label, 24)).font(tk::body_font()).size(theme.fs(Fs::Md)),
            text(rules::short(preset.secs)).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .width(Length::Fill);
        let start = widgets::hint(
            theme,
            button(
                row![badge(theme, tool_icon(&preset.icon), 40.0, 20.0), words, widgets::glyph(theme, Icon::Play, theme.px(15.0), tk::COPPER_2)]
                    .spacing(theme.px(12.0))
                    .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(10.0), theme.px(12.0)]))
            .on_press(Message::StartPreset(preset.id.clone()))
            .style(|_, status| bare_skin(status)),
            dict.t("tools.start"),
            iced::widget::tooltip::Position::Top,
        );
        let mut line = Row::new().align_y(iced::Alignment::Center).push(container(start).width(Length::Fill));
        if lit {
            line = line.push(
                row![
                    widgets::tool(theme, Icon::Edit, tk::MUTED, dict.t("tools.edit"), Some(Message::EditPreset(preset.id.clone()))),
                    widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::RemovePreset(preset.id.clone()))),
                ]
                .padding(Padding { right: theme.px(6.0), ..Padding::ZERO }),
            );
        }
        mouse_area(container(line).style(move |_| lit_tile(lit)))
            .on_enter(Message::Hover(preset.id.clone()))
            .on_exit(Message::Leave(preset.id.clone()))
            .into()
    }
}

/// Os dois números do tempo, grandes, com a unidade embaixo.
fn digits<'a>(theme: Theme, value: String, unit: String, on_input: fn(String) -> Message) -> Element<'a, Message> {
    let input = text_input("00", &value)
        .on_input(on_input)
        .font(tk::title_font())
        .size(theme.fs(Fs::Display))
        .padding(0)
        .width(Length::Fixed(theme.px(96.0)))
        .align_x(iced::alignment::Horizontal::Center)
        .style(|_, status| {
            let focused = matches!(status, text_input::Status::Focused { .. });
            text_input::Style {
                background: Background::Color(if focused { tk::with_alpha(tk::FORGE_BOTTOM, 0.35) } else { Color::TRANSPARENT }),
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                icon: tk::MUTED,
                placeholder: tk::MUTED,
                value: tk::TITLE,
                selection: tk::with_alpha(tk::COPPER, 0.45),
            }
        });
    column![
        input,
        container(widgets::hairline(tk::LINE_2)).width(Length::Fixed(theme.px(96.0))),
        text(unit).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
    ]
    .spacing(theme.px(2.0))
    .align_x(iced::Alignment::Center)
    .into()
}

/// O som e o alarme por cima do jogo, só para ler, e o caminho até as Configurações, onde eles se ajustam.
fn status_line<'a>(theme: Theme, dict: Dictionary, tools: &Tools) -> Element<'a, Message> {
    let sound = if tools.sound {
        dict.tp("tools.soundOn", &[("pct", &format!("{}", (tools.volume * 100.0).round() as i64))])
    } else {
        dict.t("tools.soundOff")
    };
    let overlay = dict.t(if tools.overlay { "tools.overlayOn" } else { "tools.overlayOff" });
    row![
        status_pill(theme, tools.sound, sound),
        status_pill(theme, tools.overlay, overlay),
        widgets::settings_link(theme, dict.t("set.gear"), Message::Settings),
    ]
    .spacing(theme.px(8.0))
    .align_y(iced::Alignment::Center)
    .into()
}

/// A faixa do alarme que tocou: o nome e a duração, Repetir e Dispensar.
fn rang<'a>(theme: Theme, dict: Dictionary, tools: &Tools) -> Element<'a, Message> {
    let names: Vec<String> =
        tools.alarms.iter().filter(|alarm| alarm.state == AlarmState::Ringing).map(|alarm| rang_line(dict, alarm)).collect();
    let words = column![
        text(tk::spaced(&dict.t("widget.finished").to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::WARN),
        text(names.join("  ·  ")).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TEXT),
    ]
    .spacing(theme.px(2.0))
    .width(Length::Fill);
    let face = row![
        widgets::glyph(theme, Icon::Timer, theme.px(28.0), tk::WARN),
        words,
        widgets::small_action_btn(theme, Icon::Reset, dict.t("widget.repeat"), Message::RepeatRinging),
        widgets::small_btn(theme, dict.t("widget.dismiss"), Message::Silence, true),
    ]
    .spacing(theme.px(18.0))
    .align_y(iced::Alignment::Center);
    container(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(16.0), theme.px(20.0)]))
        .style(|_| container::Style {
            background: Some(tk::horizontal(&[(0.0, tk::with_alpha(tk::WARN, 0.16)), (1.0, tk::with_alpha(tk::WARN, 0.03))])),
            border: Border { color: tk::WARN, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// O "+ Novo alarme salvo", no fim da grade.
fn new_tile<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let mark = container(widgets::glyph(theme, Icon::Plus, theme.px(18.0), tk::MUTED))
        .width(Length::Fixed(theme.px(40.0)))
        .height(Length::Fixed(theme.px(40.0)))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);
    button(
        row![mark, text(dict.t("tools.newPreset")).font(tk::body_font()).size(theme.fs(Fs::Md))]
            .spacing(theme.px(12.0))
            .align_y(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(10.0), theme.px(12.0)]))
    .on_press(Message::NewPreset)
    .style(|_, status| {
        let lit = Touch::of(status).lit();
        button::Style {
            background: Some(Background::Color(widgets::veil(Touch::of(status), 0.03))),
            text_color: if lit { tk::EMBER } else { tk::MUTED },
            border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        }
    })
    .into()
}

/// O alarme salvo sendo criado ou editado: o nome, os minutos, o desenho e salvar ou cancelar.
fn draft_box<'a>(theme: Theme, dict: Dictionary, draft: &'a Draft) -> Element<'a, Message> {
    let icons = PRESET_ICONS.iter().fold(Row::new().spacing(theme.px(4.0)), |line, icon| {
        let tint = if draft.icon == *icon { tk::EMBER } else { tk::TEXT_2 };
        line.push(widgets::ghost_btn(
            theme,
            tool_icon(icon),
            theme.px(17.0),
            iced::Size::new(theme.px(34.0), theme.px(34.0)),
            tint,
            Some(Message::PresetIcon(icon)),
        ))
    });
    container(
        column![
            widgets::field(theme, &dict.t("tools.presetName"), &draft.label, Message::PresetLabel).on_submit(Message::SavePreset),
            row![
                container(widgets::field(theme, "5", &draft.minutes.to_string(), Message::PresetMin)).width(Length::Fixed(theme.px(80.0))),
                text(dict.t("tools.minShort")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                icons.wrap(),
            ]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center),
            row![
                widgets::small_btn(theme, dict.t("tools.save"), Message::SavePreset, true),
                widgets::small_btn(theme, dict.t("tools.cancel"), Message::CancelPreset, false),
            ]
            .spacing(theme.px(8.0)),
        ]
        .spacing(theme.px(10.0)),
    )
    .padding(theme.px(14.0))
    .style(super::tile_style)
    .into()
}

/// Os alarmes correndo ou pausados (os que tocaram estão na faixa do alto), cada um com o anel do tempo que falta.
fn running<'a>(theme: Theme, dict: Dictionary, lang: UiLang, tools: &'a Tools, now: f64) -> Element<'a, Message> {
    let list: Vec<&Alarm> = tools.alarms.iter().filter(|alarm| alarm.state != AlarmState::Ringing).collect();
    let mut right = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
    if tools.overlay_closed && !tools.alarms.is_empty() {
        right = right.push(widgets::small_btn(theme, dict.t("widget.show"), Message::ShowWidget, false));
    }
    right = right.push(widgets::chip(theme, list.len().to_string()));
    let mut body = Column::new()
        .spacing(theme.px(12.0))
        .push(row![container(card_label(theme, &dict.t("tools.inProgress"))).width(Length::Fill), right].align_y(iced::Alignment::Center));
    for (i, alarm) in list.iter().enumerate() {
        if i > 0 {
            body = body.push(widgets::hairline(tk::LINE));
        }
        body = body.push(alarm_row(theme, dict, lang, alarm, now));
    }
    if list.is_empty() {
        body = body.push(text(dict.t("tools.noAlarms")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
    }
    sheet(theme, body)
}

fn alarm_row<'a>(theme: Theme, dict: Dictionary, lang: UiLang, alarm: &Alarm, now: f64) -> Element<'a, Message> {
    let paused = alarm.state == AlarmState::Paused;
    let left = Tools::left_of(alarm, now);
    let share = if alarm.total > 0.0 { (left / alarm.total) as f32 } else { 0.0 };
    let ring = ornaments::ring(theme, 56.0, share, if paused { tk::with_alpha(tk::MUTED, 0.55) } else { tk::COPPER });
    let below = if paused {
        dict.tp("tools.pausedOf", &[("total", &rules::short(alarm.total / 1000.0))])
    } else {
        dict.tp("tools.ringsAt", &[("time", &rings_at(alarm, now, lang))])
    };
    let words = column![
        text(widgets::ellipsis(&name_of(dict, alarm), 28)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
        text(rules::clock(left, false)).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(if paused { tk::MUTED } else { tk::TITLE }),
        text(below).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
    ]
    .width(Length::Fill);
    let id = alarm.id.clone();
    let toggle = if paused {
        widgets::tool(theme, Icon::Play, tk::COPPER_2, dict.t("tools.resume"), Some(Message::Resume(id.clone())))
    } else {
        widgets::tool(theme, Icon::Pause, tk::TEXT_2, dict.t("tools.pause"), Some(Message::Pause(id.clone())))
    };
    row![
        ring,
        words,
        toggle,
        widgets::tool(theme, Icon::Reset, tk::TEXT_2, dict.t("tools.restart"), Some(Message::Restart(id.clone()))),
        widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("tools.remove"), Some(Message::Remove(id))),
    ]
    .spacing(theme.px(12.0))
    .align_y(iced::Alignment::Center)
    .into()
}

/// O cronômetro, num cartão só dele.
fn stopwatch<'a>(theme: Theme, dict: Dictionary, tools: &Tools, now: f64) -> Element<'a, Message> {
    let running = tools.sw.since.is_some();
    let mut head = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center).push(card_label(theme, &dict.t("tools.stopwatch")));
    if running {
        head = head.push(
            row![dot(theme, tk::OK), text(dict.t("tools.swRunning")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::OK)]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
        );
    }
    let line = row![
        container(
            text(rules::clock(tools.sw_elapsed(now), true))
                .font(tk::title_font())
                .size(theme.fs(Fs::X3l))
                .color(if running { tk::TITLE } else { tk::TEXT_2 }),
        )
        .width(Length::Fill),
        widgets::small_btn(theme, dict.t(if running { "tools.pause" } else { "tools.startShort" }), Message::SwToggle, true),
        widgets::small_btn(theme, dict.t("tools.reset"), Message::SwReset, false),
    ]
    .spacing(theme.px(10.0))
    .align_y(iced::Alignment::Center);
    sheet(theme, column![head, line].spacing(theme.px(12.0)))
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::screens::tools::testes::{bancada, ctx};

    const T0: f64 = 1_764_547_200_000.0;

    #[test]
    fn o_seletor_de_tempo_anda_como_o_do_app_atual() {
        let mut state = State::default();
        assert_eq!(state.total(), 300);
        state.step_seconds(-5);
        assert_eq!((state.minutes, state.seconds), (4, 55), "voltar de 5:00 empresta um minuto");
        state.step_seconds(5);
        assert_eq!((state.minutes, state.seconds), (5, 0));
        state.minutes = 0;
        state.step_seconds(-5);
        assert_eq!((state.minutes, state.seconds), (0, 0), "não passa de zero");
        assert_eq!(number("12.7"), 12);
        assert_eq!(number("abc"), 0);
        assert_eq!(number("-3"), 0);
    }

    #[test]
    fn iniciar_salvar_e_usar_um_alarme_salvo_pela_tela() {
        let (mut config, mut desk, _mesa) = bancada("alarmes");
        let mut state = State::default();
        state.update(Message::Quick(1), ctx(&mut config, &mut desk, T0));
        state.update(Message::Label("Pizza".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Start, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.alarms.len(), 1);
        assert_eq!((desk.tools.alarms[0].label.as_str(), desk.tools.alarms[0].total), ("Pizza", 60_000.0));
        assert!(state.label.is_empty(), "o nome limpa depois de iniciar");
        let id = desk.tools.alarms[0].id.clone();
        state.update(Message::Pause(id.clone()), ctx(&mut config, &mut desk, T0 + 1_000.0));
        assert_eq!(desk.tools.alarms[0].state, AlarmState::Paused);

        state.update(Message::NewPreset, ctx(&mut config, &mut desk, T0));
        state.update(Message::PresetLabel("Chá".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::PresetMin("3".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::PresetIcon("gem"), ctx(&mut config, &mut desk, T0));
        state.update(Message::SavePreset, ctx(&mut config, &mut desk, T0));
        let salvo = desk.tools.presets.last().unwrap().clone();
        assert_eq!((salvo.label.as_str(), salvo.secs, salvo.icon.as_str()), ("Chá", 180.0, "gem"));
        state.update(Message::StartPreset(salvo.id.clone()), ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.alarms.len(), 2);
        // Editar um pronto traz o nome no idioma da interface.
        state.update(Message::EditPreset("p1".into()), ctx(&mut config, &mut desk, T0));
        assert_eq!(state.draft.as_ref().unwrap().label, "Pausa rápida");
        state.update(Message::CancelPreset, ctx(&mut config, &mut desk, T0));
        assert!(state.draft.is_none());

        state.update(Message::Overlay(false), ctx(&mut config, &mut desk, T0));
        state.update(Message::Volume(4.0), ctx(&mut config, &mut desk, T0));
        assert!(!desk.tools.overlay);
        assert_eq!(desk.tools.volume, 1.0);
        let gravado = Desk::open(&_mesa.0);
        assert_eq!(gravado.tools, desk.tools, "cada mudança vai para o arquivo");
    }

    /// A faixa do alarme que tocou: Repetir começa de novo os que tocaram (e só eles); Dispensar tira da lista.
    #[test]
    fn repetir_e_dispensar_o_que_tocou() {
        let (mut config, mut desk, _mesa) = bancada("tocou");
        let mut state = State::default();
        state.update(Message::Quick(1), ctx(&mut config, &mut desk, T0));
        state.update(Message::Start, ctx(&mut config, &mut desk, T0));
        state.update(Message::Quick(30), ctx(&mut config, &mut desk, T0));
        state.update(Message::Start, ctx(&mut config, &mut desk, T0));
        desk.change(|tools| tools.tick(T0 + 61_000.0));
        assert!(desk.tools.ringing());
        let dict = Dictionary::new(UiLang::PtBr);
        assert_eq!(rang_line(dict, &desk.tools.alarms[0]), "Alarme sem nome · 1 min");

        state.update(Message::RepeatRinging, ctx(&mut config, &mut desk, T0 + 62_000.0));
        assert!(!desk.tools.ringing());
        assert_eq!(desk.tools.alarms[0].ends_at, Some(T0 + 62_000.0 + 60_000.0), "de novo, com a duração inteira");
        assert_eq!(desk.tools.alarms[1].ends_at, Some(T0 + 1_800_000.0), "o que não tocou segue como estava");

        desk.change(|tools| tools.tick(T0 + 200_000.0));
        state.update(Message::Silence, ctx(&mut config, &mut desk, T0 + 200_000.0));
        assert_eq!(desk.tools.alarms.len(), 1);
    }

    /// O mouse que passa de um alarme salvo para o vizinho não apaga o editar do vizinho.
    #[test]
    fn o_mouse_no_alarme_salvo_mostra_editar_e_apagar() {
        let (mut config, mut desk, _mesa) = bancada("mouse");
        let mut state = State::default();
        state.update(Message::Hover("p2".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Leave("p1".into()), ctx(&mut config, &mut desk, T0));
        assert_eq!(state.hover.as_deref(), Some("p2"), "o sair do outro chegou depois");
        state.update(Message::Leave("p2".into()), ctx(&mut config, &mut desk, T0));
        assert!(state.hover.is_none());
    }
}
