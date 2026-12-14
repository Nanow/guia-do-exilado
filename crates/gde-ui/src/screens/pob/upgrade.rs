//! PoB2 → Buscar upgrade (Fase C5 de `docs/PLANO_COMPARADOR_POB2.md`, com o desenho da C3): busca anúncios no site de
//! trade público e simula cada um na build pelo PoB2.
//!
//! A tela tem dois momentos, os dois no molde da bancada do Craft (o canvas "PoB2 — nova versão, com o espaço do
//! Upgrader", 10/12/2026): nos filtros, os slots da build numa coluna (cada um com o item que a build usa e a figura
//! dele), a busca no meio e, à direita, os quatro passos da busca, que viram o progresso enquanto ela roda; nos
//! resultados, os slots estreitos, os anúncios no meio e o anúncio escolhido à direita, com o mesmo veredito do card.
//! Quem roda a busca é o [`crate::upgrade_search`], numa thread que o app abre com o [`Action::Start`]; a tela só lê o
//! progresso a cada pulso.
//!
//! O que o item precisa ter (os modificadores que o jogador exige, por slot) é desenhado pelo [`super::wanted`].
//!
//! Fica para depois (o canvas tem): "Outra conta do PoB2" (somar contas além do DPS e do EHP), proibir um modificador e
//! "Avaliar uma busca sua" (um link do site).

use std::collections::HashMap;
use std::sync::Arc;

use iced::border::Radius;
use iced::widget::{button, column, container, image, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::{AppConfig, GameNames, Listing, WantedMod};
use gde_core::data::GameData;
use gde_core::pob::{self, BuildSummary};
use gde_core::pob::trade::{ListingPrice, StatWeight, WeightOptions, DEFAULT_STAT_WEIGHTS};
use gde_core::pob::upgrade::{
    self as pob_upgrade, counts, menu_slot, price_text, slot_of_class, sort_candidates, Candidate, ItemHead, PriceUnit, Side, Sort,
    UpgradeFilters, ANON_MODS, DEFAULT_PAGES, DEFAULT_SLOT, MAX_PAGES, SLOTS,
};
use gde_core::pob::wanted::{Relax, SlotMod, Want};
use gde_core::price::check::{on_site, search_url, trade_url, Presence};
use gde_core::{Dictionary, UiLang};

use super::look;
use super::wanted::{self, SlotWants};
use crate::comparator;
use crate::motion::Pace;
use crate::overlays::pob_card::{self, PobCommand};
use crate::screens::tools::card_head;
use crate::theme::{self as tk, Fs, Theme};
use crate::upgrade_search::{Found, Progress, SearchProblem, Shared, Step};
use crate::widgets::{self, Icon};

/// Quantos anúncios a lista mostra antes do "Mostrar todos".
const LIST_TOP: usize = 6;
/// O passo dos pesos ("O que a busca valoriza").
const WEIGHT_STEP: f64 = 0.05;

/// Os tipos de anúncio, na ordem da checagem de preço.
const LISTINGS: [Listing; 4] = [Listing::Securable, Listing::Available, Listing::Online, Listing::Any];

/// Uma opção de lista: o texto na tela e o valor.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice<T> {
    label: String,
    value: T,
}

impl<T: Copy> Choice<T> {
    pub fn new(label: String, value: T) -> Self {
        Self { label, value }
    }

    pub(super) fn value(&self) -> T {
        self.value
    }
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// O slot escolhido na grade (o nome do PoB2).
    Slot(String),
    Listing(Choice<Listing>),
    MaxPrice(String),
    Unit(Choice<PriceUnit>),
    Pages(u8),
    Sort(Choice<Sort>),
    /// Abre ou fecha a lista de modificadores do slot, à direita.
    Mods,
    ModSearch(String),
    /// Exige este modificador, ou deixa de exigir.
    Want(&'static SlotMod),
    WantMin(&'static SlotMod, f64),
    /// "Exigir o que o item já tem".
    WantAll,
    WantNone,
    /// Todos, ou pelo menos tantos.
    AtLeast(Choice<Option<u32>>),
    /// Ninguém vende: afrouxa isto e busca de novo.
    Relax(Relax),
    Advanced,
    Weight(usize, f64),
    ResetWeights,
    Wearable(bool),
    ClearItem,
    Start,
    Stop,
    /// "Mudar filtros": volta aos filtros sem perder os resultados.
    Edit,
    /// "Voltar aos resultados": dos filtros de volta aos resultados da busca anterior.
    Results,
    Select(usize),
    ShowAll,
    Card(PobCommand),
    OpenSite,
    BuyFor(usize),
    Compare(usize),
    Copy(usize),
}

/// O que buscar (o app junta o PoB2, a build, a liga e a rede).
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub slot: String,
    pub item: Option<String>,
    pub weights: Vec<StatWeight>,
    pub options: WeightOptions,
    pub filters: UpgradeFilters,
    /// O que o item precisa ter, e quantos bastam (`None`: todos).
    pub wanted: Vec<Want>,
    pub at_least: Option<usize>,
    /// Só o que a build consegue usar (o filtro de requisitos com os atributos da build).
    pub wearable: bool,
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    /// O que o item precisa ter mudou: fica no `config.json`.
    SaveConfig,
    Start(Box<Ask>),
    /// O mesmo que os dois: o jogador afrouxou o que exigia, e a busca sai de novo.
    Relaxed(Box<Ask>),
    Stop,
    Open(String),
    /// Leva o item à subaba Comparar.
    Compare(String),
    Copy(String),
}

/// O que a coluna da direita mostra nos filtros.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Panel {
    /// O passo a passo da busca.
    #[default]
    Steps,
    /// A lista de modificadores do slot.
    Mods,
    Advanced,
}

impl Panel {
    /// O botão do painel: abre, ou volta ao passo a passo.
    fn toggled(self, panel: Self) -> Self {
        if self == panel { Self::Steps } else { panel }
    }
}

#[derive(Debug)]
pub struct State {
    /// O slot escolhido (o nome do PoB2: `Helmet`, `Ring 1`).
    slot: String,
    /// O item copiado no jogo (pelo popup), que fica no slot durante a conta dos pesos.
    item: Option<String>,
    item_name: Option<String>,
    /// A classe dele, em inglês: diz de que tipo de arma é a lista de modificadores.
    item_class: Option<String>,
    /// `None`: o da checagem de preço.
    listing: Option<Listing>,
    max_price: String,
    unit: PriceUnit,
    pages: u8,
    sort: Sort,
    panel: Panel,
    mod_search: String,
    weights: Vec<StatWeight>,
    wearable: bool,
    running: Option<Arc<Shared>>,
    progress: Progress,
    result: Option<Result<Found, SearchProblem>>,
    editing: bool,
    selected: usize,
    all: bool,
    more: bool,
    notice: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            slot: DEFAULT_SLOT.to_owned(),
            item: None,
            item_name: None,
            item_class: None,
            listing: None,
            max_price: String::new(),
            unit: PriceUnit::Exalted,
            pages: DEFAULT_PAGES,
            sort: Sort::Gain,
            panel: Panel::Steps,
            mod_search: String::new(),
            weights: StatWeight::defaults(),
            wearable: true,
            running: None,
            progress: Progress::default(),
            result: None,
            editing: true,
            selected: 0,
            all: false,
            more: false,
            notice: None,
        }
    }
}

/// O que a tela precisa para se desenhar.
pub struct Scene<'a> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'a AppConfig,
    /// O nome da build escolhida na subaba Comparar (`None`: nenhuma).
    pub build: Option<String>,
    /// O resumo da build escolhida: os itens de cada slot, para a grade.
    pub summary: Option<&'a BuildSummary>,
    /// Os dados do jogo: as figuras dos itens e das moedas.
    pub data: &'a GameData,
}

impl State {
    /// Abre a busca para este slot (do "Buscar upgrade para…" da subaba Comparar). A arma do segundo conjunto vira a do
    /// primeiro no menu: o motor escolhe o conjunto em uso.
    pub fn pick_slot(&mut self, slot: &str) {
        menu_slot(slot).clone_into(&mut self.slot);
        self.clear_item();
        self.mod_search.clear();
        self.editing = true;
    }

    fn clear_item(&mut self) {
        self.item = None;
        self.item_name = None;
        self.item_class = None;
    }

    /// O item copiado no jogo, pelo "Buscar upgrade" do popup: o slot sai da classe dele (em inglês).
    pub fn from_item(&mut self, text: String, class: &str) {
        if let Some(slot) = slot_of_class(class) {
            slot.clone_into(&mut self.slot);
        }
        let head = comparator::Head::read(&text);
        self.item_name = Some(if head.base.is_empty() || head.base == head.name {
            head.name
        } else {
            format!("{}, {}", head.name, head.base)
        });
        self.item = Some(text);
        self.item_class = Some(class.to_owned());
        self.mod_search.clear();
        self.editing = true;
    }

    pub fn running(&self) -> bool {
        self.running.is_some()
    }

    /// A thread da busca começou.
    pub fn started(&mut self, shared: Arc<Shared>) {
        self.running = Some(shared);
        self.progress = Progress::default();
        self.notice = None;
    }

    /// O pulso do app: lê o progresso da thread.
    pub fn tick(&mut self) {
        if let Some(shared) = &self.running {
            self.progress = shared.progress();
        }
    }

    /// A busca acabou (ou parou).
    pub fn finished(&mut self, result: Result<Found, SearchProblem>) {
        self.running = None;
        self.selected = 0;
        self.all = false;
        self.more = false;
        self.result = Some(result.map(|mut found| {
            sort_candidates(&mut found.candidates, self.sort);
            found
        }));
        // O motor pode ter levado o item copiado para a outra mão (o cetro na mão do cetro): o menu acompanha.
        if let Some(Ok(found)) = &self.result {
            let slot = menu_slot(&found.weights.slot);
            if SLOTS.contains(&slot) {
                slot.clone_into(&mut self.slot);
            }
        }
        self.editing = !matches!(self.result, Some(Ok(_)));
    }

    /// Uma frase curta embaixo do cabeçalho dos resultados (item copiado, busca do anúncio que não abriu).
    pub fn notice(&mut self, text: String) {
        self.notice = Some(text);
    }

    fn found(&self) -> Option<&Found> {
        self.result.as_ref().and_then(|result| result.as_ref().ok())
    }

    fn candidate(&self, index: usize) -> Option<&Candidate> {
        self.found()?.candidates.get(index)
    }

    /// O que o jogador exige do item do slot escolhido.
    fn wants<'a>(&'a self, config: &AppConfig, build: Option<&'a BuildSummary>) -> SlotWants<'a> {
        SlotWants::read(&self.slot, self.item_class.as_deref(), build, &config.pob)
    }

    /// O pedido da busca, com os filtros da tela e o que o slot exige.
    fn ask(&self, config: &AppConfig, build: Option<&BuildSummary>) -> Box<Ask> {
        let SlotWants { wants, at_least, .. } = self.wants(config, build);
        let filters = UpgradeFilters {
            listing: self.listing.unwrap_or(config.price.listing),
            max_price: parse_price(&self.max_price),
            unit: self.unit,
            pages: self.pages,
            ..UpgradeFilters::default()
        };
        Box::new(Ask {
            slot: self.slot.clone(),
            item: self.item.clone(),
            weights: StatWeight::sanitize(&self.weights),
            options: WeightOptions::default(),
            filters,
            wanted: wants,
            at_least,
            wearable: self.wearable,
        })
    }

    /// Uma mudança no que o item do slot precisa ter. O que é exigido fica na config, por slot, e vale para todas as
    /// builds.
    fn want(&self, change: Message, config: &mut AppConfig, build: Option<&BuildSummary>) -> Action {
        let now = self.wants(config, build);
        let full = now.full();
        let (first, keep) = match &change {
            Message::Want(spec) => (spec.first(now.worn_value(spec)), Vec::new()),
            Message::WantAll => (0.0, now.to_keep()),
            _ => (0.0, Vec::new()),
        };
        config.pob.edit_wanted(&self.slot, |slot| match change {
            Message::Want(spec) => {
                let before = slot.mods.len();
                slot.mods.retain(|wanted| wanted.key != spec.key);
                if slot.mods.len() == before && !full {
                    slot.mods.push(WantedMod { key: spec.key.clone(), min: first });
                }
            }
            Message::WantMin(spec, min) => {
                if let Some(wanted) = slot.mods.iter_mut().find(|wanted| wanted.key == spec.key) {
                    wanted.min = min;
                }
            }
            Message::WantAll => {
                slot.mods.extend(keep.into_iter().map(|want| WantedMod { key: want.spec.key.clone(), min: want.min }));
            }
            Message::WantNone => slot.mods.clear(),
            Message::AtLeast(choice) => slot.at_least = choice.value,
            Message::Relax(Relax::AtLeast(n)) => slot.at_least = u32::try_from(n).ok(),
            Message::Relax(Relax::Lower(want)) => {
                if let Some(wanted) = slot.mods.iter_mut().find(|wanted| wanted.key == want.spec.key) {
                    wanted.min = want.min;
                }
            }
            Message::Relax(Relax::Drop(spec)) => slot.mods.retain(|wanted| wanted.key != spec.key),
            _ => {}
        });
        Action::SaveConfig
    }

    pub fn update(&mut self, message: Message, config: &mut AppConfig, build: Option<&BuildSummary>) -> Action {
        match message {
            Message::Slot(slot) => self.pick_slot(&slot),
            Message::Listing(choice) => self.listing = Some(choice.value),
            Message::MaxPrice(value) => self.max_price = value.chars().filter(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).take(8).collect(),
            Message::Unit(choice) => self.unit = choice.value,
            Message::Pages(pages) => self.pages = pages.clamp(1, MAX_PAGES),
            Message::Sort(choice) => {
                self.sort = choice.value;
                self.selected = 0;
                if let Some(Ok(found)) = &mut self.result {
                    sort_candidates(&mut found.candidates, self.sort);
                }
            }
            Message::Mods => self.panel = self.panel.toggled(Panel::Mods),
            Message::ModSearch(query) => self.mod_search = query,
            Message::Want(_)
            | Message::WantMin(..)
            | Message::WantAll
            | Message::WantNone
            | Message::AtLeast(_) => return self.want(message, config, build),
            Message::Relax(_) => {
                if self.running.is_some() {
                    return Action::None;
                }
                // O slot da busca feita, que pode não ser mais o escolhido na lista.
                if let Some(slot) = self.found().map(|found| menu_slot(&found.weights.slot)).filter(|slot| SLOTS.contains(slot)) {
                    self.slot = slot.to_owned();
                }
                self.want(message, config, build);
                return Action::Relaxed(self.ask(config, build));
            }
            Message::Advanced => self.panel = self.panel.toggled(Panel::Advanced),
            Message::Weight(index, value) => {
                if let Some(weight) = self.weights.get_mut(index) {
                    weight.weight = (value.clamp(0.0, 1.0) * 100.0).round() / 100.0;
                }
            }
            Message::ResetWeights => self.weights = StatWeight::defaults(),
            Message::Wearable(on) => self.wearable = on,
            Message::ClearItem => self.clear_item(),
            Message::Start => {
                if self.running.is_some() {
                    return Action::None;
                }
                return Action::Start(self.ask(config, build));
            }
            Message::Stop => {
                if let Some(shared) = &self.running {
                    shared.stop();
                }
                return Action::Stop;
            }
            Message::Edit => self.editing = true,
            Message::Results => self.editing = self.found().is_none(),
            Message::Select(index) => {
                self.selected = index;
                self.more = false;
            }
            Message::ShowAll => self.all = true,
            Message::Card(PobCommand::More) => self.more = !self.more,
            Message::Card(_) => {}
            Message::OpenSite => {
                if let Some(found) = self.found() {
                    let url = trade_url(&found.league, &found.search_id);
                    if !url.is_empty() {
                        return Action::Open(on_site(&url, config.ui.game_names));
                    }
                }
            }
            Message::BuyFor(index) => {
                let Some(found) = self.found() else { return Action::None };
                let Some(candidate) = found.candidates.get(index) else { return Action::None };
                // A busca do anúncio vai no próprio endereço: abre na hora, sem pedido ao site.
                let body = pob_upgrade::listing_search(&found.body, &candidate.listing, &found.weights.category);
                let mut url = search_url(&found.league, &body["query"]);
                if url.is_empty() {
                    url = trade_url(&found.league, &found.search_id);
                }
                if !url.is_empty() {
                    return Action::Open(on_site(&url, config.ui.game_names));
                }
            }
            Message::Compare(index) => {
                if let Some(candidate) = self.candidate(index) {
                    return Action::Compare(candidate.listing.item_text.clone());
                }
            }
            Message::Copy(index) => {
                if let Some(candidate) = self.candidate(index) {
                    return Action::Copy(candidate.listing.item_text.clone());
                }
            }
        }
        Action::None
    }

    /// A subaba no molde da bancada (o canvas "PoB2 — nova versão, com o espaço do Upgrader", 10/12/2026). Nos filtros,
    /// três colunas: os slots da build com o item de cada um, a busca no site de trade (os filtros e o botão) e, à
    /// direita, o passo a passo, o progresso ou os filtros avançados. Nos resultados: os slots numa coluna estreita, os
    /// anúncios e o anúncio escolhido.
    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let theme = scene.theme;
        let results = !self.editing && self.found().is_some();
        let (left, right) = if results { (240.0, 400.0) } else { (look::LEFT_COLUMN, look::RIGHT_COLUMN) };
        let (center, side) = if results {
            (self.listings_column(&scene), self.chosen_column(&scene))
        } else {
            (self.search_column(&scene), self.side_column(&scene))
        };
        row![
            container(self.slots_column(&scene, results)).width(Length::Fixed(theme.px(left))).height(Length::Fill),
            container(center).width(Length::Fill).height(Length::Fill),
            container(side).width(Length::Fixed(theme.px(right))).height(Length::Fill),
        ]
        .spacing(theme.px(16.0))
        .height(Length::Fill)
        .into()
    }

    // ── os filtros ──

    /// Os slots da build, cada um com a figura e o nome do item que ela usa nele. Nos resultados, a coluna estreita, com
    /// o resumo da busca e o "Mudar filtros" no pé.
    fn slots_column<'a>(&'a self, scene: &Scene<'a>, narrow: bool) -> Element<'a, Message> {
        let (theme, dict, config, data) = (scene.theme, scene.dict, scene.config, scene.data);
        let game = config.ui.game_names;
        let mut list = Column::new().spacing(theme.px(6.0));
        let mut wanting = false;
        for slot in SLOTS {
            let pictures = (scene.summary, data);
            let on = self.slot == slot;
            let class = self.item_class.as_deref().filter(|_| on);
            let wants = wanted::count(slot, class, scene.summary, &config.pob);
            wanting |= wants > 0;
            list = list.push(slot_line(theme, dict, game, slot, on, pictures, wants, narrow));
        }
        let foot = match self.found() {
            Some(found) if narrow => self.search_summary(theme, dict, config, found),
            _ => {
                let hint = look::say(theme, dict.t("pob.trade.slot.hint"), Fs::Xs, tk::MUTED);
                let count = wanting.then(|| look::say(theme, dict.t("pob.want.slot.hint"), Fs::Xs, tk::MUTED));
                Column::new().spacing(theme.px(4.0)).push(hint).push(count).into()
            }
        };
        look::frame(theme, look::column_title(theme, &dict.t("pob.trade.slot")), look::scroll(theme, list), Some(foot))
    }

    /// O pé da coluna dos slots nos resultados: a liga, o tipo de anúncio, o preço máximo e as páginas da busca feita,
    /// com o "Mudar filtros".
    fn search_summary<'a>(&self, theme: Theme, dict: Dictionary, config: &AppConfig, found: &Found) -> Element<'a, Message> {
        let lang = config.ui.lang;
        let listing = self.listing.unwrap_or(config.price.listing);
        let mut summary = vec![found.league.clone(), dict.t(&format!("price.listing.{}", listing.option()))];
        if let Some(max) = parse_price(&self.max_price) {
            let price = ListingPrice { amount: max, currency: self.unit.option().to_owned(), kind: String::new() };
            summary.push(dict.tp("pob.trade.res.upTo", &[("price", &price_text(&price, lang))]));
        }
        summary.push(plural(dict, "pob.trade.res.pages", usize::from(found.pages)));
        let required = wanted::summary(dict, config.ui.game_names, &found.asked);
        Column::new()
            .spacing(theme.px(8.0))
            .push(look::say(theme, summary.join(" · "), Fs::Xs, tk::MUTED))
            .push(required.map(|line| look::say(theme, line, Fs::Xs, tk::MUTED)))
            .push(widgets::small_action_btn(theme, Icon::Sliders, dict.t("pob.trade.res.change"), Message::Edit))
            .into()
    }

    /// A busca no site de trade: para que build, o item copiado (quando veio do popup), os filtros, a liga e, no pé, os
    /// filtros avançados e o botão de buscar.
    fn search_column<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let (theme, dict, pace, config) = (scene.theme, scene.dict, scene.pace, scene.config);
        let game = config.ui.game_names;
        let listings: Vec<Choice<Listing>> = LISTINGS
            .iter()
            .map(|listing| Choice { label: dict.t(&format!("price.listing.{}", listing.option())), value: *listing })
            .collect();
        let listing = self.listing.unwrap_or(config.price.listing);
        let listing_now = listings.iter().find(|choice| choice.value == listing).cloned();
        let units: Vec<Choice<PriceUnit>> =
            PriceUnit::ALL.iter().map(|unit| Choice { label: unit_name(dict, *unit), value: *unit }).collect();
        let unit_now = units.iter().find(|choice| choice.value == self.unit).cloned();
        let sorts = sort_choices(dict);
        let sort_now = sorts.iter().find(|choice| choice.value == self.sort).cloned();
        let league = if config.price.league.trim().is_empty() {
            dict.t("set.price.league.auto")
        } else {
            config.price.league.clone()
        };

        let intro = dict.tp("pob.trade.intro", &[("build", scene.build.as_deref().unwrap_or("—"))]);
        let mut body = Column::new().spacing(theme.px(18.0)).push(look::say(theme, intro, Fs::Md, tk::TEXT_2));
        if let Some(name) = &self.item_name {
            body = body.push(
                row![
                    look::say(theme, dict.tp("pob.trade.fromItem", &[("item", name)]), Fs::Sm, tk::EDGE).width(Length::Fill),
                    widgets::link(theme, dict.t("pob.trade.fromItem.clear"), Message::ClearItem),
                ]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center),
            );
        }

        let price = row![
            container(widgets::field(theme, &dict.t("pob.trade.anyPrice"), &self.max_price, Message::MaxPrice))
                .width(Length::Fixed(theme.px(110.0))),
            widgets::select(theme, units, unit_now, Message::Unit),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
        let now = self.pages.clamp(1, MAX_PAGES);
        let pages = widgets::plain_stepper(
            theme,
            pace,
            now.to_string(),
            (now > 1).then(|| Message::Pages(now - 1)),
            (now < MAX_PAGES).then(|| Message::Pages(now + 1)),
        );
        let listings_count = usize::from(now) * pob_upgrade::PAGE_SIZE;
        let filters = column![
            row![
                labeled(theme, dict.t("pob.trade.maxPrice"), price.into(), 1),
                labeled(theme, dict.t("price.listing"), widgets::select(theme, listings, listing_now, Message::Listing), 1),
            ]
            .spacing(theme.px(16.0)),
            row![
                labeled(theme, dict.tp("pob.trade.pagesCount", &[("n", &listings_count.to_string())]), pages, 1),
                labeled(theme, dict.t("pob.trade.sortBy"), widgets::select(theme, sorts, sort_now, Message::Sort), 1),
            ]
            .spacing(theme.px(16.0)),
        ]
        .spacing(theme.px(14.0));
        body = body.push(
            column![
                look::caption(theme, &dict.t("pob.trade.filters"), tk::COPPER),
                filters,
            ]
            .spacing(theme.px(10.0)),
        );
        let wants = self.wants(config, scene.summary);
        body = body
            .push(wanted::section(theme, dict, game, &wants, self.panel == Panel::Mods && self.running.is_none()))
            .push(look::say(theme, dict.tp("pob.trade.league.line", &[("league", &league)]), Fs::Sm, tk::MUTED));
        if self.panel == Panel::Advanced && self.running.is_none() {
            let summary = self.advanced_summary(dict);
            body = body.push(look::copper_note(theme, dict.tp("pob.trade.adv.open", &[("summary", &summary)])));
        }
        if let (Some(Err(problem)), None) = (&self.result, &self.running) {
            body = body.push(problem_view(theme, dict, pace, problem));
        }

        let busy = self.running.is_some();
        let label = if busy {
            dict.t("pob.trade.searching")
        } else {
            dict.tp("pob.trade.searchFor", &[("slot", &pob::slot_name(&self.slot, game))])
        };
        let mut go = widgets::btn(theme, label, Message::Start, true);
        if busy {
            go = go.on_press_maybe(None);
        }
        let mut foot = Row::new()
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center)
            .push(widgets::action_toggle(theme, Icon::Sliders, dict.t("pob.trade.adv.toggle"), self.panel == Panel::Advanced, Message::Advanced));
        if self.found().is_some() && !busy {
            foot = foot.push(widgets::link(theme, dict.t("pob.trade.res.back"), Message::Results));
        }
        let foot = foot.push(Space::new().width(Length::Fill)).push(go);
        look::frame(theme, look::column_title(theme, &dict.t("pob.trade.title")), look::scroll(theme, body), Some(foot.into()))
    }

    /// A coluna da direita nos filtros: o progresso da busca que roda, a lista de modificadores, os filtros avançados
    /// (quando abertos) ou o passo a passo.
    fn side_column<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let (theme, dict, pace) = (scene.theme, scene.dict, scene.pace);
        let wants = self.wants(scene.config, scene.summary);
        let steps = look::column_title(theme, &dict.t("pob.trade.steps.title"));
        if self.running.is_some() {
            return look::lit_frame(theme, steps, look::scroll(theme, self.progress_view(theme, dict)), None);
        }
        if self.panel == Panel::Mods && !wants.list.is_empty() {
            return wanted::panel(theme, dict, scene.config.ui.game_names, &wants, &self.mod_search);
        }
        if self.panel == Panel::Advanced {
            let head = row![
                look::column_title(theme, &dict.t("pob.trade.adv.toggle")),
                Space::new().width(Length::Fill),
                widgets::link(theme, dict.t("pob.trade.adv.close"), Message::Advanced),
            ]
            .align_y(Alignment::Center);
            return look::lit_frame(theme, head, look::scroll(theme, self.advanced_view(theme, dict, pace)), None);
        }
        look::frame(theme, steps, look::scroll(theme, self.steps_view(theme, dict, wants.wants.len())), None)
    }

    /// O que os filtros avançados abertos ao lado pedem, numa linha: "DPS 1,00 · EHP 0,50 · só o que a build consegue
    /// usar".
    fn advanced_summary(&self, dict: Dictionary) -> String {
        let lang = dict.lang();
        let mut parts: Vec<String> = self
            .weights
            .iter()
            .map(|weight| format!("{} {}", weight_label(dict, &weight.stat, true), number(weight.weight, 2, lang)))
            .collect();
        if self.wearable {
            parts.push(dict.t("pob.trade.adv.open.wearable"));
        }
        parts.join(" · ")
    }

    /// Os filtros avançados: o que a busca valoriza (os pesos) e as opções.
    fn advanced_view<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace) -> Element<'a, Message> {
        let lang = dict.lang();
        let mut weights = Column::new().spacing(theme.px(10.0)).push(card_head(
            theme,
            Icon::Star,
            dict.t("pob.trade.adv.weightsTitle"),
            Some(widgets::link(theme, dict.t("pob.trade.adv.reset"), Message::ResetWeights)),
        ));
        for (index, weight) in self.weights.iter().enumerate() {
            let label = weight_label(dict, &weight.stat, false);
            let default = DEFAULT_STAT_WEIGHTS.iter().find(|(stat, _)| *stat == weight.stat).map_or(1.0, |(_, w)| *w);
            let now = weight.weight;
            let to = |value: f64| ((value - now).abs() > 1e-9).then_some(Message::Weight(index, value));
            weights = weights.push(
                row![
                    text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT).width(Length::Fill),
                    widgets::stepper(
                        theme,
                        pace,
                        number(now, 2, lang),
                        to((now - WEIGHT_STEP).max(0.0)),
                        to((now + WEIGHT_STEP).min(1.0)),
                        Message::Weight(index, default),
                    ),
                ]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center),
            );
        }
        let step = number(WEIGHT_STEP, 2, lang);
        weights = weights.push(muted(theme, dict.tp("pob.trade.adv.weights.d", &[("step", &step)])));
        let options = column![
            card_head(theme, Icon::Shield, dict.t("pob.trade.adv.optionsTitle"), None),
            widgets::switch_row(
                theme,
                pace,
                dict.t("pob.trade.wearable"),
                Some(dict.t("pob.trade.wearable.d")),
                self.wearable,
                Message::Wearable
            ),
            muted(theme, dict.tp("pob.trade.anon.n", &[("n", &ANON_MODS.to_string())])),
        ]
        .spacing(theme.px(10.0));
        column![weights, widgets::hairline(tk::LINE), options].spacing(theme.px(18.0)).into()
    }

    /// Antes de buscar: os quatro passos da busca. `wants` é quantos modificadores o jogador exige no slot.
    fn steps_view<'a>(&self, theme: Theme, dict: Dictionary, wants: usize) -> Element<'a, Message> {
        let listings = usize::from(self.pages.clamp(1, MAX_PAGES)) * pob_upgrade::PAGE_SIZE;
        let mut search = dict.tp("pob.trade.step.search.d", &[("n", &ANON_MODS.to_string())]);
        if wants > 0 {
            search = format!("{search}, {}", plural(dict, "pob.want.step", wants));
        }
        let steps = [
            (dict.t("pob.trade.step.weights"), dict.t("pob.trade.step.weights.d")),
            (dict.t("pob.trade.step.search"), search),
            (dict.t("pob.trade.step.fetchIdle"), dict.tp("pob.trade.step.fetch.d", &[("n", &listings.to_string())])),
            (dict.t("pob.trade.step.simulate"), dict.t("pob.trade.step.simulate.d")),
        ];
        let mut list = Column::new().spacing(theme.px(16.0));
        for (index, (title, detail)) in steps.into_iter().enumerate() {
            list = list.push(
                row![
                    look::ring(theme, (index + 1).to_string(), tk::COPPER_2),
                    column![look::say(theme, title, Fs::Md, tk::TEXT), look::say(theme, detail, Fs::Sm, tk::MUTED)]
                        .width(Length::Fill),
                ]
                .spacing(theme.px(12.0))
                .align_y(Alignment::Start),
            );
        }
        column![list, look::say(theme, dict.t("pob.trade.steps.stop"), Fs::Xs, tk::MUTED)].spacing(theme.px(16.0)).into()
    }

    // ── o progresso ──

    fn progress_view<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let p = &self.progress;
        let pages = p.to_get.div_ceil(pob_upgrade::PAGE_SIZE).max(1);
        let current = match p.step {
            Step::Weights => dict.t("pob.trade.step.weights"),
            Step::Search => dict.t("pob.trade.step.search"),
            Step::Fetch => dict.tp(
                "pob.trade.prog.fetching",
                &[
                    ("page", &(p.got / pob_upgrade::PAGE_SIZE + 1).min(pages).to_string()),
                    ("pages", &pages.to_string()),
                ],
            ),
            Step::Simulate => dict.tp(
                "pob.trade.step.simulating",
                &[("got", &p.simulated.to_string()), ("total", &p.got.max(p.simulated).to_string())],
            ),
        };
        let head = column![
            look::caption(
                theme,
                &dict.tp(
                    "pob.trade.prog.step",
                    &[("step", &p.step.number().to_string()), ("steps", &Step::ALL.len().to_string())]
                ),
                tk::COPPER,
            ),
            look::say(theme, current, Fs::Lg, tk::TEXT),
        ]
        .spacing(theme.px(2.0));

        let mut steps = Column::new().spacing(theme.px(8.0));
        let total = if p.to_get > 0 { p.to_get } else { usize::from(self.pages) * pob_upgrade::PAGE_SIZE };
        for step in Step::ALL {
            let done = step.number() < p.step.number();
            let now = step == p.step;
            let label = match step {
                Step::Weights if done => dict.t("pob.trade.step.weightsDone"),
                Step::Weights => dict.t("pob.trade.step.weights"),
                Step::Search if done => {
                    let n = p.found.unwrap_or(0);
                    if n == 1 {
                        dict.t("pob.trade.step.searchDone.1")
                    } else {
                        dict.tp("pob.trade.step.searchDone.n", &[("n", &n.to_string())])
                    }
                }
                Step::Search => dict.t("pob.trade.step.search"),
                Step::Fetch => {
                    dict.tp("pob.trade.step.fetch", &[("got", &p.got.to_string()), ("total", &total.to_string())])
                }
                Step::Simulate => dict.t("pob.trade.step.simulate"),
            };
            let (mark, color) = if done {
                ("✓", tk::OK)
            } else if now {
                ("●", tk::TEXT)
            } else {
                ("○", tk::MUTED)
            };
            steps = steps.push(look::say(theme, format!("{mark} {label}"), Fs::Md, color));
        }
        let mut body = column![
            head,
            look::bar(theme, fraction(p)),
            steps,
            widgets::btn(theme, dict.t("pob.trade.stop"), Message::Stop, false),
        ]
        .spacing(theme.px(14.0));
        if let Some(seconds) = p.wait {
            body = body.push(muted(theme, dict.tp("pob.trade.wait", &[("s", &seconds.to_string())])));
        }
        body.into()
    }

    // ── os resultados ──

    /// Os anúncios simulados, do que mais melhora a build para baixo (ou na ordem escolhida), com o "Abrir a busca no
    /// site" no pé.
    fn listings_column<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let (theme, dict, config, data) = (scene.theme, scene.dict, scene.config, scene.data);
        let Some(found) = self.found() else { return Space::new().into() };
        let (lang, game) = (config.ui.lang, config.ui.game_names);
        let tally = counts(&found.candidates);
        let sorts = sort_choices(dict);
        let sort_now = sorts.iter().find(|choice| choice.value == self.sort).cloned();
        let head = row![
            look::column_title(theme, &dict.t("pob.trade.res.listings")),
            Space::new().width(Length::Fill),
            look::say(theme, dict.t("pob.trade.sortBy"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
            widgets::select(theme, sorts, sort_now, Message::Sort),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);

        let nobody = wanted::nobody_sells(found);
        let tally_line = std::iter::once(plural(dict, "pob.trade.res.title", found.candidates.len()))
            .chain(wanted::tally(dict, &found.asked))
            .chain(std::iter::once(plural(dict, "pob.trade.res.better", tally.better)))
            .collect::<Vec<_>>()
            .join(" · ");
        let mut page = Column::new()
            .spacing(theme.px(10.0))
            .push((!nobody).then(|| look::say(theme, tally_line, Fs::Md, tk::TEXT_2)));
        for warning in warnings(dict, game, found) {
            page = page.push(look::say(theme, warning, Fs::Sm, tk::WARN));
        }
        if let Some(notice) = &self.notice {
            page = page.push(look::say(theme, notice.clone(), Fs::Sm, tk::OK));
        }
        if nobody {
            page = page.push(wanted::nobody(theme, dict, game, found, self.running.is_some()));
        } else if found.candidates.is_empty() {
            page = page.push(muted(theme, dict.t("pob.trade.res.empty")));
        }
        let shown = if self.all { found.candidates.len() } else { found.candidates.len().min(LIST_TOP) };
        let mut list = Column::new().spacing(theme.px(6.0));
        for (index, candidate) in found.candidates.iter().take(shown).enumerate() {
            let coin = coin_of(found, &data.icons, candidate);
            let art = listing_art(data, &candidate.listing.item_text);
            let has = wanted::has_line(theme, dict, game, &found.asked, &candidate.listing.item_text);
            list = list.push(list_item(theme, dict, lang, candidate, (art, coin), has, index, index == self.selected));
        }
        if shown < found.candidates.len() {
            let rest = counts(&found.candidates[shown..]);
            let mut parts = Vec::new();
            for (key, n) in [
                ("pob.trade.count.better", rest.better),
                ("pob.trade.count.same", rest.same),
                ("pob.trade.count.worse", rest.worse),
                ("pob.trade.count.unread", rest.unread),
            ] {
                if n > 0 {
                    parts.push(plural(dict, key, n));
                }
            }
            list = list.push(
                row![
                    look::say(
                        theme,
                        format!(
                            "{} {}.",
                            dict.tp("pob.trade.res.more", &[("n", &(found.candidates.len() - shown).to_string())]),
                            parts.join(", ")
                        ),
                        Fs::Sm,
                        tk::MUTED,
                    ),
                    widgets::accent_link(theme, dict.t("pob.trade.res.showAll"), Message::ShowAll),
                ]
                .spacing(theme.px(8.0))
                .align_y(Alignment::Center),
            );
        }
        let foot = row![
            look::say(theme, dict.tp("pob.trade.res.found", &[("n", &pob::whole(found.total as f64, lang))]), Fs::Sm, tk::MUTED)
                .width(Length::Fill),
            widgets::small_action_btn(theme, Icon::Globe, dict.t("pob.trade.res.openSite"), Message::OpenSite),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        look::frame(theme, head, look::scroll(theme, page.push(list)), Some(foot.into()))
    }

    /// O anúncio escolhido: o item, o veredito com o desenho do card e, no pé, o "Comprar por" (abre o anúncio no site),
    /// o testar no Comparar e o copiar. Com uma busca nova rodando, o progresso dela.
    fn chosen_column<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let (theme, dict, config, data) = (scene.theme, scene.dict, scene.config, scene.data);
        if self.running.is_some() {
            let head = look::column_title(theme, &dict.t("pob.trade.steps.title"));
            return look::frame(theme, head, look::scroll(theme, self.progress_view(theme, dict)), None);
        }
        let head = look::column_title(theme, &dict.t("pob.trade.res.chosen"));
        let Some(found) = self.found().filter(|found| !found.candidates.is_empty()) else {
            let empty = match self.found().filter(|found| wanted::nobody_sells(found)) {
                Some(found) => wanted::nobody_side(theme, dict, found),
                None => muted(theme, dict.t("pob.trade.res.empty")),
            };
            return look::frame(theme, head, look::scroll(theme, empty), None);
        };
        let selected = self.selected.min(found.candidates.len() - 1);
        let chosen = &found.candidates[selected];
        let art = listing_art(data, &chosen.listing.item_text);
        let worn = scene.summary.and_then(|build| build.item(menu_slot(&found.weights.slot)));
        let has = wanted::before_after(theme, dict, config.ui.game_names, &found.asked, &chosen.listing.item_text, worn);
        let (body, foot) = detail(theme, dict, (config.ui.game_names, config.ui.lang), chosen, (art, has), selected, self.more);
        look::frame(theme, head, look::scroll(theme, body), Some(foot))
    }
}

// ───────────────────────── peças ─────────────────────────

/// O nome de uma conta dos pesos: o inteiro na lista dos filtros avançados, o curto no resumo do meio. Conta que o
/// Guia não conhece fica com o nome do PoB2.
fn weight_label(dict: Dictionary, stat: &str, short: bool) -> String {
    let key = match stat {
        "FullDPS" => "pob.trade.weight.fullDps",
        "TotalEHP" => "pob.trade.weight.ehp",
        other => return other.to_owned(),
    };
    if short { dict.t(&format!("{key}.short")) } else { dict.t(key) }
}

fn parse_price(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse::<f64>().ok().filter(|price| price.is_finite() && *price > 0.0)
}

fn unit_name(dict: Dictionary, unit: PriceUnit) -> String {
    match unit {
        PriceUnit::Exalted => dict.t("pob.trade.unit.exalted"),
        PriceUnit::Divine => dict.t("pob.trade.unit.divine"),
        PriceUnit::Chaos => dict.t("pob.trade.unit.chaos"),
    }
}

fn sort_choices(dict: Dictionary) -> Vec<Choice<Sort>> {
    Sort::ALL.iter().map(|sort| Choice { label: dict.t(sort.key()), value: *sort }).collect()
}

/// `.1` ou `.n` do dicionário.
pub(super) fn plural(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.1"))
    } else {
        dict.tp(&format!("{key}.n"), &[("n", &n.to_string())])
    }
}

fn number(value: f64, decimals: usize, lang: UiLang) -> String {
    let text = format!("{value:.decimals$}");
    match lang {
        UiLang::PtBr => text.replace('.', ","),
        UiLang::En => text,
    }
}

/// Uma porcentagem com sinal: `+14,2%`.
fn pct(value: f64, lang: UiLang) -> String {
    let sign = if value > 0.0 { "+" } else if value < 0.0 { "−" } else { "" };
    format!("{sign}{}%", number(value.abs(), 1, lang))
}

fn muted<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED).into()
}

/// Um campo com o rótulo em cima.
fn labeled<'a>(theme: Theme, label: String, control: Element<'a, Message>, portion: u16) -> Element<'a, Message> {
    column![text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), control]
        .spacing(theme.px(4.0))
        .width(Length::FillPortion(portion))
        .into()
}

/// Um slot da lista: a figura do item que a build usa nele, o nome do slot e o do item na cor da raridade (ou "Slot
/// vazio") e, na ponta, quantos modificadores o jogador exige nele. `pictures` são o resumo da build e os dados do jogo,
/// de onde sai a figura.
#[allow(clippy::too_many_arguments)]
fn slot_line<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    slot: &str,
    on: bool,
    pictures: (Option<&BuildSummary>, &GameData),
    wants: usize,
    narrow: bool,
) -> Element<'a, Message> {
    let (summary, data) = pictures;
    let worn = summary.and_then(|build| build.item(slot));
    let icon = worn.and_then(|worn| look::item_icon(data, &worn.name, &worn.base, &worn.rarity));
    let name = worn.map_or_else(
        || dict.t("pob.card.emptySlot"),
        |worn| if worn.name.is_empty() { worn.base.clone() } else { worn.name.clone() },
    );
    let color = worn.map_or(tk::MUTED, |worn| crate::overlays::price::rarity_color(&look::rarity_word(&worn.rarity)));
    let face = row![
        look::picture(theme, icon, if narrow { 32.0 } else { 40.0 }),
        column![
            look::say(theme, pob::slot_name(slot, game), Fs::Md, if on { tk::TEXT } else { tk::TEXT_2 }),
            look::say(theme, widgets::ellipsis(&name, if narrow { 20 } else { 28 } - if wants > 0 { 4 } else { 0 }), Fs::Xs, color)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(theme.px(1.0))
        .width(Length::Fill),
    ]
    .push((wants > 0).then(|| wanted::badge(theme, wants)))
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    look::choice(theme, face, on, Message::Slot(slot.to_owned()))
}

/// Quanto da busca já andou (as quatro etapas, a de baixar e a de simular pelo que chegou).
fn fraction(p: &Progress) -> f32 {
    let part = |got: usize, total: usize| if total == 0 { 0.0 } else { (got as f32 / total as f32).min(1.0) };
    match p.step {
        Step::Weights => 0.05,
        Step::Search => 0.2,
        Step::Fetch => 0.3 + 0.4 * part(p.got, p.to_get),
        Step::Simulate => 0.7 + 0.3 * part(p.simulated, p.got),
    }
}

/// Os avisos de uma busca que parou no meio ou saiu cortada.
fn warnings(dict: Dictionary, game: GameNames, found: &Found) -> Vec<String> {
    let mut out = Vec::new();
    if found.stopped {
        out.push(plural(dict, "pob.trade.res.stopped", found.fetched));
    }
    if let Some(error) = &found.net_error {
        out.push(dict.tp("pob.trade.res.netStop", &[("error", &crate::net_text::error_text(dict, error))]));
    }
    if found.motor_error.is_some() {
        out.push(dict.t("pob.trade.res.motorStop"));
    }
    if found.shrunk {
        out.push(dict.t("pob.trade.res.shrunk"));
    }
    out.extend(wanted::left_out(dict, game, &found.asked));
    out
}

/// Por que a busca não saiu.
fn problem_view<'a>(theme: Theme, dict: Dictionary, pace: Pace, problem: &SearchProblem) -> Element<'a, Message> {
    let state = match problem {
        SearchProblem::Motor(problem) => comparator::problem_view(problem, dict, true),
        SearchProblem::Net(error) => pob_card::StateView {
            title: dict.tp("pob.trade.failed", &[("error", &crate::net_text::error_text(dict, error))]),
            detail: Vec::new(),
            tone: pob_card::Tone::Danger,
            busy: false,
            open_window: None,
        },
        SearchProblem::NoMods => pob_card::StateView {
            title: dict.t("pob.trade.noMods"),
            detail: Vec::new(),
            tone: pob_card::Tone::Warn,
            busy: false,
            open_window: None,
        },
        SearchProblem::Stopped => pob_card::StateView {
            title: dict.t("pob.trade.stopped"),
            detail: Vec::new(),
            tone: pob_card::Tone::Muted,
            busy: false,
            open_window: None,
        },
    };
    look::inset(theme, pob_card::state_view(theme, pace, 0, &state, Message::Card)).into()
}

fn presence_text(dict: Dictionary, presence: Presence) -> String {
    dict.t(match presence {
        Presence::Online => "price.status.online",
        Presence::Afk => "price.status.afk",
        Presence::Offline => "price.status.offline",
    })
}

/// Um selo da lista; `up` põe a seta de uma diferença depois do texto (`Some(true)`: subiu).
fn chip<'a>(theme: Theme, label: String, color: Color, up: Option<bool>) -> Element<'a, Message> {
    let mut face = Row::new()
        .spacing(theme.px(4.0))
        .align_y(Alignment::Center)
        .push(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color).wrapping(text::Wrapping::None));
    if let Some(up) = up {
        face = face.push(widgets::delta_mark(theme, up, color));
    }
    container(face)
        .padding(Padding::from([0.0, theme.px(10.0)]))
        .style(|_| container::Style {
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

fn delta_color(value: f64) -> Color {
    if value > 0.0 {
        tk::OK
    } else if value < 0.0 {
        tk::DANGER
    } else {
        tk::MUTED
    }
}

fn band_label(dict: Dictionary, candidate: &Candidate) -> (String, Color) {
    use gde_core::pob::verdict::Band;
    match candidate.band() {
        Some(Band::Better) => (dict.t("pob.verdict.better"), tk::OK),
        Some(Band::Tradeoff) => (dict.t("pob.verdict.tradeoff"), tk::EDGE),
        Some(Band::Same) => (dict.t("pob.verdict.same"), tk::MUTED),
        Some(Band::Worse) => (dict.t("pob.verdict.worse"), tk::DANGER),
        None => (dict.t("pob.trade.res.unread"), tk::MUTED),
    }
}

/// O ícone da moeda do preço: pelo nome que a lista do site deu, ou pelas três de sempre. `None` sem preço ou sem o
/// ícone embutido.
fn coin_of(found: &Found, icons: &HashMap<String, String>, candidate: &Candidate) -> Option<image::Handle> {
    let id = candidate.listing.price.as_ref()?.currency.as_str();
    let english = found.coins.get(id).map(String::as_str).or(match id {
        "exalted" => Some("Exalted Orb"),
        "divine" => Some("Divine Orb"),
        "chaos" => Some("Chaos Orb"),
        _ => None,
    })?;
    crate::game_icons::by_name(icons, english)
}

/// O preço do anúncio: o número e o ícone da moeda, como na janela de preço; sem o ícone, o texto curto ("70 ex").
fn price_view<'a>(
    theme: Theme,
    dict: Dictionary,
    lang: UiLang,
    candidate: &Candidate,
    coin: Option<image::Handle>,
) -> Element<'a, Message> {
    let say = |words: String| text(words).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT);
    let Some(price) = &candidate.listing.price else { return say(dict.t("pob.trade.res.noPrice")).into() };
    match coin {
        Some(handle) => {
            let side = Length::Fixed(theme.px(20.0));
            row![say(gde_core::price::check::num(price.amount, lang)), image(handle).width(side).height(side)]
                .spacing(theme.px(4.0))
                .align_y(Alignment::Center)
                .into()
        }
        None => say(price_text(price, lang)).into(),
    }
}

/// A figura do item de um anúncio (o texto vem do site, em inglês), como no Comparar: o único pelo nome, os outros
/// pela base. `None` quando o app não tem a figura.
fn listing_art(data: &GameData, item_text: &str) -> Option<image::Handle> {
    let head = ItemHead::read(item_text);
    look::item_icon(data, &head.name, head.base.as_deref().unwrap_or_default(), &head.rarity)
}

/// Uma linha da lista: a figura do item, nome e base, preço, a faixa com o ganho, o DPS e o EHP, e se o vendedor está
/// on-line. `pictures` são a figura do item e a da moeda do preço; `has`, o que ele tem do que o jogador exigiu.
#[allow(clippy::too_many_arguments)]
fn list_item<'a>(
    theme: Theme,
    dict: Dictionary,
    lang: UiLang,
    candidate: &Candidate,
    pictures: (Option<image::Handle>, Option<image::Handle>),
    has: Option<Element<'a, Message>>,
    index: usize,
    selected: bool,
) -> Element<'a, Message> {
    let (art, coin) = pictures;
    let head = ItemHead::read(&candidate.listing.item_text);
    let color = crate::overlays::price::rarity_color(&head.rarity);
    let mut name = Row::new()
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center)
        .push(text(head.name.clone()).font(tk::body_font()).size(theme.fs(Fs::Md)).color(color));
    if let Some(base) = head.base.filter(|base| *base != head.name) {
        name = name.push(text(base).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
    }
    let (band, band_color) = band_label(dict, candidate);
    let mut chips = Row::new().spacing(theme.px(6.0)).align_y(Alignment::Center);
    match &candidate.verdict {
        Some(verdict) => {
            let gain = dict.tp("pob.trade.res.gain", &[("pct", &pct(verdict.score, lang))]);
            chips = chips.push(chip(theme, format!("{band} · {gain}"), band_color, None));
            for (key, value) in [("pob.stat.dps", verdict.damage_pct), ("pob.stat.ehp", verdict.defence_pct)] {
                if let Some(value) = value.filter(|v| v.abs() >= 0.05) {
                    chips = chips.push(chip(
                        theme,
                        format!("{} {}", dict.t(key), pct(value, lang)),
                        delta_color(value),
                        Some(value > 0.0),
                    ));
                }
            }
            if let Some(row) = verdict.caps_lost().next() {
                chips = chips.push(chip(
                    theme,
                    dict.tp("pob.trade.res.capLost", &[("stat", &dict.t(cap_label(row.stat)))]),
                    tk::WARN,
                    None,
                ));
            }
        }
        None => chips = chips.push(chip(theme, band, band_color, None)),
    }
    let content = column![
        row![
            container(name).width(Length::Fill),
            price_view(theme, dict, lang, candidate, coin),
        ]
        .align_y(Alignment::Center),
        row![
            container(chips.wrap().vertical_spacing(theme.px(4.0))).width(Length::Fill),
            text(presence_text(dict, candidate.listing.seller.presence))
                .font(tk::body_font())
                .size(theme.fs(Fs::Sm))
                .color(tk::MUTED),
        ]
        .align_y(Alignment::Center),
    ]
    .push(has)
    .spacing(theme.px(4.0))
    .width(Length::Fill);
    let content = row![look::framed(theme, art, 52.0, 44.0), content].spacing(theme.px(12.0)).align_y(Alignment::Center);
    let faded = candidate.side() == Side::Worse || candidate.side() == Side::Unread;
    button(container(content).padding(Padding::from([theme.px(10.0), theme.px(12.0)])))
        .padding(0)
        .width(Length::Fill)
        .on_press(Message::Select(index))
        .style(move |_, status| {
            let hover = matches!(status, button::Status::Hovered | button::Status::Pressed);
            let border = if selected {
                tk::COPPER
            } else if hover {
                tk::COPPER_DIM
            } else {
                tk::LINE
            };
            button::Style {
                background: selected.then(|| Background::Color(tk::with_alpha(tk::COPPER, 0.14))),
                text_color: if faded { tk::MUTED } else { tk::TEXT },
                border: Border { color: border, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// O nome da resistência para o aviso "abaixo do máximo".
const fn cap_label(stat: gde_core::pob::verdict::StatKey) -> &'static str {
    use gde_core::pob::verdict::StatKey;
    match stat {
        StatKey::FireRes => "pob.stat.fireRes",
        StatKey::ColdRes => "pob.stat.coldRes",
        StatKey::LightningRes => "pob.stat.lightningRes",
        _ => "pob.stat.chaosRes",
    }
}

/// O anúncio escolhido, em corpo e pé: o item (a figura e o texto como o site mandou, em inglês) e o veredito com o
/// desenho do card; no pé, os botões. `names` são o idioma dos nomes do jogo e o da interface; `item` são a figura dele e
/// o que ele tem do que o jogador exigiu.
fn detail<'a>(
    theme: Theme,
    dict: Dictionary,
    names: (GameNames, UiLang),
    candidate: &Candidate,
    item: (Option<image::Handle>, Option<Element<'a, Message>>),
    index: usize,
    more: bool,
) -> (Element<'a, Message>, Element<'a, Message>) {
    let ((game, lang), (art, has)) = (names, item);
    let mut out =
        Column::new().spacing(theme.px(12.0)).push(look::item_box(theme, &candidate.listing.item_text, art)).push(has);
    match &candidate.verdict {
        Some(verdict) => {
            let view = comparator::candidate_view(verdict, more, dict, game, lang);
            out = out.push(pob_card::verdict_view(theme, &view, Message::Card));
        }
        None => out = out.push(muted(theme, dict.t("pob.trade.res.unread"))),
    }
    // O "Comprar por" explicado embaixo do veredito: no pé, só os botões, para o veredito ter a altura da coluna.
    out = out.push(muted(theme, dict.t("pob.trade.buyFor.d")));
    let (icon, label) = match &candidate.listing.price {
        Some(price) => (Icon::Coins, dict.tp("pob.trade.buyFor", &[("price", &price_text(price, lang))])),
        None => (Icon::Globe, dict.t("pob.trade.viewListing")),
    };
    let foot = Column::new()
        .spacing(theme.px(8.0))
        .push(widgets::wide_btn(theme, icon, label, Some(Message::BuyFor(index)), true));
    let others = row![
        widgets::small_btn(theme, dict.t("pob.trade.testComp"), Message::Compare(index), false),
        widgets::small_btn(theme, dict.t("pob.trade.copyItem"), Message::Copy(index), false),
    ]
    .spacing(theme.px(8.0));
    (out.into(), foot.push(others).into())
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::pob::trade::TradeWeights;

    #[test]
    fn o_anuncio_tem_a_figura_do_item() {
        let data = GameData::load().expect("os dados embutidos abrem");
        let raro = "Item Class: Rings\nRarity: Rare\nGloom Band\nRuby Ring\n--------\nItem Level: 81";
        let magico = "Item Class: Rings\nRarity: Magic\nPrecise Lazuli Ring of Absorption\n--------\nItem Level: 7";
        let inventado = "Item Class: Rings\nRarity: Rare\nGloom Band\nRing That Does Not Exist\n--------\n";
        assert!(listing_art(&data, raro).is_some(), "o raro pela base");
        assert!(listing_art(&data, magico).is_some(), "o mágico pela base dentro do nome");
        assert!(listing_art(&data, inventado).is_none(), "base desconhecida: só o nome");
    }

    #[test]
    fn o_item_do_popup_escolhe_o_slot_e_comeca_pelos_filtros() {
        let mut state = State::default();
        state.from_item("Item Class: Rings\nRarity: Rare\nGloom Band\nRuby Ring\n--------\nx".into(), "Rings");
        assert_eq!(state.slot, "Ring 1");
        assert_eq!(state.item_name.as_deref(), Some("Gloom Band, Ruby Ring"));
        assert!(state.editing);
        state.update(Message::ClearItem, &mut AppConfig::default(), None);
        assert_eq!(state.item, None);
    }

    #[test]
    fn a_arma_vai_para_a_mao_do_menu() {
        let mut state = State::default();
        assert_eq!(state.slot, DEFAULT_SLOT);
        state.from_item("Item Class: Wands\nRarity: Rare\nDoom Song\nAttuned Wand\n--------\nx".into(), "Wands");
        assert_eq!(state.slot, "Weapon 1");
        state.from_item("Item Class: Foci\nRarity: Rare\nRune Ward\nCrystal Focus\n--------\nx".into(), "Foci");
        assert_eq!(state.slot, "Weapon 2");
        state.pick_slot("Weapon 1 Swap");
        assert_eq!(state.slot, "Weapon 1", "o segundo conjunto aparece como o primeiro: o motor escolhe o conjunto em uso");

        // O motor levou o item copiado para a outra mão: o menu acompanha.
        let weights = TradeWeights {
            slot: "Weapon 2 Swap".into(),
            category: "weapon.sceptre".into(),
            pob_category: "Sceptre".into(),
            item: None,
            temporary: true,
            stats: Vec::new(),
            min_weight: 0.0,
            mods: Vec::new(),
            query: None,
        };
        state.finished(Ok(Found {
            weights,
            league: "Standard".into(),
            body: serde_json::Value::Null,
            search_id: String::new(),
            total: 0,
            candidates: Vec::new(),
            fetched: 0,
            pages: 1,
            stopped: false,
            net_error: None,
            motor_error: None,
            shrunk: false,
            adjusted: 0,
            asked: crate::upgrade_search::Asked::default(),
            coins: HashMap::new(),
        }));
        assert_eq!(state.slot, "Weapon 2");
    }

    /// O "Comprar por" abre na hora a busca exata do anúncio (no site em português para quem joga em português), sem
    /// pedido ao site; o "Abrir a busca no site" segue o mesmo site.
    #[test]
    fn comprar_abre_o_anuncio_no_site_sem_pedido() {
        use gde_core::config::GameNames;
        use gde_core::pob::trade::{ListingPrice, ListingSeller, TradeListing};
        use gde_core::price::check::CurrencyValues;

        let listing = TradeListing {
            id: "abc".into(),
            item_text: "Item Class: Helmets\nRarity: Rare\nDoom Visage\nVisored Helm\n--------\nItem Level: 81".into(),
            price: Some(ListingPrice { amount: 2.0, currency: "divine".into(), kind: "~price".into() }),
            seller: ListingSeller {
                account: "Vendedor#1234".into(),
                character: "Exilado".into(),
                presence: Presence::Online,
                instant: false,
            },
            indexed: None,
            weight_sum: None,
        };
        let weights = TradeWeights {
            slot: "Helmet".into(),
            category: "armour.helmet".into(),
            pob_category: "Helmet".into(),
            item: None,
            temporary: false,
            stats: Vec::new(),
            min_weight: 0.0,
            mods: Vec::new(),
            query: None,
        };
        let mut state = State::default();
        state.finished(Ok(Found {
            weights,
            league: "Fate of the Vaal".into(),
            body: serde_json::json!({ "query": { "status": { "option": "online" }, "stats": [] }, "sort": { "price": "asc" } }),
            search_id: "Q1".into(),
            total: 1,
            candidates: vec![Candidate::new(listing, None, &CurrencyValues::default())],
            fetched: 1,
            pages: 1,
            stopped: false,
            net_error: None,
            motor_error: None,
            shrunk: false,
            adjusted: 0,
            asked: crate::upgrade_search::Asked::default(),
            coins: HashMap::new(),
        }));
        let mut config = AppConfig::default();
        let Action::Open(url) = state.update(Message::BuyFor(0), &mut config, None) else { panic!("abre o anúncio") };
        let id = url
            .strip_prefix("https://www.pathofexile.com/trade2/search/poe2/Fate%20of%20the%20Vaal/")
            .expect("a busca do anúncio, na liga da busca");
        assert!(id.starts_with("H4sI") && id != "Q1", "a busca exata vai no endereço: {id}");

        config.ui.game_names = GameNames::Pt;
        let Action::Open(url) = state.update(Message::BuyFor(0), &mut config, None) else { panic!("abre o anúncio") };
        assert!(url.starts_with("https://br.pathofexile.com/trade2/search/poe2/"), "{url}");
        assert_eq!(
            state.update(Message::OpenSite, &mut config, None),
            Action::Open("https://br.pathofexile.com/trade2/search/poe2/Fate%20of%20the%20Vaal/Q1".into())
        );
        assert_eq!(state.update(Message::BuyFor(9), &mut config, None), Action::None, "anúncio que não existe");
    }

    #[test]
    fn buscar_leva_os_filtros_da_tela() {
        let mut state = State::default();
        let mut config = AppConfig::default();
        state.update(Message::MaxPrice("1,5x".into()), &mut config, None);
        state.update(Message::Pages(9), &mut config, None);
        state.update(Message::Weight(1, 0.0), &mut config, None);
        let Action::Start(ask) = state.update(Message::Start, &mut config, None) else { panic!("busca") };
        assert_eq!(ask.filters.max_price, Some(1.5));
        assert_eq!(ask.filters.pages, MAX_PAGES);
        assert_eq!(ask.filters.listing, config.price.listing);
        assert_eq!(ask.weights, vec![StatWeight::new("FullDPS", 1.0)], "peso zero sai da conta");
        assert!(ask.wearable);
        state.started(Arc::new(Shared::default()));
        assert_eq!(state.update(Message::Start, &mut config, None), Action::None, "uma busca por vez");
    }

    /// Uma build com botas, para o que o jogador exige partir do item de hoje.
    fn build_com_botas() -> BuildSummary {
        BuildSummary::parse(
            "<PathOfBuilding2><Build level=\"92\" className=\"Sorceress\"/><Items activeItemSet=\"1\"><Item id=\"1\">Rarity: RARE\nGrim Spur\nBraced Sabatons\nItem Level: 80\nImplicits: 0\n25% increased Movement Speed\n+31% to Fire Resistance</Item><ItemSet id=\"1\"><Slot name=\"Boots\" itemId=\"1\"/></ItemSet></Items></PathOfBuilding2>",
        )
        .expect("a build")
    }

    fn da_bota(key: &str) -> &'static SlotMod {
        gde_core::pob::wanted::catalog("Boots", None).iter().find(|spec| spec.key == key).expect("o modificador")
    }

    const MS: &str = "#% increased movement speed";
    const RARIDADE: &str = "#% increased rarity of items found";

    #[test]
    fn o_que_o_item_precisa_ter_vai_para_a_busca_e_fica_no_slot() {
        let build = build_com_botas();
        let mut state = State::default();
        let mut config = AppConfig::default();
        let (ms, raridade) = (da_bota(MS), da_bota(RARIDADE));
        state.update(Message::Slot("Boots".into()), &mut config, Some(&build));
        assert_eq!(state.update(Message::Want(ms), &mut config, Some(&build)), Action::SaveConfig);
        state.update(Message::WantMin(ms, 30.0), &mut config, Some(&build));
        state.update(Message::Want(raridade), &mut config, Some(&build));
        state.update(Message::AtLeast(Choice::new(String::new(), Some(1))), &mut config, Some(&build));

        let mut pedido = |state: &mut State, build: Option<&BuildSummary>| {
            let Action::Start(ask) = state.update(Message::Start, &mut config, build) else { panic!("busca") };
            ask
        };
        let ask = pedido(&mut state, Some(&build));
        let exigidos: Vec<(&str, f64)> = ask.wanted.iter().map(|want| (want.spec.key.as_str(), want.min)).collect();
        assert_eq!(exigidos, [(MS, 30.0), (RARIDADE, raridade.first(None))]);
        assert_eq!(ask.at_least, Some(1));
        // Vale para qualquer build (ou nenhuma), mas só neste slot.
        assert_eq!(pedido(&mut state, None).wanted.len(), 2);
        state.pick_slot("Gloves");
        assert!(pedido(&mut state, Some(&build)).wanted.is_empty());

        // Tocar de novo tira; com um só, "pelo menos" deixa de existir.
        state.pick_slot("Boots");
        state.update(Message::Want(raridade), &mut config, Some(&build));
        assert_eq!((config.pob.wanted["Boots"].mods.len(), config.pob.wanted["Boots"].at_least), (1, None));
        state.update(Message::WantNone, &mut config, Some(&build));
        assert!(config.pob.wanted.is_empty());
    }

    #[test]
    fn exigir_o_que_o_item_ja_tem_nao_mexe_no_que_ja_foi_escolhido() {
        let build = build_com_botas();
        let mut state = State::default();
        let mut config = AppConfig::default();
        state.update(Message::Slot("Boots".into()), &mut config, Some(&build));
        state.update(Message::Want(da_bota(MS)), &mut config, Some(&build));
        assert_eq!(config.pob.wanted["Boots"].mods[0].min, 25.0, "o tier do item de hoje");
        state.update(Message::WantMin(da_bota(MS), 35.0), &mut config, Some(&build));
        state.update(Message::WantAll, &mut config, Some(&build));
        let mods = &config.pob.wanted["Boots"].mods;
        assert_eq!(mods.iter().map(|m| m.key.as_str()).collect::<Vec<_>>(), [MS, "#% to fire resistance"]);
        assert_eq!(mods[0].min, 35.0);
    }

    #[test]
    fn um_slot_exige_ate_dez() {
        let mut state = State::default();
        let mut config = AppConfig::default();
        state.update(Message::Slot("Boots".into()), &mut config, None);
        for spec in gde_core::pob::wanted::catalog("Boots", None).iter().take(12) {
            state.update(Message::Want(spec), &mut config, None);
        }
        assert_eq!(config.pob.wanted["Boots"].mods.len(), gde_core::pob::wanted::MAX_WANTED);
        // No limite ainda dá para tirar.
        state.update(Message::Want(da_bota(MS)), &mut config, None);
        assert_eq!(config.pob.wanted["Boots"].mods.len(), gde_core::pob::wanted::MAX_WANTED - 1);
    }

    /// A arma que muda de tipo: o que o tipo novo não tem fica guardado, sem entrar na busca nem no número do slot.
    #[test]
    fn a_arma_de_outro_tipo_nao_leva_o_que_ela_nao_tem() {
        let mut state = State::default();
        let mut config = AppConfig::default();
        let copiar = |state: &mut State, class: &str| {
            state.from_item(format!("Item Class: {class}\nRarity: Rare\nDoom Song\nX\n--------\nx"), class);
        };
        copiar(&mut state, "Wands");
        let magias = gde_core::pob::wanted::catalog("Weapon 1", Some("Wands"))
            .iter()
            .find(|spec| spec.key == "# to level of all spell skills")
            .expect("o nível das magias");
        state.update(Message::Want(magias), &mut config, None);
        assert_eq!(wanted::count("Weapon 1", Some("Wands"), None, &config.pob), 1);
        copiar(&mut state, "Bows");
        let Action::Start(ask) = state.update(Message::Start, &mut config, None) else { panic!("busca") };
        assert!(ask.wanted.is_empty());
        assert_eq!(wanted::count("Weapon 1", Some("Bows"), None, &config.pob), 0);
        assert_eq!(config.pob.wanted["Weapon 1"].mods.len(), 1, "continua guardado");
    }

    #[test]
    fn afrouxar_guarda_a_escolha_e_busca_de_novo() {
        let build = build_com_botas();
        let mut state = State::default();
        let mut config = AppConfig::default();
        let (ms, raridade) = (da_bota(MS), da_bota(RARIDADE));
        state.update(Message::Slot("Boots".into()), &mut config, Some(&build));
        for spec in [ms, raridade] {
            state.update(Message::Want(spec), &mut config, Some(&build));
        }
        let Action::Relaxed(ask) = state.update(Message::Relax(Relax::AtLeast(1)), &mut config, Some(&build)) else {
            panic!("guarda e busca")
        };
        assert_eq!((ask.wanted.len(), ask.at_least, config.pob.wanted["Boots"].at_least), (2, Some(1), Some(1)));
        let Action::Relaxed(ask) =
            state.update(Message::Relax(Relax::Lower(Want { spec: ms, min: 20.0 })), &mut config, Some(&build))
        else {
            panic!("guarda e busca")
        };
        assert_eq!(ask.wanted[0].min, 20.0);
        let Action::Relaxed(ask) = state.update(Message::Relax(Relax::Drop(raridade)), &mut config, Some(&build)) else {
            panic!("guarda e busca")
        };
        assert_eq!((ask.wanted.len(), ask.at_least), (1, None));
        state.started(Arc::new(Shared::default()));
        assert_eq!(state.update(Message::Relax(Relax::Drop(ms)), &mut config, Some(&build)), Action::None, "uma busca por vez");
    }

    #[test]
    fn a_coluna_da_direita_abre_um_painel_por_vez() {
        let mut state = State::default();
        let mut config = AppConfig::default();
        state.update(Message::Mods, &mut config, None);
        assert_eq!(state.panel, Panel::Mods);
        state.update(Message::Advanced, &mut config, None);
        assert_eq!(state.panel, Panel::Advanced);
        state.update(Message::Advanced, &mut config, None);
        assert_eq!(state.panel, Panel::Steps);
    }

    #[test]
    fn o_resumo_dos_filtros_avancados_diz_os_pesos_e_a_restricao() {
        let mut state = State::default();
        let mut config = AppConfig::default();
        let pt = Dictionary::new(UiLang::PtBr);
        assert_eq!(state.advanced_summary(pt), "DPS 1,00 · EHP 0,50 · só o que a build consegue usar");
        state.update(Message::Wearable(false), &mut config, None);
        state.update(Message::Weight(1, 0.35), &mut config, None);
        assert_eq!(state.advanced_summary(Dictionary::new(UiLang::En)), "DPS 1.00 · EHP 0.35");
        assert_eq!(weight_label(pt, "Life", true), "Life", "conta desconhecida fica com o nome do PoB2");
    }
}
