//! A aba "Pool" da coluna da direita: a chance de cada tipo de modificador na próxima adição, com o material escolhido, e as
//! listas de origem (o que só sai por profanação, por essência, por liga, e as outras fontes da classe).

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, tooltip, Column, Row, Space};
use iced::{Background, Border, Element, Length, Padding};

use gde_core::craft::{self, PoolGroup, Side};
use gde_core::craft::bench::{self as craft_bench, Bench, MatTab, OriginRow, SideFilter};
use gde_core::{Dictionary, GameView};

use super::{badge, chip_btn, icon_chip_btn, mat_icon, mat_name, mod_lang, note, shown, Message, Origin, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Touch};

fn side_name(dict: Dictionary, side: Side) -> String {
    dict.t(if side == Side::Prefix { "craft.prefixes" } else { "craft.suffixes" })
}

fn side_head<'a>(theme: Theme, dict: Dictionary, side: Side) -> Element<'a, Message> {
    widgets::eyebrow(theme, &dict.t(if side == Side::Prefix { "craft.prefixHead" } else { "craft.suffixHead" }))
}

/// As listas de origem que a classe tem. O jewel não tem a de essências, e só ele tem a de emoções.
pub(super) fn origins(bench: &Bench) -> Vec<(Origin, &'static str)> {
    let mut origins = vec![(Origin::Base, "craft.origin.base"), (Origin::Desecrated, "craft.origin.desecrated")];
    if !bench.materials.essences.is_empty() {
        origins.push((Origin::Essence, "craft.origin.essence"));
    }
    if !bench.materials.emotions.is_empty() {
        origins.push((Origin::Emotion, "craft.origin.emotion"));
    }
    if !bench.materials.alloys.is_empty() {
        origins.push((Origin::Alloy, "craft.origin.alloy"));
    }
    if !craft_bench::other_list(&bench.data, "", craft::ModLang::En).is_empty() {
        origins.push((Origin::Other, "craft.origin.other"));
    }
    origins
}

pub(super) fn view<'a>(state: &'a State, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let origins = origins(bench);
    let tabs = origins.iter().fold(Row::new().spacing(theme.px(6.0)), |line, (origin, key)| {
        // O ícone de quem dá aquela origem: um osso, uma essência, uma liga (os mesmos das abas de material).
        let tab = match origin {
            Origin::Desecrated => Some(MatTab::Desecrate),
            Origin::Essence => Some(MatTab::Essences),
            Origin::Emotion => Some(MatTab::Emotions),
            Origin::Alloy => Some(MatTab::Alloys),
            Origin::Base | Origin::Other => None,
        };
        let icon = tab.and_then(|tab| mat_icon(view, bench.materials.tab_icon_names(tab), theme.px(20.0), false));
        line.push(icon_chip_btn(theme, icon, dict.t(key), state.origin == *origin, false, Some(Message::Origin(*origin))))
    });
    let sides = [(SideFilter::All, "craft.all"), (SideFilter::Prefix, "craft.prefixes"), (SideFilter::Suffix, "craft.suffixes")]
        .iter()
        .fold(Row::new().spacing(theme.px(6.0)), |line, (side, key)| {
            line.push(chip_btn(theme, dict.t(key), state.side == *side, false, Some(Message::Side(*side))))
        });

    let mut body = Column::new().spacing(theme.px(10.0));
    body = body
        .push(tabs.wrap().vertical_spacing(theme.px(6.0)))
        .push(widgets::search_field(theme, &dict.t("craft.search"), &state.query, Message::Query));

    let list: Element<'a, Message> = match state.origin {
        Origin::Base => {
            // A guardada ([`State::refresh_pool`]); sem ela (não deveria faltar com a aba à vista), feita agora.
            let made;
            let (groups, total) = match state.pool_now() {
                Some(kept) => kept,
                None => {
                    let mat = state.selected.as_deref().and_then(|id| bench.materials.find(id));
                    made = bench.pool(mat, &state.omens());
                    (made.0.as_slice(), made.1)
                }
            };
            let shown_groups = craft_bench::pool_shown(groups, state.side, &state.query, lang);
            body = body.push(
                row![sides, Space::new().width(Length::Fill), note(theme, dict.tp("craft.groups", &[("n", &shown_groups.len().to_string())]), tk::MUTED)]
                    .align_y(iced::Alignment::Center),
            );
            body = body.push(note(theme, dict.t("craft.pool.hint"), tk::MUTED));
            if bench.data.group == craft::JEWEL_GROUP {
                body = body.push(note(theme, dict.t("craft.pool.equalWeights"), tk::MUTED));
            }
            let mut list = Column::new().spacing(theme.px(4.0));
            let mut last: Option<Side> = None;
            for group in shown_groups {
                if state.side == SideFilter::All && last != Some(group.gen) {
                    list = list.push(side_head(theme, dict, group.gen));
                }
                last = Some(group.gen);
                list = list.push(pool_group(state, bench, theme, dict, view, group));
            }
            list = list.push(note(theme, dict.tp("craft.totalWeight", &[("n", &craft_bench_weight(total))]), tk::MUTED));
            list.into()
        }
        Origin::Desecrated => {
            body = body.push(sides).push(note(theme, dict.t("craft.origin.desecratedHint"), tk::MUTED));
            origin_rows(theme, dict, state.side, craft_bench::desecrated_list(&bench.data, state.side, &state.query, lang), true)
        }
        Origin::Essence | Origin::Emotion | Origin::Alloy => {
            let alloy = state.origin == Origin::Alloy;
            let (hint, mats) = match state.origin {
                Origin::Alloy => ("craft.origin.alloyHint", &bench.materials.alloys),
                Origin::Emotion => ("craft.origin.emotionHint", &bench.materials.emotions),
                _ => ("craft.origin.essenceHint", &bench.materials.essences),
            };
            body = body.push(sides).push(note(theme, dict.t(hint), tk::MUTED));
            let name = |en: &str| shown(view, en);
            let groups = craft_bench::origin_groups(mats, state.side, &state.query, lang, &name);
            let mut list = Column::new().spacing(theme.px(8.0));
            for group in groups {
                let icon = mat_icon(view, group.rows.iter().map(|(mat, _)| mat.name.as_str()), theme.px(24.0), false);
                let title = Row::new()
                    .spacing(theme.px(8.0))
                    .align_y(iced::Alignment::Center)
                    .extend(icon)
                    .push(text(kind_name(view, &group.rows, &group.kind)).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TITLE));
                let mut lines = Column::new().spacing(theme.px(3.0)).push(title);
                for (mat, row) in group.rows.iter().filter(|(_, row)| state.side.lets(row.gen)) {
                    let label = if alloy {
                        format!("{} · iLvl {}: {}", side_name(dict, row.gen), row.lvl, craft_bench::row_text(row, lang))
                    } else {
                        format!("{}: {}", side_name(dict, row.gen), craft_bench::row_text(row, lang))
                    };
                    let mut line = Row::new().spacing(theme.px(6.0)).align_y(iced::Alignment::Center);
                    if !alloy {
                        let tier = shown(view, &mat.name);
                        let tier = craft_bench::tier_label(&tier, &shown(view, &group.kind));
                        if !tier.is_empty() {
                            line = line.push(badge(theme, tier, tk::BLUE));
                        }
                    }
                    lines = lines.push(line.push(note(theme, label, tk::TEXT_2)));
                }
                list = list.push(tile(theme, lines));
            }
            list.into()
        }
        Origin::Other => {
            let mut list = Column::new().spacing(theme.px(8.0));
            for source in craft_bench::other_list(&bench.data, &state.query, lang) {
                let about = format!("craft.src.{}", source.id);
                list = list.push(text(source.title.clone()).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TITLE));
                if dict.has(&about) {
                    list = list.push(note(theme, dict.t(&about), tk::MUTED));
                }
                list = list.push(origin_rows(theme, dict, SideFilter::All, source.rows, false));
            }
            list.into()
        }
    };
    body.push(list).into()
}

/// O peso total, como o JavaScript escreve o número.
fn craft_bench_weight(total: f64) -> String {
    if total.fract() == 0.0 { format!("{}", total as i64) } else { format!("{total}") }
}

fn tile<'a>(theme: Theme, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(iced::Color::WHITE, 0.02))),
            border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um tipo de modificador da pool: o texto genérico e a chance; aberto, cada tier com nível, peso e chance.
fn pool_group<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>, group: &PoolGroup) -> Element<'a, Message> {
    let lang = mod_lang(view);
    let key = group.key.clone();
    let open = state.open.contains(&key);
    let first = group.rows.first().map(|(row, _)| craft::generic_text(row, lang)).unwrap_or_default();
    // As tags do tipo (as do primeiro tier: os tiers de um tipo têm as mesmas), embaixo do texto, cada uma na cor dela.
    let mut words = Column::new().spacing(theme.px(2.0)).width(Length::Fill).push(text(first).font(tk::body_font()).size(theme.fs(Fs::Sm)));
    if let Some(chips) = group.rows.first().and_then(|(row, _)| super::tag_chips(theme, row, lang)) {
        words = words.push(chips);
    }
    let chance = if group.on_item {
        dict.t("craft.onItem")
    } else if group.chance > 0.0 {
        craft_bench::pct(group.chance, view.lang)
    } else {
        "—".to_owned()
    };
    let ink = if group.on_item {
        tk::COPPER_2
    } else if group.chance > 0.0 {
        tk::TEXT
    } else {
        tk::faded(tk::TEXT_2)
    };
    let head = button(
        row![
            text(if open { "⌄" } else { "›" }).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            words,
            text(chance).font(tk::body_font()).size(theme.fs(Fs::Sm)),
        ]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(4.0), theme.px(6.0)]))
    .on_press(Message::Toggle(key))
    .style(move |_, status| button::Style {
        background: Some(Background::Color(widgets::veil(Touch::of(status), 0.03))),
        text_color: if Touch::of(status).lit() { tk::EMBER } else { ink },
        border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    });
    let star = super::odds::star(theme, dict, &group.key, state.targets.contains(&group.key));
    let head: Element<'a, Message> = row![star, head].spacing(theme.px(2.0)).align_y(iced::Alignment::Center).into();
    if !open {
        return head;
    }
    let mut tiers = Column::new().spacing(theme.px(3.0)).padding(Padding { left: theme.px(18.0), ..Padding::ZERO });
    // O "+" põe o tier no item sem moeda. Apaga quando não tem como entrar: o tipo já no item, o item corrompido ou o
    // nível do item abaixo do tier. A família repetida e o lado cheio a regra recusa com o motivo.
    let item = &bench.item;
    for (row, chance) in &group.rows {
        let numbers = format!(
            "T{} · iLvl {} · {} {} · {}",
            craft::tier_of(&bench.tiers, row),
            row.lvl,
            dict.t("craft.weight"),
            craft_bench_weight(row.w),
            if *chance > 0.0 { craft_bench::pct(*chance, view.lang) } else { "—".to_owned() }
        );
        let tint = if *chance > 0.0 { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
        let can_add = !group.on_item && !item.corrupted && row.lvl <= item.ilvl;
        let plus = widgets::ghost_btn(
            theme,
            widgets::Icon::Plus,
            theme.px(12.0),
            iced::Size::new(theme.px(24.0), theme.px(24.0)),
            tk::TEXT_2,
            can_add.then(|| Message::AddMod(row.id.clone())),
        );
        let plus = widgets::hint(theme, plus, dict.t("craft.addToItem"), tooltip::Position::Left);
        let numbers = row![text(numbers).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).width(Length::Fill), plus]
            .spacing(theme.px(6.0))
            .align_y(iced::Alignment::Center);
        tiers = tiers.push(numbers).push(note(theme, craft_bench::row_text(row, lang), tint));
    }
    column![head, tiers].spacing(theme.px(4.0)).into()
}

/// As linhas de uma lista de origem, com o cabeçalho de cada lado e os lordes (ou o lado, em "Outros").
fn origin_rows<'a>(theme: Theme, dict: Dictionary, side: SideFilter, rows: Vec<OriginRow>, lords: bool) -> Element<'a, Message> {
    let mut list = Column::new().spacing(theme.px(4.0));
    let mut last: Option<Side> = None;
    for row in rows {
        if lords && side == SideFilter::All && last != Some(row.gen) {
            list = list.push(side_head(theme, dict, row.gen));
        }
        last = Some(row.gen);
        let mut tags = Row::new().spacing(theme.px(4.0));
        if lords {
            for lord in &row.lords {
                tags = tags.push(badge(theme, craft_bench::lord_name(lord), tk::WARN));
            }
        } else {
            tags = tags.push(badge(theme, side_name(dict, row.gen), tk::MUTED));
        }
        list = list.push(
            row![text(row.text).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2).width(Length::Fill), tags]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
        );
    }
    list.into()
}

/// O nome do tipo de uma lista de origem no idioma do jogo: o do `names-pt.json` ou, para as ligas que ele não tem,
/// o dos dados do Craft.
fn kind_name(view: GameView<'_>, rows: &[(gde_core::craft::Material, gde_core::craft::CraftRow)], kind: &str) -> String {
    rows.iter().find(|(mat, _)| mat.name == kind).map_or_else(|| shown(view, kind), |(mat, _)| mat_name(view, mat))
}
