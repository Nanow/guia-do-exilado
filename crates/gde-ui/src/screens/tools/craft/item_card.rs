//! A coluna do item: o cartão (clicar nele com o material na mão aplica), o aviso do resultado, a revelação
//! do profanado e o histórico com o desfazer.

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{ModSource, Rarity};
use gde_core::craft_bench::{self, Bench, ItemView, ModLine, RevealOrigin};
use gde_core::{Dictionary, GameView};

use super::{badge, mod_lang, named_icon, note, panel, shown, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A cor do nome pela raridade, como no jogo.
const fn rarity_color(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Normal => tk::TEXT,
        Rarity::Magic => tk::BLUE,
        Rarity::Rare => tk::EDGE,
    }
}

const fn rarity_key(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => "rarity.normal",
        Rarity::Magic => "rarity.magic",
        Rarity::Rare => "rarity.rare",
    }
}

pub(super) fn view<'a>(state: &'a State, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let card = craft_bench::item_view(&bench.item, &bench.tiers, mod_lang(view));
    let title = row![
        text(dict.t("craft.item")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE).width(Length::Fill),
        widgets::tool(theme, Icon::ArrowLeft, tk::TEXT_2, dict.t("craft.undo"), (!bench.history.is_empty()).then_some(Message::Undo)),
    ]
    .align_y(iced::Alignment::Center)
    .into();

    // A revelação vai em cima do item: é a escolha que o jogador tem de fazer agora.
    let mut body = Column::new().spacing(theme.px(10.0));
    if let Some(revealing) = &state.revealing {
        body = body.push(reveal(state, bench, revealing, theme, dict, view));
    }
    body = body.push(item(state, &card, theme, dict, view)).push(strip(state, theme, dict, view));
    body = body.push(note(theme, dict.t("craft.keys.port"), tk::MUTED)).push(
        row![
            text(dict.t("craft.history")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
            Space::new().width(Length::Fill),
            text(dict.tp("craft.actions", &[("n", &bench.history.len().to_string())])).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
        ]
        .align_y(iced::Alignment::Center),
    );
    panel(theme, title, body)
}

/// O cartão do item. Com o material na mão, ele inteiro é o botão de aplicar.
fn item<'a>(state: &'a State, card: &ItemView, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let holding = state.selected.is_some();
    let mut head = Column::new()
        .spacing(theme.px(2.0))
        .align_x(iced::Alignment::Center)
        .width(Length::Fill)
        .push(text(card.name.clone()).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(rarity_color(card.rarity)));
    if card.rarity == Rarity::Magic && card.base != card.name {
        head = head.push(text(card.base.clone()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2));
    }
    let mut meta = format!("{} · iLvl {}", view.term(rarity_key(card.rarity)), card.ilvl);
    if card.corrupted {
        meta = format!("{meta} · {}", dict.t("craft.corrupted"));
    }
    head = head.push(text(meta).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(if card.corrupted { tk::DANGER } else { tk::MUTED }));
    if holding {
        head = head.push(badge(theme, dict.t("craft.clickToApply"), tk::EMBER));
    }

    let mut lines = Column::new().spacing(theme.px(4.0)).push(head).push(widgets::hairline(tk::LINE));
    // A figura da base, como no app atual: no máximo 128 × 152, sem aumentar as pequenas (anéis, amuletos).
    if let Some(handle) = crate::game_icons::by_path(&card.img) {
        let art = container(iced::widget::image(handle).content_fit(iced::ContentFit::ScaleDown))
            .max_width(theme.px(128.0))
            .max_height(theme.px(152.0));
        lines = lines.push(container(art).center_x(Length::Fill).padding(Padding::from([theme.px(4.0), 0.0])));
    }
    for prop in &card.props {
        lines = lines.push(note(theme, prop.clone(), tk::TEXT_2));
    }
    if !card.req.is_empty() {
        lines = lines.push(note(theme, card.req.clone(), tk::MUTED));
    }
    if !card.sockets.is_empty() {
        let lang = mod_lang(view);
        let sockets = card.sockets.iter().enumerate().fold(Row::new().spacing(theme.px(6.0)), |line, (index, rune)| {
            line.push(socket(theme, dict, view, index, rune.as_ref().map(|r| r.name.en.as_str()), holding))
        });
        lines = lines.push(sockets);
        for rune in card.sockets.iter().flatten() {
            let effect = if lang == gde_core::craft::ModLang::Pt && !rune.pt.is_empty() { rune.pt.clone() } else { rune.en.clone() };
            lines = lines.push(
                row![note(theme, effect, tk::BLUE), badge(theme, shown(view, &rune.name.en), tk::BLUE)]
                    .spacing(theme.px(8.0))
                    .align_y(iced::Alignment::Center),
            );
        }
    }
    if !card.implicit.is_empty() {
        lines = lines.push(widgets::hairline(tk::LINE));
        for implicit in &card.implicit {
            lines = lines.push(note(theme, implicit.clone(), tk::BLUE));
        }
    }
    for (head_key, free_key, mods, free) in [
        ("craft.prefixHead", "craft.prefixFree", &card.pre, card.free_pre),
        ("craft.suffixHead", "craft.suffixFree", &card.suf, card.free_suf),
    ] {
        lines = lines.push(widgets::hairline(tk::LINE)).push(side_head(theme, dict.t(head_key), mods.len(), card.max));
        for line in mods {
            lines = lines.push(mod_line(state, theme, dict, line));
        }
        for _ in 0..free {
            lines = lines.push(note(theme, dict.t(free_key), tk::faded(tk::MUTED)));
        }
    }

    let edge = if holding { tk::COPPER } else { tk::LINE_2 };
    button(lines)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .on_press_maybe(holding.then_some(Message::Apply))
        .style(move |_, status| {
            let lit = holding && Touch::of(status).lit();
            button::Style {
                background: Some(Background::Color(tk::with_alpha(tk::BG, 0.6))),
                text_color: tk::TEXT,
                border: Border { color: if lit { tk::EMBER } else { edge }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// "PREFIXOS" e as três vagas: cheias, livres e fechadas pela raridade.
fn side_head<'a>(theme: Theme, label: String, used: usize, max: usize) -> Element<'a, Message> {
    let dots = (0..3).fold(Row::new().spacing(theme.px(4.0)), |line, i| {
        let (fill, edge) = if i < used {
            (tk::COPPER_2, tk::COPPER_2)
        } else if i < max {
            (Color::TRANSPARENT, tk::COPPER_DIM)
        } else {
            (Color::TRANSPARENT, tk::LINE)
        };
        let side = theme.px(9.0);
        line.push(container(Space::new().width(side).height(side)).style(move |_| container::Style {
            background: Some(Background::Color(fill)),
            border: Border { color: edge, width: 1.0, radius: Radius::new(2.0) },
            ..Default::default()
        }))
    });
    row![
        text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).width(Length::Fill),
        dots,
    ]
    .align_y(iced::Alignment::Center)
    .into()
}

fn mod_line<'a>(state: &'a State, theme: Theme, dict: Dictionary, line: &ModLine) -> Element<'a, Message> {
    if line.unrevealed {
        // O profanado por revelar: clicar nele abre a revelação.
        return button(text(dict.t("craft.unrevealed")).font(tk::body_font()).size(theme.fs(Fs::Sm)))
            .width(Length::Fill)
            .padding(Padding::from([theme.px(4.0), theme.px(8.0)]))
            .on_press(Message::OpenReveal)
            .style(|_, status| button::Style {
                background: Some(Background::Color(tk::with_alpha(tk::DANGER, if Touch::of(status).lit() { 0.18 } else { 0.08 }))),
                text_color: tk::DANGER,
                border: Border { color: tk::with_alpha(tk::DANGER, 0.5), width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
            .into();
    }
    let lit = state.flash.contains(&line.uid);
    let ink = if lit {
        tk::EMBER
    } else if line.fractured {
        tk::EDGE
    } else {
        match line.origin {
            ModSource::Essence => tk::BLUE,
            ModSource::Desecrated => tk::WARN,
            ModSource::Explicit => tk::TEXT,
        }
    };
    let mut right = Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center);
    match line.origin {
        ModSource::Essence => right = right.push(badge(theme, dict.t("craft.badge.essence"), tk::BLUE)),
        ModSource::Desecrated => {
            let lord = craft_bench::lord_name(&line.lord);
            right = right.push(badge(theme, if lord.is_empty() { dict.t("craft.badge.desecrated") } else { lord }, tk::WARN));
        }
        ModSource::Explicit => {}
    }
    let tier = if line.fractured { format!("◆ T{}", line.tier) } else { format!("T{}", line.tier) };
    right = right.push(text(tier).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED));
    row![text(line.text.clone()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill), right]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center)
        .into()
}

/// Um soquete. Cheio e sem material na mão, clicar tira a runa; com material, o clique é do item.
fn socket<'a>(theme: Theme, dict: Dictionary, view: GameView<'_>, index: usize, rune: Option<&str>, holding: bool) -> Element<'a, Message> {
    let side = theme.px(30.0);
    let full = rune.is_some();
    // A imagem da runa (ou do núcleo, do ídolo); sem ela, a primeira letra do nome.
    let face: Element<'a, Message> = match rune {
        Some(rune) => named_icon(view, rune, side - theme.px(6.0)).unwrap_or_else(|| {
            text(shown(view, rune).chars().next().unwrap_or('◆').to_string()).font(tk::title_font()).size(theme.fs(Fs::Sm)).into()
        }),
        None => Space::new().into(),
    };
    let label = match rune {
        Some(rune) => shown(view, rune),
        None => dict.t("craft.socketEmpty"),
    };
    let message = (full && !holding).then_some(Message::Unsocket(index));
    let face = button(container(face).center_x(Length::Fill).center_y(Length::Fill))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .padding(0)
        .on_press_maybe(message)
        .style(move |_, status| button::Style {
            background: Some(Background::Color(if full { tk::with_alpha(tk::BLUE, 0.15) } else { tk::SINK })),
            text_color: tk::BLUE,
            border: Border {
                color: if Touch::of(status).lit() { tk::EMBER } else if full { tk::BLUE_2 } else { tk::LINE_2 },
                width: 1.0,
                radius: Radius::new(side / 2.0),
            },
            ..Default::default()
        });
    let tip = container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT))
        .padding(Padding::from([theme.px(4.0), theme.px(10.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        });
    iced::widget::tooltip(face, tip, iced::widget::tooltip::Position::Top).into()
}

/// A faixa embaixo do item: o resultado do último material, ou o que está na mão, ou a dica.
fn strip<'a>(state: &'a State, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let (content, edge): (Element<'a, Message>, Color) = if let Some(toast) = &state.toast {
        let color = if toast.ok { tk::OK } else { tk::DANGER };
        (note(theme, toast.text.clone(), color), color)
    } else if let Some(mat) = state.selected.as_deref().and_then(|id| state.bench.as_ref()?.materials.find(id)) {
        let held = dict.tp("craft.hint.active", &[("name", &shown(view, &mat.name))]);
        (
            row![
                Row::new().extend(named_icon(view, &mat.name, theme.px(24.0))),
                note(theme, held, tk::COPPER_2),
                Space::new().width(Length::Fill),
                widgets::tool(theme, Icon::Hide, tk::MUTED, dict.t("craft.cancel"), Some(Message::Cancel)),
            ]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center)
            .into(),
            tk::COPPER_DIM,
        )
    } else {
        (note(theme, dict.t("craft.hint.pick"), tk::MUTED), tk::LINE)
    };
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(edge, 0.06))),
            border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// A revelação: as opções sorteadas, o rerrolar do Abyssal Echoes e o fechar.
fn reveal<'a>(
    state: &'a State,
    bench: &Bench,
    revealing: &'a super::Revealing,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'_>,
) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let mut body = Column::new().spacing(theme.px(8.0)).push(
        row![
            text(dict.t("craft.reveal.title")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).width(Length::Fill),
            widgets::tool(theme, Icon::Hide, tk::MUTED, dict.t("craft.reveal.close"), Some(Message::CloseReveal)),
        ]
        .align_y(iced::Alignment::Center),
    );
    body = body.push(note(theme, dict.tp("craft.reveal.hint", &[("n", &revealing.options.len().to_string())]), tk::MUTED));
    for (index, option) in revealing.options.iter().enumerate() {
        // Exclusivo de lorde ou Otherworldly ganha o selo; o comum mostra o tier, como no cartão.
        let origin: Element<'a, Message> = match bench.reveal_origin(option) {
            RevealOrigin::Lord(lord) => badge(theme, lord, tk::WARN),
            RevealOrigin::Otherworldly => badge(theme, dict.t("craft.badge.otherworldly"), tk::WARN),
            RevealOrigin::Regular(tier) => text(format!("T{tier}")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).into(),
        };
        body = body.push(
            button(
                row![
                    text(craft_bench::row_text(option, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).width(Length::Fill),
                    origin,
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
            .on_press(Message::RevealPick(index))
            .style(|_, status| {
                let lit = Touch::of(status).lit();
                button::Style {
                    background: Some(Background::Color(widgets::veil(Touch::of(status), 0.03))),
                    text_color: if lit { tk::EMBER } else { tk::TEXT },
                    border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                }
            }),
        );
    }
    if revealing.options.is_empty() {
        body = body.push(note(theme, dict.t("craft.err.noPool"), tk::DANGER));
    }
    let echoes = state.omen().is_some_and(|omen| omen.effect == gde_core::craft::Effect::Echoes);
    if echoes && !revealing.rerolled {
        body = body.push(widgets::small_btn(theme, dict.t("craft.reveal.reroll"), Message::Reroll, false));
    }
    container(column![body])
        .padding(theme.px(12.0))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::FORGE_BOTTOM, 0.3))),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}
