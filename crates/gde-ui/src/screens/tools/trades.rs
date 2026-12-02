//! Ferramentas → Trocas — porte de `trades.component.ts`.
//!
//! Inspirado no Vaal Street do Exile-UI, sem ler a tela: uma calculadora de razão entre duas ofertas e um
//! diário de compras e vendas preenchido à mão. Não toca no jogo nem no site de trade. As contas são do
//! `gde_core::tools`; quem guarda é o [`Desk`].

use iced::widget::{column, container, row, text, Column, Row, Space};
use iced::{Element, Length, Padding};

use gde_core::data::NameKind;
use gde_core::tools::{self as rules, Trade, TradeKind, CURRENCIES};
use gde_core::{Dictionary, GameView, UiLang};

use super::{card, card_head, labeled, tile_style, Ctx};
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon};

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

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, lang: UiLang, desk: &'a Desk) -> Element<'a, Message> {
        column![self.ratio(theme, dict), self.log(theme, dict, view, lang, &desk.trades)].spacing(theme.px(14.0)).into()
    }

    fn ratio<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let (give, get) = (number(&self.give), number(&self.get));
        let shown = rules::ratio(give, get);
        let pair = |left: String, left_value: &'a str, left_field: Ratio, right: String, right_value: &'a str, right_field: Ratio| -> Element<'a, Message> {
            row![
                container(labeled(theme, left, widgets::field(theme, "0", left_value, move |v| Message::Ratio(left_field, v)))).width(Length::Fill),
                text("→").font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::COPPER_2),
                container(labeled(theme, right, widgets::field(theme, "0", right_value, move |v| Message::Ratio(right_field, v)))).width(Length::Fill),
            ]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::End)
            .into()
        };
        let out = |value: Option<f64>, label: String| -> Element<'a, Message> {
            container(
                column![
                    text(value.map_or_else(|| "—".to_owned(), rules::fixed2)).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
                    text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED),
                ]
                .spacing(theme.px(2.0)),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(6.0), theme.px(12.0)]))
            .style(tile_style)
            .into()
        };
        let mut body = Column::new()
            .spacing(theme.px(12.0))
            .push(card_head(theme, Icon::Coins, dict.t("trades.ratio"), None))
            .push(text(dict.t("trades.ratioHint")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED))
            .push(pair(dict.t("trades.give"), &self.give, Ratio::Give, dict.t("trades.get"), &self.get, Ratio::Get))
            .push(
                row![out(shown.map(|(per_one, _)| per_one), dict.t("trades.perOne")), out(shown.map(|(_, inverse)| inverse), dict.t("trades.inverse"))]
                    .spacing(theme.px(10.0)),
            )
            .push(pair(
                dict.t("trades.marketGive"),
                &self.market_give,
                Ratio::MarketGive,
                dict.t("trades.marketGet"),
                &self.market_get,
                Ratio::MarketGet,
            ));
        if let Some(diff) = rules::ratio_diff(give, get, number(&self.market_give), number(&self.market_get)) {
            let (key, tint) = if diff >= 0.0 { ("trades.better", tk::OK) } else { ("trades.worse", tk::DANGER) };
            body = body.push(
                text(format!("{} {}%", dict.t(key), rules::plain(diff.abs()))).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tint),
            );
        }
        card(theme, body)
    }

    fn log<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, lang: UiLang, trades: &'a [Trade]) -> Element<'a, Message> {
        let money = |short: &str| view.game_name(rules::currency_name(short), Some(NameKind::Items));
        let right: Option<Element<'a, Message>> = match (trades.is_empty(), self.asking) {
            (true, _) => None,
            (false, false) => Some(widgets::link(theme, dict.t("trades.clear"), Message::Clear)),
            (false, true) => Some(
                row![
                    text(dict.t("trades.clearConfirm")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::WARN),
                    widgets::small_btn(theme, dict.t("trades.clear"), Message::ConfirmClear, true),
                    widgets::small_btn(theme, dict.t("tools.cancel"), Message::CancelClear, false),
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center)
                .into(),
            ),
        };
        let kinds = vec![
            Choice { value: TradeKind::Sell, label: dict.t("trades.sold") },
            Choice { value: TradeKind::Buy, label: dict.t("trades.bought") },
        ];
        let chosen_kind = kinds.iter().find(|choice| choice.value == self.kind).cloned();
        let currencies: Vec<Choice<&'static str>> =
            CURRENCIES.iter().map(|(short, _)| Choice { value: *short, label: money(short) }).collect();
        let chosen_currency = currencies.iter().find(|choice| choice.value == self.currency).cloned();
        let form = row![
            container(widgets::select(theme, kinds, chosen_kind, |choice: Choice<TradeKind>| Message::Kind(choice.value))).width(Length::Fixed(theme.px(150.0))),
            widgets::field(theme, &dict.t("trades.what"), &self.what, Message::What).on_submit(Message::Add),
            container(widgets::field(theme, "1", &self.qty, Message::Qty).on_submit(Message::Add)).width(Length::Fixed(theme.px(90.0))),
            container(widgets::select(theme, currencies, chosen_currency, |choice: Choice<&'static str>| Message::Currency(choice.value))).width(Length::Fixed(theme.px(190.0))),
            widgets::small_btn_maybe(theme, format!("+ {}", dict.t("trades.add")), (number(&self.qty) > 0.0).then_some(Message::Add), true),
        ]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center);

        let mut body = Column::new().spacing(theme.px(10.0)).push(card_head(theme, Icon::Book, dict.t("trades.log"), right)).push(form);
        let balance = rules::balance(trades);
        if !balance.is_empty() {
            let line = balance.iter().fold(
                Row::new()
                    .spacing(theme.px(14.0))
                    .align_y(iced::Alignment::Center)
                    .push(text(dict.t("trades.balance")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED)),
                |line, (currency, value)| {
                    let sign = if *value > 0.0 { "+" } else { "" };
                    line.push(
                        text(format!("{sign}{} {}", rules::plain(*value), money(currency)))
                            .font(tk::title_font())
                            .size(theme.fs(Fs::Md))
                            .color(if *value >= 0.0 { tk::OK } else { tk::DANGER }),
                    )
                },
            );
            body = body.push(line.wrap());
        }
        for trade in trades {
            let sold = trade.kind == TradeKind::Sell;
            body = body.push(
                container(
                    row![
                        text(gde_platform::local_time::local(trade.at as i64).short(lang))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Sm))
                            .color(tk::MUTED)
                            .width(Length::Fixed(theme.px(56.0))),
                        text(dict.t(if sold { "trades.sold" } else { "trades.bought" }))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Sm))
                            .color(if sold { tk::OK } else { tk::DANGER })
                            .width(Length::Fixed(theme.px(80.0))),
                        container(text(if trade.what.is_empty() { "—".to_owned() } else { widgets::ellipsis(&trade.what, 48) }).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT_2))
                            .width(Length::Fill),
                        text(format!("{} {}", rules::plain(trade.qty), money(&trade.currency))).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
                        widgets::tool(theme, Icon::Trash, tk::MUTED, dict.t("tools.remove"), Some(Message::Remove(trade.id.clone()))),
                    ]
                    .spacing(theme.px(12.0))
                    .align_y(iced::Alignment::Center),
                )
                .padding(Padding::from([theme.px(4.0), theme.px(10.0)]))
                .style(tile_style),
            );
        }
        if trades.is_empty() {
            body = body.push(text(dict.t("trades.empty")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        }
        body = body.push(Space::new().height(theme.px(2.0)));
        card(theme, body)
    }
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
}
