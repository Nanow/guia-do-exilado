//! As caixas das Etapas da "Minha build": a barra da etapa (no lugar da grade de blocos), a lista que abre dela, o painel
//! das gemas e das notas (`follow-gems`, `follow-notes`) e o do equipamento (`follow-doll`). As contas são do
//! `gde_core::follow::page`; aqui só o desenho, com os tokens do tema.
//!
//! O desenho é o do canvas "Minha build com o PoB2 dentro" (18/12/2026): muitas builds têm uma etapa só, então as etapas
//! viraram uma linha (a build com uma diz isso em texto), e o meio é uma bancada em dois painéis que rolam sozinhos.

use std::collections::{HashMap, HashSet};

use iced::widget::{button, column, container, image, row, scrollable, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::follow::card::{CardGem, CardGroup, CardPoints};
use gde_core::follow::page::{self, Detail, DollItem, Summary, Tile};
use gde_core::follow::{slot_pob_name, FollowBuild};
use gde_core::pob::slot_name;
use gde_core::pob::upgrade::SLOTS;
use gde_core::Dictionary;

use super::frame::{self, low_btn, low_text};
use super::{say, source_key, Message, Pane, Scene};
use crate::overlays::widget_build::{gem_color, rarity_color};
use crate::screens::pob::look;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A altura da barra da etapa.
pub(super) const BAR: f32 = 42.0;
/// A altura de uma linha da lista das etapas.
const STAGE_ROW: f32 = 40.0;
/// A largura média de uma letra da EB Garamond, em fração da altura: a conta de quantas letras cabem numa linha.
const LETTER_EM: f32 = 0.47;
/// A altura de uma linha do boneco do equipamento, e a da fileira dos frascos e patuás.
const DOLL_ROW: f32 = 40.0;
const BELT_TALL: f32 = 38.0;
/// A largura da coluna do equipamento, ao lado das gemas.
const KIT: f32 = 392.0;
/// A menor largura de um grupo de gemas.
const GROUP_MIN: f32 = 230.0;
/// O espaço entre os dois painéis.
pub(super) const SPACE: f32 = 16.0;
/// O recuo de dentro de uma caixa, e o dos lados do corpo de um painel (o do [`look::scroll`]).
const PAD: f32 = 22.0;
const BODY_PAD: f32 = 16.0 + 18.0;

/// As gemas e o equipamento cabem lado a lado.
pub(super) fn side_by_side(theme: Theme) -> bool {
    frame::design_width(theme) >= 1000.0
}

/// A largura do painel das gemas, com o equipamento ao lado ou embaixo.
fn gems_width(theme: Theme, beside: bool) -> f32 {
    let page = frame::design_width(theme) - look::SIDE * 2.0;
    theme.px(if beside { page - KIT - SPACE } else { page })
}

pub(super) fn kit_width(theme: Theme) -> f32 {
    theme.px(KIT)
}

/// O nome da etapa, ou "Etapa N" na que o autor não nomeou.
pub(super) fn stage_title(dict: Dictionary, build: &FollowBuild, index: usize) -> String {
    let title = build.stages.get(index).map_or("", |stage| stage.title.trim());
    if title.is_empty() { dict.tp("follow.stageN", &[("n", &(index + 1).to_string())]) } else { title.to_owned() }
}

/// Quantas letras de `size` cabem em `width`. A conta é aproximada: quem usa ainda prende o texto (`clip`).
fn letters(width: f32, size: f32) -> usize {
    ((width / (size * LETTER_EM)).floor() as usize).max(4)
}

/// Uma caixa da página: o fundo do painel e a borda fina.
pub(super) fn panel_box<'a>(theme: Theme, content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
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

// ───────────────────────── a barra da etapa ─────────────────────────

/// Uma linha de 1 px entre dois grupos da barra.
fn rule<'a>(theme: Theme) -> Element<'a, Message> {
    container(Space::new().width(1.0).height(theme.px(20.0)))
        .style(|_| container::Style { background: Some(Background::Color(tk::LINE_2)), ..Default::default() })
        .into()
}

/// O resumo da etapa escrito por extenso, para a barra: "1 skill", "3 supports", "2 saem".
fn tally<'a>(theme: Theme, dict: Dictionary, summary: Summary) -> Element<'a, Message> {
    let (skills, supports, out) = match summary {
        Summary::First { skills, supports } => (skills, supports, 0),
        Summary::Change { skills, supports, out } => (skills, supports, out),
        Summary::Same => (0, 0, 0),
    };
    if skills + supports + out == 0 {
        return say(theme, dict.t("follow.sum.same"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None).into();
    }
    let one = |kind: Mark, key: &str, n: usize| -> Option<Element<'a, Message>> {
        (n > 0).then(|| {
            row![mark(theme, kind, 1.0), say(theme, count(dict, key, n), Fs::Sm, tk::TEXT_2).wrapping(text::Wrapping::None)]
                .spacing(theme.px(5.0))
                .align_y(Alignment::Center)
                .into()
        })
    };
    Row::new()
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center)
        .push(one(Mark::Skill, "follow.sum.skills", skills))
        .push(one(Mark::Support, "follow.sum.supports", supports))
        .push(one(Mark::Out, "follow.sum.out", out))
        .into()
}

/// A barra da etapa, numa linha: qual é, a anterior e a próxima, a lista, o que muda nela e o "Pular"; à direita, o card
/// do jogo. Com uma etapa só, o texto no lugar dos botões.
pub(super) fn bar<'a>(scene: Scene<'a>, build: &'a FollowBuild, shown: Option<usize>, listing: bool) -> Element<'a, Message> {
    let Scene { theme, dict, level, desk, .. } = scene;
    let room = frame::design_width(theme);
    let tiles = page::tiles(build, level, desk.acts());
    let mut line = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
    match shown.and_then(|index| tiles.get(index)).filter(|_| tiles.len() > 1) {
        Some(tile) => {
            if room >= 1180.0 {
                line = line.push(look::caption(theme, &dict.t("follow.stage"), tk::COPPER));
            }
            line = line.push(stepper(theme, dict, build, &tiles, tile, listing));
            if tile.current {
                line = line.push(widgets::state_pill(theme, dict.t("follow.stage.you"), Fs::Xs, tk::OK));
            } else if tiles.iter().any(|tile| tile.current) {
                line = line.push(widgets::accent_link(theme, dict.t("follow.stage.mine"), Message::Here));
            }
            if room >= 1000.0 {
                line = line.push(rule(theme)).push(tally(theme, dict, tile.summary));
            }
            // A última etapa seguida não pode ser pulada (sempre sobra uma).
            if tile.skipped || tiles.iter().filter(|tile| !tile.skipped).count() > 1 {
                let label = if tile.skipped { dict.t("follow.unskip") } else { dict.t("follow.skip") };
                line = line.push(widgets::link(theme, label, Message::Skip(tile.id.clone(), !tile.skipped)));
            }
        }
        None => {
            let label = if build.pob.is_some() || desk.pob_file(build).is_some() { "follow.single.pob" } else { "follow.single" };
            line = line.push(look::caption(theme, &dict.t("follow.stage"), tk::MUTED)).push(say(theme, dict.t(label), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
        }
    }
    let line = container(line).width(Length::Fill).clip(true);
    container(row![line, card(scene)].spacing(theme.px(12.0)).align_y(Alignment::Center))
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(BAR)))
        .center_y(Length::Fixed(theme.px(BAR)))
        .padding(Padding { top: 0.0, right: theme.px(6.0), bottom: 0.0, left: theme.px(14.0) })
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}

/// O ‹ nome da etapa ›: as setas andam pelas etapas seguidas, e o nome abre a lista.
fn stepper<'a>(theme: Theme, dict: Dictionary, build: &FollowBuild, tiles: &[Tile], tile: &Tile, listing: bool) -> Element<'a, Message> {
    let arrow = |icon: Icon, to: Option<&Tile>| {
        let color = if to.is_some() { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
        low_btn(theme, widgets::glyph(theme, icon, theme.px(12.0), color), to.map(|tile| Message::Pick(tile.id.clone())))
    };
    let before = tiles[..tile.index].iter().rev().find(|tile| !tile.skipped);
    let after = tiles[tile.index + 1..].iter().find(|tile| !tile.skipped);
    let mut place = dict.tp("follow.stage.place", &[("n", &(tile.index + 1).to_string()), ("total", &tiles.len().to_string())]);
    if tile.skipped {
        place = format!("{place} · {}", dict.t("follow.stage.skippedNote"));
    } else if let Some(start) = tile.start {
        place = format!("{place} · {}", dict.tp("follow.stage.level", &[("n", &start.to_string())]));
    }
    let chevron = if listing { Icon::ChevronUp } else { Icon::ChevronDown };
    let name = row![
        text(widgets::ellipsis(&stage_title(dict, build, tile.index), 34)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).wrapping(text::Wrapping::None),
        say(theme, place, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        widgets::glyph(theme, chevron, theme.px(12.0), tk::COPPER),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    row![arrow(Icon::ChevronLeft, before), low_btn(theme, name, Some(Message::Stages)), arrow(Icon::ChevronRight, after)]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center)
        .into()
}

/// O card por cima do jogo, na ponta da barra: a tecla e o "Mostrar o card" (sem o jogo, para ver e arrastar antes de
/// jogar).
fn card<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, config, desk, .. } = scene;
    let key = config.hotkeys.follow_build.trim();
    if !config.follow.enabled || key.is_empty() {
        let (label, color) = if config.follow.enabled { ("follow.noKey", tk::MUTED) } else { ("follow.off.settings", tk::WARN) };
        return container(say(theme, dict.t(label), Fs::Sm, color).wrapping(text::Wrapping::None)).padding(Padding::from([0.0, theme.px(8.0)])).into();
    }
    let label = if desk.open { dict.t("follow.card.hide") } else { dict.t("follow.card.show") };
    let mut line = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
    if frame::design_width(theme) >= 1240.0 {
        line = line.push(look::caption(theme, &dict.t("follow.card.inline"), tk::COPPER));
    }
    line.push(widgets::keycap(theme, key.to_owned(), Fs::Sm, false)).push(low_btn(theme, low_text(theme, label), Some(Message::ShowCard))).into()
}

/// A lista das etapas, que abre da barra: cada uma com o que muda nela, o nível em que começa (que o jogador põe, se a
/// build não disse) e o "Pular".
pub(super) fn stage_list<'a>(
    scene: Scene<'a>,
    build: &'a FollowBuild,
    shown: Option<usize>,
    levels: &'a HashMap<String, String>,
) -> Element<'a, Message> {
    let Scene { theme, dict, level, desk, .. } = scene;
    let tiles = page::tiles(build, level, desk.acts());
    let kept = tiles.iter().filter(|tile| !tile.skipped).count();
    let head = row![
        look::caption(theme, &dict.tp("follow.stages.count", &[("n", &tiles.len().to_string())]), tk::COPPER),
        Space::new().width(Length::Fill),
        legend(theme, dict),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center);
    let mut list = Column::new().spacing(theme.px(6.0));
    for tile in &tiles {
        list = list.push(stage_row(theme, dict, stage_title(dict, build, tile.index), tile, shown == Some(tile.index), kept, levels));
    }
    // No máximo doze linhas à vista: a lista comprida rola por dentro.
    let inner = scrollable(container(list).padding(Padding { right: theme.px(10.0), ..Padding::ZERO })).direction(widgets::slim_bar()).style(widgets::slim_rail);
    let most = theme.px((STAGE_ROW + 6.0) * 12.0);
    look::popover(theme, column![head, container(inner).max_height(most)].spacing(theme.px(10.0)), 560.0)
}

fn stage_row<'a>(
    theme: Theme,
    dict: Dictionary,
    title: String,
    tile: &Tile,
    selected: bool,
    kept: usize,
    levels: &'a HashMap<String, String>,
) -> Element<'a, Message> {
    let alpha = if tile.skipped { tk::UNCHOSEN } else { 1.0 };
    let ink = if tile.current || selected { tk::TITLE } else if tile.done { tk::MUTED } else { tk::TEXT_2 };
    let name = text(widgets::ellipsis(&title, if tile.current { 26 } else { 32 }))
        .font(tk::body_font())
        .size(theme.fs(Fs::Md))
        .color(tk::with_alpha(ink, alpha))
        .wrapping(text::Wrapping::None);
    let mut line = row![container(name).width(Length::Fill).clip(true)].spacing(theme.px(12.0)).align_y(Alignment::Center);
    if tile.current {
        line = line.push(widgets::state_pill(theme, dict.t("follow.stage.you"), Fs::Xs, tk::OK));
    }
    line = line.push(counters(theme, dict, tile.summary, alpha));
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
                    .width(Length::Fixed(theme.px(40.0)));
                row![say(theme, dict.t("follow.stage.levelLabel"), Fs::Xs, tk::COPPER_2), field]
                    .spacing(theme.px(6.0))
                    .align_y(Alignment::Center)
                    .into()
            }
        }
    };
    line = line.push(container(when).width(Length::Fixed(theme.px(78.0))).align_x(iced::alignment::Horizontal::Right));
    // A última etapa seguida não pode ser pulada (sempre sobra uma).
    let can_skip = tile.skipped || kept > 1;
    let skip_label = if tile.skipped { dict.t("follow.unskip") } else { dict.t("follow.skip") };
    line = line.push(tiny(theme, skip_label, can_skip.then(|| Message::Skip(tile.id.clone(), !tile.skipped)), tile.skipped));
    let (current, skipped) = (tile.current, tile.skipped);
    button(container(line).height(Length::Fill).center_y(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(STAGE_ROW)))
        .padding(Padding::from([0.0, theme.px(12.0)]))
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

// ───────────────────────── os painéis ─────────────────────────

/// Um painel das Etapas. Na janela larga ele ocupa a altura que houver e o corpo rola por dentro; na estreita, fica do
/// tamanho do conteúdo, e quem rola é a página.
fn panel<'a>(theme: Theme, head: Element<'a, Message>, body: Element<'a, Message>, foot: Option<Element<'a, Message>>, fills: bool) -> Element<'a, Message> {
    if fills {
        return look::frame(theme, head, look::scroll(theme, body), foot);
    }
    let head = container(head)
        .height(Length::Fixed(theme.px(look::HEAD)))
        .width(Length::Fill)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::from([0.0, theme.px(16.0)]));
    let body = container(body).width(Length::Fill).padding(Padding::from([theme.px(14.0), theme.px(16.0)]));
    let mut parts = Column::new().push(head).push(widgets::hairline(tk::LINE)).push(body);
    if let Some(foot) = foot {
        parts = parts.push(widgets::hairline(tk::LINE)).push(container(foot).width(Length::Fill).padding(Padding::from([theme.px(12.0), theme.px(16.0)])));
    }
    widgets::panel(parts).padding(0).width(Length::Fill).into()
}

/// O painel da esquerda: as gemas da etapa, as notas do autor para ela (se houver) e o que se sabe da build.
pub(super) fn gems_panel<'a>(
    scene: Scene<'a>,
    build: &'a FollowBuild,
    index: usize,
    detail: &Detail,
    pane: Pane,
    open: &HashSet<(String, usize)>,
    beside: bool,
) -> Element<'a, Message> {
    let Scene { theme, dict, pace, .. } = scene;
    let stage = build.stages.get(index).map_or("", |stage| stage.id.as_str());
    let total = detail.groups.len();
    let mut panes = vec![(Pane::Gems, dict.tp("follow.gems.tab", &[("n", &total.to_string())]))];
    if !detail.notes.trim().is_empty() {
        panes.push((Pane::Notes, dict.t("follow.notes.stage")));
    }
    panes.push((Pane::About, dict.t("follow.notes.build")));
    // A etapa sem notas volta às gemas.
    let at = panes.iter().position(|(one, _)| *one == pane).unwrap_or(0);
    let shown = panes[at].0;
    let tabs = look::column_tabs(theme, pace, panes.into_iter().map(|(pane, label)| (label, Message::Pane(pane))).collect(), at);
    let mut head = row![container(tabs).width(Length::Fill).clip(true)].spacing(theme.px(12.0)).align_y(Alignment::Center);
    if shown == Pane::Gems && total > 0 {
        let sum = format!("{} · {}", count(dict, "follow.sum.skills", detail.skills), count(dict, "follow.sum.supports", detail.supports));
        let all_open = (0..total).all(|index| open.contains(&(stage.to_owned(), index)));
        let toggle = if all_open { dict.t("follow.gems.closeAll") } else { dict.t("follow.gems.openAll") };
        head = head
            .push(say(theme, sum, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None))
            .push(low_btn(theme, low_text(theme, toggle), Some(Message::Groups(stage.to_owned(), total))));
    }
    let body = match shown {
        Pane::Gems => gems(theme, dict, stage, detail, open, gems_width(theme, beside) - theme.px(BODY_PAD) - 2.0),
        Pane::Notes => notes(theme, &detail.notes, dict.t("follow.notes.by")),
        Pane::About => about(scene, build),
    };
    panel(theme, head.into(), body, None, beside)
}

/// O "Sobre a build": de onde ela veio, com a página, e as notas da build inteira.
fn about<'a>(scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let date = gde_platform::local_time::local(build.imported_at as i64).short(config.ui.lang);
    let from = dict.tp("follow.head.imported", &[("src", &dict.t(source_key(build))), ("date", &date)]);
    let mut line = Row::new().spacing(theme.px(16.0)).align_y(Alignment::Center).push(say(theme, from, Fs::Md, tk::MUTED));
    if build.source.url.starts_with("https://") {
        line = line.push(widgets::accent_link(theme, dict.t("follow.openSource"), Message::Source(build.source.url.clone())));
    }
    let body = if build.notes.trim().is_empty() {
        say(theme, dict.t("follow.notes.none"), Fs::Md, tk::MUTED).into()
    } else {
        notes(theme, &build.notes, dict.t("follow.notes.whole"))
    };
    column![line.wrap().vertical_spacing(theme.px(4.0)), body].spacing(theme.px(14.0)).into()
}

/// As notas: um parágrafo por bloco de linhas, com o que elas são no fim. Na largura de leitura, não na do painel.
fn notes<'a>(theme: Theme, body: &str, by: String) -> Element<'a, Message> {
    let mut column = Column::new().spacing(theme.px(12.0)).max_width(theme.px(700.0));
    let mut paragraph: Vec<&str> = Vec::new();
    for line in body.lines().chain([""]) {
        if !line.trim().is_empty() {
            paragraph.push(line.trim_end());
        } else if !paragraph.is_empty() {
            column = column.push(say(theme, paragraph.join("\n"), Fs::Md, tk::TEXT_2));
            paragraph.clear();
        }
    }
    column.push(say(theme, by, Fs::Sm, tk::MUTED)).into()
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

/// As gemas da etapa: os grupos em grade, cada um fechado na habilidade (clique abre os suportes), e as que saem.
/// `open` são os grupos abertos (a etapa e a posição do grupo); `width` é a largura da grade.
fn gems<'a>(theme: Theme, dict: Dictionary, stage: &str, detail: &Detail, open: &HashSet<(String, usize)>, width: f32) -> Element<'a, Message> {
    if detail.groups.is_empty() && detail.removed.is_empty() {
        return say(theme, dict.t(if detail.is_empty() { "follow.stageEmpty" } else { "follow.gems.none" }), Fs::Md, tk::MUTED).into();
    }
    let gap = theme.px(8.0);
    let cols = (((width + gap) / (theme.px(GROUP_MIN) + gap)).floor() as usize).clamp(1, 4);
    let col_width = (width - gap * (cols as f32 - 1.0)) / cols as f32;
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
    let mut body = Column::new().spacing(theme.px(12.0)).push(grid);
    if !detail.removed.is_empty() {
        body = body.push(widgets::hairline(tk::LINE)).push(
            row![look::caption(theme, &dict.t("follow.gems.out"), tk::MUTED), say(theme, detail.removed.join(", "), Fs::Sm, tk::TEXT_2)]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center)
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
    body.into()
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
/// jogo: a arma à esquerda e a mão 2 à direita, o elmo e o peito no meio, os anéis dos lados do peito, o amuleto ao lado
/// do elmo. As luvas, o cinto e as botas vão na linha de baixo ([`DOLL_FEET`]).
const DOLL: [&[(Option<&str>, u8)]; 5] = [
    &[(Some("weapon"), 3)],
    &[(None, 1), (Some("ring1"), 1), (None, 1)],
    &[(Some("helmet"), 1), (Some("body"), 2)],
    &[(Some("amulet"), 1), (Some("ring2"), 1), (None, 1)],
    &[(Some("offhand"), 3)],
];

/// A última linha do boneco: o slot e quantas colunas ele ocupa.
const DOLL_FEET: [(&str, u16); 3] = [("gloves", 2), ("belt", 1), ("boots", 2)];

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

/// O item que o painel abre: o que o jogador clicou; senão, o primeiro que troca na etapa, ou o primeiro que houver.
pub(super) fn open_item<'d>(detail: &'d Detail, picked: Option<&str>) -> Option<&'d DollItem> {
    picked
        .and_then(|slot| detail.items.iter().find(|one| one.item.slot == slot))
        .or_else(|| detail.items.iter().find(|one| one.is_new))
        .or_else(|| detail.items.first())
}

/// O slot nas contas do PoB2, pelo nome dele: os frascos e patuás ficam de fora.
pub(super) fn calc_slot(slot: &str) -> Option<String> {
    let name = slot_pob_name(slot);
    SLOTS.contains(&name.as_str()).then_some(name)
}

/// O painel do equipamento: o boneco, os pontos passivos, o item aberto e, no pé, o que fazer com o slot dele.
pub(super) fn kit_panel<'a>(scene: Scene<'a>, detail: &Detail, picked: Option<&str>, beside: bool) -> Element<'a, Message> {
    let Scene { theme, dict, config, data, .. } = scene;
    let open = open_item(detail, picked);
    let mut head = row![look::column_title(theme, &dict.t("follow.items.box")), Space::new().width(Length::Fill)]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
    if detail.items_new > 0 {
        head = head.push(look::dot(theme, tk::COPPER_2)).push(say(theme, count(dict, "follow.items.new", detail.items_new), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
    }
    let mut body = Column::new().spacing(theme.px(10.0)).push(doll(scene, detail, open.map(|one| one.item.slot.as_str())));
    if let Some(points) = detail.points {
        body = body.push(point_line(theme, dict, points));
    }
    let Some(one) = open else { return panel(theme, head.into(), body.into(), None, beside) };
    body = body.push(item_detail(theme, dict, config, data, one));
    let foot: Element<'a, Message> = match calc_slot(&one.item.slot) {
        Some(slot) => {
            let label = dict.tp("follow.items.upgrade", &[("slot", &slot_label(config, &one.item.slot))]);
            column![
                widgets::wide_btn(theme, Icon::Search, label, Some(Message::Upgrade(slot.clone())), true),
                container(widgets::accent_link(theme, dict.t("follow.items.test"), Message::TestHere(slot))).width(Length::Fill).center_x(Length::Fill),
            ]
            .spacing(theme.px(8.0))
            .into()
        }
        None => say(theme, dict.t("follow.items.noCalc"), Fs::Sm, tk::MUTED).into(),
    };
    panel(theme, head.into(), body.into(), Some(foot), beside)
}

/// Os pontos passivos numa linha: os que entram e o total (no lugar da árvore desenhada do `upstream`, que fica para
/// depois).
pub(super) fn point_line<'a>(theme: Theme, dict: Dictionary, points: CardPoints) -> Element<'a, Message> {
    let line = if points.first || points.added == 0 {
        count(dict, "follow.points.all", points.total)
    } else {
        format!("{} · {}", count(dict, "follow.points.plus", points.added), count(dict, "follow.tree.total", points.total))
    };
    say(theme, line, Fs::Sm, tk::MUTED).into()
}

fn doll<'a>(scene: Scene<'a>, detail: &Detail, picked: Option<&str>) -> Element<'a, Message> {
    let Scene { theme, config, data, .. } = scene;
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
    let feet = DOLL_FEET.into_iter().fold(Row::new().spacing(gap), |line, (slot, span)| line.push(container(cell(slot, unit)).width(Length::FillPortion(span))));
    let mut body = Column::new().spacing(gap).push(grid).push(feet);

    // Os frascos e patuás numa fileira (com os vazios, para o lugar de cada um ficar sempre o mesmo); o que não tem
    // lugar no boneco nem na fileira vai depois.
    let in_grid = |slot: &str| {
        DOLL.iter().any(|column| column.iter().any(|(s, _)| *s == Some(slot))) || DOLL_FEET.iter().any(|(s, _)| *s == slot) || BELT_ROW.contains(&slot)
    };
    if detail.items.iter().any(|one| BELT_ROW.contains(&one.item.slot.as_str())) {
        let tall = theme.px(BELT_TALL);
        body = body.push(BELT_ROW.into_iter().fold(Row::new().spacing(gap), |line, slot| line.push(container(cell(slot, tall)).width(Length::FillPortion(1)))));
    }
    let others: Vec<&DollItem> = detail.items.iter().filter(|one| !in_grid(&one.item.slot)).collect();
    if !others.is_empty() {
        let mut line = Row::new().spacing(gap);
        for one in others {
            let picked_here = picked == Some(one.item.slot.as_str());
            line = line.push(container(slot_cell(theme, data, one, picked_here, unit)).width(Length::Fixed(theme.px(66.0))));
        }
        body = body.push(line.wrap().vertical_spacing(gap));
    }
    body.into()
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
    let face = container(face).width(Length::Fill).height(Length::Fill).align_x(iced::alignment::Horizontal::Center).align_y(iced::alignment::Vertical::Center);
    // O que troca na etapa leva o ponto da legenda, no canto.
    let dot = is_new.then(|| container(look::dot(theme, tk::COPPER_2)).width(Length::Fill).align_x(iced::alignment::Horizontal::Right));
    button(iced::widget::stack![face].push(dot))
        .width(Length::Fill)
        .height(Length::Fixed(height))
        .padding(theme.px(4.0))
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
    let side = theme.px(42.0);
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
