//! A coluna dos materiais: os tipos numa trilha à esquerda (Moedas, Essências, Profanar...) e, ao lado, um
//! material por linha, com o ícone, o preço e — quando não serve para o item agora — o motivo, escrito. A linha
//! escolhida abre o que o material faz e os níveis dele (Normal, Maior, Perfeito).

use iced::border::Radius;
use iced::widget::{button, column, container, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{self, Action, MatTier, Material, Omen, OMENS};
use gde_core::craft::bench::{self as craft_bench, Bench, MatGroup, MatTab};
use gde_core::{Dictionary, GameView};

use super::{frame, icon_chip_btn, mat_icon, mat_name, mod_lang, note, panel_title, scroll, shown, Message, State};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Touch};

/// A largura da trilha dos tipos, em pixels do desenho.
const RAIL: f32 = 80.0;

/// Por que este material não serve agora, já traduzido. `None` = serve.
fn blocked(bench: &Bench, dict: Dictionary, mat: &Material) -> Option<String> {
    craft::why_not(&bench.item, &bench.data, mat, &[]).map(|err| {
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

/// O nome do nível de um material, no idioma do jogo ("Maior", "Perfeito"; "Normal" quando o nome não tem nível).
fn tier_label(view: GameView<'_>, dict: Dictionary, mat: &Material) -> String {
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

/// O que o presságio muda, curto ("só sufixos").
fn omen_effect(dict: Dictionary, omen: &Omen) -> String {
    let effect = format!("{:?}", omen.effect).to_lowercase();
    dict.t(&format!("craft.omenFx.{effect}"))
}

pub(super) fn view<'a>(state: &'a State, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
    let tabs = bench.materials.tabs();
    let rail = tabs.iter().fold(Column::new().spacing(theme.px(4.0)).width(Length::Fill), |rail, tab| {
        let icon = mat_icon(view, bench.materials.tab_icon_names(*tab), theme.px(30.0), false);
        rail.push(rail_btn(theme, icon, dict.t(tab.label_key()), state.tab == *tab, Message::Tab(*tab)))
    });
    let rail = container(
        scrollable(container(rail).padding(Padding::from([theme.px(8.0), theme.px(6.0)])))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill),
    )
    .width(Length::Fixed(theme.px(RAIL)))
    .height(Length::Fill)
    .style(|_| container::Style { background: Some(Background::Color(tk::BG_2)), ..Default::default() });

    let (list, usable, total) = if state.tab == MatTab::Omens { omens(state, theme, dict, view) } else { shelf(state, bench, theme, dict, view) };
    let count = dict.tp("craft.usable", &[("n", &usable.to_string()), ("total", &total.to_string())]);
    let head = Row::new()
        .align_y(iced::Alignment::Center)
        .push(container(panel_title(theme, dict.t("craft.materials"))).width(Length::Fill))
        .push(note(theme, count, tk::MUTED))
        .into();
    let body = Row::new().push(rail).push(vertical_line()).push(container(scroll(theme, list)).width(Length::Fill)).height(Length::Fill);
    frame(theme, head, body.into(), None)
}

/// As linhas de uma aba de material. Devolve também quantos servem agora e quantos são.
fn shelf<'a>(state: &'a State, bench: &Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> (Element<'a, Message>, usize, usize) {
    // Os ossos são uma linha cada (Gnawed, Preserved, Ancient...): no jogo são itens diferentes, não níveis.
    let groups: Vec<MatGroup> = if state.tab == MatTab::Desecrate {
        bench.materials.bones.iter().map(|bone| MatGroup { key: bone.id.clone(), list: vec![bone.clone()] }).collect()
    } else {
        bench.materials.groups(state.tab)
    };
    let selected = state.selected_material();
    // O motivo de cada linha não servir (`None` = algum nível serve).
    let reasons: Vec<Option<String>> = groups
        .iter()
        .map(|group| {
            let main = group.main()?;
            if group.list.iter().any(|m| blocked(bench, dict, m).is_none()) { None } else { blocked(bench, dict, main) }
        })
        .collect();
    let usable = reasons.iter().filter(|reason| reason.is_none()).count();
    // Nenhuma serve, e pelo mesmo motivo (os soquetes cheios, o item normal para as essências): o motivo vai uma vez
    // só, em cima da lista, em vez de repetido em cada linha.
    let common = match reasons.first() {
        Some(Some(first)) if usable == 0 && reasons.iter().all(|reason| reason.as_ref() == Some(first)) => Some(first.clone()),
        _ => None,
    };
    let mut list = Column::new().spacing(theme.px(4.0));
    if let Some(common) = &common {
        list = list.push(container(note(theme, dict.tp("craft.blocked", &[("why", common)]), tk::TEXT_2)).padding(Padding::from([theme.px(4.0), theme.px(8.0)])));
    }
    for (group, reason) in groups.iter().zip(reasons) {
        let Some(main) = group.main() else { continue };
        let dim = reason.is_some();
        let reason = reason.filter(|_| common.is_none());
        let current = selected.as_ref().filter(|mat| group.list.iter().any(|m| m.id == mat.id));
        // Um material só (osso, fluxo, liga): a linha escolhe ele mesmo; com níveis, o nível normal.
        let message = if group.list.len() == 1 { Message::Pick(main.id.clone()) } else { Message::PickGroup(group.key.clone()) };
        let name = if group.list.len() == 1 { mat_name(view, main) } else { type_name(view, main) };
        let price = state.price_text(&main.name, 1, dict, view);
        let face = row_face(theme, mat_icon(view, group.icon_names(), theme.px(32.0), dim), name, dim, reason, price, current.is_some());
        let mut entry = Column::new().push(row_btn(theme, face, current.is_some(), dim, message));
        if let Some(mat) = current {
            entry = entry.push(detail(state, bench, group, mat, theme, dict, view));
        }
        list = list.push(row_frame(entry, current.is_some()));
    }
    if groups.is_empty() {
        list = list.push(note(theme, dict.t("craft.noMaterials"), tk::MUTED));
    }
    (list.into(), usable, groups.len())
}

/// O que se abre embaixo da linha escolhida: o que faz, os níveis, o nível mínimo dos modificadores e o motivo de o
/// nível escolhido não servir.
fn detail<'a>(
    state: &State,
    bench: &Bench,
    group: &MatGroup,
    mat: &Material,
    theme: Theme,
    dict: Dictionary,
    view: GameView<'_>,
) -> Element<'a, Message> {
    let mut detail = Column::new().spacing(theme.px(8.0)).push(note(theme, desc(dict, view, mat), tk::TEXT_2));
    if group.list.len() > 1 {
        let tiers = group.list.iter().fold(Row::new().spacing(theme.px(6.0)), |line, tier| {
            let dim = blocked(bench, dict, tier).is_some();
            let icon = mat_icon(view, [tier.name.as_str()], theme.px(18.0), dim);
            line.push(icon_chip_btn(theme, icon, tier_label(view, dict, tier), tier.id == mat.id, dim, Some(Message::Pick(tier.id.clone()))))
        });
        detail = detail.push(tiers.wrap().vertical_spacing(theme.px(6.0)));
    }
    if mat.min_lvl > 0 {
        detail = detail.push(note(theme, dict.tp("craft.minLvl", &[("n", &mat.min_lvl.to_string())]), tk::MUTED));
    }
    if group.list.len() > 1 {
        if let Some(price) = state.price_text(&mat.name, 1, dict, view) {
            detail = detail.push(note(theme, format!("{} · {price}", mat_name(view, mat)), tk::MUTED));
        }
    }
    if let Some(why) = blocked(bench, dict, mat) {
        detail = detail.push(note(theme, dict.tp("craft.blocked", &[("why", &why)]), tk::DANGER));
    }
    if mat.action == Action::Desecrate && bench.unrevealed() {
        detail = detail.push(note(theme, dict.t("craft.revealHint"), tk::COPPER_2));
    }
    container(detail)
        .padding(Padding { top: 0.0, right: theme.px(10.0), bottom: theme.px(10.0), left: theme.px(50.0) })
        .into()
}

/// As linhas dos presságios: o efeito embaixo do nome; os ativos ficam acesos e vão para a faixa "na mão".
fn omens<'a>(state: &'a State, theme: Theme, dict: Dictionary, view: GameView<'_>) -> (Element<'a, Message>, usize, usize) {
    let list = OMENS.iter().fold(Column::new().spacing(theme.px(4.0)), |list, omen| {
        let on = state.omens.contains(&omen.id);
        let face = row_face(theme, mat_icon(view, [omen.name], theme.px(32.0), false), shown(view, omen.name), false, None, Some(omen_effect(dict, omen)), on);
        list.push(row_frame(Column::new().push(row_btn(theme, face, on, false, Message::Omen(omen.id))), on))
    });
    (list.into(), OMENS.len(), OMENS.len())
}

/// A cara de uma linha: o ícone (ou a primeira letra do nome), o nome e, embaixo, o motivo de não servir ou o preço.
fn row_face<'a>(
    theme: Theme,
    icon: Option<Element<'a, Message>>,
    name: String,
    dim: bool,
    reason: Option<String>,
    under: Option<String>,
    on: bool,
) -> Element<'a, Message> {
    let side = theme.px(32.0);
    let icon = icon.unwrap_or_else(|| {
        // Sem ícone no conjunto do poe.ninja: a primeira letra, num círculo.
        let letter = name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
        container(text(letter).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .center_x(Length::Fixed(side))
            .center_y(Length::Fixed(side))
            .style(|_| container::Style {
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            })
            .into()
    });
    let ink = if dim {
        tk::MUTED
    } else if on {
        tk::NAV_ACTIVE
    } else {
        tk::TEXT
    };
    let mut words = Column::new().spacing(theme.px(1.0)).width(Length::Fill).push(
        text(name).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink),
    );
    match (reason, under) {
        (Some(why), _) => words = words.push(note(theme, why, tk::MUTED)),
        (None, Some(under)) if !dim => words = words.push(note(theme, under, tk::MUTED)),
        _ => {}
    }
    Row::new().spacing(theme.px(10.0)).align_y(iced::Alignment::Center).push(icon).push(words).into()
}

/// O botão de uma linha. A que não serve continua clicável: mostra o que o material faz e o motivo.
fn row_btn<'a>(theme: Theme, face: Element<'a, Message>, on: bool, dim: bool, message: Message) -> Element<'a, Message> {
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(5.0), theme.px(8.0)]))
        .on_press(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit() && !on;
            button::Style {
                background: lit.then(|| Background::Color(tk::with_alpha(tk::EMBER, if dim { 0.03 } else { 0.06 }))),
                text_color: tk::TEXT,
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

/// A moldura de uma linha: acesa (o "você está aqui" em cobre) quando é o material na mão.
fn row_frame<'a>(entry: Column<'a, Message>, on: bool) -> Element<'a, Message> {
    container(entry)
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: on.then(|| tk::vertical(tk::with_alpha(tk::COPPER, 0.20), tk::with_alpha(tk::COPPER, 0.05))),
            border: Border { color: if on { tk::COPPER } else { Color::TRANSPARENT }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um botão da trilha dos tipos: o ícone com o nome embaixo.
fn rail_btn<'a>(theme: Theme, icon: Option<Element<'a, Message>>, label: String, on: bool, message: Message) -> Element<'a, Message> {
    let icon = icon.unwrap_or_else(|| Space::new().width(theme.px(30.0)).height(theme.px(30.0)).into());
    let face = column![
        icon,
        text(label)
            .font(tk::body_font())
            .size(theme.fs(Fs::Xs))
            .width(Length::Fill)
            .align_x(iced::alignment::Horizontal::Center),
    ]
    .spacing(theme.px(3.0))
    .width(Length::Fill)
    .align_x(iced::Alignment::Center);
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(7.0), theme.px(2.0)]))
        .on_press(message)
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            button::Style {
                background: if on {
                    Some(tk::vertical(tk::with_alpha(tk::COPPER, 0.28), tk::with_alpha(tk::COPPER, 0.08)))
                } else if lit {
                    Some(Background::Color(tk::with_alpha(tk::EMBER, 0.06)))
                } else {
                    None
                },
                text_color: if on {
                    tk::NAV_ACTIVE
                } else if lit {
                    tk::EMBER
                } else {
                    tk::TEXT_2
                },
                border: Border { color: if on { tk::COPPER_DIM } else { Color::TRANSPARENT }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            }
        })
        .into()
}

/// O fio entre a trilha e a lista.
fn vertical_line<'a>() -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style { background: Some(Background::Color(tk::LINE)), ..Default::default() })
        .into()
}
