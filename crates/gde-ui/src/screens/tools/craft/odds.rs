//! O painel "Chances": com um material na mão (e o presságio), as famílias que podem sair, da mais provável
//! para a menos, a chance no melhor tier, e a conta dos alvos que o jogador marcou com a estrela.
//!
//! A conta é do `gde_core::craft_odds` (a mesma regra do simulador) e é feita quando a escolha muda, não a cada
//! desenho: a Alquimia roda 4.000 sorteios.

use iced::widget::{column, container, row, text, Column, Row};
use iced::{Element, Length, Padding};

use gde_core::craft::{self, Side};
use gde_core::craft_bench::{self, Bench};
use gde_core::craft_odds::{FamilyOdds, TRIALS};
use gde_core::{Dictionary, GameView};

use super::{badge, mod_lang, note, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quantas famílias o painel mostra. As outras continuam na pool, com a estrela.
const SHOWN: usize = 10;

/// A estrela que marca (ou desmarca) uma família como alvo.
pub(super) fn star<'a>(theme: Theme, dict: Dictionary, fam: &str, on: bool) -> Element<'a, Message> {
    let (icon, tint) = if on { (Icon::StarFull, tk::EMBER) } else { (Icon::Star, tk::MUTED) };
    widgets::tool(theme, icon, tint, dict.t("craft.odds.target"), Some(Message::Target(fam.to_owned())))
}

pub(super) fn view<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Option<Element<'a, Message>> {
    let mat = state.selected.as_deref().and_then(|id| bench.materials.find(id))?;
    let blocked = craft::why_not(&bench.item, &bench.data, mat, state.omen()).is_some();
    let Some((odds, each)) = &state.odds else {
        // Sem conta: o material não serve agora (o detalhe já diz por quê) ou não sorteia nada.
        return (!blocked).then(|| box_of(theme, column![widgets::eyebrow(theme, &dict.t("craft.odds.title")), note(theme, dict.t("craft.odds.none"), tk::MUTED)].spacing(theme.px(6.0))));
    };
    let lang = view.lang;
    let mut head = Row::new()
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center)
        .push(container(widgets::eyebrow(theme, &dict.t("craft.odds.title"))).width(Length::Fill));
    head = head.push(if odds.exact {
        badge(theme, dict.t("craft.odds.exact"), tk::OK)
    } else {
        badge(theme, dict.tp("craft.odds.estimate", &[("n", &TRIALS.to_string())]), tk::WARN)
    });
    let mut body = Column::new().spacing(theme.px(6.0)).push(head);
    for family in odds.families.iter().take(SHOWN) {
        body = body.push(family_row(state, theme, dict, view, family));
    }
    if odds.families.len() > SHOWN {
        body = body.push(note(theme, dict.tp("craft.odds.more", &[("n", &(odds.families.len() - SHOWN).to_string())]), tk::MUTED));
    }
    body = body.push(widgets::hairline(tk::LINE));
    if state.targets.is_empty() {
        body = body.push(note(theme, dict.t("craft.odds.targetHint"), tk::MUTED));
    } else {
        let sums = craft_bench::target_odds(*each);
        body = body.push(
            row![
                text(dict.tp("craft.odds.any", &[("p", &craft_bench::pct(sums.each, lang))])).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).width(Length::Fill),
                widgets::link(theme, dict.t("craft.odds.clear"), Message::ClearTargets),
            ]
            .align_y(iced::Alignment::Center),
        );
        match sums.tries {
            Some(tries) => {
                let tries = craft_bench::number(tries, if tries < 10.0 { 1 } else { 0 }, lang);
                body = body.push(note(theme, dict.tp("craft.odds.tries", &[("n", &tries)]), tk::TEXT_2));
                let within = sums
                    .within
                    .iter()
                    .map(|(n, p)| dict.tp("craft.odds.within", &[("n", &n.to_string()), ("p", &craft_bench::pct(*p, lang))]))
                    .collect::<Vec<_>>()
                    .join(" · ");
                body = body.push(note(theme, within, tk::TEXT_2));
            }
            None => body = body.push(note(theme, dict.t("craft.odds.never"), tk::DANGER)),
        }
    }
    Some(box_of(theme, body))
}

fn family_row<'a>(state: &State, theme: Theme, dict: Dictionary, view: GameView<'_>, family: &FamilyOdds) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let side = dict.t(if family.gen == Side::Prefix { "craft.prefixes" } else { "craft.suffixes" });
    let top = dict.tp(
        "craft.odds.best",
        &[("t", &family.best_tier.to_string()), ("p", &craft_bench::pct(family.top, view.lang))],
    );
    row![
        star(theme, dict, &family.fam, state.targets.contains(&family.fam)),
        column![
            text(craft::generic_text(&family.best, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT),
            text(format!("{side} · {top}")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        ]
        .width(Length::Fill),
        text(craft_bench::pct(family.chance, view.lang)).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_2),
    ]
    .spacing(theme.px(6.0))
    .align_y(iced::Alignment::Center)
    .into()
}

fn box_of<'a>(theme: Theme, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(10.0), theme.px(12.0)]))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::with_alpha(tk::FORGE_BOTTOM, 0.25))),
            border: iced::Border { color: tk::COPPER_DIM, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}
