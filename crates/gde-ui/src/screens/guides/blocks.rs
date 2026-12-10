//! O desenho de cada tipo de bloco de um capítulo.
//!
//! As cores de raridade usam os tokens que já existem: mágico no azul do HUD, raro no dourado do `EDGE`, único no
//! cobre. Os três quadros que no app em Electron eram SVG com o texto em português dentro (as camadas, o gráfico dos
//! arcos e o stash) são desenhados aqui, com o texto dos dados — assim existem nos dois idiomas.

use iced::widget::text::Span;
use iced::widget::{column, container, image, rich_text, row, span, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Font, Length, Padding};

use gde_core::config::GameNames;
use gde_core::guides::{self, Bar, Block, CalloutKind, CurrencyRow, ItemCard, Layer, Rarity};

use super::{art, say, workshop, Message, Scene};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// O que um bloco precisa para se desenhar.
pub struct Ctx<'c, 'a> {
    pub scene: &'c Scene<'a>,
    /// A busca copiada há pouco (o botão dela diz "Copiado").
    pub copied: Option<&'c str>,
    pub workshop: &'c workshop::State,
    /// As capas e ilustrações já abertas.
    pub art: &'c std::collections::HashMap<&'static str, art::Picture>,
}

/// O texto pronto para a tela: nomes do jogo no idioma do jogo.
pub fn prepare(scene: &Scene<'_>, text: &str) -> String {
    guides::prepare(text, &scene.view)
}

fn names(scene: &Scene<'_>) -> GameNames {
    scene.config.ui.game_names
}

/// A cor do nome de cada raridade.
pub fn rarity_color(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Normal => tk::TEXT,
        Rarity::Magic => tk::BLUE,
        Rarity::Rare => tk::EDGE,
        Rarity::Unique => tk::COPPER_2,
    }
}

/// Um parágrafo com `**negrito**`. O destaque sai na cor do título, na mesma letra: a EB Garamond embutida é uma
/// fonte variável, e o peso pedido à parte caía numa fonte do sistema, de outra família.
pub fn rich<'a>(scene: &Scene<'_>, source: &str, size: Fs, color: Color) -> Element<'a, Message> {
    let theme = scene.theme;
    let spans: Vec<Span<'a, (), Font>> = guides::segments(&prepare(scene, source))
        .into_iter()
        .map(|part| {
            span(part.text)
                .size(theme.fs(size))
                .font(tk::body_font())
                .color(if part.bold { tk::COPPER_2 } else { color })
        })
        .collect();
    rich_text(spans).line_height(1.45).width(Length::Fill).into()
}

pub fn view<'a>(ctx: &Ctx<'_, 'a>, block: &'a Block) -> Element<'a, Message> {
    let scene = ctx.scene;
    let theme = scene.theme;
    match block {
        Block::P { text } => rich(scene, text, Fs::Md, tk::TEXT_2),
        Block::Rarity { items } => {
            let cards = items.iter().map(|item| {
                let name = scene.view.term(item.cls.term_key()).to_owned();
                tile(
                    theme,
                    column![
                        text(name).font(tk::title_font()).size(theme.fs(Fs::Md)).color(rarity_color(item.cls)),
                        say(theme, prepare(scene, &item.desc), Fs::Sm, tk::TEXT_2),
                    ]
                    .spacing(theme.px(6.0))
                    .into(),
                )
            });
            grid(theme, cards.collect(), if theme.room() < 0.8 { 2 } else { 4 })
        }
        Block::Cur { items } => {
            let rows = items.iter().map(|item| currency_row(scene, item));
            Column::with_children(rows).spacing(theme.px(10.0)).into()
        }
        Block::Flow { before, cur, after, note } => {
            let middle = column![
                currency_icon(scene, cur, 44.0),
                say(theme, scene.view.game_name(cur, None), Fs::Sm, tk::COPPER_2)
                    .align_x(iced::alignment::Horizontal::Center),
                widgets::glyph(theme, Icon::ArrowRight, theme.px(20.0), tk::COPPER),
            ]
            .spacing(theme.px(6.0))
            .align_x(Alignment::Center)
            .width(Length::Fixed(theme.px(150.0)));
            let line = row![item_card(scene, before), middle, item_card(scene, after)]
                .spacing(theme.px(14.0))
                .align_y(Alignment::Center);
            column![line, rich(scene, note, Fs::Md, tk::TEXT_2)].spacing(theme.px(10.0)).into()
        }
        Block::Callout { kind, text } => callout(scene, *kind, text),
        Block::Table { head, rows } => table(scene, head, rows),
        Block::Image { src, alt, caption } => {
            let picture: Element<'a, Message> = match ctx.art.get(src.as_str()) {
                Some(picture) => super::picture(&picture.full, theme.px(art::FULL_TALL), tk::RADIUS.into()),
                None => say(theme, alt.clone(), Fs::Sm, tk::MUTED).into(),
            };
            let mut figure = Column::new().spacing(theme.px(6.0)).push(picture);
            if let Some(caption) = caption {
                figure = figure.push(say(theme, prepare(scene, caption), Fs::Sm, tk::MUTED));
            }
            figure.into()
        }
        Block::Code { label, pattern, note } => code(ctx, label, pattern, note.as_deref()),
        Block::Tree => decision_tree(scene),
        Block::Workshop => ctx.workshop.view(scene).map(Message::Workshop),
        Block::Links { items } => {
            let buttons = items.iter().map(|link| {
                widgets::action_btn(
                    theme,
                    Icon::Globe,
                    Some(format!("{} ↗", link.label)),
                    Some(Message::Link(link.url.clone())),
                )
            });
            Row::with_children(buttons).spacing(theme.px(10.0)).wrap().vertical_spacing(theme.px(10.0)).into()
        }
        Block::Layers { title, items, foot } => layers(scene, title, items, foot),
        Block::Bars { title, items, hot, cold, caption } => bars(scene, title, items, hot, cold, caption),
        Block::Stash { title, before, after, pattern, caption } => stash(scene, title, before, after, pattern, caption),
    }
}

// ───────────────────────── os blocos ─────────────────────────

/// Um quadro do desenho: painel com borda.
fn tile<'a>(theme: Theme, content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

/// Quadros lado a lado, `per_row` por linha.
fn grid<'a>(theme: Theme, items: Vec<Element<'a, Message>>, per_row: usize) -> Element<'a, Message> {
    let mut lines = Column::new().spacing(theme.px(10.0));
    let mut items = items.into_iter().peekable();
    while items.peek().is_some() {
        let mut line = Row::new().spacing(theme.px(10.0));
        let mut used = 0;
        for item in items.by_ref().take(per_row) {
            line = line.push(container(item).width(Length::FillPortion(1)));
            used += 1;
        }
        for _ in used..per_row {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        lines = lines.push(line);
    }
    lines.into()
}

/// O ícone de uma moeda, ou o martelo num quadrado quando o app não tem o ícone dela.
fn currency_icon<'a>(scene: &Scene<'_>, english: &str, side: f32) -> Element<'a, Message> {
    let theme = scene.theme;
    let side = theme.px(side);
    let handle = crate::game_icons::by_name(&scene.view.data.icons, english);
    let face: Element<'a, Message> = match handle {
        Some(handle) => image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into(),
        None => widgets::glyph(theme, Icon::Hammer, side * 0.5, tk::COPPER_DIM),
    };
    container(face)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

fn currency_row<'a>(scene: &Scene<'_>, item: &CurrencyRow) -> Element<'a, Message> {
    let theme = scene.theme;
    let body = column![
        text(prepare(scene, &item.name)).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::COPPER_2),
        rich(scene, &item.desc, Fs::Md, tk::TEXT_2),
    ]
    .spacing(theme.px(4.0))
    .width(Length::Fill);
    tile(theme, row![currency_icon(scene, &item.cur, 52.0), body].spacing(theme.px(14.0)).align_y(Alignment::Center).into())
}

/// Cartão de item ilustrativo: nome da base e modificadores no idioma do jogo, na cor da raridade.
fn item_card<'a>(scene: &Scene<'_>, card: &ItemCard) -> Element<'a, Message> {
    let theme = scene.theme;
    let color = rarity_color(card.rarity);
    let mut mods = Column::new().spacing(theme.px(4.0)).align_x(Alignment::Center);
    if card.mods.is_empty() {
        mods = mods.push(say(theme, prepare(scene, &card.empty), Fs::Sm, tk::MUTED));
    }
    for line in &card.mods {
        mods = mods.push(say(theme, guides::mod_line(line, names(scene)), Fs::Sm, tk::BLUE).align_x(iced::alignment::Horizontal::Center));
    }
    let content = column![
        text(scene.view.game_name(&card.name, Some(gde_core::data::NameKind::Bases)))
            .font(tk::title_font())
            .size(theme.fs(Fs::Md))
            .color(color),
        widgets::hairline(tk::with_alpha(tk::LINE_2, 0.8)),
        mods,
        say(theme, scene.view.term(card.rarity.term_key()).to_owned(), Fs::Xs, tk::MUTED),
    ]
    .spacing(theme.px(8.0))
    .align_x(Alignment::Center);
    container(content)
        .width(Length::FillPortion(1))
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::with_alpha(color, 0.45), width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

fn callout<'a>(scene: &Scene<'_>, kind: CalloutKind, source: &str) -> Element<'a, Message> {
    let theme = scene.theme;
    let (color, icon) = match kind {
        CalloutKind::Good => (tk::OK, Icon::Check),
        CalloutKind::Bad => (tk::DANGER, Icon::Danger),
        CalloutKind::Info => (tk::BLUE, Icon::Info),
        CalloutKind::Warn => (tk::WARN, Icon::Danger),
    };
    container(
        row![widgets::glyph(theme, icon, theme.px(18.0), color), rich(scene, source, Fs::Md, tk::TEXT)]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Start),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(12.0), theme.px(16.0)]))
    .style(move |_| container::Style {
        background: Some(Background::Color(tk::with_alpha(color, 0.07))),
        border: Border { color: tk::with_alpha(color, 0.4), width: 1.0, radius: tk::RADIUS.into() },
        ..Default::default()
    })
    .into()
}

fn table<'a>(scene: &Scene<'_>, head: &[String], rows: &[Vec<String>]) -> Element<'a, Message> {
    let theme = scene.theme;
    let weights = guides::column_weights(head.len(), rows);
    let line = |cells: &[String], is_head: bool| -> Element<'a, Message> {
        let mut out = Row::new().spacing(theme.px(14.0));
        for (i, cell) in cells.iter().enumerate() {
            let weight = weights.get(i).copied().unwrap_or(1);
            let face: Element<'a, Message> = if is_head {
                widgets::eyebrow(theme, &prepare(scene, cell))
            } else {
                say(theme, prepare(scene, cell), Fs::Md, if i == 0 { tk::TEXT } else { tk::TEXT_2 }).into()
            };
            out = out.push(container(face).width(Length::FillPortion(weight)));
        }
        container(out)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(9.0), theme.px(14.0)]))
            .into()
    };
    let mut body = Column::new().push(line(head, true)).push(widgets::hairline(tk::LINE_2));
    for (i, cells) in rows.iter().enumerate() {
        if i > 0 {
            body = body.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.6)));
        }
        body = body.push(line(cells, false));
    }
    container(body)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

fn code<'a>(ctx: &Ctx<'_, 'a>, label: &str, pattern: &str, note: Option<&str>) -> Element<'a, Message> {
    let scene = ctx.scene;
    let theme = scene.theme;
    let dict = scene.dict;
    let copied = ctx.copied == Some(pattern);
    let (icon, key) = if copied { (Icon::Check, "guides.copied") } else { (Icon::Copy, "guides.copy") };
    let copy = widgets::action_btn(theme, icon, Some(dict.t(key)), Some(Message::Copy(pattern.to_owned())));
    let mut block = Column::new()
        .spacing(theme.px(8.0))
        .push(widgets::eyebrow(theme, &prepare(scene, label)))
        .push(
            row![container(widgets::code_box(theme, Some(pattern), String::new())).width(Length::Fill), copy]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center),
        );
    if let Some(note) = note {
        block = block.push(say(theme, prepare(scene, note), Fs::Sm, tk::MUTED));
    }
    block.into()
}

// ───────────────────────── a árvore de decisão ─────────────────────────

/// Um nó da árvore: título na cor do tom, e a linha de baixo apagada.
fn node<'a>(theme: Theme, title: String, sub: String, tone: Color) -> Element<'a, Message> {
    container(
        column![
            text(title).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tone),
            say(theme, sub, Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(2.0))
        .align_x(Alignment::Center),
    )
    .width(Length::Fixed(theme.px(250.0)))
    .padding(Padding::from([theme.px(9.0), theme.px(16.0)]))
    .align_x(iced::alignment::Horizontal::Center)
    .style(move |_| container::Style {
        background: Some(Background::Color(tk::with_alpha(tone, 0.07))),
        border: Border { color: tk::with_alpha(tone, 0.5), width: 1.0, radius: tk::RADIUS.into() },
        ..Default::default()
    })
    .into()
}

/// O fio entre dois nós, com o nome da moeda ao lado.
fn edge<'a>(theme: Theme, label: Option<String>, tall: f32) -> Element<'a, Message> {
    let wire = container(Space::new().width(Length::Fixed(2.0)).height(Length::Fixed(theme.px(tall)))).style(|_| {
        container::Style { background: Some(Background::Color(tk::COPPER_DIM)), ..Default::default() }
    });
    match label {
        Some(label) => row![
            Space::new().width(Length::Fill),
            wire,
            container(say(theme, label, Fs::Sm, tk::COPPER_2)).width(Length::Fill).padding(Padding { left: theme.px(12.0), ..Padding::ZERO }),
        ]
        .align_y(Alignment::Center)
        .into(),
        None => container(wire).width(Length::Fill).align_x(iced::alignment::Horizontal::Center).into(),
    }
}

/// A árvore do craft básico: do item normal ao raro, e o que fazer se os modificadores servem ou não.
fn decision_tree<'a>(scene: &Scene<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, view, .. } = *scene;
    let orb = |name: &str| view.game_name(name, None);
    let term = |rarity: Rarity| view.term(rarity.term_key()).to_owned();
    let magic = dict.tp("dt.magic", &[("rarity", &term(Rarity::Magic))]);
    let rare = || dict.tp("dt.rare", &[("rarity", &term(Rarity::Rare))]);
    let question = container(say(theme, dict.t("dt.ask"), Fs::Md, tk::FORGE_TEXT))
        .padding(Padding::from([theme.px(12.0), theme.px(30.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)),
            border: Border { color: tk::COPPER, width: 1.0, radius: 999.0.into() },
            ..Default::default()
        });
    let branch = |answer: String, tone: Color, first: Element<'a, Message>, last: Element<'a, Message>| {
        column![say(theme, answer, Fs::Sm, tone), first, edge(theme, None, 20.0), last]
            .spacing(theme.px(6.0))
            .align_x(Alignment::Center)
            .width(Length::FillPortion(1))
    };
    let yes = branch(
        dict.t("dt.yes"),
        tk::OK,
        node(theme, dict.tp("dt.regal", &[("orb", &orb("Regal Orb"))]), dict.t("dt.keeps"), tk::OK),
        node(theme, rare(), dict.t("dt.mods3"), tk::EDGE),
    );
    let no = branch(
        dict.t("dt.no"),
        tk::DANGER,
        node(theme, orb("Orb of Alchemy"), dict.t("dt.alchemy"), tk::DANGER),
        node(theme, rare(), dict.t("dt.mods4"), tk::EDGE),
    );
    let content = column![
        node(theme, dict.tp("dt.normal", &[("rarity", &term(Rarity::Normal))]), dict.t("dt.mods0"), tk::TEXT),
        edge(theme, Some(orb("Orb of Transmutation")), 34.0),
        node(theme, magic.clone(), dict.t("dt.mods1"), tk::BLUE),
        edge(theme, Some(orb("Orb of Augmentation")), 34.0),
        node(theme, magic, dict.t("dt.mods2"), tk::BLUE),
        edge(theme, None, 20.0),
        question,
        row![yes, no].spacing(theme.px(40.0)).width(Length::Fixed(theme.px(640.0))),
        widgets::hairline(tk::LINE),
        say(theme, dict.tp("dt.foot", &[("orb", &orb("Exalted Orb"))]), Fs::Md, tk::COPPER_2),
    ]
    .spacing(theme.px(6.0))
    .align_x(Alignment::Center);
    frame(theme, content.into())
}

/// A moldura dos quadros desenhados (árvore, camadas, gráfico, stash).
fn frame<'a>(theme: Theme, content: Element<'a, Message>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .padding(Padding::from([theme.px(22.0), theme.px(16.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

// ───────────────────────── os quadros que eram SVG ─────────────────────────

fn layers<'a>(scene: &Scene<'_>, title: &str, items: &[Layer], foot: &str) -> Element<'a, Message> {
    let theme = scene.theme;
    let tones = [tk::DANGER, tk::OK, tk::BLUE];
    let cards = items.iter().enumerate().map(|(i, layer)| {
        let tone = tones[i % tones.len()];
        let number = container(say(theme, (i + 1).to_string(), Fs::Lg, tone))
            .width(Length::Fixed(theme.px(40.0)))
            .height(Length::Fixed(theme.px(40.0)))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(move |_| container::Style {
                border: Border { color: tone, width: 2.0, radius: 999.0.into() },
                ..Default::default()
            });
        container(
            column![
                number,
                text(prepare(scene, &layer.title)).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tone),
                say(theme, prepare(scene, &layer.text), Fs::Md, tk::TEXT_2),
            ]
            .spacing(theme.px(12.0)),
        )
        .width(Length::FillPortion(1))
        .padding(theme.px(18.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tone, 0.06))),
            border: Border { color: tk::with_alpha(tone, 0.35), width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
    });
    let line: Element<'a, Message> = if theme.room() < 0.8 {
        Column::with_children(cards).spacing(theme.px(12.0)).into()
    } else {
        Row::with_children(cards).spacing(theme.px(16.0)).into()
    };
    frame(
        theme,
        column![widgets::eyebrow(theme, &prepare(scene, title)), line, say(theme, prepare(scene, foot), Fs::Sm, tk::MUTED)]
            .spacing(theme.px(16.0))
            .into(),
    )
}

fn bars<'a>(scene: &Scene<'_>, title: &str, items: &[Bar], hot: &str, cold: &str, caption: &str) -> Element<'a, Message> {
    let theme = scene.theme;
    let dict = scene.dict;
    let top = items.iter().map(|bar| bar.value).max().unwrap_or(1).max(1) as f32;
    let tall = 200.0;
    let columns = items.iter().map(|bar| {
        let tone = if bar.hot { tk::COPPER_2 } else { tk::LINE_2 };
        let ink = if bar.hot { tk::TITLE } else { tk::MUTED };
        let height = theme.px(tall * bar.value as f32 / top);
        let pillar = container(Space::new().width(Length::Fill).height(Length::Fixed(height))).style(move |_| {
            container::Style {
                background: Some(Background::Color(tone)),
                border: Border { radius: iced::border::Radius::new(tk::RADIUS_SM).bottom(0.0), ..Default::default() },
                ..Default::default()
            }
        });
        let name = scene.view.game_name(&bar.base, Some(gde_core::data::NameKind::Bases));
        column![
            Space::new().height(Length::Fill),
            say(theme, bar.value.to_string(), Fs::Md, ink),
            pillar,
            // O nome cabe em até duas linhas, numa caixa de altura fixa: assim as barras ficam todas no mesmo chão.
            container(say(theme, name, Fs::Xs, ink).align_x(iced::alignment::Horizontal::Center))
                .height(Length::Fixed(theme.px(36.0)))
                .align_x(iced::alignment::Horizontal::Center),
            say(theme, dict.tp("guides.bars.level", &[("n", &bar.level.to_string())]), Fs::Xs, tk::MUTED),
        ]
        .spacing(theme.px(4.0))
        .align_x(Alignment::Center)
        .width(Length::FillPortion(1))
        .into()
    });
    let chart = Row::with_children(columns)
        .spacing(theme.px(10.0))
        .height(Length::Fixed(theme.px(tall + 120.0)))
        .align_y(Alignment::End);
    let legend = |tone: Color, label: &str| {
        row![
            container(Space::new().width(Length::Fixed(theme.px(12.0))).height(Length::Fixed(theme.px(12.0)))).style(move |_| {
                container::Style {
                    background: Some(Background::Color(tone)),
                    border: Border { radius: 3.0.into(), ..Default::default() },
                    ..Default::default()
                }
            }),
            say(theme, prepare(scene, label), Fs::Sm, tk::TEXT_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center)
    };
    frame(
        theme,
        column![
            widgets::eyebrow(theme, &prepare(scene, title)),
            chart,
            row![legend(tk::COPPER_2, hot), legend(tk::LINE_2, cold)].spacing(theme.px(24.0)),
            say(theme, prepare(scene, caption), Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(14.0))
        .into(),
    )
}

/// O stash antes e depois da busca: uma grade igual, e a mesma com dois itens acesos e o resto apagado.
fn stash<'a>(scene: &Scene<'_>, title: &str, before: &str, after: &str, pattern: &str, caption: &str) -> Element<'a, Message> {
    let theme = scene.theme;
    let lit_cells = [(1, 1), (2, 2)];
    let cells = |search: bool| {
        let mut grid = Column::new().spacing(theme.px(6.0));
        for r in 0..3 {
            let mut line = Row::new().spacing(theme.px(6.0));
            for c in 0..4 {
                let lit = search && lit_cells.contains(&(r, c));
                let faded = search && !lit;
                let side = theme.px(52.0);
                line = line.push(
                    container(Space::new())
                        .width(Length::Fixed(side))
                        .height(Length::Fixed(side))
                        .style(move |_| container::Style {
                            background: Some(if faded {
                                Background::Color(tk::with_alpha(tk::PANEL_2, 0.4))
                            } else {
                                tk::vertical(tk::PANEL_2, tk::PANEL)
                            }),
                            border: Border {
                                color: if lit { tk::BLUE } else { tk::with_alpha(tk::LINE_2, if faded { 0.4 } else { 1.0 }) },
                                width: if lit { 2.0 } else { 1.0 },
                                radius: tk::RADIUS_SM.into(),
                            },
                            ..Default::default()
                        }),
                );
            }
            grid = grid.push(line);
        }
        grid
    };
    let left = column![say(theme, prepare(scene, before), Fs::Md, tk::MUTED), cells(false)].spacing(theme.px(10.0));
    let right = column![
        row![say(theme, prepare(scene, after), Fs::Md, tk::MUTED), text(pattern.to_owned()).font(tk::code_font()).size(theme.fs(Fs::Sm)).color(tk::BLUE)]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        cells(true),
    ]
    .spacing(theme.px(10.0));
    let arrow = widgets::glyph(theme, Icon::ArrowRight, theme.px(28.0), tk::COPPER_2);
    let line = row![left, arrow, right].spacing(theme.px(28.0)).align_y(Alignment::Center);
    frame(
        theme,
        column![
            widgets::eyebrow(theme, &prepare(scene, title)),
            line,
            say(theme, prepare(scene, caption), Fs::Sm, tk::BLUE),
        ]
        .spacing(theme.px(14.0))
        .into(),
    )
}
