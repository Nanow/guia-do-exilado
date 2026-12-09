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
    let by = |english: &str| crate::game_icons::by_name(&data.icons, english);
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
