//! As peças de desenho que as duas subabas do PoB2 dividem (o canvas "PoB2 — interface aprimorada", 09/12/2026): a
//! figura do item, os títulos, os blocos e as pílulas. Sem regra nenhuma: só o jeito de mostrar, com os tokens do tema.

use iced::border::Radius;
use iced::widget::{button, container, image, text, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::data::GameData;

use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::Touch;

/// A figura de um item, pelos nomes em inglês (os do PoB2 e os do `icons.json`): o único pelo nome; os outros pela
/// base; o mágico, que traz a base no meio do nome, pela base conhecida dentro dele. `None` quando o app não tem a
/// figura: a tela mostra só o nome.
pub(crate) fn item_icon(data: &GameData, name: &str, base: &str, rarity: &str) -> Option<image::Handle> {
    item_icon_path(data, name, base, rarity).and_then(|path| crate::game_icons::by_path(&path))
}

/// O caminho da figura do item no `icons.json`, achado como em [`item_icon`]: é o que atravessa até o processo dos
/// overlays (o card da "Minha build"), que não carrega os dados.
pub(crate) fn item_icon_path(data: &GameData, name: &str, base: &str, rarity: &str) -> Option<String> {
    let by = |english: &str| crate::game_icons::path_by_name(&data.icons, english);
    let unique = rarity.eq_ignore_ascii_case("unique") || rarity.eq_ignore_ascii_case("relic");
    let rare = rarity.eq_ignore_ascii_case("rare");
    unique
        .then(|| by(name))
        .flatten()
        .or_else(|| (!base.is_empty()).then(|| by(base)).flatten())
        .or_else(|| data.base_in_name(name).and_then(by))
        // O comum sem base à parte é a própria base; o nome do raro é inventado e não acha figura.
        .or_else(|| (!rare).then(|| by(name)).flatten())
}

/// A raridade escrita como a janela de preço a recebe (`Rare`), a partir da do PoB2 (`RARE`), para a cor do nome.
pub(crate) fn rarity_word(rarity: &str) -> String {
    let lower = rarity.to_lowercase();
    let mut chars = lower.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A figura do item num quadrado de `side`, ou o espaço dela quando não há figura.
pub(crate) fn picture<'a, M: 'a>(theme: Theme, handle: Option<image::Handle>, side: f32) -> Element<'a, M> {
    let side = Length::Fixed(theme.px(side));
    match handle {
        Some(handle) => image(handle).width(side).height(side).into(),
        None => Space::new().width(side).height(side).into(),
    }
}

/// A figura do item num quadro escuro (o resultado do Comparar): `side` é o quadro e `inner` a figura.
pub(crate) fn framed<'a, M: 'a>(theme: Theme, handle: Option<image::Handle>, side: f32, inner: f32) -> Element<'a, M> {
    container(picture(theme, handle, inner))
        .width(Length::Fixed(theme.px(side)))
        .height(Length::Fixed(theme.px(side)))
        .center_x(Length::Fixed(theme.px(side)))
        .center_y(Length::Fixed(theme.px(side)))
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::PANEL_2, tk::BG_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Texto com a letra do corpo.
pub(crate) fn say<'a>(theme: Theme, label: impl Into<String>, size: Fs, color: Color) -> text::Text<'a> {
    text(label.into()).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Um título, com a letra dos títulos.
pub(crate) fn heading<'a>(theme: Theme, label: impl Into<String>, size: Fs) -> text::Text<'a> {
    text(label.into()).font(tk::title_font()).size(theme.fs(size)).color(tk::TITLE)
}

/// Um rótulo de seção: versal espaçada, na letra dos títulos e na cor pedida.
pub(crate) fn caption<'a, M: 'a>(theme: Theme, label: &str, color: Color) -> Element<'a, M> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(color).into()
}

/// Um bloco da aba (o fundo do painel e a borda fina); `lit` acende a borda em cobre, para o que está em andamento.
pub(crate) fn block<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>, lit: bool) -> Element<'a, M> {
    container(content)
        .padding(Padding::from([theme.px(20.0), theme.px(22.0)]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(if lit { tk::PANEL_2 } else { tk::PANEL })),
            border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// Uma caixa dentro de um bloco (a dica da tecla, um número em destaque).
pub(crate) fn inset<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> container::Container<'a, M> {
    container(content).padding(Padding::from([theme.px(12.0), theme.px(14.0)])).width(Length::Fill).style(|_| {
        container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        }
    })
}

/// Uma pílula de borda fina (as resistências da faixa da build).
pub(crate) fn pill<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding(Padding::from([theme.px(2.0), theme.px(12.0)]))
        .style(|_| container::Style {
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// O ponto de um estado (o PoB2 aberto, a versão não testada).
pub(crate) fn dot<'a, M: 'a>(theme: Theme, color: Color) -> Element<'a, M> {
    let side = Length::Fixed(theme.px(8.0));
    container(Space::new().width(side).height(side))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O número de um passo num círculo (`mark` pode ser o ✓ do passo feito).
pub(crate) fn ring<'a, M: 'a>(theme: Theme, mark: String, color: Color) -> Element<'a, M> {
    let side = Length::Fixed(theme.px(30.0));
    container(text(mark).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(color))
        .width(side)
        .height(side)
        .center_x(side)
        .center_y(side)
        .style(move |_| container::Style {
            border: Border { color, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Uma linha que se escolhe (uma build, um item do histórico): `on` leva o degradê de "você está aqui".
pub(crate) fn choice<'a, M: Clone + 'a>(theme: Theme, content: impl Into<Element<'a, M>>, on: bool, message: M) -> Element<'a, M> {
    button(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(if on { tk::here() } else { Background::Color(crate::widgets::veil(touch, 0.03)) }),
                text_color: tk::TEXT,
                border: Border {
                    color: if on { tk::COPPER_DIM } else { tk::LINE },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        })
        .into()
}

/// A barra de um andamento (de 0 a 1), no cobre da marca sobre o fio.
pub(crate) fn bar<'a, M: 'a>(theme: Theme, fraction: f32) -> Element<'a, M> {
    let done = ((fraction.clamp(0.0, 1.0) * 1000.0) as u16).clamp(1, 999);
    let fill = move |color: Color| {
        move |_: &iced::Theme| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(theme.px(3.0)), ..Default::default() },
            ..Default::default()
        }
    };
    iced::widget::row![
        container(Space::new()).width(Length::FillPortion(done)).height(theme.px(6.0)).style(fill(tk::COPPER_2)),
        container(Space::new()).width(Length::FillPortion(1000 - done)).height(theme.px(6.0)).style(fill(tk::LINE)),
    ]
    .into()
}

// ───────────────────────── a bancada ─────────────────────────
//
// O molde é o da bancada do Craft (`screens/craft`): a linha das subabas e a faixa da build presas no alto, três
// colunas que ocupam a altura toda (cada uma com a cabeça da mesma altura e o corpo que rola sozinho) e uma faixa
// embaixo. As medidas são as do canvas "PoB2 — nova versão, com o espaço do Upgrader" (10/12/2026).

/// A margem esquerda das faixas do alto: a ponta do estandarte pende ali, como nas outras abas.
pub(crate) const LEFT: f32 = 100.0;
/// A margem dos lados da bancada.
pub(crate) const SIDE: f32 = 32.0;
/// A altura da cabeça das colunas: as três linhas de cima se alinham.
pub(crate) const HEAD: f32 = 48.0;
/// A coluna da esquerda (o "Testar um item", os slots) e a da direita (o veredito, o passo a passo). O meio fica com o
/// resto.
pub(crate) const LEFT_COLUMN: f32 = 300.0;
pub(crate) const RIGHT_COLUMN: f32 = 380.0;

/// O título de uma coluna: versal espaçada, na letra dos títulos.
pub(crate) fn column_title<'a, M: 'a>(theme: Theme, label: &str) -> Element<'a, M> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TITLE).into()
}

/// Uma coluna da bancada: a cabeça (da mesma altura nas três), o corpo e, se houver, o pé.
pub(crate) fn frame<'a, M: 'a>(
    theme: Theme,
    head: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
    foot: Option<Element<'a, M>>,
) -> Element<'a, M> {
    edged_frame(theme, head, body, foot, false)
}

/// A [`frame`] com a borda acesa em cobre: a coluna que mudou por um botão de outra (os filtros avançados abertos, a
/// busca rodando).
pub(crate) fn lit_frame<'a, M: 'a>(
    theme: Theme,
    head: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
    foot: Option<Element<'a, M>>,
) -> Element<'a, M> {
    edged_frame(theme, head, body, foot, true)
}

fn edged_frame<'a, M: 'a>(
    theme: Theme,
    head: impl Into<Element<'a, M>>,
    body: impl Into<Element<'a, M>>,
    foot: Option<Element<'a, M>>,
    lit: bool,
) -> Element<'a, M> {
    let head = container(head)
        .height(Length::Fixed(theme.px(HEAD)))
        .width(Length::Fill)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::from([0.0, theme.px(16.0)]));
    let mut parts = iced::widget::Column::new()
        .push(head)
        .push(crate::widgets::hairline(tk::LINE))
        .push(container(body).height(Length::Fill));
    if let Some(foot) = foot {
        parts = parts
            .push(crate::widgets::hairline(tk::LINE))
            .push(container(foot).width(Length::Fill).padding(Padding::from([theme.px(12.0), theme.px(16.0)])));
    }
    let panel = crate::widgets::panel(parts).padding(0).width(Length::Fill).height(Length::Fill).clip(true);
    if !lit {
        return panel.into();
    }
    panel
        .style(|_| container::Style {
            background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// O aviso de cobre dentro de uma coluna, sobre o que outra mostra ("Filtros avançados abertos ao lado: …").
pub(crate) fn copper_note<'a, M: 'a>(theme: Theme, label: String) -> Element<'a, M> {
    container(say(theme, label, Fs::Sm, tk::TEXT_2))
        .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::COPPER, 0.08))),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// O corpo que rola de uma coluna.
pub(crate) fn scroll<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    iced::widget::scrollable(container(content).width(Length::Fill).padding(Padding {
        top: theme.px(14.0),
        right: theme.px(18.0),
        bottom: theme.px(16.0),
        left: theme.px(16.0),
    }))
    .direction(crate::widgets::slim_bar())
    .style(crate::widgets::slim_rail)
    .height(Length::Fill)
    .into()
}

/// Uma faixa da bancada (a de baixo, com as resistências e o PoB2): o fundo mais escuro e a borda fina.
pub(crate) fn band<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(8.0), theme.px(14.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// O quadro que abre por cima da bancada (a lista de builds, a das habilidades): o painel mais claro e a borda.
pub(crate) fn popover<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>, width: f32) -> Element<'a, M> {
    container(content)
        .width(Length::Fixed(theme.px(width)))
        .padding(theme.px(14.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
            shadow: iced::Shadow {
                color: tk::with_alpha(tk::BG, 0.6),
                offset: iced::Vector::new(0.0, theme.px(18.0)),
                blur_radius: theme.px(50.0),
            },
            ..Default::default()
        })
        .into()
}

/// As abas da cabeça de uma coluna (Veredito, Diferenças), com o fio que desliza até a aberta, como no Craft.
pub(crate) fn column_tabs<'a, M: Clone + 'a>(
    theme: Theme,
    pace: crate::motion::Pace,
    tabs: Vec<(String, M)>,
    selected: usize,
) -> Element<'a, M> {
    let line = tabs.into_iter().enumerate().fold(iced::widget::Row::new().spacing(theme.px(22.0)).height(Length::Fill), |line, (index, (label, message))| {
        let active = index == selected;
        let face = text(tk::spaced(&label.to_uppercase()))
            .font(tk::title_font())
            .size(theme.fs(Fs::Xs))
            .height(Length::Fill)
            .align_y(iced::alignment::Vertical::Center);
        line.push(button(face).height(Length::Fill).padding(0).on_press(message).style(move |_, status| button::Style {
            background: None,
            text_color: if active {
                tk::NAV_ACTIVE
            } else if Touch::of(status).lit() {
                tk::EMBER
            } else {
                tk::MUTED
            },
            ..Default::default()
        }))
    });
    crate::motion::marker(pace, crate::motion::Look::Line, Some(selected), line).into()
}

/// O item como o texto dele (o colado, o copiado no jogo, o do anúncio): a figura em cima (quando o app a tem), nome e
/// base na cor da raridade, as propriedades apagadas, os modificadores em azul.
pub(crate) fn item_box<'a, M: 'a>(theme: Theme, item_text: &str, art: Option<image::Handle>) -> Element<'a, M> {
    let head = gde_core::pob::upgrade::ItemHead::read(item_text);
    let color = crate::overlays::price::rarity_color(&head.rarity);
    let base = head.base.filter(|base| *base != head.name);
    let mut out = tip_head(theme, art, head.name, base, color);
    let body = item_text.replace("\r\n", "\n");
    let mut mods = false;
    for section in body.split("\n--------\n").skip(1) {
        out = out.push(tip_rule(theme));
        let lines: Vec<&str> = section.lines().collect();
        if lines.first().is_some_and(|line| line.starts_with("Item Level:") || line.starts_with("Nível do Item:")) {
            mods = true;
        }
        for line in lines {
            let state = matches!(line, "Corrupted" | "Twice Corrupted" | "Mirrored" | "Unidentified" | "Sanctified");
            let color = if state {
                tk::DANGER
            } else if mods && !line.starts_with("Item Level:") && !line.starts_with("Nível do Item:") {
                tk::BLUE
            } else {
                tk::MUTED
            };
            out = out.push(tip_line(theme, line.to_owned(), Fs::Sm, color));
        }
    }
    tip_frame(theme, out)
}

/// Um item pelas partes (o que a build usa hoje, com as linhas da build salva), no desenho do [`item_box`]: a figura, o
/// nome e a base na cor da raridade, a `note` apagada e as linhas de modificador, com um fio entre os implícitos e os
/// explícitos. O item sem raridade (só o nome) sai na cor do texto.
pub(crate) fn equipped_box<'a, M: 'a>(
    theme: Theme,
    worn: &gde_core::pob::Equipped,
    art: Option<image::Handle>,
    note: Option<String>,
) -> Element<'a, M> {
    let color = if worn.rarity.is_empty() {
        tk::TEXT_2
    } else {
        crate::overlays::price::rarity_color(&rarity_word(&worn.rarity))
    };
    let base = (!worn.base.is_empty() && worn.base != worn.name).then(|| worn.base.clone());
    let mut out = tip_head(theme, art, worn.name.clone(), base, color);
    if let Some(note) = note {
        out = out.push(tip_line(theme, note, Fs::Sm, tk::MUTED));
    }
    let (implicits, explicits) = worn.mods.split_at(worn.implicit_count.min(worn.mods.len()));
    for group in [implicits, explicits].into_iter().filter(|group| !group.is_empty()) {
        out = out.push(tip_rule(theme));
        for line in group {
            out = out.push(tip_line(theme, line.clone(), Fs::Sm, tk::BLUE));
        }
    }
    tip_frame(theme, out)
}

/// A cabeça da dica de um item: a figura (quando o app a tem), o nome e a base, na cor da raridade.
fn tip_head<'a, M: 'a>(
    theme: Theme,
    art: Option<image::Handle>,
    name: String,
    base: Option<String>,
    color: Color,
) -> iced::widget::Column<'a, M> {
    let mut out = iced::widget::Column::new().spacing(theme.px(2.0)).align_x(iced::Alignment::Center);
    if art.is_some() {
        out = out.push(container(framed(theme, art, 92.0, 76.0)).padding(Padding { bottom: theme.px(8.0), ..Padding::ZERO }));
    }
    out = out.push(text(name).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(color).align_x(iced::alignment::Horizontal::Center));
    match base {
        Some(base) => out.push(tip_line(theme, base, Fs::Md, color)),
        None => out,
    }
}

/// Uma linha da dica de um item, centrada como no jogo (a que não cabe quebra e continua centrada).
fn tip_line<'a, M: 'a>(theme: Theme, line: String, size: Fs, color: Color) -> Element<'a, M> {
    text(line).font(tk::body_font()).size(theme.fs(size)).color(color).align_x(iced::alignment::Horizontal::Center).into()
}

/// O fio entre as partes da dica de um item.
fn tip_rule<'a, M: 'a>(theme: Theme) -> Element<'a, M> {
    container(crate::widgets::hairline(tk::LINE_2))
        .width(Length::FillPortion(1))
        .padding(Padding::from([theme.px(4.0), theme.px(40.0)]))
        .into()
}

/// A moldura da dica de um item: o fundo mais escuro e a borda fina.
fn tip_frame<'a, M: 'a>(theme: Theme, content: iced::widget::Column<'a, M>) -> Element<'a, M> {
    container(content)
        .padding(theme.px(12.0))
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}
