//! O que o item precisa ter e o que não pode ter, nas telas da busca de upgrades (os canvas "PoB2 — busca com
//! modificadores exigidos" e "PoB2 — filtros da busca de upgrades", 14/12/2026): as seções "O item precisa ter" (os
//! modificadores e os encaixes vazios) e "O item não pode ter" no meio dos filtros, a lista de modificadores do slot à
//! direita, o que cada anúncio tem do que foi pedido e as saídas quando ninguém vende.
//!
//! As regras (a lista de cada slot, os tiers, o valor de um item) são do [`gde_core::pob::wanted`]; a escolha fica no
//! `config.json`, por slot, e vale para todas as builds. Aqui só o desenho: quem muda alguma coisa é o
//! [`super::upgrade::State::update`].

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, tooltip, Column, Row, Space};
use iced::{Alignment, Border, Color, Element, Length, Padding};

use gde_core::config::{GameNames, Pob, SlotWanted};
use gde_core::maps::profiles::fold;
use gde_core::pob::trade::TradeListing;
use gde_core::pob::wanted::{
    already, catalog, socket_limit, value_in, value_worn, ways_out, Asked, Group, Relax, SlotMod, Want, MAX_BLOCKED, MAX_WANTED,
};
use gde_core::pob::{slot_label, BuildSummary, Equipped};
use gde_core::price::check::num;
use gde_core::{Dictionary, UiLang};

use super::look;
use super::upgrade::{plural, Choice, Message};
use crate::theme::{self as tk, Fs, Theme};
use crate::upgrade_search::Found;
use crate::widgets::{self, Icon, Touch};

/// Quantas sugestões de conforto aparecem embaixo da lista.
const SUGGESTIONS: usize = 4;
/// Até quantos modificadores o pé estreito dos resultados diz pelo nome; com mais, só a quantidade.
const NAMED: usize = 2;

/// O que o jogador exige e proíbe num slot, e de onde isso sai.
pub(super) struct SlotWants<'a> {
    /// O slot do PoB2, nas armas com o conjunto (`Weapon 1 Swap`): cada conjunto de armas tem as escolhas dele.
    pub slot: String,
    /// Os modificadores que o item do slot pode ter (vazia: a mão vazia, sem tipo de arma).
    pub list: &'static [SlotMod],
    pub wants: Vec<Want>,
    /// Quantos bastam (`None`: todos).
    pub at_least: Option<usize>,
    /// O que o item não pode ter.
    pub blocked: Vec<&'static SlotMod>,
    /// Quantos encaixes vazios ele precisa ter (0: tanto faz), e até quantos dá para pedir (0: o tipo não tem encaixe).
    pub sockets: u32,
    pub socket_limit: u32,
    pub worn: Option<&'a Equipped>,
}

impl<'a> SlotWants<'a> {
    /// `class` é a classe do item copiado no jogo, que manda no tipo da arma; sem ele, vale o item da build.
    pub fn read(slot: String, class: Option<&str>, build: Option<&'a BuildSummary>, config: &Pob) -> Self {
        let worn = build.and_then(|build| build.item(&slot));
        let kind = class.or_else(|| worn.map(|worn| if worn.base.is_empty() { worn.name.as_str() } else { worn.base.as_str() }));
        let (list, socket_limit) = (catalog(&slot, kind), socket_limit(&slot, kind));
        let empty = SlotWanted::default();
        let saved = config.wanted.get(&slot).unwrap_or(&empty);
        // Os guardados que o item do slot não pode ter (a arma mudou de tipo) ficam na config e não entram na busca.
        let of_slot = |key: &str| list.iter().find(|spec| spec.key == key);
        let wants: Vec<Want> = saved
            .mods
            .iter()
            .filter_map(|wanted| Some(Want { spec: of_slot(&wanted.key)?, min: wanted.min }))
            .take(MAX_WANTED)
            .collect();
        let blocked = saved.blocked.iter().filter_map(|key| of_slot(key)).take(MAX_BLOCKED).collect();
        let at_least = saved.at_least.map(|n| n as usize).filter(|n| (1..wants.len()).contains(n));
        let sockets = saved.sockets.unwrap_or(0).min(socket_limit);
        Self { slot, list, wants, at_least, blocked, sockets, socket_limit, worn }
    }

    /// O pedido, como a busca o leva.
    pub fn asked(self) -> Asked {
        Asked { mods: self.wants, at_least: self.at_least, blocked: self.blocked, sockets: self.sockets, ..Asked::default() }
    }

    /// Quantas escolhas do jogador valem no slot: cada modificador exigido ou proibido, e os encaixes.
    pub fn choices(&self) -> usize {
        self.wants.len() + self.blocked.len() + usize::from(self.sockets > 0)
    }

    pub fn worn_value(&self, spec: &SlotMod) -> Option<f64> {
        self.worn.and_then(|worn| value_worn(&spec.key, worn))
    }

    pub fn full(&self) -> bool {
        self.wants.len() >= MAX_WANTED
    }

    pub fn blocked_full(&self) -> bool {
        self.blocked.len() >= MAX_BLOCKED
    }

    fn has(&self, spec: &SlotMod) -> bool {
        self.wants.iter().any(|want| want.spec.key == spec.key)
    }

    fn blocks(&self, spec: &SlotMod) -> bool {
        self.blocked.iter().any(|blocked| blocked.key == spec.key)
    }

    /// O que o item de hoje tem e ainda não foi exigido nem proibido, até onde couber.
    pub fn to_keep(&self) -> Vec<Want> {
        let room = MAX_WANTED.saturating_sub(self.wants.len());
        let all = self.worn.map(|worn| already(self.list, worn)).unwrap_or_default();
        all.into_iter().filter(|want| !self.has(want.spec) && !self.blocks(want.spec)).take(room).collect()
    }
}

/// Quantas escolhas do jogador valem neste slot, para o número da lista de slots.
pub(super) fn count(slot: &str, class: Option<&str>, build: Option<&BuildSummary>, config: &Pob) -> usize {
    // Sem nada guardado, nem monta a lista do slot.
    if config.wanted.contains_key(slot) { SlotWants::read(slot.to_owned(), class, build, config).choices() } else { 0 }
}

// ───────────────────────── os textos ─────────────────────────

/// Um valor do modificador, com a porcentagem quando ele é uma: `30%`, `1,5`.
fn amount(spec: &SlotMod, value: f64, lang: UiLang) -> String {
    format!("{}{}", num(value, lang), if spec.percent { "%" } else { "" })
}

/// De quanto a quanto o modificador vai: `10 a 35%`.
fn range(spec: &SlotMod, dict: Dictionary) -> String {
    let lang = dict.lang();
    let low = spec.steps.first().copied().unwrap_or(spec.top);
    if (spec.top - low).abs() < 1e-9 {
        return amount(spec, low, lang);
    }
    dict.tp("pob.want.range", &[("from", &num(low, lang)), ("to", &amount(spec, spec.top, lang))])
}

/// O que a busca pediu, uma linha por assunto: "Exige: Velocidade de movimento (mín. 30%), ...", os encaixes e "Proíbe:
/// ...". Com muitos modificadores, só quantos são.
pub(super) fn summary(dict: Dictionary, game: GameNames, asked: &Asked) -> Vec<String> {
    let mut out = Vec::new();
    let total = asked.mods.len();
    let count = total.to_string();
    let mods = named(dict, game, &asked.mods).join(", ");
    match asked.at_least.map(|n| n.to_string()) {
        _ if total == 0 => {}
        Some(n) if total > NAMED => out.push(dict.tp("pob.want.summary.someOf", &[("n", &n), ("total", &count)])),
        Some(n) => out.push(dict.tp("pob.want.summary.some", &[("n", &n), ("mods", &mods)])),
        None if total > NAMED => out.push(dict.tp("pob.want.summary.count", &[("n", &count)])),
        None => out.push(dict.tp("pob.want.summary.all", &[("mods", &mods)])),
    }
    if asked.sockets > 0 {
        out.push(dict.tp("pob.want.summary.sockets", &[("sockets", &empty_sockets(dict, asked.sockets))]));
    }
    if asked.blocked.len() > NAMED {
        out.push(dict.tp("pob.want.summary.blocked.n", &[("n", &asked.blocked.len().to_string())]));
    } else if !asked.blocked.is_empty() {
        let names: Vec<&str> = asked.blocked.iter().map(|spec| spec.name(game)).collect();
        out.push(dict.tp("pob.want.summary.blocked", &[("mods", &names.join(", "))]));
    }
    out
}

/// "1 encaixe vazio", "2 encaixes vazios".
fn empty_sockets(dict: Dictionary, n: u32) -> String {
    plural(dict, "pob.want.sockets.empty", n as usize)
}

/// Cada modificador exigido, com o mínimo dele.
fn named(dict: Dictionary, game: GameNames, wants: &[Want]) -> Vec<String> {
    let each = |want: &Want| {
        let min = dict.tp("pob.want.min", &[("value", &amount(want.spec, want.min, dict.lang()))]);
        format!("{} ({min})", want.spec.name(game))
    };
    wants.iter().map(each).collect()
}

/// Tudo o que foi pedido, numa linha: os exigidos, os encaixes e os proibidos ("sem ...").
fn everything(dict: Dictionary, game: GameNames, asked: &Asked) -> String {
    let mut out = named(dict, game, &asked.mods);
    out.extend((asked.sockets > 0).then(|| empty_sockets(dict, asked.sockets)));
    out.extend(asked.blocked.iter().map(|spec| dict.tp("pob.want.without", &[("mod", spec.name(game))])));
    out.join(", ")
}

/// Na contagem dos anúncios: todos têm o que foi exigido, ou pelo menos tantos.
pub(super) fn tally(dict: Dictionary, asked: &Asked) -> Option<String> {
    let total = asked.mods.len();
    (total > 0).then(|| match asked.at_least {
        Some(n) => dict.tp("pob.want.tally.some", &[("n", &n.to_string()), ("total", &total.to_string())]),
        None => dict.t("pob.want.tally.all"),
    })
}

/// O aviso do que ficou fora da busca porque a lista do site não tem.
pub(super) fn left_out(dict: Dictionary, game: GameNames, asked: &Asked) -> Option<String> {
    let names: Vec<&str> = asked.left_out.iter().map(|spec| spec.name(game)).collect();
    (!names.is_empty()).then(|| dict.tp("pob.want.leftOut", &[("mods", &names.join(", "))]))
}

/// Os anúncios que o site mandou e o Guia tirou, e por quê.
pub(super) fn dropped(dict: Dictionary, found: &Found) -> impl Iterator<Item = String> {
    [("pob.want.dropped.sockets", found.dropped.sockets), ("pob.want.dropped.blocked", found.dropped.blocked)]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(move |(key, n)| plural(dict, key, n))
}

// ───────────────────────── os filtros ─────────────────────────

/// "O item precisa ter" e "O item não pode ter", no meio dos filtros. `open` é a lista de modificadores aberta à direita.
pub(super) fn section<'a>(theme: Theme, dict: Dictionary, game: GameNames, slot: &SlotWants<'a>, open: bool) -> Element<'a, Message> {
    let must = must_have(theme, dict, game, slot, open);
    let never = (!slot.list.is_empty()).then(|| must_not(theme, dict, game, slot, open));
    Column::new().spacing(theme.px(18.0)).push(must).push(never).into()
}

/// "O item precisa ter": a regra (todos, pelo menos N), as linhas do que foi exigido, com o mínimo que anda de tier em
/// tier, as sugestões de conforto e os encaixes vazios.
fn must_have<'a>(theme: Theme, dict: Dictionary, game: GameNames, slot: &SlotWants<'a>, open: bool) -> Element<'a, Message> {
    let total = slot.wants.len();
    let mut head = Row::new()
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center)
        .push(look::caption(theme, &dict.t("pob.want.title"), tk::COPPER));
    if total > 1 {
        let rules: Vec<Choice<Option<u32>>> = std::iter::once(Choice::new(dict.t("pob.want.rule.all"), None))
            .chain((1..total as u32).map(|n| Choice::new(dict.tp("pob.want.rule.some", &[("n", &n.to_string())]), Some(n))))
            .collect();
        let now = rules.iter().find(|rule| rule.value().map(|n| n as usize) == slot.at_least).cloned();
        head = head.push(widgets::select(theme, rules, now, Message::AtLeast));
    }
    head = head.push(Space::new().width(Length::Fill));
    if slot.list.is_empty() {
        // A mão vazia (ou um tipo que o Guia não conhece): sem item, não há lista de modificadores.
        let why = look::say(theme, dict.t("pob.want.noType"), Fs::Sm, tk::MUTED);
        return column![head, why].spacing(theme.px(10.0)).into();
    }
    head = head.push(widgets::small_action_toggle(theme, Icon::Plus, dict.t("pob.want.add"), open, Message::Mods));

    let mut body = Column::new().spacing(theme.px(10.0)).push(head);
    if slot.wants.is_empty() {
        body = body.push(look::say(theme, dict.t("pob.want.none"), Fs::Sm, tk::TEXT_2));
    } else {
        let rows = slot.wants.iter().map(|want| want_line(theme, dict, game, want, slot.worn_value(want.spec)));
        body = body.push(Column::with_children(rows).spacing(theme.px(6.0)));
    }
    let suggested: Vec<Element<'a, Message>> = slot
        .list
        .iter()
        .filter(|spec| spec.group == Group::Comfort && !slot.has(spec) && !slot.blocks(spec))
        .take(if slot.full() { 0 } else { SUGGESTIONS })
        .map(|spec| pill(theme, Icon::Plus, spec.name(game), (tk::COPPER_2, tk::COPPER_DIM, tk::COPPER), Message::Want(spec)))
        .collect();
    if !suggested.is_empty() {
        body = body.push(pills(theme, suggested));
    }
    if slot.socket_limit > 0 {
        body = body.push(sockets_line(theme, dict, slot));
    }
    body.into()
}

/// "O item não pode ter": o que foi proibido; um toque, e sai da lista.
fn must_not<'a>(theme: Theme, dict: Dictionary, game: GameNames, slot: &SlotWants<'a>, open: bool) -> Element<'a, Message> {
    let head = row![
        look::caption(theme, &dict.t("pob.want.not.title"), tk::DANGER),
        Space::new().width(Length::Fill),
        widgets::small_action_toggle(theme, Icon::Ban, dict.t("pob.want.not.add"), open, Message::Mods),
    ]
    .align_y(Alignment::Center);
    let body: Element<'a, Message> = if slot.blocked.is_empty() {
        look::say(theme, dict.t("pob.want.not.none"), Fs::Sm, tk::TEXT_2).into()
    } else {
        let colors = (tk::DANGER, tk::with_alpha(tk::DANGER, 0.45), tk::DANGER);
        let each = slot.blocked.iter().map(|spec| {
            let face = pill(theme, Icon::Hide, spec.name(game), colors, Message::Block(spec));
            widgets::hint(theme, face, dict.tp("pob.want.not.allow", &[("mod", spec.name(game))]), tooltip::Position::Top)
        });
        pills(theme, each.collect())
    };
    column![head, body].spacing(theme.px(10.0)).into()
}

/// Os encaixes de runa vazios que o item precisa ter, no desenho das linhas do que foi exigido.
fn sockets_line<'a>(theme: Theme, dict: Dictionary, slot: &SlotWants<'a>) -> Element<'a, Message> {
    let now = slot.sockets;
    let today = slot.worn.map(|worn| match (worn.sockets, worn.empty_sockets) {
        (0, _) => dict.t("pob.want.sockets.today.0"),
        (all, free) => {
            let free = if free == 0 { dict.t("pob.want.sockets.free.0") } else { plural(dict, "pob.want.sockets.free", free as usize) };
            format!("{}, {free}", plural(dict, "pob.want.sockets.today", all as usize))
        }
    });
    let min = match now {
        0 => dict.t("pob.want.sockets.any"),
        n => dict.tp("pob.want.min", &[("value", &n.to_string())]),
    };
    stepped(
        theme,
        dict.t("pob.want.sockets"),
        today,
        (min, if now > 0 { tk::TEXT } else { tk::MUTED }),
        (now.checked_sub(1).map(Message::Sockets), (now < slot.socket_limit).then(|| Message::Sockets(now + 1))),
        (now > 0).then_some(Message::Sockets(0)),
    )
}

/// Uma linha do que foi exigido: o nome, o que o item de hoje tem, o mínimo (− e + de tier em tier) e o × de tirar.
fn want_line<'a>(theme: Theme, dict: Dictionary, game: GameNames, want: &Want, today: Option<f64>) -> Element<'a, Message> {
    let (spec, lang) = (want.spec, dict.lang());
    let today = match today {
        Some(value) => dict.tp("pob.want.today", &[("value", &amount(spec, value, lang))]),
        None => dict.t("pob.want.today.none"),
    };
    let to = |min: Option<f64>| min.map(|min| Message::WantMin(spec, min));
    stepped(
        theme,
        spec.name(game).to_owned(),
        Some(today),
        (dict.tp("pob.want.min", &[("value", &amount(spec, want.min, lang))]), tk::TEXT),
        (to(spec.step(want.min, false)), to(spec.step(want.min, true))),
        Some(Message::Want(spec)),
    )
}

/// Uma linha que se ajusta: o nome, o item de hoje embaixo, o valor entre o − e o + e o × de tirar (apagado quando não há
/// o que tirar).
fn stepped<'a>(
    theme: Theme,
    name: String,
    today: Option<String>,
    (value, ink): (String, Color),
    (less, more): (Option<Message>, Option<Message>),
    remove: Option<Message>,
) -> Element<'a, Message> {
    let side = iced::Size::new(theme.px(30.0), theme.px(34.0));
    let value = look::say(theme, value, Fs::Md, ink)
        .width(Length::Fixed(theme.px(88.0)))
        .wrapping(text::Wrapping::None)
        .align_x(iced::alignment::Horizontal::Center);
    let line = row![
        column![look::say(theme, name, Fs::Md, tk::TEXT)]
            .push(today.map(|today| look::say(theme, today, Fs::Xs, tk::MUTED)))
            .width(Length::Fill),
        widgets::ghost_btn(theme, Icon::Minus, theme.px(14.0), side, tk::TEXT_2, less),
        value,
        widgets::ghost_btn(theme, Icon::Plus, theme.px(14.0), side, tk::TEXT_2, more),
        widgets::ghost_btn(theme, Icon::Hide, theme.px(12.0), side, tk::MUTED, remove),
    ]
    .spacing(theme.px(2.0))
    .align_y(Alignment::Center);
    look::inset(theme, line)
        .padding(Padding { top: theme.px(4.0), right: theme.px(4.0), bottom: theme.px(4.0), left: theme.px(12.0) })
        .into()
}

fn pills<'a>(theme: Theme, each: Vec<Element<'a, Message>>) -> Element<'a, Message> {
    Row::with_children(each).spacing(theme.px(8.0)).wrap().vertical_spacing(theme.px(8.0)).into()
}

/// Uma pílula que se toca: a sugestão entra, o proibido sai. As cores são a do ícone, a da borda e a da borda acesa.
fn pill<'a>(theme: Theme, icon: Icon, name: &str, colors: (Color, Color, Color), message: Message) -> Element<'a, Message> {
    let (ink, edge, lit) = colors;
    let face = row![widgets::glyph(theme, icon, theme.px(12.0), ink), look::say(theme, name, Fs::Sm, tk::TEXT_2)]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center);
    button(face)
        .padding(Padding::from([theme.px(4.0), theme.px(12.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(iced::Background::Color(widgets::veil(touch, 0.0))),
                border: Border { color: if touch.lit() { lit } else { edge }, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            }
        })
        .into()
}

/// A lista de modificadores do slot, na coluna da direita: a procura, o "Exigir o que o item já tem", os grupos (o toque
/// no nome exige, no sinal da ponta proíbe) e, no pé, onde a escolha fica guardada.
pub(super) fn panel<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    slot: &SlotWants<'a>,
    query: &'a str,
) -> Element<'a, Message> {
    let head = row![
        look::column_title(theme, &dict.t("pob.want.panel")),
        Space::new().width(Length::Fill),
        widgets::link(theme, dict.t("pob.trade.adv.close"), Message::Mods),
    ]
    .align_y(Alignment::Center);

    let search =
        widgets::search_field_clearable(theme, &dict.t("pob.want.search"), query, Message::ModSearch, Message::ModSearch(String::new()));
    let legend = |icon: Icon, color: Color, key: &str| {
        row![widgets::glyph(theme, icon, theme.px(12.0), color), look::say(theme, dict.t(key), Fs::Xs, tk::MUTED)]
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
    };
    let legend = row![
        legend(Icon::Check, tk::COPPER_2, "pob.want.legend.want"),
        legend(Icon::Ban, tk::DANGER, "pob.want.legend.block"),
    ]
    .spacing(theme.px(16.0));
    let mut top = Column::new().spacing(theme.px(8.0)).push(search).push(legend);
    let keep = slot.to_keep();
    if let (Some(worn), false) = (slot.worn, keep.is_empty()) {
        let item = widgets::ellipsis(if worn.name.is_empty() { &worn.base } else { &worn.name }, 24);
        let label = format!("{} · {}", dict.tp("pob.want.keep", &[("item", &item)]), plural(dict, "pob.want.mods", keep.len()));
        top = top.push(widgets::accent_link(theme, label, Message::WantAll));
    }

    let name = slot_label(&slot.slot, game);
    let words: Vec<String> = fold(query).split_whitespace().map(str::to_owned).collect();
    let mut groups = Column::new().spacing(theme.px(16.0));
    let mut any = false;
    for group in Group::ALL {
        let mods: Vec<&'static SlotMod> =
            slot.list.iter().filter(|spec| spec.group == group && matches(spec, &words)).collect();
        if mods.is_empty() {
            continue;
        }
        any = true;
        let mut block = Column::new()
            .push(look::caption(theme, &dict.t(group.key()), tk::COPPER))
            .push(look::say(theme, dict.t(&format!("{}.d", group.key())), Fs::Xs, tk::MUTED))
            .push(Space::new().height(theme.px(4.0)));
        for spec in mods {
            block = block.push(mod_line(theme, dict, game, slot, spec));
        }
        groups = groups.push(block);
    }
    if !any {
        groups = groups.push(look::say(theme, dict.tp("pob.want.search.none", &[("slot", &name)]), Fs::Sm, tk::MUTED));
    }

    let pad = Padding { top: theme.px(12.0), right: theme.px(16.0), bottom: theme.px(10.0), left: theme.px(16.0) };
    let body = column![container(top).padding(pad), widgets::hairline(tk::LINE), look::scroll(theme, groups)].height(Length::Fill);
    let (total, blocked) = (slot.wants.len(), slot.blocked.len());
    let saved = if slot.full() {
        dict.tp("pob.want.saved.max", &[("n", &MAX_WANTED.to_string()), ("slot", &name)])
    } else if blocked > 0 {
        dict.tp("pob.want.saved.both", &[("n", &total.to_string()), ("m", &blocked.to_string()), ("slot", &name)])
    } else {
        dict.tp(if total == 1 { "pob.want.saved.1" } else { "pob.want.saved.n" }, &[("n", &total.to_string()), ("slot", &name)])
    };
    let mut foot = Row::new()
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center)
        .push(look::say(theme, saved, Fs::Sm, tk::MUTED).width(Length::Fill));
    if total + blocked > 0 {
        foot = foot.push(widgets::link(theme, dict.t("pob.want.clear"), Message::WantNone));
    }
    look::lit_frame(theme, head, body, Some(foot.into()))
}

/// Uma linha da lista: o nome com a caixa de exigir, a faixa de valores e, na ponta, o sinal de proibir.
fn mod_line<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    slot: &SlotWants<'a>,
    spec: &'static SlotMod,
) -> Element<'a, Message> {
    let (on, blocked) = (slot.has(spec), slot.blocks(spec));
    let name = spec.name(game);
    // Com o limite do slot, só dá para tirar.
    let want = (on || !slot.full()).then_some(Message::Want(spec));
    let block = (blocked || !slot.blocked_full()).then_some(Message::Block(spec));
    let hint = if blocked {
        dict.tp("pob.want.not.allow", &[("mod", name)])
    } else if block.is_none() {
        dict.tp("pob.want.not.max", &[("n", &MAX_BLOCKED.to_string())])
    } else {
        dict.tp("pob.want.not.block", &[("mod", name)])
    };
    let (tail, ink, sign) = if blocked {
        (look::say(theme, dict.t("pob.want.not.tag"), Fs::Sm, tk::DANGER), tk::MUTED, tk::DANGER)
    } else {
        (look::say(theme, range(spec, dict), Fs::Sm, tk::MUTED), tk::TEXT_2, tk::MUTED)
    };
    let tail = tail.wrapping(text::Wrapping::None).into();
    let side = iced::Size::new(theme.px(30.0), theme.px(30.0));
    let ban = widgets::ghost_btn(theme, Icon::Ban, theme.px(15.0), side, sign, block);
    row![
        widgets::check_line(theme, None, name.to_owned(), Some(tail), on, false, ink, want),
        widgets::hint(theme, ban, hint, tooltip::Position::Left),
    ]
    .spacing(theme.px(2.0))
    .align_y(Alignment::Center)
    .into()
}

/// Se o modificador tem todas as palavras procuradas, em qualquer um dos dois idiomas do jogo.
fn matches(spec: &SlotMod, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let text = fold(&format!("{} {} {}", spec.name(GameNames::Pt), spec.name(GameNames::En), spec.key));
    words.iter().all(|word| text.contains(word.as_str()))
}

/// O número de escolhas do jogador, na linha do slot.
pub(super) fn badge<'a>(theme: Theme, count: usize) -> Element<'a, Message> {
    let side = theme.px(24.0);
    container(look::say(theme, count.to_string(), Fs::Xs, tk::FORGE_TEXT))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .center_x(Length::Fixed(side))
        .center_y(Length::Fixed(side))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)),
            border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

// ───────────────────────── os resultados ─────────────────────────

/// O que o anúncio tem do que foi exigido, embaixo dos selos da lista: "✓ Velocidade de movimento 30%", "✓ 1 encaixe
/// vazio". No "pelo menos", o que falta nele, ou não chega ao mínimo, fica apagado.
pub(super) fn has_line<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    asked: &Asked,
    listing: &TradeListing,
) -> Option<Element<'a, Message>> {
    let mods = asked.mods.iter().map(|want| {
        let value = value_in(&want.spec.key, &listing.item_text);
        let label = match value {
            Some(value) => format!("{} {}", want.spec.name(game), amount(want.spec, value, dict.lang())),
            None => want.spec.name(game).to_owned(),
        };
        (asked.at_least.is_none() || value.is_some_and(|value| value + 1e-9 >= want.min), label)
    });
    let sockets = (asked.sockets > 0).then(|| (true, empty_sockets(dict, listing.empty_sockets)));
    let each: Vec<Element<'a, Message>> = mods
        .chain(sockets)
        .map(|(there, label)| {
            let (icon, color, ink) = if there { (Icon::Check, tk::OK, tk::TEXT_2) } else { (Icon::Hide, tk::MUTED, tk::MUTED) };
            row![widgets::glyph(theme, icon, theme.px(12.0), color), look::say(theme, label, Fs::Sm, ink)]
                .spacing(theme.px(4.0))
                .align_y(Alignment::Center)
                .into()
        })
        .collect();
    (!each.is_empty()).then(|| Row::with_children(each).spacing(theme.px(14.0)).wrap().vertical_spacing(theme.px(2.0)).into())
}

/// No anúncio escolhido, o que foi exigido ao lado do que o item de hoje tem: "25% → 30%".
pub(super) fn before_after<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    asked: &Asked,
    listing: &TradeListing,
    worn: Option<&Equipped>,
) -> Option<Element<'a, Message>> {
    if asked.mods.is_empty() && asked.sockets == 0 {
        return None;
    }
    let lang = dict.lang();
    let head = row![
        look::caption(theme, &dict.t("pob.want.asked"), tk::COPPER),
        Space::new().width(Length::Fill),
        look::say(theme, dict.t("pob.want.beforeAfter"), Fs::Xs, tk::MUTED),
    ]
    .align_y(Alignment::Center);
    // O nome, quanto o item de hoje tem e quanto o do anúncio tem, com o texto de cada valor.
    let line = |name: String, today: Option<f64>, there: Option<f64>, say: &dyn Fn(f64) -> String| {
        let shown = |value: Option<f64>| value.map_or_else(|| dict.t("pob.want.lacks"), say);
        let color = match (there.unwrap_or_default()).total_cmp(&today.unwrap_or_default()) {
            std::cmp::Ordering::Greater => tk::OK,
            std::cmp::Ordering::Less => tk::DANGER,
            std::cmp::Ordering::Equal => tk::TEXT,
        };
        row![
            look::say(theme, name, Fs::Sm, tk::TEXT_2).width(Length::Fill),
            look::say(theme, shown(today), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
            widgets::glyph(theme, Icon::ArrowRight, theme.px(12.0), tk::MUTED),
            look::say(theme, shown(there), Fs::Sm, color).wrapping(text::Wrapping::None),
        ]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center)
    };
    let mut body = Column::new().spacing(theme.px(6.0)).push(head);
    for want in &asked.mods {
        let spec = want.spec;
        let today = worn.and_then(|worn| value_worn(&spec.key, worn));
        let there = value_in(&spec.key, &listing.item_text);
        body = body.push(line(spec.name(game).to_owned(), today, there, &|value| amount(spec, value, lang)));
    }
    if asked.sockets > 0 {
        let some = |n: u32| (n > 0).then(|| f64::from(n));
        let today = worn.and_then(|worn| some(worn.empty_sockets));
        body = body.push(line(dict.t("pob.want.sockets"), today, some(listing.empty_sockets), &|value| num(value, lang)));
    }
    Some(look::inset(theme, body).into())
}

/// Se não sobrou anúncio nenhum e o motivo pode ser o que o jogador pediu: ninguém vende, ou os que o site mandou não
/// serviam.
pub(super) fn nobody_sells(found: &Found) -> bool {
    let cut = found.stopped || found.net_error.is_some() || found.motor_error.is_some();
    !cut && found.candidates.is_empty() && found.asked.narrows() && (found.total == 0 || found.dropped.total() > 0)
}

/// Ninguém vende um item com tudo o que foi pedido: o que foi pedido e as saídas. O Guia não afrouxa sozinho o que o
/// jogador escolheu.
pub(super) fn nobody<'a>(theme: Theme, dict: Dictionary, game: GameNames, found: &Found, busy: bool) -> Element<'a, Message> {
    let asked = &found.asked;
    let total = asked.mods.len();
    let slot = slot_label(&found.weights.slot, game);
    let only_mods = asked.blocked.is_empty() && asked.sockets == 0;
    let title = match asked.at_least {
        _ if !only_mods => dict.tp("pob.want.nobody.any", &[("slot", &slot)]),
        Some(n) => dict.tp("pob.want.nobody.some", &[("slot", &slot), ("n", &n.to_string()), ("total", &total.to_string())]),
        None if total == 1 => dict.tp("pob.want.nobody.1", &[("slot", &slot)]),
        None => dict.tp("pob.want.nobody.n", &[("slot", &slot), ("n", &total.to_string())]),
    };
    let list = everything(dict, game, asked);
    let why = match found.dropped.total() {
        0 => dict.tp("pob.want.nobody.d", &[("mods", &list)]),
        1 => dict.tp("pob.want.nobody.dropped.1", &[("mods", &list)]),
        n => dict.tp("pob.want.nobody.dropped.n", &[("n", &n.to_string()), ("mods", &list)]),
    };
    let mut ways = Column::new().spacing(theme.px(8.0));
    for (index, way) in ways_out(asked).into_iter().enumerate() {
        let (icon, label) = match &way {
            Relax::AtLeast(n) => {
                let (n, total) = (n.to_string(), total.to_string());
                (Icon::Check, dict.tp("pob.want.relax.atLeast", &[("n", &n), ("total", &total)]))
            }
            Relax::Lower(want) => {
                let min = amount(want.spec, want.min, dict.lang());
                (Icon::Minus, dict.tp("pob.want.relax.lower", &[("mod", want.spec.name(game)), ("min", &min)]))
            }
            Relax::Drop(spec) => (Icon::Hide, dict.tp("pob.want.relax.drop", &[("mod", spec.name(game))])),
            Relax::Sockets(0) => (Icon::Minus, dict.t("pob.want.relax.sockets.0")),
            Relax::Sockets(n) => {
                (Icon::Minus, dict.tp("pob.want.relax.sockets", &[("sockets", &empty_sockets(dict, *n))]))
            }
            Relax::Allow(spec) => (Icon::Check, dict.tp("pob.want.not.allow", &[("mod", spec.name(game))])),
        };
        ways = ways.push(widgets::wide_btn(theme, icon, label, (!busy).then_some(Message::Relax(way)), index == 0));
    }
    ways = ways.push(widgets::wide_btn(theme, Icon::Sliders, dict.t("pob.want.relax.edit"), Some(Message::Edit), false));
    column![
        look::heading(theme, title, Fs::Lg),
        look::say(theme, why, Fs::Md, tk::TEXT_2),
        ways,
    ]
    .spacing(theme.px(12.0))
    .into()
}

/// A coluna da direita quando ninguém vende: o que o Guia já fez e no que ele não mexe.
pub(super) fn nobody_side<'a>(theme: Theme, dict: Dictionary, found: &Found) -> Element<'a, Message> {
    let mut out = Column::new().spacing(theme.px(12.0));
    if found.adjusted > 0 {
        out = out.push(look::say(theme, dict.t("pob.want.nobody.tried"), Fs::Md, tk::TEXT_2));
    }
    out.push(look::say(theme, dict.t("pob.want.nobody.yours"), Fs::Md, tk::TEXT_2)).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lista() -> &'static [SlotMod] {
        catalog("Boots", None)
    }

    fn quer(key: &str, min: f64) -> Want {
        Want { spec: lista().iter().find(|spec| spec.key == key).expect("o modificador"), min }
    }

    #[test]
    fn os_textos_do_que_foi_exigido() {
        let (pt, en) = (Dictionary::new(UiLang::PtBr), Dictionary::new(UiLang::En));
        let ms = quer("#% increased movement speed", 30.0);
        assert_eq!(range(ms.spec, pt), "10 a 35%");
        assert_eq!(range(ms.spec, en), "10 to 35%");
        let mut asked = Asked { mods: vec![ms, quer("#% increased rarity of items found", 11.0)], ..Asked::default() };
        assert_eq!(
            summary(pt, GameNames::Pt, &asked),
            ["Exige: Velocidade de movimento (mín. 30%), Raridade de itens encontrados (mín. 11%)"]
        );
        assert_eq!(left_out(pt, GameNames::Pt, &asked), None);
        asked.at_least = Some(1);
        assert_eq!(
            summary(en, GameNames::En, &asked),
            ["Requires at least 1 of: Movement Speed (min. 30%), Rarity of Items found (min. 11%)"]
        );
        assert!(tally(pt, &asked).is_some_and(|line| line.contains("1 dos 2")));
        asked.mods.push(quer("#% to chaos resistance", 4.0));
        assert_eq!(summary(pt, GameNames::Pt, &asked), ["Exige pelo menos 1 de 3 modificadores"], "muitos: só quantos");
        asked.at_least = None;
        assert_eq!(summary(en, GameNames::En, &asked), ["Requires 3 modifiers"]);
        assert_eq!((tally(pt, &Asked::default()), summary(pt, GameNames::Pt, &Asked::default())), (None, Vec::new()));
    }

    /// Os encaixes e os proibidos têm linha própria; nas saídas, tudo numa frase só.
    #[test]
    fn os_textos_do_que_o_item_nao_pode_ter() {
        let (pt, en) = (Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt), Dictionary::new(UiLang::En));
        let (ms, vida) = (quer("#% increased movement speed", 30.0), quer("# to maximum life", 0.0).spec);
        let mut asked = Asked { mods: vec![ms], blocked: vec![vida], sockets: 2, ..Asked::default() };
        assert_eq!(
            summary(pt, GameNames::Pt, &asked),
            [
                "Exige: Velocidade de movimento (mín. 30%)",
                "Pelo menos 2 encaixes vazios",
                "Proíbe: Vida máxima"
            ]
        );
        assert_eq!(everything(pt, GameNames::Pt, &asked), "Velocidade de movimento (mín. 30%), 2 encaixes vazios, sem Vida máxima");
        asked.sockets = 1;
        assert_eq!(everything(en, GameNames::En, &asked), "Movement Speed (min. 30%), 1 empty socket, no Maximum Life");
        asked.blocked = lista()[..3].iter().collect();
        assert_eq!(summary(en, GameNames::En, &asked)[2], "Forbids 3 modifiers");
    }

    #[test]
    fn a_procura_acha_sem_acento_e_nos_dois_idiomas() {
        let ms = quer("#% increased movement speed", 30.0).spec;
        let palavras = |texto: &str| fold(texto).split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        assert!(matches(ms, &palavras("")));
        assert!(matches(ms, &palavras("MOVIMENTO veloc")));
        assert!(matches(ms, &palavras("movement")));
        assert!(!matches(ms, &palavras("movimento raridade")));
    }
}
