//! Biblioteca: buscas prontas para a campanha, com o que cada uma procura ao lado.

use iced::widget::{button, column, container, row, scrollable, Column, Row};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameNames;
use gde_core::regex_tools::library::{library_entry, LibraryEntry, Section, REGEX_LIBRARY};
use gde_core::regex_tools::saved as regex_saved;
use gde_core::regex_tools::VendorSelection;

use super::{badge, count, gutter, label, new_id, say, side_panel, star, upright, Action, Desk, Scene};
use crate::overlays::quick;
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon};

/// O que a lista mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Filter {
    /// As que o jogador marcou, na ordem do menu do jogo.
    Favs,
    #[default]
    All,
    Essentials,
    Class,
}

impl Filter {
    const ALL: [Self; 4] = [Self::Favs, Self::All, Self::Essentials, Self::Class];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Favs => "regex.libf.favs",
            Self::All => "regex.libf.all",
            Self::Essentials => "regex.libf.essentials",
            Self::Class => "regex.libf.class",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Show(Filter),
    Query(String),
    Open(&'static str),
    Star(&'static str),
    Copy(&'static str),
    Customize(&'static str),
}

/// O que a vista devolve.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Action(Action),
    /// Guardou uma busca como favorita.
    Starred,
    /// Abra o gerador com estes critérios.
    Customize(VendorSelection),
}

#[derive(Debug, Default)]
pub struct State {
    /// `None` até a vista ser aberta: aí ela começa nas favoritas, se houver, como o menu do jogo.
    filter: Option<Filter>,
    query: String,
    open: Option<&'static str>,
}

/// As buscas que passam pelo filtro, já na ordem da tela.
fn listed(config: &AppConfig, filter: Filter, query: &str) -> Vec<&'static LibraryEntry> {
    let names = config.ui.game_names;
    let query = query.trim().to_lowercase();
    let mut list: Vec<(&'static LibraryEntry, String)> = REGEX_LIBRARY
        .iter()
        .map(|entry| (entry, entry.text()))
        .filter(|(entry, text)| match filter {
            Filter::All => true,
            Filter::Favs => config.regex.fav_place(text).is_some(),
            Filter::Essentials => entry.section == Section::Essentials,
            Filter::Class => entry.section == Section::Class,
        })
        .filter(|(entry, text)| {
            [entry.name(names), entry.about(names), text].iter().any(|t| t.to_lowercase().contains(&query))
        })
        .collect();
    if filter == Filter::Favs {
        list.sort_by_key(|(_, text)| config.regex.fav_place(text));
    }
    list.into_iter().map(|(entry, _)| entry).collect()
}

impl State {
    /// A vista vai aparecer.
    pub fn opened(&mut self, config: &AppConfig) {
        if self.filter.is_none() {
            let any = REGEX_LIBRARY.iter().any(|entry| config.regex.fav_place(&entry.text()).is_some());
            self.filter = Some(if any { Filter::Favs } else { Filter::All });
        }
    }

    fn filter(&self) -> Filter {
        self.filter.unwrap_or_default()
    }

    /// A busca do painel da direita: a escolhida, ou a primeira da lista.
    fn current(&self, list: &[&'static LibraryEntry]) -> Option<&'static LibraryEntry> {
        list.iter().find(|entry| Some(entry.id) == self.open).or(list.first()).copied()
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Outcome {
        let action = match message {
            Message::Show(filter) => {
                self.filter = Some(filter);
                self.open = None;
                Action::None
            }
            Message::Query(query) => {
                self.query = query;
                Action::None
            }
            Message::Open(id) => {
                self.open = Some(id);
                Action::None
            }
            Message::Copy(id) => library_entry(id).map_or(Action::None, |entry| Action::Copy(entry.text())),
            Message::Customize(id) => match library_entry(id) {
                Some(entry) => return Outcome::Customize(entry.selection()),
                None => Action::None,
            },
            Message::Star(id) => {
                let Some(entry) = library_entry(id) else { return Outcome::Action(Action::None) };
                let text = entry.text();
                if desk.config.regex.fav_place(&text).is_some() {
                    // Tira das favoritas, e a busca continua em Meus RegEx.
                    desk.config.regex.unfav_text(&text);
                    return Outcome::Action(Action::Save);
                }
                let name = entry.name(desk.config.ui.game_names);
                desk.config.regex.add(new_id(), name, &desk.dict.t("regex.tab.library"), &text, true);
                return Outcome::Starred;
            }
        };
        Outcome::Action(action)
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config } = scene;
        let filter = self.filter();
        let list = listed(config, filter, &self.query);
        let current = self.current(&list);

        let filters = Filter::ALL.iter().map(|f| (dict.t(f.label_key()), Message::Show(*f))).collect();
        let selected = Filter::ALL.iter().position(|f| *f == filter);
        let top = row![
            widgets::segmented(theme, pace, 430.0, filters, selected),
            widgets::search_field(theme, &dict.t("regex.lib.filter"), &self.query, Message::Query),
        ]
        .spacing(theme.px(18.0))
        .align_y(Alignment::Center);

        let lines: Element<'a, Message> = if list.is_empty() {
            container(say(theme, dict.t("regex.noMatch"), Fs::Md, tk::MUTED)).padding(theme.px(12.0)).into()
        } else {
            list.iter()
                .fold(Column::new().spacing(theme.px(2.0)), |lines, entry| {
                    lines.push(line(scene, entry, Some(entry.id) == current.map(|entry| entry.id)))
                })
                .into()
        };
        let lines = scrollable(container(lines).padding(Padding { right: theme.px(14.0), ..Padding::ZERO }))
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail);
        let total = dict.tp("regex.lib.count", &[("n", &list.len().to_string())]);
        let left = container(
            column![top, lines, say(theme, total, Fs::Sm, tk::MUTED)].spacing(theme.px(14.0)),
        )
        .width(Length::Fill)
        .padding(Padding {
            top: theme.px(20.0),
            right: theme.px(20.0),
            bottom: theme.px(14.0),
            left: gutter(theme),
        });
        let mut page = row![left].height(Length::Fill);
        if let Some(entry) = current {
            let width = 320.0 + 80.0 * ((theme.room() - 0.7) / 0.3).clamp(0.0, 1.0);
            page = page.push(upright()).push(side_panel(theme, width, detail(scene, entry)));
        }
        page.into()
    }
}

/// Uma busca na lista.
fn line<'a>(scene: Scene<'_>, entry: &'static LibraryEntry, open: bool) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let names = config.ui.game_names;
    let fav = config.regex.fav_place(&entry.text()).is_some();
    let face = row![
        badge(theme, quick::icon(entry.icon), 38.0),
        say(theme, entry.name(names), Fs::Md, if open { tk::TITLE } else { tk::TEXT }).width(Length::Fill),
        star(theme, fav, dict.t("regex.lib.save"), Message::Star(entry.id)),
        widgets::tool(theme, Icon::Copy, tk::TEXT_2, dict.t("regex.copy"), Some(Message::Copy(entry.id))),
    ]
    .spacing(theme.px(14.0))
    .align_y(Alignment::Center);
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .on_press(Message::Open(entry.id))
        .style(move |_, status| button::Style {
            background: Some(if open {
                tk::here()
            } else {
                Background::Color(widgets::veil(widgets::Touch::of(status), 0.03))
            }),
            border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O que a busca procura, o texto dela e o que fazer com ela.
fn detail<'a>(scene: Scene<'_>, entry: &'static LibraryEntry) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let names: GameNames = config.ui.game_names;
    let text = entry.text();
    let fav = config.regex.fav_place(&text).is_some();
    let section = match entry.section {
        Section::Essentials => "regex.libf.essentials",
        Section::Class => "regex.libf.class",
    };
    let head = row![
        badge(theme, quick::icon(entry.icon), 48.0),
        column![
            iced::widget::text(entry.name(names))
                .font(tk::title_font())
                .size(theme.fs(Fs::Lg))
                .line_height(1.2)
                .color(tk::TITLE),
            say(theme, dict.t(section), Fs::Sm, tk::MUTED),
        ]
        .width(Length::Fill),
        star(theme, fav, dict.t("regex.lib.save"), Message::Star(entry.id)),
    ]
    .spacing(theme.px(14.0))
    .align_y(Alignment::Center);

    let sel = entry.selection();
    let classes: Vec<_> = sel.picked_classes().into_iter().map(|option| option.name(names)).collect();
    let classes = if classes.is_empty() { dict.t("regex.anyEquip") } else { classes.join(", ") };
    let mut mods: Vec<String> =
        sel.picked_options().into_iter().map(|(_, option)| option.name(names).to_owned()).collect();
    if entry.moves {
        mods.insert(0, dict.t("regex.lib.moveAny"));
    }
    let mut facts = Column::new()
        .spacing(theme.px(8.0))
        .push(say(theme, entry.about(names), Fs::Md, tk::TEXT_2))
        .push(label(theme, &dict.t("regex.lib.equip")))
        .push(say(theme, classes, Fs::Md, tk::TEXT));
    if !mods.is_empty() {
        facts = facts.push(label(theme, &dict.t("regex.lib.mods")));
    }
    for name in mods {
        facts = facts.push(
            row![
                widgets::glyph(theme, Icon::Check, theme.px(14.0), tk::COPPER),
                say(theme, name, Fs::Md, tk::TEXT).width(Length::Fill),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center),
        );
    }
    let facts = scrollable(container(facts).padding(Padding { right: theme.px(8.0), ..Padding::ZERO }))
        .width(Length::Fill)
        .height(Length::Fill)
        .direction(widgets::slim_bar())
        .style(widgets::slim_rail);

    let hotkey = match config.hotkeys.regex_menu.as_str() {
        "" => "F6",
        key => key,
    };
    let (key, icon, tint) = if fav {
        ("regex.lib.f6", Icon::StarFull, tk::EDGE)
    } else {
        ("regex.lib.f6off", Icon::Star, tk::MUTED)
    };
    let menu: Row<'a, Message> = row![
        widgets::glyph(theme, icon, theme.px(15.0), tint),
        say(theme, dict.tp(key, &[("key", hotkey)]), Fs::Sm, tint),
    ]
    .spacing(theme.px(8.0))
    .align_y(Alignment::Center);

    column![
        head,
        facts,
        row![
            container(label(theme, "Regex")).width(Length::Fill),
            count(theme, regex_saved::search_len(&text)),
        ]
        .align_y(Alignment::Center),
        widgets::code_box(theme, Some(&text), String::new()),
        widgets::wide_btn(theme, Icon::Copy, dict.t("regex.copy"), Some(Message::Copy(entry.id)), true),
        widgets::wide_btn(
            theme,
            Icon::Edit,
            dict.t("regex.lib.customize"),
            Some(Message::Customize(entry.id)),
            false,
        ),
        menu,
    ]
    .spacing(theme.px(12.0))
    .into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::{config, dict};
    use super::*;

    use std::time::Instant;

    fn faz(tela: &mut State, cfg: &mut AppConfig, message: Message) -> Outcome {
        tela.update(message, &mut Desk { config: cfg, dict: dict(), now: Instant::now() })
    }

    fn ids(cfg: &AppConfig, filtro: Filter, busca: &str) -> Vec<&'static str> {
        listed(cfg, filtro, busca).into_iter().map(|entry| entry.id).collect()
    }

    /// Sem favoritas, abre em "Todos"; com favoritas, nelas. E só na primeira vez.
    #[test]
    fn abre_nas_favoritas_se_houver() {
        let mut cfg = config();
        let mut tela = State::default();
        tela.opened(&cfg);
        assert_eq!(tela.filter(), Filter::All);

        let mut outra = State::default();
        faz(&mut tela, &mut cfg, Message::Star("lib-bow"));
        outra.opened(&cfg);
        assert_eq!(outra.filter(), Filter::Favs);
        faz(&mut outra, &mut cfg, Message::Show(Filter::Class));
        outra.opened(&cfg);
        assert_eq!(outra.filter(), Filter::Class, "o que o jogador escolheu fica");
    }

    #[test]
    fn a_estrela_guarda_e_tira_sem_apagar() {
        let mut cfg = config();
        let mut tela = State::default();
        let antes = cfg.regex.saved.len();
        assert_eq!(faz(&mut tela, &mut cfg, Message::Star("lib-bow")), Outcome::Starred);
        assert_eq!(cfg.regex.saved.len(), antes + 1);
        let nova = &cfg.regex.saved[0];
        assert_eq!((nova.category.as_str(), nova.fav), ("Biblioteca", Some(true)));
        assert_eq!(ids(&cfg, Filter::Favs, ""), ["lib-bow"]);

        assert_eq!(faz(&mut tela, &mut cfg, Message::Star("lib-bow")), Outcome::Action(Action::Save));
        assert!(ids(&cfg, Filter::Favs, "").is_empty());
        assert_eq!(cfg.regex.saved.len(), antes + 1, "continua em Meus RegEx");
    }

    /// As favoritas aparecem na ordem do menu do jogo, que é a ordem de Meus RegEx.
    #[test]
    fn as_favoritas_seguem_a_ordem_do_menu() {
        let mut cfg = config();
        let mut tela = State::default();
        for id in ["lib-bow", "lib-life", "lib-wand"] {
            faz(&mut tela, &mut cfg, Message::Star(id));
        }
        assert_eq!(ids(&cfg, Filter::Favs, ""), ["lib-wand", "lib-life", "lib-bow"], "a nova entra no começo");
    }

    #[test]
    fn filtrar_por_parte_e_por_texto() {
        let cfg = config();
        assert_eq!(ids(&cfg, Filter::All, "").len(), 28);
        assert_eq!(ids(&cfg, Filter::Essentials, "").len(), 9);
        assert_eq!(ids(&cfg, Filter::Class, "").len(), 19);
        assert_eq!(ids(&cfg, Filter::All, " S: BOW "), ["lib-bow"], "acha pelo texto da busca");
        assert!(ids(&cfg, Filter::All, "nada disso").is_empty());
    }

    #[test]
    fn o_painel_mostra_a_escolhida_ou_a_primeira() {
        let cfg = config();
        let mut tela = State::default();
        let lista = listed(&cfg, Filter::All, "");
        assert_eq!(tela.current(&lista).unwrap().id, "lib-ms");
        tela.open = Some("lib-bow");
        assert_eq!(tela.current(&lista).unwrap().id, "lib-bow");
        let essenciais = listed(&cfg, Filter::Essentials, "");
        assert_eq!(tela.current(&essenciais).unwrap().id, "lib-ms", "a escolhida não está nesta lista");
        assert!(tela.current(&[]).is_none());
    }

    #[test]
    fn copiar_e_personalizar_sao_pedidos() {
        let mut cfg = config();
        let mut tela = State::default();
        assert_eq!(
            faz(&mut tela, &mut cfg, Message::Copy("lib-life")),
            Outcome::Action(Action::Copy("\"to maximum life\"".into()))
        );
        let Outcome::Customize(sel) = faz(&mut tela, &mut cfg, Message::Customize("lib-wand")) else {
            panic!("abre o gerador")
        };
        assert!(sel.has_class("wands"));
        assert_eq!(faz(&mut tela, &mut cfg, Message::Copy("x")), Outcome::Action(Action::None));
    }
}
