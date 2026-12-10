//! O card da "Minha build" por cima do jogo (Alt+B) e o aviso de etapa nova — porte do `follow-card.component.html`
//! e do aviso (`notice`) do `upstream` (MIT).
//!
//! O card: a alça, o nome da build e o fechar; a etapa à vista, com as setas para a anterior e a próxima (no
//! `upstream` são Q e E, que também chegam ao jogo; aqui é clique), o "você está aqui" ou o "voltar ao meu nível", a
//! faixa de níveis e a barra do caminho até a próxima etapa; os grupos de gemas, com a cor de cada gema e o "nova"
//! no que entrou nesta etapa; as gemas que saíram; os pontos de passiva; os itens; as notas; o que a próxima etapa
//! traz. Um clique no nome de uma gema a copia (para colar na busca do vendedor ou do baú).
//!
//! O aviso aparece no alto quando o personagem sobe de nível e entra numa etapa nova, e some sozinho (quem conta o
//! tempo é a janela principal). O título dele esfria da brasa uma vez: é um acontecimento, não um enfeite que fica.

use iced::widget::{button, column, container, image, row, text, Column, Row, Space};
use iced::{Alignment, Border, Color, Element, Length, Padding, Size};

use gde_core::follow::card::{BuildCard, CardCommand, CardGem, CardGroup, CardItem, GemColor};
use gde_core::pob::slot_name;
use gde_core::tools::WidgetCommand;
use gde_core::Dictionary;

use crate::motion::{self, Pace};
use crate::overlays::measure;
use crate::overlays::widget::{u, Message, WidgetsFrame};
use crate::overlays::widget_alarm::{bar, card, head};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quantos caracteres das notas o card mostra: o resto está na aba Builds.
const NOTES_SHOWN: usize = 600;

fn command(command: CardCommand) -> Message {
    Message::Do(WidgetCommand::Build(command))
}

/// A cor de uma gema, pelos tokens do tema (as cores dos atributos no jogo).
pub(crate) const fn gem_color(color: GemColor) -> Color {
    match color {
        GemColor::Red => tk::TAG_FIRE,
        GemColor::Green => tk::TAG_EVASION,
        GemColor::Blue => tk::TAG_COLD,
        GemColor::White => tk::TEXT_2,
    }
}

/// A cor do nome do item pela raridade, como na janela de preço.
pub(crate) fn rarity_color(rarity: &str) -> Color {
    match rarity {
        "magic" => tk::BLUE,
        "rare" => tk::EDGE,
        "unique" => tk::COPPER_2,
        _ => tk::TEXT,
    }
}

/// Um rótulo de seção: versal espaçada.
fn caption<'a>(theme: Theme, label: String, extra: Option<String>) -> Element<'a, Message> {
    let mut line = row![text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER)]
        .spacing(u(8.0))
        .align_y(Alignment::Center);
    if let Some(extra) = extra {
        line = line.push(text(extra).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED));
    }
    line.into()
}

fn say<'a>(theme: Theme, words: impl text::IntoFragment<'a>, fs: Fs, color: Color) -> text::Text<'a> {
    text(words).font(tk::body_font()).size(theme.fs(fs)).color(color)
}

/// A seta de trocar de etapa: com destino, recebe clique; sem, fica apagada.
fn arrow<'a>(theme: Theme, icon: Icon, to: Option<CardCommand>) -> Element<'a, Message> {
    let color = if to.is_some() { tk::TEXT_2 } else { tk::LINE_2 };
    let btn = widgets::ghost_btn(theme, icon, u(15.0), Size::new(u(30.0), u(30.0)), color, to.map(command));
    measure::hit(btn)
}

/// Uma etiqueta pequena (o "nova", o "você está aqui").
fn tag<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Message> {
    container(text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(color))
        .padding(Padding::from([u(1.0), u(6.0)]))
        .style(move |_| container::Style {
            border: Border { color: tk::with_alpha(color, 0.5), width: 1.0, radius: u(4.0).into() },
            ..Default::default()
        })
        .into()
}

/// A figura da gema, se houver; senão, um losango na cor dela.
fn gem_mark<'a>(theme: Theme, gem: &CardGem, side: f32) -> Element<'a, Message> {
    if let Some(handle) = gem.icon.as_deref().and_then(crate::game_icons::by_path) {
        return image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into();
    }
    widgets::glyph(theme, Icon::Gem, side * 0.8, gem_color(gem.color))
}

/// O nome da gema, que copia ao clicar.
fn gem_name<'a>(theme: Theme, gem: &CardGem, fs: Fs, color: Color) -> Element<'a, Message> {
    let name = gem.name.clone();
    let label = text(gem.name.clone()).font(tk::body_font()).size(theme.fs(fs));
    let copy = button(label)
        .padding(0)
        .on_press(command(CardCommand::Copy(name)))
        .style(move |_, status| button::Style {
            text_color: if Touch::of(status).lit() { tk::EMBER } else { color },
            ..Default::default()
        });
    measure::hit(copy)
}

fn group<'a>(theme: Theme, dict: Dictionary, group: &CardGroup) -> Element<'a, Message> {
    let dim = |color: Color| if group.enabled { color } else { tk::with_alpha(color, 0.55) };
    let mut lines = Column::new().spacing(u(4.0));
    if let Some(head) = &group.head {
        let mut line = row![gem_mark(theme, head, u(22.0)), gem_name(theme, head, Fs::Sm, dim(gem_color(head.color)))]
            .spacing(u(8.0))
            .align_y(Alignment::Center);
        if head.is_new {
            line = line.push(tag(theme, dict.t("follow.new"), tk::EMBER));
        }
        if !group.enabled {
            line = line.push(say(theme, dict.t("follow.off"), Fs::Xs, tk::MUTED));
        }
        lines = lines.push(line);
    }
    if !group.rest.is_empty() {
        let mut supports = Row::new().spacing(u(10.0));
        for gem in &group.rest {
            let mut one = row![
                widgets::glyph(theme, Icon::Gem, u(11.0), gem_color(gem.color)),
                gem_name(theme, gem, Fs::Xs, dim(if gem.is_new { tk::TEXT } else { tk::TEXT_2 })),
            ]
            .spacing(u(4.0))
            .align_y(Alignment::Center);
            if gem.is_new {
                one = one.push(say(theme, "•", Fs::Xs, tk::EMBER));
            }
            supports = supports.push(one);
        }
        let indent = if group.head.is_some() { u(30.0) } else { 0.0 };
        lines = lines.push(
            container(supports.wrap().vertical_spacing(u(4.0))).padding(Padding { left: indent, ..Padding::ZERO }),
        );
    }
    lines.into()
}

fn item<'a>(theme: Theme, dict: Dictionary, game: gde_core::config::GameNames, item: &CardItem) -> Element<'a, Message> {
    let slot = slot_name(&gde_core::follow::slot_pob_name(&item.slot), game);
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    let name = if name.is_empty() { dict.t("follow.item.unnamed") } else { name };
    row![
        container(say(theme, slot, Fs::Xs, tk::MUTED)).width(Length::Fixed(u(96.0))),
        say(theme, name, Fs::Sm, rarity_color(&item.rarity)).width(Length::Fill),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center)
    .into()
}

/// A faixa de níveis da etapa: "Níveis 15–28", "A partir do nível 15", ou nada.
fn levels(dict: Dictionary, start: Option<u32>, end: Option<u32>) -> Option<String> {
    match (start, end) {
        (Some(start), Some(end)) if end > start => {
            Some(dict.tp("follow.levels", &[("from", &start.to_string()), ("to", &end.to_string())]))
        }
        (Some(start), _) => Some(dict.tp("follow.levelFrom", &[("from", &start.to_string())])),
        _ => None,
    }
}

fn stage_title(dict: Dictionary, title: &str, index: usize) -> String {
    if title.is_empty() {
        dict.tp("follow.stageN", &[("n", &(index + 1).to_string())])
    } else {
        title.to_owned()
    }
}

/// O card inteiro.
pub fn view<'a>(theme: Theme, dict: Dictionary, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let Some(build) = &frame.build else { return Space::new().into() };
    let mut body = Column::new()
        .spacing(u(12.0))
        .padding(Padding { top: u(10.0), right: u(14.0), bottom: u(12.0), left: u(14.0) });
    body = body.push(stage_head(theme, dict, build));

    if !build.groups.is_empty() {
        let count = dict.tp("follow.groups", &[("n", &build.groups.len().to_string())]);
        let mut gems = Column::new().spacing(u(8.0)).push(caption(theme, dict.t("follow.gems"), Some(count)));
        for one in &build.groups {
            gems = gems.push(group(theme, dict, one));
        }
        if !build.removed.is_empty() {
            let gone = dict.tp("follow.removed", &[("gems", &build.removed.join(", "))]);
            gems = gems.push(say(theme, gone, Fs::Xs, tk::MUTED));
        }
        body = body.push(gems);
    }

    if let Some(points) = build.points {
        let line = if points.first {
            dict.tp("follow.points.total", &[("n", &points.total.to_string())])
        } else {
            dict.tp("follow.points.added", &[("n", &points.added.to_string()), ("total", &points.total.to_string())])
        };
        body = body.push(
            // O título (o nome oficial, comprido em português) em cima e o número embaixo, sem espremer os dois.
            column![caption(theme, dict.t("follow.tree"), None), say(theme, line, Fs::Sm, tk::TEXT_2)].spacing(u(4.0)),
        );
    }

    if !build.items.is_empty() {
        let mut items = Column::new().spacing(u(4.0)).push(caption(theme, dict.t("follow.items"), None));
        for one in &build.items {
            items = items.push(item(theme, dict, frame.names, one));
        }
        body = body.push(items);
    }

    if !build.notes.trim().is_empty() {
        let mut notes: String = build.notes.chars().take(NOTES_SHOWN).collect();
        if notes.len() < build.notes.len() {
            notes.push('…');
        }
        body = body.push(column![caption(theme, dict.t("follow.notes"), None), say(theme, notes, Fs::Xs, tk::TEXT_2)].spacing(u(4.0)));
    }

    if let Some(next) = &build.next {
        let when = match next.level {
            Some(level) => dict.tp("follow.next.at", &[("n", &level.to_string())]),
            None => dict.t("follow.next"),
        };
        let mut what = Vec::new();
        if let Some(skill) = &next.skill {
            what.push(skill.name.clone());
        }
        if next.other_gems > 0 {
            what.push(dict.tp("follow.next.gems", &[("n", &next.other_gems.to_string())]));
        }
        if next.points > 0 {
            what.push(dict.tp("follow.next.points", &[("n", &next.points.to_string())]));
        }
        let mut line = Column::new().spacing(u(2.0)).push(caption(theme, when, None));
        if !what.is_empty() {
            line = line.push(say(theme, what.join(" · "), Fs::Sm, tk::TEXT_2));
        }
        body = body.push(container(line).padding(Padding { top: u(2.0), ..Padding::ZERO }));
    }

    if !build.key.trim().is_empty() {
        body = body.push(say(theme, dict.tp("follow.foot", &[("key", build.key.trim())]), Fs::Xs, tk::MUTED));
    }

    let title = dict.tp("follow.card.title", &[("name", &build.build)]);
    card(
        column![head(theme, Icon::Layers, title, command(CardCommand::Close)), widgets::hairline(tk::LINE), body],
        tk::LINE_2,
    )
}

/// A etapa à vista: as setas, o título, onde ela fica e a barra até a próxima.
fn stage_head<'a>(theme: Theme, dict: Dictionary, build: &'a BuildCard) -> Element<'a, Message> {
    let title = stage_title(dict, &build.stage, build.index);
    let position = dict.tp("follow.position", &[("n", &(build.index + 1).to_string()), ("total", &build.total.to_string())]);
    let mut facts = vec![position];
    if let Some(range) = levels(dict, build.start, build.end) {
        facts.push(range);
    }
    if let Some(level) = build.level {
        facts.push(dict.tp("follow.yourLevel", &[("n", &level.to_string())]));
    }
    let middle = column![
        text(title).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
        say(theme, facts.join(" · "), Fs::Xs, tk::MUTED),
    ]
    .spacing(u(2.0))
    .width(Length::Fill);
    let top = row![
        arrow(theme, Icon::ChevronLeft, build.can_prev().then_some(CardCommand::Prev)),
        middle,
        arrow(theme, Icon::ChevronRight, build.can_next().then_some(CardCommand::Next)),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center);
    let mut head = Column::new().spacing(u(8.0)).push(top);
    if build.here {
        if build.level.is_some() {
            head = head.push(tag(theme, dict.t("follow.here"), tk::OK));
        }
    } else {
        let back = widgets::link(theme, dict.t("follow.backHere"), command(CardCommand::Here));
        head = head.push(measure::hit(back));
    }
    if let Some(progress) = build.progress {
        head = head.push(bar((progress * 100.0).round() as u32, tk::COPPER));
    }
    head.into()
}

/// O aviso de etapa nova.
pub fn notice<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let Some(notice) = &frame.notice else { return Space::new().into() };
    let stage = stage_title(dict, &notice.stage, notice.index);
    let headline = dict.tp("follow.notice.title", &[("n", &notice.level.to_string()), ("stage", &stage)]);
    // O título esfria da brasa uma vez a cada aviso novo.
    let headline = motion::reveal(pace, motion::key(notice.serial), text(headline).font(tk::title_font()).size(theme.fs(Fs::Md)))
        .cool(tk::TITLE);
    let close = widgets::ghost_btn(
        theme,
        Icon::Hide,
        u(14.0),
        Size::new(u(30.0), u(28.0)),
        tk::MUTED,
        Some(command(CardCommand::CloseNotice)),
    );
    let mut body = Column::new().spacing(u(6.0)).push(
        row![
            widgets::glyph(theme, Icon::Layers, u(17.0), tk::COPPER_2),
            container(headline).width(Length::Fill),
            measure::hit(close),
        ]
        .spacing(u(10.0))
        .align_y(Alignment::Center),
    );
    for line in notice.lines.iter().take(4) {
        let mut one = row![gem_mark(theme, &line.skill, u(18.0))].spacing(u(6.0)).align_y(Alignment::Center);
        let name = if line.is_new { dict.tp("follow.notice.newSkill", &[("gem", &line.skill.name)]) } else { line.skill.name.clone() };
        one = one.push(say(theme, name, Fs::Sm, gem_color(line.skill.color)));
        if !line.supports.is_empty() {
            let names: Vec<&str> = line.supports.iter().map(|gem| gem.name.as_str()).collect();
            one = one.push(say(theme, format!("+ {}", names.join(", ")), Fs::Xs, tk::TEXT_2));
        }
        body = body.push(one);
    }
    let mut extra = Vec::new();
    if notice.added_nodes > 0 {
        extra.push(dict.tp("follow.next.points", &[("n", &notice.added_nodes.to_string())]));
    }
    if !notice.removed.is_empty() {
        extra.push(dict.tp("follow.removed", &[("gems", &notice.removed.join(", "))]));
    }
    if !notice.key.trim().is_empty() {
        extra.push(dict.tp("follow.notice.key", &[("key", notice.key.trim())]));
    }
    if !extra.is_empty() {
        body = body.push(say(theme, extra.join(" · "), Fs::Xs, tk::MUTED));
    }
    let content = container(body).padding(Padding { top: u(8.0), right: u(8.0), bottom: u(10.0), left: u(14.0) });
    // O aviso não se arrasta: o mouse passa por ele, menos no fechar.
    card(content, tk::COPPER_DIM)
}

#[cfg(test)]
mod testes {
    use gde_core::{Dictionary, UiLang};

    /// Toda chave do card e do aviso existe nos dois idiomas.
    #[test]
    fn as_chaves_do_card_existem() {
        let chaves = [
            "follow.new",
            "follow.off",
            "follow.item.unnamed",
            "follow.levels",
            "follow.levelFrom",
            "follow.stageN",
            "follow.groups",
            "follow.gems",
            "follow.removed",
            "follow.points.total",
            "follow.points.added",
            "follow.tree",
            "follow.items",
            "follow.notes",
            "follow.next.at",
            "follow.next",
            "follow.next.gems",
            "follow.next.points",
            "follow.foot",
            "follow.card.title",
            "follow.position",
            "follow.yourLevel",
            "follow.here",
            "follow.backHere",
            "follow.notice.title",
            "follow.notice.newSkill",
            "follow.notice.key",
        ];
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in chaves {
                assert_ne!(dict.t(chave), chave, "{chave} falta em {lang:?}");
            }
        }
    }
}
