//! As caixas da aba "Minha build": os blocos das etapas (`follow-stages`), as gemas (`follow-gems`), o equipamento
//! (`follow-doll`), os pontos de passiva, as notas (`follow-notes`), o "Como seguir uma build" (`follow-howto`) e o card do
//! jogo. As contas são do `gde_core::follow::page`; aqui só o desenho, com os tokens do tema.

use std::collections::HashMap;

use iced::widget::{button, column, container, image, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Shadow, Vector};

use gde_core::config::AppConfig;
use gde_core::follow::card::{CardGem, CardGroup, CardPoints};
use gde_core::follow::page::{self, Detail, DollItem, Summary, Tile};
use gde_core::follow::{slot_pob_name, FollowBuild};
use gde_core::pob::slot_name;
use gde_core::Dictionary;

use super::{say, Message, Scene, SIDE};
use crate::overlays::widget_build::{gem_color, rarity_color};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A menor largura de um bloco de etapa (o `minmax(9rem, 1fr)` do `upstream`).
const TILE_MIN: f32 = 150.0;
const GAP: f32 = 6.0;
/// A largura média de uma letra do título do bloco, em fração da altura (a versal da serifada é larga).
const TITLE_EM: f32 = 0.56;
/// A altura de uma linha do boneco do equipamento.
const DOLL_ROW: f32 = 62.0;

/// A janela tem lugar para a coluna do lado.
pub(super) fn wide(theme: Theme) -> bool {
    theme.room() >= 0.8
}

/// A largura do meio da página (sem a coluna do lado), em unidades de interface.
pub(super) fn main_width(theme: Theme) -> f32 {
    let window = theme.room() * theme.px(1320.0);
    let content = (window - theme.px(68.0)).min(theme.px(1240.0));
    if wide(theme) { content - theme.px(SIDE) - theme.px(20.0) } else { content }
}

/// Um título de caixa: versal espaçada em cobre e, à direita, um número.
fn box_head<'a>(theme: Theme, title: String, extra: Option<String>) -> Element<'a, Message> {
    // O título quebra a linha se precisar; o número à direita, nunca (senão ele vaza da caixa).
    let mut line = row![text(tk::spaced(&title.to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Sm))
        .color(tk::COPPER_2)
        .width(Length::Fill)]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    if let Some(extra) = extra {
        line = line.push(say(theme, extra, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
    }
    line.into()
}

/// Uma caixa da página: o fundo do painel e a borda fina.
fn panel_box<'a>(theme: Theme, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(theme.px(14.0))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

/// "1 skill" / "3 skills": a chave `.one` no singular.
fn count(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 { dict.t(&format!("{key}.one")) } else { dict.tp(key, &[("n", &n.to_string())]) }
}

/// O "nova" em verde.
fn new_tag<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    widgets::state_pill(theme, dict.t("follow.new").to_uppercase(), Fs::Xs, tk::OK)
}

/// O botão pequeno, em pílula (o "Pular").
fn tiny<'a>(theme: Theme, label: String, message: Option<Message>, on: bool) -> Element<'a, Message> {
    let live = message.is_some();
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).wrapping(text::Wrapping::None))
        .padding(Padding::from([theme.px(1.0), theme.px(9.0)]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            let edge = if on || (live && touch.lit()) { tk::COPPER_DIM } else { tk::LINE };
            let ink = if !live { tk::faded(tk::MUTED) } else if touch.lit() { tk::TEXT } else { tk::MUTED };
            button::Style {
                background: None,
                text_color: ink,
                border: Border { color: edge, width: 1.0, radius: 999.0.into() },
                ..Default::default()
            }
        })
        .into()
}

// ───────────────────────── os blocos das etapas ─────────────────────────

pub(super) fn stages<'a>(
    scene: Scene<'a>,
    build: &'a FollowBuild,
    shown: Option<usize>,
    levels: &'a HashMap<String, String>,
) -> Element<'a, Message> {
    let Scene { theme, dict, level, desk, .. } = scene;
    let tiles = page::tiles(build, level, desk.acts());
    let kept = tiles.iter().filter(|tile| !tile.skipped).count();
    let gap = theme.px(GAP);
    let per_row = (((main_width(theme) + gap) / (theme.px(TILE_MIN) + gap)).floor() as usize).clamp(1, tiles.len().max(1));
    // Quantas letras do título cabem num bloco: o título longo (os do Maxroll são "Perfil: Passo") é cortado com
    // reticências em vez de passar por cima do bloco do lado.
    let width = (main_width(theme) - gap * (per_row as f32 - 1.0)) / per_row as f32;
    let room = |pill: bool| {
        let free = width - theme.px(20.0) - if pill { theme.px(48.0) } else { 0.0 };
        ((free / (theme.fs(Fs::Sm) * TITLE_EM)).floor() as usize).max(6)
    };
    let mut grid = Column::new().spacing(gap);
    for chunk in tiles.chunks(per_row) {
        let mut line = Row::new().spacing(gap);
        for tile in chunk {
            let face = stage_tile(theme, dict, tile, shown == Some(tile.index), kept, levels, room(tile.current));
            line = line.push(container(face).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..per_row {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(line);
    }
    grid.into()
}

fn summary_text(dict: Dictionary, summary: Summary) -> String {
    match summary {
        Summary::First { skills, supports } => {
            [count(dict, "follow.sum.skills", skills), count(dict, "follow.sum.supports", supports)].join(" · ")
        }
        Summary::Change { skills, supports, out } => {
            let mut parts = Vec::new();
            if skills > 0 {
                parts.push(count(dict, "follow.sum.newSkills", skills));
            }
            if supports > 0 {
                parts.push(count(dict, "follow.sum.newSupports", supports));
            }
            if out > 0 {
                parts.push(count(dict, "follow.sum.out", out));
            }
            parts.join(" · ")
        }
        Summary::Same => dict.t("follow.sum.same"),
    }
}

fn stage_tile<'a>(
    theme: Theme,
    dict: Dictionary,
    tile: &Tile,
    selected: bool,
    kept: usize,
    levels: &'a HashMap<String, String>,
    letters: usize,
) -> Element<'a, Message> {
    let fade = |color: Color| if tile.skipped { tk::with_alpha(color, tk::UNCHOSEN) } else { color };
    let ink = if tile.current || selected { tk::TITLE } else if tile.done { tk::MUTED } else { tk::TEXT_2 };
    let title = if tile.title.is_empty() { dict.tp("follow.stageN", &[("n", &(tile.index + 1).to_string())]) } else { tile.title.clone() };
    // "Perfil: Passo" (as etapas do Maxroll): o passo é o que distingue um bloco do outro, e vai como título; o perfil,
    // numa linha pequena em cima.
    let (group, title) = match title.split_once(": ") {
        Some((group, step)) if !group.trim().is_empty() && !step.trim().is_empty() => {
            (Some(group.trim().to_owned()), step.trim().to_owned())
        }
        _ => (None, title),
    };
    let name = text(widgets::ellipsis(&title, letters))
        .font(tk::title_font())
        .size(theme.fs(Fs::Sm))
        .color(fade(ink))
        .wrapping(text::Wrapping::None);
    // A conta das letras é aproximada: o que ainda sobrar fica preso dentro do bloco.
    let mut top = row![container(name).width(Length::Fill).clip(true)]
    .spacing(theme.px(6.0))
    .align_y(Alignment::Center);
    if tile.current {
        top = top.push(widgets::state_pill(theme, dict.t("follow.stage.you"), Fs::Xs, tk::OK));
    }
    let mut body = Column::new().spacing(theme.px(3.0));
    if let Some(group) = group {
        let line = say(theme, widgets::ellipsis(&group, letters + 6), Fs::Xs, fade(tk::MUTED)).wrapping(text::Wrapping::None);
        body = body.push(container(line).width(Length::Fill).clip(true));
    }
    body = body.push(top);
    match (tile.start, tile.user) {
        (Some(start), None) => body = body.push(say(theme, dict.tp("follow.stage.level", &[("n", &start.to_string())]), Fs::Xs, fade(tk::MUTED))),
        _ => {
            let draft = levels.get(&tile.id).cloned().unwrap_or_else(|| tile.user.map(|level| level.to_string()).unwrap_or_default());
            let id = tile.id.clone();
            let field = widgets::field(theme, &dict.t("follow.stage.levelPh"), &draft, move |text| Message::LevelDraft(id.clone(), text))
                .on_submit(Message::LevelSave(tile.id.clone()))
                .size(theme.fs(Fs::Xs))
                .padding(Padding::from([theme.px(2.0), theme.px(6.0)]))
                .width(Length::Fixed(theme.px(48.0)));
            body = body.push(
                row![say(theme, dict.t("follow.stage.from"), Fs::Xs, fade(tk::COPPER_2)).width(Length::Fill), field]
                    .spacing(theme.px(6.0))
                    .align_y(Alignment::Center),
            );
        }
    }
    let about = if tile.skipped { dict.t("follow.stage.skippedNote") } else { summary_text(dict, tile.summary) };
    body = body.push(say(theme, about, Fs::Xs, fade(tk::MUTED)));
    // A última etapa seguida não pode ser pulada (sempre sobra uma).
    let can_skip = tile.skipped || kept > 1;
    let label = if tile.skipped { dict.t("follow.unskip") } else { dict.t("follow.skip") };
    let skip = tiny(theme, label, can_skip.then(|| Message::Skip(tile.id.clone(), !tile.skipped)), tile.skipped);
    body = body.push(row![Space::new().width(Length::Fill), skip]);
    let (current, skipped) = (tile.current, tile.skipped);
    // Sem altura "Fill": dentro da rolagem ela vira zero quando a página passa da janela.
    button(body)
        .width(Length::Fill)
        .padding(Padding { top: theme.px(8.0), right: theme.px(8.0), bottom: theme.px(8.0), left: theme.px(10.0) })
        .on_press(Message::Pick(tile.id.clone()))
        .style(move |_, status| tile_skin(Touch::of(status), current, selected, skipped))
        .into()
}

fn tile_skin(touch: Touch, current: bool, selected: bool, skipped: bool) -> button::Style {
    let edge = if selected {
        tk::COPPER_2
    } else if current {
        tk::COPPER
    } else if touch.lit() {
        tk::COPPER_DIM
    } else if skipped {
        tk::with_alpha(tk::LINE_2, 0.6)
    } else {
        tk::LINE
    };
    let background = if current {
        tk::vertical(tk::with_alpha(tk::COPPER, 0.22), tk::PANEL)
    } else if selected {
        tk::vertical(tk::with_alpha(tk::COPPER, 0.10), tk::PANEL)
    } else if skipped {
        Background::Color(Color::TRANSPARENT)
    } else {
        Background::Color(tk::PANEL)
    };
    button::Style {
        background: Some(background),
        text_color: tk::TEXT,
        border: Border { color: edge, width: 1.0, radius: tk::RADIUS_SM.into() },
        shadow: if selected {
            Shadow { color: tk::with_alpha(Color::BLACK, 0.35), offset: Vector::new(0.0, 6.0), blur_radius: 18.0 }
        } else {
            Shadow::default()
        },
        ..Default::default()
    }
}

// ───────────────────────── as gemas ─────────────────────────

/// A figura da gema, se houver; senão, o losango na cor dela.
fn gem_pic<'a>(theme: Theme, gem: &CardGem, side: f32) -> Element<'a, Message> {
    if let Some(handle) = gem.icon.as_deref().and_then(crate::game_icons::by_path) {
        return image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into();
    }
    container(widgets::glyph(theme, Icon::Gem, side * 0.7, gem_color(gem.color)))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

pub(super) fn gems<'a>(theme: Theme, dict: Dictionary, title: &str, detail: &Detail) -> Element<'a, Message> {
    let extra = [count(dict, "follow.sum.skills", detail.skills), count(dict, "follow.sum.supports", detail.supports)].join(" · ");
    let mut body = Column::new()
        .spacing(theme.px(10.0))
        .push(box_head(theme, dict.tp("follow.gems.title", &[("stage", title)]), Some(extra)));
    for group in &detail.groups {
        body = body.push(gem_group(theme, dict, group));
    }
    if !detail.removed.is_empty() {
        body = body.push(
            row![say(theme, dict.t("follow.gems.out"), Fs::Sm, tk::DANGER), say(theme, detail.removed.join(", "), Fs::Sm, tk::TEXT_2)]
                .spacing(theme.px(6.0))
                .wrap(),
        );
    }
    if detail.has_new {
        body = body.push(
            row![new_tag(theme, dict), say(theme, dict.t("follow.gems.newHint"), Fs::Sm, tk::MUTED)]
                .spacing(theme.px(8.0))
                .align_y(Alignment::Center),
        );
    }
    panel_box(theme, body)
}

fn gem_group<'a>(theme: Theme, dict: Dictionary, group: &CardGroup) -> Element<'a, Message> {
    let on = group.enabled;
    let dim = move |color: Color| if on { color } else { tk::with_alpha(color, tk::UNCHOSEN) };
    let mut lines = Column::new();
    if let Some(head) = &group.head {
        let color = gem_color(head.color);
        let mut line = row![
            gem_pic(theme, head, theme.px(28.0)),
            say(theme, head.name.clone(), Fs::Md, dim(color)).width(Length::Fill),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
        if head.is_new {
            line = line.push(new_tag(theme, dict));
        }
        lines = lines.push(container(line).width(Length::Fill).padding(Padding::from([theme.px(6.0), theme.px(10.0)])).style(move |_| {
            container::Style {
                background: Some(tk::horizontal(&[(0.0, tk::with_alpha(color, 0.14)), (1.0, tk::with_alpha(color, 0.0))])),
                ..Default::default()
            }
        }));
    }
    if !group.rest.is_empty() {
        if group.head.is_some() {
            lines = lines.push(widgets::hairline(tk::LINE));
        }
        let mut rest = Column::new().spacing(theme.px(4.0)).padding(Padding::from([theme.px(6.0), theme.px(14.0)]));
        for gem in &group.rest {
            let mut line = row![
                gem_pic(theme, gem, theme.px(20.0)),
                say(theme, gem.name.clone(), Fs::Sm, dim(gem_color(gem.color))).width(Length::Fill),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center);
            if gem.is_new {
                line = line.push(new_tag(theme, dict));
            }
            rest = rest.push(line);
        }
        lines = lines.push(rest);
    }
    if !on {
        lines = lines.push(container(say(theme, dict.t("follow.gems.off"), Fs::Xs, tk::MUTED)).padding(Padding::from([theme.px(4.0), theme.px(14.0)])));
    }
    container(lines)
        .width(Length::Fill)
        .clip(true)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

// ───────────────────────── o equipamento ─────────────────────────

/// As colunas do boneco, de cima para baixo: o slot (ou um vão) e quantas linhas ele ocupa. A mesma grade do
/// `follow-doll.component.scss` do `upstream` (arma à esquerda, mão 2 à direita, elmo, peito e cinto no meio).
const DOLL: [&[(Option<&str>, u8)]; 5] = [
    &[(Some("weapon"), 3), (Some("gloves"), 2)],
    &[(None, 2), (Some("ring1"), 1), (None, 2)],
    &[(Some("helmet"), 2), (Some("body"), 2), (Some("belt"), 1)],
    &[(None, 1), (Some("amulet"), 1), (Some("ring2"), 1), (None, 2)],
    &[(Some("offhand"), 3), (Some("boots"), 2)],
];

fn slot_icon(slot: &str) -> Icon {
    match slot {
        "weapon" => Icon::Sword,
        "amulet" | "ring1" | "ring2" | "ring3" => Icon::Diamond,
        s if s.starts_with("flask") => Icon::Drop,
        s if s.starts_with("charm") => Icon::Spark,
        _ => Icon::Shield,
    }
}

fn slot_label(config: &AppConfig, slot: &str) -> String {
    slot_name(&slot_pob_name(slot), config.ui.game_names)
}

pub(super) fn doll<'a>(scene: Scene<'a>, title: &str, detail: &Detail, picked: Option<&str>) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let gap = theme.px(GAP);
    let unit = theme.px(DOLL_ROW);
    let find = |slot: &str| detail.items.iter().find(|one| one.item.slot == slot);
    let mut grid = Row::new().spacing(gap);
    for column in DOLL {
        let mut cells = Column::new().spacing(gap).width(Length::FillPortion(1));
        for (slot, span) in column {
            let height = unit * f32::from(*span) + gap * f32::from(span - 1);
            cells = cells.push(match slot {
                Some(slot) => match find(slot) {
                    Some(one) => slot_cell(theme, config, one, picked == Some(slot), height),
                    None => empty_cell(theme, slot_label(config, slot), height),
                },
                None => Space::new().height(Length::Fixed(height)).into(),
            });
        }
        grid = grid.push(cells);
    }
    let in_grid = |slot: &str| DOLL.iter().any(|column| column.iter().any(|(s, _)| *s == Some(slot)));
    let extras: Vec<&DollItem> = detail.items.iter().filter(|one| !in_grid(&one.item.slot)).collect();
    let extra = (detail.items_new > 0).then(|| count(dict, "follow.items.new", detail.items_new));
    let mut body = Column::new().spacing(theme.px(10.0)).push(box_head(theme, dict.tp("follow.items.title", &[("stage", title)]), extra)).push(grid);
    if !extras.is_empty() {
        let mut line = Row::new().spacing(gap);
        for one in extras {
            let picked_here = picked == Some(one.item.slot.as_str());
            line = line.push(container(slot_cell(theme, config, one, picked_here, unit)).width(Length::Fixed(theme.px(104.0))));
        }
        body = body.push(line.wrap().vertical_spacing(gap));
    }
    let open = picked.and_then(|slot| detail.items.iter().find(|one| one.item.slot == slot));
    body = body.push(match open {
        Some(one) => item_detail(theme, dict, one),
        None => say(theme, dict.t("follow.items.hint"), Fs::Sm, tk::MUTED).into(),
    });
    panel_box(theme, body)
}

fn slot_cell<'a>(theme: Theme, config: &AppConfig, one: &DollItem, picked: bool, height: f32) -> Element<'a, Message> {
    let item = &one.item;
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    let face = column![
        widgets::glyph(theme, slot_icon(&item.slot), theme.px(20.0), tk::with_alpha(tk::TEXT_2, 0.7)),
        say(theme, slot_label(config, &item.slot), Fs::Xs, tk::MUTED).wrapping(text::Wrapping::None),
        say(theme, widgets::ellipsis(&name, 11), Fs::Xs, rarity_color(&item.rarity)).wrapping(text::Wrapping::None),
    ]
    .spacing(theme.px(2.0))
    .align_x(Alignment::Center);
    let is_new = one.is_new;
    button(container(face).width(Length::Fill).height(Length::Fill).align_x(iced::alignment::Horizontal::Center).align_y(iced::alignment::Vertical::Bottom))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(Padding::from([theme.px(6.0), theme.px(4.0)]))
        .on_press(Message::Slot(item.slot.clone()))
        .style(move |_, status| {
            let touch = Touch::of(status);
            let edge = if picked {
                tk::COPPER_2
            } else if is_new {
                tk::COPPER
            } else if touch.lit() {
                tk::COPPER_DIM
            } else {
                tk::LINE_2
            };
            button::Style {
                background: Some(if is_new { tk::vertical(tk::with_alpha(tk::COPPER, 0.14), tk::BG_2) } else { Background::Color(tk::BG_2) }),
                text_color: tk::TEXT,
                border: Border { color: edge, width: 1.0, radius: tk::RADIUS_SM.into() },
                ..Default::default()
            }
        })
        .into()
}

fn empty_cell<'a>(theme: Theme, label: String, height: f32) -> Element<'a, Message> {
    container(say(theme, label, Fs::Xs, tk::with_alpha(tk::MUTED, 0.6)).wrapping(text::Wrapping::None))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(theme.px(6.0))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Bottom)
        .style(|_| container::Style {
            border: Border { color: tk::with_alpha(tk::LINE_2, 0.5), width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

fn item_detail<'a>(theme: Theme, dict: Dictionary, one: &DollItem) -> Element<'a, Message> {
    let item = &one.item;
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    let mut body = Column::new()
        .spacing(theme.px(4.0))
        .push(text(name).font(tk::title_font()).size(theme.fs(Fs::Md)).color(rarity_color(&item.rarity)));
    if !item.base.is_empty() && item.base != item.name {
        body = body.push(say(theme, item.base.clone(), Fs::Sm, tk::MUTED));
    }
    let cut = item.implicit_count.min(item.mods.len());
    let (implicits, explicits) = item.mods.split_at(cut);
    if !implicits.is_empty() {
        let mut list = Column::new().spacing(theme.px(2.0));
        for line in implicits {
            list = list.push(say(theme, line.clone(), Fs::Sm, tk::BLUE));
        }
        body = body.push(list).push(widgets::hairline(tk::LINE));
    }
    if explicits.is_empty() && implicits.is_empty() {
        body = body.push(say(theme, dict.t("follow.items.noMods"), Fs::Sm, tk::MUTED));
    } else {
        for line in explicits {
            body = body.push(say(theme, line.clone(), Fs::Sm, tk::TEXT_2));
        }
    }
    container(body)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(10.0), theme.px(12.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

// ───────────────────────── os pontos e as notas ─────────────────────────

/// Os pontos de passiva da etapa (no lugar da árvore desenhada do `upstream`, que fica para depois).
pub(super) fn points<'a>(theme: Theme, dict: Dictionary, title: &str, points: CardPoints) -> Element<'a, Message> {
    let total = count(dict, "follow.tree.total", points.total);
    let (big, label) = if points.first {
        (points.total.to_string(), count(dict, "follow.tree.points", points.total))
    } else {
        (format!("+{}", points.added), count(dict, "follow.tree.added", points.added))
    };
    let line = row![
        text(big).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::COPPER_2),
        say(theme, label, Fs::Md, tk::TEXT_2),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    panel_box(theme, column![box_head(theme, dict.tp("follow.points.title", &[("stage", title)]), Some(total)), line].spacing(theme.px(10.0)))
}

/// As notas: um bloco por parágrafo.
pub(super) fn notes<'a>(theme: Theme, title: String, body: String) -> Element<'a, Message> {
    let mut column = Column::new().spacing(theme.px(8.0)).push(box_head(theme, title, None));
    let mut paragraph = Vec::new();
    let mut blocks = Vec::new();
    for line in body.lines() {
        if line.trim().is_empty() {
            if !paragraph.is_empty() {
                blocks.push(paragraph.join("\n"));
                paragraph.clear();
            }
        } else {
            paragraph.push(line.trim_end());
        }
    }
    if !paragraph.is_empty() {
        blocks.push(paragraph.join("\n"));
    }
    for block in blocks {
        column = column.push(
            container(say(theme, block, Fs::Md, tk::TEXT_2))
                .width(Length::Fill)
                .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
                .style(|_| container::Style {
                    background: Some(Background::Color(tk::BG_2)),
                    border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
                    ..Default::default()
                }),
        );
    }
    panel_box(theme, column)
}

// ───────────────────────── a coluna do lado ─────────────────────────

/// O "Como seguir uma build", com o campo de seguir outra embaixo (com build seguida).
pub(super) fn howto<'a>(theme: Theme, dict: Dictionary, config: &AppConfig, importer: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let key = config.hotkeys.follow_build.trim();
    let key = if key.is_empty() { dict.t("follow.how.noKey") } else { key.to_owned() };
    let mut list = Column::new().spacing(theme.px(10.0)).push(box_head(theme, dict.t("follow.how.title"), None));
    for step in 1..=5 {
        let number = container(text(step.to_string()).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::FORGE_TEXT))
            .width(Length::Fixed(theme.px(24.0)))
            .height(Length::Fixed(theme.px(24.0)))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(|_| container::Style {
                background: Some(Background::Color(tk::COPPER_DIM)),
                border: Border { color: tk::COPPER, width: 1.0, radius: 999.0.into() },
                ..Default::default()
            });
        let words = column![
            say(theme, dict.t(&format!("follow.how.s{step}")), Fs::Md, tk::TEXT),
            say(theme, dict.tp(&format!("follow.how.s{step}.d"), &[("key", &key)]), Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(2.0))
        .width(Length::Fill);
        if step > 1 {
            list = list.push(widgets::hairline(tk::LINE));
        }
        list = list.push(row![number, words].spacing(theme.px(10.0)));
    }
    if let Some(importer) = importer {
        list = list.push(widgets::hairline(tk::LINE_2)).push(importer);
    }
    panel_box(theme, list)
}

/// O card por cima do jogo: a tecla, o "Mostrar o card" (sem o jogo, para ver e arrastar antes de jogar) e os ajustes.
pub(super) fn card_box<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, config, desk, .. } = scene;
    let mut body = Column::new().spacing(theme.px(10.0)).push(box_head(theme, dict.t("follow.card.box"), None));
    let key = config.hotkeys.follow_build.trim();
    if !config.follow.enabled {
        body = body.push(say(theme, dict.t("follow.off.settings"), Fs::Sm, tk::WARN));
    } else if key.is_empty() {
        body = body.push(say(theme, dict.t("follow.noKey"), Fs::Sm, tk::MUTED));
    } else {
        body = body.push(
            row![widgets::keycap(theme, key.to_owned(), Fs::Sm, true), say(theme, dict.t("follow.keyHint"), Fs::Sm, tk::TEXT_2).width(Length::Fill)]
                .spacing(theme.px(10.0)),
        );
    }
    let mut actions = Row::new().spacing(theme.px(12.0)).align_y(Alignment::Center);
    if config.follow.enabled {
        let label = if desk.open { dict.t("follow.card.hide") } else { dict.t("follow.card.show") };
        actions = actions.push(widgets::small_btn(theme, label, Message::ShowCard, false));
    }
    actions = actions.push(widgets::accent_link(theme, dict.t("set.gear"), Message::Settings));
    panel_box(theme, body.push(actions))
}
