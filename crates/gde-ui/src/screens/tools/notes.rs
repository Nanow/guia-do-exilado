//! Ferramentas → Notas — porte de `notes.component` (o "Diário do Exilado").
//!
//! Objetivos da liga, upgrades da build, estratégia de farm e etapas de craft: cada nota tem um texto e uma
//! lista de objetivos com progresso, e pode ser fixada num widget por cima do jogo. As regras são do
//! `gde_core::tools`; quem guarda é o [`Desk`].

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, text_editor, Column, Row, Space};
use iced::{Background, Border, Element, Length, Padding};

use gde_core::tools::{Note, NoteTemplate, Tools, NOTE_ICONS, NOTE_TEMPLATES};
use gde_core::Dictionary;
use gde_core::data::NameKind;

use super::{bar, card, tool_icon, Ctx};
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon, Touch};

#[derive(Debug, Clone)]
pub enum Message {
    /// Abre ou fecha a lista de modelos.
    Menu,
    /// Cria a nota com o modelo desta posição em [`NOTE_TEMPLATES`].
    Create(usize),
    Search(String),
    Select(String),
    Title(String),
    Text(text_editor::Action),
    IconMenu,
    PickIcon(&'static str),
    TogglePin,
    Remove,
    NewTask(String),
    AddTask,
    ToggleTask(String),
    RemoveTask(String),
}

#[derive(Debug, Default)]
pub struct State {
    search: String,
    selected: Option<String>,
    menu: bool,
    icon_menu: bool,
    new_task: String,
    /// O texto da nota aberta, no editor de várias linhas, e de qual nota ele é.
    content: text_editor::Content,
    content_of: Option<String>,
}

/// A nota aberta: a escolhida, ou a primeira.
fn current<'t>(tools: &'t Tools, selected: Option<&str>) -> Option<&'t Note> {
    selected.and_then(|id| tools.notes.iter().find(|note| note.id == id)).or_else(|| tools.notes.first())
}

impl State {
    /// O editor de texto acompanha a nota aberta. A aba chama ao abrir as Notas.
    pub(crate) fn sync(&mut self, tools: &Tools) {
        let note = current(tools, self.selected.as_deref());
        let id = note.map(|note| note.id.clone());
        if id != self.content_of {
            self.content = text_editor::Content::with_text(note.map_or("", |note| note.text.as_str()));
            self.content_of = id;
        }
    }

    #[cfg(test)]
    pub(crate) fn text(&self) -> String {
        self.content.text()
    }

    pub fn update(&mut self, message: Message, ctx: Ctx<'_>) {
        let Ctx { desk, now, view, config, .. } = ctx;
        let open = current(&desk.tools, self.selected.as_deref()).map(|note| note.id.clone());
        match message {
            Message::Menu => self.menu = !self.menu,
            Message::Create(index) => {
                let Some(template) = NOTE_TEMPLATES.get(index) else { return };
                let dict = Dictionary::new(config.ui.lang).with_game(config.ui.game_names);
                let divine = view.game_name("Divine Orb", Some(NameKind::Items));
                let (title, body, tasks) = filled(dict, template, &divine);
                let mut ids = {
                    let mut issued = Vec::new();
                    for _ in 0..=tasks.len() {
                        issued.push(desk.id(now));
                    }
                    move || issued.pop().unwrap_or_default()
                };
                let id = desk.change(|tools| tools.add_note(template.icon, &title, &body, &tasks, now, &mut ids));
                self.selected = Some(id);
                self.menu = false;
            }
            Message::Search(value) => self.search = value,
            Message::Select(id) => {
                self.selected = Some(id);
                self.icon_menu = false;
            }
            Message::Title(value) => {
                if let Some(id) = open {
                    desk.change_typing(now, |tools| tools.set_note_title(&id, &value, now));
                }
            }
            Message::Text(action) => {
                let edits = action.is_edit();
                self.content.perform(action);
                if let (true, Some(id)) = (edits, open) {
                    let text = self.content.text();
                    desk.change_typing(now, |tools| tools.set_note_text(&id, &text, now));
                }
            }
            Message::IconMenu => self.icon_menu = !self.icon_menu,
            Message::PickIcon(icon) => {
                if let Some(id) = open {
                    desk.change(|tools| tools.set_note_icon(&id, icon, now));
                }
                self.icon_menu = false;
            }
            Message::TogglePin => {
                if let Some(id) = open {
                    desk.change(|tools| tools.toggle_pin(&id));
                }
            }
            Message::Remove => {
                if let Some(id) = open {
                    desk.change(|tools| tools.remove_note(&id));
                    self.selected = None;
                }
            }
            Message::NewTask(value) => self.new_task = value.chars().take(120).collect(),
            Message::AddTask => {
                if let Some(note) = open {
                    let id = desk.id(now);
                    let text = std::mem::take(&mut self.new_task);
                    desk.change(|tools| tools.add_task(&note, &text, now, id));
                }
            }
            Message::ToggleTask(task) => {
                if let Some(id) = open {
                    desk.change(|tools| tools.toggle_task(&id, &task, now));
                }
            }
            Message::RemoveTask(task) => {
                if let Some(id) = open {
                    desk.change(|tools| tools.remove_task(&id, &task, now));
                }
            }
        }
        self.sync(&desk.tools);
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, desk: &'a Desk) -> Element<'a, Message> {
        let tools = &desk.tools;
        let side = self.side(theme, dict, tools);
        // O editor só vale para a nota de quem ele é: antes da primeira mensagem, ele ainda não acompanhou.
        let note = current(tools, self.selected.as_deref());
        let editor = match note {
            Some(note) => self.editor(theme, dict, note),
            None => empty(theme, dict),
        };
        if theme.room() < 0.8 {
            column![side, editor].spacing(theme.px(14.0)).into()
        } else {
            row![container(side).width(Length::Fixed(theme.px(270.0))), container(editor).width(Length::Fill)]
                .spacing(theme.px(14.0))
                .into()
        }
    }

    fn side<'a>(&'a self, theme: Theme, dict: Dictionary, tools: &'a Tools) -> Element<'a, Message> {
        let mut side = Column::new()
            .spacing(theme.px(8.0))
            .push(widgets::wide_btn(theme, Icon::Plus, dict.t("tools.newNote"), Some(Message::Menu), true));
        if self.menu {
            side = side.push(templates(theme, dict, true));
        }
        side = side.push(widgets::search_field(theme, &dict.t("notes.search"), &self.search, Message::Search));
        let open = current(tools, self.selected.as_deref()).map(|note| note.id.as_str());
        let found: Vec<&Note> = tools.search_notes(&self.search).collect();
        for (pinned, label) in [(true, "notes.pinned"), (false, "notes.mine")] {
            let group: Vec<&&Note> = found.iter().filter(|note| note.pinned == pinned).collect();
            if group.is_empty() {
                continue;
            }
            side = side.push(widgets::eyebrow(theme, &dict.t(label)));
            for note in group {
                side = side.push(note_row(theme, dict, note, open == Some(note.id.as_str())));
            }
        }
        if tools.notes.is_empty() {
            side = side.push(text(dict.t("tools.noNotes")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        card(theme, side)
    }

    fn editor<'a>(&'a self, theme: Theme, dict: Dictionary, note: &'a Note) -> Element<'a, Message> {
        let pin_key = if note.pinned { "tools.unpin" } else { "tools.pin" };
        let pin_tint = if note.pinned { tk::EMBER } else { tk::TEXT_2 };
        let top = row![
            widgets::tool(theme, tool_icon(note.icon_of()), tk::COPPER_2, dict.t("notes.icon"), Some(Message::IconMenu)),
            Space::new().width(Length::Fill),
            widgets::tool(theme, Icon::Pin, pin_tint, dict.t(pin_key), Some(Message::TogglePin)),
            widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("tools.remove"), Some(Message::Remove)),
        ]
        .align_y(iced::Alignment::Center);
        let mut body = Column::new().spacing(theme.px(10.0)).push(top);
        if self.icon_menu {
            let icons = NOTE_ICONS.iter().fold(Row::new().spacing(theme.px(4.0)), |line, name| {
                let tint = if note.icon_of() == *name { tk::EMBER } else { tk::TEXT_2 };
                line.push(widgets::ghost_btn(theme, tool_icon(name), theme.px(18.0), iced::Size::new(theme.px(36.0), theme.px(36.0)), tint, Some(Message::PickIcon(name))))
            });
            body = body.push(icons.wrap());
        }
        if note.pinned {
            body = body.push(text(dict.t("tools.pinHint")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        body = body
            .push(widgets::field(theme, &dict.t("tools.titlePh"), &note.title, Message::Title).size(theme.fs(Fs::Lg)))
            .push(
                text_editor(&self.content)
                    .placeholder(dict.t("tools.textPh"))
                    .on_action(Message::Text)
                    .font(tk::body_font())
                    .size(theme.fs(Fs::Md))
                    .height(Length::Fixed(theme.px(110.0)))
                    .padding(Padding::from([theme.px(9.0), theme.px(14.0)]))
                    .style(|_, status| {
                        let focused = matches!(status, text_editor::Status::Focused { .. });
                        text_editor::Style {
                            background: Background::Color(tk::with_alpha(iced::Color::WHITE, 0.03)),
                            border: Border { color: if focused { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                            placeholder: tk::MUTED,
                            value: tk::TEXT,
                            selection: tk::with_alpha(tk::COPPER, 0.45),
                        }
                    }),
            );
        let done = note.done();
        body = body
            .push(
                row![
                    container(text(dict.t("notes.goals")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE)).width(Length::Fill),
                    text(format!("{done}/{}", note.tasks.len())).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                ]
                .align_y(iced::Alignment::Center),
            )
            .push(bar(theme, note.pct(), tk::OK));
        for task in &note.tasks {
            body = body.push(task_row(theme, dict, &task.id, &task.text, task.done));
        }
        body = body
            .push(
                row![
                    widgets::field(theme, &dict.t("notes.addTask"), &self.new_task, Message::NewTask).on_submit(Message::AddTask),
                    widgets::icon_btn(theme, Icon::Plus, Message::AddTask),
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
            )
            .push(
                row![
                    widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::OK),
                    text(dict.t("notes.local")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
            );
        card(theme, body)
    }
}

/// Os textos de um modelo, no idioma da interface. A moeda do objetivo da liga sai no idioma do jogo.
fn filled(dict: Dictionary, template: &NoteTemplate, divine: &str) -> (String, String, Vec<String>) {
    let say = |key: &str| if key.is_empty() { String::new() } else { dict.tp(key, &[("divine", divine)]) };
    (say(template.title), say(template.text), template.tasks.iter().map(|key| say(key)).collect())
}

/// Os modelos, como lista (o menu do "Nova nota") ou como grade (a tela vazia).
fn templates<'a>(theme: Theme, dict: Dictionary, list: bool) -> Element<'a, Message> {
    let tile = |index: usize, template: &NoteTemplate| -> Element<'a, Message> {
        let label = if template.title.is_empty() { dict.t("notes.blank") } else { dict.t(template.title) };
        button(
            row![
                widgets::glyph(theme, tool_icon(template.icon), theme.px(20.0), tk::COPPER_2),
                text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center),
        )
        .width(if list { Length::Fill } else { Length::Fixed(theme.px(230.0)) })
        .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
        .on_press(Message::Create(index))
        .style(|_, status| {
            let lit = Touch::of(status).lit();
            button::Style {
                background: Some(Background::Color(widgets::veil(Touch::of(status), 0.03))),
                text_color: if lit { tk::EMBER } else { tk::TEXT },
                border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
    };
    if list {
        NOTE_TEMPLATES.iter().enumerate().fold(Column::new().spacing(theme.px(4.0)), |menu, (i, t)| menu.push(tile(i, t))).into()
    } else {
        NOTE_TEMPLATES
            .iter()
            .enumerate()
            .fold(Row::new().spacing(theme.px(10.0)), |grid, (i, t)| grid.push(tile(i, t)))
            .wrap()
            .vertical_spacing(theme.px(10.0))
            .into()
    }
}

fn empty<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    card(
        theme,
        column![
            text(dict.t("notes.start")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE),
            text(dict.t("tools.pickNote")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::MUTED),
            templates(theme, dict, false),
        ]
        .spacing(theme.px(12.0)),
    )
}

fn note_row<'a>(theme: Theme, dict: Dictionary, note: &Note, on: bool) -> Element<'a, Message> {
    let title = note.title_of();
    let title = if title.is_empty() { dict.t("tools.untitled") } else { widgets::ellipsis(&title, 30) };
    button(
        row![
            widgets::glyph(theme, tool_icon(note.icon_of()), theme.px(18.0), if on { tk::EMBER } else { tk::COPPER_2 }),
            text(title).font(tk::body_font()).size(theme.fs(Fs::Md)),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(7.0), theme.px(10.0)]))
    .on_press(Message::Select(note.id.clone()))
    .style(move |_, status| button::Style {
        background: if on { Some(tk::here()) } else { Some(Background::Color(widgets::veil(Touch::of(status), 0.03))) },
        text_color: if on { tk::NAV_ACTIVE } else if Touch::of(status).lit() { tk::EMBER } else { tk::TEXT_2 },
        border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    })
    .into()
}

fn task_row<'a>(theme: Theme, dict: Dictionary, id: &str, label: &'a str, done: bool) -> Element<'a, Message> {
    let side = theme.px(22.0);
    let mark: Element<'a, Message> =
        if done { widgets::glyph(theme, Icon::Check, theme.px(14.0), tk::BG) } else { Space::new().into() };
    let circle = button(container(mark).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .on_press(Message::ToggleTask(id.to_owned()))
        .style(move |_, status| button::Style {
            background: done.then_some(Background::Color(tk::OK)),
            border: Border {
                color: if Touch::of(status).lit() { tk::EMBER } else if done { tk::OK } else { tk::LINE_2 },
                width: 1.0,
                radius: Radius::new(side / 2.0),
            },
            ..Default::default()
        });
    row![
        circle,
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(if done { tk::MUTED } else { tk::TEXT }).width(Length::Fill),
        widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::RemoveTask(id.to_owned()))),
    ]
    .spacing(theme.px(10.0))
    .align_y(iced::Alignment::Center)
    .padding(Padding::from([theme.px(2.0), 0.0]))
    .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::screens::tools::testes::{bancada, ctx};

    const T0: f64 = 1_764_547_200_000.0;

    #[test]
    fn criar_pelo_modelo_escrever_marcar_e_fixar() {
        let (mut config, mut desk, mesa) = bancada("notas");
        let mut state = State::default();
        state.update(Message::Menu, ctx(&mut config, &mut desk, T0));
        assert!(state.menu);
        state.update(Message::Create(0), ctx(&mut config, &mut desk, T0));
        assert!(!state.menu);
        let note = desk.tools.notes[0].clone();
        assert_eq!(note.title, "Objetivos da liga");
        assert_eq!(note.tasks.len(), 4);
        assert_eq!(note.tasks[3].text, "Juntar 50 × Divine Orb", "a moeda segue o idioma do jogo");
        let ids: std::collections::HashSet<_> = note.tasks.iter().map(|t| t.id.clone()).chain([note.id.clone()]).collect();
        assert_eq!(ids.len(), 5, "cada objetivo com o seu id");

        state.update(Message::Title("Liga nova".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Text(text_editor::Action::Edit(text_editor::Edit::Insert('x'))), ctx(&mut config, &mut desk, T0));
        assert_eq!((desk.tools.notes[0].title.as_str(), desk.tools.notes[0].text.as_str()), ("Liga nova", "x"));
        state.update(Message::ToggleTask(note.tasks[0].id.clone()), ctx(&mut config, &mut desk, T0));
        state.update(Message::NewTask("  Mais um  ".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::AddTask, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.notes[0].tasks.len(), 5);
        assert_eq!(desk.tools.notes[0].pct(), 20);
        assert!(state.new_task.is_empty());
        state.update(Message::TogglePin, ctx(&mut config, &mut desk, T0));
        state.update(Message::PickIcon("skull"), ctx(&mut config, &mut desk, T0));
        assert!(desk.tools.notes[0].pinned);
        assert_eq!(desk.tools.notes[0].icon_of(), "skull");

        // Em inglês, com o jogo em português, o modelo sai em inglês e a moeda em português.
        config.ui.lang = gde_core::UiLang::En;
        config.ui.game_names = gde_core::config::GameNames::Pt;
        state.update(Message::Create(0), ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.notes[0].title, "League goals");
        assert_eq!(desk.tools.notes[0].tasks[3].text, "Gather 50 × Orbe Divino");
        assert_eq!(state.content.text().trim(), "", "o editor acompanha a nota nova");

        state.update(Message::Search("liga".into()), ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.search_notes(&state.search).count(), 1);
        state.update(Message::Remove, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.tools.notes.len(), 1);
        assert_eq!(Desk::open(&mesa.0).tools.notes, desk.tools.notes, "tudo vai para o arquivo");
    }

    /// Abrir as Notas com uma nota guardada já mostra o texto dela no editor.
    #[test]
    fn abrir_a_aba_mostra_o_texto_da_nota_guardada() {
        use crate::screens::tools::{Message as Aba, State as Tela, Tab};
        let (mut config, mut desk, _mesa) = bancada("abrir");
        let mut n = 0;
        let mut ids = move || {
            n += 1;
            gde_core::tools::uid(n)
        };
        desk.change(|t| t.add_note("map", "Farm", "Breach e Ritual", &[], T0, &mut ids));
        let mut tela = Tela::default();
        tela.update(Aba::Open(Tab::Notes), ctx(&mut config, &mut desk, T0));
        assert_eq!(tela.notes_text().trim(), "Breach e Ritual");
    }

    #[test]
    fn a_nota_em_branco_nao_tem_titulo_nem_objetivos() {
        let (mut config, mut desk, _mesa) = bancada("branco");
        let mut state = State::default();
        state.update(Message::Create(NOTE_TEMPLATES.len() - 1), ctx(&mut config, &mut desk, T0));
        let note = &desk.tools.notes[0];
        assert!(note.title.is_empty() && note.text.is_empty() && note.tasks.is_empty());
        assert_eq!(note.icon_of(), "edit");
    }
}
