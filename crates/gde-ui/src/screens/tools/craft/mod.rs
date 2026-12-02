//! Craft BETA — porte de `pages/tools/craft` (a bancada de craft).
//!
//! As regras são do `gde_core::craft` (porte do `craft-engine.ts`) e as contas da tela, do
//! `gde_core::craft_bench`; aqui fica só o que se vê e o que se clica. Três colunas, como no app atual:
//!
//! | Arquivo | Coluna |
//! | --- | --- |
//! | [`materials`] | os materiais por aba, os níveis, o presságio e o que cada um faz |
//! | [`item_card`] | o item, o aviso do resultado, a revelação do profanado e o histórico |
//! | [`pool`] | a pool com a chance de cada modificador e as listas de origem |
//! | [`odds`] | as chances do material na mão e a conta dos alvos marcados (a expansão de 02/12/2026) |
//!
//! O que muda do app atual: sem rede (poe.ninja é da Fase 6) não há ícone nem preço; o ícone que seguia o
//! mouse virou o material aceso na grade e no aviso de baixo do item; o Shift + clique virou a opção "manter
//! o material na mão".

mod item_card;
mod materials;
mod odds;
mod pool;

use std::collections::HashSet;
use std::time::{Duration, Instant};

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{self, CraftClassInfo, CraftRow, Material, ModLang, Omen};
use gde_core::craft_bench::{self, Bench, MatTab, Rng, SideFilter, DEFAULT_ILVL, DEFAULT_SLUG};
use gde_core::craft_odds::Odds;
use gde_core::craft_prices::CraftPrices;
use gde_core::config::GameNames;
use gde_core::data::NameKind;
use gde_core::{Dictionary, GameView};

use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quanto o aviso de resultado fica à vista.
const TOAST_OK: Duration = Duration::from_millis(6000);
const TOAST_ERR: Duration = Duration::from_millis(4500);
/// Quanto o modificador novo fica aceso.
const FLASH: Duration = Duration::from_millis(1400);

/// O que a tela recebe para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    /// Os nomes do jogo, no idioma do jogo.
    pub view: GameView<'s>,
}

/// As abas da coluna da pool: de onde cada modificador pode vir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Base,
    Desecrated,
    Essence,
    Alloy,
    Other,
}

#[derive(Debug, Clone)]
pub enum Message {
    Class(String),
    Base(String),
    Ilvl(String),
    Sockets(u32),
    Reset,
    Tab(MatTab),
    /// Escolhe (ou solta) este material.
    Pick(String),
    /// Escolhe o material de um botão da grade (o nível normal) ou o solta.
    PickGroup(String),
    Hover(Option<String>),
    Omen(&'static str),
    ClearOmen,
    Keep(bool),
    /// O clique no item com o material na mão.
    Apply,
    Cancel,
    Undo,
    Unsocket(usize),
    OpenReveal,
    Reroll,
    RevealPick(usize),
    CloseReveal,
    Side(SideFilter),
    Query(String),
    /// Abre ou fecha uma família da pool.
    Toggle(String),
    Origin(Origin),
    UsedOpen,
    Copy,
    /// Marca (ou desmarca) uma família como alvo, pela família (`IncreasedLife`).
    Target(String),
    ClearTargets,
    /// As cotações do poe.ninja chegaram (vazias = sem rede: a próxima abertura pede de novo).
    Prices(CraftPrices),
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// Pôr este texto na área de transferência (o item no formato do jogo).
    Copy(String),
}

#[derive(Debug, Clone, PartialEq)]
struct Toast {
    text: String,
    ok: bool,
    until: Instant,
}

/// A revelação de um profanado em andamento: as opções sorteadas.
#[derive(Debug, Clone, PartialEq)]
struct Revealing {
    options: Vec<CraftRow>,
    rerolled: bool,
}

#[derive(Debug)]
pub struct State {
    classes: Vec<CraftClassInfo>,
    slug: String,
    bench: Option<Bench>,
    tab: MatTab,
    selected: Option<String>,
    hover: Option<String>,
    omen: Option<&'static str>,
    keep: bool,
    toast: Option<Toast>,
    flash: HashSet<u64>,
    flash_until: Option<Instant>,
    side: SideFilter,
    query: String,
    open: HashSet<String>,
    origin: Origin,
    revealing: Option<Revealing>,
    used_open: bool,
    ilvl_text: String,
    rng: Rng,
    /// As famílias que o jogador quer acertar.
    targets: HashSet<String>,
    /// As chances do material na mão, e a de pelo menos um alvo sair. Feitas quando a escolha muda.
    odds: Option<(Odds, f64)>,
    /// Do que são as chances guardadas.
    odds_key: String,
    /// As cotações do poe.ninja para o gasto (`None` = ainda não chegaram).
    prices: Option<CraftPrices>,
    /// O pedido das cotações já saiu.
    prices_asked: bool,
}

impl Default for State {
    fn default() -> Self {
        // Só as classes que entram no binário: o índice pode citar uma que ainda não veio.
        let slugs = craft::class_slugs();
        let classes = craft::index().classes.into_iter().filter(|class| slugs.contains(&class.slug.as_str())).collect();
        // A semente do sorteio vem do relógio: cada abertura rola diferente, como o `Math.random` de lá.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        Self {
            classes,
            slug: DEFAULT_SLUG.to_owned(),
            bench: Bench::open(DEFAULT_SLUG, DEFAULT_ILVL),
            tab: MatTab::Currencies,
            selected: None,
            hover: None,
            omen: None,
            keep: false,
            toast: None,
            flash: HashSet::new(),
            flash_until: None,
            side: SideFilter::All,
            query: String::new(),
            open: HashSet::new(),
            origin: Origin::Base,
            revealing: None,
            used_open: false,
            ilvl_text: DEFAULT_ILVL.to_string(),
            rng: Rng::new(seed),
            targets: HashSet::new(),
            odds: None,
            odds_key: String::new(),
            prices: None,
            prices_asked: false,
        }
    }
}

/// O idioma dos textos de modificador: o do jogo.
fn mod_lang(view: GameView<'_>) -> ModLang {
    if view.names == GameNames::Pt { ModLang::Pt } else { ModLang::En }
}

/// O nome de um item do jogo no idioma do jogo (PoE2DB).
fn shown(view: GameView<'_>, name: &str) -> String {
    view.game_name(name, Some(NameKind::Items))
}

impl State {
    fn say(&mut self, text: String, ok: bool, now: Instant) {
        let until = now + if ok { TOAST_OK } else { TOAST_ERR };
        self.toast = Some(Toast { text, ok, until });
    }

    fn selected_material(&self) -> Option<Material> {
        let id = self.selected.as_deref()?;
        self.bench.as_ref()?.materials.find(id).cloned()
    }

    fn omen(&self) -> Option<&'static Omen> {
        self.omen.and_then(craft::omen)
    }

    /// Soltar tudo o que dependia do item de antes.
    fn forget(&mut self) {
        self.selected = None;
        self.omen = None;
        self.toast = None;
        self.open.clear();
        self.revealing = None;
        self.flash.clear();
    }

    /// A bancada ainda não tem cotação e ninguém pediu: marca o pedido e diz à raiz para pedir ao poe.ninja.
    pub fn wants_prices(&mut self) -> bool {
        if self.prices.is_some() || self.prices_asked {
            return false;
        }
        self.prices_asked = true;
        true
    }

    /// As cotações, quando já chegaram.
    pub(super) fn prices(&self) -> Option<&CraftPrices> {
        self.prices.as_ref()
    }

    /// O preço de `n` unidades de um material, em Exalted (o nome do jogo sem "Orb"), quando o poe.ninja cota.
    pub(super) fn price_text(&self, name: &str, n: u32, dict: Dictionary, view: GameView<'_>) -> Option<String> {
        let ex = self.prices()?.ex_of(name)?;
        Some(format!("{} {}", amount(dict, ex * f64::from(n)), orb_word(view, "Exalted Orb")))
    }

    pub fn update(&mut self, message: Message, view: GameView<'_>, now: Instant) -> Action {
        if let Message::Prices(prices) = message {
            if prices.is_empty() {
                self.prices_asked = false;
            } else {
                self.prices = Some(prices);
            }
            return Action::None;
        }
        let action = self.handle(message, view, now);
        self.refresh_odds();
        action
    }

    /// De que escolha seriam as chances agora: o item, o material e o presságio na mão e os alvos.
    fn odds_key(&self) -> String {
        let (Some(bench), Some(selected)) = (&self.bench, &self.selected) else { return String::new() };
        let item = &bench.item;
        let uids: Vec<u64> = item.mods.iter().map(|m| m.uid).collect();
        let mut targets: Vec<&String> = self.targets.iter().collect();
        targets.sort();
        format!(
            "{}|{}|{}|{:?}|{}|{uids:?}|{selected}|{:?}|{targets:?}",
            self.slug, item.base.name, item.ilvl, item.rarity, item.corrupted, self.omen
        )
    }

    /// Refaz as chances se a escolha mudou. A Alquimia sorteia 4.000 vezes: não dá para refazer a cada desenho.
    fn refresh_odds(&mut self) {
        let key = self.odds_key();
        if key == self.odds_key {
            return;
        }
        self.odds = match (&self.bench, self.selected_material()) {
            (Some(bench), Some(mat)) => bench.odds(&mat, self.omen(), &self.targets),
            _ => None,
        };
        self.odds_key = key;
    }

    fn handle(&mut self, message: Message, view: GameView<'_>, now: Instant) -> Action {
        let dict = Dictionary::new(view.lang).with_game(view.names);
        let lang = mod_lang(view);
        match message {
            Message::Class(slug) => {
                if let Some(mut bench) = Bench::open(&slug, DEFAULT_ILVL) {
                    bench.set_ilvl(self.bench.as_ref().map_or(DEFAULT_ILVL, |b| b.ilvl));
                    self.slug = slug;
                    if !bench.materials.tabs().contains(&self.tab) {
                        self.tab = MatTab::Currencies;
                    }
                    self.bench = Some(bench);
                    self.targets.clear();
                    self.forget();
                }
            }
            Message::Base(name) => {
                if let Some(bench) = &mut self.bench {
                    bench.pick_base(&name);
                }
                self.forget();
            }
            Message::Ilvl(value) => {
                self.ilvl_text = value.chars().filter(char::is_ascii_digit).take(3).collect();
                if let (Ok(n), Some(bench)) = (self.ilvl_text.parse::<u32>(), &mut self.bench) {
                    bench.set_ilvl(n);
                }
            }
            Message::Sockets(n) => {
                if let Some(bench) = &mut self.bench {
                    bench.set_sockets(n);
                }
            }
            Message::Reset => {
                if let Some(bench) = &mut self.bench {
                    bench.reset();
                }
                self.forget();
            }
            Message::Tab(tab) => self.tab = tab,
            Message::Pick(id) => {
                self.selected = if self.selected.as_deref() == Some(id.as_str()) { None } else { Some(id) };
            }
            Message::PickGroup(key) => {
                let group = self.bench.as_ref().and_then(|b| b.materials.groups(self.tab).into_iter().find(|g| g.key == key));
                if let Some(group) = group {
                    let holding = self.selected.as_deref().is_some_and(|id| group.list.iter().any(|m| m.id == id));
                    self.selected = if holding { None } else { group.main().map(|m| m.id.clone()) };
                }
            }
            Message::Hover(id) => self.hover = id,
            Message::Omen(id) => self.omen = if self.omen == Some(id) { None } else { Some(id) },
            Message::ClearOmen => self.omen = None,
            Message::Keep(keep) => self.keep = keep,
            Message::Apply => self.apply(dict, view, now),
            Message::Cancel => {
                self.selected = None;
                self.revealing = None;
            }
            Message::Undo => {
                if self.bench.as_mut().is_some_and(Bench::undo) {
                    self.flash.clear();
                    self.toast = None;
                    self.revealing = None;
                }
            }
            Message::Unsocket(index) => {
                if self.selected.is_none() {
                    if let Some(bench) = &mut self.bench {
                        bench.unsocket(index);
                    }
                }
            }
            Message::OpenReveal => {
                let rng = &mut self.rng;
                if let Some(bench) = self.bench.as_ref().filter(|b| b.unrevealed()) {
                    let options = bench.reveal_options(&mut || rng.next_f64());
                    self.selected = None;
                    self.revealing = Some(Revealing { options, rerolled: false });
                }
            }
            Message::Reroll => {
                let echoes = self.omen().is_some_and(|o| o.effect == craft::Effect::Echoes);
                let rng = &mut self.rng;
                if let (Some(bench), Some(revealing), true) = (&mut self.bench, &mut self.revealing, echoes) {
                    if !revealing.rerolled {
                        if let Some(id) = self.omen.take() {
                            bench.spend_omen(id);
                        }
                        revealing.options = bench.reveal_options(&mut || rng.next_f64());
                        revealing.rerolled = true;
                    }
                }
            }
            Message::RevealPick(index) => {
                let row = self.revealing.as_ref().and_then(|r| r.options.get(index).cloned());
                let rng = &mut self.rng;
                if let (Some(bench), Some(row)) = (&mut self.bench, row) {
                    if let Some(added) = bench.reveal(&row, &mut || rng.next_f64()) {
                        self.revealing = None;
                        self.flash = HashSet::from([added.uid]);
                        self.flash_until = Some(now + FLASH);
                        let text = dict.tp("craft.revealed", &[("mod", &craft::mod_text(&added, lang))]);
                        self.say(text, true, now);
                    }
                }
            }
            Message::CloseReveal => self.revealing = None,
            Message::Side(side) => self.side = side,
            Message::Query(query) => self.query = query,
            Message::Toggle(key) => {
                if !self.open.remove(&key) {
                    self.open.insert(key);
                }
            }
            Message::Origin(origin) => self.origin = origin,
            Message::UsedOpen => self.used_open = !self.used_open,
            Message::Copy => {
                if let Some(bench) = &self.bench {
                    return Action::Copy(bench.copy_text());
                }
            }
            Message::Target(fam) => {
                if !self.targets.remove(&fam) {
                    self.targets.insert(fam);
                }
            }
            Message::ClearTargets => self.targets.clear(),
            // Atendida em `update`, antes de chegar aqui.
            Message::Prices(_) => {}
        }
        Action::None
    }

    /// O clique no item com o material na mão.
    fn apply(&mut self, dict: Dictionary, view: GameView<'_>, now: Instant) {
        let (Some(mat), Some(bench)) = (self.selected_material(), self.bench.as_mut()) else { return };
        let omen = self.omen.and_then(craft::omen);
        let rng = &mut self.rng;
        match bench.apply(&mat, omen, &mut || rng.next_f64()) {
            Err(err) => {
                let n = err.n.map(|n| n.to_string()).unwrap_or_default();
                let why = dict.tp(err.key, &[("n", &n)]);
                self.say(dict.tp("craft.blocked", &[("why", &why)]), false, now);
            }
            Ok(applied) => {
                let lang = mod_lang(view);
                self.flash = craft_bench::flashed(&bench.item, &applied);
                self.flash_until = Some(now + FLASH);
                let mut parts = vec![dict.tp("craft.applied", &[("name", &shown(view, &mat.name))])];
                for m in &applied.removed {
                    parts.push(dict.tp("craft.removed", &[("mod", &craft::mod_text(m, lang))]));
                }
                for m in &applied.added {
                    parts.push(if m.unrevealed {
                        dict.t("craft.addedUnrevealed")
                    } else {
                        dict.tp("craft.added", &[("mod", &craft::mod_text(m, lang))])
                    });
                }
                if applied.rerolled {
                    parts.push(dict.t("craft.rerolled"));
                }
                if mat.action == craft::Action::Fracture {
                    parts.push(dict.t("craft.fracturedMsg"));
                }
                if let Some(socket) = &mat.socket {
                    parts.push(if lang == ModLang::Pt && !socket.pt.is_empty() { socket.pt.clone() } else { socket.en.clone() });
                }
                if omen.is_some() {
                    self.omen = None;
                }
                if !self.keep {
                    self.selected = None;
                }
                self.say(parts.join(" · "), true, now);
            }
        }
    }

    /// O pulso de 250 ms: o aviso e o brilho que somem sozinhos.
    pub fn tick(&mut self, now: Instant) {
        if self.toast.as_ref().is_some_and(|toast| now >= toast.until) {
            self.toast = None;
        }
        if self.flash_until.is_some_and(|until| now >= until) {
            self.flash.clear();
            self.flash_until = None;
        }
    }

    /// A área de transferência respondeu ao [`Action::Copy`].
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        let key = if done { "craft.copied" } else { "regex.copyFail" };
        self.say(dict.t(key), done, now);
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, view, .. } = scene;
        let head = self.header(theme, dict, view);
        let Some(bench) = &self.bench else {
            let error = text(dict.t("craft.loadError")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::DANGER);
            return column![head, error].spacing(theme.px(14.0)).into();
        };
        let columns = row![
            container(materials::view(self, bench, theme, dict, view)).width(Length::FillPortion(3)).height(Length::Fill),
            container(item_card::view(self, bench, theme, dict, view)).width(Length::FillPortion(4)).height(Length::Fill),
            container(pool::view(self, bench, theme, dict, view)).width(Length::FillPortion(4)).height(Length::Fill),
        ]
        .spacing(theme.px(12.0))
        .height(Length::Fill);
        let mut page = Column::new().spacing(theme.px(12.0)).height(Length::Fill).push(head).push(columns);
        page = page.push(self.footer(bench, theme, dict, view));
        // O botão direito em qualquer lugar da bancada solta o material, como no app atual.
        iced::widget::mouse_area(page).on_right_press(Message::Cancel).into()
    }

    fn header<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
        let title = row![
            text(dict.t("craft.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE),
            beta(theme, dict),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let sub = text(dict.t("craft.sub")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED);

        let classes: Vec<Choice> = self
            .classes
            .iter()
            .map(|class| {
                // O nome oficial da classe no idioma do JOGO (PoE2DB), com os atributos encurtados.
                let pt = |en: &str| view.data.pt_name(en, Some(NameKind::Classes)).map(str::to_owned);
                let label = craft::class_label(class, view.names == GameNames::Pt, pt);
                Choice { value: class.slug.clone(), label }
            })
            .collect();
        let class = classes.iter().find(|c| c.value == self.slug).cloned();
        let mut pickers = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::End).push(labeled(
            theme,
            dict.t("craft.class"),
            container(widgets::select(theme, classes, class, |c: Choice| Message::Class(c.value))).width(Length::Fixed(theme.px(230.0))),
        ));
        if let Some(bench) = &self.bench {
            let pt = view.names == GameNames::Pt;
            let bases: Vec<Choice> = bench
                .bases()
                .into_iter()
                .map(|base| {
                    let name = if pt && !base.pt.is_empty() { base.pt.clone() } else { base.name.clone() };
                    let label = if base.lvl > 0 { format!("{name} ({})", base.lvl) } else { name };
                    Choice { value: base.name.clone(), label }
                })
                .collect();
            let base = bases.iter().find(|b| b.value == bench.base).cloned();
            pickers = pickers
                .push(labeled(
                    theme,
                    dict.t("craft.base"),
                    container(widgets::select(theme, bases, base, |b: Choice| Message::Base(b.value))).width(Length::Fixed(theme.px(280.0))),
                ))
                .push(labeled(
                    theme,
                    dict.t("craft.ilvl"),
                    container(widgets::field(theme, "82", &self.ilvl_text, Message::Ilvl)).width(Length::Fixed(theme.px(70.0))),
                ));
            let max = bench.materials.socket_max;
            if max > 0 {
                let n = bench.item.sockets;
                let sockets = row![
                    widgets::icon_btn_maybe(theme, Icon::Minus, (n > 0).then(|| Message::Sockets(n - 1))),
                    text(n.to_string()).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TEXT),
                    widgets::icon_btn_maybe(theme, Icon::Plus, (n < max).then(|| Message::Sockets(n + 1))),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center);
                pickers = pickers.push(labeled(theme, dict.t("craft.socketsN"), sockets));
            }
            pickers = pickers.push(widgets::action_btn(theme, Icon::Reset, Some(dict.t("craft.reset")), Some(Message::Reset)));
        }
        column![title, sub, pickers.wrap().vertical_spacing(theme.px(8.0))].spacing(theme.px(6.0)).into()
    }

    fn footer<'a>(&'a self, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
        let count = bench.used_count();
        let mut line = Row::new()
            .spacing(theme.px(14.0))
            .align_y(iced::Alignment::Center)
            .push(widgets::action_btn(
                theme,
                Icon::Coins,
                Some(dict.tp("craft.used", &[("n", &count.to_string())])),
                Some(Message::UsedOpen),
            ));
        if count > 0 {
            let (cost, color) = match self.prices() {
                Some(prices) => {
                    let names: Vec<(String, u32)> =
                        bench.used_list().into_iter().map(|(id, n)| (bench.used_name(&id), n)).collect();
                    let spent = prices.spent(names.iter().map(|(name, n)| (name.as_str(), *n)));
                    let mut cost = format!("{} {}", amount(dict, spent.ex), orb_word(view, "Exalted Orb"));
                    if let Some(divine) = spent.divine {
                        cost.push_str(&format!(" ≈ {} {}", amount(dict, divine), orb_word(view, "Divine Orb")));
                    }
                    if spent.unpriced > 0 {
                        cost.push_str(&format!(" · {}", dict.tp("craft.unpriced", &[("n", &spent.unpriced.to_string())])));
                    }
                    (cost, tk::TEXT)
                }
                None => (dict.t("craft.noPrice"), tk::MUTED),
            };
            line = line.push(
                text(format!("{}: {cost}", dict.t("craft.cost"))).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color),
            );
        }
        let source = if self.prices().is_some() { dict.t("craft.pricesFrom") } else { dict.t("craft.noPrices") };
        line = line
            .push(Space::new().width(Length::Fill))
            .push(text(source).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED))
            .push(widgets::action_btn(theme, Icon::Copy, Some(dict.t("craft.copy")), Some(Message::Copy)));
        let mut foot = Column::new().spacing(theme.px(8.0)).push(line);
        if self.used_open {
            let mut list = Row::new().spacing(theme.px(8.0));
            for (id, n) in bench.used_list() {
                let name = bench.used_name(&id);
                let price = self.price_text(&name, n, dict, view).unwrap_or_else(|| dict.t("craft.noPrice"));
                let label = widgets::chip(theme, format!("{} ×{n} · {price}", shown(view, &name)));
                let entry = Row::new()
                    .spacing(theme.px(4.0))
                    .align_y(iced::Alignment::Center)
                    .extend(named_icon(view, &name, theme.px(22.0)))
                    .push(label);
                list = list.push(entry);
            }
            if count == 0 {
                foot = foot.push(text(dict.t("craft.noUsed")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
            } else {
                foot = foot.push(list.wrap().vertical_spacing(theme.px(6.0)));
            }
        }
        foot.into()
    }
}

/// Um valor de moeda com os separadores do idioma da interface (o mesmo formato da Economia).
fn amount(dict: Dictionary, value: f64) -> String {
    gde_core::economy::format_amount(value, dict.lang())
}

/// A moeda pelo nome oficial sem "Orb"/"Orbe", como na Economia ("Exaltado", "Divino").
fn orb_word(view: GameView<'_>, en: &str) -> String {
    crate::screens::economy::orb_word(view, en)
}

/// O selo BETA, como no menu do app atual.
fn beta<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    container(text(dict.t("craft.beta")).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::FORGE_TEXT))
        .padding(Padding::from([theme.px(2.0), theme.px(9.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)),
            border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Uma opção de lista de escolha: o valor e o nome que aparece.
#[derive(Debug, Clone, PartialEq)]
struct Choice {
    value: String,
    label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Um rótulo pequeno em cima de um controle.
fn labeled<'a>(theme: Theme, label: String, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), control.into()]
        .spacing(theme.px(4.0))
        .into()
}

/// O painel de uma coluna, com o título e o conteúdo que rola.
fn panel<'a>(theme: Theme, title: Element<'a, Message>, body: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    let body = iced::widget::scrollable(container(body).padding(Padding { right: theme.px(10.0), ..Padding::ZERO }))
        .direction(widgets::slim_bar())
        .style(widgets::slim_rail)
        .height(Length::Fill);
    widgets::panel(column![title, body].spacing(theme.px(10.0)))
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// O título de uma coluna.
fn panel_title<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    text(label).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE).into()
}

/// Um botão pequeno de escolha: aceso quando escolhido, apagado quando não serve agora.
fn chip_btn<'a>(theme: Theme, label: String, on: bool, dim: bool, message: Option<Message>) -> Element<'a, Message> {
    icon_chip_btn(theme, None, label, on, dim, message)
}

/// O mesmo botão, com o ícone do material antes do nome (quando o app tem o ícone dele).
fn icon_chip_btn<'a>(
    theme: Theme,
    icon: Option<Element<'a, Message>>,
    label: String,
    on: bool,
    dim: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let face = Row::new()
        .spacing(theme.px(6.0))
        .align_y(iced::Alignment::Center)
        .extend(icon)
        .push(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)));
    button(face)
        .padding(Padding::from([theme.px(5.0), theme.px(10.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            let (background, edge, ink) = if on {
                (tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT)
            } else {
                let ink = if lit { tk::EMBER } else if dim { tk::faded(tk::TEXT_2) } else { tk::TEXT_2 };
                (tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM), if lit { tk::COPPER_DIM } else { tk::LINE_2 }, ink)
            };
            button::Style {
                background: Some(background),
                text_color: ink,
                border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// O ícone de um material: o do primeiro nome da lista que o app tiver (`craft_bench::icon_path`, a regra do app
/// atual). Apagado como o texto quando o material não serve agora.
fn mat_icon<'a, 'n>(view: GameView<'_>, names: impl IntoIterator<Item = &'n str>, side: f32, dim: bool) -> Option<Element<'a, Message>> {
    let handle = craft_bench::icon_path(&view.data.icons, names).and_then(crate::game_icons::by_path)?;
    let opacity = if dim { tk::DISABLED } else { 1.0 };
    Some(iced::widget::image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).opacity(opacity).into())
}

/// O ícone de um material pelo nome dele, ou pelo do tipo sem Lesser/Greater/Perfect (o `matIcon` do app atual).
fn named_icon<'a>(view: GameView<'_>, name: &str, side: f32) -> Option<Element<'a, Message>> {
    let names = craft_bench::material_icon_names(name);
    mat_icon(view, names.iter().map(String::as_str), side, false)
}

/// Um selo pequeno (origem do modificador, lorde).
fn badge<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Message> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(color))
        .padding(Padding::from([theme.px(1.0), theme.px(7.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(color, 0.08))),
            border: Border { color: tk::with_alpha(color, 0.45), width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Um texto pequeno e apagado.
fn note<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Message> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color).into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use std::sync::OnceLock;

    use gde_core::craft::Rarity;
    use gde_core::{GameData, UiLang};

    fn dados() -> &'static GameData {
        static DATA: OnceLock<GameData> = OnceLock::new();
        DATA.get_or_init(|| GameData::load().unwrap())
    }

    fn jogo(names: GameNames) -> GameView<'static> {
        GameView { data: dados(), lang: UiLang::PtBr, names }
    }

    fn manda(state: &mut State, message: Message) -> Action {
        state.update(message, jogo(GameNames::En), Instant::now())
    }

    fn bancada(state: &State) -> &Bench {
        state.bench.as_ref().unwrap()
    }

    /// As cotações do gasto (expansão de 02/12/2026): a bancada pede uma vez; sem rede, pede de novo na próxima
    /// abertura; com preço, o material e o gasto saem em Exalted.
    #[test]
    fn as_cotacoes_do_gasto() {
        let mut state = State::default();
        assert!(state.wants_prices(), "a primeira abertura pede");
        assert!(!state.wants_prices(), "não pede duas vezes");
        manda(&mut state, Message::Prices(CraftPrices::default()));
        assert!(state.prices().is_none());
        assert!(state.wants_prices(), "sem rede, a próxima abertura pede de novo");
        let mut prices = CraftPrices::default();
        prices.add("Currency", Some(200.0), [("Chaos Orb".to_owned(), 0.05)]);
        manda(&mut state, Message::Prices(prices));
        assert!(!state.wants_prices(), "com preço, não pede mais");
        let dict = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        assert_eq!(state.price_text("Chaos Orb", 3, dict, jogo(GameNames::Pt)).as_deref(), Some("30 Exaltado"));
        let dict = Dictionary::new(UiLang::En);
        assert_eq!(state.price_text("Chaos Orb", 1, dict, jogo(GameNames::En)).as_deref(), Some("10 Exalted"));
        assert_eq!(state.price_text("Mirror of Kalandra", 1, dict, jogo(GameNames::En)), None);
    }

    #[test]
    fn abre_no_arco_com_as_classes_que_existem() {
        let state = State::default();
        assert_eq!(state.slug, "Bows");
        assert!(state.classes.len() >= 13);
        assert!(state.classes.iter().all(|c| craft::class_data(&c.slug).is_some()));
        assert_eq!(bancada(&state).item.rarity, Rarity::Normal);
    }

    #[test]
    fn escolher_aplicar_manter_e_desfazer() {
        let mut state = State::default();
        manda(&mut state, Message::Apply);
        assert!(state.toast.is_none(), "sem material na mão, o clique no item não faz nada");
        manda(&mut state, Message::PickGroup("Transmute".into()));
        assert_eq!(state.selected.as_deref(), Some("transmute"), "o botão escolhe o nível normal");
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.rarity, Rarity::Magic);
        assert!(state.toast.as_ref().is_some_and(|t| t.ok));
        assert!(state.selected.is_none(), "sem \"manter\", o material sai da mão");
        assert!(!state.flash.is_empty(), "o modificador novo acende");

        manda(&mut state, Message::Keep(true));
        manda(&mut state, Message::Pick("transmute".into()));
        manda(&mut state, Message::Apply);
        let toast = state.toast.clone().unwrap();
        assert!(!toast.ok && toast.text.contains("normal"), "erro explicado: {}", toast.text);
        assert_eq!(state.selected.as_deref(), Some("transmute"), "com erro, o material fica na mão");
        manda(&mut state, Message::Pick("augment".into()));
        manda(&mut state, Message::Apply);
        assert_eq!(state.selected.as_deref(), Some("augment"), "com \"manter\", continua na mão");
        assert_eq!(bancada(&state).history.len(), 2);
        manda(&mut state, Message::Undo);
        assert_eq!(bancada(&state).history.len(), 1);
        manda(&mut state, Message::PickGroup("Augment".into()));
        assert!(state.selected.is_none(), "clicar de novo no botão solta");
    }

    #[test]
    fn o_pressagio_e_gasto_com_a_moeda() {
        let mut state = State::default();
        manda(&mut state, Message::Tab(MatTab::Omens));
        manda(&mut state, Message::Omen("om-sin-alch"));
        assert_eq!(state.omen, Some("om-sin-alch"));
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        assert!(state.omen.is_none(), "o presságio foi usado");
        let bench = bancada(&state);
        let prefixos = bench.item.mods.iter().filter(|m| m.row.gen == craft::Side::Prefix).count();
        assert_eq!(prefixos, 3, "sinistro: três prefixos");
        assert_eq!(bench.used_count(), 2);
        manda(&mut state, Message::Omen("om-whit"));
        manda(&mut state, Message::Omen("om-whit"));
        assert!(state.omen.is_none(), "clicar de novo tira");
    }

    #[test]
    fn profanar_e_revelar_pela_tela() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        let osso = bancada(&state).materials.bones[1].id.clone();
        manda(&mut state, Message::Pick(osso));
        manda(&mut state, Message::Apply);
        assert!(bancada(&state).unrevealed(), "{:?}", state.toast);
        manda(&mut state, Message::Tab(MatTab::Omens));
        manda(&mut state, Message::Omen("om-echoes"));
        manda(&mut state, Message::OpenReveal);
        let opcoes = state.revealing.as_ref().unwrap().options.clone();
        assert!(!opcoes.is_empty());
        manda(&mut state, Message::Reroll);
        assert!(state.revealing.as_ref().unwrap().rerolled);
        assert!(state.omen.is_none(), "Abyssal Echoes foi usado");
        manda(&mut state, Message::Reroll);
        manda(&mut state, Message::RevealPick(0));
        assert!(state.revealing.is_none());
        assert!(!bancada(&state).unrevealed());
        assert!(state.toast.as_ref().is_some_and(|t| t.ok));
    }

    #[test]
    fn trocar_de_classe_de_base_nivel_e_soquete() {
        let mut state = State::default();
        manda(&mut state, Message::Tab(MatTab::Sockets));
        manda(&mut state, Message::Class("Rings".into()));
        assert_eq!(state.slug, "Rings");
        assert_eq!(state.tab, MatTab::Currencies, "anel não tem a aba de soquetes");
        manda(&mut state, Message::Class("Nada".into()));
        assert_eq!(state.slug, "Rings", "classe que não existe não troca");
        let base = bancada(&state).bases()[2].name.clone();
        manda(&mut state, Message::Base(base.clone()));
        assert_eq!(bancada(&state).item.base.name, base);
        manda(&mut state, Message::Ilvl("7x5".into()));
        assert_eq!(state.ilvl_text, "75");
        assert_eq!(bancada(&state).item.ilvl, 75);
        manda(&mut state, Message::Class("Bows".into()));
        assert_eq!(bancada(&state).item.ilvl, 75, "o nível passa para a classe nova");
        manda(&mut state, Message::Sockets(1));
        assert_eq!(bancada(&state).item.sockets, 1);
        let runa = bancada(&state).materials.sockets[0].id.clone();
        manda(&mut state, Message::Pick(runa));
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.socketed.len(), 1);
        manda(&mut state, Message::Unsocket(0));
        assert!(bancada(&state).item.socketed.is_empty());
    }

    #[test]
    fn copiar_o_aviso_some_sozinho_e_a_pool_abre() {
        let mut state = State::default();
        let Action::Copy(texto) = manda(&mut state, Message::Copy) else { panic!("copia") };
        assert!(texto.starts_with("Item Class: Bows"));
        let agora = Instant::now();
        state.copied(true, Dictionary::new(UiLang::PtBr), agora);
        assert!(state.toast.is_some());
        state.tick(agora + TOAST_OK + Duration::from_millis(1));
        assert!(state.toast.is_none());
        manda(&mut state, Message::Toggle("x|1".into()));
        assert!(state.open.contains("x|1"));
        manda(&mut state, Message::Toggle("x|1".into()));
        assert!(state.open.is_empty());
        manda(&mut state, Message::Reset);
        assert_eq!(bancada(&state).used_count(), 0);
    }

    /// As 43 classes aparecem com o nome oficial no idioma do jogo, abrem, aceitam uma moeda e desenham.
    #[test]
    fn todas_as_classes_abrem_aplicam_e_desenham() {
        let mut state = State::default();
        assert_eq!(state.classes.len(), craft::class_slugs().len(), "todo arquivo embutido está no índice");
        assert!(state.classes.len() >= 43, "{}", state.classes.len());
        for names in [GameNames::En, GameNames::Pt] {
            let view = jogo(names);
            let rotulos: HashSet<String> = state
                .classes
                .iter()
                .map(|c| craft::class_label(c, names == GameNames::Pt, |en| view.data.pt_name(en, Some(NameKind::Classes)).map(str::to_owned)))
                .collect();
            assert_eq!(rotulos.len(), state.classes.len(), "um nome para cada classe: {rotulos:?}");
        }
        let slugs: Vec<String> = state.classes.iter().map(|c| c.slug.clone()).collect();
        for slug in slugs {
            manda(&mut state, Message::Class(slug.clone()));
            assert_eq!(state.slug, slug);
            manda(&mut state, Message::Pick("transmute".into()));
            manda(&mut state, Message::Apply);
            assert_eq!(bancada(&state).item.rarity, Rarity::Magic, "{slug}: {:?}", state.toast);
            for tab in bancada(&state).materials.tabs() {
                state.tab = tab;
                let scene = Scene { theme: Theme::default(), dict: Dictionary::new(UiLang::PtBr), pace: Pace::POSED, view: jogo(GameNames::Pt) };
                let _ = state.view(scene);
            }
        }
    }

    #[test]
    fn as_chances_acompanham_o_material_e_os_alvos() {
        let mut state = State::default();
        assert!(state.odds.is_none(), "sem material, sem conta");
        manda(&mut state, Message::Pick("transmute".into()));
        let (odds, cada) = state.odds.clone().unwrap();
        assert!(odds.exact);
        assert_eq!(cada, 0.0, "sem alvo");
        let fam = odds.families[0].fam.clone();
        manda(&mut state, Message::Target(fam.clone()));
        let (_, cada) = state.odds.clone().unwrap();
        assert!((cada - odds.families[0].chance).abs() < 1e-9);
        manda(&mut state, Message::Pick("divine".into()));
        assert!(state.odds.is_none(), "Divine não sorteia");
        manda(&mut state, Message::Pick("alchemy".into()));
        let (sorteio, cada) = state.odds.clone().unwrap();
        assert!(!sorteio.exact, "a Alquimia é estimativa");
        assert!(cada > 0.0, "o alvo marcado continua valendo");
        manda(&mut state, Message::Target(fam.clone()));
        assert!(state.targets.is_empty(), "a estrela de novo desmarca");
        manda(&mut state, Message::Target(fam));
        manda(&mut state, Message::ClearTargets);
        assert!(state.targets.is_empty());
        manda(&mut state, Message::Class("Rings".into()));
        assert!(state.odds.is_none() && state.targets.is_empty(), "outra classe, outra conta");
    }

    /// Todas as abas de material e de origem desenham, nos dois idiomas e com o jogo nos dois idiomas.
    #[test]
    fn tudo_desenha_sem_cair() {
        for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En), (UiLang::PtBr, GameNames::En)] {
            let view = GameView { data: dados(), lang, names };
            let dict = Dictionary::new(lang).with_game(names);
            let mut state = State::default();
            state.update(Message::Pick("alchemy".into()), view, Instant::now());
            state.update(Message::Apply, view, Instant::now());
            state.used_open = true;
            for tab in bancada(&state).materials.tabs() {
                for origin in [Origin::Base, Origin::Desecrated, Origin::Essence, Origin::Alloy, Origin::Other] {
                    state.tab = tab;
                    state.origin = origin;
                    state.open.insert("Life|1".into());
                    let scene = Scene { theme: Theme::default(), dict, pace: Pace::POSED, view };
                    let _ = state.view(scene);
                }
            }
        }
    }
}
