//! A coluna dos materiais: as abas, a grade (um botão por material, com os níveis no detalhe), o presságio e
//! o que cada um faz. O que não serve para o item agora fica apagado, com o motivo no detalhe.

use iced::widget::{column, mouse_area, row, text, Column, Row};
use iced::{Element, Length};

use gde_core::craft::{self, Action, MatTier, Material, Omen, OMENS};
use gde_core::craft_bench::{self, Bench, MatGroup, MatTab};
use gde_core::{Dictionary, GameView};

use super::{icon_chip_btn, mat_icon, mod_lang, named_icon, note, panel, panel_title, shown, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Por que este material não serve agora, já traduzido. `None` = serve.
fn blocked(bench: &Bench, dict: Dictionary, mat: &Material) -> Option<String> {
    craft::why_not(&bench.item, &bench.data, mat, None).map(|err| {
        let n = err.n.map(|n| n.to_string()).unwrap_or_default();
        dict.tp(err.key, &[("n", &n)])
    })
}

/// A chave do nome de um nível de material.
const fn tier_key(tier: MatTier) -> &'static str {
    match tier {
        MatTier::Lesser => "craft.tierName.lesser",
        MatTier::Normal => "craft.tierName.normal",
        MatTier::Greater => "craft.tierName.greater",
        MatTier::Perfect => "craft.tierName.perfect",
        MatTier::Corrupted | MatTier::Alloy => "craft.tierName.corrupted",
    }
}

/// O nome do tipo de um grupo (sem o nível), no idioma do jogo.
fn type_name(view: GameView<'_>, mat: &Material) -> String {
    match mat.action {
        Action::Desecrate => String::new(),
        // O nome sem Lesser/Greater/Perfect: vale para as essências, as runas e as moedas.
        _ => shown(view, &craft::essence_type(&mat.name)),
    }
}

/// O nome do nível de um material, no idioma do jogo.
fn tier_label(view: GameView<'_>, dict: Dictionary, mat: &Material) -> String {
    if mat.action == Action::Desecrate {
        // Os ossos: a primeira palavra (Gnawed, Preserved, Ancient...).
        return shown(view, &mat.name).split_whitespace().next().unwrap_or_default().to_owned();
    }
    let label = craft_bench::tier_label(&shown(view, &mat.name), &type_name(view, mat));
    if label.is_empty() { dict.t(tier_key(mat.tier)) } else { label }
}

/// O que o material faz.
fn desc(dict: Dictionary, view: GameView<'_>, mat: &Material) -> String {
    let lang = mod_lang(view);
    match mat.action {
        Action::Essence => {
            let key = match mat.tier {
                MatTier::Alloy => "craft.desc.alloy",
                MatTier::Perfect | MatTier::Corrupted => "craft.desc.essencePerfect",
                _ => "craft.desc.essence",
            };
            let row = mat.row.as_ref().map(|row| craft_bench::row_text(row, lang)).unwrap_or_default();
            format!("{} {row}", dict.t(key)).trim().to_owned()
        }
        Action::Desecrate => {
            let mut text = dict.t(if mat.altered { "craft.desc.altered" } else { "craft.desc.desecrate" });
            if let Some(max) = mat.max_ilvl {
                text = format!("{text} {}", dict.tp("craft.maxIlvl", &[("n", &max.to_string())]));
            }
            text
        }
        Action::Flux => dict.t(&format!("craft.desc.{}", mat.id.replace(':', "."))),
        Action::Socket => {
            let effect = mat
                .socket
                .as_ref()
                .map(|s| if lang == craft::ModLang::Pt && !s.pt.is_empty() { s.pt.clone() } else { s.en.clone() })
                .unwrap_or_default();
            format!("{} {effect}", dict.t("craft.desc.socket"))
        }
        Action::Transmute => dict.t("craft.desc.transmute"),
        Action::Augment => dict.t("craft.desc.augment"),
        Action::Regal => dict.t("craft.desc.regal"),
        Action::Alchemy => dict.t("craft.desc.alchemy"),
        Action::Chaos => dict.t("craft.desc.chaos"),
        Action::Exalt => dict.t("craft.desc.exalt"),
        Action::Annul => dict.t("craft.desc.annul"),
        Action::Divine => dict.t("craft.desc.divine"),
        Action::Fracture => dict.t("craft.desc.fracture"),
    }
}

/// O que o presságio muda.
fn omen_desc(dict: Dictionary, omen: &Omen) -> String {
    let effect = format!("{:?}", omen.effect).to_lowercase();
    dict.tp("craft.desc.omen", &[("effect", &dict.t(&format!("craft.omenFx.{effect}")))])
}

pub(super) fn view<'a>(state: &'a State, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let chip_icon = theme.px(20.0);
    let tabs = bench.materials.tabs().into_iter().fold(Row::new().spacing(theme.px(6.0)), |line, tab| {
        let icon = mat_icon(view, bench.materials.tab_icon_names(tab), chip_icon, false);
        line.push(icon_chip_btn(theme, icon, dict.t(tab.label_key()), state.tab == tab, false, Some(Message::Tab(tab))))
    });
    let mut body = Column::new().spacing(theme.px(12.0)).push(tabs.wrap().vertical_spacing(theme.px(6.0)));

    if state.tab == MatTab::Omens {
        let grid = OMENS.iter().fold(Row::new().spacing(theme.px(6.0)), |grid, omen| {
            let icon = mat_icon(view, [omen.name], chip_icon, false);
            grid.push(icon_chip_btn(theme, icon, shown(view, omen.name), state.omen == Some(omen.id), false, Some(Message::Omen(omen.id))))
        });
        body = body.push(grid.wrap().vertical_spacing(theme.px(6.0))).push(widgets::hairline(tk::LINE));
        body = body.push(widgets::eyebrow(theme, &dict.t("craft.omenActive")));
        match state.omen() {
            Some(omen) => {
                body = body
                    .push(
                        row![
                            Row::new().extend(mat_icon(view, [omen.name], theme.px(28.0), false)),
                            text(shown(view, omen.name)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).width(Length::Fill),
                            widgets::tool(theme, Icon::Hide, tk::MUTED, dict.t("craft.omenClear"), Some(Message::ClearOmen)),
                        ]
                        .spacing(theme.px(8.0))
                        .align_y(iced::Alignment::Center),
                    )
                    .push(note(theme, omen_desc(dict, omen), tk::TEXT_2));
            }
            None => body = body.push(note(theme, dict.t("craft.omenNone"), tk::MUTED)),
        }
        return panel(theme, panel_title(theme, dict.t("craft.materials")), body);
    }

    let groups = bench.materials.groups(state.tab);
    let selected = state.selected.as_deref();
    let grid = groups.iter().fold(Row::new().spacing(theme.px(6.0)), |grid, group| grid.push(group_button(bench, theme, dict, view, group, selected)));
    body = body.push(grid.wrap().vertical_spacing(theme.px(6.0))).push(widgets::hairline(tk::LINE));
    body = body.push(detail(state, bench, theme, dict, view));
    body = body.push(widgets::check(theme, dict.t("craft.keep"), state.keep, false, tk::TEXT_2, Message::Keep(!state.keep)));
    panel(theme, panel_title(theme, dict.t("craft.materials")), body)
}

fn group_button<'a>(
    bench: &Bench,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'_>,
    group: &MatGroup,
    selected: Option<&str>,
) -> Element<'a, Message> {
    let Some(main) = group.main() else { return text("").into() };
    let label = match main.action {
        // Os ossos são um botão só: o nome do tipo de osso.
        Action::Desecrate => dict.t("craft.tab.desecrate"),
        _ => widgets::ellipsis(&shown(view, &craft::essence_type(&main.name)), 30),
    };
    let on = selected.is_some_and(|id| group.list.iter().any(|m| m.id == id));
    let dim = group.list.iter().all(|m| blocked(bench, dict, m).is_some());
    let icon = mat_icon(view, group.icon_names(), theme.px(20.0), dim);
    let button = icon_chip_btn(theme, icon, label, on, dim, Some(Message::PickGroup(group.key.clone())));
    mouse_area(button).on_enter(Message::Hover(Some(main.id.clone()))).on_exit(Message::Hover(None)).into()
}

/// O detalhe do material escolhido (ou do que está sob o mouse): o que faz, os níveis e o motivo de não servir.
fn detail<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let current = state.selected.as_deref().or(state.hover.as_deref()).and_then(|id| bench.materials.find(id)).cloned();
    let mut detail = Column::new().spacing(theme.px(6.0));
    match current {
        Some(mat) => {
            let title = Row::new()
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center)
                .extend(named_icon(view, &mat.name, theme.px(32.0)))
                .push(text(shown(view, &mat.name)).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE));
            detail = detail
                .push(title)
                .push(note(theme, desc(dict, view, &mat), tk::TEXT_2));
            if mat.min_lvl > 0 {
                detail = detail.push(note(theme, dict.tp("craft.minLvl", &[("n", &mat.min_lvl.to_string())]), tk::MUTED));
            }
            let price = state.price_text(&mat.name, 1, dict, view).unwrap_or_else(|| dict.t("craft.noPrice"));
            detail = detail.push(note(theme, price, tk::MUTED));
            if let Some(why) = blocked(bench, dict, &mat) {
                detail = detail.push(note(theme, dict.tp("craft.blocked", &[("why", &why)]), tk::DANGER));
            }
            if let Some(group) = bench.materials.group_of(state.tab, &mat.id).filter(|g| g.list.len() > 1) {
                let tiers = group.list.iter().fold(Row::new().spacing(theme.px(6.0)), |line, tier| {
                    let dim = blocked(bench, dict, tier).is_some();
                    let icon = mat_icon(view, [tier.name.as_str()], theme.px(20.0), dim);
                    line.push(icon_chip_btn(theme, icon, tier_label(view, dict, tier), tier.id == mat.id, dim, Some(Message::Pick(tier.id.clone()))))
                });
                detail = detail.push(tiers.wrap().vertical_spacing(theme.px(6.0)));
            }
            if state.tab == MatTab::Desecrate && bench.unrevealed() {
                detail = detail.push(note(theme, dict.t("craft.revealHint"), tk::COPPER_2));
            }
        }
        None => detail = detail.push(note(theme, dict.t("craft.hint.pick"), tk::MUTED)),
    }
    if let Some(omen) = state.omen() {
        detail = detail.push(note(theme, format!("{}: {}", dict.t("craft.omenActive"), shown(view, omen.name)), tk::COPPER_2));
    }
    column![detail].into()
}
