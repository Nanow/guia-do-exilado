//! A oficina (simulador de craft) dentro do guia "Craft básico". As regras estão em `gde_core::guides::workshop`.

use iced::widget::{button, column, container, image, row, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding};

use gde_core::guides::workshop::{Kind, Orb, Workshop};
use gde_core::guides::Rarity;

use super::{blocks, say, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, Icon, Touch};

/// O caminho comum, para as capturas: normal → mágico → mais um → raro.
pub const DEMO: [Orb; 3] = [Orb::Transmute, Orb::Augment, Orb::Regal];

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Use(Orb),
    Reset,
}

#[derive(Debug, Clone)]
pub struct State {
    shop: Workshop,
}

impl Default for State {
    fn default() -> Self {
        // A semente do sorteio é o relógio: cada "Nova base" é diferente, e nada aqui precisa ser imprevisível.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|time| time.as_nanos() as u64)
            .unwrap_or(1);
        Self { shop: Workshop::new(seed) }
    }
}

impl State {
    pub fn update(&mut self, message: Message) {
        match message {
            Message::Use(orb) => {
                self.shop.apply(orb);
            }
            Message::Reset => self.shop.reset(),
        }
    }

    pub fn view<'a>(&self, scene: &Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, view, config, .. } = *scene;
        let names = config.ui.game_names;
        let shop = &self.shop;
        let term = |rarity: Rarity| view.term(rarity.term_key()).to_owned();
        let orb_name = |orb: Orb| view.game_name(orb.name(), None);

        let head = row![
            widgets::glyph(theme, Icon::Hammer, theme.px(22.0), tk::COPPER_2),
            text(dict.t("guides.ws.title")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE).width(Length::Fill),
            widgets::action_btn(theme, Icon::Reset, Some(dict.t("guides.ws.new")), Some(Message::Reset)),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);

        // O item: base, raridade, modificadores e os espaços.
        let color = blocks::rarity_color(shop.rarity);
        let mut mods = Column::new().spacing(theme.px(6.0)).align_x(Alignment::Center);
        if shop.mods.is_empty() {
            mods = mods.push(say(theme, dict.t("guides.ws.none"), Fs::Md, tk::MUTED));
        }
        for item in &shop.mods {
            let letter = if item.kind == Kind::Prefix { "P" } else { "S" };
            let tag = container(say(theme, letter, Fs::Xs, tk::MUTED)).padding(Padding::from([1.0, theme.px(7.0)])).style(|_| {
                container::Style {
                    background: Some(Background::Color(tk::with_alpha(tk::TEXT, 0.08))),
                    border: Border { radius: 6.0.into(), ..Default::default() },
                    ..Default::default()
                }
            });
            let ink = if shop.rarity == Rarity::Rare { tk::EDGE } else { tk::BLUE };
            mods = mods.push(row![tag, say(theme, item.text(names), Fs::Md, ink)].spacing(theme.px(10.0)).align_y(Alignment::Center));
        }
        let (p, s) = shop.cap();
        let slots = format!(
            "{} {}/{p} · {} {}/{s}",
            dict.t("guides.ws.prefixes"),
            shop.count(Kind::Prefix),
            dict.t("guides.ws.suffixes"),
            shop.count(Kind::Suffix)
        );
        let base = view.game_name(shop.base, Some(gde_core::data::NameKind::Bases));
        let item = container(
            column![
                text(base).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(color),
                say(theme, format!("{} · {} {}", term(shop.rarity), shop.mods.len(), dict.t("guides.ws.mods")), Fs::Sm, tk::MUTED),
                widgets::hairline(tk::with_alpha(tk::LINE_2, 0.8)),
                mods,
                widgets::hairline(tk::with_alpha(tk::LINE_2, 0.8)),
                say(theme, slots, Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(8.0))
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([theme.px(16.0), theme.px(20.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::BG)),
            border: Border { color: tk::with_alpha(color, 0.45), width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        });

        // As moedas, quatro por linha; a que não serve agora fica apagada e diz por quê.
        let per_row = if theme.room() < 0.8 { 2 } else { 4 };
        let mut grid = Column::new().spacing(theme.px(10.0));
        for chunk in Orb::ALL.chunks(per_row) {
            let mut line = Row::new().spacing(theme.px(10.0));
            for orb in chunk {
                let why = shop.why(*orb).map(|why| {
                    let rarity = match why {
                        gde_core::guides::workshop::Why::Normal => term(Rarity::Normal),
                        gde_core::guides::workshop::Why::Rare => term(Rarity::Rare),
                        _ => term(Rarity::Magic),
                    };
                    dict.tp(why.key(), &[("rarity", &rarity), ("a", &term(Rarity::Normal)), ("b", &term(Rarity::Magic))])
                });
                line = line.push(container(orb_button(scene, *orb, orb_name(*orb), shop.used(*orb), why)).width(Length::FillPortion(1)));
            }
            grid = grid.push(line);
        }

        let message = match &shop.last {
            Some(last) => {
                let key = match last.orb {
                    Orb::Transmute => "ws.msg.transmute",
                    Orb::Augment => "ws.msg.augment",
                    Orb::Regal => "ws.msg.regal",
                    Orb::Alchemy => "ws.msg.alchemy",
                    Orb::Exalt => "ws.msg.exalt",
                    Orb::Chaos => "ws.msg.chaos",
                    Orb::Annul => "ws.msg.annul",
                    Orb::Divine => "ws.msg.divine",
                };
                let removed = last.removed.as_ref().map(|item| item.text(names)).unwrap_or_default();
                dict.tp(key, &[("orb", &orb_name(last.orb)), ("rarity", &term(shop.rarity)), ("text", &removed)])
            }
            None => dict.t("guides.ws.hint"),
        };
        let log = container(
            row![
                say(theme, message, Fs::Md, tk::FORGE_TEXT).width(Length::Fill),
                say(theme, format!("{}: {}", dict.t("guides.ws.used"), shop.total()), Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(16.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
            ..Default::default()
        });

        container(
            column![head, item, widgets::eyebrow(theme, &dict.t("guides.ws.currencies")), grid, log].spacing(theme.px(14.0)),
        )
        .width(Length::Fill)
        .padding(Padding::from([theme.px(20.0), theme.px(22.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
    }
}

/// O botão de uma moeda: ícone, nome e quantas foram usadas. Sem uso agora, apagado e com o motivo embaixo.
fn orb_button<'a>(scene: &Scene<'_>, orb: Orb, name: String, used: u32, why: Option<String>) -> Element<'a, Message> {
    let theme = scene.theme;
    let side = theme.px(48.0);
    let icon: Element<'a, Message> =
        match crate::game_icons::by_name(&scene.view.data.icons, orb.name()) {
            Some(handle) => image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into(),
            None => Space::new().width(Length::Fixed(side)).height(Length::Fixed(side)).into(),
        };
    let on = why.is_none();
    let mut face = Column::new()
        .spacing(theme.px(4.0))
        .align_x(Alignment::Center)
        .width(Length::Fill)
        .push(icon)
        .push(say(theme, name, Fs::Sm, if on { tk::TEXT } else { tk::faded(tk::TEXT) }).align_x(iced::alignment::Horizontal::Center))
        .push(say(theme, format!("× {used}"), Fs::Xs, tk::MUTED));
    if let Some(why) = why {
        face = face.push(say(theme, why, Fs::Xs, tk::faded(tk::MUTED)).align_x(iced::alignment::Horizontal::Center));
    }
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(6.0)]))
        .on_press_maybe(on.then_some(Message::Use(orb)))
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(if touch.lit() {
                    tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
                } else {
                    tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM)
                }),
                text_color: tk::TEXT,
                border: Border {
                    color: if touch.lit() { tk::COPPER } else { tk::with_alpha(tk::LINE_2, if on { 1.0 } else { 0.5 }) },
                    width: 1.0,
                    radius: tk::RADIUS.into(),
                },
                ..Default::default()
            }
        })
        .into()
}
