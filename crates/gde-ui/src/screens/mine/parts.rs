//! As caixas da aba "Minha build": os blocos das etapas (`follow-stages`), a etapa escolhida, as gemas (`follow-gems`),
//! o equipamento (`follow-doll`), os pontos de passiva, as notas (`follow-notes`), o "Como seguir uma build"
//! (`follow-howto`) e o card do jogo. As contas são do `gde_core::follow::page`; aqui só o desenho, com os tokens do tema.
//!
//! O desenho segue o canvas "Minha build — layout arrumado" (10/12/2026): bloco de etapa com altura fixa e o resumo em
//! contadores com símbolo (o texto não quebra mais), o nome da etapa uma vez só acima das caixas, os grupos de gemas
//! que abrem e fecham, e o boneco com a figura de cada item (o nome e os atributos no clique).

use std::collections::{HashMap, HashSet};

use iced::widget::{button, column, container, image, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::follow::card::{CardGem, CardGroup, CardPoints};
use gde_core::follow::page::{self, Detail, DollItem, Summary, Tile};
use gde_core::follow::{slot_pob_name, FollowBuild};
use gde_core::pob::slot_name;
use gde_core::Dictionary;

use super::{say, Message, Scene};
use crate::overlays::widget_build::{gem_color, rarity_color};
use crate::screens::pob::look;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A menor largura de um bloco de etapa.
const TILE_MIN: f32 = 180.0;
/// A altura de todo bloco de etapa: o título, o nível e os contadores, cada um numa linha só.
const TILE_TALL: f32 = 100.0;
const GAP: f32 = 8.0;
/// A largura média de uma letra da EB Garamond, em fração da altura: a conta de quantas letras cabem numa linha.
const LETTER_EM: f32 = 0.47;
/// A altura de uma linha do boneco do equipamento.
const DOLL_ROW: f32 = 60.0;
/// A largura da coluna do equipamento, ao lado das gemas.
const KIT: f32 = 420.0;
/// A menor largura de um grupo de gemas.
const GROUP_MIN: f32 = 230.0;
/// A menor largura de um passo do "Como seguir uma build".
const STEP_MIN: f32 = 200.0;
/// O espaço entre as caixas.
const SPACE: f32 = 16.0;
/// O recuo de dentro de uma caixa.
const PAD: f32 = 18.0;

/// A janela tem lugar para a coluna do lado (só sem build seguida: com ela, a página usa a largura toda).
pub(super) fn wide(theme: Theme) -> bool {
    theme.room() >= 0.8
}

/// A largura do meio da página, em unidades de interface.
pub(super) fn main_width(theme: Theme) -> f32 {
    let window = theme.room() * theme.px(1320.0);
    (window - theme.px(68.0)).min(theme.px(1240.0))
}

/// As gemas e o equipamento cabem lado a lado.
pub(super) fn side_by_side(theme: Theme) -> bool {
    main_width(theme) >= theme.px(560.0 + SPACE + KIT)
}

/// A largura que sobra para as gemas, com o equipamento ao lado ou embaixo.
pub(super) fn gems_width(theme: Theme, beside: bool) -> f32 {
    if beside { main_width(theme) - theme.px(KIT + SPACE) } else { main_width(theme) }
}

pub(super) fn kit_width(theme: Theme) -> f32 {
    theme.px(KIT)
}

/// Quantas letras de `size` cabem em `width`. A conta é aproximada: quem usa ainda prende o texto (`clip`).
fn letters(width: f32, size: f32) -> usize {
    ((width / (size * LETTER_EM)).floor() as usize).max(4)
}

/// Um rótulo de caixa: versal espaçada em cobre.
fn label<'a>(theme: Theme, title: &str, color: Color) -> text::Text<'a> {
    text(tk::spaced(&title.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(color)
}

/// Um título de caixa: o rótulo e, à direita, um número.
fn box_head<'a>(theme: Theme, title: String, extra: Option<String>) -> Element<'a, Message> {
    // O título quebra a linha se precisar; o número à direita, nunca (senão ele vaza da caixa).
    let mut line = row![label(theme, &title, tk::COPPER_2).width(Length::Fill)].spacing(theme.px(10.0)).align_y(Alignment::Center);
    if let Some(extra) = extra {
        line = line.push(say(theme, extra, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
    }
    line.into()
}

/// Uma caixa da página: o fundo do painel e a borda fina.
fn panel_box<'a>(theme: Theme, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(theme.px(PAD))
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
            let edge = if on || (live && touch.lit()) { tk::COPPER_DIM } else { tk::LINE_2 };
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

// ───────────────────────── os contadores ─────────────────────────

/// O que um contador conta: habilidades que entram, suportes que entram, gemas que saem. Cada um tem um símbolo de
/// forma própria (não só a cor), e a legenda fica uma vez só, acima dos blocos.
#[derive(Clone, Copy)]
enum Mark {
    Skill,
    Support,
    Out,
}

fn mark<'a>(theme: Theme, kind: Mark, alpha: f32) -> Element<'a, Message> {
    let (icon, color) = match kind {
        Mark::Skill => (Icon::Gem, tk::COPPER_2),
        Mark::Support => (Icon::Diamond, tk::COPPER),
        Mark::Out => (Icon::Minus, tk::DANGER),
    };
    widgets::glyph(theme, icon, theme.px(13.0), tk::with_alpha(color, alpha))
}

fn counter<'a>(theme: Theme, kind: Mark, value: String, alpha: f32) -> Element<'a, Message> {
    row![mark(theme, kind, alpha), say(theme, value, Fs::Xs, tk::with_alpha(tk::TEXT_2, alpha)).wrapping(text::Wrapping::None)]
        .spacing(theme.px(5.0))
        .align_y(Alignment::Center)
        .into()
}

/// O resumo de um bloco em contadores: na primeira etapa, o total; nas outras, o que entra (`+3`) e o que sai.
fn counters<'a>(theme: Theme, dict: Dictionary, summary: Summary, alpha: f32) -> Element<'a, Message> {
    let mut line = Row::new().spacing(theme.px(14.0)).align_y(Alignment::Center);
    match summary {
        Summary::First { skills, supports } => {
            line = line.push(counter(theme, Mark::Skill, skills.to_string(), alpha));
            line = line.push(counter(theme, Mark::Support, supports.to_string(), alpha));
        }
        Summary::Change { skills, supports, out } if skills + supports + out > 0 => {
            if skills > 0 {
                line = line.push(counter(theme, Mark::Skill, format!("+{skills}"), alpha));
            }
            if supports > 0 {
                line = line.push(counter(theme, Mark::Support, format!("+{supports}"), alpha));
            }
            if out > 0 {
                line = line.push(counter(theme, Mark::Out, out.to_string(), alpha));
            }
        }
        Summary::Change { .. } | Summary::Same => {
            line = line.push(say(theme, dict.t("follow.sum.same"), Fs::Xs, tk::with_alpha(tk::MUTED, alpha)));
        }
    }
    line.into()
}

/// A legenda dos contadores.
fn legend<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let item = |kind: Mark, key: &str| -> Element<'a, Message> {
        row![mark(theme, kind, 1.0), say(theme, dict.t(key), Fs::Xs, tk::MUTED).wrapping(text::Wrapping::None)]
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
            .into()
    };
    row![
        item(Mark::Skill, "follow.legend.skills"),
        item(Mark::Support, "follow.legend.supports"),
        item(Mark::Out, "follow.legend.out"),
    ]
    .spacing(theme.px(16.0))
    .align_y(Alignment::Center)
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
    let width = main_width(theme);
    let per_row = (((width + gap) / (theme.px(TILE_MIN) + gap)).floor() as usize).clamp(1, tiles.len().max(1));
    let tile_width = (width - gap * (per_row as f32 - 1.0)) / per_row as f32;

    let title = row![
        label(theme, &dict.t("follow.stages.title"), tk::COPPER_2),
        say(theme, dict.tp("follow.stages.hint", &[("n", &tiles.len().to_string())]), Fs::Sm, tk::MUTED),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    let head: Element<'a, Message> = if width >= theme.px(900.0) {
        row![title, Space::new().width(Length::Fill), legend(theme, dict)].align_y(Alignment::Center).into()
    } else {
        column![title, legend(theme, dict)].spacing(theme.px(6.0)).into()
    };

    let mut grid = Column::new().spacing(gap);
    for chunk in tiles.chunks(per_row) {
        let mut line = Row::new().spacing(gap);
        for tile in chunk {
            let face = stage_tile(theme, dict, tile, shown == Some(tile.index), kept, levels, tile_width);
            line = line.push(container(face).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..per_row {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(line);
    }
    column![head, grid].spacing(theme.px(10.0)).into()
}

fn stage_tile<'a>(
    theme: Theme,
    dict: Dictionary,
    tile: &Tile,
    selected: bool,
    kept: usize,
    levels: &'a HashMap<String, String>,
    width: f32,
) -> Element<'a, Message> {
    let alpha = if tile.skipped { tk::UNCHOSEN } else { 1.0 };
    let ink = if tile.current || selected { tk::TITLE } else if tile.done { tk::MUTED } else { tk::TEXT_2 };
    let title = if tile.title.is_empty() { dict.tp("follow.stageN", &[("n", &(tile.index + 1).to_string())]) } else { tile.title.clone() };
    // "Perfil: Passo" (as etapas do Maxroll): o passo é o que distingue um bloco do outro e vem primeiro; o perfil, em
    // letra menor, no que sobrar da linha.
    let (step, group) = match title.split_once(": ") {
        Some((group, step)) if !group.trim().is_empty() && !step.trim().is_empty() => (step.trim().to_owned(), Some(group.trim().to_owned())),
        _ => (title, None),
    };
    let free = width - theme.px(22.0) - if tile.current { theme.px(54.0) } else { 0.0 };
    let fits = letters(free, theme.fs(Fs::Md));
    let step = widgets::ellipsis(&step, fits);
    let mut name = Row::new().spacing(theme.px(6.0)).align_y(Alignment::Center).push(
        text(step.clone())
            .font(tk::body_font())
            .size(theme.fs(Fs::Md))
            .color(tk::with_alpha(ink, alpha))
            .wrapping(text::Wrapping::None),
    );
    let rest = fits.saturating_sub(step.chars().count() + 2);
    if let Some(group) = group.filter(|_| rest >= 4) {
        let room = rest * 6 / 5;
        name = name.push(say(theme, widgets::ellipsis(&group, room), Fs::Xs, tk::with_alpha(tk::MUTED, alpha)).wrapping(text::Wrapping::None));
    }
    // A conta das letras é aproximada: o que ainda sobrar fica preso dentro do bloco.
    let mut top = row![container(name).width(Length::Fill).clip(true)].spacing(theme.px(6.0)).align_y(Alignment::Center);
    if tile.current {
        top = top.push(widgets::state_pill(theme, dict.t("follow.stage.you"), Fs::Xs, tk::OK));
    }

    let when: Element<'a, Message> = if tile.skipped {
        say(theme, dict.t("follow.stage.skippedNote"), Fs::Xs, tk::MUTED).into()
    } else {
        match (tile.start, tile.user) {
            (Some(start), None) => say(theme, dict.tp("follow.stage.level", &[("n", &start.to_string())]), Fs::Xs, tk::MUTED).into(),
            _ => {
                let draft = levels.get(&tile.id).cloned().unwrap_or_else(|| tile.user.map(|level| level.to_string()).unwrap_or_default());
                let id = tile.id.clone();
                let field = widgets::field(theme, &dict.t("follow.stage.levelPh"), &draft, move |text| Message::LevelDraft(id.clone(), text))
                    .on_submit(Message::LevelSave(tile.id.clone()))
                    .size(theme.fs(Fs::Xs))
                    .padding(Padding::from([theme.px(1.0), theme.px(6.0)]))
                    .width(Length::Fixed(theme.px(46.0)));
                row![say(theme, dict.t("follow.stage.levelLabel"), Fs::Xs, tk::COPPER_2), field]
                    .spacing(theme.px(6.0))
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    };
    // A última etapa seguida não pode ser pulada (sempre sobra uma).
    let can_skip = tile.skipped || kept > 1;
    let skip_label = if tile.skipped { dict.t("follow.unskip") } else { dict.t("follow.skip") };
    let skip = tiny(theme, skip_label, can_skip.then(|| Message::Skip(tile.id.clone(), !tile.skipped)), tile.skipped);
    let middle = row![container(when).width(Length::Fill).clip(true), skip].spacing(theme.px(6.0)).align_y(Alignment::Center);

    let body = column![top, middle, counters(theme, dict, tile.summary, alpha)]
        .spacing(theme.px(4.0))
        .height(Length::Fill);
    let (current, skipped) = (tile.current, tile.skipped);
    // Altura fixa: todo bloco igual, com ou sem campo de nível, com o resumo curto ou longo.
    button(body)
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(TILE_TALL)))
        .padding(Padding { top: theme.px(10.0), right: theme.px(10.0), bottom: theme.px(10.0), left: theme.px(12.0) })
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
        ..Default::default()
    }
}

// ───────────────────────── a etapa escolhida ─────────────────────────

/// O nome da etapa, uma vez só e grande, com o que ela tem: as caixas embaixo não repetem o nome.
pub(super) fn picked_head<'a>(theme: Theme, dict: Dictionary, title: &str, detail: &Detail) -> Element<'a, Message> {
    let mut facts = Vec::new();
    if !detail.groups.is_empty() {
        facts.push(count(dict, "follow.sum.skills", detail.skills));
        facts.push(count(dict, "follow.sum.supports", detail.supports));
    }
    if !detail.items.is_empty() {
        facts.push(count(dict, "follow.items.count", detail.items.len()));
    }
    if let Some(points) = detail.points {
        facts.push(count(dict, "follow.picked.points", points.total));
    }
    let name = column![
        label(theme, &dict.t("follow.picked"), tk::COPPER),
        text(title.to_owned()).font(tk::title_font()).size(theme.fs(Fs::Xl)).line_height(1.2).color(tk::TITLE),
    ]
    .spacing(theme.px(2.0));
    let facts = say(theme, facts.join(" · "), Fs::Md, tk::MUTED);
    let line: Element<'a, Message> = if main_width(theme) >= theme.px(900.0) {
        row![container(name).width(Length::Fill), facts].spacing(theme.px(20.0)).align_y(Alignment::End).into()
    } else {
        column![name, facts].spacing(theme.px(4.0)).into()
    };
    column![line, widgets::hairline(tk::LINE)].spacing(theme.px(10.0)).into()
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

/// As gemas da etapa: os grupos em grade, cada um fechado na habilidade (clique abre os suportes), e o "Abrir todos".
/// `open` são os grupos abertos (a etapa e a posição do grupo); `width` é a largura da caixa.
pub(super) fn gems<'a>(
    theme: Theme,
    dict: Dictionary,
    stage: &str,
    detail: &Detail,
    open: &HashSet<(String, usize)>,
    width: f32,
) -> Element<'a, Message> {
    let total = detail.groups.len();
    let all_open = (0..total).all(|index| open.contains(&(stage.to_owned(), index)));
    let toggle = if all_open { dict.t("follow.gems.closeAll") } else { dict.t("follow.gems.openAll") };
    let head = row![
        label(theme, &dict.t("follow.gems"), tk::COPPER_2).width(Length::Fill),
        say(theme, dict.tp("follow.groups", &[("n", &total.to_string())]), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        tiny(theme, toggle, Some(Message::Groups(stage.to_owned(), total)), all_open),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center);

    let gap = theme.px(10.0);
    let inner = width - theme.px(PAD * 2.0) - 2.0;
    let cols = (((inner + gap) / (theme.px(GROUP_MIN) + gap)).floor() as usize).clamp(1, 4);
    let col_width = (inner - gap * (cols as f32 - 1.0)) / cols as f32;
    let mut grid = Column::new().spacing(gap);
    let groups: Vec<(usize, &CardGroup)> = detail.groups.iter().enumerate().collect();
    for chunk in groups.chunks(cols) {
        let mut line = Row::new().spacing(gap);
        for (index, group) in chunk {
            let is_open = open.contains(&(stage.to_owned(), *index));
            line = line.push(container(gem_group(theme, dict, stage, *index, group, is_open, col_width)).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..cols {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(line);
    }

    let mut body = Column::new().spacing(theme.px(12.0)).push(head).push(grid);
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

fn gem_group<'a>(theme: Theme, dict: Dictionary, stage: &str, index: usize, group: &CardGroup, is_open: bool, width: f32) -> Element<'a, Message> {
    let on = group.enabled;
    let dim = move |color: Color| if on { color } else { tk::with_alpha(color, tk::UNCHOSEN) };
    let color = group.head.as_ref().map_or(tk::TEXT_2, |head| gem_color(head.color));
    let new_head = group.head.as_ref().is_some_and(|head| head.is_new);

    // A cabeça: a habilidade (ou "N suportes", num grupo só de suportes), quantos suportes e a seta.
    let side = theme.px(28.0);
    let picture: Element<'a, Message> = match &group.head {
        Some(head) => gem_pic(theme, head, side),
        None => container(widgets::glyph(theme, Icon::Diamond, side * 0.6, tk::COPPER))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into(),
    };
    let name = group.head.as_ref().map_or_else(|| count(dict, "follow.sum.supports", group.rest.len()), |head| head.name.clone());
    // O que sobra para o nome: a caixa menos o recuo, a figura, a seta e o que estiver na linha (o "nova", o número
    // de suportes), com o espaço entre eles.
    let counted = !group.rest.is_empty() && group.head.is_some();
    let free = width - theme.px(20.0 + 28.0 + 10.0 + 12.0 + 10.0)
        - if new_head { theme.px(56.0) } else { 0.0 }
        - if counted { theme.px(36.0) } else { 0.0 };
    let name = text(widgets::ellipsis(&name, letters(free, theme.fs(Fs::Md))))
        .font(tk::body_font())
        .size(theme.fs(Fs::Md))
        .color(dim(color))
        .wrapping(text::Wrapping::None);
    let mut line = row![picture, container(name).width(Length::Fill).clip(true)].spacing(theme.px(10.0)).align_y(Alignment::Center);
    if new_head {
        line = line.push(new_tag(theme, dict));
    }
    if counted {
        line = line.push(counter(theme, Mark::Support, group.rest.len().to_string(), 1.0));
    }
    let chevron = if is_open { Icon::ChevronDown } else { Icon::ChevronRight };
    line = line.push(widgets::glyph(theme, chevron, theme.px(12.0), tk::MUTED));
    let face = button(line)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .on_press(Message::Group(stage.to_owned(), index))
        .style(move |_, status| {
            let strength = if Touch::of(status).lit() { 0.24 } else { 0.14 };
            button::Style {
                background: Some(tk::horizontal(&[(0.0, tk::with_alpha(color, strength)), (1.0, tk::with_alpha(color, 0.0))])),
                text_color: tk::TEXT,
                ..Default::default()
            }
        });

    let mut lines = Column::new().push(face);
    if is_open && !group.rest.is_empty() {
        lines = lines.push(widgets::hairline(tk::LINE));
        let mut rest = Column::new().spacing(theme.px(4.0)).padding(Padding::from([theme.px(6.0), theme.px(14.0)]));
        for gem in &group.rest {
            // O recuo, a figura e o espaço; o "nova" só quando aparece.
            let free = width - theme.px(28.0 + 20.0 + 8.0) - if gem.is_new { theme.px(64.0) } else { 0.0 };
            let gem_name = say(theme, widgets::ellipsis(&gem.name, letters(free, theme.fs(Fs::Sm))), Fs::Sm, dim(gem_color(gem.color))).wrapping(text::Wrapping::None);
            let mut line = row![gem_pic(theme, gem, theme.px(20.0)), container(gem_name).width(Length::Fill).clip(true)]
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

/// As colunas do boneco, de cima para baixo: o slot (ou um vão) e quantas linhas ele ocupa. O arranjo do inventário do
/// jogo: a arma à esquerda e a mão 2 à direita, o elmo, o peito e o cinto no meio, os anéis dos lados do peito, o
/// amuleto ao lado do elmo, as luvas e as botas embaixo.
const DOLL: [&[(Option<&str>, u8)]; 5] = [
    &[(Some("weapon"), 3), (Some("gloves"), 1)],
    &[(None, 1), (Some("ring1"), 1), (None, 2)],
    &[(Some("helmet"), 1), (Some("body"), 2), (Some("belt"), 1)],
    &[(Some("amulet"), 1), (Some("ring2"), 1), (None, 2)],
    &[(Some("offhand"), 3), (Some("boots"), 1)],
];

/// A fileira dos frascos e patuás, embaixo do boneco.
const BELT_ROW: [&str; 5] = ["flask1", "flask2", "charm1", "charm2", "charm3"];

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

pub(super) fn doll<'a>(scene: Scene<'a>, detail: &Detail, picked: Option<&str>) -> Element<'a, Message> {
    let Scene { theme, dict, config, data, .. } = scene;
    let gap = theme.px(6.0);
    let unit = theme.px(DOLL_ROW);
    let find = |slot: &str| detail.items.iter().find(|one| one.item.slot == slot);
    let cell = |slot: &str, height: f32| -> Element<'a, Message> {
        match find(slot) {
            Some(one) => slot_cell(theme, data, one, picked == Some(slot), height),
            None => empty_cell(theme, slot_label(config, slot), height),
        }
    };
    let mut grid = Row::new().spacing(gap);
    for column in DOLL {
        let mut cells = Column::new().spacing(gap).width(Length::FillPortion(1));
        for (slot, span) in column {
            let height = unit * f32::from(*span) + gap * f32::from(span - 1);
            cells = cells.push(match slot {
                Some(slot) => cell(slot, height),
                None => Space::new().height(Length::Fixed(height)).into(),
            });
        }
        grid = grid.push(cells);
    }
    let extra = (detail.items_new > 0).then(|| count(dict, "follow.items.new", detail.items_new));
    let mut body = Column::new().spacing(theme.px(12.0)).push(box_head(theme, dict.t("follow.items.box"), extra)).push(grid);

    // Os frascos e patuás numa fileira (com os vazios, para o lugar de cada um ficar sempre o mesmo); o que não tem
    // lugar no boneco nem na fileira vai depois.
    let in_grid = |slot: &str| DOLL.iter().any(|column| column.iter().any(|(s, _)| *s == Some(slot))) || BELT_ROW.contains(&slot);
    let belt = detail.items.iter().any(|one| BELT_ROW.contains(&one.item.slot.as_str()));
    let others: Vec<&DollItem> = detail.items.iter().filter(|one| !in_grid(&one.item.slot)).collect();
    if belt || !others.is_empty() {
        body = body.push(label(theme, &dict.t("follow.items.charms"), tk::COPPER));
    }
    if belt {
        let mut line = Row::new().spacing(gap);
        for slot in BELT_ROW {
            line = line.push(container(cell(slot, unit)).width(Length::FillPortion(1)));
        }
        body = body.push(line);
    }
    if !others.is_empty() {
        let mut line = Row::new().spacing(gap);
        for one in others {
            let picked_here = picked == Some(one.item.slot.as_str());
            line = line.push(container(slot_cell(theme, data, one, picked_here, unit)).width(Length::Fixed(theme.px(72.0))));
        }
        body = body.push(line.wrap().vertical_spacing(gap));
    }
    let open = picked.and_then(|slot| detail.items.iter().find(|one| one.item.slot == slot));
    body = body.push(match open {
        Some(one) => item_detail(theme, dict, config, data, one),
        None => say(theme, dict.t("follow.items.hint"), Fs::Sm, tk::MUTED).into(),
    });
    panel_box(theme, body)
}

/// A figura do item pelo nome (o único) ou pela base, como na aba PoB2.
fn item_picture(data: &GameData, one: &DollItem) -> Option<image::Handle> {
    look::item_icon(data, &one.item.name, &one.item.base, &one.item.rarity)
}

fn slot_cell<'a>(theme: Theme, data: &GameData, one: &DollItem, picked: bool, height: f32) -> Element<'a, Message> {
    let item = &one.item;
    let rarity = rarity_color(&item.rarity);
    let face: Element<'a, Message> = match item_picture(data, one) {
        Some(handle) => image(handle).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
        // Sem a figura no app: o símbolo do lugar e o começo do nome, na cor da raridade.
        None => {
            let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
            column![
                widgets::glyph(theme, slot_icon(&item.slot), theme.px(20.0), tk::with_alpha(tk::TEXT_2, 0.7)),
                say(theme, widgets::ellipsis(&name, 9), Fs::Xs, rarity).wrapping(text::Wrapping::None),
            ]
            .spacing(theme.px(2.0))
            .align_x(Alignment::Center)
            .into()
        }
    };
    let is_new = one.is_new;
    button(container(face).width(Length::Fill).height(Length::Fill).align_x(iced::alignment::Horizontal::Center).align_y(iced::alignment::Vertical::Center))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(theme.px(5.0))
        .on_press(Message::Slot(item.slot.clone()))
        .style(move |_, status| {
            let touch = Touch::of(status);
            // A borda tem a cor da raridade; a do item escolhido e a do que troca nesta etapa, cobre.
            let edge = if picked {
                tk::COPPER_2
            } else if is_new {
                tk::COPPER
            } else if touch.lit() {
                tk::with_alpha(rarity, 0.8)
            } else {
                tk::with_alpha(rarity, 0.4)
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
    // O nome do lugar embaixo, centrado; o comprido ("Body Armour") quebra em duas linhas em vez de ser cortado.
    container(say(theme, label, Fs::Xs, tk::with_alpha(tk::MUTED, 0.7)).align_x(iced::alignment::Horizontal::Center))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(theme.px(6.0))
        .clip(true)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Bottom)
        .style(|_| container::Style {
            border: Border { color: tk::with_alpha(tk::LINE_2, 0.6), width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

/// O item aberto: a figura, o nome na cor da raridade, o lugar e a raridade, e os atributos.
fn item_detail<'a>(theme: Theme, dict: Dictionary, config: &AppConfig, data: &GameData, one: &DollItem) -> Element<'a, Message> {
    let item = &one.item;
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    let side = theme.px(48.0);
    let picture = container(match item_picture(data, one) {
        Some(handle) => Element::from(image(handle).width(Length::Fill).height(Length::Fill)),
        None => widgets::glyph(theme, slot_icon(&item.slot), theme.px(22.0), tk::MUTED),
    })
    .width(Length::Fixed(side))
    .height(Length::Fixed(side))
    .padding(theme.px(3.0))
    .align_x(iced::alignment::Horizontal::Center)
    .align_y(iced::alignment::Vertical::Center)
    .style(|_| container::Style {
        background: Some(Background::Color(tk::PANEL)),
        border: Border { color: tk::LINE, width: 1.0, radius: 6.0.into() },
        ..Default::default()
    });
    let rarity_key = format!("follow.rarity.{}", item.rarity.to_lowercase());
    let mut meta = vec![slot_label(config, &item.slot)];
    if dict.has(&rarity_key) {
        meta.push(dict.t(&rarity_key));
    }
    if !item.base.is_empty() && item.base != item.name {
        meta.push(item.base.clone());
    }
    let mut words = Column::new()
        .spacing(theme.px(1.0))
        .width(Length::Fill)
        .push(say(theme, name, Fs::Lg, rarity_color(&item.rarity)))
        .push(say(theme, meta.join(" · "), Fs::Sm, tk::MUTED));
    if one.is_new {
        words = words.push(say(theme, dict.t("follow.items.changes"), Fs::Xs, tk::COPPER_2));
    }
    let mut body = Column::new().spacing(theme.px(8.0)).push(row![picture, words].spacing(theme.px(12.0)).align_y(Alignment::Center)).push(widgets::hairline(tk::LINE));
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
        let mut list = Column::new().spacing(theme.px(2.0));
        for line in explicits {
            list = list.push(say(theme, line.clone(), Fs::Sm, tk::TEXT_2));
        }
        body = body.push(list);
    }
    container(body)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

// ───────────────────────── os pontos e as notas ─────────────────────────

/// Os pontos de passiva da etapa (no lugar da árvore desenhada do `upstream`, que fica para depois).
pub(super) fn points<'a>(theme: Theme, dict: Dictionary, points: CardPoints) -> Element<'a, Message> {
    let (big, about) = if points.first {
        (points.total.to_string(), count(dict, "follow.tree.points", points.total))
    } else {
        (format!("+{}", points.added), count(dict, "follow.tree.added", points.added))
    };
    let mut words = Column::new().spacing(theme.px(2.0)).width(Length::Fill).push(label(theme, &dict.t("follow.tree"), tk::COPPER)).push(say(theme, about, Fs::Md, tk::TEXT_2));
    if !points.first {
        words = words.push(say(theme, count(dict, "follow.tree.total", points.total), Fs::Sm, tk::MUTED));
    }
    container(
        row![text(big).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::COPPER_2).wrapping(text::Wrapping::None), words]
            .spacing(theme.px(14.0))
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([theme.px(14.0), theme.px(PAD)]))
    .style(|_| container::Style {
        background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
        border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
        ..Default::default()
    })
    .into()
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

// ───────────────────────── como seguir e o card ─────────────────────────

/// O que fazer num passo do "Como seguir uma build". O primeiro cita o "Seguir" da aba Builds só com ela no cabeçalho.
pub(super) fn step_text(dict: Dictionary, step: usize, key: &str, catalog: bool) -> String {
    let id = if step == 1 && !catalog { "follow.how.s1.noCatalog".to_owned() } else { format!("follow.how.s{step}.d") };
    dict.tp(&id, &[("key", key)])
}

/// Um passo do "Como seguir uma build": o número no selo, o nome e o que fazer.
fn step<'a>(theme: Theme, dict: Dictionary, step: usize, key: &str, catalog: bool) -> Element<'a, Message> {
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
        say(theme, step_text(dict, step, key, catalog), Fs::Sm, tk::MUTED),
    ]
    .spacing(theme.px(2.0))
    .width(Length::Fill);
    row![number, words].spacing(theme.px(10.0)).into()
}

fn card_key(dict: Dictionary, config: &AppConfig) -> String {
    let key = config.hotkeys.follow_build.trim();
    if key.is_empty() { dict.t("follow.how.noKey") } else { key.to_owned() }
}

/// O "Como seguir uma build" na coluna do lado, sem build seguida.
pub(super) fn howto<'a>(theme: Theme, dict: Dictionary, config: &AppConfig, catalog: bool) -> Element<'a, Message> {
    let key = card_key(dict, config);
    let mut list = Column::new().spacing(theme.px(10.0)).push(box_head(theme, dict.t("follow.how.title"), None));
    for number in 1..=5 {
        if number > 1 {
            list = list.push(widgets::hairline(tk::LINE));
        }
        list = list.push(step(theme, dict, number, &key, catalog));
    }
    panel_box(theme, list)
}

/// O "Como seguir uma build" com uma build seguida: uma faixa no fim da página, os passos lado a lado, e o "Seguir
/// outra build" (abre o "Trocar de build", onde estão o campo e as builds do PoB2).
pub(super) fn howto_strip<'a>(theme: Theme, dict: Dictionary, config: &AppConfig, catalog: bool) -> Element<'a, Message> {
    let key = card_key(dict, config);
    let head = row![
        label(theme, &dict.t("follow.how.title"), tk::COPPER_2).width(Length::Fill),
        widgets::accent_link(theme, dict.t("follow.import.other"), Message::Choose),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center);
    let gap = theme.px(SPACE);
    let inner = main_width(theme) - theme.px(PAD * 2.0) - 2.0;
    let cols = (((inner + gap) / (theme.px(STEP_MIN) + gap)).floor() as usize).clamp(1, 5);
    let numbers: Vec<usize> = (1..=5).collect();
    let mut grid = Column::new().spacing(gap);
    for chunk in numbers.chunks(cols) {
        let mut line = Row::new().spacing(gap);
        for number in chunk {
            line = line.push(container(step(theme, dict, *number, &key, catalog)).width(Length::FillPortion(1)));
        }
        for _ in chunk.len()..cols {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        grid = grid.push(line);
    }
    container(column![head, grid].spacing(theme.px(14.0)))
        .width(Length::Fill)
        .padding(theme.px(PAD))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

/// O card por cima do jogo, no cabeçalho: a tecla, "card no jogo", o "Mostrar o card" (sem o jogo, para ver e arrastar
/// antes de jogar) e os ajustes.
pub(super) fn card_inline<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, config, desk, .. } = scene;
    let key = config.hotkeys.follow_build.trim();
    let mut line = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
    if !config.follow.enabled {
        line = line.push(say(theme, dict.t("follow.off.settings"), Fs::Sm, tk::WARN));
    } else if key.is_empty() {
        line = line.push(say(theme, dict.t("follow.noKey"), Fs::Sm, tk::MUTED));
    } else {
        let label = if desk.open { dict.t("follow.card.hide") } else { dict.t("follow.card.show") };
        line = line
            .push(widgets::keycap(theme, key.to_owned(), Fs::Sm, false))
            .push(say(theme, dict.t("follow.card.inline"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None))
            .push(tiny(theme, label, Some(Message::ShowCard), desk.open));
    }
    line = line.push(widgets::accent_link(theme, dict.t("set.gear"), Message::Settings));
    container(line)
        .padding(Padding::from([theme.px(6.0), theme.px(12.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}
