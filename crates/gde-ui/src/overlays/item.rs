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

use gde_core::item_card::{ItemCard, ItemCommand, ItemLink, Risk, Unread, Waystone, WaystoneMod};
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
pub fn view<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a ItemFrame) -> Element<'a, Message> {
    let (body, edge) = match &frame.card {
        ItemCard::Links(links) => (tiles(theme, dict, links), tk::LINE_2),
        ItemCard::Waystone(card) => (waystone(theme, dict, card), tint(&card.risk)),
    };
    let mut card = column![ornaments::sweep(pace, motion::key(frame.serial), 2.0), body];
    if frame.clicks_blocked {
        card = card.push(no_clicks(theme, dict));
    }
    container(card)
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

/// O jogo prende o mouse: os botões não recebem clique.
fn no_clicks<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let line = row![
        widgets::glyph(theme, Icon::Info, 18.0, tk::MUTED),
        say(theme, dict.t("item.noClicks"), Fs::Sm, tk::TEXT_2).width(Length::Fill),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    container(line).padding(Padding { top: 2.0, right: 16.0, bottom: 10.0, left: 16.0 }).into()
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

/// Os quatro, sempre no mesmo lugar: o que este item não tem fica apagado.
fn tiles<'a>(theme: Theme, dict: Dictionary, links: &[ItemLink]) -> Element<'a, Message> {
    let items = ItemLink::ALL.into_iter().fold(Row::new().spacing(6), |items, link| {
        items.push(tile(theme, link_icon(link), link_label(dict, link), links.contains(&link).then_some(link)))
    });
    container(measure::hit(items.width(Length::Fill))).padding(8).into()
}

fn tile<'a>(theme: Theme, icon: Icon, label: String, link: Option<ItemLink>) -> Element<'a, Message> {
    let faded = |color: Color| if link.is_some() { color } else { tk::faded(color) };
    let face = column![
        widgets::glyph(theme, icon, 34.0, faded(tk::COPPER_2)),
        say(theme, label, Fs::Lg, faded(tk::TEXT_2))
            .line_height(1.15)
            .align_x(iced::alignment::Horizontal::Center),
    ]
    .spacing(10)
    .width(Length::Fill)
    .align_x(iced::Alignment::Center);
    button(face)
        .width(Length::FillPortion(1))
        .padding(Padding { top: 16.0, right: 6.0, bottom: 14.0, left: 6.0 })
        .on_press_maybe(link.map(ItemCommand::Open))
        .style(|_, status| {
            let heat = match widgets::Touch::of(status) {
                widgets::Touch::Hover => tk::with_alpha(tk::COPPER, 0.20),
                widgets::Touch::Down => tk::with_alpha(tk::COPPER, 0.32),
                widgets::Touch::Rest | widgets::Touch::Off => Color::TRANSPARENT,
            };
            button::Style {
                background: Some(Background::Color(heat)),
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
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

fn waystone<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Element<'a, Message> {
    let mut body = Column::new().spacing(10).push(badge(theme, dict, &card.risk)).push(title(theme, card));

    if !card.stats.is_empty() {
        body = body.push(stats(theme, card));
    }
    let lines = verdict(theme, dict, card);
    if !lines.is_empty() {
        body = body.push(Column::with_children(lines).spacing(6));
    }
    if card.foldable {
        body = body.push(widgets::hairline(tk::LINE_2)).push(fold(theme, dict, card.expanded));
    }
    if card.expanded && card.foldable {
        body = body.push(everything(theme, dict, card));
    }
    container(body).padding(Padding { top: 12.0, right: 18.0, bottom: 8.0, left: 18.0 }).into()
}

/// A etiqueta da categoria: o ícone e o nome, na cor dela.
fn badge<'a>(theme: Theme, dict: Dictionary, risk: &Risk) -> Element<'a, Message> {
    let (icon, label) = match risk {
        Risk::Good => (Icon::Check, "map.st.goodt"),
        Risk::Low => (Icon::Danger, "map.st.lowt"),
        Risk::Mid => (Icon::Danger, "map.st.midt"),
        Risk::High => (Icon::Skull, "map.st.hight"),
        Risk::Unread(_) => (Icon::Info, "map.st.unread"),
    };
    let color = tint(risk);
    container(
        row![
            widgets::glyph(theme, icon, 22.0, color),
            say(theme, dict.t(label), Fs::Xl, color).line_height(1.1),
        ]
        .spacing(10)
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding { top: 5.0, right: 18.0, bottom: 5.0, left: 12.0 })
    .style(move |_| container::Style {
        background: Some(Background::Color(tk::with_alpha(tk::BG, 0.5))),
        border: Border { color, width: 1.5, radius: Radius::new(999.0) },
        ..Default::default()
    })
    .into()
}

/// `Waystone Tier 15` e, se for o caso, o corrompido.
fn title<'a>(theme: Theme, card: &'a Waystone) -> Element<'a, Message> {
    let mut line = Row::new()
        .spacing(16)
        .align_y(iced::Alignment::End)
        .push(say(theme, card.title.as_str(), Fs::X2l, tk::TITLE).line_height(1.1));
    if let Some(corrupted) = &card.corrupted {
        line = line.push(say(theme, corrupted.as_str(), Fs::Lg, tk::DANGER));
    }
    line.wrap().vertical_spacing(2).into()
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
    let mut line = row![
        widgets::glyph(theme, icon, 22.0, color),
        say(theme, label, Fs::Xl, ink).line_height(1.15).width(Length::Fill),
    ]
    .spacing(12)
    .align_y(iced::Alignment::Center);
    if !value.is_empty() {
        line = line.push(say(theme, value, Fs::Xl, color));
    }
    line.into()
}

/// O porquê da categoria, e quantos critérios de farm o mapa atende.
fn verdict<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Vec<Element<'a, Message>> {
    let mut lines = Vec::new();
    let count = |key: &str, n: usize| dict.tp(key, &[("n", &n.to_string())]);
    let color = tint(&card.risk);
    match &card.risk {
        Risk::Unread(why) => {
            let text = match why {
                Unread::Unidentified(term) => term.clone(),
                Unread::Basic => dict.t("item.basicHint"),
                Unread::Portuguese => dict.t("map.st.unreadPt"),
            };
            lines.push(remark(theme, Icon::Info, color, tk::TEXT_2, text, ""));
        }
        Risk::Low if !card.alerts.is_empty() => {
            lines.push(remark(theme, Icon::Skull, color, color, count("map.st.low", card.alerts.len()), ""));
        }
        Risk::High if !card.alerts.is_empty() => {
            lines.push(remark(theme, Icon::Skull, color, color, count("map.st.high", card.alerts.len()), ""));
            let names = card.alerts.iter().map(|hit| hit.label.as_str()).collect::<Vec<_>>().join(" · ");
            lines.push(
                container(say(theme, names, Fs::Lg, tk::TEXT_2))
                    .padding(Padding { left: 34.0, ..Padding::ZERO })
                    .into(),
            );
        }
        Risk::Good | Risk::Low | Risk::Mid | Risk::High => {
            for hit in &card.alerts {
                lines.push(remark(theme, Icon::Skull, color, color, hit.label.as_str(), &hit.value));
            }
        }
    }
    if card.farm > 0 {
        lines.push(remark(theme, Icon::Star, tk::EDGE, tk::TITLE, count("map.st.farm", card.farm), ""));
    }
    lines
}

/// "Ver todos os modificadores", e o caminho de volta.
fn fold<'a>(theme: Theme, dict: Dictionary, expanded: bool) -> Element<'a, Message> {
    let (key, icon) =
        if expanded { ("map.hideAll", Icon::ChevronUp) } else { ("map.showAll", Icon::ChevronDown) };
    let face = row![
        Space::new().width(Length::Fill),
        text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Lg)),
        widgets::glyph(theme, icon, 16.0, tk::COPPER),
        Space::new().width(Length::Fill),
    ]
    .spacing(8)
    .align_y(iced::Alignment::Center);
    measure::hit(
        button(face)
            .width(Length::Fill)
            .padding(Padding::from([4, 0]))
            .on_press(ItemCommand::Fold)
            .style(|_, status| button::Style {
                background: None,
                text_color: if widgets::Touch::of(status).lit() { tk::EMBER } else { tk::TEXT_2 },
                ..Default::default()
            }),
    )
}

/// A lista inteira: os que interessam ao farm, os outros e o que o app não reconheceu.
fn everything<'a>(theme: Theme, dict: Dictionary, card: &'a Waystone) -> Element<'a, Message> {
    let mut list = Column::new().spacing(1);
    for hit in card.wanted.iter().chain(&card.rest) {
        list = list.push(modifier(theme, hit));
    }
    for unknown in &card.unknown {
        list = list.push(
            container(say(theme, unknown.as_str(), Fs::Md, tk::MUTED)).padding(Padding::from([4, 8])),
        );
    }
    list.push(
        container(say(theme, dict.t("map.clickHint"), Fs::Sm, tk::MUTED)).padding(Padding::from([6, 8])),
    )
    .into()
}

/// Um modificador: clicar passa a nota adiante.
fn modifier<'a>(theme: Theme, hit: &'a WaystoneMod) -> Element<'a, Message> {
    let color = rank_tint(hit.rank);
    let dot = container(Space::new().width(8).height(8)).style(move |_| container::Style {
        background: Some(Background::Color(color)),
        border: Border { radius: Radius::new(4.0), ..Default::default() },
        ..Default::default()
    });
    let mut line = Row::new().spacing(9).align_y(iced::Alignment::Center).push(dot);
    for _ in 0..hit.stars {
        line = line.push(widgets::glyph(theme, Icon::Star, 14.0, tk::EDGE));
    }
    line = line.push(say(theme, hit.label.as_str(), Fs::Lg, color).line_height(1.15).width(Length::Fill));
    if !hit.value.is_empty() {
        line = line.push(say(theme, hit.value.as_str(), Fs::Lg, color));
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
    use gde_core::item_card::CopiedItem;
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
        esperado.extend(card.wanted.iter().chain(&card.rest).map(|hit| ItemCommand::Rank(hit.id.clone())));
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
