//! Buscar: a busca que separa várias pedras-guia de uma vez. As mesmas escolhas saem de dois jeitos, lado a lado: o
//! texto para colar no baú e a busca no site de trade, que ainda tem os filtros que o texto não alcança (tier,
//! raridade, preço).
//!
//! **A tela só copia.** Quem cola no jogo é o jogador.

use std::time::Instant;

use iced::widget::{button, column, container, row, Column, Row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use gde_core::config::GameNames;
use gde_core::maps::profiles::{self as map_profiles, Entry, Kind};
use gde_core::maps::{
    self, mod_label, Flag, MapSearch, MapTrade, PriceCoin, SearchOptions, SiteFilters, WaystoneRarity, MAX_PRICE,
    TIER_MAX, TIER_MIN,
};
use gde_core::regex_tools::{saved as regex_saved, SEARCH_LIMIT};
use gde_core::Dictionary;

use super::criteria::names;
use super::{fold_btn, kind_icon, page, profile_label, profile_select, say, two, Action, Desk, Message as Root, Scene};
use crate::screens::tools::regex::new_id;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

#[derive(Debug, Clone)]
pub enum Message {
    Avoid(bool),
    AvoidSkulls(i64),
    Find(bool),
    MinStars(i64),
    All(bool),
    /// "Busca mais curta": arredonda os mínimos para a dezena de baixo.
    Short(bool),
    /// Copia a busca que está à vista.
    Copy(String),
    /// Guarda a busca que está à vista em Meus RegEx; com `fav`, ela entra no menu rápido do jogo.
    Save { text: String, fav: bool },
    /// Os filtros que só o site tem.
    Tier { min: i64, max: i64 },
    PriceMin(String),
    PriceMax(String),
    Coin(PriceCoin),
    Rarity(WaystoneRarity),
    Corrupted(Flag),
    Delirious(Flag),
    Sanctified(Flag),
    /// Abre e fecha "Mais filtros".
    More,
    /// Mostra e esconde o que vai para o site.
    Detail,
    /// Abre a busca no site de trade.
    Trade,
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
    more: bool,
    /// O que vai para o site, aberto.
    detail: bool,
    pub(super) trade: Trade,
}

/// A busca das opções de agora, no idioma em que o jogo está.
fn built(scene: Scene<'_>) -> MapSearch {
    maps::search_for(scene.view, &scene.config.map_info, scene.log.search())
}

/// Só os algarismos de um preço, até o teto do campo.
fn price(typed: &str) -> i64 {
    let digits: String = typed.chars().filter(char::is_ascii_digit).take(5).collect();
    digits.parse().unwrap_or(0).min(MAX_PRICE)
}

/// O nome com que a busca entra em Meus RegEx: os dois perfis de que ela saiu.
fn saved_name(desk: &Desk<'_>) -> String {
    let cfg = &desk.config.map_info;
    let of = |kind: Kind| profile_label(desk.dict, kind, map_profiles::active(cfg, kind));
    desk.dict.tp("mp.q.saveName", &[("risk", &of(Kind::Risk)), ("farm", &of(Kind::Farm))])
}

impl State {
    /// Tudo aberto, para o modo captura.
    pub fn demo(&mut self) {
        self.more = true;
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

    /// O que a raiz faz, e o aviso que a tela mostra.
    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> (Action, Option<String>) {
        let now = desk.search;
        let site = |site: SiteFilters| Action::Search(SearchOptions { site, ..now });
        let action = match message {
            Message::Avoid(avoid) => Action::Search(SearchOptions { avoid, ..now }),
            Message::AvoidSkulls(avoid_skulls) => Action::Search(SearchOptions { avoid_skulls, ..now }),
            Message::Find(find) => Action::Search(SearchOptions { find, ..now }),
            Message::MinStars(min_stars) => Action::Search(SearchOptions { min_stars, ..now }),
            Message::All(all) => Action::Search(SearchOptions { all, ..now }),
            Message::Short(on) => {
                desk.config.map_info.round_mins = on;
                Action::Save
            }
            Message::Copy(text) => Action::Copy(text),
            Message::Save { text, fav } => return self.save(&text, fav, desk),
            Message::Tier { min, max } => site(SiteFilters { tier_min: min, tier_max: max, ..now.site }),
            Message::PriceMin(typed) => site(SiteFilters { price_min: price(&typed), ..now.site }),
            Message::PriceMax(typed) => site(SiteFilters { price_max: price(&typed), ..now.site }),
            Message::Coin(coin) => site(SiteFilters { coin, ..now.site }),
            Message::Rarity(rarity) => site(SiteFilters { rarity, ..now.site }),
            Message::Corrupted(corrupted) => site(SiteFilters { corrupted, ..now.site }),
            Message::Delirious(delirious) => site(SiteFilters { delirious, ..now.site }),
            Message::Sanctified(sanctified) => site(SiteFilters { sanctified, ..now.site }),
            Message::More => {
                self.more = !self.more;
                Action::None
            }
            Message::Detail => {
                self.detail = !self.detail;
                Action::None
            }
            // Um pedido por vez: o botão já fica apagado, mas um clique duplo não manda dois.
            Message::Trade if self.trade == Trade::Opening => Action::None,
            Message::Trade => Action::Trade,
        };
        (action, None)
    }

    /// Guarda a busca em Meus RegEx. A mesma busca não entra duas vezes: a que já está lá só ganha o lugar no menu
    /// rápido, se foi isso que o jogador pediu.
    fn save(&mut self, text: &str, fav: bool, desk: &mut Desk<'_>) -> (Action, Option<String>) {
        if text.is_empty() {
            return (Action::None, None);
        }
        let dict = desk.dict;
        let key = desk.config.hotkeys.regex_menu.clone();
        let placed = |regex: &gde_core::config::Regex| {
            let place = regex.fav_place(text).map_or(0, |place| place + 1).to_string();
            dict.tp("mp.q.savedFav", &[("key", &key), ("n", &place)])
        };
        let regex = &mut desk.config.regex;
        let same = regex.saved.iter().find(|saved| saved.variants.iter().any(|variant| variant == text));
        match same.map(|saved| (saved.id.clone(), saved.name.clone(), saved.is_quick())) {
            Some((_, _, true)) => (Action::None, Some(placed(regex))),
            Some((id, _, false)) if fav => {
                regex.toggle_fav(&id);
                (Action::Save, Some(placed(&desk.config.regex)))
            }
            Some((_, name, false)) => (Action::None, Some(dict.tp("mp.q.savedAlready", &[("name", &name)]))),
            None => {
                let name = saved_name(desk);
                desk.config.regex.add(new_id(), &name, &dict.t("mp.q.saveCategory"), text, fav);
                let notice = if fav {
                    placed(&desk.config.regex)
                } else {
                    dict.tp("mp.q.saved", &[("name", &desk.config.regex.saved[0].name)])
                };
                (Action::Save, Some(notice))
            }
        }
    }

    pub(super) fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let Scene { theme, config, view, .. } = scene;
        let found = built(scene);
        let catalog = map_profiles::catalog(view, &config.map_info, false);
        let profiles = row![profile_select(scene, Kind::Risk), profile_select(scene, Kind::Farm)]
            .spacing(theme.px(34.0))
            .wrap()
            .vertical_spacing(theme.px(12.0));
        let body = Column::new()
            .spacing(theme.px(28.0))
            .push(profiles)
            .push(two(theme, avoid(scene, &catalog), find(scene, &catalog)))
            .push(two(theme, chest(scene, &found), self.site(scene)));
        page(theme, body, 1180.0)
    }

    /// "No site de trade": os filtros que só o site tem, o que vai para lá, o botão e o que aconteceu no último
    /// clique.
    fn site<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Root> {
        let Scene { theme, dict, config, view, log, pace, .. } = scene;
        let options = log.search();
        let filters = options.site;
        let trade = maps::trade_search_by(&view.data.map_mods, &config.map_info, options, config.price.listing);
        let msg = Root::Search;
        let label = |key: &str| container(say(theme, dict.t(key), Fs::Md, tk::TEXT_2)).width(Length::Fixed(theme.px(150.0)));
        let line = |name: &str, control: Element<'a, Root>| -> Element<'a, Root> {
            row![label(name), control].spacing(theme.px(12.0)).align_y(Alignment::Center).wrap().into()
        };
        let number = |value: i64, on_input: fn(String) -> Message| -> Element<'a, Root> {
            let shown = if value > 0 { value.to_string() } else { String::new() };
            container(
                widgets::field(theme, "—", &shown, move |typed| Root::Search(on_input(typed)))
                    .size(theme.fs(Fs::Md))
                    .padding(Padding::from([theme.px(6.0), theme.px(10.0)])),
            )
            .width(Length::Fixed(theme.px(86.0)))
            .into()
        };
        let coins: Vec<(String, PriceCoin)> =
            PriceCoin::ALL.iter().map(|coin| (dict.t(&format!("pob.trade.unit.{}", coin.option())), *coin)).collect();

        // O tier anda de um em um: o mínimo não passa do máximo.
        let step = |value: i64, low: i64, high: i64, to: fn(i64, SiteFilters) -> Message| {
            widgets::plain_stepper(
                theme,
                pace,
                value.to_string(),
                (value > low).then(|| msg(to(value - 1, filters))),
                (value < high).then(|| msg(to(value + 1, filters))),
            )
        };
        let tier = row![
            step(filters.tier_min, TIER_MIN, filters.tier_max, |min, now| Message::Tier { min, max: now.tier_max }),
            say(theme, dict.t("mp.site.to"), Fs::Md, tk::MUTED),
            step(filters.tier_max, filters.tier_min, TIER_MAX, |max, now| Message::Tier { min: now.tier_min, max }),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
        let price_max = row![
            number(filters.price_max, Message::PriceMax),
            widgets::select_value(theme, coins, filters.coin, |coin| Root::Search(Message::Coin(coin))),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);

        let mut card = Column::new()
            .spacing(theme.px(12.0))
            .width(Length::Fill)
            .push(card_head(theme, dict.t("mp.site.title"), dict.t("mp.site.d")))
            .push(line("price.tierShort", tier.into()))
            .push(line("mp.site.priceMax", price_max.into()));

        let more = match filters.count() {
            0 => dict.t("mp.site.more"),
            n => dict.tp("mp.site.more.n", &[("n", &n.to_string())]),
        };
        card = card.push(fold_btn(theme, Icon::Sliders, more, self.more, msg(Message::More)));
        if self.more {
            let rarities: Vec<(String, WaystoneRarity)> = WaystoneRarity::ALL
                .iter()
                .map(|rarity| (dict.t(&format!("mp.site.rarity.{}", rarity_key(*rarity))), *rarity))
                .collect();
            let flags = |now: Flag, to: fn(Flag) -> Message| -> Element<'a, Root> {
                let options =
                    Flag::ALL.iter().map(|flag| (dict.t(flag_key(*flag)), msg(to(*flag)))).collect::<Vec<_>>();
                widgets::filter_pills(theme, options, Flag::ALL.iter().position(|flag| *flag == now))
            };
            card = card
                .push(line(
                    "mp.site.rarity",
                    widgets::select_value(theme, rarities, filters.rarity, |rarity| Root::Search(Message::Rarity(rarity))),
                ))
                .push(line("mp.site.priceMin", number(filters.price_min, Message::PriceMin)))
                .push(line("mp.site.corrupted", flags(filters.corrupted, Message::Corrupted)))
                .push(line("mp.site.delirious", flags(filters.delirious, Message::Delirious)))
                .push(line("mp.site.sanctified", flags(filters.sanctified, Message::Sanctified)));
        }
        if filters.price_cap() != filters.price_max {
            card = card.push(say(theme, dict.t("mp.site.priceOrder"), Fs::Sm, tk::WARN));
        }

        let flag = |icon: Icon, tint: iced::Color, words: String| -> Element<'a, Root> {
            row![
                container(widgets::glyph(theme, icon, theme.px(15.0), tint))
                    .padding(Padding { top: theme.px(3.0), ..Padding::ZERO }),
                say(theme, words, Fs::Sm, tint).width(Length::Fill),
            ]
            .spacing(theme.px(8.0))
            .into()
        };
        if trade.is_empty() {
            card = card.push(say(theme, dict.t("mp.site.nothing"), Fs::Sm, tk::MUTED));
        } else {
            let warning = warning(scene, &trade);
            if !warning.is_empty() {
                card = card.push(flag(Icon::Danger, tk::WARN, warning));
            }
            card = card.push(fold_btn(theme, Icon::Search, dict.t("mp.trade.detail"), self.detail, msg(Message::Detail)));
            if self.detail {
                card = card.push(detail(scene, &trade));
            }
        }

        let now = Instant::now();
        // Segundos até poder tentar de novo, arredondados para cima: "0 s" com o botão apagado seria mentira.
        let waiting = match &self.trade {
            Trade::Failed { wait: Some(until), .. } if *until > now => {
                Some(until.duration_since(now).as_millis().div_ceil(1000))
            }
            _ => None,
        };
        let press = (!trade.is_empty()).then(|| msg(Message::Trade));
        let (icon, words, press) = match (&self.trade, waiting) {
            (Trade::Opening, _) => (Icon::Timer, dict.t("mp.trade.opening"), None),
            (_, Some(seconds)) => (Icon::Globe, dict.tp("mp.trade.wait", &[("n", &seconds.to_string())]), None),
            (Trade::Failed { wait: None, .. }, _) => (Icon::Globe, dict.t("mp.trade.retry"), press),
            _ => (Icon::Globe, dict.t("mp.trade.open"), press),
        };
        card = card.push(Space::new().height(theme.px(2.0))).push(
            row![widgets::forge_action_btn(theme, icon, words, press)].align_y(Alignment::Center),
        );
        match &self.trade {
            Trade::Idle => card = card.push(say(theme, dict.t("mp.site.opens"), Fs::Sm, tk::MUTED)),
            Trade::Opening => card = card.push(say(theme, dict.t("mp.trade.sending"), Fs::Sm, tk::MUTED)),
            Trade::Opened(_) => card = card.push(flag(Icon::Check, tk::OK, dict.t("mp.trade.opened"))),
            Trade::Failed { text, wait } => {
                let tint = if wait.is_some() { tk::WARN } else { tk::DANGER };
                card = card.push(flag(Icon::Danger, tint, text.clone()));
            }
        }
        let league = Some(config.price.league.trim())
            .filter(|league| !league.is_empty())
            .map_or_else(|| dict.t("set.price.league.auto"), str::to_owned);
        let listing = dict.t(&format!("price.listing.{}", config.price.listing.option()));
        let meta = dict.tp("mp.trade.meta", &[("league", &league), ("listing", &listing)]);
        self::card(card.push(say(theme, meta, Fs::Sm, tk::MUTED)))
    }
}

const fn rarity_key(rarity: WaystoneRarity) -> &'static str {
    match rarity {
        WaystoneRarity::Any => "any",
        WaystoneRarity::Normal => "normal",
        WaystoneRarity::Magic => "magic",
        WaystoneRarity::Rare => "rare",
    }
}

const fn flag_key(flag: Flag) -> &'static str {
    match flag {
        Flag::Any => "mp.site.flag.any",
        Flag::Yes => "mp.site.flag.yes",
        Flag::No => "mp.site.flag.no",
    }
}

/// O título de um dos dois cartões de saída, e para que ele serve.
fn card_head<'a>(theme: Theme, title: String, about: String) -> Element<'a, Root> {
    column![
        iced::widget::text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
        say(theme, about, Fs::Sm, tk::MUTED),
    ]
    .spacing(theme.px(2.0))
    .into()
}

/// "No baú": o que a busca faz, o texto, o que não coube, a busca mais curta e os botões.
fn chest<'a>(scene: Scene<'a>, found: &MapSearch) -> Element<'a, Root> {
    let Scene { theme, dict, log, view, config, .. } = scene;
    let options = log.search();
    let line = |text: String| {
        row![
            widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::OK),
            say(theme, text, Fs::Md, tk::TEXT).width(Length::Fill),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center)
    };
    let mut card = Column::new()
        .spacing(theme.px(10.0))
        .width(Length::Fill)
        .push(card_head(theme, dict.t("mp.q.chest"), dict.t("mp.q.chest.d")));
    if !options.avoid && !options.find {
        card = card.push(say(theme, dict.t("mp.q.r.none"), Fs::Md, tk::MUTED));
    }
    if options.avoid {
        let n = options.avoid_skulls.to_string();
        card = card.push(line(dict.tp("mp.q.r.avoid", &[("n", &n)])));
    }
    if options.find {
        let n = options.min_stars.to_string();
        let key = if options.all { "mp.q.r.all" } else { "mp.q.r.any" };
        card = card.push(line(dict.tp(key, &[("n", &n)])));
    }

    let text = Some(found.text.as_str()).filter(|text| !text.is_empty());
    let len = regex_saved::search_len(&found.text);
    let over = if len > SEARCH_LIMIT { tk::DANGER } else { tk::MUTED };
    let language = if view.names == GameNames::Pt { "mp.q.lang.pt" } else { "mp.q.lang.en" };
    card = card.push(widgets::code_box(theme, text, dict.t("map.regex.nothing"))).push(
        row![
            say(theme, format!("{len}/{SEARCH_LIMIT}"), Fs::Sm, over),
            say(theme, dict.t(language), Fs::Sm, tk::MUTED).width(Length::Fill),
        ]
        .spacing(theme.px(14.0)),
    );

    // O que não coube, ou não tem trecho só dele: o jogador precisa saber que a busca não o cobre.
    let labels = |ids: &[String]| ids.iter().map(|id| mod_label(view, id)).collect::<Vec<_>>().join(", ");
    if !found.text.is_empty() {
        if !found.cut.is_empty() {
            let limit = SEARCH_LIMIT.to_string();
            let words = dict.tp("mp.q.cut", &[("n", &limit), ("list", &labels(&found.cut))]);
            card = card.push(say(theme, words, Fs::Sm, tk::WARN));
        }
        if !found.no_token.is_empty() {
            let words = dict.tp("map.regex.skipped", &[("list", &labels(&found.no_token))]);
            card = card.push(say(theme, words, Fs::Sm, tk::WARN));
        }
    }

    let short = config.map_info.round_mins;
    card = card
        .push(widgets::check(theme, dict.t("mp.q.short"), short, false, tk::TEXT_2, Root::Search(Message::Short(!short))))
        .push(say(theme, dict.t("mp.q.short.d"), Fs::Sm, tk::MUTED))
        .push(say(theme, dict.t("map.regex.hint"), Fs::Sm, tk::MUTED));

    // Sem busca não há o que copiar nem guardar, e os botões apagam.
    let ready = !found.text.is_empty() && len <= SEARCH_LIMIT;
    let send = |message: Message| ready.then_some(Root::Search(message));
    let copy = widgets::wide_btn(theme, Icon::Copy, dict.t("mp.q.copy"), send(Message::Copy(found.text.clone())), true);
    let save = |key: &str, icon: Icon, fav: bool| {
        let message = Message::Save { text: found.text.clone(), fav };
        container(widgets::wide_btn(theme, icon, dict.t(key), send(message), false)).width(Length::FillPortion(1))
    };
    let menu = dict.tp("mp.q.saveFav", &[("key", &config.hotkeys.regex_menu)]);
    let fav = Message::Save { text: found.text.clone(), fav: true };
    let fav = container(widgets::wide_btn(theme, Icon::Star, menu, send(fav), false)).width(Length::FillPortion(1));
    self::card(
        card.push(Space::new().height(theme.px(2.0)))
            .push(copy)
            .push(row![save("mp.q.save", Icon::Bookmark, false), fav].spacing(theme.px(10.0))),
    )
}

/// A cabeça de um critério: a chave, o símbolo e o que ele faz.
fn head<'a>(scene: Scene<'_>, kind: Kind, on: bool, title: &str, about: &str, flip: Message) -> Element<'a, Root> {
    let Scene { theme, dict, pace, .. } = scene;
    let (icon, tint) = kind_icon(kind);
    let words = column![
        say(theme, dict.t(title), Fs::Lg, if on { tk::TITLE } else { tk::MUTED }),
        say(theme, dict.t(about), Fs::Sm, tk::MUTED),
    ];
    let face = row![
        widgets::glyph(theme, icon, theme.px(22.0), if on { tint } else { tk::LINE_2 }),
        words.width(Length::Fill),
        crate::ornaments::toggle(theme, pace, on),
    ]
    .spacing(theme.px(14.0))
    .align_y(Alignment::Center);
    // A cabeça inteira liga e desliga: é o que funciona sem mira fina.
    button(face)
        .width(Length::Fill)
        .padding(0)
        .on_press(Root::Search(flip))
        .style(|_, _| button::Style { background: None, text_color: tk::TEXT, ..Default::default() })
        .into()
}

/// De uma a três caveiras (ou estrelas), como três botões.
fn levels<'a>(theme: Theme, kind: Kind, value: i64, on_pick: impl Fn(i64) -> Message) -> Element<'a, Root> {
    let (icon, tint) = kind_icon(kind);
    (1..=3)
        .fold(Row::new().spacing(theme.px(10.0)), |row, level| {
            let on = value == level;
            let marks = (0..level).fold(Row::new().spacing(theme.px(4.0)), |marks, _| {
                marks.push(widgets::glyph(theme, icon, theme.px(18.0), if on { tint } else { tk::MUTED }))
            });
            row.push(
                button(container(marks).width(Length::Fill).align_x(iced::alignment::Horizontal::Center))
                    .width(Length::FillPortion(1))
                    .padding(Padding::from([theme.px(11.0), 0.0]))
                    .on_press(Root::Search(on_pick(level)))
                    .style(move |_, status| button::Style {
                        background: Some(if on {
                            tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
                        } else {
                            Background::Color(widgets::veil(Touch::of(status), 0.03))
                        }),
                        border: Border {
                            color: if on { tk::COPPER } else { tk::LINE_2 },
                            width: 1.0,
                            radius: tk::RADIUS_SM.into(),
                        },
                        ..Default::default()
                    }),
            )
        })
        .into()
}

fn card<'a>(body: Column<'a, Root>) -> Element<'a, Root> {
    widgets::panel(body.width(Length::Fill)).width(Length::Fill).into()
}

fn avoid<'a>(scene: Scene<'_>, catalog: &[Entry<'_>]) -> Element<'a, Root> {
    let Scene { theme, dict, log, .. } = scene;
    let options = log.search();
    let mut body = Column::new().spacing(theme.px(14.0)).push(head(
        scene,
        Kind::Risk,
        options.avoid,
        "mp.q.avoid",
        "mp.q.avoid.d",
        Message::Avoid(!options.avoid),
    ));
    if options.avoid {
        let caught: Vec<&Entry<'_>> = map_profiles::dangers(catalog)
            .into_iter()
            .filter(|entry| entry.skulls >= options.avoid_skulls)
            .collect();
        body = body
            .push(say(theme, dict.t("mp.q.from"), Fs::Sm, tk::MUTED))
            .push(levels(theme, Kind::Risk, options.avoid_skulls, Message::AvoidSkulls))
            .push(say(theme, names(&caught, dict, "mp.q.none.avoid"), Fs::Sm, tk::TEXT_2));
    }
    card(body)
}

fn find<'a>(scene: Scene<'_>, catalog: &[Entry<'_>]) -> Element<'a, Root> {
    let Scene { theme, dict, log, .. } = scene;
    let options = log.search();
    let mut body = Column::new().spacing(theme.px(14.0)).push(head(
        scene,
        Kind::Farm,
        options.find,
        "mp.q.find",
        "mp.q.find.d",
        Message::Find(!options.find),
    ));
    if options.find {
        let caught: Vec<&Entry<'_>> = map_profiles::wanted(catalog)
            .into_iter()
            .filter(|entry| entry.stars >= options.min_stars)
            .collect();
        let choice = |key: &str, all: bool| {
            let on = options.all == all;
            widgets::check(theme, dict.t(key), on, false, tk::TEXT_2, Root::Search(Message::All(all)))
        };
        body = body
            .push(say(theme, dict.t("mp.q.min"), Fs::Sm, tk::MUTED))
            .push(levels(theme, Kind::Farm, options.min_stars, Message::MinStars))
            .push(column![choice("mp.q.any", false), choice("mp.q.all", true)])
            .push(say(theme, names(&caught, dict, "mp.q.none.want"), Fs::Sm, tk::TEXT_2));
    }
    card(body)
}

/// O aviso do que no site não fica igual à busca do baú. Vazio quando fica tudo igual.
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

/// O que vai para o site, grupo por grupo: o que fica igual à busca do baú, o que vira obrigatório e o que fica de fora
/// (pelo "ou" ou por falta de filtro).
fn detail<'a>(scene: Scene<'a>, trade: &MapTrade) -> Element<'a, Root> {
    let Scene { theme, dict, view, .. } = scene;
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
    let with_min = |mins: &[(String, i64)]| {
        mins.iter()
            .map(|(id, min)| {
                let value = if *min > 1 {
                    dict.tp("mp.trade.min", &[("n", &min.to_string())])
                } else {
                    dict.t("mp.trade.anyValue")
                };
                (mod_label(view, id), Some(value))
            })
            .collect::<Vec<_>>()
    };
    let mut groups = Column::new().spacing(theme.px(14.0));
    if !trade.avoided.is_empty() {
        groups = groups.push(group(dict.t("mp.trade.g.none"), tk::MUTED, names(&trade.avoided), None));
    }
    if !trade.wanted.is_empty() {
        let title = dict.t(if trade.all { "mp.trade.g.all" } else { "mp.trade.g.any" });
        groups = groups.push(group(title, tk::MUTED, names(&trade.wanted), None));
    }
    if !trade.mins.is_empty() {
        let lines = with_min(&trade.mins);
        groups = groups.push(if trade.required.is_empty() {
            group(dict.t("mp.trade.g.mins"), tk::MUTED, lines, None)
        } else {
            group(dict.t("mp.trade.g.required"), tk::WARN, lines, Some(dict.t("mp.trade.g.required.d")))
        });
    }
    if !trade.or_out.is_empty() {
        let lines = with_min(&trade.or_out);
        groups = groups.push(group(dict.t("mp.trade.g.orOut"), tk::WARN, lines, Some(dict.t("mp.trade.g.orOut.d"))));
    }
    if !trade.left_out.is_empty() {
        let note = Some(dict.t("mp.trade.g.left.d"));
        groups = groups.push(group(dict.t("mp.trade.g.left"), tk::WARN, names(&trade.left_out), note));
    }
    if trade.site.any() {
        groups = groups.push(group(dict.t("mp.site.g.filters"), tk::MUTED, site_lines(dict, trade.site), None));
    }
    groups.into()
}

/// Os filtros do site que estão ligados, um por linha.
fn site_lines(dict: Dictionary, site: SiteFilters) -> Vec<(String, Option<String>)> {
    let mut lines = Vec::new();
    if site.tier_min > TIER_MIN || site.tier_max < TIER_MAX {
        let range = if site.tier_min == site.tier_max {
            site.tier_min.to_string()
        } else {
            format!("{} {} {}", site.tier_min, dict.t("mp.site.to"), site.tier_max)
        };
        lines.push((dict.t("price.tierShort"), Some(range)));
    }
    if site.rarity != WaystoneRarity::Any {
        let rarity = dict.t(&format!("mp.site.rarity.{}", rarity_key(site.rarity)));
        lines.push((dict.t("mp.site.rarity"), Some(rarity)));
    }
    for (key, flag) in [
        ("mp.site.corrupted", site.corrupted),
        ("mp.site.delirious", site.delirious),
        ("mp.site.sanctified", site.sanctified),
    ] {
        if flag != Flag::Any {
            lines.push((dict.t(key), Some(dict.t(flag_key(flag)))));
        }
    }
    let coin = dict.t(&format!("pob.trade.unit.{}", site.coin.option()));
    if site.price_min > 0 {
        lines.push((dict.t("mp.site.priceMin"), Some(format!("{} {coin}", site.price_min))));
    }
    if site.price_cap() > 0 {
        lines.push((dict.t("mp.site.priceMax"), Some(format!("{} {coin}", site.price_cap()))));
    }
    lines
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::State as Tela;
    use super::*;

    use gde_core::UiLang;

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Search(message))
    }

    #[test]
    fn cada_opcao_mexe_so_na_sua_e_fica_guardada() {
        let mut mesa = Mesa::nova("opcoes");
        let mut tela = Tela::default();
        for message in [
            Message::Avoid(false),
            Message::AvoidSkulls(1),
            Message::Find(false),
            Message::MinStars(2),
            Message::All(true),
            Message::Tier { min: 15, max: 16 },
            Message::PriceMax("5 ex".into()),
            Message::PriceMin("abc".into()),
            Message::Coin(PriceCoin::Chaos),
            Message::Rarity(WaystoneRarity::Rare),
            Message::Corrupted(Flag::No),
            Message::Delirious(Flag::Yes),
            Message::Sanctified(Flag::No),
        ] {
            assert!(matches!(manda(&mut mesa, &mut tela, message), Action::Search(_)));
        }
        let site = SiteFilters {
            tier_min: 15,
            tier_max: 16,
            rarity: WaystoneRarity::Rare,
            corrupted: Flag::No,
            delirious: Flag::Yes,
            sanctified: Flag::No,
            price_min: 0,
            price_max: 5,
            coin: PriceCoin::Chaos,
        };
        let esperado = SearchOptions { avoid: false, avoid_skulls: 1, find: false, min_stars: 2, all: true, site };
        assert_eq!(mesa.log.search(), esperado);
        for message in [Message::More, Message::Detail] {
            assert_eq!(manda(&mut mesa, &mut tela, message), Action::None);
        }
        assert!(tela.search.more && tela.search.detail);
    }

    /// O tier fora da faixa é acertado ao guardar, e o preço só aceita algarismos.
    #[test]
    fn o_tier_e_o_preco_ficam_dentro_da_faixa() {
        let mut mesa = Mesa::nova("faixa");
        let mut tela = Tela::default();
        manda(&mut mesa, &mut tela, Message::Tier { min: 0, max: 99 });
        assert_eq!((mesa.log.search().site.tier_min, mesa.log.search().site.tier_max), (TIER_MIN, TIER_MAX));
        for (digitado, vale) in [("12", 12), ("1a2", 12), ("", 0), ("-7", 7), ("9999999", 99_999)] {
            assert_eq!(price(digitado), vale, "{digitado:?}");
        }
    }

    /// O botão copia a busca que está na tela; sem busca não há o que copiar.
    #[test]
    fn copia_o_texto_que_esta_a_vista() {
        let mut mesa = Mesa::nova("copia");
        let mut tela = Tela::default();
        let texto = built(mesa.cena(UiLang::PtBr, 1200.0)).text;
        assert!(!texto.is_empty(), "de fábrica já há o que buscar");
        let pedido = Message::Copy(texto.clone());
        assert_eq!(manda(&mut mesa, &mut tela, pedido), Action::Copy(texto));
        manda(&mut mesa, &mut tela, Message::Avoid(false));
        manda(&mut mesa, &mut tela, Message::Find(false));
        assert!(built(mesa.cena(UiLang::PtBr, 1200.0)).text.is_empty());
    }

    /// A busca segue o idioma do jogo: em português ela sai com os textos do jogo em português.
    #[test]
    fn o_texto_segue_o_idioma_do_jogo() {
        let mesa = Mesa::nova("idioma");
        let [pt, en] = UiLang::ALL.map(|lang| built(mesa.cena(lang, 1200.0)).text);
        assert_ne!(pt, en);
        assert!(pt.contains("raridade de itens") && en.contains("m rar"), "{pt}\n{en}");
        for texto in [pt, en] {
            assert!(regex_saved::search_len(&texto) <= SEARCH_LIMIT);
        }
    }

    /// "Busca mais curta" grava na config (o card do jogo compara com o mesmo número) e encurta o texto.
    #[test]
    fn a_busca_mais_curta_grava_e_arredonda_o_minimo() {
        let mut mesa = Mesa::nova("curta");
        let mut tela = Tela::default();
        mesa.config.map_info.mins.insert("rarity".into(), 45);
        let antes = built(mesa.cena(UiLang::En, 1200.0)).text;
        assert_eq!(manda(&mut mesa, &mut tela, Message::Short(true)), Action::Save);
        assert!(mesa.config.map_info.round_mins);
        let depois = built(mesa.cena(UiLang::En, 1200.0)).text;
        assert!(depois.len() < antes.len(), "{antes}\n{depois}");
        assert!(antes.contains("4[5-9]") && depois.contains("[4-9]."), "{antes}\n{depois}");
    }

    /// Guardar põe a busca no começo de Meus RegEx com o nome dos dois perfis; a mesma busca não entra duas vezes, e
    /// "no menu rápido" dá o lugar à que já está lá.
    #[test]
    fn guardar_entra_em_meus_regex_uma_vez_so() {
        let mut mesa = Mesa::nova("guardar");
        let mut tela = Tela::default();
        let texto = built(mesa.cena(UiLang::PtBr, 1200.0)).text;
        let antes = mesa.config.regex.saved.len();
        let guarda = |fav| Message::Save { text: texto.clone(), fav };
        assert_eq!(manda(&mut mesa, &mut tela, Message::Save { text: String::new(), fav: false }), Action::None);
        assert_eq!(manda(&mut mesa, &mut tela, guarda(false)), Action::Save);
        let nova = mesa.config.regex.saved[0].clone();
        assert_eq!(mesa.config.regex.saved.len(), antes + 1);
        assert_eq!((nova.name.as_str(), nova.category.as_str(), nova.fav), ("Mapas: Padrão + Currency", "Mapas", Some(false)));
        assert_eq!(nova.variants, std::slice::from_ref(&texto));
        assert!(tela.notice.as_ref().is_some_and(|(aviso, _)| aviso.contains("Mapas: Padrão + Currency")));

        assert_eq!(manda(&mut mesa, &mut tela, guarda(false)), Action::None, "já está guardada");
        assert_eq!(manda(&mut mesa, &mut tela, guarda(true)), Action::Save, "a guardada ganha o lugar no menu");
        assert_eq!(mesa.config.regex.saved.len(), antes + 1);
        assert_eq!(mesa.config.regex.fav_place(&texto), Some(0));
        assert!(tela.notice.as_ref().is_some_and(|(aviso, _)| aviso.contains("F6")), "{:?}", tela.notice);
        assert_eq!(manda(&mut mesa, &mut tela, guarda(true)), Action::None, "já está no menu");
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
        assert!(matches!(tela.search.trade, Trade::Opened(_)));
        tela.tick(agora + Duration::from_secs(1));
        assert!(matches!(tela.search.trade, Trade::Opened(_)), "a linha fica um pouco");
        tela.tick(agora + Duration::from_secs(10));
        assert_eq!(tela.search.trade, Trade::Idle);

        // O site pediu para esperar: o botão volta sozinho quando o prazo passa.
        tela.trade_done(Err(("espere".into(), Some(30))), agora);
        tela.tick(agora + Duration::from_secs(29));
        assert!(matches!(tela.search.trade, Trade::Failed { wait: Some(_), .. }));
        tela.tick(agora + Duration::from_secs(31));
        assert_eq!(tela.search.trade, Trade::Idle);

        // Erro sem prazo fica até o próximo clique.
        tela.trade_done(Err(("sem conexão".into(), None)), agora);
        tela.tick(agora + Duration::from_secs(3600));
        assert!(matches!(tela.search.trade, Trade::Failed { wait: None, .. }));
        assert_eq!(manda(&mut mesa, &mut tela, Message::Trade), Action::Trade);
        assert_eq!(mesa.config, antes, "nada disso grava");
    }

    /// A vista monta com tudo aberto e em cada estado do botão, nos dois idiomas, com e sem busca, e com um filtro do
    /// site em cada estado.
    #[test]
    fn a_vista_monta_em_todo_estado() {
        let mut mesa = Mesa::nova("estados");
        let estados = [
            Trade::Idle,
            Trade::Opening,
            Trade::Opened(Instant::now()),
            Trade::Failed { text: "espere".into(), wait: Some(Instant::now() + std::time::Duration::from_secs(9)) },
            Trade::Failed { text: "sem conexão".into(), wait: None },
        ];
        for desligado in [false, true] {
            let mut tela = Tela::default();
            if desligado {
                manda(&mut mesa, &mut tela, Message::Avoid(false));
                manda(&mut mesa, &mut tela, Message::Find(false));
            } else {
                manda(&mut mesa, &mut tela, Message::Tier { min: 15, max: 15 });
                manda(&mut mesa, &mut tela, Message::PriceMin("9".into()));
                manda(&mut mesa, &mut tela, Message::PriceMax("5".into()));
                manda(&mut mesa, &mut tela, Message::Corrupted(Flag::No));
                manda(&mut mesa, &mut tela, Message::Rarity(WaystoneRarity::Magic));
            }
            for lang in UiLang::ALL {
                for estado in &estados {
                    let tela = State { more: true, detail: true, trade: estado.clone() };
                    for largura in [800.0, 1200.0] {
                        let _ = tela.view(mesa.cena(lang, largura));
                    }
                }
            }
        }
    }
}
