//! Recompensas: os bônus permanentes da campanha, marcados pelo lugar do jogador no guia.
//!
//! Nada aqui é marcado à mão: passou da etapa, o bônus conta. Clicar leva para a etapa em que ele está.

use iced::widget::{column, container, row, text, Column, Row, Space};
use iced::{Alignment, Color, Element, Length, Padding};

use gde_core::campaign::{category_id, permanent, Points, Reward};
use gde_core::data::BonusCat;
use gde_core::guide_engine::Pages;
use gde_core::{Dictionary, GameView};

use super::{page, say, Message, Scene};
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quanto a lista se estende: linha mais comprida que isto se perde ao ler.
const WIDTH: f32 = 1040.0;

const fn icon(cat: BonusCat) -> Icon {
    match cat {
        BonusCat::Passive => Icon::Route,
        BonusCat::Spirit => Icon::Spark,
        BonusCat::Resist => Icon::Shield,
        BonusCat::Vitals => Icon::Heart,
        BonusCat::Choice => Icon::Sliders,
        BonusCat::Other => Icon::Gem,
    }
}

pub(super) fn view<'a>(scene: Scene<'_>, pages: &Pages<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, progress, .. } = scene;
    let current = pages.current();
    let game = progress.view(config);
    let perm = permanent(game, current.as_ref().map(|step| step.step.id.as_str()));
    let done = if perm.total == 0 { 0.0 } else { perm.got as f32 / perm.total as f32 };

    let head = column![
        row![
            sum(theme, perm.passive, dict.t("camp.sum.passive")),
            sum(theme, perm.spirit, dict.t("camp.cat.spirit")),
            Space::new().width(Length::Fill),
            column![
                widgets::eyebrow(theme, &dict.t("camp.collected")),
                text(format!("{}/{}", perm.got, perm.total))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::X2l))
                    .line_height(1.1)
                    .color(tk::TITLE),
            ]
            .align_x(Alignment::End),
        ]
        .spacing(theme.px(44.0))
        .align_y(Alignment::End),
        ornaments::ingot(theme, pace, done, true),
    ]
    .spacing(theme.px(14.0));

    let body = perm.groups.iter().fold(Column::new().push(head).spacing(theme.px(34.0)), |body, (cat, list)| {
        body.push(group(theme, dict, game, *cat, list))
    });
    page(theme, body, WIDTH)
}

/// `8/24 pontos passivos`.
fn sum<'a>(theme: Theme, points: Points, label: String) -> Element<'a, Message> {
    row![
        text(format!("{}/{}", points.got, points.total))
            .font(tk::title_font())
            .size(theme.fs(Fs::X2l))
            .line_height(1.1)
            .color(tk::COPPER_2),
        say(theme, label, Fs::Md, tk::TEXT_2),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::End)
    .into()
}

fn group<'a>(theme: Theme, dict: Dictionary, game: GameView<'_>, cat: BonusCat, list: &[Reward<'_>]) -> Element<'a, Message> {
    let id = category_id(cat);
    let got = list.iter().filter(|reward| reward.done).count();
    let all = got == list.len();
    let head = row![
        widgets::glyph(theme, icon(cat), theme.px(22.0), tk::COPPER_2),
        column![
            text(dict.t(&format!("camp.cat.{id}"))).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
            say(theme, dict.t(&format!("camp.cat.{id}Sub")), Fs::Sm, tk::MUTED),
        ]
        .width(Length::Fill),
        say(theme, format!("{got}/{}", list.len()), Fs::Lg, if all { tk::OK } else { tk::COPPER_2 }),
    ]
    .spacing(theme.px(16.0))
    .align_y(Alignment::Center);

    let rows = list.iter().fold(Column::new(), |rows, reward| {
        rows.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(line(theme, dict, game, reward))
    });
    column![head, Space::new().height(theme.px(12.0)), rows].into()
}

/// Os nomes do jogo citados no bônus (áreas, chefes, itens) seguem o idioma do jogo, como no guia.
fn line<'a>(theme: Theme, dict: Dictionary, game: GameView<'_>, reward: &Reward<'_>) -> Element<'a, Message> {
    let bonus = reward.bonus;
    // O que já foi coletado recua: o que falta é o que se lê.
    let (ink, soft): (Color, Color) = if reward.done { (tk::MUTED, tk::MUTED) } else { (tk::TEXT, tk::TEXT_2) };
    let side = theme.px(24.0);
    let mark: Element<'a, Message> = if reward.done {
        widgets::glyph(theme, Icon::Check, theme.px(15.0), tk::OK)
    } else {
        widgets::glyph(theme, Icon::Diamond, theme.px(13.0), tk::COPPER_DIM)
    };
    let mark = container(mark)
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);

    let mut words = Column::new().spacing(theme.px(3.0)).width(Length::Fill).push(
        row![
            say(theme, game.localize(&bonus.title), Fs::Md, ink),
            say(theme, game.localize(&bonus.r#where), Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::End)
        .wrap(),
    );
    if !bonus.how.is_empty() {
        words = words.push(say(theme, game.localize(&bonus.how), Fs::Sm, soft));
    }
    for option in &bonus.options {
        let dot = container(Space::new().width(theme.px(4.0)).height(theme.px(4.0))).style(|_| container::Style {
            background: Some(iced::Background::Color(tk::COPPER_DIM)),
            ..Default::default()
        });
        let item = row![dot, say(theme, game.localize(option), Fs::Sm, soft)]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center);
        words = words.push(container(item).padding(Padding { left: theme.px(6.0), ..Padding::ZERO }));
    }
    if let Some(warn) = bonus.warn.as_ref().filter(|_| !reward.done) {
        words = words.push(
            row![
                widgets::glyph(theme, Icon::Danger, theme.px(14.0), tk::WARN),
                say(theme, warn.clone(), Fs::Sm, tk::WARN),
            ]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center),
        );
    }

    let go = (!reward.step.is_empty()).then(|| Message::Open(reward.step.to_owned()));
    Row::new()
        .push(mark)
        .push(words)
        .push(
            say(theme, dict.act_label(bonus.act as u8, true), Fs::Sm, tk::MUTED)
                .width(Length::Fixed(theme.px(74.0)))
                .align_x(iced::alignment::Horizontal::Right),
        )
        .push(widgets::tool(theme, Icon::ArrowRight, tk::TEXT_2, dict.t("campaign.goTo"), go))
        .spacing(theme.px(16.0))
        .padding(Padding::from([theme.px(11.0), 0.0]))
        .align_y(Alignment::Center)
        .into()
}
