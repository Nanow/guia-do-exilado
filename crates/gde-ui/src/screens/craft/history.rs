//! A aba "Histórico" da coluna da direita: cada passo, do mais novo para o mais velho, com o material e o que ele
//! fez no item (o que entrou, o que saiu, os valores rerrolados, a raridade nova).
//!
//! O histórico guarda o item de **antes** de cada passo; o que o passo fez sai da comparação com o passo seguinte
//! (ou com o item de agora, no último).

use iced::widget::{column, container, text, Column, Row};
use iced::{Element, Length, Padding};

use gde_core::craft::{self, CraftItem, CraftMod, Rarity};
use gde_core::craft::bench::{Bench, Step};
use gde_core::{Dictionary, GameView};

use super::{line_text, mod_lang, named_icon, note, shown, Message};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets;

const fn rarity_key(rarity: Rarity) -> &'static str {
    match rarity {
        Rarity::Normal => "rarity.normal",
        Rarity::Magic => "rarity.magic",
        Rarity::Rare => "rarity.rare",
    }
}

pub(super) fn view<'a>(bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    if bench.history.is_empty() {
        return container(line_text(theme, dict.t("craft.noHistory"), tk::MUTED))
            .width(Length::Fill)
            .center_x(Length::Fill)
            .padding(Padding::from([theme.px(40.0), 0.0]))
            .into();
    }
    let mut list = Column::new().spacing(theme.px(2.0));
    let steps = bench.history.len();
    for index in (0..steps).rev() {
        let step = &bench.history[index];
        let after = bench.history.get(index + 1).map_or(&bench.item, |next| &next.item);
        list = list.push(entry(step, after, index + 1, index + 1 == steps, theme, dict, view));
    }
    column![list, note(theme, dict.t("craft.historyUndo"), tk::MUTED)].spacing(theme.px(10.0)).into()
}

/// Uma linha: o número do passo, o ícone, o material e o que mudou.
fn entry<'a>(step: &Step, after: &CraftItem, n: usize, last: bool, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let name = match step.label.as_str() {
        "unsocket" => dict.t("craft.hist.unsocket"),
        "reveal" => dict.t("craft.reveal.title"),
        "manual" => dict.t("craft.hist.manual"),
        "reforge" => dict.t("craft.hist.reforge"),
        material => shown(view, material),
    };
    let what = changes(&step.item, after, dict, view);
    let words = Column::new()
        .spacing(theme.px(1.0))
        .width(Length::Fill)
        .push(text(name).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT))
        .extend(what.into_iter().map(|line| note(theme, line, tk::MUTED)));
    let face = Row::new()
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center)
        .push(text(n.to_string()).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).width(Length::Fixed(theme.px(22.0))))
        .extend(named_icon(view, &step.label, theme.px(28.0)))
        .push(words);
    let line = container(face).width(Length::Fill).padding(Padding::from([theme.px(8.0), theme.px(8.0)]));
    let line = if last {
        line.style(|_| iced::widget::container::Style {
            background: Some(iced::Background::Color(tk::PANEL_2)),
            border: iced::Border { radius: iced::border::Radius::new(tk::RADIUS_SM), ..Default::default() },
            ..Default::default()
        })
    } else {
        line
    };
    column![line, widgets::hairline(tk::LINE)].into()
}

/// O que mudou de um item para o outro, já em texto.
fn changes(before: &CraftItem, after: &CraftItem, dict: Dictionary, view: GameView<'_>) -> Vec<String> {
    let lang = mod_lang(view);
    let mut out = Vec::new();
    if before.rarity != after.rarity {
        out.push(view.term(rarity_key(after.rarity)).to_owned());
    }
    for m in after.mods.iter().filter(|m| !before.mods.iter().any(|b| b.uid == m.uid)) {
        out.push(if m.unrevealed { dict.t("craft.addedUnrevealed") } else { dict.tp("craft.added", &[("mod", &craft::mod_text(m, lang))]) });
    }
    for m in before.mods.iter().filter(|m| !after.mods.iter().any(|a| a.uid == m.uid)) {
        // O profanado revelado sai como "não revelado" e entra com o texto, e a vaga da marca de Forgemark vira o
        // fraturado na reforja: só a entrada interessa.
        if !m.unrevealed && !craft::is_mark_slot(m) {
            out.push(dict.tp("craft.removed", &[("mod", &craft::mod_text(m, lang))]));
        }
    }
    let same_mods = before.mods.len() == after.mods.len() && before.mods.iter().all(|b| after.mods.iter().any(|a| a.uid == b.uid));
    // A marca de subir tier fica no próprio modificador: os mesmos uids, e nada rolado de novo.
    let marked: Vec<&CraftMod> = after
        .mods
        .iter()
        .filter(|a| a.forgemark.is_some() && before.mods.iter().any(|b| b.uid == a.uid && b.forgemark.is_none()))
        .collect();
    for m in &marked {
        out.push(dict.tp("craft.markedUp", &[("mod", &craft::mod_text(m, lang))]));
    }
    if same_mods && marked.is_empty() && before.mods != after.mods {
        let fractured = after.mods.iter().any(|a| a.fractured && before.mods.iter().any(|b| b.uid == a.uid && !b.fractured));
        out.push(dict.t(if fractured { "craft.fracturedMsg" } else { "craft.rerolled" }));
    }
    if before.socketed != after.socketed {
        let lang_pt = lang == craft::ModLang::Pt;
        for rune in after.socketed.iter().filter(|r| !before.socketed.contains(r)) {
            out.push(if lang_pt && !rune.pt.is_empty() { rune.pt.clone() } else { rune.en.clone() });
        }
        for rune in before.socketed.iter().filter(|r| !after.socketed.contains(r)) {
            out.push(dict.tp("craft.hist.out", &[("name", &shown(view, &rune.name.en))]));
        }
    }
    out
}
