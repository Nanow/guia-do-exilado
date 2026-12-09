//! Meus critérios: o que o jogador quer evitar, o que procura, e o catálogo inteiro. No topo, o botão que abre a
//! mesma busca da regex no site de trade.

use std::time::Instant;

use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::data::MapModType;
use gde_core::maps::profiles::{self as map_profiles, Entry, Kind};
use gde_core::maps::{self, mod_label, MapTrade};
use gde_core::Dictionary;

use super::{
    fold_btn, kind_head, kind_icon, page, profile_select, rate, say, two, Action, Desk, Message as Root, Scene, View,
};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quantos modificadores a lista de "Adicionar" mostra de uma vez.
const PICKS: usize = 80;
/// A altura da lista de "Adicionar", em pixels do desenho.
const PICKER: f32 = 260.0;

const KINDS: [MapModType; 5] =
    [MapModType::Props, MapModType::Player, MapModType::Monsters, MapModType::Bosses, MapModType::Area];

fn kind_key(kind: MapModType) -> &'static str {
    match kind {
        MapModType::Props => "map.type.props",
        MapModType::Player => "map.type.player",
        MapModType::Monsters => "map.type.monsters",
        MapModType::Bosses => "map.type.bosses",
        MapModType::Area => "map.type.area",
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
    /// Abre a busca no site de trade.
    Trade,
    /// Mostra e esconde o que vai para o site.
    Detail,
}

/// O botão do site de trade: o que aconteceu no último clique.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) enum Trade {
    #[default]
    Idle,
    /// O pedido saiu e a resposta não voltou.
    Opening,
    /// Abriu no navegador. A linha que diz isso some sozinha, neste instante.
    Opened(Instant),
    /// Não deu. Quando o site pediu para esperar, `wait` diz até quando: o botão fica apagado até lá.
    Failed { text: String, wait: Option<Instant> },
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
    /// O que vai para o site, aberto.
    detail: bool,
    pub(super) trade: Trade,
}

impl State {
    pub fn demo(&mut self, picker: bool) {
        self.catalog = !picker;
        self.adding = picker.then_some(Kind::Farm);
    }

    /// O detalhe do site aberto, para o modo captura.
    pub fn demo_site(&mut self) {
        self.detail = true;
    }

    /// O que é passageiro no botão do site some na hora marcada.
    pub(super) fn tick(&mut self, now: Instant) {
        let over = match &self.trade {
            Trade::Opened(until) | Trade::Failed { wait: Some(until), .. } => now >= *until,
            _ => false,
        };
        if over {
            self.trade = Trade::Idle;
        }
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
            Message::Trade => {
                // Um pedido por vez: o botão já fica apagado, mas um clique duplo não manda dois.
                return if self.trade == Trade::Opening { Action::None } else { Action::Trade };
            }
            Message::Detail => {
                self.detail = !self.detail;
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
            .push(self.site(scene))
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

    /// O topo da aba: o subtítulo e o botão do site de trade na mesma linha; embaixo, o que aconteceu no último
    /// clique, o resumo do que vai para o site, o aviso do que lá não fica igual e o detalhe, que abre sob demanda.
    fn site<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let Scene { theme, dict, config, view, log, .. } = scene;
        let options = log.search();
        let trade = maps::trade_search_by(&view.data.map_mods, &config.map_info, options, config.price.listing);
        let now = Instant::now();
        // Segundos até poder tentar de novo, arredondados para cima: "0 s" com o botão apagado seria mentira.
        let waiting = match &self.trade {
            Trade::Failed { wait: Some(until), .. } if *until > now => {
                Some(until.duration_since(now).as_millis().div_ceil(1000))
            }
            _ => None,
        };
        let press = (!trade.is_empty()).then_some(Root::Criteria(Message::Trade));
        let (icon, label, press) = match (&self.trade, waiting) {
            (Trade::Opening, _) => (Icon::Timer, dict.t("mp.trade.opening"), None),
            (_, Some(seconds)) => (Icon::Globe, dict.tp("mp.trade.wait", &[("n", &seconds.to_string())]), None),
            (Trade::Failed { wait: None, .. }, _) => (Icon::Globe, dict.t("mp.trade.retry"), press),
            _ => (Icon::Globe, dict.t("mp.trade.open"), press),
        };
        let top = row![
            say(theme, dict.t("mp.crit.sub"), Fs::Md, tk::MUTED).width(Length::Fill),
            widgets::forge_action_btn(theme, icon, label, press),
        ]
        .spacing(theme.px(24.0))
        .align_y(Alignment::Center);
        let mut site = Column::new().spacing(theme.px(8.0)).push(top);

        let flag = |icon: Icon, tint: iced::Color, words: String| -> Element<'a, Root> {
            row![
                container(widgets::glyph(theme, icon, theme.px(15.0), tint))
                    .padding(Padding { top: theme.px(3.0), ..Padding::ZERO }),
                say(theme, words, Fs::Sm, tint).width(Length::Fill),
            ]
            .spacing(theme.px(8.0))
            .into()
        };
        match &self.trade {
            Trade::Idle => {}
            Trade::Opening => site = site.push(say(theme, dict.t("mp.trade.sending"), Fs::Sm, tk::MUTED)),
            Trade::Opened(_) => site = site.push(flag(Icon::Check, tk::OK, dict.t("mp.trade.opened"))),
            Trade::Failed { text, wait } => {
                let tint = if wait.is_some() { tk::WARN } else { tk::DANGER };
                site = site.push(flag(Icon::Danger, tint, text.clone()));
            }
        }

        if trade.is_empty() {
            let (reason, fix) = if options.avoid || options.find {
                (dict.t("map.regex.nothing"), None)
            } else {
                (dict.t("mp.trade.off"), Some(dict.t("mp.trade.turnOn")))
            };
            let mut line = Row::new()
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center)
                .push(say(theme, reason, Fs::Sm, tk::MUTED));
            if let Some(fix) = fix {
                line = line.push(widgets::link(theme, fix, Root::Show(View::Search)));
            }
            return site.push(line.wrap()).into();
        }

        site = site.push(summary(scene, &trade));
        let warning = warning(scene, &trade);
        if !warning.is_empty() {
            site = site.push(flag(Icon::Danger, tk::WARN, warning));
        }
        site = site.push(fold_btn(
            theme,
            Icon::Search,
            dict.t("mp.trade.detail"),
            self.detail,
            Root::Criteria(Message::Detail),
        ));
        if self.detail {
            site = site.push(detail(scene, &trade));
        }
        site.into()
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

/// A linha do resumo: "No site vão os critérios da RegEx: nenhum modificador com ☠☠☠ ou mais e pelo menos um com
/// ★ ou mais." Os símbolos são os da aba RegEx, e o link leva para lá.
fn summary<'a>(scene: Scene<'a>, trade: &MapTrade) -> Element<'a, Root> {
    let Scene { theme, dict, log, .. } = scene;
    let options = log.search();
    let words = |key: &str| say(theme, dict.t(key), Fs::Sm, tk::TEXT_2);
    let marks = |kind: Kind, count: i64| {
        let (icon, tint) = kind_icon(kind);
        (0..count.clamp(1, 3)).fold(Row::new().spacing(theme.px(2.0)), |marks, _| {
            marks.push(widgets::glyph(theme, icon, theme.px(15.0), tint))
        })
    };
    let avoid = !trade.avoided.is_empty();
    let find = !trade.wanted.is_empty() || !trade.mins.is_empty();
    let mut line = Row::new().spacing(theme.px(6.0)).align_y(Alignment::Center).push(words("mp.trade.lead"));
    if avoid {
        line = line
            .push(words("mp.trade.none"))
            .push(marks(Kind::Risk, options.avoid_skulls))
            .push(words(if find { "mp.trade.orMore" } else { "mp.trade.orMore.end" }));
    }
    if avoid && find {
        line = line.push(words("mp.trade.and"));
    }
    if find {
        line = line
            .push(words(if trade.all { "mp.trade.all" } else { "mp.trade.any" }))
            .push(marks(Kind::Farm, options.min_stars))
            .push(words("mp.trade.orMore.end"));
    }
    line.push(Space::new().width(theme.px(4.0)))
        .push(widgets::link(theme, dict.t("mp.trade.change"), Root::Show(View::Search)))
        .wrap()
        .vertical_spacing(theme.px(4.0))
        .into()
}

/// O aviso do que no site não fica igual à regex. Vazio quando fica tudo igual.
fn warning(scene: Scene<'_>, trade: &MapTrade) -> String {
    let Scene { dict, view, .. } = scene;
    // "A, B e C": o último nome entra com o "e" do idioma da interface.
    let list = |ids: &[String]| {
        let mut labels: Vec<String> = ids.iter().map(|id| mod_label(view, id)).collect();
        match labels.pop() {
            Some(last) if !labels.is_empty() => format!("{} {} {last}", labels.join(", "), dict.t("mp.trade.and")),
            Some(last) => last,
            None => String::new(),
        }
    };
    let mut parts = Vec::new();
    if !trade.or_out.is_empty() {
        let ids: Vec<String> = trade.or_out.iter().map(|(id, _)| id.clone()).collect();
        let key = if ids.len() == 1 { "mp.trade.orOut.1" } else { "mp.trade.orOut.n" };
        parts.push(dict.tp(key, &[("list", &list(&ids))]));
    }
    // Só existe com duas propriedades ou mais (uma sozinha não perde o "ou").
    if !trade.required.is_empty() {
        parts.push(dict.tp("mp.trade.required", &[("list", &list(&trade.required))]));
    }
    if !trade.left_out.is_empty() {
        let key = if trade.left_out.len() == 1 { "mp.trade.left.1" } else { "mp.trade.left.n" };
        parts.push(dict.tp(key, &[("list", &list(&trade.left_out))]));
    }
    parts.join(" ")
}

/// O que vai para o site, grupo por grupo: o que fica igual à regex, o que vira obrigatório e o que fica de fora (pelo
/// "ou" ou por falta de filtro), e de onde vêm a liga e o tipo de anúncio.
fn detail<'a>(scene: Scene<'a>, trade: &MapTrade) -> Element<'a, Root> {
    let Scene { theme, dict, view, config, .. } = scene;
    let group = |title: String, tint: iced::Color, lines: Vec<(String, Option<String>)>, note: Option<String>| {
        let mut group = Column::new()
            .spacing(theme.px(6.0))
            .width(Length::Fill)
            .push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9)))
            .push(say(theme, title, Fs::Sm, tint));
        for (label, value) in lines {
            let mut line = row![say(theme, label, Fs::Md, tk::TEXT).width(Length::Fill)].spacing(theme.px(10.0));
            if let Some(value) = value {
                line = line.push(say(theme, value, Fs::Sm, tk::TEXT_2));
            }
            group = group.push(line);
        }
        if let Some(note) = note {
            group = group.push(say(theme, note, Fs::Xs, tk::MUTED));
        }
        Element::from(group)
    };
    let names = |ids: &[String]| ids.iter().map(|id| (mod_label(view, id), None)).collect::<Vec<_>>();
    let mut groups: Vec<Element<'a, Root>> = Vec::new();
    if !trade.avoided.is_empty() {
        groups.push(group(dict.t("mp.trade.g.none"), tk::MUTED, names(&trade.avoided), None));
    }
    if !trade.wanted.is_empty() {
        let title = dict.t(if trade.all { "mp.trade.g.all" } else { "mp.trade.g.any" });
        groups.push(group(title, tk::MUTED, names(&trade.wanted), None));
    }
    let with_min = |mins: &[(String, i64)]| {
        mins.iter()
            .map(|(id, min)| {
                let value =
                    if *min > 1 { dict.tp("mp.trade.min", &[("n", &min.to_string())]) } else { dict.t("mp.trade.anyValue") };
                (mod_label(view, id), Some(value))
            })
            .collect::<Vec<_>>()
    };
    if !trade.mins.is_empty() {
        let lines = with_min(&trade.mins);
        groups.push(if trade.required.is_empty() {
            group(dict.t("mp.trade.g.mins"), tk::MUTED, lines, None)
        } else {
            group(dict.t("mp.trade.g.required"), tk::WARN, lines, Some(dict.t("mp.trade.g.required.d")))
        });
    }
    if !trade.or_out.is_empty() {
        let lines = with_min(&trade.or_out);
        groups.push(group(dict.t("mp.trade.g.orOut"), tk::WARN, lines, Some(dict.t("mp.trade.g.orOut.d"))));
    }
    if !trade.left_out.is_empty() {
        groups.push(group(dict.t("mp.trade.g.left"), tk::WARN, names(&trade.left_out), Some(dict.t("mp.trade.g.left.d"))));
    }
    // Duas colunas, lidas linha a linha, como no desenho.
    let mut grid = Column::new().spacing(theme.px(14.0));
    let mut groups = groups.into_iter();
    while let Some(first) = groups.next() {
        let second = groups.next().unwrap_or_else(|| Space::new().width(Length::Fill).into());
        grid = grid.push(two(theme, first, second));
    }
    let league = Some(config.price.league.trim())
        .filter(|league| !league.is_empty())
        .map_or_else(|| dict.t("set.price.league.auto"), str::to_owned);
    let listing = dict.t(&format!("price.listing.{}", config.price.listing.option()));
    let meta = dict.tp("mp.trade.meta", &[("league", &league), ("listing", &listing)]);
    widgets::panel(column![grid, say(theme, meta, Fs::Sm, tk::MUTED)].spacing(theme.px(16.0)))
        .width(Length::Fill)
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

    /// O botão pede a busca à raiz, um pedido por vez, e o que é passageiro some sozinho.
    #[test]
    fn o_botao_do_site_pede_a_busca_uma_vez_por_vez() {
        use std::time::Duration;
        let mut mesa = Mesa::nova("site");
        let mut tela = Tela::default();
        let antes = mesa.config.clone();
        assert_eq!(manda(&mut mesa, &mut tela, Message::Trade), Action::Trade);
        tela.trade_sent();
        assert_eq!(manda(&mut mesa, &mut tela, Message::Trade), Action::None, "o pedido ainda não voltou");

        let agora = Instant::now();
        tela.trade_done(Ok(()), agora);
        assert!(matches!(tela.criteria.trade, Trade::Opened(_)));
        tela.tick(agora + Duration::from_secs(1));
        assert!(matches!(tela.criteria.trade, Trade::Opened(_)), "a linha fica um pouco");
        tela.tick(agora + Duration::from_secs(10));
        assert_eq!(tela.criteria.trade, Trade::Idle);

        // O site pediu para esperar: o botão volta sozinho quando o prazo passa.
        tela.trade_done(Err(("espere".into(), Some(30))), agora);
        tela.tick(agora + Duration::from_secs(29));
        assert!(matches!(tela.criteria.trade, Trade::Failed { wait: Some(_), .. }));
        tela.tick(agora + Duration::from_secs(31));
        assert_eq!(tela.criteria.trade, Trade::Idle);

        // Erro sem prazo fica até o próximo clique.
        tela.trade_done(Err(("sem conexão".into(), None)), agora);
        tela.tick(agora + Duration::from_secs(3600));
        assert!(matches!(tela.criteria.trade, Trade::Failed { wait: None, .. }));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Trade), Action::Trade);

        assert_eq!(manda(&mut mesa, &mut tela, Message::Detail), Action::None);
        assert!(tela.criteria.detail);
        assert_eq!(mesa.config, antes, "nada disso grava");
    }

    /// A aba monta com o detalhe aberto e em cada estado do botão, nos dois idiomas e com e sem busca.
    #[test]
    fn o_topo_monta_em_todo_estado() {
        use gde_core::UiLang;
        let mut mesa = Mesa::nova("topo");
        let estados = [
            Trade::Idle,
            Trade::Opening,
            Trade::Opened(Instant::now()),
            Trade::Failed { text: "espere".into(), wait: Some(Instant::now() + std::time::Duration::from_secs(9)) },
            Trade::Failed { text: "sem conexão".into(), wait: None },
        ];
        for desligado in [false, true] {
            if desligado {
                let mut tela = Tela::default();
                manda_busca(&mut mesa, &mut tela, super::super::search::Message::Avoid(false));
                manda_busca(&mut mesa, &mut tela, super::super::search::Message::Find(false));
            }
            for lang in UiLang::ALL {
                for estado in &estados {
                    let mut tela = State { detail: true, trade: estado.clone(), ..State::default() };
                    tela.demo_site();
                    let _ = tela.view(mesa.cena(lang, 1200.0));
                }
            }
        }
    }

    fn manda_busca(mesa: &mut Mesa, tela: &mut Tela, message: super::super::search::Message) {
        mesa.manda(tela, Root::Search(message));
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
