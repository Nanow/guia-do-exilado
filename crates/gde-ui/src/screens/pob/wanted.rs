//! O que o item precisa ter, nas telas da busca de upgrades (o canvas "PoB2 — busca com modificadores exigidos",
//! 14/12/2026): a seção "O item precisa ter" no meio dos filtros, a lista de modificadores do slot à direita, o que cada
//! anúncio tem do que foi exigido e as saídas quando ninguém vende.
//!
//! As regras (a lista de cada slot, os tiers, o valor de um item) são do [`gde_core::pob::wanted`]; a escolha fica no
//! `config.json`, por slot, e vale para todas as builds. Aqui só o desenho: quem muda alguma coisa é o
//! [`super::upgrade::State::update`].

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Alignment, Border, Element, Length, Padding};

use gde_core::config::{GameNames, Pob};
use gde_core::maps::profiles::fold;
use gde_core::pob::wanted::{already, catalog, value_in, value_worn, ways_out, Group, Relax, SlotMod, Want, MAX_WANTED};
use gde_core::pob::{slot_name, BuildSummary, Equipped};
use gde_core::price::check::num;
use gde_core::{Dictionary, UiLang};

use super::look;
use super::upgrade::{plural, Choice, Message};
use crate::theme::{self as tk, Fs, Theme};
use crate::upgrade_search::{Asked, Found};
use crate::widgets::{self, Icon, Touch};

/// Quantas sugestões de conforto aparecem embaixo da lista.
const SUGGESTIONS: usize = 4;
/// Até quantos modificadores o pé estreito dos resultados diz pelo nome; com mais, só a quantidade.
const NAMED: usize = 2;

/// O que o jogador exige num slot, e de onde isso sai.
pub(super) struct SlotWants<'a> {
    pub slot: &'a str,
    /// Os modificadores que o item do slot pode ter (vazia: a mão vazia, sem tipo de arma).
    pub list: &'static [SlotMod],
    pub wants: Vec<Want>,
    /// Quantos bastam (`None`: todos).
    pub at_least: Option<usize>,
    pub worn: Option<&'a Equipped>,
}

impl<'a> SlotWants<'a> {
    /// `class` é a classe do item copiado no jogo, que manda no tipo da arma; sem ele, vale o item da build.
    pub fn read(slot: &'a str, class: Option<&str>, build: Option<&'a BuildSummary>, config: &Pob) -> Self {
        let worn = build.and_then(|build| build.item(slot));
        let list = list_of(slot, class, worn);
        let wants = chosen(list, slot, config);
        let at_least = config.wanted.get(slot).and_then(|saved| saved.at_least).map(|n| n as usize);
        Self { slot, list, at_least: at_least.filter(|n| (1..wants.len()).contains(n)), wants, worn }
    }

    pub fn worn_value(&self, spec: &SlotMod) -> Option<f64> {
        self.worn.and_then(|worn| value_worn(&spec.key, worn))
    }

    pub fn full(&self) -> bool {
        self.wants.len() >= MAX_WANTED
    }

    fn has(&self, spec: &SlotMod) -> bool {
        self.wants.iter().any(|want| want.spec.key == spec.key)
    }

    /// O que o item de hoje tem e ainda não foi exigido, até onde couber.
    pub fn to_keep(&self) -> Vec<Want> {
        let room = MAX_WANTED.saturating_sub(self.wants.len());
        let all = self.worn.map(|worn| already(self.list, worn)).unwrap_or_default();
        all.into_iter().filter(|want| !self.has(want.spec)).take(room).collect()
    }
}

fn list_of(slot: &str, class: Option<&str>, worn: Option<&Equipped>) -> &'static [SlotMod] {
    let kind = class.or_else(|| worn.map(|worn| if worn.base.is_empty() { worn.name.as_str() } else { worn.base.as_str() }));
    catalog(slot, kind)
}

/// Os modificadores guardados que o item do slot pode ter. Os outros (a arma mudou de tipo) ficam na config e não entram
/// na busca.
fn chosen(list: &'static [SlotMod], slot: &str, config: &Pob) -> Vec<Want> {
    let Some(saved) = config.wanted.get(slot) else { return Vec::new() };
    saved
        .mods
        .iter()
        .filter_map(|wanted| Some(Want { spec: list.iter().find(|spec| spec.key == wanted.key)?, min: wanted.min }))
        .take(MAX_WANTED)
        .collect()
}

/// Quantos modificadores o jogador exige neste slot, para o número da lista de slots.
pub(super) fn count(slot: &str, class: Option<&str>, build: Option<&BuildSummary>, config: &Pob) -> usize {
    // Sem nada guardado, nem monta a lista do slot.
    if config.wanted.get(slot).is_none_or(|saved| saved.mods.is_empty()) {
        return 0;
    }
    let worn = build.and_then(|build| build.item(slot));
    chosen(list_of(slot, class, worn), slot, config).len()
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

/// O que a busca exigiu, numa linha: "Exige: Velocidade de movimento (mín. 30%), ...", ou só quantos, quando são muitos.
pub(super) fn summary(dict: Dictionary, game: GameNames, asked: &Asked) -> Option<String> {
    if asked.mods.is_empty() {
        return None;
    }
    let total = asked.mods.len();
    let list = named(dict, game, &asked.mods);
    Some(match asked.at_least {
        Some(n) if total > NAMED => dict.tp("pob.want.summary.someOf", &[("n", &n.to_string()), ("total", &total.to_string())]),
        Some(n) => dict.tp("pob.want.summary.some", &[("n", &n.to_string()), ("mods", &list)]),
        None if total > NAMED => dict.tp("pob.want.summary.count", &[("n", &total.to_string())]),
        None => dict.tp("pob.want.summary.all", &[("mods", &list)]),
    })
}

fn named(dict: Dictionary, game: GameNames, wants: &[Want]) -> String {
    let each = |want: &Want| {
        let min = dict.tp("pob.want.min", &[("value", &amount(want.spec, want.min, dict.lang()))]);
        format!("{} ({min})", want.spec.name(game))
    };
    wants.iter().map(each).collect::<Vec<_>>().join(", ")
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
    let names: Vec<&str> = asked.left_out.iter().map(|want| want.spec.name(game)).collect();
    (!names.is_empty()).then(|| dict.tp("pob.want.leftOut", &[("mods", &names.join(", "))]))
}

// ───────────────────────── os filtros ─────────────────────────

/// "O item precisa ter", no meio dos filtros: a regra (todos, pelo menos N), as linhas do que foi exigido, com o mínimo
/// que anda de tier em tier, e as sugestões de conforto. `open` é a lista de modificadores aberta à direita.
pub(super) fn section<'a>(theme: Theme, dict: Dictionary, game: GameNames, slot: &SlotWants<'a>, open: bool) -> Element<'a, Message> {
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
        .filter(|spec| spec.group == Group::Comfort && !slot.has(spec))
        .take(if slot.full() { 0 } else { SUGGESTIONS })
        .map(|spec| suggestion(theme, spec.name(game), Message::Want(spec)))
        .collect();
    if !suggested.is_empty() {
        let pills = Row::with_children(suggested).spacing(theme.px(8.0));
        body = body.push(pills.wrap().vertical_spacing(theme.px(8.0)));
    }
    body.into()
}

/// Uma linha do que foi exigido: o nome, o que o item de hoje tem, o mínimo (− e + de tier em tier) e o × de tirar.
fn want_line<'a>(theme: Theme, dict: Dictionary, game: GameNames, want: &Want, today: Option<f64>) -> Element<'a, Message> {
    let (spec, lang) = (want.spec, dict.lang());
    let today = match today {
        Some(value) => dict.tp("pob.want.today", &[("value", &amount(spec, value, lang))]),
        None => dict.t("pob.want.today.none"),
    };
    let side = iced::Size::new(theme.px(30.0), theme.px(34.0));
    let to = |min: Option<f64>| min.map(|min| Message::WantMin(spec, min));
    let min = look::say(theme, dict.tp("pob.want.min", &[("value", &amount(spec, want.min, lang))]), Fs::Md, tk::TEXT)
        .width(Length::Fixed(theme.px(88.0)))
        .wrapping(text::Wrapping::None)
        .align_x(iced::alignment::Horizontal::Center);
    let line = row![
        column![
            look::say(theme, spec.name(game), Fs::Md, tk::TEXT),
            look::say(theme, today, Fs::Xs, tk::MUTED),
        ]
        .width(Length::Fill),
        widgets::ghost_btn(theme, Icon::Minus, theme.px(14.0), side, tk::TEXT_2, to(spec.step(want.min, false))),
        min,
        widgets::ghost_btn(theme, Icon::Plus, theme.px(14.0), side, tk::TEXT_2, to(spec.step(want.min, true))),
        widgets::ghost_btn(theme, Icon::Hide, theme.px(12.0), side, tk::MUTED, Some(Message::Want(spec))),
    ]
    .spacing(theme.px(2.0))
    .align_y(Alignment::Center);
    look::inset(theme, line)
        .padding(Padding { top: theme.px(4.0), right: theme.px(4.0), bottom: theme.px(4.0), left: theme.px(12.0) })
        .into()
}

/// Uma sugestão: um toque e o modificador entra.
fn suggestion<'a>(theme: Theme, name: &str, message: Message) -> Element<'a, Message> {
    let face = row![widgets::glyph(theme, Icon::Plus, theme.px(12.0), tk::COPPER_2), look::say(theme, name, Fs::Sm, tk::TEXT_2)]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center);
    button(face)
        .padding(Padding::from([theme.px(4.0), theme.px(12.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(iced::Background::Color(widgets::veil(touch, 0.0))),
                border: Border {
                    color: if touch.lit() { tk::COPPER } else { tk::COPPER_DIM },
                    width: 1.0,
                    radius: Radius::new(999.0),
                },
                ..Default::default()
            }
        })
        .into()
}

/// A lista de modificadores do slot, na coluna da direita: a procura, o "Exigir o que o item já tem", os grupos e, no pé,
/// onde a escolha fica guardada.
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
    let mut top = Column::new().spacing(theme.px(8.0)).push(search);
    let keep = slot.to_keep();
    if let (Some(worn), false) = (slot.worn, keep.is_empty()) {
        let item = widgets::ellipsis(if worn.name.is_empty() { &worn.base } else { &worn.name }, 24);
        let label = format!("{} · {}", dict.tp("pob.want.keep", &[("item", &item)]), plural(dict, "pob.want.mods", keep.len()));
        top = top.push(widgets::accent_link(theme, label, Message::WantAll));
    }

    let name = slot_name(slot.slot, game);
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
            let on = slot.has(spec);
            let range = look::say(theme, range(spec, dict), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None).into();
            // Com o limite do slot, só dá para tirar.
            let message = (on || !slot.full()).then_some(Message::Want(spec));
            block = block.push(widgets::check_line(theme, None, spec.name(game).to_owned(), Some(range), on, false, tk::TEXT_2, message));
        }
        groups = groups.push(block);
    }
    if !any {
        groups = groups.push(look::say(theme, dict.tp("pob.want.search.none", &[("slot", &name)]), Fs::Sm, tk::MUTED));
    }

    let pad = Padding { top: theme.px(12.0), right: theme.px(16.0), bottom: theme.px(10.0), left: theme.px(16.0) };
    let body = column![container(top).padding(pad), widgets::hairline(tk::LINE), look::scroll(theme, groups)].height(Length::Fill);
    let total = slot.wants.len();
    let saved = if slot.full() {
        dict.tp("pob.want.saved.max", &[("n", &MAX_WANTED.to_string()), ("slot", &name)])
    } else {
        dict.tp(if total == 1 { "pob.want.saved.1" } else { "pob.want.saved.n" }, &[("n", &total.to_string()), ("slot", &name)])
    };
    let mut foot = Row::new()
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center)
        .push(look::say(theme, saved, Fs::Sm, tk::MUTED).width(Length::Fill));
    if total > 0 {
        foot = foot.push(widgets::link(theme, dict.t("pob.want.clear"), Message::WantNone));
    }
    look::lit_frame(theme, head, body, Some(foot.into()))
}

/// Se o modificador tem todas as palavras procuradas, em qualquer um dos dois idiomas do jogo.
fn matches(spec: &SlotMod, words: &[String]) -> bool {
    if words.is_empty() {
        return true;
    }
    let text = fold(&format!("{} {} {}", spec.name(GameNames::Pt), spec.name(GameNames::En), spec.key));
    words.iter().all(|word| text.contains(word.as_str()))
}

/// O número de modificadores exigidos, na linha do slot.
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

/// O que o anúncio tem do que foi exigido, embaixo dos selos da lista: "✓ Velocidade de movimento 30%". No "pelo menos", o
/// que falta nele fica apagado, sem valor.
pub(super) fn has_line<'a>(theme: Theme, dict: Dictionary, game: GameNames, asked: &Asked, item_text: &str) -> Option<Element<'a, Message>> {
    if asked.mods.is_empty() {
        return None;
    }
    let each = asked.mods.iter().map(|want| {
        let value = value_in(&want.spec.key, item_text);
        let there = value.is_some() || asked.at_least.is_none();
        let color = if there { tk::OK } else { tk::MUTED };
        let label = match value {
            Some(value) => format!("{} {}", want.spec.name(game), amount(want.spec, value, dict.lang())),
            None => want.spec.name(game).to_owned(),
        };
        let icon = if there { Icon::Check } else { Icon::Hide };
        row![
            widgets::glyph(theme, icon, theme.px(12.0), color),
            look::say(theme, label, Fs::Sm, if there { tk::TEXT_2 } else { tk::MUTED }),
        ]
        .spacing(theme.px(4.0))
        .align_y(Alignment::Center)
        .into()
    });
    Some(Row::with_children(each).spacing(theme.px(14.0)).wrap().vertical_spacing(theme.px(2.0)).into())
}

/// No anúncio escolhido, o que foi exigido ao lado do que o item de hoje tem: "25% → 30%".
pub(super) fn before_after<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    asked: &Asked,
    item_text: &str,
    worn: Option<&Equipped>,
) -> Option<Element<'a, Message>> {
    if asked.mods.is_empty() {
        return None;
    }
    let lang = dict.lang();
    let head = row![
        look::caption(theme, &dict.t("pob.want.asked"), tk::COPPER),
        Space::new().width(Length::Fill),
        look::say(theme, dict.t("pob.want.beforeAfter"), Fs::Xs, tk::MUTED),
    ]
    .align_y(Alignment::Center);
    let mut body = Column::new().spacing(theme.px(6.0)).push(head);
    for want in &asked.mods {
        let spec = want.spec;
        let shown = |value: Option<f64>| value.map_or_else(|| dict.t("pob.want.lacks"), |value| amount(spec, value, lang));
        let today = worn.and_then(|worn| value_worn(&spec.key, worn));
        let there = value_in(&spec.key, item_text);
        let color = match (there.unwrap_or_default()).total_cmp(&today.unwrap_or_default()) {
            std::cmp::Ordering::Greater => tk::OK,
            std::cmp::Ordering::Less => tk::DANGER,
            std::cmp::Ordering::Equal => tk::TEXT,
        };
        body = body.push(
            row![
                look::say(theme, spec.name(game), Fs::Sm, tk::TEXT_2).width(Length::Fill),
                look::say(theme, shown(today), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
                widgets::glyph(theme, Icon::ArrowRight, theme.px(12.0), tk::MUTED),
                look::say(theme, shown(there), Fs::Sm, color).wrapping(text::Wrapping::None),
            ]
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center),
        );
    }
    Some(look::inset(theme, body).into())
}

/// Se a busca não achou nada e o motivo pode ser o que o jogador exigiu.
pub(super) fn nobody_sells(found: &Found) -> bool {
    found.total == 0 && found.candidates.is_empty() && !found.asked.mods.is_empty() && !found.stopped && found.net_error.is_none()
}

/// Ninguém vende um item com tudo o que foi exigido: o que foi pedido e as saídas. O Guia não afrouxa sozinho o que o
/// jogador exigiu.
pub(super) fn nobody<'a>(theme: Theme, dict: Dictionary, game: GameNames, found: &Found, busy: bool) -> Element<'a, Message> {
    let asked = &found.asked;
    let total = asked.mods.len();
    let slot = slot_name(gde_core::pob::upgrade::menu_slot(&found.weights.slot), game);
    let title = match asked.at_least {
        Some(n) => dict.tp("pob.want.nobody.some", &[("slot", &slot), ("n", &n.to_string()), ("total", &total.to_string())]),
        None if total == 1 => dict.tp("pob.want.nobody.1", &[("slot", &slot)]),
        None => dict.tp("pob.want.nobody.n", &[("slot", &slot), ("n", &total.to_string())]),
    };
    let mut ways = Column::new().spacing(theme.px(8.0));
    for (index, way) in ways_out(&asked.mods, asked.at_least).into_iter().enumerate() {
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
        };
        ways = ways.push(widgets::wide_btn(theme, icon, label, (!busy).then_some(Message::Relax(way)), index == 0));
    }
    ways = ways.push(widgets::wide_btn(theme, Icon::Sliders, dict.t("pob.want.relax.edit"), Some(Message::Edit), false));
    column![
        look::heading(theme, title, Fs::Lg),
        look::say(theme, dict.tp("pob.want.nobody.d", &[("mods", &named(dict, game, &asked.mods))]), Fs::Md, tk::TEXT_2),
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
        let mut asked = Asked { mods: vec![ms, quer("#% increased rarity of items found", 11.0)], at_least: None, left_out: Vec::new() };
        assert_eq!(
            summary(pt, GameNames::Pt, &asked).as_deref(),
            Some("Exige: Velocidade de movimento (mín. 30%), Raridade de itens encontrados (mín. 11%)")
        );
        assert_eq!(left_out(pt, GameNames::Pt, &asked), None);
        asked.at_least = Some(1);
        assert_eq!(
            summary(en, GameNames::En, &asked).as_deref(),
            Some("Requires at least 1 of: Movement Speed (min. 30%), Rarity of Items found (min. 11%)")
        );
        assert!(tally(pt, &asked).is_some_and(|line| line.contains("1 dos 2")));
        asked.mods.push(quer("#% to chaos resistance", 4.0));
        assert_eq!(summary(pt, GameNames::Pt, &asked).as_deref(), Some("Exige pelo menos 1 de 3 modificadores"), "muitos: só quantos");
        asked.at_least = None;
        assert_eq!(summary(en, GameNames::En, &asked).as_deref(), Some("Requires 3 modifiers"));
        assert_eq!((tally(pt, &Asked::default()), summary(pt, GameNames::Pt, &Asked::default())), (None, None));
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
