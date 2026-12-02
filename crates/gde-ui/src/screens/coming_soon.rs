//! A aba que ainda não chegou — porte de `pages/coming-soon`, no desenho de 01/12/2026.
//!
//! No lugar do cartão quase vazio, um selo rúnico de metal com o símbolo da aba no centro e o que ela
//! vai fazer. O texto diz em qual fase chega, para quem abre o app saber que não é defeito.
//!
//! A tela não tem botão nenhum, então é genérica no tipo de mensagem (`M`): serve a qualquer aba, de
//! qualquer fase, sem conhecer a mensagem da raiz.

use iced::widget::{column, container, stack, text, Space};
use iced::{Element, Length, Padding};

use gde_core::Dictionary;

use crate::motion::{self, Pace};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// O que a tela diz sobre a aba.
pub struct Coming {
    pub icon: Icon,
    pub title: String,
    /// O que a aba vai fazer.
    pub about: String,
    /// Em qual fase ela chega.
    pub phase: String,
}

/// Monta a tela. A chave dos acontecimentos é o nome da aba: trocou a aba, o selo acende e o título
/// entra quente.
pub fn view<'a, M: 'a>(theme: Theme, dict: Dictionary, pace: Pace, coming: Coming) -> Element<'a, M> {
    let key = motion::key(&coming.title);

    // O símbolo no centro do selo: o centro fica a 320 da borda direita e o símbolo tem 112 de lado.
    let emblem = widgets::emblem(theme, coming.icon, theme.px(112.0), tk::COPPER_2);
    let symbol = container(motion::reveal(pace, key, emblem).rise(theme.px(16.0)))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(iced::alignment::Horizontal::Right)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding { right: theme.px(320.0 - 56.0), ..Padding::ZERO });

    // Escurece o lado esquerdo, onde o texto mora, e deixa o selo aparecer à direita.
    let shade = container(Space::new().width(Length::Fill).height(Length::Fill)).style(|_| {
        container::Style {
            background: Some(tk::horizontal(&[
                (0.0, tk::BG),
                (0.3, tk::BG),
                (0.7, tk::with_alpha(tk::BG, 0.35)),
                (1.0, tk::with_alpha(tk::BG, 0.1)),
            ])),
            ..Default::default()
        }
    });

    let words = column![
        widgets::eyebrow(theme, &dict.t("soon.eyebrow")),
        motion::reveal(
            pace,
            key,
            text(coming.title).font(tk::title_font()).size(theme.fs(Fs::Display)).line_height(1.05),
        )
        .rise(theme.px(16.0))
        .cool(tk::TITLE),
        ornaments::wire(theme, pace, key, 300.0),
        motion::reveal(
            pace,
            key,
            text(coming.about).font(tk::body_font()).size(theme.fs(Fs::Xl)).line_height(1.3),
        )
        .delay(100)
        .rise(theme.px(16.0))
        .fade(tk::TEXT),
        motion::reveal(pace, key, text(coming.phase).font(tk::body_font()).size(theme.fs(Fs::Md)))
            .delay(160)
            .rise(theme.px(16.0))
            .fade(tk::MUTED),
    ]
    .spacing(theme.px(14.0))
    .max_width(theme.px(520.0));

    let words = container(words)
        .height(Length::Fill)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding { left: theme.px(100.0), ..Padding::ZERO });

    stack![
        ornaments::seal(theme, pace, key),
        shade,
        symbol,
        ornaments::embers(theme, pace, 18, 0.3, 420.0),
        words,
    ]
    .width(Length::Fill)
    .height(Length::Fill)
    .into()
}
