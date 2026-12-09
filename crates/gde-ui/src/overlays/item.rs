//! O popup de item e de waystone — porte de `item-info.component.html`.
//!
//! Aparece ao lado do mouse quando o jogador copia um item. Waystone mostra a análise; qualquer outro item,
//! quatro botões grandes (Wiki, PoE2DB, modificadores e Craft of Exile). Como o HUD, não tem regra nenhuma:
//! recebe a [`ItemCard`] pronta e devolve o que o jogador pediu.
//!
//! **O clique é do jogo**, menos em cima dos botões: quem está lutando com o popup na tela não pode perder
//! um ataque por causa dele.

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::item::card::{ItemCard, ItemCommand, ItemLink, Risk, Unread, Waystone, WaystoneMod};
use gde_core::Dictionary;

use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::measure;
use crate::overlays::ItemFrame;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// O que o jogador clica aqui já é o pedido pronto.
pub type Message = ItemCommand;

/// O popup. A altura é a do conteúdo.
///
/// Desenho do canvas "Overlays — redesenho" (03/12/2026): em tela cheia o aviso vem no topo; a pedra-guia
/// abre com o risco, numa faixa da cor dele, antes de qualquer outra coisa.
pub fn view<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a ItemFrame) -> Element<'a, Message> {
    let blocked = frame.clicks_blocked;
    let (body, edge) = match &frame.card {
        ItemCard::Links(links) => {
            let body = match &frame.build {
                Some(build) => column![tiles(theme, dict, links, blocked), build_tiles(theme, dict, build, blocked)].into(),
                None => tiles(theme, dict, links, blocked),
            };
            (body, tk::LINE_2)
        }
        ItemCard::Waystone(card) => (waystone(theme, dict, card), tint(&card.risk)),
    };
    let mut card = column![ornaments::sweep(pace, motion::key(frame.serial), 2.0)];
    if blocked {
        card = card.push(no_clicks(theme, dict));
    }
    container(card.push(body))
        .clip(true)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(tk::ramp(
                180.0,
                &[
                    (0.0, tk::with_alpha(motion::mix(tk::PANEL, edge, 0.14), 0.97)),
                    (0.55, tk::with_alpha(tk::BG_2, 0.98)),
                    (1.0, tk::with_alpha(tk::BG_2, 0.98)),
                ],
            )),
            border: Border { color: edge, width: 1.5, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// Um texto do popup.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// O jogo prende o mouse: os botões não recebem clique. O aviso vem antes de tudo, numa faixa própria.
fn no_clicks<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let line = row![
        widgets::glyph(theme, Icon::Info, 18.0, tk::TEXT_2),
        say(theme, dict.t("item.noClicks"), Fs::Md, tk::TEXT_2).width(Length::Fill),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    column![
        container(line).width(Length::Fill).padding(Padding::from([9, 16])).style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            ..Default::default()
        }),
        widgets::hairline(tk::LINE),
    ]
    .into()
}

// ───────────────────────── os quatro botões ─────────────────────────

const fn link_icon(link: ItemLink) -> Icon {
    match link {
        ItemLink::Wiki => Icon::Book,
        ItemLink::Db => Icon::Database,
        ItemLink::Mods => Icon::Scroll,
        ItemLink::Craft => Icon::Hammer,
    }
}

/// O nome do botão. Os dois sites têm nome próprio, igual nos dois idiomas.
fn link_label(dict: Dictionary, link: ItemLink) -> String {
    match link {
        ItemLink::Wiki => dict.t("item.tile.wiki"),
        ItemLink::Db => "PoE2DB".to_owned(),
        ItemLink::Mods => dict.t("item.tile.mods"),
        ItemLink::Craft => "Craft of Exile".to_owned(),
    }
}

/// Para onde o botão leva, em letra menor embaixo do nome: quem clica sabe que vai sair do jogo e para onde.
/// São os endereços do `gde_core::item::card`, sem o `www.`.
const fn link_site(link: ItemLink) -> &'static str {
    match link {
        ItemLink::Wiki => "poe2wiki.net",
        ItemLink::Db | ItemLink::Mods => "poe2db.tw",
        ItemLink::Craft => "craftofexile.com",
    }
}

/// Os quatro, sempre no mesmo lugar: o que este item não tem fica apagado. Em tela cheia, todos apagam.
fn tiles<'a>(theme: Theme, dict: Dictionary, links: &[ItemLink], blocked: bool) -> Element<'a, Message> {
    let items = ItemLink::ALL.into_iter().fold(Row::new().spacing(8), |items, link| {
        items.push(tile(theme, dict, link, links.contains(&link).then_some(link), blocked))
    });
    container(measure::hit(items.width(Length::Fill))).padding(10).into()
}

fn tile<'a>(
    theme: Theme,
    dict: Dictionary,
    link: ItemLink,
    target: Option<ItemLink>,
    blocked: bool,
) -> Element<'a, Message> {
    let lit = target.is_some() && !blocked;
    let faded = move |color: Color| if lit { color } else { tk::faded(color) };
    let face = column![
        widgets::glyph(theme, link_icon(link), 32.0, faded(tk::COPPER_2)),
        say(theme, link_label(dict, link), Fs::Lg, faded(tk::TEXT))
            .line_height(1.15)
            .align_x(iced::alignment::Horizontal::Center),
        say(theme, link_site(link), Fs::Sm, faded(tk::MUTED))
            .line_height(1.1)
            .align_x(iced::alignment::Horizontal::Center)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(6)
    .width(Length::Fill)
    .align_x(iced::Alignment::Center);
    button(face)
        .width(Length::FillPortion(1))
        .padding(Padding { top: 14.0, right: 6.0, bottom: 12.0, left: 6.0 })
        .on_press_maybe(target.map(ItemCommand::Open))
        .style(move |_, status| {
            let touch = widgets::Touch::of(status);
            let heat = match touch {
                widgets::Touch::Hover => tk::with_alpha(tk::COPPER, 0.16),
                widgets::Touch::Down => tk::with_alpha(tk::COPPER, 0.28),
                widgets::Touch::Rest | widgets::Touch::Off => tk::with_alpha(Color::WHITE, 0.02),
            };
            button::Style {
                background: Some(Background::Color(heat)),
                border: Border {
                    color: if touch.lit() {
                        tk::COPPER_DIM
                    } else if lit {
                        tk::LINE_2
                    } else {
                        tk::LINE
                    },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        })
        .into()
}

// ───────────────────────── na sua build (o comparador com o PoB2) ─────────────────────────

/// "Na sua build": comparar no PoB2 (o card por cima do jogo) e buscar upgrade (na janela do Guia). Desenho A da C3.
/// Em tela cheia os dois apagam, e o aviso diz a tecla que compara mesmo assim.
fn build_tiles<'a>(theme: Theme, dict: Dictionary, build: &crate::overlays::BuildTiles, blocked: bool) -> Element<'a, Message> {
    let label = text(tk::spaced(&dict.t("item.tiles.build").to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Xs))
        .color(tk::COPPER);
    let key = (!build.key.is_empty()).then(|| build.key.clone());
    let buttons = row![
        build_tile(theme, Icon::Layers, dict.t("item.tile.compare"), dict.t("item.tile.compare.d"), key, ItemCommand::Compare, blocked),
        build_tile(theme, Icon::Search, dict.t("item.tile.upgrade"), dict.t("item.tile.upgrade.d"), None, ItemCommand::Upgrade, blocked),
    ]
    .spacing(8)
    .width(Length::Fill);
    let mut body = Column::new().spacing(8).push(label).push(measure::hit(buttons));
    if blocked {
        let note = match &build.key {
            key if key.is_empty() => dict.t("item.fullscreen.nokey"),
            key => dict.tp("item.fullscreen", &[("key", key)]),
        };
        body = body.push(say(theme, note, Fs::Sm, tk::TEXT_2));
    }
    container(body).padding(Padding { top: 0.0, right: 10.0, bottom: 10.0, left: 10.0 }).into()
}

fn build_tile<'a>(
    theme: Theme,
    icon: Icon,
    title: String,
    detail: String,
    key: Option<String>,
    command: ItemCommand,
    blocked: bool,
) -> Element<'a, Message> {
    let lit = !blocked;
    let faded = move |color: Color| if lit { color } else { tk::faded(color) };
    let mut head = Row::new()
        .spacing(8)
        .align_y(iced::Alignment::Center)
        .push(widgets::glyph(theme, icon, 18.0, faded(tk::COPPER_2)))
        .push(say(theme, title, Fs::Md, faded(tk::TEXT)).width(Length::Fill));
    if let Some(key) = key {
        head = head.push(widgets::keycap(theme, key, Fs::Xs, false));
    }
    let face = column![head, say(theme, detail, Fs::Sm, faded(tk::MUTED))].spacing(3).width(Length::Fill);
    button(face)
        .width(Length::FillPortion(1))
        .padding(Padding::from([10, 12]))
        .on_press_maybe(lit.then_some(command))
        .style(move |_, status| {
            let touch = widgets::Touch::of(status);
            let heat = match touch {
                widgets::Touch::Hover => tk::with_alpha(tk::COPPER, 0.16),
                widgets::Touch::Down => tk::with_alpha(tk::COPPER, 0.28),
                widgets::Touch::Rest | widgets::Touch::Off => tk::with_alpha(Color::WHITE, 0.02),
            };
            button::Style {
                background: Some(Background::Color(heat)),
                border: Border {
                    color: if touch.lit() { tk::COPPER_DIM } else if lit { tk::LINE_2 } else { tk::LINE },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        })
        .into()
}

// ───────────────────────── a análise do waystone ─────────────────────────

/// A cor da categoria.
const fn tint(risk: &Risk) -> Color {
    match risk {
        Risk::Good => tk::OK,
        Risk::Low => tk::EDGE,
        Risk::Mid => tk::WARN,
        Risk::High => tk::DANGER,
        Risk::Unread(_) => tk::MUTED,
    }
}

/// A cor da nota que o jogador deu ao modificador: a mesma escala da categoria.
const fn rank_tint(rank: i64) -> Color {
    match rank {
        4.. => tk::DANGER,
        3 => tk::WARN,
        2 => tk::EDGE,
        1 => tk::OK,
        _ => tk::TEXT_2,
    }
}

/// Uma frase com número, no singular ou no plural (`chave.1` e `chave.n`): sai o "modificador(es)".
fn counted(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.1"))
    } else {
        dict.tp(&format!("{key}.n"), &[("n", &n.to_string())])
    }
}

/// Quantos modificadores o "ver todos" mostra.
fn listed(card: &Waystone) -> usize {
    card.wanted.len() + card.alerts.len() + card.rest.len() + card.unknown.len()
}

fn waystone<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Element<'a, Message> {
    let mut body = Column::new().spacing(12).push(title(theme, card));

    if !card.stats.is_empty() {
        body = body.push(stats(theme, card));
    }
    // Fechada, os de atenção aparecem um por linha; aberta, eles estão na lista inteira, com os outros.
    if let Risk::Unread(why) = &card.risk {
        let text = match why {
            Unread::Unidentified(term) => term.clone(),
            Unread::Basic => dict.t("item.basicHint"),
            Unread::Portuguese => dict.t("map.st.unreadPt"),
        };
        body = body.push(remark(theme, Icon::Info, tk::MUTED, tk::TEXT_2, text, ""));
    } else if !card.expanded && !card.alerts.is_empty() {
        body = body.push(card.alerts.iter().fold(Column::new().spacing(4), |list, hit| list.push(alert(theme, hit))));
    }
    if card.farm > 0 {
        body = body.push(remark(theme, Icon::Star, tk::EDGE, tk::TITLE, counted(dict, "map.st.farmCount", card.farm), ""));
    }
    let mut page = column![band(theme, dict, card), container(body).padding(Padding { top: 12.0, right: 18.0, bottom: 6.0, left: 18.0 })];
    if card.foldable {
        page = page
            .push(container(widgets::hairline(tk::LINE_2)).padding(Padding { top: 4.0, left: 18.0, right: 18.0, ..Padding::ZERO }))
            .push(fold(theme, dict, card));
    }
    if card.expanded && card.foldable {
        page = page.push(everything(theme, dict, card));
    }
    page.into()
}

/// A resposta primeiro: o risco numa faixa da cor dele, com quantos modificadores pedem atenção.
fn band<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Element<'a, Message> {
    let (icon, label) = match &card.risk {
        Risk::Good => (Icon::Check, "map.st.goodt"),
        Risk::Low => (Icon::Danger, "map.st.lowt"),
        Risk::Mid => (Icon::Danger, "map.st.midt"),
        Risk::High => (Icon::Skull, "map.st.hight"),
        Risk::Unread(_) => (Icon::Info, "map.st.unread"),
    };
    let color = tint(&card.risk);
    let mut line = row![
        widgets::glyph(theme, icon, 26.0, color),
        container(say(theme, dict.t(label), Fs::Xl, color).line_height(1.1)).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    let count = match &card.risk {
        Risk::High => Some("map.st.highCount"),
        Risk::Mid => Some("map.st.midCount"),
        Risk::Low => Some("map.st.lowCount"),
        Risk::Good | Risk::Unread(_) => None,
    };
    if let Some(key) = count.filter(|_| !card.alerts.is_empty()) {
        line = line.push(say(theme, counted(dict, key, card.alerts.len()), Fs::Md, tk::TEXT_2).wrapping(text::Wrapping::None));
    }
    column![
        container(line).width(Length::Fill).padding(Padding::from([12, 18])).style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(color, 0.12))),
            ..Default::default()
        }),
        widgets::hairline(tk::with_alpha(color, 0.35)),
    ]
    .into()
}

/// `Pedra-guia Tier 15` e, se for o caso, a pílula do corrompido, como na janela de preço.
fn title<'a>(theme: Theme, card: &'a Waystone) -> Element<'a, Message> {
    let mut line = Row::new()
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .push(container(say(theme, card.title.as_str(), Fs::X2l, tk::TITLE).line_height(1.1)).width(Length::Fill));
    if let Some(corrupted) = &card.corrupted {
        line = line.push(widgets::state_pill(theme, corrupted.clone(), Fs::Md, tk::DANGER));
    }
    line.into()
}

/// Os três números que mais importam, lado a lado.
fn stats<'a>(theme: Theme, card: &'a Waystone) -> Element<'a, Message> {
    let mut line = Row::new().height(Length::Shrink).align_y(iced::Alignment::Center);
    for (i, stat) in card.stats.iter().enumerate() {
        if i > 0 {
            line = line.push(
                container(Space::new().width(1).height(44)).style(|_| container::Style {
                    background: Some(Background::Color(tk::LINE_2)),
                    ..Default::default()
                }),
            );
        }
        // O que não chega ao mínimo pedido fica apagado.
        let (value, label) = if stat.short { (tk::MUTED, tk::MUTED) } else { (tk::TITLE, tk::TEXT_2) };
        line = line.push(
            column![
                say(theme, stat.value.as_str(), Fs::X2l, value).line_height(1.1),
                say(theme, stat.label.as_str(), Fs::Lg, label).line_height(1.1),
            ]
            .width(Length::FillPortion(1))
            .align_x(iced::Alignment::Center),
        );
    }
    let framed = column![
        widgets::hairline(tk::LINE_2),
        container(line).padding(Padding::from([10, 0])),
        widgets::hairline(tk::LINE_2),
    ];
    framed.into()
}

/// Uma linha com o ícone na frente e, se houver, o número no fim.
fn remark<'a>(
    theme: Theme,
    icon: Icon,
    color: Color,
    ink: Color,
    label: impl text::IntoFragment<'a>,
    value: &'a str,
) -> Element<'a, Message> {
    let mark = container(widgets::glyph(theme, icon, 22.0, color))
        .width(Length::Fixed(RANK_SIDE))
        .align_x(iced::alignment::Horizontal::Center);
    let mut line = row![mark, say(theme, label, Fs::Xl, ink).line_height(1.15).width(Length::Fill)]
        .spacing(12)
        .align_y(iced::Alignment::Center);
    if !value.is_empty() {
        line = line.push(say(theme, value, Fs::Xl, color));
    }
    line.into()
}

/// O lado do selo da nota.
const RANK_SIDE: f32 = 26.0;

/// A nota do modificador num selo da cor dela, com o número: a cor sozinha não basta para quem não a
/// distingue. A nota 0 (neutro) fica só com a borda.
fn rank_chip<'a>(theme: Theme, rank: i64) -> Element<'a, Message> {
    let color = rank_tint(rank);
    let (edge, ink) = if rank > 0 { (color, color) } else { (tk::LINE_2, tk::MUTED) };
    container(say(theme, rank.clamp(0, 4).to_string(), Fs::Md, ink))
        .width(Length::Fixed(RANK_SIDE))
        .height(Length::Fixed(RANK_SIDE))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            border: Border { color: edge, width: 1.5, radius: Radius::new(6.0) },
            ..Default::default()
        })
        .into()
}

/// Um modificador de atenção, com a nota e o valor. Fechada a lista, não recebe clique: o clique é do jogo.
fn alert<'a>(theme: Theme, hit: &'a WaystoneMod) -> Element<'a, Message> {
    let color = rank_tint(hit.rank);
    let mut line = row![
        rank_chip(theme, hit.rank),
        say(theme, hit.label.as_str(), Fs::Lg, tk::TEXT).line_height(1.15).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    if !hit.value.is_empty() {
        line = line.push(say(theme, hit.value.as_str(), Fs::Lg, color));
    }
    container(line).padding(Padding::from([3, 0])).into()
}

/// "Ver todos os modificadores (10)", e o caminho de volta.
fn fold<'a>(theme: Theme, dict: Dictionary, card: &Waystone) -> Element<'a, Message> {
    let (label, icon) = if card.expanded {
        (dict.t("map.hideAll"), Icon::ChevronUp)
    } else {
        (dict.tp("map.showAllCount", &[("n", &listed(card).to_string())]), Icon::ChevronDown)
    };
    let face = row![
        Space::new().width(Length::Fill),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Lg)),
        widgets::glyph(theme, icon, 16.0, tk::COPPER),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    measure::hit(
        button(face)
            .width(Length::Fill)
            .padding(Padding::from([10, 0]))
            .on_press(ItemCommand::Fold)
            .style(|_, status| {
                let touch = widgets::Touch::of(status);
                button::Style {
                    background: Some(Background::Color(widgets::veil(touch, 0.04))),
                    text_color: if touch.lit() { tk::EMBER } else { tk::TEXT_2 },
                    ..Default::default()
                }
            }),
    )
}

/// Um rótulo de grupo da lista, em versal.
fn group<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    container(widgets::eyebrow(theme, &label)).padding(Padding { top: 8.0, bottom: 2.0, left: 8.0, right: 8.0 }).into()
}

/// A lista inteira: os que interessam ao farm; depois todos os outros, os de atenção primeiro (a lista já vem
/// da nota mais alta para a mais baixa); o que o app não reconheceu; e a legenda das notas.
fn everything<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Element<'a, Message> {
    let mut list = Column::new().spacing(2);
    if !card.wanted.is_empty() {
        list = list.push(group(theme, dict.t("map.groupFarm")));
        for hit in &card.wanted {
            list = list.push(modifier(theme, hit));
        }
    }
    if !(card.alerts.is_empty() && card.rest.is_empty() && card.unknown.is_empty()) {
        list = list.push(group(theme, dict.t("map.groupMods")));
    }
    for hit in card.alerts.iter().chain(&card.rest) {
        list = list.push(modifier(theme, hit));
    }
    for unknown in &card.unknown {
        list = list.push(
            container(say(theme, unknown.as_str(), Fs::Md, tk::MUTED)).padding(Padding::from([4, 8])),
        );
    }
    let mut legend = Row::new()
        .spacing(12)
        .align_y(iced::Alignment::Center)
        .push(say(theme, dict.t("map.rankLegend"), Fs::Md, tk::MUTED));
    for rank in 0..=4_i64 {
        legend = legend.push(
            row![
                say(theme, rank.to_string(), Fs::Md, if rank == 0 { tk::TEXT_2 } else { rank_tint(rank) }),
                say(theme, dict.t(&format!("map.rank.{rank}")), Fs::Md, tk::MUTED),
            ]
            .spacing(4),
        );
    }
    column![
        list,
        container(widgets::hairline(tk::LINE)).padding(Padding { top: 8.0, left: 8.0, right: 8.0, ..Padding::ZERO }),
        container(legend.wrap().vertical_spacing(2)).padding(Padding::from([4, 8])),
        container(say(theme, dict.t("map.clickHint"), Fs::Md, tk::MUTED)).padding(Padding { bottom: 6.0, ..Padding::from([0, 8]) }),
    ]
    .padding(Padding { top: 0.0, right: 10.0, bottom: 10.0, left: 10.0 })
    .into()
}

/// Um modificador da lista aberta: a nota (ou as estrelas, se é do farm), o nome e o valor. Clicar passa a
/// nota adiante.
fn modifier<'a>(theme: Theme, hit: &'a WaystoneMod) -> Element<'a, Message> {
    let color = rank_tint(hit.rank);
    let lead: Element<'a, Message> = if hit.stars > 0 {
        (0..hit.stars)
            .fold(Row::new().spacing(2), |stars, _| stars.push(widgets::glyph(theme, Icon::StarFull, 15.0, tk::EDGE)))
            .into()
    } else {
        rank_chip(theme, hit.rank)
    };
    let ink = if hit.rank > 0 || hit.stars > 0 { tk::TEXT } else { tk::TEXT_2 };
    let value = if hit.rank > 0 { color } else { ink };
    let mut line = row![
        container(lead).width(Length::Fixed(44.0)),
        say(theme, hit.label.as_str(), Fs::Lg, ink).line_height(1.15).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    if !hit.value.is_empty() {
        line = line.push(say(theme, hit.value.as_str(), Fs::Lg, value));
    }
    measure::hit(
        button(line)
            .width(Length::Fill)
            .padding(Padding::from([4, 8]))
            .on_press(ItemCommand::Rank(hit.id.clone()))
            .style(|_, status| button::Style {
                background: Some(Background::Color(widgets::veil(widgets::Touch::of(status), 0.04))),
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            }),
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::data::GameNames;
    use gde_core::item::card::CopiedItem;
    use gde_core::overlay::{Point, Screen};
    use gde_core::{GameData, UiLang};

    use crate::overlays::headless;
    use crate::overlays::Spot;

    const T15: &str = include_str!("../../../gde-core/tests/itens/waystone-t15-barren-frontier.txt");
    const T13: &str = include_str!("../../../gde-core/tests/itens/waystone-t13-putrid-navigation.txt");
    const ARMADURA: &str = include_str!("../../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");

    const WIDTH: f32 = 600.0;

    fn popup(raw: &str, lang: UiLang, expanded: bool) -> ItemFrame {
        let data = GameData::load().unwrap();
        let cfg = gde_core::config::prepare(None, lang).config;
        let names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
        let card = CopiedItem::read(raw, &data).unwrap().card(&cfg, data.view(lang, names), expanded);
        ItemFrame {
            serial: 1,
            card,
            lang,
            names,
            motion: Default::default(),
            spot: Spot {
                monitor: String::new(),
                screen: Screen::new(1920, 1080),
                scale: 1.0,
                cursor: Point::default(),
            },
            clicks_blocked: false,
            build: None,
        }
    }

    fn draw(frame: &ItemFrame) -> Element<'_, Message> {
        view(Theme::for_width(WIDTH), Dictionary::new(frame.lang), Pace::STILL, frame)
    }

    /// Clica no meio de cada parte clicável e devolve o que cada clique pediu.
    fn clica_em_tudo(frame: &ItemFrame) -> Vec<Message> {
        let report = headless::measured(draw(frame), WIDTH);
        let top = report.window - report.height;
        report
            .hits
            .iter()
            .flat_map(|hit| {
                let at = iced::Point::new(hit.x + hit.width / 2.0, hit.y - top + hit.height / 2.0);
                headless::click(draw(frame), WIDTH, report.height, at)
            })
            .collect()
    }

    #[test]
    fn o_popup_tem_todo_o_texto_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in [
                "item.tile.wiki", "item.tile.mods", "item.basicHint", "item.noClicks", "map.st.goodt",
                "map.st.lowt", "map.st.midt", "map.st.hight", "map.st.low", "map.st.high", "map.st.farm",
                "map.st.unread", "map.st.unreadPt", "map.showAll", "map.hideAll", "map.clickHint",
            ] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// Os quatro botões, cada um no seu lugar e pedindo a sua página.
    #[test]
    fn cada_botao_abre_a_sua_pagina() {
        for lang in UiLang::ALL {
            let frame = popup(ARMADURA, lang, false);
            let report = headless::measured(draw(&frame), WIDTH);
            assert_eq!(report.hits.len(), 1, "a faixa dos botões é uma parte só");
            let hit = report.hits[0];
            let top = report.window - report.height;
            let pedidos: Vec<_> = (0..4)
                .flat_map(|i| {
                    let x = hit.x + hit.width * (f32::from(i as u8) + 0.5) / 4.0;
                    let at = iced::Point::new(x, hit.y - top + hit.height / 2.0);
                    headless::click(draw(&frame), WIDTH, report.height, at)
                })
                .collect();
            assert_eq!(pedidos, ItemLink::ALL.map(ItemCommand::Open));
        }
    }

    /// As frases com número saem no singular e no plural de verdade, nos dois idiomas: sem "modificador(es)".
    #[test]
    fn as_contagens_tem_singular_e_plural() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for key in ["map.st.highCount", "map.st.midCount", "map.st.lowCount", "map.st.farmCount"] {
                let um = counted(dict, key, 1);
                let tres = counted(dict, key, 3);
                assert!(um.starts_with('1') && tres.starts_with('3'), "{key}: {um} / {tres}");
                assert!(!um.contains('(') && !tres.contains('('), "{key}: {um} / {tres}");
                assert_ne!(um[1..], tres[1..], "{key}: o plural muda a frase");
            }
            for key in ["map.showAllCount", "map.groupFarm", "map.groupMods", "map.rankLegend", "item.noClicks"] {
                assert!(dict.has(key), "falta {key} em {}", lang.tag());
            }
            for rank in 0..=4 {
                assert!(dict.has(&format!("map.rank.{rank}")), "falta a nota {rank} em {}", lang.tag());
            }
        }
    }

    /// O botão que este item não tem fica no lugar, apagado, e não pede nada.
    #[test]
    fn botao_apagado_nao_pede_nada() {
        let mut frame = popup(ARMADURA, UiLang::PtBr, false);
        frame.card = ItemCard::Links(vec![ItemLink::Craft]);
        let inteiro = headless::measured(draw(&popup(ARMADURA, UiLang::PtBr, false)), WIDTH);
        let report = headless::measured(draw(&frame), WIDTH);
        assert_eq!(report.height, inteiro.height, "os botões não mudam de lugar");
        let top = report.window - report.height;
        let at = iced::Point::new(60.0, report.hits[0].y - top + 30.0);
        assert!(headless::click(draw(&frame), WIDTH, report.height, at).is_empty());
    }

    /// O clique é do jogo, menos no "ver todos" e, aberta a lista, nos modificadores.
    #[test]
    fn no_waystone_so_o_ver_todos_e_os_modificadores_recebem_clique() {
        let fechado = popup(T15, UiLang::PtBr, false);
        assert_eq!(clica_em_tudo(&fechado), [ItemCommand::Fold]);

        let aberto = popup(T15, UiLang::PtBr, true);
        let ItemCard::Waystone(card) = &aberto.card else { panic!("waystone") };
        let mut esperado = vec![ItemCommand::Fold];
        // Aberta, a lista tem todos: os do farm, os de atenção (que fechada só se leem) e os outros.
        esperado.extend(
            card.wanted.iter().chain(&card.alerts).chain(&card.rest).map(|hit| ItemCommand::Rank(hit.id.clone())),
        );
        assert!(esperado.len() > 5, "{esperado:?}");
        assert_eq!(clica_em_tudo(&aberto), esperado);
        let altura = |frame: &ItemFrame| headless::measured(draw(frame), WIDTH).height;
        assert!(altura(&aberto) > altura(&fechado));
    }

    /// Toda categoria desenha, nos dois idiomas, com e sem o aviso de tela cheia, e cabe na tela.
    #[test]
    fn toda_categoria_desenha_e_cabe_na_tela() {
        for lang in UiLang::ALL {
            for raw in [T15, T13, ARMADURA] {
                for expanded in [false, true] {
                    let mut frame = popup(raw, lang, expanded);
                    let altura = headless::measured(draw(&frame), WIDTH).height;
                    frame.clicks_blocked = true;
                    let report = headless::measured(draw(&frame), WIDTH);
                    assert!(report.height > altura, "o aviso aparece");
                    use crate::overlays::PopupFrame;
                    let pixels = report.pixels(frame.zoom());
                    assert!(pixels < 1080 - 20, "{pixels} px num 1080p ({expanded})");
                    assert!(report.hits.iter().all(|hit| hit.x >= 0.0 && hit.x + hit.width <= WIDTH + 0.01));
                }
            }
            let mut frame = popup(T15, lang, false);
            for risk in [
                Risk::Good,
                Risk::Low,
                Risk::Mid,
                Risk::High,
                Risk::Unread(Unread::Basic),
                Risk::Unread(Unread::Portuguese),
                Risk::Unread(Unread::Unidentified("Não identificado".into())),
            ] {
                let ItemCard::Waystone(card) = &mut frame.card else { panic!("waystone") };
                card.alerts = card.rest.clone();
                card.risk = risk;
                assert!(headless::measured(draw(&frame), WIDTH).height > 100.0);
            }
        }
    }
}
