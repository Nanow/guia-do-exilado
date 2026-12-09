//! O card do comparador com o PoB2, por cima do jogo (Fase C4 de `docs/PLANO_COMPARADOR_POB2.md`, desenho aprovado na
//! C3).
//!
//! Mora na janela de preço: o mesmo lugar, o mesmo jeito de fechar (afastar o mouse, o ×, o atalho de novo), e os dois
//! nunca aparecem juntos. Como os outros overlays, não tem regra: recebe o [`CardView`] pronto, com todo texto já
//! traduzido e cada cor já escolhida (pelo [`Tone`]), e devolve o clique como [`PobCommand`].

use serde::{Deserialize, Serialize};

/// A cor de um trecho, pelo nome do token (a escolha é do app; o desenho só traduz para a cor).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tone {
    Ok,
    Edge,
    Muted,
    Danger,
    Warn,
    Text,
}

/// O que o jogador clicou no card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PobCommand {
    /// Mostrar o item neste slot (item de dois slots, como os anéis).
    Slot(usize),
    /// Todas as diferenças, ou só as maiores.
    More,
    /// Abrir a janela do Guia na aba PoB2.
    OpenWindow,
}

/// Tudo o que o card mostra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardView {
    /// `PoB2 · Druid`.
    pub label: String,
    /// O nome do item (vazio enquanto não há item, nos estados).
    pub title: String,
    /// A base, quando difere do nome.
    pub subtitle: String,
    /// A raridade, como a janela de preço a recebe (`Rare`, `Unique`…), para a cor do nome.
    pub rarity: String,
    pub body: CardBody,
    /// A procedência das contas (versão do PoB2 e hora da build).
    pub stamp: Option<String>,
    /// As teclas que valem com o card aberto: a tecla e o que ela faz.
    pub keys: Vec<(String, String)>,
    /// O aviso de tela cheia (o clique não chega ao card).
    pub fullscreen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CardBody {
    /// Abrindo, calculando, ou um problema.
    State(StateView),
    Verdict(Box<VerdictView>),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StateView {
    pub title: String,
    pub detail: Vec<String>,
    pub tone: Tone,
    /// Em andamento: o título vai com a varredura de espera.
    pub busy: bool,
    /// O rótulo do botão que abre a janela do Guia.
    pub open_window: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VerdictView {
    /// "Onde equipar" e uma linha por slot, quando o item cabe em mais de um.
    pub where_title: String,
    pub slots: Vec<SlotLine>,
    /// "Veredito" ou "Veredito · Anel 2".
    pub heading: String,
    pub band: String,
    pub tone: Tone,
    pub reason: String,
    /// "Substitui" e o item que sai (ou "Slot vazio"), quando o item cabe num slot só.
    pub replaces: Option<(String, String)>,
    /// Alertas: resistência que sai do máximo, requisito, linhas não lidas, versão não testada.
    pub alerts: Vec<(Tone, String)>,
    pub changes_title: String,
    /// "3 de 7".
    pub shown: String,
    pub rows: Vec<ChangeRow>,
    /// O botão "Todas as diferenças (7)" ou "Só as maiores".
    pub more: Option<String>,
    /// Notas pequenas embaixo das linhas (a resistência que continua no máximo, as diferenças na janela).
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotLine {
    pub index: usize,
    pub name: String,
    /// "substitui Gloom Band" ou "Slot vazio".
    pub detail: String,
    pub band: String,
    pub tone: Tone,
    /// "recomendado".
    pub tag: Option<String>,
    /// O slot que o veredito embaixo mostra.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChangeRow {
    pub label: String,
    pub before: String,
    pub after: String,
    /// `+12,4%`, `+38`, ou "igual".
    pub delta: String,
    pub tone: Tone,
    /// "no máximo".
    pub note: Option<String>,
}

// ───────────────────────── o desenho ─────────────────────────

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::{measure, PopupFrame};
use crate::overlays::price::{self, Message, PriceCommand, PriceFrame};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

fn go(command: PobCommand) -> Message {
    Message::Command(PriceCommand::Pob(command))
}

pub(crate) const fn color(tone: Tone) -> Color {
    match tone {
        Tone::Ok => tk::OK,
        Tone::Edge => tk::EDGE,
        Tone::Muted => tk::MUTED,
        Tone::Danger => tk::DANGER,
        Tone::Warn => tk::WARN,
        Tone::Text => tk::TEXT,
    }
}

fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Um rótulo de seção: versal espaçada, na cor da marca.
pub(crate) fn caption<'a, M: 'a>(theme: Theme, label: &str) -> Element<'a, M> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER).into()
}

/// Uma caixa com fundo e borda na cor do tom, bem fracos.
pub(crate) fn tinted<'a, M: 'a>(content: impl Into<Element<'a, M>>, tone: Color, strength: f32) -> Element<'a, M> {
    container(content)
        .padding(Padding::from([8, 12]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tone, 0.08 * strength))),
            border: Border { color: tk::with_alpha(tone, 0.45 * strength), width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// O card inteiro, com a moldura da janela de preço.
pub fn view<'a>(theme: Theme, pace: Pace, frame: &'a PriceFrame, card: &'a CardView) -> Element<'a, Message> {
    let mut body = Column::new().spacing(12).push(head(theme, frame, card));
    body = match &card.body {
        CardBody::State(state) => body.push(state_view(theme, pace, frame.serial, state, go)),
        CardBody::Verdict(verdict) => body.push(verdict_view(theme, verdict, go)),
    };
    if let Some(stamp) = &card.stamp {
        body = body.push(say(theme, stamp.as_str(), Fs::Xs, tk::MUTED));
    }
    if !card.keys.is_empty() {
        let mut keys = Row::new().spacing(14).align_y(Alignment::Center);
        for (key, what) in &card.keys {
            keys = keys.push(
                row![widgets::keycap(theme, key.clone(), Fs::Xs, false), say(theme, what.as_str(), Fs::Xs, tk::TEXT_2)]
                    .spacing(6)
                    .align_y(Alignment::Center),
            );
        }
        body = body.push(keys.wrap());
    }
    if let Some(note) = &card.fullscreen {
        body = body.push(
            row![
                widgets::glyph(theme, Icon::Info, 16.0, tk::MUTED),
                say(theme, note.as_str(), Fs::Xs, tk::TEXT_2).width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    let room = (f64::from(frame.spot.screen.height - 12) / frame.zoom()) as f32 - 8.0;
    let body = iced::widget::scrollable(
        container(body).padding(Padding { top: 8.0, right: 16.0, bottom: 14.0, left: 16.0 }),
    )
    .direction(widgets::slim_bar())
    .style(widgets::slim_rail);
    let card = column![ornaments::sweep(pace, motion::key(frame.serial), 2.0), container(body).max_height(room.max(80.0))];
    let card = container(card).clip(true).width(Length::Fill).style(|_| container::Style {
        background: Some(tk::ramp(
            180.0,
            &[(0.0, tk::with_alpha(tk::PANEL, 0.98)), (1.0, tk::with_alpha(tk::BG_2, 0.98))],
        )),
        border: Border { color: tk::LINE_2, width: 1.5, radius: Radius::new(tk::RADIUS) },
        ..Default::default()
    });
    measure::hit(card)
}

/// `PoB2 · Druid`, o nome do item na cor da raridade, a base, o alfinete e o ×.
fn head<'a>(theme: Theme, frame: &'a PriceFrame, card: &'a CardView) -> Element<'a, Message> {
    let mut info = Column::new().spacing(1).width(Length::Fill).push(
        row![widgets::glyph(theme, Icon::Layers, 14.0, tk::COPPER), widgets::eyebrow(theme, &card.label)]
            .spacing(6)
            .align_y(Alignment::Center),
    );
    if !card.title.is_empty() {
        info = info.push(
            text(card.title.as_str())
                .font(tk::title_font())
                .size(theme.fs(Fs::Xl))
                .color(price::rarity_color(&card.rarity)),
        );
    }
    if !card.subtitle.is_empty() {
        info = info.push(say(theme, card.subtitle.as_str(), Fs::Md, tk::MUTED));
    }
    let mut line = Row::new().spacing(6).align_y(Alignment::Start).push(info);
    if frame.locked {
        line = line.push(container(widgets::glyph(theme, Icon::Pin, 14.0, tk::MUTED)).padding([8, 0]));
    }
    line.push(widgets::ghost_btn(
        theme,
        Icon::Hide,
        15.0,
        iced::Size::new(30.0, 30.0),
        tk::TEXT_2,
        Some(Message::Command(PriceCommand::Close)),
    ))
    .into()
}

/// Um estado (abrindo, um problema), na caixa da cor dele. Serve ao card no jogo e à aba PoB2: `on` faz a mensagem
/// de cada lugar.
pub fn state_view<'a, M: Clone + 'a>(
    theme: Theme,
    pace: Pace,
    serial: u64,
    state: &StateView,
    on: fn(PobCommand) -> M,
) -> Element<'a, M> {
    let tone = color(state.tone);
    let mut inner = Column::new().spacing(6).push(
        text(state.title.clone()).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(if state.busy {
            tk::TEXT
        } else {
            tone
        }),
    );
    if state.busy {
        inner = inner.push(ornaments::sweep(pace, motion::key(serial ^ 0x9e37), 2.0));
    }
    for line in &state.detail {
        inner = inner.push(say(theme, line.clone(), Fs::Sm, tk::TEXT_2));
    }
    if let Some(label) = &state.open_window {
        inner = inner.push(
            container(widgets::small_btn(theme, label.clone(), on(PobCommand::OpenWindow), true)).padding([4, 0]),
        );
    }
    tinted(inner, if state.busy { tk::COPPER } else { tone }, 1.0)
}

/// O veredito: os slots, a faixa, o motivo, os alertas e o que muda. Serve ao card no jogo e à aba PoB2.
pub fn verdict_view<'a, M: Clone + 'a>(theme: Theme, v: &VerdictView, on: fn(PobCommand) -> M) -> Element<'a, M> {
    let mut out = Column::new().spacing(12);
    if !v.slots.is_empty() {
        let mut list = Column::new().spacing(4).push(caption(theme, &v.where_title));
        for slot in &v.slots {
            list = list.push(slot_line(theme, slot, on));
        }
        out = out.push(list);
    }
    let tone = color(v.tone);
    let verdict = column![
        caption(theme, &v.heading),
        text(v.band.clone()).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tone),
        say(theme, v.reason.clone(), Fs::Md, tk::TEXT),
    ]
    .spacing(2);
    out = out.push(tinted(verdict, tone, 1.0));
    if let Some((label, item)) = &v.replaces {
        out = out.push(
            row![say(theme, label.clone(), Fs::Sm, tk::MUTED), say(theme, item.clone(), Fs::Sm, tk::TEXT_2)]
                .spacing(8)
                .align_y(Alignment::Center),
        );
    }
    for (tone, line) in &v.alerts {
        let c = color(*tone);
        let icon = if *tone == Tone::Danger { Icon::Danger } else { Icon::Info };
        out = out.push(tinted(
            row![widgets::glyph(theme, icon, 15.0, c), say(theme, line.clone(), Fs::Sm, tk::TEXT).width(Length::Fill)]
                .spacing(8)
                .align_y(Alignment::Center),
            c,
            0.8,
        ));
    }
    let mut changes = Column::new().spacing(4).push(
        row![caption(theme, &v.changes_title), Space::new().width(Length::Fill), say(theme, v.shown.clone(), Fs::Xs, tk::MUTED)]
            .align_y(Alignment::Center),
    );
    for change in &v.rows {
        changes = changes.push(change_row(theme, change));
    }
    if let Some(more) = &v.more {
        changes = changes.push(container(widgets::accent_link(theme, more.clone(), on(PobCommand::More))).padding([2, 0]));
    }
    for note in &v.notes {
        changes = changes.push(say(theme, note.clone(), Fs::Xs, tk::MUTED));
    }
    out.push(changes).into()
}

fn slot_line<'a, M: Clone + 'a>(theme: Theme, slot: &SlotLine, on: fn(PobCommand) -> M) -> Element<'a, M> {
    let tone = color(slot.tone);
    let mut face = Row::new()
        .spacing(8)
        .align_y(Alignment::Center)
        .push(say(theme, slot.name.clone(), Fs::Sm, if slot.current { tk::TITLE } else { tk::TEXT }))
        .push(say(theme, slot.detail.clone(), Fs::Xs, tk::MUTED).width(Length::Fill));
    if let Some(tag) = &slot.tag {
        face = face.push(say(theme, tag.clone(), Fs::Xs, tk::COPPER_2));
    }
    face = face.push(widgets::state_pill(theme, slot.band.clone(), Fs::Xs, tone));
    let current = slot.current;
    button(face)
        .padding(Padding::from([4, 8]))
        .width(Length::Fill)
        .on_press(on(PobCommand::Slot(slot.index)))
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(Background::Color(match touch {
                    Touch::Hover => tk::with_alpha(tk::COPPER, 0.10),
                    Touch::Down => tk::SINK,
                    _ if current => tk::with_alpha(tk::COPPER, 0.07),
                    _ => tk::with_alpha(Color::WHITE, 0.0),
                })),
                border: Border {
                    color: if current { tk::COPPER_DIM } else { tk::with_alpha(tk::LINE_2, 0.0) },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS),
                },
                text_color: tk::TEXT,
                ..Default::default()
            }
        })
        .into()
}

fn change_row<'a, M: 'a>(theme: Theme, change: &ChangeRow) -> Element<'a, M> {
    let tone = color(change.tone);
    let mut label = Row::new()
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill)
        .push(say(theme, change.label.clone(), Fs::Sm, tk::TEXT_2));
    if let Some(note) = &change.note {
        label = label.push(say(theme, note.clone(), Fs::Xs, tk::MUTED));
    }
    row![
        label,
        say(theme, format!("{} → {}", change.before, change.after), Fs::Sm, tk::TEXT_2),
        container(say(theme, change.delta.clone(), Fs::Sm, tone)).width(Length::Fixed(theme.px(74.0))).align_x(iced::alignment::Horizontal::Right),
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .into()
}
