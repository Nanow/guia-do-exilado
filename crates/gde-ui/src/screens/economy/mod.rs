//! A aba Economia — porte de `pages/economy` do app em Electron.
//!
//! Preços do poe.ninja por categoria, com favoritos, gráfico de 7 dias, painel de detalhes e conversor. Só consulta
//! o poe.ninja (uma vez por categoria; o cliente guarda a resposta por 30 min, então "Atualizar" dentro desse prazo
//! não sai para a rede); nada é lido da tela do jogo.
//!
//! A tela não fala com a rede: pede o que precisa por [`Action::Load`] e a raiz roda [`load`], que devolve o resultado
//! como mensagem. As contas são do `gde_core::economy`. Os favoritos vão para `economia.json` na pasta de dados (o
//! app em Electron os guardava no `localStorage`, onde o porte não alcança).

mod chart;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use iced::widget::{button, column, container, image, row, scrollable, text, Column, Row, Space};
use iced::{Alignment, Color, Element, Length, Padding, Task};
use serde_json::{json, Value};

use gde_core::config::AppConfig;
use gde_core::data::NameKind;
use gde_core::economy::{self, Fav, Line, Row as PriceRow, Sort, SortKey, Unit, View, CURRENCY, KINDS};
use gde_core::{Dictionary, GameView, UiLang};
use gde_net::{League, Leagues, NetError, NetErrorKind, NinjaPrices, TradeApi};
use gde_platform::JsonStore;

use crate::motion::{self, Look, Pace};
use crate::net_text;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, DotState, Icon, Touch};

/// Onde o conteúdo começa: à direita da ponta do estandarte (o mesmo das outras abas).
const LEFT: f32 = 100.0;
/// Preços mais velhos que isto são pedidos de novo quando a aba volta a abrir (o cache do poe.ninja é de 30 min).
const STALE_MS: i64 = 30 * 60 * 1000;

/// O que a tela recebe da raiz para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    /// Os nomes do jogo no idioma do jogo (moedas, categorias).
    pub game: GameView<'s>,
}

/// As duas vistas da aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Market,
    Converter,
}

/// Um pedido à rede.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Load {
    Leagues,
    /// Uma categoria do poe.ninja. `quiet`: carregada para a busca olhar em todas; erro aqui não aparece.
    Kind { generation: u64, league: String, kind: String, quiet: bool },
}

#[derive(Debug, Clone)]
pub enum Message {
    /// A aba abriu: na primeira vez, busca as ligas e os preços.
    Opened,
    Leagues(Result<Leagues, NetError>),
    Loaded { generation: u64, kind: String, quiet: bool, result: Result<Option<NinjaPrices>, NetError> },
    Mode(Mode),
    League(String),
    /// O "Mudar a sua liga…" da lista: a liga da checagem de preço mora nas Configurações › Jogo.
    ChangeLeague,
    Refresh,
    Show(View),
    /// O botão de favoritos ao lado da busca: liga e desliga a vista.
    FavoritesView,
    Filter(String),
    Sort(SortKey),
    Fav(String, String),
    Pick(String, String),
    Close,
    OpenNinja,
    From(String),
    To(String),
    Amount(String),
    Swap,
}

/// O que a tela não resolve sozinha.
#[derive(Debug)]
pub enum Action {
    None,
    /// Pedidos à rede: a raiz chama [`load`].
    Load(Vec<Load>),
    /// Abrir a página do item no poe.ninja.
    Open(String),
    /// Abrir as Configurações › Jogo, onde fica a sua liga.
    Settings,
}

#[derive(Debug)]
pub struct State {
    mode: Mode,
    leagues: Vec<League>,
    league: String,
    /// A liga sugerida (a corrente, pelo poe.ninja).
    suggested: String,
    /// A liga da checagem de preço (`price.league`) na última vez que a tela a leu: mudou nas Configurações, a
    /// Economia segue (o app em Electron lia a config a cada visita).
    config_league: String,
    view: View,
    filter: String,
    sort: Sort,
    selected: Option<(String, String)>,
    favs: Vec<Fav>,
    /// Os preços já carregados nesta liga, por categoria.
    data: BTreeMap<String, Vec<PriceRow>>,
    /// As taxas de câmbio (quantos de cada moeda vale um Divine), da categoria das moedas.
    rates: BTreeMap<String, f64>,
    /// As categorias pedidas e ainda sem resposta (para não pedir duas vezes).
    asked: BTreeSet<String>,
    /// Pedidos em andamento que a tela espera (as ligas e a vista) e os silenciosos (a busca em todas).
    pending: usize,
    quiet: usize,
    error: Option<NetError>,
    /// A hora dos preços (ms): a da resposta mais antiga do poe.ninja entre os que estão carregados. Vindos do cache,
    /// é a hora em que o poe.ninja respondeu, não a do clique em "Atualizar".
    updated: Option<i64>,
    /// A resposta mais antiga desde o último `reset`; vira o `updated` quando todos os pedidos terminam.
    oldest: Option<i64>,
    started: bool,
    /// Troca a cada liga nova ou "Atualizar": resposta de uma geração velha é jogada fora.
    generation: u64,
    conv_from: String,
    conv_to: String,
    conv_amount: String,
    /// `economia.json`. Sem ele (testes), os favoritos vivem só na memória.
    store: Option<JsonStore>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            mode: Mode::Market,
            leagues: Vec::new(),
            league: String::new(),
            suggested: String::new(),
            config_league: String::new(),
            view: View::default(),
            filter: String::new(),
            sort: Sort::default(),
            selected: None,
            favs: Vec::new(),
            data: BTreeMap::new(),
            rates: BTreeMap::new(),
            asked: BTreeSet::new(),
            pending: 0,
            quiet: 0,
            error: None,
            updated: None,
            oldest: None,
            started: false,
            generation: 0,
            conv_from: "divine".into(),
            conv_to: "exalted".into(),
            conv_amount: "1".into(),
            store: None,
        }
    }
}

/// Roda os pedidos fora da thread da interface e devolve cada resposta como mensagem.
pub fn load(net: &Arc<dyn TradeApi>, loads: Vec<Load>) -> Task<Message> {
    let lost = || NetError::new(NetErrorKind::Offline);
    Task::batch(loads.into_iter().map(|load| {
        let net = Arc::clone(net);
        match load {
            Load::Leagues => crate::net_task::blocking(move || net.leagues(), move |result| {
                Message::Leagues(result.unwrap_or_else(|| Err(lost())))
            }),
            Load::Kind { generation, league, kind, quiet } => {
                let asked = kind.clone();
                crate::net_task::blocking(move || net.ninja(&league, &asked), move |result| Message::Loaded {
                    generation,
                    kind,
                    quiet,
                    result: result.unwrap_or_else(|| Err(lost())),
                })
            }
        }
    }))
}

impl State {
    /// Abre com os favoritos guardados em `economia.json`. Não grava nada.
    pub fn open(store: JsonStore) -> Self {
        let file = store.read().unwrap_or(Value::Null);
        let favs: Vec<Fav> = match &file["favs"] {
            Value::Array(list) => list.iter().filter_map(|fav| serde_json::from_value(fav.clone()).ok()).collect(),
            _ => Vec::new(),
        };
        // Com favoritos, a tela abre neles (como no app em Electron).
        let view = if favs.is_empty() { View::default() } else { View::Favorites };
        Self { favs, view, store: Some(store), ..Self::default() }
    }

    fn save(&self) {
        let Some(store) = &self.store else { return };
        // Por cima do que já estava: chave que este app não conhece volta intacta.
        let mut file = store.read().filter(Value::is_object).unwrap_or_else(|| json!({}));
        file["favs"] = json!(self.favs);
        let _ = store.write(&file);
    }

    fn busy(&self) -> bool {
        self.pending + self.quiet > 0
    }

    /// Joga fora os preços e as respostas a caminho: a próxima leva é de uma geração nova.
    fn reset(&mut self) {
        self.data.clear();
        self.rates.clear();
        self.asked.clear();
        self.pending = 0;
        self.quiet = 0;
        self.oldest = None;
        self.generation += 1;
    }

    /// Pede as categorias que a vista precisa e ainda não chegaram.
    fn load_view(&mut self) -> Action {
        self.error = None;
        let kinds: Vec<String> = economy::needed(&self.view, &self.favs)
            .into_iter()
            .filter(|kind| !self.data.contains_key(kind) && !self.asked.contains(kind))
            .collect();
        if kinds.is_empty() {
            return Action::None;
        }
        self.pending += kinds.len();
        Action::Load(kinds.into_iter().map(|kind| self.ask(kind, false)).collect())
    }

    fn ask(&mut self, kind: String, quiet: bool) -> Load {
        self.asked.insert(kind.clone());
        Load::Kind { generation: self.generation, league: self.league.clone(), kind, quiet }
    }

    /// As linhas de uma categoria que chegou.
    fn arrive(&mut self, kind: &str, prices: &NinjaPrices) {
        // Sem a hora da resposta (um cliente de mentira), vale a da chegada.
        let at = i64::try_from(prices.fetched_at).ok().filter(|&at| at > 0).unwrap_or_else(crate::progress::now_ms);
        self.oldest = Some(self.oldest.map_or(at, |old| old.min(at)));
        let ex_rate = prices.rates.get("exalted").copied();
        if kind == CURRENCY || self.rates.is_empty() {
            self.rates = prices.rates.clone();
        }
        let rows = prices
            .lines
            .iter()
            .map(|(id, line)| {
                let line = Line {
                    id,
                    name: &line.name,
                    value: line.value,
                    change: line.change,
                    spark: &line.spark,
                    details_id: &line.details_id,
                    variant: &line.variant,
                };
                PriceRow::new(kind, &line, ex_rate)
            })
            .collect();
        self.data.insert(kind.to_owned(), rows);
    }

    pub fn update(&mut self, message: Message, config: &mut AppConfig) -> Action {
        match message {
            Message::Opened => {
                if self.started {
                    let wanted = config.price.league.clone();
                    if wanted != self.config_league && !self.leagues.is_empty() {
                        self.config_league = wanted.clone();
                        let id = if self.leagues.iter().any(|l| l.id == wanted) { wanted } else { self.suggested.clone() };
                        return self.update(Message::League(id), config);
                    }
                    // O app em Electron montava a tela de novo a cada visita. Aqui ela fica, e os preços com mais de
                    // 30 min (o tempo do cache do poe.ninja) são pedidos de novo ao voltar à aba.
                    let stale = self.updated.is_some_and(|at| crate::progress::now_ms() - at >= STALE_MS);
                    if stale && !self.busy() {
                        return self.update(Message::Refresh, config);
                    }
                    return Action::None;
                }
                self.started = true;
                self.pending += 1;
                Action::Load(vec![Load::Leagues])
            }
            Message::Leagues(result) => {
                self.pending = self.pending.saturating_sub(1);
                match result {
                    Ok(leagues) => {
                        // A liga da checagem de preço; vazia (ou que não existe mais), a sugerida.
                        self.config_league = config.price.league.clone();
                        self.suggested = leagues.suggested.clone();
                        let wanted = &config.price.league;
                        self.league = if !wanted.is_empty() && leagues.list.iter().any(|l| &l.id == wanted) {
                            wanted.clone()
                        } else {
                            leagues.suggested.clone()
                        };
                        self.leagues = leagues.list;
                        self.load_view()
                    }
                    Err(err) => {
                        self.error = Some(err);
                        Action::None
                    }
                }
            }
            Message::Loaded { generation, kind, quiet, result } => {
                if generation != self.generation {
                    return Action::None;
                }
                self.asked.remove(&kind);
                if quiet {
                    self.quiet = self.quiet.saturating_sub(1);
                } else {
                    self.pending = self.pending.saturating_sub(1);
                }
                match result {
                    Ok(Some(prices)) => self.arrive(&kind, &prices),
                    Ok(None) => {}
                    // A busca em todas as categorias é um extra: falhar nela não vira aviso.
                    Err(err) if !quiet => self.error = Some(err),
                    Err(_) => {}
                }
                // A hora da resposta mais antiga, não a da chegada: vindos do cache, os preços podem ter até 30 min.
                if !self.busy() && self.error.is_none() {
                    if let Some(at) = self.oldest {
                        self.updated = Some(at);
                    }
                }
                Action::None
            }
            Message::Mode(mode) => {
                self.mode = mode;
                Action::None
            }
            Message::ChangeLeague => Action::Settings,
            Message::League(id) => {
                if id == self.league {
                    return Action::None;
                }
                self.league = id;
                self.selected = None;
                self.reset();
                self.load_view()
            }
            Message::Refresh => {
                self.reset();
                // Sem liga (as ligas falharam), começa de novo por elas.
                if self.league.is_empty() {
                    self.error = None;
                    self.pending += 1;
                    return Action::Load(vec![Load::Leagues]);
                }
                self.load_view()
            }
            Message::Show(view) => {
                self.view = view;
                self.selected = None;
                self.load_view()
            }
            Message::FavoritesView => {
                let view = if self.view == View::Favorites { View::default() } else { View::Favorites };
                self.update(Message::Show(view), config)
            }
            Message::Filter(text) => {
                self.filter = text;
                if self.filter.trim().is_empty() || self.league.is_empty() {
                    return Action::None;
                }
                // Ao digitar, carrega as categorias que faltam, para a busca olhar em todas.
                let missing: Vec<String> = KINDS
                    .iter()
                    .map(|kind| kind.id.to_owned())
                    .filter(|kind| !self.data.contains_key(kind) && !self.asked.contains(kind))
                    .collect();
                if missing.is_empty() {
                    return Action::None;
                }
                self.quiet += missing.len();
                Action::Load(missing.into_iter().map(|kind| self.ask(kind, true)).collect())
            }
            Message::Sort(key) => {
                self.sort = self.sort.click(key);
                Action::None
            }
            Message::Fav(kind, id) => {
                economy::toggle_fav(&mut self.favs, &kind, &id);
                self.save();
                Action::None
            }
            Message::Pick(kind, id) => {
                self.selected = Some((kind, id));
                Action::None
            }
            Message::Close => {
                self.selected = None;
                Action::None
            }
            Message::OpenNinja => match self.detail() {
                Some(row) => Action::Open(economy::ninja_url(&self.league, &row.kind, &row.details_id)),
                None => Action::None,
            },
            Message::From(id) => {
                self.conv_from = id;
                Action::None
            }
            Message::To(id) => {
                self.conv_to = id;
                Action::None
            }
            Message::Amount(text) => {
                // Só o que pode virar número (dígitos, um separador): o resto nem entra no campo.
                if text.chars().all(|c| c.is_ascii_digit() || c == '.' || c == ',') && text.len() <= 16 {
                    self.conv_amount = text;
                }
                Action::None
            }
            Message::Swap => {
                std::mem::swap(&mut self.conv_from, &mut self.conv_to);
                Action::None
            }
        }
    }

    fn currency(&self) -> &[PriceRow] {
        self.data.get(CURRENCY).map(Vec::as_slice).unwrap_or_default()
    }

    fn detail(&self) -> Option<&PriceRow> {
        let (kind, id) = self.selected.as_ref()?;
        self.data.get(kind)?.iter().find(|row| &row.id == id)
    }

    fn conversion(&self) -> Option<f64> {
        let find = |id: &str| self.currency().iter().find(|row| row.id == id);
        let (from, to) = (find(&self.conv_from)?, find(&self.conv_to)?);
        economy::convert(economy::parse_amount(&self.conv_amount), from.div, to.div)
    }

    // ───────────────────────── desenho ─────────────────────────

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let theme = scene.theme;
        let body = match self.mode {
            Mode::Market => self.market(&scene),
            Mode::Converter => self.converter(&scene),
        };
        let head = container(self.head(&scene)).padding(Padding { left: theme.px(LEFT), right: theme.px(34.0), ..Padding::ZERO });
        column![
            head,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            container(body).height(Length::Fill).padding(Padding {
                top: theme.px(18.0),
                right: theme.px(34.0),
                bottom: theme.px(8.0),
                left: theme.px(LEFT),
            }),
            self.foot(&scene),
        ]
        .into()
    }

    /// A sua liga: a da checagem de preço (`price.league`) ou, sem ela, a corrente (o "automático").
    fn your_league<'s>(&'s self, config: &'s AppConfig) -> &'s str {
        let saved = config.price.league.as_str();
        if !saved.is_empty() && self.leagues.iter().any(|league| league.id == saved) {
            saved
        } else {
            &self.suggested
        }
    }

    /// "Ver liga": a Economia mostra qualquer liga sem mexer na sua; a sua vem marcada e, no fim, o caminho até as
    /// Configurações › Jogo, onde ela muda.
    fn league_options(&self, scene: &Scene<'_>) -> Vec<Named> {
        let yours = self.your_league(scene.config);
        let mut options: Vec<Named> = self
            .leagues
            .iter()
            .map(|league| Named {
                id: league.id.clone(),
                label: if league.id == yours {
                    scene.dict.tp("eco.yourLeague", &[("league", &league.text)])
                } else {
                    league.text.clone()
                },
            })
            .collect();
        options.push(Named { id: CHANGE_LEAGUE.into(), label: scene.dict.t("eco.changeLeague") });
        options
    }

    fn current_league(&self, scene: &Scene<'_>) -> Option<Named> {
        self.league_options(scene).into_iter().find(|option| option.id == self.league)
    }

    /// As duas vistas, a liga e o "Atualizar".
    fn head<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = *scene;
        let tab = |mode: Mode, icon: Icon, key: &str| {
            let active = self.mode == mode;
            let tint = if active { tk::COPPER_2 } else { tk::MUTED };
            button(
                row![
                    widgets::glyph(theme, icon, theme.px(16.0), tint),
                    text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Md)),
                ]
                .spacing(theme.px(8.0))
                .height(Length::Fill)
                .align_y(Alignment::Center),
            )
            .height(Length::Fixed(theme.px(44.0)))
            .padding(0)
            .on_press(Message::Mode(mode))
            .style(move |_, status| button::Style {
                background: None,
                text_color: if active {
                    tk::TITLE
                } else if Touch::of(status).lit() {
                    tk::EMBER
                } else {
                    tk::TEXT_2
                },
                ..Default::default()
            })
        };
        let tabs = row![tab(Mode::Market, Icon::Coins, "eco.tab.currency"), tab(Mode::Converter, Icon::Layers, "eco.tab.converter")]
            .spacing(theme.px(28.0));
        let selected = Some(match self.mode {
            Mode::Market => 0,
            Mode::Converter => 1,
        });
        let mut right = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
        if !self.leagues.is_empty() {
            right = right
                .push(widgets::eyebrow(theme, &dict.t("eco.viewLeague")))
                .push(widgets::select(theme, self.league_options(scene), self.current_league(scene), |option: Named| {
                    if option.id == CHANGE_LEAGUE {
                        Message::ChangeLeague
                    } else {
                        Message::League(option.id)
                    }
                }));
        } else {
            // Sem a lista (a rede falhou), o caminho até a sua liga continua à mão.
            right = right.push(widgets::accent_link(theme, dict.t("eco.changeLeague"), Message::ChangeLeague));
        }
        let refresh = (!self.busy()).then_some(Message::Refresh);
        right = right.push(widgets::tool(theme, Icon::Reset, tk::TEXT_2, dict.t("eco.refresh"), refresh));
        row![motion::marker(pace, Look::Line, selected, tabs), Space::new().width(Length::Fill), right]
            .height(Length::Fixed(theme.px(60.0)))
            .align_y(Alignment::Center)
            .into()
    }

    /// Cotações, busca, categorias, tabela e o painel de detalhes.
    fn market<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let mut page = Column::new().spacing(theme.px(14.0));
        if let Some(err) = &self.error {
            page = page.push(say(theme, net_text::error_text(dict, err), Fs::Md, tk::DANGER));
        }
        let quotes = self.quotes(scene);
        if let Some(quotes) = quotes {
            page = page.push(quotes);
        }
        let fav_on = self.view == View::Favorites;
        let fav_btn = button(
            row![
                widgets::glyph(theme, if fav_on { Icon::StarFull } else { Icon::Star }, theme.px(15.0), tk::EDGE),
                text(dict.t("eco.favorites")).font(tk::body_font()).size(theme.fs(Fs::Md)),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([theme.px(9.0), theme.px(16.0)]))
        .on_press(Message::FavoritesView)
        .style(move |_, status| chip_skin(Touch::of(status), fav_on));
        page = page.push(
            row![
                container(widgets::search_field(theme, &dict.t("eco.search"), &self.filter, Message::Filter))
                    .width(Length::Fill),
                fav_btn,
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        );
        let mut main = Row::new().spacing(theme.px(18.0)).height(Length::Fill);
        main = main.push(self.categories(scene));
        main = main.push(container(self.table(scene)).width(Length::Fill));
        if let Some(row) = self.detail() {
            main = main.push(self.detail_panel(scene, row));
        }
        page.push(main).into()
    }

    /// Os cartões do alto: Divine e Chaos em Exalted, Mirror em Divine.
    fn quotes<'a>(&'a self, scene: &Scene<'a>) -> Option<Element<'a, Message>> {
        let Scene { theme, dict, game, .. } = *scene;
        let quotes = economy::quotes(self.currency(), self.rates.get("exalted").copied());
        if quotes.is_empty() {
            return None;
        }
        let cards = quotes.into_iter().fold(Row::new().spacing(theme.px(12.0)), |cards, quote| {
            let unit = match quote.unit {
                Unit::Ex => orb_word(game, "Exalted Orb"),
                Unit::Div => orb_word(game, "Divine Orb"),
            };
            let value = format!("{} {unit}", economy::format_amount(quote.amount, dict.lang()));
            let card = column![
                say(theme, price_name(game, &quote.row.name), Fs::Sm, tk::MUTED),
                say(theme, value, Fs::Lg, tk::TITLE),
            ]
            .spacing(theme.px(2.0));
            let mut face = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
            if let Some(icon) = item_icon(game, &quote.row.name, theme.px(34.0)) {
                face = face.push(icon);
            }
            cards.push(card_box(theme, face.push(card).into()))
        });
        Some(cards.into())
    }

    /// A lista das categorias, com os favoritos no topo.
    fn categories<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, game, .. } = *scene;
        let item = |label: String, extra: Option<String>, message: Message, active: bool| {
            let mut face = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
            face = face.push(text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).width(Length::Fill));
            if let Some(extra) = extra {
                face = face.push(say(theme, extra, Fs::Xs, tk::MUTED));
            }
            button(face)
                .width(Length::Fill)
                .padding(Padding::from([theme.px(6.0), theme.px(12.0)]))
                .on_press(message)
                .style(move |_, status| side_skin(Touch::of(status), active))
        };
        let mut list = Column::new().spacing(theme.px(2.0));
        list = list.push(container(widgets::eyebrow(theme, &dict.t("eco.categories"))).padding(Padding {
            bottom: theme.px(6.0),
            ..Padding::ZERO
        }));
        list = list.push(item(
            dict.t("eco.favorites"),
            Some(self.favs.len().to_string()),
            Message::Show(View::Favorites),
            self.view == View::Favorites,
        ));
        for kind in KINDS {
            let active = self.view == View::Kind(kind.id.to_owned());
            list = list.push(item(
                game.term(&format!("kind.{}", kind.id)).to_owned(),
                None,
                Message::Show(View::Kind(kind.id.to_owned())),
                active,
            ));
        }
        scrollable(list)
            .width(Length::Fixed(theme.px(210.0)))
            .height(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .into()
    }

    /// O título, o cabeçalho com as colunas que ordenam e as linhas.
    fn table<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, game, .. } = *scene;
        let searching = !self.filter.trim().is_empty();
        let title = if searching {
            dict.t("eco.results")
        } else {
            match &self.view {
                View::Favorites => dict.t("eco.favorites"),
                View::Kind(kind) => game.term(&format!("kind.{kind}")).to_owned(),
            }
        };
        let localized = |name: &str| price_name(game, name);
        let rows = economy::visible(&self.data, &self.view, &self.favs, &self.filter, self.sort, localized);

        let head_btn = |label: String, key: SortKey, width: Length, right: bool| {
            let content = format!("{label} {}", self.sort.arrow(key)).trim_end().to_owned();
            let label = text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).width(Length::Fill);
            let label = if right { label.align_x(iced::alignment::Horizontal::Right) } else { label };
            button(label)
                .width(width)
                .padding(0)
                .on_press(Message::Sort(key))
                .style(|_, status| button::Style {
                    background: None,
                    text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::MUTED },
                    ..Default::default()
                })
        };
        let (w_num, w_chart, w_change) = (theme.px(84.0), theme.px(78.0), theme.px(62.0));
        let star_w = theme.px(30.0);
        let header = row![
            Space::new().width(Length::Fixed(star_w)),
            head_btn(dict.t("eco.item"), SortKey::Name, Length::Fill, false),
            head_btn(orb_word(game, "Divine Orb"), SortKey::Div, Length::Fixed(w_num), true),
            head_btn(orb_word(game, "Exalted Orb"), SortKey::Ex, Length::Fixed(w_num), true),
            say(theme, dict.t("eco.chart"), Fs::Sm, tk::MUTED)
                .width(Length::Fixed(w_chart))
                .align_x(iced::alignment::Horizontal::Right),
            head_btn(dict.t("eco.week"), SortKey::Change, Length::Fixed(w_change), true),
        ]
        .spacing(theme.px(10.0))
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .align_y(Alignment::Center);

        let lang = dict.lang();
        let selected = self.selected.as_ref();
        let mut lines = Column::new().spacing(theme.px(2.0));
        for price in &rows {
            let fav = economy::is_fav(&self.favs, &price.kind, &price.id);
            let star = widgets::ghost_btn(
                theme,
                if fav { Icon::StarFull } else { Icon::Star },
                theme.px(15.0),
                iced::Size::new(star_w, star_w),
                if fav { tk::EDGE } else { tk::LINE_2 },
                Some(Message::Fav(price.kind.clone(), price.id.clone())),
            );
            let mut name = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
            name = name.push(icon_slot(game, &price.name, theme.px(32.0)));
            name = name.push(say(theme, widgets::ellipsis(&localized(&price.name), 42), Fs::Md, tk::TEXT));
            if let Some(rarity) = price.rarity_term() {
                name = name.push(say(theme, game.term(rarity).to_owned(), Fs::Xs, tk::MUTED));
            }
            if searching {
                name = name.push(say(theme, game.term(&format!("kind.{}", price.kind)).to_owned(), Fs::Xs, tk::MUTED));
            }
            let up = price.change.unwrap_or(0.0) >= 0.0;
            let spark: Element<'a, Message> = chart::spark(theme, &price.series, up)
                .unwrap_or_else(|| Space::new().into());
            let change_color = match price.change {
                Some(change) if change.round() > 0.0 => tk::OK,
                Some(change) if change.round() < 0.0 => tk::DANGER,
                _ => tk::MUTED,
            };
            let number = |value: String, color: Color, width: f32| {
                say(theme, value, Fs::Md, color).width(Length::Fixed(width)).align_x(iced::alignment::Horizontal::Right)
            };
            let line = row![
                star,
                container(name).width(Length::Fill),
                number(economy::format_amount(price.div, lang), tk::EDGE, w_num),
                number(price.ex.map_or_else(|| "—".to_owned(), |ex| economy::format_amount(ex, lang)), tk::TEXT_2, w_num),
                container(spark).width(Length::Fixed(w_chart)).align_x(iced::alignment::Horizontal::Right),
                number(economy::format_change(price.change), change_color, w_change),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center);
            let active = selected.is_some_and(|(kind, id)| kind == &price.kind && id == &price.id);
            lines = lines.push(
                button(line)
                    .width(Length::Fill)
                    .padding(Padding::from([theme.px(3.0), theme.px(10.0)]))
                    .on_press(Message::Pick(price.kind.clone(), price.id.clone()))
                    .style(move |_, status| side_skin(Touch::of(status), active)),
            );
        }
        if rows.is_empty() {
            let key = if self.busy() {
                "eco.loading"
            } else if self.view == View::Favorites && !searching {
                "eco.noFav"
            } else {
                "eco.none"
            };
            lines = lines.push(container(say(theme, dict.t(key), Fs::Md, tk::MUTED)).padding(theme.px(14.0)));
        }
        column![
            text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
            header,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            scrollable(lines).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail),
        ]
        .spacing(theme.px(6.0))
        .into()
    }

    /// O painel de detalhes do item escolhido.
    fn detail_panel<'a>(&'a self, scene: &Scene<'a>, price: &'a PriceRow) -> Element<'a, Message> {
        let Scene { theme, dict, game, .. } = *scene;
        let lang = dict.lang();
        let fav = economy::is_fav(&self.favs, &price.kind, &price.id);
        let side = theme.px(32.0);
        let rarity = price.rarity_term().map(|term| format!("{} · ", game.term(term))).unwrap_or_default();
        let place = format!("{rarity}{} · {}", game.term(&format!("kind.{}", price.kind)), self.league);
        let title = column![
            text(price_name(game, &price.name))
                .font(tk::title_font())
                .size(theme.fs(Fs::Lg))
                .color(tk::TITLE),
            say(theme, place, Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(2.0))
        .width(Length::Fill);
        let actions = row![
            widgets::ghost_btn(
                theme,
                if fav { Icon::StarFull } else { Icon::Star },
                theme.px(18.0),
                iced::Size::new(side, side),
                if fav { tk::EDGE } else { tk::MUTED },
                Some(Message::Fav(price.kind.clone(), price.id.clone())),
            ),
            widgets::link(theme, dict.t("eco.close"), Message::Close),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
        // Com o ícone, ele e os botões ficam numa linha e o nome desce para a largura inteira do painel (ao lado de
        // um ícone grande, o nome quebrava até em "Orbe Exaltado").
        let head: Element<'a, Message> = match item_icon(game, &price.name, theme.px(64.0)) {
            Some(icon) => column![
                row![icon, Space::new().width(Length::Fill), actions].align_y(Alignment::Start),
                title,
            ]
            .spacing(theme.px(10.0))
            .into(),
            None => row![title, actions].spacing(theme.px(8.0)).align_y(Alignment::Center).into(),
        };
        let value = |amount: String, unit: String| {
            card_box(
                theme,
                column![say(theme, amount, Fs::Xl, tk::EDGE), say(theme, unit, Fs::Sm, tk::MUTED)]
                    .spacing(theme.px(2.0))
                    .into(),
            )
        };
        let values = row![
            container(value(economy::format_amount(price.div, lang), game.game_name("Divine Orb", Some(NameKind::Items))))
                .width(Length::Fill),
            container(value(
                price.ex.map_or_else(|| "—".to_owned(), |ex| economy::format_amount(ex, lang)),
                game.game_name("Exalted Orb", Some(NameKind::Items)),
            ))
            .width(Length::Fill),
        ]
        .spacing(theme.px(10.0));
        let up = price.change.unwrap_or(0.0) >= 0.0;
        let now = crate::progress::now_ms();
        let count = price.series.len();
        let day = |index: usize| day_label(dict, now, count.saturating_sub(1 + index));
        let week = chart::week(theme, &price.series, up, |value| economy::format_amount(value, lang), day);
        let mut panel = column![head, values].spacing(theme.px(14.0));
        match week {
            Some(week) => {
                panel = panel.push(
                    row![
                        say(theme, dict.t("eco.variation"), Fs::Sm, tk::MUTED).width(Length::Fill),
                        say(theme, economy::format_change(price.change), Fs::Md, chart::trend(up)),
                    ]
                    .align_y(Alignment::Center),
                );
                panel = panel.push(week);
            }
            None => panel = panel.push(say(theme, dict.t("eco.noChart"), Fs::Md, tk::MUTED)),
        }
        panel = panel.push(widgets::wide_btn(theme, Icon::Compass, dict.t("eco.openNinja"), Some(Message::OpenNinja), false));
        // A folga à direita é o lugar da barra de rolagem, que fica por cima do conteúdo.
        let panel = container(panel).padding(Padding { right: theme.px(12.0), ..Padding::ZERO });
        container(scrollable(panel).direction(widgets::slim_bar()).style(widgets::slim_rail))
            .width(Length::Fixed(theme.px(360.0)))
            .height(Length::Fill)
            .padding(theme.px(16.0))
            .style(|_| container::Style {
                background: Some(iced::Background::Color(tk::PANEL)),
                border: iced::Border { color: tk::LINE, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS) },
                ..Default::default()
            })
            .into()
    }

    /// O conversor de moedas.
    fn converter<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, game, .. } = *scene;
        let mut page = Column::new().spacing(theme.px(18.0)).max_width(theme.px(860.0));
        if let Some(err) = &self.error {
            page = page.push(say(theme, net_text::error_text(dict, err), Fs::Md, tk::DANGER));
        }
        page = page.push(text(dict.t("eco.converter")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE));
        if self.currency().is_empty() {
            let key = if self.busy() { "eco.loading" } else { "eco.none" };
            return page.push(say(theme, dict.t(key), Fs::Md, tk::MUTED)).into();
        }
        let mut options: Vec<Named> = self
            .currency()
            .iter()
            .map(|row| Named { id: row.id.clone(), label: game.game_name(&row.name, Some(NameKind::Items)) })
            .collect();
        options.sort_by_key(|option| option.label.to_lowercase());
        let pick = |id: &str| options.iter().find(|option| option.id == id).cloned();
        let icon = |id: &str| {
            let name = self.currency().iter().find(|row| row.id == id).map_or("", |row| row.name.as_str());
            icon_slot(game, name, theme.px(48.0))
        };
        let from = column![
            widgets::select(theme, options.clone(), pick(&self.conv_from), |option: Named| Message::From(option.id)),
            widgets::field(theme, "0", &self.conv_amount, Message::Amount),
        ]
        .spacing(theme.px(10.0))
        .width(Length::Fill);
        let result = self.conversion().map_or_else(|| "—".to_owned(), |value| economy::format_amount(value, dict.lang()));
        let to = column![
            widgets::select(theme, options.clone(), pick(&self.conv_to), |option: Named| Message::To(option.id)),
            container(say(theme, result, Fs::Xl, tk::EDGE))
                .width(Length::Fill)
                .padding(Padding::from([theme.px(6.0), theme.px(14.0)]))
                .style(|_| container::Style {
                    background: Some(iced::Background::Color(tk::PANEL)),
                    border: iced::Border { color: tk::LINE, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                }),
        ]
        .spacing(theme.px(10.0))
        .width(Length::Fill);
        let side = |icon: Element<'a, Message>, side: Column<'a, Message>| {
            row![icon, side].spacing(theme.px(10.0)).align_y(Alignment::Center).width(Length::Fill)
        };
        let (from, to) = (side(icon(&self.conv_from), from), side(icon(&self.conv_to), to));
        let swap = widgets::small_btn(theme, dict.t("eco.swap"), Message::Swap, false);
        page.push(row![from, swap, to].spacing(theme.px(16.0)).align_y(Alignment::Center)).into()
    }

    /// O rodapé: o crédito ao poe.ninja e a hora dos preços.
    fn foot<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = *scene;
        let mut note = dict.t("eco.refreshNote");
        if let Some(at) = self.updated {
            note = format!("{note} · {} {}", dict.t("eco.updatedAt"), clock(dict.lang(), at));
        }
        let dot = if self.error.is_some() {
            DotState::Bad
        } else if self.busy() {
            DotState::Idle
        } else {
            DotState::On
        };
        container(
            row![
                widgets::status_dot(theme, pace, dot),
                say(theme, dict.t("eco.source"), Fs::Sm, tk::TEXT_2),
                Space::new().width(Length::Fill),
                say(theme, note, Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        )
        .padding(Padding { top: theme.px(6.0), right: theme.px(34.0), bottom: theme.px(10.0), left: theme.px(LEFT) })
        .into()
    }
}

/// O id da última opção de "Ver liga", que não é liga: abre as Configurações › Jogo. Nenhuma liga do site tem um id
/// assim (começa com um caractere de controle).
const CHANGE_LEAGUE: &str = "\u{1}settings";

/// Uma opção de lista: o id e o que aparece.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    id: String,
    label: String,
}

impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// O nome de uma linha no idioma do jogo. As tábuas são bases de item, não moedas: o nome delas está na outra lista.
fn price_name(game: GameView<'_>, en: &str) -> String {
    let known = game.data.pt_name(en, Some(NameKind::Items)).is_some();
    game.game_name(en, Some(if known { NameKind::Items } else { NameKind::Bases }))
}

/// Um texto da tela.
fn say<'a>(theme: Theme, content: String, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// A moeda pelo nome oficial sem a palavra "Orb"/"Orbe": "Divine"/"Divino", "Exalted"/"Exaltado". É o título da
/// coluna e a unidade das cotações — um encurtamento só com as palavras do nome oficial.
pub(crate) fn orb_word(game: GameView<'_>, en: &str) -> String {
    let name = game.game_name(en, Some(NameKind::Items));
    let words: Vec<&str> = name.split_whitespace().filter(|word| !matches!(*word, "Orb" | "Orbe")).collect();
    if words.is_empty() {
        name
    } else {
        words.join(" ")
    }
}

/// O dia de `days_ago` dias atrás, como no gráfico do app em Electron ("02 de dez", "Dec 02").
fn day_label(dict: Dictionary, now: i64, days_ago: usize) -> String {
    let moment = gde_platform::local_time::local(now - days_ago as i64 * 86_400_000);
    let months = dict.t("eco.months");
    let month = months.split(',').nth(moment.month.saturating_sub(1) as usize).unwrap_or_default().trim().to_owned();
    dict.tp("eco.dayMonth", &[("d", &format!("{:02}", moment.day)), ("m", &month)])
}

/// A hora em que os preços chegaram: "01:23" ou "01:23 AM".
fn clock(lang: UiLang, at: i64) -> String {
    let moment = gde_platform::local_time::local(at);
    match lang {
        UiLang::PtBr => format!("{:02}:{:02}", moment.hour, moment.minute),
        UiLang::En => {
            let half = if moment.hour < 12 { "AM" } else { "PM" };
            let hour = match moment.hour % 12 {
                0 => 12,
                hour => hour,
            };
            format!("{hour:02}:{:02} {half}", moment.minute)
        }
    }
}

/// Uma caixa de painel (cotação, valor).
fn card_box<'a>(theme: Theme, content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .padding(Padding::from([theme.px(8.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::PANEL)),
            border: iced::Border { color: tk::LINE, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// O ícone de um item pelo nome em inglês, embutido no executável; `None` quando o app não tem o dele.
fn item_icon<'a>(game: GameView<'_>, english: &str, side: f32) -> Option<Element<'a, Message>> {
    crate::game_icons::by_name(&game.data.icons, english)
        .map(|handle| image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into())
}

/// O lugar do ícone numa lista: a imagem, ou um quadrado vazio do mesmo tamanho (o `.ph` do app em Electron), para os
/// nomes ficarem alinhados.
fn icon_slot<'a>(game: GameView<'_>, english: &str, side: f32) -> Element<'a, Message> {
    item_icon(game, english, side).unwrap_or_else(|| {
        container(Space::new())
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .style(|_| container::Style {
                background: Some(iced::Background::Color(tk::BG)),
                border: iced::Border { color: tk::LINE, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
            .into()
    })
}

/// Item do menu e linha da tabela: o aberto leva o degradê de "você está aqui".
fn side_skin(touch: Touch, active: bool) -> button::Style {
    let background = if active {
        Some(tk::here())
    } else if touch.lit() {
        Some(iced::Background::Color(tk::with_alpha(Color::WHITE, 0.03)))
    } else {
        None
    };
    button::Style {
        background,
        text_color: if active {
            tk::TITLE
        } else if touch.lit() {
            tk::EMBER
        } else {
            tk::TEXT_2
        },
        border: iced::Border { radius: iced::border::Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    }
}

/// O botão de favoritos ao lado da busca: aceso quando a vista é a dos favoritos.
fn chip_skin(touch: Touch, on: bool) -> button::Style {
    let border = if on || touch.lit() { tk::COPPER_DIM } else { tk::LINE_2 };
    button::Style {
        background: Some(iced::Background::Color(if on {
            tk::with_alpha(tk::FORGE_BOTTOM, 0.6)
        } else {
            tk::with_alpha(Color::WHITE, 0.03)
        })),
        text_color: if on { tk::TITLE } else { tk::TEXT_2 },
        border: iced::Border { color: border, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_net::NinjaLine;

    fn config() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    fn leagues() -> Leagues {
        Leagues {
            list: vec![
                League { id: "Runes of Aldur".into(), text: "Runes of Aldur".into() },
                League { id: "Standard".into(), text: "Standard".into() },
            ],
            suggested: "Runes of Aldur".into(),
        }
    }

    fn prices() -> NinjaPrices {
        let mut lines = BTreeMap::new();
        let line = |name: &str, value: f64, change: Option<f64>| NinjaLine {
            name: name.into(),
            value,
            change,
            details_id: name.to_lowercase().replace(' ', "-"),
            spark: vec![Some(0.0), Some(change.unwrap_or(0.0))],
            ..NinjaLine::default()
        };
        lines.insert("divine".to_owned(), line("Divine Orb", 1.0, None));
        lines.insert("exalted".to_owned(), line("Exalted Orb", 0.002169, Some(18.43)));
        lines.insert("chaos".to_owned(), line("Chaos Orb", 0.1305, Some(0.09)));
        NinjaPrices { rates: BTreeMap::from([("exalted".to_owned(), 461.0)]), primary: "divine".into(), lines, fetched_at: 0 }
    }

    fn kinds(action: &Action) -> Vec<(String, bool)> {
        match action {
            Action::Load(loads) => loads
                .iter()
                .filter_map(|load| match load {
                    Load::Kind { kind, quiet, .. } => Some((kind.clone(), *quiet)),
                    Load::Leagues => None,
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Abre a aba e responde as ligas e as moedas.
    fn aberta(state: &mut State, config: &mut AppConfig) {
        assert!(matches!(state.update(Message::Opened, config), Action::Load(ref l) if l == &[Load::Leagues]));
        let action = state.update(Message::Leagues(Ok(leagues())), config);
        assert_eq!(kinds(&action), [("Currency".to_owned(), false)]);
        let generation = state.generation;
        state.update(Message::Loaded { generation, kind: "Currency".into(), quiet: false, result: Ok(Some(prices())) }, config);
    }

    #[test]
    fn abre_uma_vez_e_usa_a_liga_sugerida() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        assert_eq!(state.league, "Runes of Aldur");
        assert!(matches!(state.update(Message::Opened, &mut config), Action::None), "abrir de novo não pede nada");
        assert_eq!(state.currency().len(), 3);
        assert!(!state.busy());
        assert!(state.updated.is_some());
        let chaos = state.currency().iter().find(|r| r.id == "chaos").unwrap();
        assert!((chaos.ex.unwrap() - 0.1305 * 461.0).abs() < 1e-9);
        // Voltar à aba com os preços de mais de 30 min pede de novo.
        state.updated = Some(crate::progress::now_ms() - STALE_MS - 1);
        assert_eq!(kinds(&state.update(Message::Opened, &mut config)), [("Currency".to_owned(), false)]);
    }

    #[test]
    fn a_hora_dos_precos_e_a_da_resposta_mais_antiga_do_poe_ninja() {
        let (mut state, mut config) = (State::default(), config());
        state.update(Message::Opened, &mut config);
        state.update(Message::Leagues(Ok(leagues())), &mut config);
        // Do cache: o poe.ninja respondeu há 20 min, e é essa a hora dos preços, não a da chegada.
        let then = crate::progress::now_ms() - 20 * 60 * 1000;
        let at = |ms: i64| NinjaPrices { fetched_at: ms as u64, ..prices() };
        let generation = state.generation;
        let loaded = |kind: &str, ms: i64, quiet: bool| Message::Loaded {
            generation,
            kind: kind.into(),
            quiet,
            result: Ok(Some(at(ms))),
        };
        state.update(loaded("Currency", then, false), &mut config);
        assert_eq!(state.updated, Some(then));
        // As categorias que chegam agora (a busca em todas) não escondem a mais antiga.
        let missing = kinds(&state.update(Message::Filter("orb".into()), &mut config));
        assert!(!missing.is_empty());
        for (kind, quiet) in &missing {
            state.update(loaded(kind, crate::progress::now_ms(), *quiet), &mut config);
        }
        assert!(!state.busy());
        assert_eq!(state.updated, Some(then));
        // "Atualizar" com tudo vindo do cache continua na mesma hora.
        state.update(Message::Refresh, &mut config);
        let generation = state.generation;
        state.update(Message::Loaded { generation, kind: "Currency".into(), quiet: false, result: Ok(Some(at(then))) }, &mut config);
        assert_eq!(state.updated, Some(then));
    }

    #[test]
    fn a_liga_da_checagem_de_preco_vale_quando_existe() {
        let (mut state, mut config) = (State::default(), config());
        config.price.league = "Standard".into();
        state.update(Message::Opened, &mut config);
        state.update(Message::Leagues(Ok(leagues())), &mut config);
        assert_eq!(state.league, "Standard");
        let (mut outra, mut config) = (State::default(), self::config());
        config.price.league = "Liga que acabou".into();
        outra.update(Message::Opened, &mut config);
        outra.update(Message::Leagues(Ok(leagues())), &mut config);
        assert_eq!(outra.league, "Runes of Aldur");
    }

    /// "Ver liga" só muda o que a Economia mostra: a sua liga continua a da checagem de preço, e "Mudar a sua liga…"
    /// leva às Configurações sem trocar a liga à vista.
    #[test]
    fn ver_outra_liga_nao_muda_a_sua() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        assert_eq!(state.your_league(&config), "Runes of Aldur", "sem liga gravada, a sua é a corrente");
        state.update(Message::League("Standard".into()), &mut config);
        assert_eq!((state.league.as_str(), config.price.league.as_str()), ("Standard", ""));
        assert!(matches!(state.update(Message::ChangeLeague, &mut config), Action::Settings));
        assert_eq!(state.league, "Standard");
        config.price.league = "Standard".into();
        assert_eq!(state.your_league(&config), "Standard");
        assert!(!state.leagues.iter().any(|league| league.id == CHANGE_LEAGUE));
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            assert!(dict.tp("eco.yourLeague", &[("league", "Standard")]).contains("Standard"));
            assert!(dict.has("eco.viewLeague") && dict.has("eco.changeLeague"));
        }
    }

    #[test]
    fn a_liga_mudada_nas_configuracoes_vale_ao_voltar() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        // Escolhida aqui mesmo: voltar à aba não desfaz.
        state.update(Message::League("Standard".into()), &mut config);
        assert!(matches!(state.update(Message::Opened, &mut config), Action::None));
        assert_eq!(state.league, "Standard");
        // Mudada nas Configurações: a Economia segue.
        config.price.league = "Runes of Aldur".into();
        let action = state.update(Message::Opened, &mut config);
        assert_eq!(state.league, "Runes of Aldur");
        assert_eq!(kinds(&action), [("Currency".to_owned(), false)]);
        // Apagada (a sugerida).
        config.price.league = String::new();
        state.update(Message::League("Standard".into()), &mut config);
        state.update(Message::Opened, &mut config);
        assert_eq!(state.league, "Runes of Aldur");
    }

    #[test]
    fn categoria_ja_carregada_nao_e_pedida_de_novo() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        let action = state.update(Message::Show(View::Kind("Runes".into())), &mut config);
        assert_eq!(kinds(&action), [("Runes".to_owned(), false)]);
        // Enquanto a resposta não chega, voltar e ir de novo não pede outra vez.
        state.update(Message::Show(View::default()), &mut config);
        let action = state.update(Message::Show(View::Kind("Runes".into())), &mut config);
        assert!(kinds(&action).is_empty());
    }

    #[test]
    fn resposta_de_uma_liga_antiga_e_jogada_fora() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        let old = state.generation;
        let action = state.update(Message::League("Standard".into()), &mut config);
        assert_eq!(kinds(&action), [("Currency".to_owned(), false)]);
        assert!(state.currency().is_empty(), "os preços da liga anterior saem");
        state.update(Message::Loaded { generation: old, kind: "Currency".into(), quiet: false, result: Ok(Some(prices())) }, &mut config);
        assert!(state.currency().is_empty(), "resposta velha não entra");
        assert!(state.busy(), "o pedido novo segue esperado");
    }

    #[test]
    fn o_erro_aparece_e_atualizar_tenta_de_novo() {
        let (mut state, mut config) = (State::default(), config());
        state.update(Message::Opened, &mut config);
        state.update(Message::Leagues(Err(NetError::new(NetErrorKind::Offline))), &mut config);
        assert_eq!(state.error.as_ref().map(|e| e.kind.clone()), Some(NetErrorKind::Offline));
        assert!(matches!(state.update(Message::Refresh, &mut config), Action::Load(ref l) if l == &[Load::Leagues]));
        assert!(state.error.is_none());
    }

    #[test]
    fn as_tabuas_tem_uma_linha_por_raridade_com_o_nome_da_base() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        state.update(Message::Show(View::Kind("PrecursorTablets".into())), &mut config);
        let tablet = |variant: &str| NinjaLine {
            name: "Overseer Tablet".into(),
            value: 0.5,
            variant: variant.into(),
            ..NinjaLine::default()
        };
        let lines = BTreeMap::from([("normal".to_owned(), tablet("Normal")), ("rare".to_owned(), tablet("Rare"))]);
        let tablets = NinjaPrices { lines, ..prices() };
        let generation = state.generation;
        state.update(
            Message::Loaded { generation, kind: "PrecursorTablets".into(), quiet: false, result: Ok(Some(tablets)) },
            &mut config,
        );
        let rows = &state.data["PrecursorTablets"];
        assert_eq!(rows.iter().map(PriceRow::rarity_term).collect::<Vec<_>>(), [Some("rarity.normal"), Some("rarity.rare")]);
        let data = gde_core::GameData::load().unwrap();
        let game = data.view(UiLang::PtBr, gde_core::config::GameNames::Pt);
        assert_eq!(price_name(game, &rows[0].name), "Tábua do Supervisor", "o nome está nas bases");
        assert_eq!(price_name(game, "Divine Orb"), "Orbe Divino");
        assert_eq!(price_name(game, "Nome Novo"), "Nome Novo");
    }

    #[test]
    fn a_busca_carrega_as_outras_categorias_em_silencio() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        let action = state.update(Message::Filter("orb".into()), &mut config);
        let asked = kinds(&action);
        assert_eq!(asked.len(), KINDS.len() - 1, "todas menos as moedas, que já chegaram");
        assert!(asked.iter().all(|(_, quiet)| *quiet));
        // Uma falha silenciosa não vira aviso.
        let generation = state.generation;
        state.update(
            Message::Loaded { generation, kind: "Runes".into(), quiet: true, result: Err(NetError::new(NetErrorKind::Offline)) },
            &mut config,
        );
        assert!(state.error.is_none());
        // Digitar mais não pede de novo o que está a caminho.
        assert!(kinds(&state.update(Message::Filter("orbs".into()), &mut config)).len() <= 1);
    }

    #[test]
    fn os_favoritos_vao_para_o_arquivo_e_voltam() {
        let dir = std::env::temp_dir().join(format!("gde-economia-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("economia.json"), r#"{"outra":1}"#).unwrap();
        let mut config = config();
        let mut state = State::open(JsonStore::new(&dir, "economia"));
        assert_eq!(state.view, View::default(), "sem favoritos, abre nas moedas");
        state.update(Message::Fav("Currency".into(), "chaos".into()), &mut config);
        let file: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("economia.json")).unwrap()).unwrap();
        assert_eq!(file["favs"], json!([{ "k": "Currency", "id": "chaos" }]));
        assert_eq!(file["outra"], 1, "chave desconhecida fica");
        let reaberta = State::open(JsonStore::new(&dir, "economia"));
        assert_eq!(reaberta.favs.len(), 1);
        assert_eq!(reaberta.view, View::Favorites, "com favoritos, abre neles");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_conversor_e_a_pagina_do_poe_ninja() {
        let (mut state, mut config) = (State::default(), config());
        aberta(&mut state, &mut config);
        // 1 Divine em Exalted.
        assert!((state.conversion().unwrap() - 1.0 / 0.002169).abs() < 1e-6);
        state.update(Message::Swap, &mut config);
        assert!((state.conversion().unwrap() - 0.002169).abs() < 1e-9);
        state.update(Message::Amount("2,5".into()), &mut config);
        assert!((state.conversion().unwrap() - 2.5 * 0.002169).abs() < 1e-9);
        state.update(Message::Amount("abc".into()), &mut config);
        assert_eq!(state.conv_amount, "2,5", "texto que não é número nem entra");
        assert!(matches!(state.update(Message::OpenNinja, &mut config), Action::None), "sem item escolhido");
        state.update(Message::Pick("Currency".into(), "chaos".into()), &mut config);
        match state.update(Message::OpenNinja, &mut config) {
            Action::Open(url) => assert_eq!(url, "https://poe.ninja/poe2/economy/runesofaldur/currency/chaos-orb"),
            other => panic!("esperava abrir a página, veio {other:?}"),
        }
    }

    #[test]
    fn a_unidade_encurta_o_nome_oficial() {
        let data = gde_core::GameData::load().unwrap();
        let en = data.view(UiLang::PtBr, gde_core::config::GameNames::En);
        let pt = data.view(UiLang::PtBr, gde_core::config::GameNames::Pt);
        assert_eq!(orb_word(en, "Divine Orb"), "Divine");
        assert_eq!(orb_word(pt, "Divine Orb"), "Divino");
        assert_eq!(orb_word(pt, "Exalted Orb"), "Exaltado");
    }

    #[test]
    fn o_dia_do_grafico_nos_dois_idiomas() {
        // 02/12/2026 ao meio-dia UTC: o dia não muda em fuso nenhum do Brasil.
        let at = 1_796_212_800_000;
        let pt = day_label(Dictionary::new(UiLang::PtBr), at, 0);
        let en = day_label(Dictionary::new(UiLang::En), at, 1);
        assert_eq!(pt, "02 de dez");
        assert_eq!(en, "Dec 01");
    }
}
