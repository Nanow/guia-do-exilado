//! O card da "Minha build" por cima do jogo (Alt+B) e o aviso de etapa nova — porte do `follow-card.component.html`
//! e do aviso (`notice`) do `upstream` (MIT), no desenho do canvas "Overlays da build — card e aviso" (10/12/2026).
//!
//! O card: o cabeçalho com o nome da build e o fechar, que arrasta o card como a barra de título de uma janela (até
//! 10/12/2026 era uma alça à esquerda); a etapa à vista, com as setas para a anterior e a próxima (no
//! `upstream` são Q e E, que também chegam ao jogo; aqui é clique), o "você" ao lado do nome dela ou o "voltar ao meu
//! nível", a faixa de níveis e a barra do caminho até a próxima etapa, com o seu nível e onde a próxima começa; os
//! grupos de gemas, que abrem e fecham (abre sozinho o que muda na etapa), com o "nova" no que entrou; as gemas que
//! saem; os pontos de passiva; os itens pela figura, com os atributos ao passar o mouse; as notas, fechadas na
//! primeira linha; o que a próxima etapa traz. Um clique no nome de uma gema a copia (para colar na busca do vendedor
//! ou do baú). O que não cabe na altura da tela rola por dentro, embaixo do cabeçalho, que fica sempre à vista.
//!
//! O aviso aparece no alto quando o personagem sobe de nível e entra numa etapa nova, e some sozinho (quem conta o
//! tempo é a janela principal). O título dele esfria da brasa uma vez: é um acontecimento, não um enfeite que fica.

use std::time::Duration;

use iced::border::Radius;
use iced::widget::{button, column, container, hover, image, row, scrollable, text, tooltip, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Size};

use gde_core::config::GameNames;
use gde_core::follow::card::{BuildCard, CardCommand, CardGem, CardGroup, CardItem, CardNext, CardPoints, GemColor, NoticeLine};
use gde_core::pob::slot_name;
use gde_core::tools::{WidgetCommand, WidgetKind};
use gde_core::Dictionary;

use crate::motion::{self, Pace};
use crate::overlays::measure;
use crate::overlays::widget::{u, Message, WidgetsFrame};
use crate::overlays::widget_alarm::{bar, card, head, HEAD};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// A largura do card e a do aviso em pixels de uma tela de 1440p, a régua do [`u`] (as do `Overlay`).
const CARD_PX: f32 = 504.0;
const NOTICE_PX: f32 = 528.0;
/// Quanto um caractere ocupa, em média, na serifada do corpo, nos títulos e na versal espaçada (em "em").
const LETTER_EM: f32 = 0.47;
const TITLE_EM: f32 = 0.62;
const CAPS_EM: f32 = 0.75;
/// Quantos suportes aparecem, pela figura, na linha do grupo fechado.
const THUMBS: usize = 5;
/// O quadrado de um item: a casa inteira (com o nome embaixo) e o quadro da figura.
const TILE: f32 = 88.0;
const SQUARE: f32 = 52.0;
/// As linhas do aviso; as outras viram "e mais N grupos mudam".
const NOTICE_LINES: usize = 4;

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

/// Quantas letras cabem em `width` com o texto do tamanho `size` (os dois na medida do overlay).
fn letters(width: f32, size: f32, em: f32) -> usize {
    ((width / (size * em)).floor() as usize).max(4)
}

/// "1 grupo" / "3 grupos": a chave `.one` no singular.
fn count(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.one"))
    } else {
        dict.tp(key, &[("n", &n.to_string())])
    }
}

/// Um rótulo de seção: versal espaçada em cobre.
fn caption<'a>(theme: Theme, label: &str) -> text::Text<'a> {
    text(tk::spaced(&label.to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Xs))
        .color(tk::COPPER)
        .wrapping(text::Wrapping::None)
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

/// O "nova" em verde, como na aba "Minha build".
fn new_tag<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    widgets::state_pill(theme, dict.t("follow.new").to_uppercase(), Fs::Xs, tk::OK)
}

/// A figura da gema, se houver; senão, um losango na cor dela.
fn gem_mark<'a>(theme: Theme, gem: &CardGem, side: f32) -> Element<'a, Message> {
    if let Some(handle) = gem.icon.as_deref().and_then(crate::game_icons::by_path) {
        return image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into();
    }
    container(widgets::glyph(theme, Icon::Gem, side * 0.75, gem_color(gem.color)))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .into()
}

/// O nome da gema, que copia ao clicar. Comprido, termina em "…".
fn gem_name<'a>(theme: Theme, gem: &CardGem, fs: Fs, color: Color, max: usize) -> Element<'a, Message> {
    let label = text(widgets::ellipsis(&gem.name, max)).font(tk::body_font()).size(theme.fs(fs)).wrapping(text::Wrapping::None);
    let copy = button(label)
        .padding(0)
        .on_press(command(CardCommand::Copy(gem.name.clone())))
        .style(move |_, status| button::Style {
            text_color: if Touch::of(status).lit() { tk::EMBER } else { color },
            ..Default::default()
        });
    measure::hit(copy)
}

/// "Saem:" em vermelho e as gemas que saem, numa linha própria.
fn out_line<'a>(theme: Theme, dict: Dictionary, gems: &[String]) -> Element<'a, Message> {
    row![
        widgets::glyph(theme, Icon::Minus, u(16.0), tk::DANGER),
        say(theme, dict.t("follow.out"), Fs::Xs, tk::DANGER).wrapping(text::Wrapping::None),
        say(theme, gems.join(", "), Fs::Xs, tk::TEXT_2).width(Length::Fill),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center)
    .into()
}

/// Uma caixa de dentro do card: o fundo mais escuro e a borda fina.
fn inset(_: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(tk::BG_2)),
        border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

// ───────────────────────── a etapa ─────────────────────────

/// A faixa de níveis da etapa: "níveis 15 a 28", "a partir do nível 15", ou nada.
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

/// O "Voltar ao meu nível (Act 2)": a pílula que traz o card de volta à etapa do nível.
fn back_link<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    let face = row![
        widgets::glyph(theme, Icon::ArrowLeft, u(13.0), tk::COPPER_2),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).wrapping(text::Wrapping::None),
    ]
    .spacing(u(6.0))
    .align_y(Alignment::Center);
    let link = button(face).padding(Padding::from([u(3.0), u(10.0)])).on_press(command(CardCommand::Here)).style(|_, status| {
        let lit = Touch::of(status).lit();
        button::Style {
            background: lit.then_some(Background::Color(tk::with_alpha(tk::COPPER, 0.14))),
            text_color: if lit { tk::EMBER } else { tk::COPPER_2 },
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        }
    });
    measure::hit(link)
}

/// A etapa à vista: as setas, o título com o "você", onde ela fica, e a barra até a próxima com o que ela mede.
fn stage_head<'a>(theme: Theme, dict: Dictionary, build: &'a BuildCard, width: f32) -> Element<'a, Message> {
    let you = build.here && build.level.is_some();
    let room = width - u(30.0 + 8.0) * 2.0 - if you { u(8.0 + 54.0) } else { 0.0 };
    let title = widgets::ellipsis(&stage_title(dict, &build.stage, build.index), letters(room, theme.fs(Fs::Md), TITLE_EM));
    let mut name = Row::new()
        .spacing(u(8.0))
        .align_y(Alignment::Center)
        .push(text(title).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).wrapping(text::Wrapping::None));
    if you {
        name = name.push(widgets::state_pill(theme, dict.t("follow.you"), Fs::Xs, tk::OK));
    }
    let position = dict.tp("follow.position", &[("n", &(build.index + 1).to_string()), ("total", &build.total.to_string())]);
    let mut facts = vec![position];
    if let Some(range) = levels(dict, build.start, build.end) {
        facts.push(range);
    }
    let middle = column![name, say(theme, facts.join(" · "), Fs::Xs, tk::MUTED)].spacing(u(2.0)).width(Length::Fill);
    let top = row![
        arrow(theme, Icon::ChevronLeft, build.can_prev().then_some(CardCommand::Prev)),
        middle,
        arrow(theme, Icon::ChevronRight, build.can_next().then_some(CardCommand::Next)),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center);
    let mut head = Column::new().spacing(u(8.0)).push(top);
    if !build.here {
        let home = stage_title(dict, &build.home_stage, build.home_index);
        head = head.push(back_link(theme, dict.tp("follow.backTo", &[("stage", &home)])));
    }
    if let Some(progress) = build.progress {
        // A barra diz o que mede: de um lado o seu nível, do outro onde a próxima etapa começa.
        let mut legend = Row::new().spacing(u(8.0)).align_y(Alignment::Center);
        let level = build.level.map(|n| dict.tp("follow.bar.level", &[("n", &n.to_string())])).unwrap_or_default();
        legend = legend.push(say(theme, level, Fs::Xs, tk::MUTED).width(Length::Fill));
        if let Some((next, at)) = build.next.as_ref().and_then(|next| next.level.map(|at| (next, at))) {
            let stage = stage_title(dict, &next.title, build.index + 1);
            legend = legend.push(say(theme, dict.tp("follow.bar.next", &[("stage", &stage), ("n", &at.to_string())]), Fs::Xs, tk::MUTED));
        }
        head = head.push(column![bar((progress * 100.0).round() as u32, tk::COPPER), legend].spacing(u(4.0)));
    }
    head.into()
}

// ───────────────────────── as gemas ─────────────────────────

/// Um suporte do grupo aberto: a figura, o nome (que copia) e o "nova".
fn support<'a>(theme: Theme, dict: Dictionary, gem: &CardGem, width: f32, on: bool) -> Element<'a, Message> {
    let color = if on { gem_color(gem.color) } else { tk::with_alpha(gem_color(gem.color), 0.55) };
    let room = width - u(18.0 + 6.0) - if gem.is_new { u(6.0 + 52.0) } else { 0.0 };
    let mut line = row![gem_mark(theme, gem, u(18.0)), gem_name(theme, gem, Fs::Xs, color, letters(room, theme.fs(Fs::Xs), LETTER_EM))]
        .spacing(u(6.0))
        .align_y(Alignment::Center);
    if gem.is_new {
        line = line.push(new_tag(theme, dict));
    }
    line.into()
}

/// Um grupo de gemas: fechado, a habilidade e a figura dos suportes; aberto, os suportes em duas colunas. Um clique na
/// linha abre e fecha; no nome da gema, copia.
fn group<'a>(theme: Theme, dict: Dictionary, index: usize, group: &CardGroup, width: f32) -> Element<'a, Message> {
    let on = group.enabled;
    let dim = move |color: Color| if on { color } else { tk::with_alpha(color, 0.55) };
    let color = group.head.as_ref().map_or(tk::TEXT_2, |head| gem_color(head.color));
    let new_head = group.head.as_ref().is_some_and(|head| head.is_new);
    let foldable = !group.rest.is_empty();
    let thumbs = if group.open { 0 } else { group.rest.len().min(THUMBS) };
    let side = u(24.0);

    // O que sobra para o nome: a caixa menos o recuo, a figura, a seta e o que mais estiver na linha.
    let used = u(10.0) * 2.0
        + side
        + u(10.0)
        + if foldable { u(10.0 + 12.0) } else { 0.0 }
        + if thumbs > 0 { u(10.0) + thumbs as f32 * u(18.0 + 3.0) } else { 0.0 }
        + if new_head { u(10.0 + 52.0) } else { 0.0 }
        + if on { 0.0 } else { u(10.0 + 64.0) };
    let max = letters(width - used, theme.fs(Fs::Sm), LETTER_EM);
    let picture: Element<'a, Message> = match &group.head {
        Some(head) => gem_mark(theme, head, side),
        None => container(widgets::glyph(theme, Icon::Diamond, side * 0.6, tk::COPPER))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into(),
    };
    let name: Element<'a, Message> = match &group.head {
        Some(head) => gem_name(theme, head, Fs::Sm, dim(color), max),
        None => say(theme, count(dict, "follow.sum.supports", group.rest.len()), Fs::Sm, dim(tk::TEXT_2))
            .wrapping(text::Wrapping::None)
            .into(),
    };
    let mut line = row![picture, container(name).width(Length::Fill).clip(true)].spacing(u(10.0)).align_y(Alignment::Center);
    if new_head {
        line = line.push(new_tag(theme, dict));
    }
    if !on {
        line = line.push(say(theme, dict.t("follow.off"), Fs::Xs, tk::MUTED).wrapping(text::Wrapping::None));
    }
    if thumbs > 0 {
        let pics = group.rest.iter().take(THUMBS).fold(Row::new().spacing(u(3.0)), |pics, gem| pics.push(gem_mark(theme, gem, u(18.0))));
        line = line.push(pics);
    }
    if foldable {
        let chevron = if group.open { Icon::ChevronDown } else { Icon::ChevronRight };
        line = line.push(widgets::glyph(theme, chevron, u(12.0), tk::MUTED));
    }
    let face = button(line)
        .width(Length::Fill)
        .padding(Padding::from([u(6.0), u(10.0)]))
        .on_press_maybe(foldable.then(|| command(CardCommand::Group(index))))
        .style(move |_, status| {
            let strength = if Touch::of(status).lit() { 0.24 } else { 0.14 };
            button::Style {
                background: Some(tk::horizontal(&[(0.0, tk::with_alpha(color, strength)), (1.0, tk::with_alpha(color, 0.0))])),
                text_color: tk::TEXT,
                ..Default::default()
            }
        });
    let mut lines = Column::new().push(if foldable { measure::hit(face) } else { face.into() });
    if group.open && foldable {
        // Os suportes em duas colunas, alinhados embaixo do nome da habilidade.
        let pad = Padding { top: u(7.0), right: u(12.0), bottom: u(9.0), left: u(44.0) };
        let cell = (width - pad.left - pad.right - u(16.0)) / 2.0;
        let grid = group.rest.chunks(2).fold(Column::new().spacing(u(6.0)).padding(pad), |grid, pair| {
            let mut cells = Row::new().spacing(u(16.0));
            for gem in pair {
                cells = cells.push(container(support(theme, dict, gem, cell, on)).width(Length::Fill));
            }
            if pair.len() == 1 {
                cells = cells.push(Space::new().width(Length::Fill));
            }
            grid.push(cells)
        });
        lines = lines.push(widgets::hairline(tk::LINE)).push(grid);
    }
    container(lines).width(Length::Fill).clip(true).style(inset).into()
}

/// As gemas da etapa: o rótulo, quantos grupos e o "Abrir todos"; os grupos; as gemas que saem.
fn gems<'a>(theme: Theme, dict: Dictionary, build: &'a BuildCard, width: f32) -> Element<'a, Message> {
    let mut top = row![caption(theme, &dict.t("follow.gems")), say(theme, count(dict, "follow.groups", build.groups.len()), Fs::Xs, tk::MUTED)]
        .spacing(u(8.0))
        .align_y(Alignment::Center);
    let foldable: Vec<&CardGroup> = build.groups.iter().filter(|group| !group.rest.is_empty()).collect();
    if !foldable.is_empty() {
        let all_open = foldable.iter().all(|group| group.open);
        let label = if all_open { dict.t("follow.gems.closeAll") } else { dict.t("follow.gems.openAll") };
        let all = button(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).wrapping(text::Wrapping::None))
            .padding(Padding::from([u(1.0), u(10.0)]))
            .on_press(command(CardCommand::Groups(!all_open)))
            .style(|_, status| button::Style {
                text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::MUTED },
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            });
        top = top.push(Space::new().width(Length::Fill)).push(measure::hit(all));
    }
    let mut list = Column::new().spacing(u(6.0)).push(top);
    for (index, one) in build.groups.iter().enumerate() {
        list = list.push(group(theme, dict, index, one, width));
    }
    if !build.removed.is_empty() {
        list = list.push(out_line(theme, dict, &build.removed));
    }
    list.into()
}

// ───────────────────────── o resto do card ─────────────────────────

/// "+24 passive skill points nesta etapa · 42 no total" (na primeira etapa com árvore, só o que entrou).
fn points_line(dict: Dictionary, points: CardPoints) -> String {
    if points.first {
        count(dict, "follow.points.plus", points.total)
    } else if points.added > 0 {
        format!("{} · {}", count(dict, "follow.points.plus", points.added), count(dict, "follow.tree.total", points.total))
    } else {
        count(dict, "follow.points.all", points.total)
    }
}

fn item_name(dict: Dictionary, item: &CardItem) -> String {
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    if name.is_empty() {
        dict.t("follow.item.unnamed")
    } else {
        name
    }
}

/// A ficha do item, ao passar o mouse: o nome na cor da raridade, o lugar e a raridade, e os atributos que o autor pôs
/// na build (os implícitos primeiro, separados por um traço).
fn item_sheet<'a>(theme: Theme, dict: Dictionary, slot: String, item: &CardItem) -> Element<'a, Message> {
    let rarity = item.rarity.to_lowercase();
    let word = match rarity.as_str() {
        "normal" | "magic" | "rare" | "unique" => dict.t(&format!("follow.rarity.{rarity}")),
        _ => crate::screens::pob::look::rarity_word(&item.rarity),
    };
    let meta = if word.is_empty() { slot } else { format!("{slot} · {word}") };
    let mut body = Column::new()
        .spacing(u(7.0))
        .width(Length::Fixed(u(280.0)))
        .push(column![say(theme, item_name(dict, item), Fs::Md, rarity_color(&rarity)), say(theme, meta, Fs::Xs, tk::MUTED)].spacing(u(1.0)))
        .push(widgets::hairline(tk::LINE));
    let cut = item.implicit_count.min(item.mods.len());
    let (implicits, explicits) = item.mods.split_at(cut);
    if item.mods.is_empty() {
        body = body.push(say(theme, dict.t("follow.items.noMods"), Fs::Xs, tk::MUTED));
    }
    for line in implicits {
        body = body.push(say(theme, line.clone(), Fs::Sm, tk::TEXT_2));
    }
    if !implicits.is_empty() && !explicits.is_empty() {
        body = body.push(widgets::hairline(tk::LINE));
    }
    for line in explicits {
        body = body.push(say(theme, line.clone(), Fs::Sm, tk::TEXT_2));
    }
    container(body)
        .padding(Padding::from([u(10.0), u(12.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um item: a figura num quadro com a borda da raridade, o nome e o lugar embaixo. Com o mouse em cima, a borda acende
/// e a ficha dos atributos abre por cima.
fn item_tile<'a>(theme: Theme, dict: Dictionary, game: GameNames, item: &CardItem) -> Element<'a, Message> {
    let rarity = rarity_color(&item.rarity.to_lowercase());
    let slot = slot_name(&gde_core::follow::slot_pob_name(&item.slot), game);
    let picture: Element<'a, Message> = match item.icon.as_deref().and_then(crate::game_icons::by_path) {
        Some(handle) => image(handle)
            .width(Length::Fixed(u(SQUARE - 8.0)))
            .height(Length::Fixed(u(SQUARE - 8.0)))
            .content_fit(iced::ContentFit::Contain)
            .into(),
        None => widgets::glyph(theme, Icon::Bag, u(20.0), tk::with_alpha(tk::TEXT_2, 0.7)),
    };
    let square = |content: Element<'a, Message>, edge: Color, fill: Color| {
        container(content)
            .width(Length::Fixed(u(SQUARE)))
            .height(Length::Fixed(u(SQUARE)))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(fill)),
                border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
    };
    let max = letters(u(TILE), theme.fs(Fs::Xs), LETTER_EM);
    let face = column![
        square(picture, tk::with_alpha(rarity, 0.45), tk::BG_2),
        say(theme, widgets::ellipsis(&item_name(dict, item), max), Fs::Xs, rarity).wrapping(text::Wrapping::None),
        say(theme, widgets::ellipsis(&slot, max), Fs::Xs, tk::MUTED).wrapping(text::Wrapping::None),
    ]
    .spacing(u(3.0))
    .width(Length::Fixed(u(TILE)))
    .align_x(Alignment::Center);
    // A borda acesa por cima do quadro, só com o mouse em cima.
    let lit = container(square(Space::new().into(), tk::COPPER_2, tk::with_alpha(tk::COPPER, 0.08)))
        .width(Length::Fixed(u(TILE)))
        .align_x(iced::alignment::Horizontal::Center);
    let sheet = item_sheet(theme, dict, slot, item);
    measure::hit(tooltip(hover(face, lit), sheet, tooltip::Position::Top).gap(u(6.0)).delay(Duration::from_millis(120)))
}

fn items<'a>(theme: Theme, dict: Dictionary, game: GameNames, build: &'a BuildCard) -> Element<'a, Message> {
    let top = row![
        caption(theme, &dict.t("follow.items")),
        say(theme, format!("{} · {}", build.items.len(), dict.t("follow.items.hover")), Fs::Xs, tk::MUTED),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center);
    let tiles: Vec<Element<'a, Message>> = build.items.iter().map(|item| item_tile(theme, dict, game, item)).collect();
    column![top, Row::with_children(tiles).spacing(u(8.0)).wrap().vertical_spacing(u(8.0))].spacing(u(8.0)).into()
}

/// As notas do autor: fechadas, o rótulo e a primeira linha; abertas, o texto inteiro numa caixa baixa que rola.
fn notes<'a>(theme: Theme, dict: Dictionary, build: &'a BuildCard, width: f32) -> Element<'a, Message> {
    let label = dict.t("follow.notes.stage");
    let mut line = Row::new().spacing(u(10.0)).align_y(Alignment::Center).push(caption(theme, &label));
    if build.notes_open {
        line = line.push(Space::new().width(Length::Fill));
    } else {
        let first = build.notes.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
        let room = width - u(20.0 + 10.0 + 10.0 + 12.0) - label.chars().count() as f32 * theme.fs(Fs::Xs) * CAPS_EM;
        let preview = say(theme, widgets::ellipsis(first, letters(room, theme.fs(Fs::Xs), LETTER_EM)), Fs::Xs, tk::MUTED);
        line = line.push(container(preview.wrapping(text::Wrapping::None)).width(Length::Fill).clip(true));
    }
    let chevron = if build.notes_open { Icon::ChevronDown } else { Icon::ChevronRight };
    line = line.push(widgets::glyph(theme, chevron, u(12.0), tk::MUTED));
    let face = button(line).width(Length::Fill).padding(Padding::from([u(8.0), u(10.0)])).on_press(command(CardCommand::Notes)).style(
        |_, status| button::Style {
            background: Some(Background::Color(if Touch::of(status).lit() { tk::PANEL_2 } else { tk::BG_2 })),
            text_color: tk::TEXT,
            ..Default::default()
        },
    );
    let mut lines = Column::new().push(measure::hit(face));
    if build.notes_open {
        let body = scrollable(
            container(say(theme, build.notes.trim(), Fs::Xs, tk::TEXT_2).width(Length::Fill))
                .padding(Padding { top: u(8.0), right: u(14.0), bottom: u(10.0), left: u(12.0) }),
        )
        .direction(widgets::slim_bar())
        .style(widgets::slim_rail);
        lines = lines.push(widgets::hairline(tk::LINE)).push(measure::hit(container(body).max_height(u(150.0))));
    }
    container(lines).width(Length::Fill).clip(true).style(inset).into()
}

/// O que a próxima etapa traz: a primeira habilidade nova, quantas gemas e quantos pontos.
fn next_box<'a>(theme: Theme, dict: Dictionary, next: &'a CardNext) -> Element<'a, Message> {
    let title = match next.level {
        Some(level) => dict.tp("follow.next.box", &[("n", &level.to_string())]),
        None => dict.t("follow.next"),
    };
    let mut what = Row::new().spacing(u(8.0)).align_y(Alignment::Center);
    if let Some(skill) = &next.skill {
        what = what.push(gem_mark(theme, skill, u(22.0))).push(gem_name(theme, skill, Fs::Sm, tk::TEXT_2, 30));
    }
    let mut rest = Vec::new();
    if next.other_gems > 0 {
        rest.push(dict.tp("follow.next.gems", &[("n", &next.other_gems.to_string())]));
    }
    if next.points > 0 {
        rest.push(count(dict, "follow.next.points", next.points));
    }
    if !rest.is_empty() {
        let joined = rest.join(" · ");
        let words = if next.skill.is_some() { format!("· {joined}") } else { joined };
        what = what.push(say(theme, words, Fs::Xs, tk::MUTED).width(Length::Fill));
    }
    container(column![caption(theme, &title), what].spacing(u(5.0)))
        .width(Length::Fill)
        .padding(Padding::from([u(9.0), u(12.0)]))
        .style(inset)
        .into()
}

/// O card inteiro.
pub fn view<'a>(theme: Theme, dict: Dictionary, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let Some(build) = &frame.build else { return Space::new().into() };
    let width = u(CARD_PX - 28.0);
    let mut body = Column::new()
        .spacing(u(14.0))
        .padding(Padding { top: u(12.0), right: u(14.0), bottom: u(12.0), left: u(14.0) })
        .push(stage_head(theme, dict, build, width));
    if !build.groups.is_empty() {
        body = body.push(gems(theme, dict, build, width));
    } else if !build.removed.is_empty() {
        body = body.push(out_line(theme, dict, &build.removed));
    }
    if let Some(points) = build.points {
        body = body.push(say(theme, points_line(dict, points), Fs::Sm, tk::TEXT_2));
    }
    if !build.items.is_empty() {
        body = body.push(items(theme, dict, frame.names, build));
    }
    if !build.notes.trim().is_empty() {
        body = body.push(notes(theme, dict, build, width));
    }
    if let Some(next) = &build.next {
        body = body.push(next_box(theme, dict, next));
    }
    if !build.key.trim().is_empty() {
        body = body.push(
            row![widgets::keycap(theme, build.key.trim().to_owned(), Fs::Xs, false), say(theme, dict.t("follow.foot"), Fs::Xs, tk::MUTED)]
                .spacing(u(6.0))
                .align_y(Alignment::Center),
        );
    }
    // O nome da build (o do Mobalytics passa de 60 letras) termina em "…", em vez de ser cortado no meio de uma letra. O
    // que sobra: o card menos o recuo, o ícone, o fechar e os dois espaços entre eles.
    let room = u(CARD_PX - 14.0 - 17.0 - 36.0 - 4.0 - 20.0);
    let title = widgets::ellipsis(&dict.tp("follow.card.title", &[("name", &build.build)]), letters(room, theme.fs(Fs::Xs), CAPS_EM));
    // Com tudo aberto o card passa da altura da tela, e a janela não passa dela: o conteúdo encosta embaixo e o que
    // sobrava era cortado em cima, o cabeçalho junto (até 10/12/2026). Agora o cabeçalho (o nome, o fechar e onde se
    // arrasta) fica sempre à vista e o resto rola por dentro, com a roda, como na janela de preço.
    let tallest = f64::from(WidgetsFrame::overlay(WidgetKind::Build).max_height(frame.screen)) / frame.zoom(WidgetKind::Build);
    let body = scrollable(body).direction(widgets::slim_bar()).style(widgets::slim_rail);
    let body = container(body).max_height((tallest as f32 - u(HEAD) - 1.0).floor().max(u(HEAD)));
    card(column![head(theme, Icon::Layers, title, command(CardCommand::Close)), widgets::hairline(tk::LINE), body], tk::LINE_2)
}

// ───────────────────────── o aviso ─────────────────────────

/// Uma linha do aviso: a habilidade, o "nova" e os suportes que entram (a figura do primeiro e os nomes).
fn notice_line<'a>(theme: Theme, dict: Dictionary, line: &NoticeLine, width: f32) -> Element<'a, Message> {
    let skill = &line.skill;
    let mut one = row![
        gem_mark(theme, skill, u(22.0)),
        say(theme, skill.name.clone(), Fs::Sm, gem_color(skill.color)).wrapping(text::Wrapping::None),
    ]
    .spacing(u(8.0))
    .align_y(Alignment::Center);
    let mut used = u(22.0 + 8.0) + skill.name.chars().count() as f32 * theme.fs(Fs::Sm) * LETTER_EM;
    if line.is_new {
        one = one.push(new_tag(theme, dict));
        used += u(8.0 + 52.0);
    }
    if let Some(first) = line.supports.first() {
        let names: Vec<&str> = line.supports.iter().map(|gem| gem.name.as_str()).collect();
        used += u(8.0 + 10.0 + 8.0 + 16.0 + 8.0);
        let max = letters((width - used).max(u(60.0)), theme.fs(Fs::Xs), LETTER_EM);
        one = one
            .push(say(theme, "+", Fs::Xs, tk::MUTED))
            .push(gem_mark(theme, first, u(16.0)))
            .push(container(say(theme, widgets::ellipsis(&names.join(", "), max), Fs::Xs, tk::TEXT_2).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true));
    }
    container(one).height(Length::Fixed(u(26.0))).align_y(iced::alignment::Vertical::Center).into()
}

/// O aviso de etapa nova.
pub fn notice<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a WidgetsFrame) -> Element<'a, Message> {
    let Some(notice) = &frame.notice else { return Space::new().into() };
    let eyebrow = dict.tp("follow.notice.eyebrow", &[("n", &notice.level.to_string())]);
    let stage = stage_title(dict, &notice.stage, notice.index);
    // O título esfria da brasa uma vez a cada aviso novo.
    let headline = motion::reveal(pace, motion::key(notice.serial), text(stage).font(tk::title_font()).size(theme.fs(Fs::Md)))
        .cool(tk::TITLE);
    let close = widgets::ghost_btn(
        theme,
        Icon::Hide,
        u(14.0),
        Size::new(u(30.0), u(28.0)),
        tk::MUTED,
        Some(command(CardCommand::CloseNotice)),
    );
    let top = row![
        widgets::glyph(theme, Icon::Layers, u(18.0), tk::COPPER_2),
        column![caption(theme, &eyebrow), headline].spacing(u(1.0)).width(Length::Fill),
        measure::hit(close),
    ]
    .spacing(u(10.0))
    .align_y(Alignment::Center);
    let width = u(NOTICE_PX - 14.0 - 8.0);
    let mut body = Column::new().spacing(u(8.0)).push(top);
    if !notice.lines.is_empty() || !notice.removed.is_empty() {
        body = body.push(widgets::hairline(tk::LINE));
    }
    for line in notice.lines.iter().take(NOTICE_LINES) {
        body = body.push(notice_line(theme, dict, line, width));
    }
    let more = notice.lines.len().saturating_sub(NOTICE_LINES);
    if more > 0 {
        let words = say(theme, count(dict, "follow.notice.more", more), Fs::Xs, tk::MUTED);
        body = body.push(container(words).padding(Padding { left: u(30.0), ..Padding::ZERO }));
    }
    if !notice.removed.is_empty() {
        body = body.push(out_line(theme, dict, &notice.removed));
    }
    // "+17 passive skill points · [Alt+B] abre o card".
    let mut foot = Row::new().spacing(u(6.0)).align_y(Alignment::Center);
    let key = notice.key.trim();
    if notice.added_nodes > 0 {
        let points = count(dict, "follow.next.points", notice.added_nodes);
        foot = foot.push(say(theme, if key.is_empty() { points } else { format!("{points} ·") }, Fs::Xs, tk::MUTED));
    }
    if !key.is_empty() {
        foot = foot.push(widgets::keycap(theme, key.to_owned(), Fs::Xs, false)).push(say(theme, dict.t("follow.notice.key"), Fs::Xs, tk::MUTED));
    }
    if notice.added_nodes > 0 || !key.is_empty() {
        body = body.push(foot);
    }
    let content = container(body).padding(Padding { top: u(10.0), right: u(8.0), bottom: u(12.0), left: u(14.0) });
    // O aviso não se arrasta: o mouse passa por ele, menos no fechar.
    card(content, tk::COPPER_DIM)
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::Motion;
    use gde_core::overlay::Screen;
    use gde_core::tools::WidgetSnapshot;
    use gde_core::UiLang;

    use crate::overlays::headless;

    /// Um card de 12 grupos de 5 suportes, com 10 itens e notas compridas; `open` abre os grupos e as notas.
    fn card_grande(open: bool) -> BuildCard {
        let gem = |name: String| CardGem { name, color: GemColor::Blue, ..CardGem::default() };
        let groups = (0..12)
            .map(|n| CardGroup {
                head: Some(gem(format!("Skill {n}"))),
                rest: (0..5).map(|m| gem(format!("Support {n}.{m}"))).collect(),
                enabled: true,
                open,
            })
            .collect();
        let items = (0..10)
            .map(|n| CardItem { slot: "weapon".into(), name: format!("Item {n}"), rarity: "rare".into(), ..CardItem::default() })
            .collect();
        BuildCard {
            build: "Exemplo".into(),
            stage: "Act 2".into(),
            index: 1,
            total: 3,
            here: true,
            groups,
            items,
            notes: "Uma linha das notas.\n".repeat(40),
            notes_open: open,
            next: Some(CardNext { level: Some(30), title: "Act 3".into(), ..CardNext::default() }),
            key: "Alt+B".into(),
            ..BuildCard::default()
        }
    }

    /// O retrato dos widgets com este card, numa tela de 1080p.
    fn quadro(card: BuildCard) -> WidgetsFrame {
        WidgetsFrame {
            snap: WidgetSnapshot::default(),
            alarm: false,
            note: false,
            lang: UiLang::PtBr,
            names: GameNames::En,
            motion: Motion::Full,
            monitor: String::new(),
            screen: Screen::new(1920, 1080),
            scale: 1.0,
            alarm_at: None,
            note_at: None,
            build: Some(card),
            notice: None,
            build_at: None,
        }
    }

    /// O tema e a largura do card, em unidades do overlay, como o processo dos overlays os escolhe.
    fn tema(frame: &WidgetsFrame) -> (Theme, f32) {
        let zoom = frame.zoom(WidgetKind::Build);
        let width = WidgetsFrame::overlay(WidgetKind::Build).width(frame.screen, frame.scale) as f32 / zoom as f32;
        (Theme::for_width(width).at(zoom as f32), width)
    }

    /// O card como o processo dos overlays o mede.
    fn medido(card: BuildCard) -> (measure::Report, f64, i32) {
        let frame = quadro(card);
        let (theme, width) = tema(&frame);
        let report = headless::measured(view(theme, frame.dict(), &frame), width);
        (report, frame.zoom(WidgetKind::Build), WidgetsFrame::overlay(WidgetKind::Build).max_height(frame.screen))
    }

    /// Com o mouse em cima de um item, a ficha com os atributos dele abre por cima do card. Até 10/12/2026 ela nunca
    /// abria: o widget que mede o overlay não passava adiante a camada de cima, que é onde o iced desenha a ficha.
    #[test]
    fn a_ficha_do_item_abre_com_o_mouse_em_cima() {
        let mut card = card_grande(false);
        card.items[0].mods = vec!["+12% to Fire Resistance".into(), "+80 to maximum Life".into()];
        card.items[0].implicit_count = 1;
        let frame = quadro(card);
        let (theme, width) = tema(&frame);
        // A casa do item: a largura dela e mais alta que o quadro da figura (o "Abrir todos" tem quase a mesma largura).
        let tile = |hit: &iced::Rectangle| (hit.width - u(TILE)).abs() < 0.01 && hit.height > u(SQUARE);
        let window = Size::new(width, 1000.0);
        let antes = headless::hover_opens(view(theme, frame.dict(), &frame), window, tile, Duration::ZERO);
        assert_eq!(antes, Some(false), "sem esperar o atraso, a ficha ainda não abriu");
        let depois = headless::hover_opens(view(theme, frame.dict(), &frame), window, tile, Duration::from_millis(250));
        assert_eq!(depois, Some(true), "a ficha abre depois do atraso");
    }

    /// Com tudo aberto o card passaria da altura da tela, e a janela não passa dela: o que sobrava era cortado em cima,
    /// com o cabeçalho (o nome, o fechar e onde se arrasta). Agora ele cabe, e o corpo rola, recebendo a roda.
    #[test]
    fn tudo_aberto_cabe_na_tela_com_o_cabecalho_a_vista() {
        let (aberto, zoom, tela) = medido(card_grande(true));
        assert!(aberto.pixels(zoom) <= tela, "o card tem {} px e a tela deixa {tela}", aberto.pixels(zoom));
        assert!(aberto.hits.iter().any(|hit| hit.height > aberto.height / 2.0), "a rolagem recebe a roda: {:?}", aberto.hits);
        // Fechado ele cabe sem rolar: só o cabeçalho e os botões recebem clique, e o resto passa para o jogo.
        let (fechado, zoom, tela) = medido(card_grande(false));
        assert!(fechado.pixels(zoom) < tela);
        assert!(fechado.hits.iter().all(|hit| hit.height < fechado.height / 2.0), "{:?}", fechado.hits);
    }

    /// Toda chave do card e do aviso existe nos dois idiomas.
    #[test]
    fn as_chaves_do_card_existem() {
        let chaves = [
            "follow.card.title",
            "follow.position",
            "follow.you",
            "follow.backTo",
            "follow.bar.level",
            "follow.bar.next",
            "follow.stageN",
            "follow.levels",
            "follow.levelFrom",
            "follow.gems",
            "follow.groups",
            "follow.groups.one",
            "follow.gems.openAll",
            "follow.gems.closeAll",
            "follow.sum.supports",
            "follow.sum.supports.one",
            "follow.new",
            "follow.off",
            "follow.out",
            "follow.tree.total",
            "follow.tree.total.one",
            "follow.points.plus",
            "follow.points.plus.one",
            "follow.points.all",
            "follow.points.all.one",
            "follow.items",
            "follow.items.hover",
            "follow.items.noMods",
            "follow.item.unnamed",
            "follow.rarity.normal",
            "follow.rarity.magic",
            "follow.rarity.rare",
            "follow.rarity.unique",
            "follow.notes.stage",
            "follow.next",
            "follow.next.box",
            "follow.next.gems",
            "follow.next.points",
            "follow.next.points.one",
            "follow.foot",
            "follow.notice.eyebrow",
            "follow.notice.more",
            "follow.notice.more.one",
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
