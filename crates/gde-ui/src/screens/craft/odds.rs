//! A aba "Chances" da coluna da direita: com um material na mão (e o presságio), a conta dos alvos que o jogador
//! marcou com a estrela, em destaque, e os tipos de modificador que podem sair (`craft::mod_type`), do mais provável
//! para o menos, com a chance no melhor tier.
//!
//! A conta é do `gde_core::craft::odds` (a mesma regra do simulador) e é feita quando a escolha muda, não a cada
//! desenho: a Alquimia roda 4.000 sorteios.

use iced::border::Radius;
use iced::widget::{column, container, row, text, Column, Row, Space};
use iced::{Background, Border, Element, Length, Padding};

use gde_core::craft::{self, Side};
use gde_core::craft::bench::{self as craft_bench, Bench};
use gde_core::craft::odds::{FamilyOdds, TRIALS};
use gde_core::{Dictionary, GameView};

use super::{badge, line_text, mod_lang, note, shown, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quantos tipos a aba mostra. Os outros continuam na pool, com a estrela.
const SHOWN: usize = 12;

/// A estrela que marca (ou desmarca) um tipo de modificador como alvo.
pub(super) fn star<'a>(theme: Theme, dict: Dictionary, key: &str, on: bool) -> Element<'a, Message> {
    let (icon, tint) = if on { (Icon::StarFull, tk::EMBER) } else { (Icon::Star, tk::MUTED) };
    widgets::tool(theme, icon, tint, dict.t("craft.odds.target"), Some(Message::Target(key.to_owned())))
}

pub(super) fn view<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let Some(mat) = state.selected.as_deref().and_then(|id| bench.materials.find(id)) else {
        return empty(theme, dict);
    };
    let name = shown(view, &mat.name);
    if state.counting() {
        // O sorteio repetido está fora da interface (~0,1 s): nada da escolha de antes fica na tela.
        return column![line_text(theme, dict.tp("craft.odds.on", &[("name", &name)]), tk::TEXT_2), note(theme, dict.t("craft.odds.counting"), tk::MUTED)]
            .spacing(theme.px(8.0))
            .into();
    }
    let Some((odds, each)) = &state.odds else {
        // Sem conta: o material não serve agora ou não tira modificador novo (Divine, Annulment, fluxo).
        let why = craft::why_not(&bench.item, &bench.data, mat, &state.omens()).map(|err| {
            let n = err.n.map(|n| n.to_string()).unwrap_or_default();
            dict.tp("craft.blocked", &[("why", &dict.tp(err.key, &[("n", &n)]))])
        });
        let (said, color) = match why {
            Some(why) => (why, tk::DANGER),
            None => (dict.t("craft.odds.none"), tk::MUTED),
        };
        return column![line_text(theme, dict.tp("craft.odds.on", &[("name", &name)]), tk::TEXT_2), note(theme, said, color)]
            .spacing(theme.px(8.0))
            .into();
    };
    let lang = view.lang;
    let seal = if odds.exact {
        badge(theme, dict.t("craft.odds.exact"), tk::OK)
    } else {
        badge(theme, dict.tp("craft.odds.estimate", &[("n", &TRIALS.to_string())]), tk::WARN)
    };
    let mut body = Column::new().spacing(theme.px(10.0)).push(
        row![container(line_text(theme, dict.tp("craft.odds.on", &[("name", &name)]), tk::TEXT_2)).width(Length::Fill), seal]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center),
    );
    body = body.push(if state.targets.is_empty() { hint(theme, dict) } else { targets(state, theme, dict, lang, *each) });

    let top = odds.families.iter().map(|f| f.chance).fold(0.0_f64, f64::max);
    let mut list = Column::new();
    for family in odds.families.iter().take(SHOWN) {
        list = list.push(family_row(state, theme, dict, view, family, top));
    }
    body = body.push(list);
    if odds.families.len() > SHOWN {
        body = body.push(note(theme, dict.tp("craft.odds.more", &[("n", &(odds.families.len() - SHOWN).to_string())]), tk::MUTED));
    }
    body.into()
}

/// Sem material na mão: o que esta aba vai mostrar.
fn empty<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    container(
        column![
            widgets::glyph(theme, Icon::Star, theme.px(36.0), tk::COPPER_DIM),
            text(dict.t("craft.hint.pick")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT_2).align_x(iced::alignment::Horizontal::Center),
            text(dict.t("craft.odds.empty")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).align_x(iced::alignment::Horizontal::Center),
        ]
        .spacing(theme.px(10.0))
        .align_x(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(40.0), theme.px(12.0)]))
    .center_x(Length::Fill)
    .into()
}

/// Sem alvo marcado: como marcar.
fn hint<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    container(note(theme, dict.t("craft.odds.targetHint"), tk::TEXT_2))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(9.0), theme.px(12.0)]))
        .style(|_| container::Style {
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// A caixa dos alvos: a chance de pelo menos um sair por uso, em destaque, os usos em média e a chance em 5, 10 e
/// 20 usos.
fn targets<'a>(state: &State, theme: Theme, dict: Dictionary, lang: gde_core::UiLang, each: f64) -> Element<'a, Message> {
    let n = state.targets.len();
    let label = if n == 1 { dict.t("craft.odds.oneTarget") } else { dict.tp("craft.odds.targets", &[("n", &n.to_string())]) };
    let sums = craft_bench::target_odds(each);
    let mut body = Column::new().spacing(theme.px(6.0)).push(
        row![
            container(text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER)).width(Length::Fill),
            widgets::link(theme, dict.t("craft.odds.clear"), Message::ClearTargets),
        ]
        .align_y(iced::Alignment::Center),
    );
    match sums.tries {
        Some(tries) => {
            body = body.push(
                row![
                    text(craft_bench::pct(sums.each.max(0.0), lang)).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::COPPER_2),
                    line_text(theme, dict.t("craft.odds.perUse"), tk::TEXT_2),
                ]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
            );
            let tries = craft_bench::number(tries, if tries < 10.0 { 1 } else { 0 }, lang);
            body = body.push(note(theme, dict.tp("craft.odds.tries", &[("n", &tries)]), tk::MUTED));
            let meters = sums.within.iter().fold(Row::new().spacing(theme.px(12.0)), |line, (uses, p)| {
                let pct = (p * 100.0).round().clamp(0.0, 100.0) as u32;
                line.push(
                    column![
                        note(theme, dict.tp("craft.odds.inUses", &[("n", &uses.to_string())]), tk::MUTED),
                        crate::screens::tools::bar(theme, pct, tk::COPPER_2),
                        line_text(theme, craft_bench::pct(*p, lang), tk::TEXT),
                    ]
                    .spacing(theme.px(4.0))
                    .width(Length::FillPortion(1)),
                )
            });
            body = body.push(container(meters).padding(Padding { top: theme.px(4.0), ..Padding::ZERO }));
        }
        None => body = body.push(note(theme, dict.t("craft.odds.never"), tk::DANGER)),
    }
    container(body)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

fn family_row<'a>(state: &State, theme: Theme, dict: Dictionary, view: GameView<'_>, family: &FamilyOdds, top: f64) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let on = state.targets.contains(&family.key);
    let side = dict.t(if family.gen == Side::Prefix { "craft.prefixes" } else { "craft.suffixes" });
    let best = dict.tp("craft.odds.best", &[("t", &family.best_tier.to_string()), ("p", &craft_bench::pct(family.top, view.lang))]);
    let share = if top > 0.0 { (family.chance / top * 100.0).round().clamp(0.0, 100.0) as u16 } else { 0 };
    let words = column![
        text(craft::generic_text(&family.best, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(if on { tk::NAV_ACTIVE } else { tk::TEXT }),
        note(theme, format!("{side} · {best}"), tk::MUTED),
        thin_bar(theme, share, on),
    ]
    .spacing(theme.px(3.0))
    .width(Length::Fill);
    let pct = text(craft_bench::pct(family.chance, view.lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(if on { tk::COPPER_2 } else { tk::TEXT_2 });
    column![
        row![star(theme, dict, &family.key, on), words, pct].spacing(theme.px(8.0)).align_y(iced::Alignment::Center),
        widgets::hairline(tk::LINE),
    ]
    .spacing(theme.px(6.0))
    .padding(Padding { top: theme.px(6.0), ..Padding::ZERO })
    .into()
}

/// A barrinha embaixo de cada família: o tamanho da chance perto da mais provável.
fn thin_bar<'a>(theme: Theme, share: u16, on: bool) -> Element<'a, Message> {
    let fill = if on { tk::COPPER } else { tk::LINE_2 };
    let mut line = Row::new();
    if share > 0 {
        line = line.push(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::FillPortion(share))
                .style(move |_| container::Style { background: Some(Background::Color(fill)), ..Default::default() }),
        );
    }
    if share < 100 {
        line = line.push(Space::new().width(Length::FillPortion(100 - share)));
    }
    container(line)
        .height(Length::Fixed(theme.px(3.0)))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::LINE)),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}
