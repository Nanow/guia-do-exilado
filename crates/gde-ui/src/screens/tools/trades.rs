//! Ferramentas → Trocas — porte de `trades.component.ts`, redesenhado em 11/12/2026 (canvas "Alarmes, notas e trocas").
//!
//! Inspirado no Vaal Street do Exile-UI, sem ler a tela: uma calculadora de razão entre duas ofertas, com o veredito
//! grande e a régua de −30% a +30%, e um diário de compras e vendas preenchido à mão, com o saldo de cada moeda em
//! cartões e as trocas agrupadas por dia. Não toca no jogo nem no site de trade. Os números seguem a escrita da
//! interface (vírgula em português). As contas são do `gde_core::tools`; quem guarda é o [`Desk`].

use iced::border::Radius;
use iced::widget::{column, container, image, row, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::data::NameKind;
use gde_core::tools::{self as rules, Trade, TradeKind, CURRENCIES};
use gde_core::{Dictionary, GameView, UiLang};
use gde_platform::local_time::{self, Moment};

use super::{card_label, grid, labeled, page_head, sheet, tile_style, Ctx};
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon};

/// Até onde a régua do veredito vai, para cada lado (em %).
const REACH: f64 = 30.0;

/// Um campo da calculadora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ratio {
    Give,
    Get,
    MarketGive,
    MarketGet,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Ratio(Ratio, String),
    Kind(TradeKind),
    What(String),
    Qty(String),
    /// O nome curto da moeda (`Divine`).
    Currency(&'static str),
    Add,
    Remove(String),
    /// Pergunta antes de apagar o diário inteiro.
    Clear,
    ConfirmClear,
    CancelClear,
}

#[derive(Debug)]
pub struct State {
    give: String,
    get: String,
    market_give: String,
    market_get: String,
    kind: TradeKind,
    what: String,
    qty: String,
    currency: &'static str,
    asking: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            give: String::new(),
            get: String::new(),
            market_give: String::new(),
            market_get: String::new(),
            kind: TradeKind::Sell,
            what: String::new(),
            qty: "1".into(),
            currency: CURRENCIES[0].0,
            asking: false,
        }
    }
}

/// O número de um campo. O que não é número vale 0, como o `+v || 0` de lá.
fn number(value: &str) -> f64 {
    value.trim().replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite() && *v > 0.0).unwrap_or(0.0)
}

/// Uma opção de lista de escolha: o valor e o nome que aparece.
#[derive(Debug, Clone, PartialEq)]
struct Choice<T> {
    value: T,
    label: String,
}

impl<T> std::fmt::Display for Choice<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// O sinal de menos de verdade (−), que tem a largura do +; o hífen fica estreito ao lado de um número grande.
const MINUS: char = '\u{2212}';

/// Uma quantidade com sinal, na escrita da interface: `+120`, `−85,5`.
fn signed(value: f64, lang: UiLang) -> String {
    let sign = if value < 0.0 { MINUS.to_string() } else { "+".to_owned() };
    format!("{sign}{}", rules::in_lang(rules::plain(value.abs()), lang))
}

/// Os dias do diário, na ordem dele (a mais nova primeiro): o dia e as trocas daquele dia.
fn days<'t>(trades: &'t [Trade]) -> Vec<(Moment, Vec<&'t Trade>)> {
    let mut out: Vec<(Moment, Vec<&'t Trade>)> = Vec::new();
    for trade in trades {
        let day = local_time::local(trade.at as i64);
        match out.last_mut() {
            Some((last, list)) if last.same_day(&day) => list.push(trade),
            _ => out.push((day, vec![trade])),
        }
    }
    out
}

/// O nome de um dia na lista: "Hoje", ou o dia e o mês.
fn day_label(dict: Dictionary, lang: UiLang, day: &Moment, today: &Moment) -> String {
    if day.same_day(today) { dict.t("trades.today") } else { day.short(lang) }
}

impl State {
    pub fn update(&mut self, message: Message, ctx: Ctx<'_>) {
        let Ctx { desk, now, .. } = ctx;
        match message {
            Message::Ratio(field, value) => {
                let slot = match field {
                    Ratio::Give => &mut self.give,
                    Ratio::Get => &mut self.get,
                    Ratio::MarketGive => &mut self.market_give,
                    Ratio::MarketGet => &mut self.market_get,
                };
                *slot = value.chars().take(16).collect();
            }
            Message::Kind(kind) => self.kind = kind,
            Message::What(value) => self.what = value.chars().take(60).collect(),
            Message::Qty(value) => self.qty = value.chars().take(16).collect(),
            Message::Currency(currency) => self.currency = currency,
            Message::Add => {
                let qty = number(&self.qty);
                if qty > 0.0 {
                    let trade = Trade {
                        id: desk.id(now),
                        at: now,
                        kind: self.kind,
                        what: self.what.trim().to_owned(),
                        qty,
                        currency: self.currency.to_owned(),
                    };
                    desk.change_trades(|trades| trades.insert(0, trade));
                    self.what.clear();
                }
            }
            Message::Remove(id) => desk.change_trades(|trades| trades.retain(|trade| trade.id != id)),
            Message::Clear => self.asking = true,
            Message::ConfirmClear => {
                desk.change_trades(Vec::clear);
                self.asking = false;
            }
            Message::CancelClear => self.asking = false,
        }
    }

    pub fn view<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        view: GameView<'_>,
        lang: UiLang,
        desk: &'a Desk,
        now: f64,
    ) -> Element<'a, Message> {
        column![
            page_head(theme, dict.t("tools.tab.trades"), dict.t("trades.sub"), None),
            self.ratio(theme, dict, lang),
            self.log(theme, dict, view, lang, &desk.trades, now),
        ]
        .spacing(theme.px(20.0))
        .into()
    }

    fn ratio<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang) -> Element<'a, Message> {
        let (give, get) = (number(&self.give), number(&self.get));
        let pair = |left: String, left_value: &'a str, left_field: Ratio, right: String, right_value: &'a str, right_field: Ratio| -> Element<'a, Message> {
            row![
                container(labeled(theme, left, widgets::field(theme, "0", left_value, move |v| Message::Ratio(left_field, v)))).width(Length::Fill),
                container(widgets::glyph(theme, Icon::ArrowRight, theme.px(16.0), tk::COPPER_2)).padding(Padding { bottom: theme.px(12.0), ..Padding::ZERO }),
                container(labeled(theme, right, widgets::field(theme, "0", right_value, move |v| Message::Ratio(right_field, v)))).width(Length::Fill),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::End)
            .into()
        };
        // A sua oferta e o que ela dá por 1; ao lado, a referência.
        let mut yours = Column::new()
            .spacing(theme.px(12.0))
            .push(text(dict.t("trades.yours")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE))
            .push(pair(dict.t("trades.give"), &self.give, Ratio::Give, dict.t("trades.get"), &self.get, Ratio::Get));
        if let Some((per_one, inverse)) = rules::ratio(give, get) {
            yours = yours.push(
                column![
                    row![
                        text(rules::in_lang(rules::fixed2(per_one), lang)).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::COPPER_2),
                        text(dict.t("trades.perOne")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
                    ]
                    .spacing(theme.px(8.0))
                    .align_y(iced::Alignment::Center),
                    text(format!("{} {}", rules::in_lang(rules::fixed2(inverse), lang), dict.t("trades.inverse")))
                        .font(tk::body_font())
                        .size(theme.fs(Fs::Xs))
                        .color(tk::MUTED),
                ]
                .spacing(theme.px(2.0)),
            );
        }
        let reference = column![
            text(dict.t("trades.reference")).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
            pair(dict.t("trades.refGive"), &self.market_give, Ratio::MarketGive, dict.t("trades.refGet"), &self.market_get, Ratio::MarketGet),
        ]
        .spacing(theme.px(12.0));
        let block = |content: Element<'a, Message>| -> Element<'a, Message> {
            container(content).width(Length::FillPortion(1)).padding(theme.px(16.0)).style(tile_style).into()
        };
        let offers: Element<'a, Message> = if theme.room() < 0.8 {
            column![block(yours.into()), block(reference.into())].spacing(theme.px(12.0)).into()
        } else {
            row![block(yours.into()), block(reference.into())].spacing(theme.px(14.0)).into()
        };
        let diff = rules::ratio_diff(give, get, number(&self.market_give), number(&self.market_get));
        let body = column![
            card_label(theme, &dict.t("trades.ratio")),
            text(dict.t("trades.ratioHint")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            offers,
            verdict(theme, dict, lang, diff),
        ]
        .spacing(theme.px(14.0));
        sheet(theme, body)
    }

    fn log<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        view: GameView<'_>,
        lang: UiLang,
        trades: &'a [Trade],
        now: f64,
    ) -> Element<'a, Message> {
        let money = |short: &str| view.game_name(rules::currency_name(short), Some(NameKind::Items));
        let right: Element<'a, Message> = match (trades.is_empty(), self.asking) {
            (true, _) => Space::new().into(),
            (false, false) => widgets::link(theme, dict.t("trades.clear"), Message::Clear),
            (false, true) => row![
                text(dict.t("trades.clearConfirm")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::WARN),
                widgets::small_btn(theme, dict.t("trades.clear"), Message::ConfirmClear, true),
                widgets::small_btn(theme, dict.t("tools.cancel"), Message::CancelClear, false),
            ]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center)
            .into(),
        };
        let mut body = Column::new()
            .spacing(theme.px(16.0))
            .push(row![container(card_label(theme, &dict.t("trades.log"))).width(Length::Fill), right].align_y(iced::Alignment::Center));

        // O saldo de cada moeda, num cartão: o ícone, quanto sobrou e quanto entrou e saiu.
        let flows = rules::flows(trades);
        if !flows.is_empty() {
            let cards: Vec<Element<'a, Message>> = flows
                .iter()
                .map(|flow| {
                    let net = flow.net();
                    let tint = if net >= 0.0 { tk::OK } else { tk::DANGER };
                    let name = money(&flow.currency);
                    let words = column![
                        text(dict.tp("trades.balanceIn", &[("currency", &name)])).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
                        row![
                            widgets::delta_mark(theme, net >= 0.0, tint),
                            text(signed(net, lang)).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tint),
                        ]
                        .spacing(theme.px(6.0))
                        .align_y(iced::Alignment::Center),
                    ]
                    .spacing(theme.px(2.0))
                    .width(Length::Fill);
                    let moves = column![
                        text(dict.tp("trades.cameIn", &[("n", &rules::in_lang(rules::plain(flow.came_in), lang))]))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Xs))
                            .color(tk::MUTED),
                        text(dict.tp("trades.wentOut", &[("n", &rules::in_lang(rules::plain(flow.went_out), lang))]))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Xs))
                            .color(tk::MUTED),
                    ]
                    .align_x(iced::Alignment::End);
                    container(
                        row![currency_icon(theme, view, &flow.currency, 36.0), words, moves]
                            .spacing(theme.px(12.0))
                            .align_y(iced::Alignment::Center),
                    )
                    .padding(Padding::from([theme.px(12.0), theme.px(14.0)]))
                    .style(tile_style)
                    .into()
                })
                .collect();
            let columns = if theme.room() < 0.8 { 1 } else { 3 };
            body = body.push(grid(theme, columns, cards));
        }

        // Anotar: vendi ou comprei e o quê; embaixo, quanto, em que moeda, e o botão.
        let kinds = vec![(dict.t("trades.sold"), Message::Kind(TradeKind::Sell)), (dict.t("trades.bought"), Message::Kind(TradeKind::Buy))];
        let chosen = if self.kind == TradeKind::Sell { 0 } else { 1 };
        let currencies: Vec<Choice<&'static str>> =
            CURRENCIES.iter().map(|(short, _)| Choice { value: *short, label: money(short) }).collect();
        let chosen_currency = currencies.iter().find(|choice| choice.value == self.currency).cloned();
        let form = column![
            row![
                widgets::filter_pills(theme, kinds, Some(chosen)),
                widgets::field(theme, &dict.t("trades.what"), &self.what, Message::What).on_submit(Message::Add),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center),
            row![
                container(widgets::field(theme, "1", &self.qty, Message::Qty).on_submit(Message::Add)).width(Length::Fixed(theme.px(90.0))),
                container(widgets::select(theme, currencies, chosen_currency, |choice: Choice<&'static str>| Message::Currency(choice.value)))
                    .width(Length::Fixed(theme.px(220.0))),
                Space::new().width(Length::Fill),
                widgets::forge_action_btn(theme, Icon::Plus, dict.t("trades.add"), (number(&self.qty) > 0.0).then_some(Message::Add)),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center),
        ]
        .spacing(theme.px(10.0));
        body = body.push(container(form).padding(theme.px(14.0)).style(tile_style));

        // As trocas, por dia.
        let today = local_time::local(now as i64);
        for (day, list) in days(trades) {
            let mut group = Column::new().spacing(theme.px(4.0)).push(widgets::eyebrow(theme, &day_label(dict, lang, &day, &today)));
            for trade in list {
                group = group.push(trade_row(theme, dict, view, lang, trade));
            }
            body = body.push(group);
        }
        if trades.is_empty() {
            body = body.push(text(dict.t("trades.empty")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        sheet(theme, body)
    }
}

/// O veredito: quanto a oferta é melhor ou pior que a referência, grande, e a régua de −30% a +30%.
fn verdict<'a>(theme: Theme, dict: Dictionary, lang: UiLang, diff: Option<f64>) -> Element<'a, Message> {
    let top: Element<'a, Message> = match diff {
        Some(diff) => {
            let better = diff >= 0.0;
            let tint = if better { tk::OK } else { tk::DANGER };
            row![
                widgets::glyph(theme, if better { Icon::ChevronUp } else { Icon::ChevronDown }, theme.px(26.0), tint),
                text(format!("{}%", rules::in_lang(rules::plain(diff.abs()), lang))).font(tk::title_font()).size(theme.fs(Fs::X3l)).color(tint),
                text(dict.t(if better { "trades.betterShort" } else { "trades.worseShort" }))
                    .font(tk::body_font())
                    .size(theme.fs(Fs::Lg))
                    .color(tk::TEXT_2),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center)
            .into()
        }
        None => text(dict.t("trades.compareHint")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::MUTED).into(),
    };
    let legend = row![
        text(format!("{MINUS}{REACH}%")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        Space::new().width(Length::Fill),
        text(dict.t("trades.refMark")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
        Space::new().width(Length::Fill),
        text(format!("+{REACH}%")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
    ];
    container(column![top, ruler(theme, diff), legend].spacing(theme.px(10.0)))
        .width(Length::Fill)
        .padding(Padding::from([theme.px(16.0), theme.px(18.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// As partes da régua, em décimos de ponto, da esquerda para a direita: o que fica apagado, o trecho do centro até a
/// marca (aceso) e o resto apagado. A marca e o traço do centro ficam entre eles.
fn ruler_parts(diff: f64) -> (u16, u16, u16, bool) {
    let reach = (REACH * 10.0) as u16;
    let lit = ((diff.abs().min(REACH)) * 10.0).round() as u16;
    if diff >= 0.0 { (reach, lit, reach - lit, true) } else { (reach - lit, lit, reach, false) }
}

fn ruler<'a>(theme: Theme, diff: Option<f64>) -> Element<'a, Message> {
    let height = theme.px(6.0);
    let piece = move |portion: u16, color: Color| -> Option<Element<'a, Message>> {
        (portion > 0).then(|| {
            container(Space::new().width(Length::Fill).height(height))
                .width(Length::FillPortion(portion))
                .style(move |_| container::Style {
                    background: Some(Background::Color(color)),
                    border: Border { radius: Radius::new(height / 2.0), ..Default::default() },
                    ..Default::default()
                })
                .into()
        })
    };
    let tick = |color: Color, tall: f32, wide: f32| -> Element<'a, Message> {
        container(Space::new().width(theme.px(wide)).height(theme.px(tall)))
            .style(move |_| container::Style {
                background: Some(Background::Color(color)),
                border: Border { radius: Radius::new(tk::RADIUS_PILL), ..Default::default() },
                ..Default::default()
            })
            .into()
    };
    let track = tk::with_alpha(Color::WHITE, 0.06);
    let mut line = Row::new().align_y(iced::Alignment::Center);
    match diff {
        None => {
            line = line.extend(piece(300, track)).push(tick(tk::LINE_2, 14.0, 2.0)).extend(piece(300, track));
        }
        Some(diff) => {
            let (left, lit, right, better) = ruler_parts(diff);
            let tint = if better { tk::OK } else { tk::DANGER };
            let marker = tick(tint, 16.0, 4.0);
            let center = tick(tk::LINE_2, 14.0, 2.0);
            line = if better {
                line.extend(piece(left, track)).push(center).extend(piece(lit, tint)).push(marker).extend(piece(right, track))
            } else {
                line.extend(piece(left, track)).push(marker).extend(piece(lit, tint)).push(center).extend(piece(right, track))
            };
        }
    }
    line.into()
}

/// O ícone de uma moeda, ou as moedas desenhadas quando o app não tem o ícone dela.
fn currency_icon<'a>(theme: Theme, view: GameView<'_>, short: &str, side: f32) -> Element<'a, Message> {
    let side = theme.px(side);
    match crate::game_icons::by_name(&view.data.icons, rules::currency_name(short)) {
        Some(handle) => image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into(),
        None => container(widgets::glyph(theme, Icon::Coins, side * 0.6, tk::COPPER_DIM))
            .width(Length::Fixed(side))
            .height(Length::Fixed(side))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .into(),
    }
}

/// Uma troca: a seta (entrou ou saiu), vendi ou comprei, o quê, o valor com o ícone da moeda e a lixeira.
fn trade_row<'a>(theme: Theme, dict: Dictionary, view: GameView<'_>, lang: UiLang, trade: &Trade) -> Element<'a, Message> {
    let sold = trade.kind == TradeKind::Sell;
    let tint = if sold { tk::OK } else { tk::DANGER };
    let mark = container(widgets::delta_mark(theme, sold, tint))
        .width(Length::Fixed(theme.px(28.0)))
        .height(Length::Fixed(theme.px(28.0)))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tint, 0.1))),
            border: Border { radius: Radius::new(tk::RADIUS_PILL), ..Default::default() },
            ..Default::default()
        });
    let what = if trade.what.is_empty() { "—".to_owned() } else { widgets::ellipsis(&trade.what, 48) };
    let value = if sold { trade.qty } else { -trade.qty };
    let name = view.game_name(rules::currency_name(&trade.currency), Some(NameKind::Items));
    let coin = widgets::hint(theme, currency_icon(theme, view, &trade.currency, 22.0), name, iced::widget::tooltip::Position::Top);
    container(
        row![
            mark,
            text(dict.t(if sold { "trades.sold" } else { "trades.bought" }))
                .font(tk::body_font())
                .size(theme.fs(Fs::Sm))
                .color(tk::TEXT_2)
                .width(Length::Fixed(theme.px(84.0))),
            container(text(what).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT)).width(Length::Fill),
            text(signed(value, lang)).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tint),
            coin,
            widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::Remove(trade.id.clone()))),
        ]
        .spacing(theme.px(12.0))
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([theme.px(4.0), theme.px(10.0)]))
    .style(tile_style)
    .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::screens::tools::testes::{bancada, ctx};

    const T0: f64 = 1_764_547_200_000.0;

    #[test]
    fn anotar_tirar_e_apagar_o_diario_pela_tela() {
        let (mut config, mut desk, mesa) = bancada("trocas");
        let mut state = State::default();
        state.update(Message::What("Mageblood".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Qty("2,5".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Add, ctx(&mut config, &mut desk, T0));
        state.update(Message::Kind(TradeKind::Buy), ctx(&mut config, &mut desk, T0));
        state.update(Message::Currency("Exalted"), ctx(&mut config, &mut desk, T0));
        state.update(Message::Qty("10".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Add, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.trades.len(), 2);
        assert_eq!(desk.trades[1].what, "Mageblood", "a mais nova vai para o topo");
        assert!(state.what.is_empty());
        assert_eq!(rules::balance(&desk.trades), vec![("Exalted".to_owned(), -10.0), ("Divine".to_owned(), 2.5)]);
        state.update(Message::Qty("zero".into()), ctx(&mut config, &mut desk, T0));
        state.update(Message::Add, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.trades.len(), 2, "quantidade que não é número não anota");
        let id = desk.trades[0].id.clone();
        state.update(Message::Remove(id), ctx(&mut config, &mut desk, T0));
        assert_eq!(Desk::open(&mesa.0).trades.len(), 1, "vai para o arquivo");
        state.update(Message::Clear, ctx(&mut config, &mut desk, T0));
        assert_eq!(desk.trades.len(), 1, "só pergunta");
        state.update(Message::CancelClear, ctx(&mut config, &mut desk, T0));
        state.update(Message::Clear, ctx(&mut config, &mut desk, T0));
        state.update(Message::ConfirmClear, ctx(&mut config, &mut desk, T0));
        assert!(desk.trades.is_empty());
        assert!(Desk::open(&mesa.0).trades.is_empty());
    }

    #[test]
    fn a_calculadora_le_virgula_e_ignora_o_que_nao_e_numero() {
        assert_eq!(number("2,5"), 2.5);
        assert_eq!(number(" 3 "), 3.0);
        assert_eq!(number("-1"), 0.0);
        assert_eq!(number("abc"), 0.0);
    }

    /// O valor de uma troca leva o sinal (o − de verdade) e a vírgula em português.
    #[test]
    fn o_valor_leva_o_sinal_e_a_escrita_do_idioma() {
        assert_eq!(signed(120.0, UiLang::PtBr), "+120");
        assert_eq!(signed(-85.5, UiLang::PtBr), "\u{2212}85,5");
        assert_eq!(signed(-85.5, UiLang::En), "\u{2212}85.5");
        assert_eq!(signed(0.0, UiLang::En), "+0");
    }

    /// As trocas saem agrupadas por dia, na ordem do diário, e o dia de hoje se chama "Hoje".
    #[test]
    fn o_diario_agrupa_por_dia() {
        let meio_dia = T0 + 12.0 * 3_600_000.0;
        let troca = |at: f64| Trade { at, qty: 1.0, currency: "Divine".into(), ..Default::default() };
        let diario = [troca(meio_dia + 60_000.0), troca(meio_dia), troca(meio_dia - 3.0 * 86_400_000.0)];
        let dias = days(&diario);
        assert_eq!(dias.iter().map(|(_, lista)| lista.len()).collect::<Vec<_>>(), vec![2, 1]);
        let dict = Dictionary::new(UiLang::PtBr);
        let hoje = local_time::local(meio_dia as i64);
        assert_eq!(day_label(dict, UiLang::PtBr, &dias[0].0, &hoje), "Hoje");
        assert_eq!(day_label(dict, UiLang::PtBr, &dias[1].0, &hoje), dias[1].0.short(UiLang::PtBr));
        assert!(days(&[]).is_empty());
    }

    /// A régua acende do centro até a marca e para no fim, mesmo quando a diferença passa de 30%.
    #[test]
    fn a_regua_vai_do_centro_ate_a_marca() {
        assert_eq!(ruler_parts(13.3), (300, 133, 167, true));
        assert_eq!(ruler_parts(-16.7), (133, 167, 300, false));
        assert_eq!(ruler_parts(80.0), (300, 300, 0, true));
        assert_eq!(ruler_parts(0.0), (300, 0, 300, true));
    }
}
