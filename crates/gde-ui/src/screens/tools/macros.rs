//! Ferramentas → Macros — porte de `pages/macros`.
//!
//! A lista de comandos de chat que o menu por cima do jogo mostra: criar, editar, ordenar, trocar o desenho
//! e tirar. As regras são do `gde_core::macros`; as macros moram no `config.json` (`macros.items`), que o app
//! em Electron também lê. Ao lado, a prévia do menu como ele aparece no jogo.

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::config::{AppConfig, ChatMacro};
use gde_core::macros::{self as rules, MacroIcon, MAX_ITEMS};
use gde_core::Dictionary;

use crate::overlays::macros::icon as macro_icon;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Um campo do formulário.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Label,
    Command,
    Desc,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    New,
    /// Abre (ou fecha, se já aberta) a edição desta macro.
    Edit(String),
    Set(Field, String),
    /// `None` = o desenho automático, pelo comando.
    Icon(Option<MacroIcon>),
    Save,
    Cancel,
    Remove(String),
    Move(usize, bool),
}

/// O que a subtela pede à aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    None,
    /// As macros mudaram: grave a config.
    Save,
}

#[derive(Debug, Clone, PartialEq)]
struct Editing {
    new: bool,
    draft: ChatMacro,
}

#[derive(Debug, Default)]
pub struct State {
    editing: Option<Editing>,
}

/// A descrição de uma macro: a do jogador, ou a pronta dos comandos conhecidos.
fn desc_of(dict: Dictionary, item: &ChatMacro) -> String {
    if let Some(desc) = item.desc.as_deref().filter(|desc| !desc.is_empty()) {
        return desc.to_owned();
    }
    let key = rules::desc_key(&item.command);
    if dict.has(&key) { dict.t(&key) } else { String::new() }
}

impl State {
    /// `id` dá o nome à macro nova.
    pub fn update(&mut self, message: Message, config: &mut AppConfig, dict: Dictionary, id: impl FnOnce() -> String) -> Outcome {
        match message {
            Message::New => {
                if config.macros.items.len() < MAX_ITEMS {
                    let draft = ChatMacro { id: id(), label: String::new(), command: "/".into(), ..ChatMacro::default() };
                    self.editing = Some(Editing { new: true, draft });
                }
                Outcome::None
            }
            Message::Edit(id) => {
                if self.editing.as_ref().is_some_and(|editing| !editing.new && editing.draft.id == id) {
                    self.editing = None;
                } else if let Some(item) = config.macros.items.iter().find(|item| item.id == id) {
                    // A descrição pronta entra no campo, para o jogador partir dela.
                    let mut draft = item.clone();
                    draft.desc = Some(desc_of(dict, item));
                    self.editing = Some(Editing { new: false, draft });
                }
                Outcome::None
            }
            Message::Set(field, value) => {
                if let Some(editing) = &mut self.editing {
                    let value = rules::clip(&value);
                    match field {
                        Field::Label => editing.draft.label = value,
                        Field::Command => editing.draft.command = value,
                        Field::Desc => editing.draft.desc = Some(value),
                    }
                }
                Outcome::None
            }
            Message::Icon(icon) => {
                if let Some(editing) = &mut self.editing {
                    editing.draft.icon = icon.map(|icon| icon.name().to_owned());
                }
                Outcome::None
            }
            Message::Save => {
                let Some(editing) = &self.editing else { return Outcome::None };
                if rules::commit(&mut config.macros, &editing.draft, editing.new) {
                    self.editing = None;
                    Outcome::Save
                } else {
                    Outcome::None
                }
            }
            Message::Cancel => {
                self.editing = None;
                Outcome::None
            }
            Message::Remove(id) => {
                rules::remove(&mut config.macros, &id);
                self.editing = None;
                Outcome::Save
            }
            Message::Move(index, up) => {
                if rules::shift(&mut config.macros, index, up) { Outcome::Save } else { Outcome::None }
            }
        }
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, config: &'a AppConfig) -> Element<'a, Message> {
        let keys = row![
            key_card(theme, Icon::Chat, dict.t("macros.menuCard"), dict.t("macros.menuCardSub"), key_of(&config.hotkeys.macro_menu, "macroMenu")),
            key_card(theme, Icon::House, dict.t("macros.hideoutCard"), dict.t("macros.hideoutCardSub"), key_of(&config.hotkeys.hideout, "hideout")),
        ]
        .spacing(theme.px(12.0));

        let items = &config.macros.items;
        let head = row![
            text(dict.t("macros.myCommands")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
            widgets::chip(theme, format!("{}/{MAX_ITEMS}", items.len())),
            Space::new().width(Length::Fill),
            widgets::small_btn_maybe(theme, format!("+ {}", dict.t("macros.new")), (items.len() < MAX_ITEMS).then_some(Message::New), true),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);

        let mut list = Column::new().spacing(theme.px(6.0)).push(head);
        if let Some(editing) = self.editing.as_ref().filter(|editing| editing.new) {
            list = list.push(editor(theme, dict, editing));
        }
        for (i, item) in items.iter().enumerate() {
            list = list.push(item_row(theme, dict, item, i, items.len()));
            if let Some(editing) = self.editing.as_ref().filter(|editing| !editing.new && editing.draft.id == item.id) {
                list = list.push(editor(theme, dict, editing));
            }
        }
        if items.is_empty() {
            list = list.push(text(dict.t("macros.empty")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::MUTED));
        }
        list = list.push(
            row![
                widgets::glyph(theme, Icon::Shield, theme.px(16.0), tk::MUTED),
                text(dict.t("macros.safetyShort")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            ]
            .spacing(theme.px(8.0))
            .padding(Padding { top: theme.px(8.0), ..Padding::ZERO })
            .align_y(iced::Alignment::Center),
        );

        let preview = preview(theme, dict, config);
        // Sem lugar para os dois lado a lado, a prévia desce.
        let body: Element<'a, Message> = if theme.room() < 0.9 {
            column![list, preview].spacing(theme.px(18.0)).into()
        } else {
            row![container(list).width(Length::Fill), container(preview).width(Length::Fixed(theme.px(330.0)))]
                .spacing(theme.px(22.0))
                .into()
        };
        column![keys, body].spacing(theme.px(20.0)).into()
    }
}

/// A tecla configurada, ou o comando do atalho do sistema que faz o mesmo.
fn key_of(key: &str, action: &str) -> String {
    if key.is_empty() { format!("--acao {action}") } else { key.to_owned() }
}

fn key_card<'a>(theme: Theme, icon: Icon, title: String, sub: String, key: String) -> Element<'a, Message> {
    widgets::panel(
        row![
            widgets::glyph(theme, icon, theme.px(22.0), tk::COPPER_2),
            column![
                text(title).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT),
                text(sub).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            ]
            .width(Length::Fill),
            widgets::chip(theme, key),
        ]
        .spacing(theme.px(12.0))
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([theme.px(12.0), theme.px(16.0)]))
    .width(Length::Fill)
    .into()
}

fn item_row<'a>(theme: Theme, dict: Dictionary, item: &'a ChatMacro, i: usize, total: usize) -> Element<'a, Message> {
    let desc = desc_of(dict, item);
    let mut words = Column::new().width(Length::Fill).push(
        text(if item.label.is_empty() { item.command.as_str() } else { item.label.as_str() })
            .font(tk::body_font())
            .size(theme.fs(Fs::Md))
            .color(tk::TEXT),
    );
    if !desc.is_empty() {
        words = words.push(text(desc).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
    }
    let side = iced::Size::new(theme.px(32.0), theme.px(32.0));
    let up = widgets::ghost_btn(theme, Icon::ChevronUp, theme.px(14.0), side, tk::TEXT_2, (i > 0).then_some(Message::Move(i, true)));
    let down = widgets::ghost_btn(theme, Icon::ChevronDown, theme.px(14.0), side, tk::TEXT_2, (i + 1 < total).then_some(Message::Move(i, false)));
    let edit = widgets::tool(theme, Icon::Edit, tk::TEXT_2, dict.t("tools.edit"), Some(Message::Edit(item.id.clone())));
    container(
        row![
            text(format!("{}", i + 1)).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_2).width(Length::Fixed(theme.px(18.0))),
            widgets::glyph(theme, macro_icon(MacroIcon::of(item)), theme.px(22.0), tk::COPPER_2),
            words,
            container(text(item.command.as_str()).font(tk::code_font()).size(theme.fs(Fs::Sm)).color(tk::EDGE))
                .padding(Padding::from([theme.px(3.0), theme.px(8.0)]))
                .style(|_| container::Style {
                    background: Some(Background::Color(tk::BG)),
                    border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                }),
            row![up, down].spacing(theme.px(2.0)),
            edit,
        ]
        .spacing(theme.px(12.0))
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
    .style(|_| container::Style {
        background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
        border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    })
    .into()
}

/// Um desenho para escolher. `None` é o automático.
fn icon_choice<'a>(theme: Theme, dict: Dictionary, icon: Option<MacroIcon>, chosen: bool) -> Element<'a, Message> {
    let face: Element<'a, Message> = match icon {
        Some(icon) => widgets::glyph(theme, macro_icon(icon), theme.px(18.0), if chosen { tk::FORGE_TEXT } else { tk::TEXT_2 }),
        None => text(dict.t("macros.iconAuto")).font(tk::body_font()).size(theme.fs(Fs::Sm)).into(),
    };
    button(container(face).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(if icon.is_some() { theme.px(36.0) } else { theme.px(58.0) }))
        .height(Length::Fixed(theme.px(36.0)))
        .padding(0)
        .on_press(Message::Icon(icon))
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            button::Style {
                background: Some(if chosen { tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM) } else { Background::Color(tk::with_alpha(Color::WHITE, 0.03)) }),
                text_color: if chosen { tk::FORGE_TEXT } else if lit { tk::EMBER } else { tk::TEXT_2 },
                border: Border { color: if chosen || lit { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

fn editor<'a>(theme: Theme, dict: Dictionary, editing: &'a Editing) -> Element<'a, Message> {
    let draft = &editing.draft;
    let labeled = |label: String, input: Element<'a, Message>| -> Element<'a, Message> {
        column![text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), input].spacing(theme.px(4.0)).width(Length::Fill).into()
    };
    let chosen = draft.icon.as_deref().filter(|icon| !icon.is_empty());
    let mut icons = Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center).push(icon_choice(theme, dict, None, chosen.is_none()));
    for icon in MacroIcon::ALL {
        icons = icons.push(icon_choice(theme, dict, Some(icon), chosen == Some(icon.name())));
    }
    let mut actions = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
    if !editing.new {
        actions = actions.push(widgets::action_btn(theme, Icon::Trash, Some(dict.t("macros.remove")), Some(Message::Remove(draft.id.clone()))));
    }
    actions = actions
        .push(Space::new().width(Length::Fill))
        .push(widgets::small_btn(theme, dict.t("regex.saved.cancel"), Message::Cancel, false))
        .push(widgets::small_btn_maybe(theme, dict.t("regex.saved.save"), rules::can_commit(draft).then_some(Message::Save), true));
    container(
        column![
            row![
                labeled(dict.t("macros.label"), widgets::field(theme, "", &draft.label, |v| Message::Set(Field::Label, v)).on_submit(Message::Save).into()),
                labeled(dict.t("macros.command"), widgets::field(theme, "/", &draft.command, |v| Message::Set(Field::Command, v)).on_submit(Message::Save).into()),
            ]
            .spacing(theme.px(12.0)),
            labeled(
                dict.t("macros.descLabel"),
                widgets::field(theme, "", draft.desc.as_deref().unwrap_or_default(), |v| Message::Set(Field::Desc, v)).into()
            ),
            column![text(dict.t("macros.iconLabel")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), icons.wrap()].spacing(theme.px(6.0)),
            actions,
        ]
        .spacing(theme.px(12.0)),
    )
    .padding(theme.px(14.0))
    .style(|_| container::Style {
        background: Some(Background::Color(tk::with_alpha(tk::FORGE_BOTTOM, 0.25))),
        border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    })
    .into()
}

/// A prévia do menu como ele aparece por cima do jogo, com a primeira linha acesa.
fn preview<'a>(theme: Theme, dict: Dictionary, config: &'a AppConfig) -> Element<'a, Message> {
    let mut head = Row::new()
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center)
        .push(widgets::glyph(theme, Icon::Chat, theme.px(17.0), tk::COPPER_2))
        .push(container(text(dict.t("macros.menuTitle")).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_2)).width(Length::Fill));
    if !config.hotkeys.macro_menu.is_empty() {
        head = head.push(widgets::chip(theme, config.hotkeys.macro_menu.clone()));
    }
    let mut rows = Column::new().spacing(theme.px(2.0));
    for (i, row_item) in rules::menu_rows(&config.macros).into_iter().enumerate() {
        let on = i == 0;
        rows = rows.push(
            container(
                row![
                    text(format!("{}", i + 1)).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER_2).width(Length::Fixed(theme.px(14.0))),
                    widgets::glyph(theme, macro_icon(row_item.icon), theme.px(18.0), if on { tk::EMBER } else { tk::TEXT_2 }),
                    container(text(widgets::ellipsis(&row_item.label, 26)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT)).width(Length::Fill),
                    text(widgets::ellipsis(&row_item.command, 12)).font(tk::code_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
            )
            .padding(Padding::from([theme.px(6.0), theme.px(8.0)]))
            .style(move |_| container::Style {
                background: on.then_some(tk::here()),
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            }),
        );
    }
    let foot = row![
        text(dict.t("macros.hintSelect")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        Space::new().width(Length::Fill),
        text(dict.t("macros.hintClose")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
    ];
    column![
        text(dict.t("macros.preview")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        container(column![head, widgets::hairline(tk::LINE), rows, widgets::hairline(tk::LINE), foot].spacing(theme.px(8.0)))
            .padding(theme.px(12.0))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::PANEL)),
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
                ..Default::default()
            }),
    ]
    .spacing(theme.px(8.0))
    .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::UiLang;

    fn sem_id() -> String {
        "nova".into()
    }

    #[test]
    fn criar_editar_ordenar_e_tirar_pela_tela() {
        let mut config = gde_core::config::prepare(None, UiLang::PtBr).config;
        let dict = Dictionary::new(UiLang::PtBr);
        let mut state = State::default();
        let total = config.macros.items.len();
        state.update(Message::New, &mut config, dict, sem_id);
        assert_eq!(state.update(Message::Save, &mut config, dict, sem_id), Outcome::None, "sem nome não grava");
        state.update(Message::Set(Field::Label, "Trade".into()), &mut config, dict, sem_id);
        state.update(Message::Set(Field::Command, "/trade".into()), &mut config, dict, sem_id);
        state.update(Message::Icon(Some(MacroIcon::Gem)), &mut config, dict, sem_id);
        assert_eq!(state.update(Message::Save, &mut config, dict, sem_id), Outcome::Save);
        assert_eq!(config.macros.items.len(), total + 1);
        assert_eq!(config.macros.items[total].icon.as_deref(), Some("gem"));
        assert!(state.editing.is_none());

        // Abrir a do hideout traz a descrição pronta, que o jogador pode mudar.
        let id = config.macros.items[0].id.clone();
        state.update(Message::Edit(id.clone()), &mut config, dict, sem_id);
        assert_eq!(state.editing.as_ref().unwrap().draft.desc.as_deref(), Some("Retornar ao esconderijo"));
        state.update(Message::Edit(id.clone()), &mut config, dict, sem_id);
        assert!(state.editing.is_none(), "clicar de novo fecha");
        state.update(Message::Edit(id.clone()), &mut config, dict, sem_id);
        state.update(Message::Icon(None), &mut config, dict, sem_id);
        assert_eq!(state.update(Message::Save, &mut config, dict, sem_id), Outcome::Save);
        assert_eq!(config.macros.items[0].icon, None);

        assert_eq!(state.update(Message::Move(0, true), &mut config, dict, sem_id), Outcome::None);
        assert_eq!(state.update(Message::Move(0, false), &mut config, dict, sem_id), Outcome::Save);
        assert_eq!(config.macros.items[1].id, id);
        assert_eq!(state.update(Message::Remove(id.clone()), &mut config, dict, sem_id), Outcome::Save);
        assert!(config.macros.items.iter().all(|item| item.id != id));

        while config.macros.items.len() < MAX_ITEMS {
            config.macros.items.push(ChatMacro { id: "x".into(), label: "x".into(), command: "/x".into(), ..ChatMacro::default() });
        }
        state.update(Message::New, &mut config, dict, sem_id);
        assert!(state.editing.is_none(), "cheio, não abre");
    }
}
