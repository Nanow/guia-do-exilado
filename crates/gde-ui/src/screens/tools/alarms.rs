//! Ferramentas → Alarmes — porte de `alarms.component`.
//!
//! O seletor de tempo, os alarmes que estão correndo, o cronômetro e os alarmes salvos, com o som e o widget
//! por cima do jogo no rodapé. As contas são do `gde_core::tools`; quem guarda e toca é o [`Desk`].

use iced::widget::{column, container, mouse_area, row, text, Column, Row, Space};
use iced::{Element, Length, Padding};

use gde_core::tools::{self as rules, AlarmState, Tools, MAX_MINUTES, PRESET_ICONS};
use gde_core::{Dictionary, UiLang};

use super::{bar, card, card_head, tool_icon, Ctx};
use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon};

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
    Sound(bool),
    Volume(f64),
    Test,
    Overlay(bool),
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
}

impl Default for State {
    fn default() -> Self {
        Self { minutes: 5, seconds: 0, label: String::new(), draft: None }
    }
}

/// O número de um campo: o que não é número vale 0, como o `+v || 0` de lá.
fn number(value: &str) -> u32 {
    value.trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).map_or(0, |v| v.floor() as u32)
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
            Message::RemovePreset(id) => desk.change(|tools| tools.remove_preset(&id)),
            Message::StartPreset(id) => {
                let new = desk.id(now);
                desk.change(|tools| tools.start_preset(&id, lang, now, new));
            }
            Message::Sound(on) => desk.change(|tools| tools.sound = on),
            Message::Volume(volume) => desk.change(|tools| tools.volume = volume.clamp(0.1, 1.0)),
            Message::Test => desk.chime(),
            Message::Overlay(on) => desk.change(|tools| {
                tools.overlay = on;
                tools.overlay_closed = false;
            }),
        }
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, lang: UiLang, desk: &'a Desk, now: f64) -> Element<'a, Message> {
        let tools = &desk.tools;
        let new = self.new_alarm(theme, dict);
        let active = active(theme, dict, tools, now);
        let presets = self.presets(theme, dict, lang, tools);
        let top: Element<'a, Message> = if theme.room() < 0.9 {
            column![new, active].spacing(theme.px(14.0)).into()
        } else {
            row![container(new).width(Length::FillPortion(1)), container(active).width(Length::FillPortion(1))]
                .spacing(theme.px(14.0))
                .into()
        };
        column![top, presets, footer(theme, dict, pace, tools)].spacing(theme.px(14.0)).into()
    }

    fn new_alarm<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let total = self.total();
        // O relógio: a duração escolhida, e a barra mostra quanto ela é de uma hora (o arco do app em Electron).
        let face = mouse_area(
            column![
                text(format!("{:02}:{:02}", self.minutes, self.seconds))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::X3l))
                    .color(tk::TITLE),
                text(dict.t("tools.countdown")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                container(bar(theme, (f64::from(total) / 36.0).min(100.0) as u32, tk::COPPER)).width(Length::Fixed(theme.px(200.0))),
            ]
            .spacing(theme.px(6.0))
            .align_x(iced::Alignment::Center)
            .width(Length::Fill),
        )
        .on_scroll(|delta| {
            let up = match delta {
                iced::mouse::ScrollDelta::Lines { y, .. } | iced::mouse::ScrollDelta::Pixels { y, .. } => y > 0.0,
            };
            Message::StepMin(if up { 1 } else { -1 })
        });

        let quick = QUICK.iter().fold(Row::new().spacing(theme.px(6.0)), |line, minutes| {
            line.push(widgets::pick(theme, format!("{minutes}m"), total == minutes * 60, false, Message::Quick(*minutes)))
        });
        let stepper = |value: String, unit: String, down: Message, up: Message, set: fn(String) -> Message| -> Element<'a, Message> {
            row![
                widgets::icon_btn(theme, Icon::ChevronLeft, down),
                container(widgets::field(theme, "0", &value, set)).width(Length::Fixed(theme.px(70.0))),
                widgets::icon_btn(theme, Icon::ChevronRight, up),
                text(unit).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            ]
            .spacing(theme.px(6.0))
            .align_y(iced::Alignment::Center)
            .into()
        };
        let steppers = row![
            stepper(self.minutes.to_string(), dict.t("tools.minShort"), Message::StepMin(-1), Message::StepMin(1), Message::SetMin),
            stepper(self.seconds.to_string(), dict.t("tools.secShort"), Message::StepSec(-5), Message::StepSec(5), Message::SetSec),
        ]
        .spacing(theme.px(16.0))
        .wrap();
        let start = (total >= 1).then_some(Message::Start);
        let actions = row![
            widgets::wide_btn(theme, Icon::Play, dict.t("tools.start"), start, true),
            widgets::small_btn_maybe(theme, dict.t("tools.save"), (total >= 1).then_some(Message::SaveCurrent), false),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let label = widgets::field(theme, &dict.t("tools.labelPh"), &self.label, Message::Label).on_submit(Message::Start);
        card(
            theme,
            column![
                card_head(theme, Icon::Timer, dict.t("tools.newAlarm"), None),
                face,
                quick,
                steppers,
                label,
                actions,
            ]
            .spacing(theme.px(12.0)),
        )
    }

    fn presets<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, tools: &'a Tools) -> Element<'a, Message> {
        let mut body = Column::new().spacing(theme.px(10.0)).push(card_head(
            theme,
            Icon::Bookmark,
            dict.t("tools.myAlarms"),
            Some(widgets::link(theme, format!("+ {}", dict.t("tools.newShort")), Message::NewPreset)),
        ));
        if let Some(draft) = &self.draft {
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
            body = body.push(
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
                .spacing(theme.px(8.0)),
            );
        }
        if tools.presets.is_empty() {
            body = body.push(text(dict.t("tools.noPresets")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        let grid = tools.presets.iter().fold(Row::new().spacing(theme.px(10.0)), |grid, preset| {
            let tile = container(
                row![
                    widgets::glyph(theme, tool_icon(&preset.icon), theme.px(22.0), tk::COPPER_2),
                    column![
                        text(Tools::preset_label(preset, lang)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT),
                        text(rules::short(preset.secs)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                    ]
                    .width(Length::Fill),
                    widgets::tool(theme, Icon::Edit, tk::MUTED, dict.t("tools.edit"), Some(Message::EditPreset(preset.id.clone()))),
                    widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::RemovePreset(preset.id.clone()))),
                    widgets::tool(theme, Icon::Play, tk::COPPER_2, dict.t("tools.start"), Some(Message::StartPreset(preset.id.clone()))),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fixed(theme.px(330.0)))
            .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
            .style(super::tile_style);
            grid.push(tile)
        });
        body = body.push(grid.wrap().vertical_spacing(theme.px(10.0)));
        card(theme, body)
    }
}

fn active<'a>(theme: Theme, dict: Dictionary, tools: &'a Tools, now: f64) -> Element<'a, Message> {
    let right: Element<'a, Message> = if tools.ringing() {
        widgets::small_btn(theme, dict.t("tools.silence"), Message::Silence, true)
    } else {
        let mut side = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
        if tools.overlay_closed && !tools.alarms.is_empty() {
            side = side.push(widgets::small_btn(theme, dict.t("widget.show"), Message::ShowWidget, false));
        }
        side.push(widgets::chip(theme, tools.alarms.len().to_string())).into()
    };
    let mut body = Column::new().spacing(theme.px(10.0)).push(card_head(theme, Icon::Timer, dict.t("tools.active"), Some(right)));
    for alarm in &tools.alarms {
        let ringing = alarm.state == AlarmState::Ringing;
        let paused = alarm.state == AlarmState::Paused;
        let time = if ringing { dict.t("tools.done") } else { rules::clock(Tools::left_of(alarm, now), false) };
        let tint = if ringing { tk::WARN } else if paused { tk::MUTED } else { tk::TITLE };
        let mut buttons = Row::new().spacing(theme.px(2.0)).align_y(iced::Alignment::Center);
        if alarm.state == AlarmState::Running {
            buttons = buttons.push(widgets::tool(theme, Icon::Pause, tk::TEXT_2, dict.t("tools.pause"), Some(Message::Pause(alarm.id.clone()))));
        } else if paused {
            buttons = buttons.push(widgets::tool(theme, Icon::Play, tk::TEXT_2, dict.t("tools.resume"), Some(Message::Resume(alarm.id.clone()))));
        }
        buttons = buttons
            .push(widgets::tool(theme, Icon::Reset, tk::TEXT_2, dict.t("tools.restart"), Some(Message::Restart(alarm.id.clone()))))
            .push(widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("tools.remove"), Some(Message::Remove(alarm.id.clone()))));
        body = body.push(
            container(
                column![
                    text(Tools::label_of(alarm)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
                    row![
                        container(text(time).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tint)).width(Length::Fill),
                        buttons,
                    ]
                    .align_y(iced::Alignment::Center),
                    bar(theme, Tools::pct_of(alarm, now).round() as u32, if ringing { tk::WARN } else if paused { tk::MUTED } else { tk::COPPER }),
                ]
                .spacing(theme.px(4.0)),
            )
            .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
            .style(super::tile_style),
        );
    }
    if tools.alarms.is_empty() {
        body = body.push(text(dict.t("tools.noAlarms")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
    }
    let running = tools.sw.since.is_some();
    body = body.push(widgets::hairline(tk::LINE)).push(
        row![
            widgets::glyph(theme, Icon::Timer, theme.px(18.0), tk::COPPER_2),
            text(dict.t("tools.stopwatch")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT),
            container(
                text(rules::clock(tools.sw_elapsed(now), true)).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(if running { tk::TITLE } else { tk::TEXT_2 }),
            )
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Right),
            widgets::small_btn(theme, dict.t(if running { "tools.pause" } else { "tools.startShort" }), Message::SwToggle, true),
            widgets::small_btn(theme, dict.t("tools.reset"), Message::SwReset, false),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center),
    );
    card(theme, body)
}

fn footer<'a>(theme: Theme, dict: Dictionary, pace: Pace, tools: &'a Tools) -> Element<'a, Message> {
    let mut volume = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center);
    if tools.sound {
        volume = volume
            .push(widgets::percent_stepper(theme, pace, 0.1..=1.0, 0.05, tools.volume, Message::Volume, Message::Volume(0.6)))
            .push(widgets::small_btn(theme, dict.t("tools.test"), Message::Test, false));
    }
    card(
        theme,
        column![
            row![
                container(widgets::check(theme, dict.t("tools.sound"), tools.sound, false, tk::TEXT, Message::Sound(!tools.sound)))
                    .width(Length::Fixed(theme.px(160.0))),
                volume,
                Space::new().width(Length::Fill),
            ]
            .spacing(theme.px(12.0))
            .align_y(iced::Alignment::Center),
            widgets::check(
                theme,
                dict.t("tools.overlay"),
                tools.overlay && !tools.overlay_closed,
                false,
                tk::TEXT,
                Message::Overlay(!(tools.overlay && !tools.overlay_closed)),
            ),
            text(dict.t("tools.overlayHint")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        ]
        .spacing(theme.px(8.0)),
    )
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
}
