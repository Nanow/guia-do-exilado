//! Meus critérios: o que o jogador quer evitar, o que procura, e o catálogo inteiro.

use iced::widget::{button, column, container, row, text, Column, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::data::MapModType;
use gde_core::maps::profiles::{self as map_profiles, Entry, Kind};
use gde_core::Dictionary;

use super::{
    fold_btn, kind_head, page, profile_select, rate, say, two, Action, Desk, Message as Root, Scene,
};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quantos modificadores a lista de "Adicionar" mostra de uma vez.
const PICKS: usize = 80;
/// A altura da lista de "Adicionar", em pixels do desenho.
const PICKER: f32 = 260.0;

const KINDS: [MapModType; 6] = [
    MapModType::Props,
    MapModType::Player,
    MapModType::Monsters,
    MapModType::Bosses,
    MapModType::Area,
    MapModType::Abyss,
];

fn kind_key(kind: MapModType) -> &'static str {
    match kind {
        MapModType::Props => "map.type.props",
        MapModType::Player => "map.type.player",
        MapModType::Monsters => "map.type.monsters",
        MapModType::Bosses => "map.type.bosses",
        MapModType::Area => "map.type.area",
        MapModType::Abyss => "map.type.abyss",
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Skull(String, i64),
    Star(String, i64),
    Remove(Kind, String),
    /// O mínimo de uma propriedade do waystone, como foi digitado.
    Min(String, String),
    /// Abre e fecha a lista de "Adicionar" de um lado.
    Picker(Kind),
    Pick(Kind, String),
    PickQuery(String),
    Catalog,
    Filter(String),
    Only(Option<MapModType>),
    Legacy(bool),
    Hide(String, bool),
}

#[derive(Debug, Default)]
pub struct State {
    /// Qual lado está recebendo um modificador.
    adding: Option<Kind>,
    query: String,
    catalog: bool,
    filter: String,
    only: Option<MapModType>,
    legacy: bool,
}

impl State {
    pub fn demo(&mut self, picker: bool) {
        self.catalog = !picker;
        self.adding = picker.then_some(Kind::Farm);
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Action {
        let cfg = &mut desk.config.map_info;
        match message {
            Message::Skull(id, level) => map_profiles::click_skull(cfg, &id, level),
            Message::Star(id, level) => map_profiles::click_star(cfg, &id, level),
            // Tirar da lista é zerar a nota, e não apagá-la: apagada, voltaria a de fábrica.
            Message::Remove(Kind::Risk, id) => drop(cfg.ranks.insert(id, 0)),
            Message::Remove(Kind::Farm, id) => drop(cfg.interest.insert(id, 0)),
            Message::Min(prop, typed) => {
                let digits: String = typed.chars().filter(char::is_ascii_digit).take(3).collect();
                map_profiles::set_min(cfg, &prop, digits.parse().unwrap_or(0));
            }
            Message::Pick(kind, id) => {
                match kind {
                    Kind::Risk => map_profiles::click_skull(cfg, &id, 1),
                    Kind::Farm => map_profiles::click_star(cfg, &id, 1),
                }
                self.query.clear();
            }
            Message::Hide(id, hidden) => map_profiles::set_hidden(cfg, &id, hidden),
            Message::Picker(kind) => {
                self.adding = if self.adding == Some(kind) { None } else { Some(kind) };
                self.query.clear();
                return Action::None;
            }
            Message::PickQuery(query) => {
                self.query = query;
                return Action::None;
            }
            Message::Catalog => {
                self.catalog = !self.catalog;
                return Action::None;
            }
            Message::Filter(filter) => {
                self.filter = filter;
                return Action::None;
            }
            Message::Only(only) => {
                self.only = only;
                return Action::None;
            }
            Message::Legacy(on) => {
                self.legacy = on;
                return Action::None;
            }
        }
        Action::Save
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let Scene { theme, dict, config, view, .. } = scene;
        let catalog = map_profiles::catalog(view, &config.map_info, self.legacy);

        let mut body = Column::new()
            .spacing(theme.px(26.0))
            .push(say(theme, dict.t("mp.crit.sub"), Fs::Md, tk::MUTED))
            .push(two(theme, self.side(scene, &catalog, Kind::Risk), self.side(scene, &catalog, Kind::Farm)))
            .push(say(theme, dict.t("mp.crit.neutral"), Fs::Sm, tk::MUTED))
            .push(fold_btn(
                theme,
                Icon::Sliders,
                dict.t("mp.crit.catalog"),
                self.catalog,
                Root::Criteria(Message::Catalog),
            ));
        if self.catalog {
            body = body.push(self.catalog(scene, &catalog));
        }
        page(theme, body, 1180.0)
    }

    /// Um lado: o título, o perfil ativo, a lista de "Adicionar" se estiver aberta e o que já foi marcado.
    fn side<'a>(&'a self, scene: Scene<'a>, catalog: &[Entry<'_>], kind: Kind) -> Element<'a, Root> {
        let Scene { theme, dict, .. } = scene;
        let (title, none) = match kind {
            Kind::Risk => ("mp.crit.danger", "mp.crit.none.danger"),
            Kind::Farm => ("mp.crit.want", "mp.crit.none.want"),
        };
        let open = self.adding == Some(kind);
        let add = widgets::tool(
            theme,
            if open { Icon::Minus } else { Icon::Plus },
            tk::COPPER_2,
            dict.t("mp.add"),
            Some(Root::Criteria(Message::Picker(kind))),
        );
        let mut side = Column::new()
            .spacing(theme.px(12.0))
            .push(kind_head(theme, kind, dict.t(title), add))
            .push(profile_select(scene, kind));
        if open {
            side = side.push(self.picker(scene, catalog, kind));
        }
        let marked = match kind {
            Kind::Risk => map_profiles::dangers(catalog),
            Kind::Farm => map_profiles::wanted(catalog),
        };
        if marked.is_empty() {
            return side.push(say(theme, dict.t(none), Fs::Md, tk::MUTED)).into();
        }
        let rows = marked.into_iter().fold(Column::new(), |rows, entry| {
            rows.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(marked_row(scene, entry, kind))
        });
        side.push(rows).into()
    }

    fn picker<'a>(&'a self, scene: Scene<'a>, catalog: &[Entry<'_>], kind: Kind) -> Element<'a, Root> {
        let Scene { theme, dict, .. } = scene;
        let search = widgets::search_field(theme, &dict.t("mp.pick.search"), &self.query, |query| {
            Root::Criteria(Message::PickQuery(query))
        });
        let free = |entry: &&Entry<'_>| match kind {
            Kind::Risk => entry.prop.is_none() && entry.skulls == 0,
            Kind::Farm => entry.stars == 0,
        };
        let found: Vec<&Entry<'_>> =
            catalog.iter().filter(free).filter(|entry| entry.matches(&self.query)).take(PICKS).collect();
        let list: Element<'a, Root> = if found.is_empty() {
            say(theme, dict.t("mp.pick.none"), Fs::Md, tk::MUTED).into()
        } else {
            let rows = found.into_iter().fold(Column::new(), |rows, entry| {
                let face = row![
                    text(entry.label.clone()).font(tk::body_font()).size(theme.fs(Fs::Md)).width(Length::Fill),
                    say(theme, dict.t(kind_key(entry.kind)), Fs::Xs, tk::MUTED),
                ]
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center);
                rows.push(
                    button(face)
                        .width(Length::Fill)
                        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
                        .on_press(Root::Criteria(Message::Pick(kind, entry.id.to_owned())))
                        .style(|_, status| button::Style {
                            background: Some(iced::Background::Color(widgets::veil(Touch::of(status), 0.05))),
                            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::TEXT },
                            border: iced::Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
                            ..Default::default()
                        }),
                )
            });
            iced::widget::scrollable(container(rows).padding(Padding { right: theme.px(10.0), ..Padding::ZERO }))
                .direction(widgets::slim_bar())
                .style(widgets::slim_rail)
                .into()
        };
        widgets::panel(
            column![search, container(list).height(Length::Fixed(theme.px(PICKER)))].spacing(theme.px(10.0)),
        )
        .width(Length::Fill)
        .into()
    }

    fn catalog<'a>(&'a self, scene: Scene<'a>, catalog: &[Entry<'_>]) -> Element<'a, Root> {
        let Scene { theme, dict, .. } = scene;
        let filter = widgets::search_field(theme, &dict.t("map.filter"), &self.filter, |filter| {
            Root::Criteria(Message::Filter(filter))
        });
        let legacy = widgets::check(
            theme,
            dict.t("map.legacy"),
            self.legacy,
            false,
            tk::TEXT_2,
            Root::Criteria(Message::Legacy(!self.legacy)),
        );
        let bar = row![
            container(filter).width(Length::FillPortion(3)),
            container(legacy).width(Length::FillPortion(2)),
        ]
        .spacing(theme.px(24.0))
        .align_y(Alignment::Center);

        let tab = |label: String, only: Option<MapModType>| {
            widgets::pick(theme, label, self.only == only, false, Root::Criteria(Message::Only(only)))
        };
        let tabs = KINDS.into_iter().fold(
            iced::widget::Row::new().spacing(theme.px(8.0)).push(tab(dict.t("map.all"), None)),
            |tabs, kind| tabs.push(tab(dict.t(kind_key(kind)), Some(kind))),
        );

        let shown: Vec<&Entry<'_>> = catalog
            .iter()
            .filter(|entry| self.only.is_none_or(|only| entry.kind == only))
            .filter(|entry| entry.matches(&self.filter))
            .collect();
        let mut list = Column::new();
        if self.legacy {
            let hint = say(theme, dict.t("map.legacyHint"), Fs::Sm, tk::MUTED);
            list = list.push(container(hint).padding(Padding { bottom: theme.px(10.0), ..Padding::ZERO }));
        }
        if shown.is_empty() {
            list = list.push(say(theme, dict.t("map.noMatch"), Fs::Md, tk::MUTED));
        }
        for entry in shown {
            list = list
                .push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9)))
                .push(catalog_row(scene, entry));
        }
        column![bar, tabs.wrap().vertical_spacing(theme.px(8.0)), list].spacing(theme.px(16.0)).into()
    }
}

/// O mínimo de uma propriedade: um número de até três algarismos. Vazio = qualquer valor acima de zero.
fn min_field<'a>(scene: Scene<'a>, prop: &str) -> Element<'a, Root> {
    let Scene { theme, dict, config, .. } = scene;
    let value = config.map_info.mins.get(prop).copied().filter(|min| *min > 0);
    let shown = value.map(|min| min.to_string()).unwrap_or_default();
    let prop = prop.to_owned();
    row![
        container(
            widgets::field(theme, "—", &shown, move |typed| {
                Root::Criteria(Message::Min(prop.clone(), typed))
            })
            .size(theme.fs(Fs::Sm))
            .padding(Padding::from([theme.px(5.0), theme.px(10.0)]))
        )
        .width(Length::Fixed(theme.px(62.0))),
        say(theme, dict.t("mp.minpct"), Fs::Xs, tk::MUTED),
    ]
    .spacing(theme.px(8.0))
    .align_y(Alignment::Center)
    .into()
}

fn skulls<'a>(theme: Theme, entry: &Entry<'_>) -> Element<'a, Root> {
    let id = entry.id.to_owned();
    rate(theme, Kind::Risk, entry.skulls, move |level| Root::Criteria(Message::Skull(id.clone(), level)))
}

fn stars<'a>(theme: Theme, entry: &Entry<'_>) -> Element<'a, Root> {
    let id = entry.id.to_owned();
    rate(theme, Kind::Farm, entry.stars, move |level| Root::Criteria(Message::Star(id.clone(), level)))
}

/// Um modificador marcado de um dos lados.
fn marked_row<'a>(scene: Scene<'a>, entry: &Entry<'_>, kind: Kind) -> Element<'a, Root> {
    let Scene { theme, dict, .. } = scene;
    let mut line = row![say(theme, entry.label.clone(), Fs::Md, tk::TEXT).width(Length::Fill)]
        .spacing(theme.px(12.0))
        .padding(Padding::from([theme.px(5.0), 0.0]))
        .align_y(Alignment::Center);
    if let Some(prop) = entry.prop.filter(|_| kind == Kind::Farm) {
        line = line.push(min_field(scene, prop));
    }
    let remove = Root::Criteria(Message::Remove(kind, entry.id.to_owned()));
    line.push(match kind {
        Kind::Risk => skulls(theme, entry),
        Kind::Farm => stars(theme, entry),
    })
    .push(widgets::tool(theme, Icon::Hide, tk::MUTED, dict.t("mp.remove"), Some(remove)))
    .into()
}

/// Quanto cada coluna de notas ocupa no catálogo: as duas fileiras têm de ficar alinhadas.
const RATE: f32 = 118.0;

fn catalog_row<'a>(scene: Scene<'a>, entry: &Entry<'_>) -> Element<'a, Root> {
    let Scene { theme, dict, .. } = scene;
    let mut words = column![say(
        theme,
        entry.label.clone(),
        Fs::Md,
        if entry.hidden { tk::MUTED } else { tk::TEXT }
    )];
    // Em inglês o nome já é o texto do waystone: repetir não acrescenta nada.
    if !entry.example.is_empty() && entry.example != entry.label {
        words = words.push(say(theme, entry.example.clone(), Fs::Xs, tk::MUTED));
    }
    let danger = match entry.prop {
        Some(prop) => min_field(scene, prop),
        None => skulls(theme, entry),
    };
    let eye: Element<'a, Root> = if entry.prop.is_none() {
        let (icon, key) =
            if entry.hidden { (Icon::EyeOff, "map.hiddenMod") } else { (Icon::Eye, "map.shownMod") };
        let tint = if entry.hidden { tk::LINE_2 } else { tk::TEXT_2 };
        let flip = Root::Criteria(Message::Hide(entry.id.to_owned(), !entry.hidden));
        widgets::tool(theme, icon, tint, dict.t(key), Some(flip))
    } else {
        Space::new().width(theme.px(36.0)).into()
    };
    let rating = |content: Element<'a, Root>| {
        container(content)
            .width(Length::Fixed(theme.px(RATE)))
            .align_x(iced::alignment::Horizontal::Right)
    };
    row![words.width(Length::Fill), rating(danger), rating(stars(theme, entry)), eye]
        .spacing(theme.px(14.0))
        .padding(Padding::from([theme.px(6.0), 0.0]))
        .align_y(Alignment::Center)
        .into()
}

/// Só os nomes, para dizer o que um critério pega hoje.
pub(super) fn names(list: &[&Entry<'_>], dict: Dictionary, none: &str) -> String {
    if list.is_empty() {
        return dict.t(none);
    }
    list.iter().map(|entry| entry.label.as_str()).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::State as Tela;
    use super::*;

    use gde_core::maps::{interest, rank, skulls_of};

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Criteria(message))
    }

    #[test]
    fn marcar_e_tirar_gravam() {
        let mut mesa = Mesa::nova("marcar");
        let mut tela = Tela::default();
        assert_eq!(manda(&mut mesa, &mut tela, Message::Skull("010".into(), 2)), Action::Save);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Star("010".into(), 3)), Action::Save);
        let cfg = &mesa.config.map_info;
        assert_eq!((skulls_of(rank(cfg, "010")), interest(cfg, "010")), (2, 3));
        manda(&mut mesa, &mut tela, Message::Remove(Kind::Risk, "010".into()));
        manda(&mut mesa, &mut tela, Message::Remove(Kind::Farm, "010".into()));
        let cfg = &mesa.config.map_info;
        assert_eq!((rank(cfg, "010"), interest(cfg, "010")), (0, 0));
        // O que vem marcado de fábrica também sai, e não volta sozinho.
        manda(&mut mesa, &mut tela, Message::Remove(Kind::Risk, "048".into()));
        assert_eq!(rank(&mesa.config.map_info, "048"), 0);
    }

    #[test]
    fn o_minimo_so_aceita_numero() {
        let mut mesa = Mesa::nova("minimo");
        let mut tela = Tela::default();
        for (digitado, vale) in [("25", 25), ("2a5", 25), ("", 0), ("abc", 0), ("99999", 199), ("-3", 3)] {
            manda(&mut mesa, &mut tela, Message::Min("pack".into(), digitado.into()));
            assert_eq!(mesa.config.map_info.mins["pack"], vale, "{digitado:?}");
        }
    }

    #[test]
    fn a_lista_de_adicionar_abre_de_um_lado_por_vez_e_continua_aberta() {
        let mut mesa = Mesa::nova("adicionar");
        let mut tela = Tela::default();
        assert_eq!(manda(&mut mesa, &mut tela, Message::Picker(Kind::Risk)), Action::None);
        manda(&mut mesa, &mut tela, Message::PickQuery("abc".into()));
        manda(&mut mesa, &mut tela, Message::Picker(Kind::Farm));
        assert_eq!(tela.criteria.adding, Some(Kind::Farm));
        assert!(tela.criteria.query.is_empty());
        assert_eq!(manda(&mut mesa, &mut tela, Message::Pick(Kind::Farm, "035".into())), Action::Save);
        assert_eq!(interest(&mesa.config.map_info, "035"), 1);
        assert_eq!(tela.criteria.adding, Some(Kind::Farm), "dá para adicionar vários");
        manda(&mut mesa, &mut tela, Message::Picker(Kind::Farm));
        assert_eq!(tela.criteria.adding, None);
    }

    #[test]
    fn o_que_e_so_da_tela_nao_grava() {
        let mut mesa = Mesa::nova("tela");
        let mut tela = Tela::default();
        let antes = mesa.config.clone();
        for message in [
            Message::Catalog,
            Message::Filter("x".into()),
            Message::Only(Some(MapModType::Bosses)),
            Message::Legacy(true),
            Message::PickQuery("y".into()),
        ] {
            assert_eq!(manda(&mut mesa, &mut tela, message), Action::None);
        }
        assert_eq!(mesa.config, antes);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Hide("010".into(), true)), Action::Save);
        assert!(mesa.config.map_info.hidden["010"]);
    }
}
