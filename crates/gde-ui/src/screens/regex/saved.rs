//! Meus RegEx: o acesso rápido (o que aparece no menu do jogo, com o número de cada busca) e as demais.

use iced::widget::{column, container, row, scrollable, text_editor, Column, Row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use std::collections::HashSet;

use gde_core::config::{AppConfig, SavedString};
use gde_core::regex_tools::library::SearchIcon;
use gde_core::regex_tools::saved::{search_len, SavedFilter, MENU_ITEMS};

use super::{badge, count, gutter, new_id, say, star, Action, Desk, Scene};
use crate::overlays::quick;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

#[derive(Debug, Clone)]
pub enum Message {
    Query(String),
    /// Vazia = todas.
    Category(Category),
    Export,
    OpenImport,
    ImportText(text_editor::Action),
    Import,
    New,
    Edit(String),
    Name(String),
    CategoryText(String),
    Variants(text_editor::Action),
    Commit,
    /// Fecha o editor ou a caixa de importar, sem gravar.
    Cancel,
    Star(String),
    Copy(String),
    Show(String),
    Move { id: String, down: bool },
    /// O primeiro clique na lixeira só arma: o segundo apaga.
    AskDelete(String),
    Delete(String),
}

/// Uma opção da lista de categorias. O nome é o que aparece; vazia vale todas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Category {
    value: String,
    shown: String,
}

impl std::fmt::Display for Category {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.shown)
    }
}

/// O editor aberto.
#[derive(Debug, Default)]
struct Editor {
    /// Vazio = busca nova.
    id: String,
    name: String,
    category: String,
    variants: text_editor::Content,
}

#[derive(Debug, Default)]
pub struct State {
    filter: SavedFilter,
    editor: Option<Editor>,
    importing: Option<text_editor::Content>,
    /// As que mostram o texto da busca.
    shown: HashSet<String>,
    deleting: Option<String>,
}

type Reply = (Action, Option<String>);

const NOTHING: Reply = (Action::None, None);
const SAVE: Reply = (Action::Save, None);

impl State {
    /// O editor aberto na primeira busca, para a captura.
    pub fn demo(&mut self, config: &AppConfig) {
        if let Some(saved) = config.regex.saved.first() {
            self.edit(saved);
        }
    }

    fn edit(&mut self, saved: &SavedString) {
        self.importing = None;
        self.editor = Some(Editor {
            id: saved.id.clone(),
            name: saved.name.clone(),
            category: saved.category.clone(),
            variants: text_editor::Content::with_text(&saved.variants.join("\n")),
        });
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Reply {
        // Qualquer outra coisa desarma a lixeira.
        if !matches!(message, Message::Delete(_)) {
            self.deleting = None;
        }
        let regex = &mut desk.config.regex;
        match message {
            Message::Query(query) => self.filter.query = query,
            Message::Category(category) => self.filter.category = category.value,
            Message::Export => return (Action::Copy(regex.export()), None),
            Message::OpenImport => {
                self.editor = None;
                self.importing = Some(text_editor::Content::new());
            }
            Message::ImportText(action) => {
                if let Some(content) = &mut self.importing {
                    content.perform(action);
                }
            }
            Message::Import => {
                let Some(content) = &self.importing else { return NOTHING };
                return match regex.import(&content.text(), new_id) {
                    Some(n) => {
                        self.importing = None;
                        (Action::Save, Some(desk.dict.tp("regex.saved.imported", &[("n", &n.to_string())])))
                    }
                    // O texto fica: o jogador pode ter colado pela metade.
                    None => (Action::None, Some(desk.dict.t("regex.saved.importBad"))),
                };
            }
            Message::New => {
                self.importing = None;
                self.editor = Some(Editor::default());
            }
            Message::Edit(id) => {
                if let Some(saved) = regex.find(&id).cloned() {
                    self.edit(&saved);
                }
            }
            Message::Name(text) => {
                if let Some(editor) = &mut self.editor {
                    editor.name = text;
                }
            }
            Message::CategoryText(text) => {
                if let Some(editor) = &mut self.editor {
                    editor.category = text;
                }
            }
            Message::Variants(action) => {
                if let Some(editor) = &mut self.editor {
                    editor.variants.perform(action);
                }
            }
            Message::Commit => {
                let Some(editor) = &self.editor else { return NOTHING };
                let id = if editor.id.is_empty() { new_id() } else { editor.id.clone() };
                if regex.commit(id, &editor.name, &editor.category, &editor.variants.text()) {
                    self.editor = None;
                    self.forget_category(desk.config);
                    return SAVE;
                }
            }
            Message::Cancel => {
                self.editor = None;
                self.importing = None;
            }
            Message::Star(id) => {
                regex.toggle_fav(&id);
                return SAVE;
            }
            Message::Copy(id) => {
                let text = regex.find(&id).and_then(|saved| saved.variants.first()).cloned();
                if let Some(text) = text.filter(|text| !text.is_empty()) {
                    return (Action::Copy(text), None);
                }
            }
            Message::Show(id) => {
                if !self.shown.remove(&id) {
                    self.shown.insert(id);
                }
            }
            Message::Move { id, down } => {
                regex.move_fav(&id, down);
                return SAVE;
            }
            Message::AskDelete(id) => self.deleting = Some(id),
            Message::Delete(id) => {
                if self.deleting.take().as_deref() != Some(id.as_str()) {
                    return NOTHING;
                }
                regex.delete(&id);
                self.shown.remove(&id);
                // O editor da busca apagada a traria de volta ao gravar.
                if self.editor.as_ref().is_some_and(|editor| editor.id == id) {
                    self.editor = None;
                }
                self.forget_category(desk.config);
                return SAVE;
            }
        }
        NOTHING
    }

    /// A categoria filtrada deixou de existir: a lista ficaria vazia sem o jogador saber por quê.
    fn forget_category(&mut self, config: &AppConfig) {
        if !self.filter.category.is_empty() && !config.regex.categories().contains(&self.filter.category) {
            self.filter.category.clear();
        }
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, config, .. } = scene;
        let mut page = Column::new().spacing(theme.px(16.0)).push(self.toolbar(scene));
        if let Some(content) = &self.importing {
            page = page.push(self.import_box(scene, content));
        }
        if let Some(editor) = &self.editor {
            page = page.push(self.editor_box(scene, editor));
        }
        let lists = column![
            self.quick_section(scene, &config.regex.quick_list(&self.filter)),
            self.other_section(scene, &config.regex.other_list(&self.filter)),
        ]
        .spacing(theme.px(26.0));
        let lists = scrollable(container(lists).padding(Padding {
            right: theme.px(14.0),
            bottom: theme.px(24.0),
            ..Padding::ZERO
        }))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(widgets::slim_bar())
        .style(widgets::slim_rail);
        container(page.push(lists))
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: theme.px(20.0),
                right: gutter(theme) - theme.px(14.0),
                left: gutter(theme),
                ..Padding::ZERO
            })
            .into()
    }

    fn toolbar<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, config, .. } = scene;
        let all = Category { value: String::new(), shown: dict.t("regex.allCats") };
        let mut options = vec![all.clone()];
        options.extend(config.regex.categories().into_iter().map(|c| Category { value: c.clone(), shown: c }));
        let selected = options.iter().find(|c| c.value == self.filter.category).cloned().unwrap_or(all);
        let search =
            widgets::search_field(theme, &dict.t("regex.saved.filterLong"), &self.filter.query, Message::Query);
        let tool = |icon, key: &str, message| {
            widgets::action_btn(theme, icon, Some(dict.t(key)), Some(message))
        };
        let mut line = Row::new()
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center)
            .push(search)
            .push(widgets::select(theme, options, Some(selected), Message::Category));
        // Sem lugar para os nomes, exportar e importar viram ícone com dica.
        if theme.room() < 0.95 {
            line = line
                .push(widgets::tool(theme, Icon::Upload, tk::TEXT_2, dict.t("map.profile.export"), Some(Message::Export)))
                .push(widgets::tool(
                    theme,
                    Icon::Download,
                    tk::TEXT_2,
                    dict.t("map.profile.import"),
                    Some(Message::OpenImport),
                ));
        } else {
            line = line
                .push(tool(Icon::Upload, "map.profile.export", Message::Export))
                .push(tool(Icon::Download, "map.profile.import", Message::OpenImport));
        }
        container(line.push(tool(Icon::Plus, "regex.saved.new", Message::New)))
            .padding(Padding { right: theme.px(14.0), ..Padding::ZERO })
            .into()
    }

    fn import_box<'a>(&self, scene: Scene<'_>, content: &'a text_editor::Content) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let body = column![
            say(theme, dict.t("regex.saved.importPh"), Fs::Sm, tk::MUTED),
            widgets::area(theme, content, 110.0, Message::ImportText),
            actions(theme, dict.t("regex.saved.cancel"), dict.t("map.profile.import"), Some(Message::Import)),
        ]
        .spacing(theme.px(10.0));
        boxed(theme, body)
    }

    fn editor_box<'a>(&self, scene: Scene<'_>, editor: &'a Editor) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let named = |key: &str, field: Element<'a, Message>| {
            column![say(theme, dict.t(key), Fs::Sm, tk::MUTED), field].spacing(theme.px(6.0))
        };
        let name = widgets::field(theme, "", &editor.name, Message::Name).on_submit(Message::Commit);
        let category =
            widgets::field(theme, "", &editor.category, Message::CategoryText).on_submit(Message::Commit);
        // Cada linha é uma busca: cada uma tem o seu limite.
        let text = editor.variants.text();
        let counts = text
            .lines()
            .map(str::trim)
            .enumerate()
            .filter(|(_, line)| !line.is_empty())
            .fold(Row::new().spacing(theme.px(16.0)), |counts, (i, line)| {
                counts.push(
                    row![say(theme, format!("{}:", i + 1), Fs::Sm, tk::MUTED), count(theme, search_len(line))]
                        .spacing(theme.px(4.0)),
                )
            });
        let ready = !editor.name.trim().is_empty();
        let body = column![
            row![
                named("regex.saved.name", name.into()).width(Length::FillPortion(3)),
                named("regex.saved.category", category.into()).width(Length::FillPortion(2)),
            ]
            .spacing(theme.px(14.0)),
            named(
                "regex.saved.variants",
                widgets::area(theme, &editor.variants, 104.0, Message::Variants)
            ),
            row![
                container(counts.wrap()).width(Length::Fill),
                actions(
                    theme,
                    dict.t("regex.saved.cancel"),
                    dict.t("regex.saved.save"),
                    ready.then_some(Message::Commit)
                ),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(theme.px(12.0));
        boxed(theme, body)
    }

    // ───────────────── as listas ─────────────────

    fn quick_section<'a>(&self, scene: Scene<'_>, list: &[(usize, &SavedString)]) -> Element<'a, Message> {
        let Scene { theme, dict, config, .. } = scene;
        let hotkey = match config.hotkeys.regex_menu.as_str() {
            "" => "F6",
            key => key,
        };
        let total = config.regex.quick_list(&SavedFilter::default()).len();
        let mut section = Column::new()
            .spacing(theme.px(4.0))
            .push(section_head(theme, Icon::StarFull, dict.t("regex.quick.title"), items(scene, list.len())))
            .push(
                container(say(theme, dict.tp("regex.quick.sub", &[("key", hotkey)]), Fs::Sm, tk::MUTED))
                    .padding(Padding { bottom: theme.px(4.0), ..Padding::ZERO }),
            );
        if list.is_empty() {
            section = section.push(say(theme, dict.t("regex.quick.empty"), Fs::Md, tk::MUTED));
        }
        for (number, saved) in list {
            let step = |down: bool, can: bool| can.then(|| Message::Move { id: saved.id.clone(), down });
            let arrow = |icon, key: &str, message| widgets::tool(theme, icon, tk::TEXT_2, dict.t(key), message);
            let mut words = Column::new().push(say(theme, saved.name.clone(), Fs::Md, tk::TEXT));
            if saved.variants.len() > 1 {
                let n = saved.variants.len().to_string();
                words = words.push(say(theme, dict.tp("regex.quick.variants", &[("n", &n)]), Fs::Sm, tk::MUTED));
            }
            let line = row![
                key_cap(theme, *number),
                badge(theme, quick::icon(SearchIcon::for_name(&saved.name)), 36.0),
                words.width(Length::Fill),
                arrow(Icon::ChevronUp, "regex.quick.up", step(false, *number > 1)),
                arrow(Icon::ChevronDown, "regex.quick.down", step(true, *number < total)),
                self.tools(scene, saved, false),
            ];
            section = section.push(self.entry(theme, saved, line));
        }
        section.into()
    }

    fn other_section<'a>(&self, scene: Scene<'_>, list: &[&SavedString]) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let mut section = Column::new().spacing(theme.px(4.0)).push(section_head(
            theme,
            Icon::Layers,
            dict.t("regex.others.title"),
            items(scene, list.len()),
        ));
        if list.is_empty() {
            section = section.push(say(theme, dict.t("regex.saved.empty"), Fs::Md, tk::MUTED));
        }
        for saved in list {
            let mut words = Row::new()
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center)
                .push(say(theme, saved.name.clone(), Fs::Md, tk::TEXT));
            if !saved.category.is_empty() {
                words = words.push(widgets::chip(theme, saved.category.clone()));
            }
            let line = row![
                badge(theme, Icon::Bookmark, 36.0),
                container(words.wrap()).width(Length::Fill),
                self.tools(scene, saved, true),
            ];
            section = section.push(self.entry(theme, saved, line));
        }
        section.into()
    }

    /// A linha de uma busca e, aberta, o texto de cada variação.
    fn entry<'a>(&self, theme: Theme, saved: &SavedString, line: Row<'a, Message>) -> Element<'a, Message> {
        let mut body = Column::new()
            .spacing(theme.px(6.0))
            .push(line.spacing(theme.px(12.0)).align_y(Alignment::Center));
        if self.shown.contains(&saved.id) {
            for variant in &saved.variants {
                body = body.push(widgets::code_box(theme, Some(variant), String::new()));
            }
        }
        container(body)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(7.0), theme.px(10.0)]))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::with_alpha(tk::PANEL, 0.6))),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
                ..Default::default()
            })
            .into()
    }

    /// Mostrar o texto, favoritar, copiar, editar e (nas demais) excluir.
    fn tools<'a>(&self, scene: Scene<'_>, saved: &SavedString, deletes: bool) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let id = || saved.id.clone();
        if deletes && self.deleting.as_ref() == Some(&saved.id) {
            return row![
                widgets::small_btn(theme, dict.t("regex.saved.cancel"), Message::Cancel, false),
                widgets::small_btn(theme, dict.t("regex.delete"), Message::Delete(id()), true),
            ]
            .spacing(theme.px(8.0))
            .into();
        }
        let shown = self.shown.contains(&saved.id);
        let has_text = saved.variants.first().is_some_and(|variant| !variant.is_empty());
        let tint = |on: bool| if on { tk::COPPER_2 } else { tk::TEXT_2 };
        let mut tools = row![
            widgets::tool(theme, Icon::Code, tint(shown), dict.t("regex.showRx"), Some(Message::Show(id()))),
            star(theme, saved.fav == Some(true), dict.t("regex.saved.fav"), Message::Star(id())),
            widgets::tool(
                theme,
                Icon::Copy,
                tk::TEXT_2,
                dict.t("regex.copy"),
                has_text.then(|| Message::Copy(id()))
            ),
            widgets::tool(theme, Icon::Edit, tk::TEXT_2, dict.t("regex.saved.edit"), Some(Message::Edit(id()))),
        ];
        if deletes {
            let delete = Some(Message::AskDelete(id()));
            tools = tools.push(widgets::tool(theme, Icon::Trash, tk::TEXT_2, dict.t("regex.delete"), delete));
        }
        tools.into()
    }
}

// ───────────────────────── pedaços ─────────────────────────

fn items(scene: Scene<'_>, n: usize) -> String {
    scene.dict.tp("regex.items", &[("n", &n.to_string())])
}

/// O título de uma lista, com quantas há e o fio até a borda.
fn section_head<'a>(theme: Theme, icon: Icon, title: String, total: String) -> Element<'a, Message> {
    row![
        widgets::glyph(theme, icon, theme.px(20.0), tk::COPPER_2),
        iced::widget::text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
        say(theme, total, Fs::Sm, tk::MUTED),
        widgets::hairline(tk::LINE),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center)
    .into()
}

/// A tecla da busca no menu do jogo. Da décima em diante não há tecla.
fn key_cap<'a>(theme: Theme, number: usize) -> Element<'a, Message> {
    let on = number <= MENU_ITEMS;
    let face = if on { number.to_string() } else { "·".to_owned() };
    let side = theme.px(34.0);
    container(say(theme, face, Fs::Md, if on { tk::FORGE_TEXT } else { tk::MUTED }))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(if on {
                tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
            } else {
                Background::Color(tk::PANEL)
            }),
            border: Border {
                color: if on { tk::COPPER_DIM } else { tk::LINE },
                width: 1.0,
                radius: tk::RADIUS_SM.into(),
            },
            ..Default::default()
        })
        .into()
}

/// Cancelar e confirmar, encostados à direita.
fn actions<'a>(theme: Theme, cancel: String, confirm: String, message: Option<Message>) -> Element<'a, Message> {
    row![
        Space::new().width(Length::Fill),
        widgets::small_btn(theme, cancel, Message::Cancel, false),
        widgets::small_btn_maybe(theme, confirm, message, true),
    ]
    .spacing(theme.px(10.0))
    .into()
}

/// A caixa do editor e da importação.
fn boxed<'a>(theme: Theme, content: Column<'a, Message>) -> Element<'a, Message> {
    let card = container(content)
        .width(Length::Fill)
        .padding(theme.px(18.0))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        });
    container(card).padding(Padding { right: theme.px(14.0), ..Padding::ZERO }).into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::{config, dict};
    use super::*;

    use std::time::Instant;

    fn faz(tela: &mut State, cfg: &mut AppConfig, message: Message) -> Reply {
        tela.update(message, &mut Desk { config: cfg, dict: dict(), now: Instant::now() })
    }

    fn digita(texto: &str) -> text_editor::Action {
        text_editor::Action::Edit(text_editor::Edit::Paste(std::sync::Arc::new(texto.to_owned())))
    }

    /// A lixeira precisa de dois cliques, na mesma busca, um atrás do outro.
    #[test]
    fn excluir_pede_dois_cliques() {
        let (mut tela, mut cfg) = (State::default(), config());
        let (a, b) = (cfg.regex.saved[0].id.clone(), cfg.regex.saved[1].id.clone());
        let antes = cfg.regex.saved.len();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Delete(a.clone())), NOTHING, "sem armar não apaga");
        faz(&mut tela, &mut cfg, Message::AskDelete(a.clone()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Delete(b)), NOTHING, "armada em outra");
        faz(&mut tela, &mut cfg, Message::AskDelete(a.clone()));
        faz(&mut tela, &mut cfg, Message::Query("x".into()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Delete(a.clone())), NOTHING, "outra coisa desarma");
        assert_eq!(cfg.regex.saved.len(), antes);
        faz(&mut tela, &mut cfg, Message::AskDelete(a.clone()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Delete(a.clone())), SAVE);
        assert!(cfg.regex.find(&a).is_none());
    }

    /// Apagar a busca que está no editor fecha o editor: gravá-lo a traria de volta.
    #[test]
    fn apagar_a_que_esta_no_editor_fecha_o_editor() {
        let (mut tela, mut cfg) = (State::default(), config());
        let id = cfg.regex.saved[0].id.clone();
        faz(&mut tela, &mut cfg, Message::Edit(id.clone()));
        faz(&mut tela, &mut cfg, Message::AskDelete(id.clone()));
        faz(&mut tela, &mut cfg, Message::Delete(id));
        assert!(tela.editor.is_none());
    }

    #[test]
    fn criar_e_editar_uma_busca() {
        let (mut tela, mut cfg) = (State::default(), config());
        let antes = cfg.regex.saved.len();
        faz(&mut tela, &mut cfg, Message::New);
        assert_eq!(faz(&mut tela, &mut cfg, Message::Commit), NOTHING, "sem nome não grava");
        assert!(tela.editor.is_some(), "e o editor continua aberto");
        faz(&mut tela, &mut cfg, Message::Name("Minha".into()));
        faz(&mut tela, &mut cfg, Message::CategoryText("Cat".into()));
        faz(&mut tela, &mut cfg, Message::Variants(digita("\"um\"\n\n  \"dois\"  ")));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Commit), SAVE);
        assert!(tela.editor.is_none());
        assert_eq!(cfg.regex.saved.len(), antes + 1);
        let nova = cfg.regex.saved[0].clone();
        assert_eq!((nova.name.as_str(), nova.category.as_str()), ("Minha", "Cat"));
        assert_eq!(nova.variants, ["\"um\"", "\"dois\""]);

        faz(&mut tela, &mut cfg, Message::Edit(nova.id.clone()));
        assert_eq!(tela.editor.as_ref().unwrap().variants.text().trim_end(), "\"um\"\n\"dois\"");
        faz(&mut tela, &mut cfg, Message::Name("Outra".into()));
        faz(&mut tela, &mut cfg, Message::Commit);
        assert_eq!(cfg.regex.saved.len(), antes + 1, "editar não cria");
        assert_eq!(cfg.regex.find(&nova.id).unwrap().name, "Outra");
    }

    #[test]
    fn cancelar_nao_grava_nada() {
        let (mut tela, mut cfg) = (State::default(), config());
        let antes = cfg.clone();
        faz(&mut tela, &mut cfg, Message::New);
        faz(&mut tela, &mut cfg, Message::Name("x".into()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Cancel), NOTHING);
        assert!(tela.editor.is_none());
        assert_eq!(cfg, antes);
    }

    #[test]
    fn exportar_copia_e_importar_traz() {
        let (mut tela, mut cfg) = (State::default(), config());
        let (Action::Copy(texto), None) = faz(&mut tela, &mut cfg, Message::Export) else { panic!("copia") };
        let antes = cfg.regex.saved.len();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Import), NOTHING, "sem a caixa aberta não há o que importar");
        faz(&mut tela, &mut cfg, Message::OpenImport);
        faz(&mut tela, &mut cfg, Message::ImportText(digita("lixo")));
        let (acao, aviso) = faz(&mut tela, &mut cfg, Message::Import);
        assert_eq!((acao, aviso), (Action::None, Some(dict().t("regex.saved.importBad"))));
        assert!(tela.importing.is_some(), "o texto fica para ser consertado");

        faz(&mut tela, &mut cfg, Message::OpenImport);
        faz(&mut tela, &mut cfg, Message::ImportText(digita(&texto)));
        let (acao, aviso) = faz(&mut tela, &mut cfg, Message::Import);
        assert_eq!(acao, Action::Save);
        assert!(aviso.unwrap().contains(&antes.to_string()));
        assert_eq!(cfg.regex.saved.len(), antes * 2);
        assert!(tela.importing.is_none());
    }

    /// Só uma caixa aberta por vez: as duas juntas tomariam a tela.
    #[test]
    fn so_uma_caixa_aberta_por_vez() {
        let (mut tela, mut cfg) = (State::default(), config());
        let id = cfg.regex.saved[0].id.clone();
        faz(&mut tela, &mut cfg, Message::OpenImport);
        faz(&mut tela, &mut cfg, Message::Edit(id));
        assert!(tela.importing.is_none() && tela.editor.is_some());
        faz(&mut tela, &mut cfg, Message::OpenImport);
        assert!(tela.importing.is_some() && tela.editor.is_none());
        faz(&mut tela, &mut cfg, Message::New);
        assert!(tela.importing.is_none() && tela.editor.is_some());
    }

    #[test]
    fn estrela_ordem_e_copia() {
        let (mut tela, mut cfg) = (State::default(), config());
        let ids: Vec<String> = cfg.regex.saved.iter().map(|s| s.id.clone()).collect();
        for id in &ids[..2] {
            assert_eq!(faz(&mut tela, &mut cfg, Message::Star(id.clone())), SAVE);
        }
        faz(&mut tela, &mut cfg, Message::Move { id: ids[1].clone(), down: false });
        assert_eq!(cfg.regex.quick_list(&SavedFilter::default())[0].1.id, ids[1]);
        let (acao, _) = faz(&mut tela, &mut cfg, Message::Copy(ids[2].clone()));
        assert_eq!(acao, Action::Copy("\"to maximum life\"".into()));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Copy("x".into())), NOTHING);
    }

    /// A categoria filtrada sumiu: a lista ficaria vazia sem o jogador saber por quê.
    #[test]
    fn a_categoria_que_sumiu_sai_do_filtro() {
        let (mut tela, mut cfg) = (State::default(), config());
        cfg.regex.saved.truncate(1);
        let id = cfg.regex.saved[0].id.clone();
        let cat = cfg.regex.saved[0].category.clone();
        faz(&mut tela, &mut cfg, Message::Category(Category { value: cat.clone(), shown: cat }));
        faz(&mut tela, &mut cfg, Message::Edit(id));
        faz(&mut tela, &mut cfg, Message::CategoryText("Nova".into()));
        faz(&mut tela, &mut cfg, Message::Commit);
        assert!(tela.filter.category.is_empty());
        assert_eq!(cfg.regex.other_list(&tela.filter).len(), 1);
    }
}
