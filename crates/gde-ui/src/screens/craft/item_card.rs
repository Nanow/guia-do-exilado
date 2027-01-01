//! A coluna do item: o cartão (clicar nele com o material na mão aplica), com as vagas livres à vista, a
//! revelação do profanado dentro dele e, embaixo, a faixa "na mão" — o material, o presságio, o "manter na mão" e
//! o aviso do resultado.

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, tooltip, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{Forgemark, ModSource, Rarity};
use gde_core::craft::bench::{self as craft_bench, Bench, ItemView, ModLine, RevealOrigin};
use gde_core::craft::paste as craft_paste;
use gde_core::{Dictionary, GameView};

use super::{
    badge, base_name, frame, line_text, mat_name, mod_lang, named_icon, note, panel_title, pick_key, scroll, shown, tag_chips, tier_pill,
    Message, State,
};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A cor do nome pela raridade, como no jogo.
const fn rarity_color(rarity: Rarity) -> Color {
    match rarity {
        Rarity::Normal => tk::TITLE,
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
    let mut card = craft_bench::item_view(&bench.item, &bench.tiers, mod_lang(view));
    // O nome oficial da base no idioma do jogo, que os dados do Craft nem sempre trazem.
    let official = base_name(view, &bench.item.base.name, &bench.item.base.pt);
    if card.base != official {
        card.name = card.name.replace(&card.base, &official);
        card.base = official;
    }
    let steps = bench.history.len();
    let actions = match steps {
        0 => dict.t("craft.noActions"),
        1 => dict.t("craft.oneAction"),
        n => dict.tp("craft.actions", &[("n", &n.to_string())]),
    };
    let mut title = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::Center).width(Length::Fill).push(panel_title(theme, dict.t("craft.item")));
    if theme.room() >= HEAD_COUNT {
        title = title.push(note(theme, actions, tk::MUTED));
    }
    let undo = (steps > 0).then_some(Message::Undo);
    let head = row![
        title,
        head_btn(theme, Icon::Download, [dict.t("plan.paste"), dict.t("craft.pasteTip")], "Ctrl+V", Some(Message::Paste)),
        head_btn(theme, Icon::ArrowLeft, [dict.t("craft.undoShort"), dict.t("craft.historyUndo")], "Ctrl+Z", undo),
    ]
    .spacing(theme.px(12.0))
    .align_y(iced::Alignment::Center)
    .into();
    frame(theme, head, scroll(theme, item(state, bench, &card, theme, dict, view)), Some(hand(state, bench, theme, dict, view)))
}

/// O que cabe no título do item, pelo [`Theme::room`] (a coluna dele é a que encolhe com a janela): a quantas ações o item
/// está, que a aba Histórico também diz; o atalho escrito nos botões; e o nome deles. O que sai fica na dica do botão.
const HEAD_COUNT: f32 = 1.06;
const HEAD_KEYS: f32 = 0.98;
const HEAD_WORDS: f32 = 0.91;

/// Um botão do título do item (o Colar, o Desfazer): o nome e a dica, e o atalho do lado.
fn head_btn<'a>(theme: Theme, icon: Icon, [label, tip]: [String; 2], keys: &'a str, message: Option<Message>) -> Element<'a, Message> {
    let on = message.is_some();
    let ink = if on { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
    let mut face = Row::new()
        .height(Length::Fixed(theme.px(20.0)))
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center)
        .push(widgets::glyph(theme, icon, theme.px(14.0), ink));
    if theme.room() >= HEAD_WORDS {
        face = face.push(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)));
    }
    if theme.room() >= HEAD_KEYS {
        let faint = if on { tk::MUTED } else { tk::faded(tk::MUTED) };
        face = face.push(text(keys).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(faint));
    }
    let face = button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(12.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            let lit = on && touch.lit();
            button::Style {
                background: Some(tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM)),
                text_color: if lit { tk::EMBER } else { ink },
                border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        });
    widgets::hint(theme, face, tip, tooltip::Position::Bottom)
}

/// O cartão do item. Com o material na mão, ele inteiro é o botão de aplicar.
fn item<'a>(state: &'a State, bench: &Bench, card: &ItemView, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let holding = state.selected.is_some();
    let lang = mod_lang(view);
    // O material que troca o modificador que o jogador escolher (o Bloodvial e o sufixo, a moeda de Forgemark e o
    // modificador que ela marca): os que ele pode escolher.
    let held = state.selected_material();
    let picks: Vec<u64> = held.as_ref().map(|mat| craft_bench::pick_targets(&bench.item, &bench.data, mat)).unwrap_or_default();
    let upgrading = held.as_ref().is_some_and(|mat| mat.mark == Some(Forgemark::Upgrading));
    let mut head = Column::new()
        .spacing(theme.px(2.0))
        .align_x(iced::Alignment::Center)
        .width(Length::Fill)
        .push(text(card.name.clone()).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(rarity_color(card.rarity)));
    if card.rarity == Rarity::Magic && card.base != card.name {
        head = head.push(line_text(theme, card.base.clone(), tk::TEXT_2));
    }
    let mut meta = format!("{} · iLvl {}", view.term(rarity_key(card.rarity)), card.ilvl);
    if card.corrupted {
        meta = format!("{meta} · {}", dict.t(if bench.mirrored { "craft.mirrored" } else { "craft.corrupted" }));
    }
    head = head.push(note(theme, meta, if card.corrupted { tk::DANGER } else { tk::MUTED }));
    if holding {
        let key = match &held {
            Some(mat) if picks.len() > 1 => pick_key(mat),
            _ => "craft.clickToApply",
        };
        head = head.push(badge(theme, dict.t(key), tk::COPPER_2));
    }

    // A figura da base ao lado das propriedades, para os modificadores aparecerem sem rolar.
    let mut facts = Column::new().spacing(theme.px(2.0)).width(Length::Fill);
    for prop in &card.props {
        facts = facts.push(line_text(theme, prop.clone(), tk::TEXT_2));
    }
    if !card.req.is_empty() {
        facts = facts.push(line_text(theme, card.req.clone(), tk::MUTED));
    }
    if !card.sockets.is_empty() {
        let sockets = card.sockets.iter().enumerate().fold(
            Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center).push(note(theme, dict.t("craft.socketsN"), tk::MUTED)),
            |line, (index, rune)| line.push(socket(theme, dict, view, index, rune.as_ref().map(|r| r.name.en.as_str()), holding)),
        );
        facts = facts.push(container(sockets).padding(Padding { top: theme.px(6.0), ..Padding::ZERO }));
        for rune in card.sockets.iter().flatten() {
            let effect = if lang == gde_core::craft::ModLang::Pt && !rune.pt.is_empty() { rune.pt.clone() } else { rune.en.clone() };
            facts = facts.push(line_text(theme, effect, tk::BLUE));
        }
    }
    let mut body = Row::new().spacing(theme.px(16.0)).align_y(iced::Alignment::Center);
    if let Some(handle) = crate::game_icons::by_path(&card.img) {
        let art = container(iced::widget::image(handle).content_fit(iced::ContentFit::ScaleDown))
            .max_width(theme.px(84.0))
            .max_height(theme.px(132.0));
        body = body.push(art);
    }
    body = body.push(facts);

    let mut lines = Column::new()
        .spacing(theme.px(6.0))
        .push(head)
        .push(widgets::hairline(tk::LINE))
        .push(container(body).padding(Padding::from([theme.px(6.0), 0.0])));
    if !card.implicit.is_empty() {
        lines = lines.push(widgets::hairline(tk::LINE));
        for implicit in &card.implicit {
            lines = lines.push(line_text(theme, implicit.clone(), tk::BLUE));
        }
    }
    // Com um material na mão, os modificadores que ele pode tirar ficam marcados, como o jogo faz antes de gastar a moeda.
    let at_risk: Vec<u64> = state
        .selected_material()
        .map(|mat| craft_bench::at_risk(&bench.item, &bench.data, &mat, &state.omens()))
        .unwrap_or_default();
    for (head_key, free_key, mods, free, max) in [
        ("craft.prefixHead", "craft.prefixFree", &card.pre, card.free_pre, card.max[0]),
        ("craft.suffixHead", "craft.suffixFree", &card.suf, card.free_suf, card.max[1]),
    ] {
        lines = lines.push(widgets::hairline(tk::LINE)).push(side_head(theme, dict, dict.t(head_key), mods.len(), max));
        for line in mods {
            let pick = picks.contains(&line.uid).then_some(picks.len());
            // O único que o material pode trocar sai com certeza, como o único que o Chaos pode tirar.
            let risk = at_risk.contains(&line.uid).then_some(at_risk.len()).or(pick.filter(|n| *n == 1));
            lines = lines.push(mod_line(state, bench, theme, dict, view, line, Marks { risk, pick, upgrading }));
            // A revelação abre logo embaixo do profanado que o jogador clicou, e não no fim do cartão, fora da vista.
            if let (Some(revealing), true) = (&state.revealing, line.unrevealed) {
                lines = lines.push(reveal(state, bench, revealing, theme, dict, view));
            }
        }
        for _ in 0..free {
            lines = lines.push(free_slot(theme, dict.t(free_key)));
        }
        if max == 0 {
            lines = lines.push(note(theme, dict.t("craft.noSlots"), tk::MUTED));
        }
    }

    // As marcas de Forgemark à espera: o botão que reforja o item, embaixo dos modificadores.
    let marks = bench.item.mods.iter().filter(|m| m.forgemark.is_some()).count();
    if marks > 0 {
        lines = lines.push(widgets::hairline(tk::LINE)).push(reforge(theme, dict, marks));
    }

    let edge = if holding { tk::COPPER } else { tk::LINE_2 };
    button(lines)
        .width(Length::Fill)
        .padding(Padding { top: theme.px(12.0), right: theme.px(16.0), bottom: theme.px(16.0), left: theme.px(16.0) })
        .on_press_maybe(holding.then_some(Message::Apply))
        .style(move |_, status| {
            let lit = holding && Touch::of(status).lit();
            button::Style {
                background: Some(Background::Color(tk::with_alpha(tk::BG, 0.6))),
                text_color: tk::TEXT,
                // Sem o brilho de brasa do desenho: dentro da rolagem, a sombra do cartão vaza por cima da faixa "na mão".
                border: Border { color: if lit { tk::EMBER } else { edge }, width: 1.0, radius: Radius::new(tk::RADIUS) },
                ..Default::default()
            }
        })
        .into()
}

/// "PREFIXOS" e quantas vagas estão ocupadas.
fn side_head<'a>(theme: Theme, dict: Dictionary, label: String, used: usize, max: usize) -> Element<'a, Message> {
    let mut line = Row::new().align_y(iced::Alignment::Center).push(container(widgets::eyebrow(theme, &label)).width(Length::Fill));
    if max > 0 {
        line = line.push(note(theme, dict.tp("craft.slots", &[("n", &used.to_string()), ("max", &max.to_string())]), tk::MUTED));
    }
    container(line).padding(Padding { top: theme.px(4.0), ..Padding::ZERO }).into()
}

/// Uma vaga livre: a moldura vazia, para o jogador ver onde cabe mais um.
fn free_slot<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    container(note(theme, label, tk::MUTED))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(7.0), theme.px(10.0)]))
        .style(|_| container::Style {
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// O que o material na mão faz com uma linha do cartão.
#[derive(Clone, Copy, Default)]
struct Marks {
    /// Quantos modificadores o material pode tirar, quando este é um deles (com um só, ele sai com certeza).
    risk: Option<usize>,
    /// Entre quantos o jogador escolhe, quando este é um dos que o material troca (o Bloodvial e os sufixos): a linha
    /// vira o botão que aplica nela.
    pick: Option<usize>,
    /// O material na mão é a marca de subir tier: a escolha sobe o modificador, não o troca.
    upgrading: bool,
}

/// A faixa da reforja, no fim do cartão: quantas marcas esperam e o botão que as resolve.
fn reforge<'a>(theme: Theme, dict: Dictionary, marks: usize) -> Element<'a, Message> {
    let words = note(theme, dict.tp("craft.reforge.hint", &[("n", &marks.to_string())]), tk::TEXT_2);
    let action = widgets::small_btn(theme, dict.t("craft.reforge"), Message::Reforge, true);
    container(row![container(words).width(Length::Fill), action].spacing(theme.px(12.0)).align_y(iced::Alignment::Center))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(8.0), theme.px(10.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::with_alpha(tk::COPPER, 0.14), tk::with_alpha(tk::COPPER, 0.04))),
            border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Uma linha de modificador do cartão.
fn mod_line<'a>(
    state: &'a State,
    bench: &Bench,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'_>,
    line: &ModLine,
    marks: Marks,
) -> Element<'a, Message> {
    let Marks { risk, pick, upgrading } = marks;
    if line.unrevealed {
        // O profanado por revelar: clicar nele abre a revelação.
        let face = Row::new()
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center)
            .extend(named_icon(view, "Preserved Jawbone", theme.px(24.0)))
            .push(text(dict.t("craft.unrevealed")).font(tk::body_font()).size(theme.fs(Fs::Sm)));
        return button(face)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
            .on_press(Message::OpenReveal)
            .style(|_, status| button::Style {
                background: Some(Background::Color(tk::with_alpha(tk::COPPER, if Touch::of(status).lit() { 0.2 } else { 0.12 }))),
                text_color: tk::COPPER_2,
                border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
            .into();
    }
    let lit = state.flash.contains(&line.uid);
    // A vaga de uma marca de Forgemark: o texto é o da marca, sem tier nem etiqueta, até a reforja.
    let slot = line.forgemark.is_some_and(|mark| mark != Forgemark::Upgrading);
    let ink = if slot {
        tk::COPPER_2
    } else if line.fractured {
        tk::EDGE
    } else {
        match line.origin {
            ModSource::Essence => tk::BLUE,
            ModSource::Desecrated => tk::WARN,
            // Entra sempre fraturado; se um dia não entrar, fica com a cor do fraturado mesmo assim.
            ModSource::Bloodforged => tk::EDGE,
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
        ModSource::Bloodforged => right = right.push(badge(theme, dict.t("craft.badge.bloodforged"), tk::EDGE)),
        ModSource::Explicit => {}
    }
    match line.forgemark {
        Some(Forgemark::Upgrading) => right = right.push(badge(theme, dict.t("craft.badge.markedUp"), tk::COPPER_2)),
        Some(_) => right = right.push(badge(theme, dict.t("craft.badge.mark"), tk::COPPER_2)),
        None => {}
    }
    if state.fresh.contains(&line.uid) && !slot {
        right = right.push(badge(theme, dict.t("craft.new"), tk::COPPER_2));
    }
    match risk {
        Some(1) => right = right.push(badge(theme, dict.t("craft.badge.leaves"), tk::DANGER)),
        Some(n) => right = right.push(badge(theme, dict.tp("craft.badge.mayLeave", &[("n", &n.to_string())]), tk::DANGER)),
        None => {}
    }
    if pick.is_some_and(|n| n > 1) {
        right = right.push(badge(theme, dict.t(if upgrading { "craft.badge.pickUp" } else { "craft.badge.pick" }), tk::COPPER_2));
    }
    let (tier, tint) = if line.fractured { (format!("◆ T{}", line.tier), tk::EDGE) } else { (format!("T{}", line.tier), tk::COPPER_2) };
    let lang = mod_lang(view);
    let source = bench.item.mods.iter().find(|m| m.uid == line.uid).map(|m| &m.row);
    // A linha do item colado que não está nos dados: ocupa a vaga, mas não se sabe o tier nem a faixa.
    let unknown = source.is_some_and(craft_paste::is_unknown);
    // A faixa do tier ("Dano físico aumentado em (155—169)%") aparece com o mouse em cima do T.
    let range = source.map(|row| craft_bench::row_text(row, lang));
    let pill = tier_pill(theme, tier, tint);
    if unknown {
        let label = dict.t("plan.tagUnknown");
        right = right.push(badge(theme, if line.fractured { format!("◆ {label}") } else { label }, tk::MUTED));
    } else if !slot {
        right = right.push(match range {
            Some(range) => tooltip(pill, widgets::tip(theme, range, 320.0), tooltip::Position::Top).gap(theme.px(4.0)).into(),
            None => pill,
        });
    }
    // O texto e, embaixo, as tags do modificador, cada uma na cor dela, como na pool.
    let mut words = Column::new()
        .spacing(theme.px(2.0))
        .width(Length::Fill)
        .push(text(line.text.clone()).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink));
    if let Some(chips) = source.and_then(|row| tag_chips(theme, row, lang)) {
        words = words.push(chips);
    }
    let face = row![words, right].spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
    let padding = Padding::from([theme.px(6.0), theme.px(10.0)]);
    if pick.is_some() {
        // A linha é o botão: o clique aplica o material nela, e não no item inteiro.
        return button(face)
            .width(Length::Fill)
            .padding(padding)
            .on_press(Message::ApplyOn(line.uid))
            .style(|_, status| {
                let hot = Touch::of(status).lit();
                button::Style {
                    background: Some(Background::Color(if hot { tk::with_alpha(tk::EMBER, 0.08) } else { tk::PANEL_2 })),
                    text_color: tk::TEXT,
                    border: Border { color: if hot { tk::EMBER } else { tk::COPPER }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                }
            })
            .into();
    }
    container(face)
        .width(Length::Fill)
        .padding(padding)
        .style(move |_| container::Style {
            background: Some(if lit {
                tk::horizontal(&[(0.0, tk::with_alpha(tk::EMBER, 0.14)), (1.0, tk::with_alpha(tk::EMBER, 0.03))])
            } else {
                Background::Color(tk::PANEL_2)
            }),
            border: Border { color: if lit { tk::COPPER_DIM } else { Color::TRANSPARENT }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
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
    tooltip(face, widgets::tip(theme, label, 320.0), tooltip::Position::Top).into()
}

/// A faixa "na mão", embaixo do item: o material escolhido (ou a dica), o presságio, o "manter na mão", o soltar e,
/// por último, o aviso do resultado.
fn hand<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let side = theme.px(44.0);
    let held: Element<'a, Message> = match state.selected_material() {
        Some(mat) => {
            let icon = container(Row::new().extend(named_icon(view, &mat.name, theme.px(34.0))))
                .width(Length::Fixed(side))
                .height(Length::Fixed(side))
                .center_x(Length::Fixed(side))
                .center_y(Length::Fixed(side))
                .style(|_| container::Style {
                    background: Some(Background::Color(tk::with_alpha(tk::COPPER_GLOW, 0.12))),
                    border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                });
            let mut name = Row::new()
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center)
                .push(text(mat_name(view, &mat)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT));
            if let Some(price) = state.price_text(&mat.name, 1, dict, view) {
                name = name.push(note(theme, dict.tp("craft.each", &[("price", &price)]), tk::MUTED));
            }
            let words = column![
                text(tk::spaced(&dict.t("craft.inHand").to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER),
                name,
            ]
            .spacing(theme.px(1.0))
            .width(Length::Fill);
            row![icon, words, widgets::tool(theme, Icon::Hide, tk::TEXT_2, dict.t("craft.cancel"), Some(Message::Cancel))]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center)
                .into()
        }
        None => {
            let empty = container(Space::new().width(side).height(side)).style(|_| container::Style {
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            });
            let hint = if bench.unrevealed() {
                dict.t("craft.revealHint")
            } else if bench.forgemarks() {
                dict.t("craft.reforge.handHint")
            } else {
                dict.t("craft.hint.pick")
            };
            row![empty, container(line_text(theme, hint, tk::MUTED)).width(Length::Fill)]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center)
                .into()
        }
    };

    // Os presságios ativos ficam à vista aqui, cada um com o x para tirar, e o atalho para a aba continua no fim, para
    // pôr mais um (Greater + Dextral Exaltation, por exemplo). Com um material na mão, o presságio de outra moeda fica
    // apagado: continua ativo, esperando a moeda dele, como no jogo.
    let hand = state.selected_material();
    let mut extras = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
    for omen in state.omens() {
        let waiting = hand.as_ref().is_some_and(|mat| !omen.applies_to_mat(mat));
        let ink = if waiting { tk::TEXT_2 } else { tk::FORGE_TEXT };
        let face = Row::new()
            .spacing(theme.px(6.0))
            .align_y(iced::Alignment::Center)
            .extend(named_icon(view, omen.name, theme.px(22.0)))
            .push(text(shown(view, omen.name)).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(ink))
            .push(widgets::ghost_btn(theme, Icon::Hide, theme.px(12.0), iced::Size::new(theme.px(26.0), theme.px(26.0)), ink, Some(Message::ClearOmen(omen.id))));
        extras = extras.push(
            container(face)
                .padding(Padding { top: theme.px(2.0), right: theme.px(2.0), bottom: theme.px(2.0), left: theme.px(8.0) })
                .style(move |_| container::Style {
                    background: if waiting { None } else { Some(tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)) },
                    border: Border { color: if waiting { tk::COPPER_DIM } else { tk::COPPER }, width: 1.0, radius: Radius::new(999.0) },
                    ..Default::default()
                }),
        );
    }
    extras = extras.push(
        button(
            row![widgets::glyph(theme, Icon::Plus, theme.px(12.0), tk::TEXT_2), text(dict.t("craft.omenSlot")).font(tk::body_font()).size(theme.fs(Fs::Xs))]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
        )
        .padding(Padding::from([theme.px(5.0), theme.px(12.0)]))
        .on_press(Message::Tab(gde_core::craft::bench::MatTab::Omens))
        .style(|_, status| {
            let lit = Touch::of(status).lit();
            button::Style {
                background: None,
                text_color: if lit { tk::EMBER } else { tk::TEXT_2 },
                border: Border { color: if lit { tk::COPPER } else { tk::COPPER_DIM }, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            }
        }),
    );
    if state.selected.is_some() {
        extras = extras.push(Space::new().width(theme.px(8.0)));
        extras = extras.push(widgets::check(theme, dict.t("craft.keepShort"), state.keep, false, tk::TEXT_2, Message::Keep(!state.keep)));
    }
    // Com três presságios e o "manter" a linha não cabe: quebra para baixo.
    let extras = extras.wrap().vertical_spacing(theme.px(6.0));

    // O resultado do último material, ou como se usa a bancada.
    let (said, color) = match &state.toast {
        // O aviso inteiro (a Alquimia lista os quatro modificadores) empurraria o item para fora: o resto está no
        // item aceso e no Histórico.
        Some(toast) => (widgets::ellipsis(&toast.text, 120), if toast.ok { tk::OK } else { tk::DANGER }),
        None => (dict.t("craft.keys.port"), tk::MUTED),
    };
    let mut parts = Column::new().spacing(theme.px(8.0)).push(held).push(extras).push(note(theme, said, color));
    parts = parts.width(Length::Fill);
    container(parts)
        .width(Length::Fill)
        .padding(Padding { top: theme.px(10.0), right: theme.px(14.0), bottom: theme.px(10.0), left: theme.px(14.0) })
        .style(|_| container::Style { background: Some(Background::Color(tk::BG_2)), ..Default::default() })
        .into()
}

/// A revelação, dentro do cartão: as opções sorteadas, o rerrolar do presságio e o fechar.
fn reveal<'a>(
    state: &'a State,
    bench: &Bench,
    revealing: &'a super::Revealing,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'_>,
) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let title = Row::new()
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center)
        .extend(named_icon(view, "Preserved Jawbone", theme.px(28.0)))
        .push(text(dict.t("craft.reveal.title")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).width(Length::Fill))
        .push(widgets::tool(theme, Icon::Hide, tk::TEXT_2, dict.t("craft.reveal.close"), Some(Message::CloseReveal)));
    let mut body = Column::new()
        .spacing(theme.px(8.0))
        .push(title)
        .push(note(theme, dict.tp("craft.reveal.hint", &[("n", &revealing.options.len().to_string())]), tk::MUTED));
    for (index, option) in revealing.options.iter().enumerate() {
        // Exclusivo de lorde ou Otherworldly ganha o selo; o comum mostra o tier, como no cartão.
        let origin: Element<'a, Message> = match bench.reveal_origin(option) {
            RevealOrigin::Lord(lord) => badge(theme, lord, tk::COPPER_2),
            RevealOrigin::Otherworldly => badge(theme, dict.t("craft.badge.otherworldly"), tk::COPPER_2),
            RevealOrigin::Regular(tier) => tier_pill(theme, format!("T{tier}"), tk::COPPER_2),
        };
        body = body.push(
            button(
                row![text(craft_bench::row_text(option, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).width(Length::Fill), origin]
                    .spacing(theme.px(10.0))
                    .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(9.0), theme.px(12.0)]))
            .on_press(Message::RevealPick(index))
            .style(|_, status| {
                let lit = Touch::of(status).lit();
                button::Style {
                    background: Some(Background::Color(if lit { tk::with_alpha(tk::EMBER, 0.08) } else { tk::PANEL_2 })),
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
    if state.echoes() && !revealing.rerolled {
        let label = dict.tp("craft.reveal.reroll", &[("name", &shown(view, "Omen of Abyssal Echoes"))]);
        body = body.push(widgets::small_btn(theme, label, Message::Reroll, false));
    }
    container(body)
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::with_alpha(tk::COPPER, 0.14), tk::with_alpha(tk::COPPER, 0.04))),
            border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}
