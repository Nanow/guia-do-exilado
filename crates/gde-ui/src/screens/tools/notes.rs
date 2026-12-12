//! Ferramentas → Notas — porte de `notes.component` (o "Diário do Exilado"), redesenhado em 11/12/2026 (canvas
//! "Alarmes, notas e trocas").
//!
//! Objetivos da liga, upgrades da build, estratégia de farm e etapas de craft: cada nota tem uma lista de objetivos com
//! progresso e as anotações, lado a lado, e pode ser fixada num widget por cima do jogo. À esquerda, as notas (as fixadas
//! primeiro, com o progresso de cada uma); o "Nova nota" troca a nota aberta pelos modelos, que dizem o que trazem. As
//! regras são do `gde_core::tools`; quem guarda é o [`Desk`].

use iced::border::Radius;
use iced::widget::{button, column, container, mouse_area, rich_text, row, span, text, text_editor, text_input, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::data::NameKind;
use gde_core::tools::{Note, NoteTemplate, Tools, NOTE_ICONS, NOTE_TEMPLATES};
use gde_core::{Dictionary, GameView};

use super::{badge, bar, card_label, grid, icon_link, page_head, sheet, tool_icon, Ctx};
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon, Touch};

#[derive(Debug, Clone)]
pub enum Message {
    /// Mostra ou esconde os modelos no lugar da nota aberta.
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
    /// O mouse entrou num objetivo: aparece a lixeira dele.
    HoverTask(String),
    /// O mouse saiu dele.
    LeaveTask(String),
}

#[derive(Debug, Default)]
pub struct State {
    search: String,
    selected: Option<String>,
    menu: bool,
    icon_menu: bool,
    new_task: String,
    /// O objetivo com o mouse em cima.
    hover_task: Option<String>,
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
                self.menu = false;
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
                if self.hover_task.as_deref() == Some(task.as_str()) {
                    self.hover_task = None;
                }
            }
            Message::HoverTask(task) => self.hover_task = Some(task),
            // Só apaga se ainda for ele: de um objetivo para o vizinho, o "entrou" do outro pode chegar antes.
            Message::LeaveTask(task) => {
                if self.hover_task.as_deref() == Some(task.as_str()) {
                    self.hover_task = None;
                }
            }
        }
        self.sync(&desk.tools);
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, desk: &'a Desk) -> Element<'a, Message> {
        let tools = &desk.tools;
        let saved = row![
            widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::OK),
            text(dict.t("notes.local")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        ]
        .spacing(theme.px(6.0))
        .align_y(iced::Alignment::Center);
        let head = page_head(theme, dict.t("tools.tab.notes"), dict.t("notes.sub"), Some(saved.into()));
        let side = self.side(theme, dict, tools);
        let note = current(tools, self.selected.as_deref());
        // Sem nota nenhuma, os modelos são a tela; com nota, eles aparecem pelo "Nova nota", com o caminho de volta.
        let main = match note {
            Some(note) if !self.menu => self.sheet_of(theme, dict, note),
            Some(_) => templates(theme, dict, view, true),
            None => templates(theme, dict, view, false),
        };
        let body: Element<'a, Message> = if theme.room() < 0.8 {
            column![side, main].spacing(theme.px(20.0)).into()
        } else {
            row![container(side).width(Length::Fixed(theme.px(290.0))), container(main).width(Length::Fill)]
                .spacing(theme.px(20.0))
                .into()
        };
        column![head, body].spacing(theme.px(20.0)).into()
    }

    fn side<'a>(&'a self, theme: Theme, dict: Dictionary, tools: &'a Tools) -> Element<'a, Message> {
        let mut side = Column::new()
            .spacing(theme.px(8.0))
            .push(widgets::wide_btn(theme, Icon::Plus, dict.t("tools.newNote"), Some(Message::Menu), true))
            .push(widgets::search_field(theme, &dict.t("notes.search"), &self.search, Message::Search));
        let open = if self.menu { None } else { current(tools, self.selected.as_deref()).map(|note| note.id.as_str()) };
        let found: Vec<&Note> = tools.search_notes(&self.search).collect();
        for (pinned, label) in [(true, "notes.pinnedGame"), (false, "notes.mine")] {
            let group: Vec<&&Note> = found.iter().filter(|note| note.pinned == pinned).collect();
            if group.is_empty() {
                continue;
            }
            side = side.push(
                container(widgets::eyebrow(theme, &dict.t(label))).padding(Padding { top: theme.px(10.0), ..Padding::ZERO }),
            );
            for note in group {
                side = side.push(note_row(theme, dict, note, open == Some(note.id.as_str())));
            }
        }
        if tools.notes.is_empty() {
            side = side.push(text(dict.t("tools.noNotes")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        sheet(theme, side)
    }

    /// A nota aberta: o ícone, o título como cabeçalho, fixar e apagar; embaixo, os objetivos e as anotações.
    fn sheet_of<'a>(&'a self, theme: Theme, dict: Dictionary, note: &'a Note) -> Element<'a, Message> {
        let icon = widgets::hint(
            theme,
            button(badge(theme, tool_icon(note.icon_of()), 52.0, 24.0))
                .padding(0)
                .on_press(Message::IconMenu)
                .style(|_, _| button::Style::default()),
            dict.t("notes.icon"),
            iced::widget::tooltip::Position::Bottom,
        );
        let pin_label = dict.t(if note.pinned { "notes.pinnedOn" } else { "tools.pin" });
        let top = row![
            icon,
            container(title_field(theme, dict, &note.title)).width(Length::Fill),
            widgets::action_toggle(theme, Icon::Pin, pin_label, note.pinned, Message::TogglePin),
            widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("tools.remove"), Some(Message::Remove)),
        ]
        .spacing(theme.px(14.0))
        .align_y(iced::Alignment::Center);
        let mut body = Column::new().spacing(theme.px(18.0)).push(top);
        if self.icon_menu {
            let icons = NOTE_ICONS.iter().fold(Row::new().spacing(theme.px(4.0)), |line, name| {
                let tint = if note.icon_of() == *name { tk::EMBER } else { tk::TEXT_2 };
                line.push(widgets::ghost_btn(
                    theme,
                    tool_icon(name),
                    theme.px(18.0),
                    iced::Size::new(theme.px(36.0), theme.px(36.0)),
                    tint,
                    Some(Message::PickIcon(name)),
                ))
            });
            body = body.push(icons.wrap());
        }
        body = body.push(widgets::hairline(tk::LINE));
        let goals = self.goals(theme, dict, note);
        let notes = column![
            card_label(theme, &dict.t("notes.notes")),
            text_editor(&self.content)
                .placeholder(dict.t("tools.textPh"))
                .on_action(Message::Text)
                .font(tk::body_font())
                .size(theme.fs(Fs::Md))
                .height(Length::Fixed(theme.px(260.0)))
                .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
                .style(|_, status| {
                    let focused = matches!(status, text_editor::Status::Focused { .. });
                    text_editor::Style {
                        background: Background::Color(tk::with_alpha(Color::WHITE, 0.03)),
                        border: Border {
                            color: if focused { tk::COPPER } else { tk::LINE_2 },
                            width: 1.0,
                            radius: Radius::new(tk::RADIUS_SM),
                        },
                        placeholder: tk::MUTED,
                        value: tk::TEXT,
                        selection: tk::with_alpha(tk::COPPER, 0.45),
                    }
                }),
        ]
        .spacing(theme.px(12.0));
        let columns: Element<'a, Message> = if theme.room() < 0.9 {
            column![goals, notes].spacing(theme.px(20.0)).into()
        } else {
            row![container(goals).width(Length::FillPortion(1)), container(notes).width(Length::FillPortion(1))]
                .spacing(theme.px(24.0))
                .into()
        };
        sheet(theme, body.push(columns))
    }

    /// Os objetivos: quantos estão feitos, a barra, a lista e o campo do próximo.
    fn goals<'a>(&'a self, theme: Theme, dict: Dictionary, note: &'a Note) -> Element<'a, Message> {
        let total = note.tasks.len();
        let mut goals = Column::new().spacing(theme.px(10.0));
        let mut head = Row::new().align_y(iced::Alignment::Center).push(container(card_label(theme, &dict.t("notes.goals"))).width(Length::Fill));
        if total > 0 {
            let done = dict.tp("notes.doneOf", &[("done", &note.done().to_string()), ("total", &total.to_string())]);
            head = head.push(text(done).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        goals = goals.push(head);
        if total > 0 {
            goals = goals.push(bar(theme, note.pct(), tk::OK));
        }
        let mut list = Column::new().spacing(theme.px(2.0));
        for task in &note.tasks {
            let lit = self.hover_task.as_deref() == Some(task.id.as_str());
            list = list.push(task_row(theme, dict, &task.id, &task.text, task.done, lit));
        }
        goals = goals.push(list);
        goals
            .push(
                row![
                    widgets::field(theme, &dict.t("notes.addTask"), &self.new_task, Message::NewTask).on_submit(Message::AddTask),
                    widgets::tool(theme, Icon::Plus, tk::COPPER_2, dict.t("notes.add"), Some(Message::AddTask)),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
            )
            .into()
    }
}

/// O título da nota como cabeçalho: grande, sem moldura; a moldura aparece só ao escrever.
fn title_field<'a>(theme: Theme, dict: Dictionary, value: &str) -> Element<'a, Message> {
    text_input(&dict.t("tools.titlePh"), value)
        .on_input(Message::Title)
        .font(tk::title_font())
        .size(theme.fs(Fs::Xl))
        .padding(Padding::from([theme.px(4.0), theme.px(8.0)]))
        .style(|_, status| {
            let (lit, focused) = match status {
                text_input::Status::Focused { .. } => (true, true),
                text_input::Status::Hovered => (true, false),
                text_input::Status::Active | text_input::Status::Disabled => (false, false),
            };
            text_input::Style {
                background: Background::Color(if focused { tk::with_alpha(Color::WHITE, 0.03) } else { Color::TRANSPARENT }),
                border: Border {
                    color: if focused { tk::COPPER } else if lit { tk::LINE_2 } else { Color::TRANSPARENT },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                icon: tk::MUTED,
                placeholder: tk::MUTED,
                value: tk::TITLE,
                selection: tk::with_alpha(tk::COPPER, 0.45),
            }
        })
        .into()
}

/// Os textos de um modelo, no idioma da interface. A moeda do objetivo da liga sai no idioma do jogo.
fn filled(dict: Dictionary, template: &NoteTemplate, divine: &str) -> (String, String, Vec<String>) {
    let say = |key: &str| if key.is_empty() { String::new() } else { dict.tp(key, &[("divine", divine)]) };
    (say(template.title), say(template.text), template.tasks.iter().map(|key| say(key)).collect())
}

/// O nome de um modelo e o que ele traz: os objetivos, o texto de partida ou nada (a nota em branco).
fn described(dict: Dictionary, template: &NoteTemplate, divine: &str) -> (String, String) {
    let (title, body, tasks) = filled(dict, template, divine);
    let name = if title.is_empty() { dict.t("notes.blank") } else { title };
    let brings = if !tasks.is_empty() {
        tasks.join(" · ")
    } else if !body.is_empty() {
        body
    } else {
        dict.t("notes.tplBlank")
    };
    (name, brings)
}

/// Os modelos, numa grade de três. `back` põe o caminho de volta para a nota aberta.
fn templates<'a>(theme: Theme, dict: Dictionary, view: GameView<'_>, back: bool) -> Element<'a, Message> {
    let divine = view.game_name("Divine Orb", Some(NameKind::Items));
    let tiles: Vec<Element<'a, Message>> = NOTE_TEMPLATES
        .iter()
        .enumerate()
        .map(|(index, template)| {
            let (name, brings) = described(dict, template, &divine);
            button(
                column![
                    badge(theme, tool_icon(template.icon), 40.0, 20.0),
                    text(name).font(tk::body_font()).size(theme.fs(Fs::Md)),
                    text(brings).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
                ]
                .spacing(theme.px(8.0)),
            )
            .width(Length::Fill)
            .padding(theme.px(14.0))
            .on_press(Message::Create(index))
            .style(|_, status| {
                let touch = Touch::of(status);
                button::Style {
                    background: Some(Background::Color(widgets::veil(touch, 0.03))),
                    text_color: if touch.lit() { tk::EMBER } else { tk::TEXT },
                    border: Border {
                        color: if touch.lit() { tk::COPPER_DIM } else { tk::LINE },
                        width: 1.0,
                        radius: Radius::new(tk::RADIUS_SM),
                    },
                    ..Default::default()
                }
            })
            .into()
        })
        .collect();
    let columns = if theme.room() < 0.8 { 2 } else { 3 };
    let mut body = Column::new().spacing(theme.px(14.0));
    if back {
        body = body.push(icon_link(theme, Icon::ChevronLeft, dict.t("notes.back"), Some(Message::Menu)));
    }
    body = body
        .push(text(dict.t("notes.start")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE))
        .push(text(dict.t("notes.startSub")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::MUTED))
        .push(Space::new().height(theme.px(4.0)))
        .push(grid(theme, columns, tiles));
    sheet(theme, body)
}

/// Uma nota da lista: o ícone, o título e, quando ela tem objetivos, quantos estão feitos.
fn note_row<'a>(theme: Theme, dict: Dictionary, note: &Note, on: bool) -> Element<'a, Message> {
    let title = note.title_of();
    let title = if title.is_empty() { dict.t("tools.untitled") } else { widgets::ellipsis(&title, 26) };
    let mut line = Row::new()
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center)
        .push(widgets::glyph(theme, tool_icon(note.icon_of()), theme.px(18.0), if on { tk::EMBER } else { tk::COPPER_2 }))
        .push(container(text(title).font(tk::body_font()).size(theme.fs(Fs::Md))).width(Length::Fill));
    if !note.tasks.is_empty() {
        line = line.push(
            text(format!("{}/{}", note.done(), note.tasks.len()))
                .font(tk::body_font())
                .size(theme.fs(Fs::Xs))
                .color(if on { tk::TEXT_2 } else { tk::MUTED }),
        );
    }
    button(line)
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

/// Um objetivo: a caixa de marcar e o texto (feito, apagado e riscado); com o mouse em cima, a lixeira.
fn task_row<'a>(theme: Theme, dict: Dictionary, id: &str, label: &'a str, done: bool, lit: bool) -> Element<'a, Message> {
    let side = theme.px(20.0);
    let mark: Element<'a, Message> =
        if done { widgets::glyph(theme, Icon::Check, theme.px(13.0), tk::BG) } else { Space::new().into() };
    let check = button(container(mark).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .on_press(Message::ToggleTask(id.to_owned()))
        .style(move |_, status| button::Style {
            background: done.then_some(Background::Color(tk::OK)),
            border: Border {
                color: if Touch::of(status).lit() { tk::EMBER } else if done { tk::OK } else { tk::LINE_2 },
                width: 1.0,
                radius: Radius::new(theme.px(5.0)),
            },
            ..Default::default()
        });
    let words = rich_text([span::<(), _>(label)
        .font(tk::body_font())
        .size(theme.fs(Fs::Md))
        .color(if done { tk::MUTED } else { tk::TEXT })
        .strikethrough(done)])
    .width(Length::Fill);
    let mut line = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center).push(check).push(words);
    // A lixeira só com o mouse em cima; parada, um espaço do mesmo tamanho, para a linha não pular.
    line = if lit {
        line.push(widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::RemoveTask(id.to_owned()))))
    } else {
        line.push(Space::new().width(theme.px(36.0)).height(theme.px(36.0)))
    };
    mouse_area(container(line).padding(Padding::from([0.0, theme.px(4.0)])).style(move |_| container::Style {
        background: lit.then_some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
        border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    }))
    .on_enter(Message::HoverTask(id.to_owned()))
    .on_exit(Message::LeaveTask(id.to_owned()))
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

    /// Os modelos dizem o que trazem: os objetivos, o texto de partida ou que a nota vem vazia.
    #[test]
    fn cada_modelo_diz_o_que_traz() {
        let dict = Dictionary::new(gde_core::UiLang::PtBr);
        let por = |id: &str| NOTE_TEMPLATES.iter().find(|template| template.id == id).unwrap();
        let (nome, traz) = described(dict, por("league"), "Divine Orb");
        assert_eq!(nome, "Objetivos da liga");
        assert!(traz.starts_with("Completar a campanha · ") && traz.ends_with("Juntar 50 × Divine Orb"), "{traz}");
        assert_eq!(described(dict, por("farm"), "x").1, "Mapa, mecânica e o que vale guardar.");
        let (branco, vazio) = described(dict, por("blank"), "x");
        assert_eq!(branco, "Nota em branco");
        assert_eq!(vazio, dict.t("notes.tplBlank"));
    }

    /// O "Nova nota" mostra os modelos no lugar da nota aberta; escolher uma nota da lista volta para ela.
    #[test]
    fn nova_nota_troca_a_nota_pelos_modelos_e_volta() {
        let (mut config, mut desk, _mesa) = bancada("modelos");
        let mut state = State::default();
        state.update(Message::Create(1), ctx(&mut config, &mut desk, T0));
        let id = desk.tools.notes[0].id.clone();
        state.update(Message::Menu, ctx(&mut config, &mut desk, T0));
        assert!(state.menu);
        state.update(Message::Select(id), ctx(&mut config, &mut desk, T0));
        assert!(!state.menu, "abrir uma nota fecha os modelos");

        let tarefa = desk.tools.notes[0].tasks[0].id.clone();
        let outra = desk.tools.notes[0].tasks[1].id.clone();
        state.update(Message::HoverTask(outra.clone()), ctx(&mut config, &mut desk, T0));
        state.update(Message::LeaveTask(tarefa.clone()), ctx(&mut config, &mut desk, T0));
        assert_eq!(state.hover_task.as_deref(), Some(outra.as_str()), "o sair do vizinho chegou depois");
        state.update(Message::RemoveTask(outra), ctx(&mut config, &mut desk, T0));
        assert!(state.hover_task.is_none(), "o objetivo apagado não deixa a lixeira acesa");
        assert_eq!(desk.tools.notes[0].tasks.len(), 2);
    }
}
