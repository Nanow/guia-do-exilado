//! O botão "Buscar no site de trade" de uma tela: o que aconteceu no último pedido, o rosto do botão e a linha debaixo
//! dele. Os Mapas (Buscar) e as tábuas (Ferramentas › Regex) usam o mesmo.
//!
//! A tela não fala com a rede: devolve uma ação, a raiz manda o pedido ([`Trade::sent`]) e conta como foi
//! ([`Trade::done`]).

use std::time::{Duration, Instant};

use iced::widget::{container, row, scrollable, text};
use iced::{Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::price::SiteRarity;
use gde_core::Dictionary;

use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quanto a linha "aberto no navegador" fica à vista.
const SHOWN: Duration = Duration::from_millis(3_000);

/// O que aconteceu no último clique.
#[derive(Debug, Default, Clone, PartialEq)]
pub enum Trade {
    #[default]
    Idle,
    /// O pedido saiu e a resposta não voltou.
    Opening,
    /// Abriu no navegador. A linha que diz isso some sozinha, neste instante.
    Opened(Instant),
    /// Não deu. Quando o site pediu para esperar, `wait` diz até quando: o botão fica apagado até lá.
    Failed { text: String, wait: Option<Instant> },
}

impl Trade {
    /// O relógio da raiz: o que é passageiro some.
    pub fn tick(&mut self, now: Instant) {
        let over = match self {
            Self::Opened(until) | Self::Failed { wait: Some(until), .. } => now >= *until,
            _ => false,
        };
        if over {
            *self = Self::Idle;
        }
    }

    /// A raiz mandou a busca ao site: o botão espera a resposta.
    pub fn sent(&mut self) {
        *self = Self::Opening;
    }

    /// A busca abriu no navegador (`Ok`) ou não: a frase do erro e, quando o site disse, em quantos segundos dá para
    /// tentar de novo.
    pub fn done(&mut self, outcome: Result<(), (String, Option<u64>)>, now: Instant) {
        *self = match outcome {
            Ok(()) => Self::Opened(now + SHOWN),
            Err((text, wait)) => Self::Failed { text, wait: wait.map(|seconds| now + Duration::from_secs(seconds)) },
        };
    }

    /// Um pedido por vez: o botão já fica apagado, mas um clique duplo não manda dois.
    pub fn is_opening(&self) -> bool {
        *self == Self::Opening
    }

    /// O rosto do botão: o ícone, as palavras e se ele aceita o clique agora. `ready`: há o que buscar.
    pub fn face(&self, dict: Dictionary, now: Instant, ready: bool) -> (Icon, String, bool) {
        // Segundos até poder tentar de novo, arredondados para cima: "0 s" com o botão apagado seria mentira.
        let waiting = match self {
            Self::Failed { wait: Some(until), .. } if *until > now => {
                Some(until.duration_since(now).as_millis().div_ceil(1000))
            }
            _ => None,
        };
        match (self, waiting) {
            (Self::Opening, _) => (Icon::Timer, dict.t("mp.trade.opening"), false),
            (_, Some(seconds)) => (Icon::Globe, dict.tp("mp.trade.wait", &[("n", &seconds.to_string())]), false),
            (Self::Failed { wait: None, .. }, _) => (Icon::Globe, dict.t("mp.trade.retry"), ready),
            _ => (Icon::Globe, dict.t("mp.trade.open"), ready),
        }
    }

    /// A linha debaixo do botão. `idle` é o que ela diz enquanto nada foi pedido.
    pub fn line<'a, M: 'a>(&self, theme: Theme, dict: Dictionary, idle: String) -> Element<'a, M> {
        let plain = |words: String| text(words).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED).into();
        match self {
            Self::Idle => plain(idle),
            Self::Opening => plain(dict.t("mp.trade.sending")),
            Self::Opened(_) => flag(theme, Icon::Check, tk::OK, dict.t("mp.trade.opened")),
            Self::Failed { text, wait } => {
                flag(theme, Icon::Danger, if wait.is_some() { tk::WARN } else { tk::DANGER }, text.clone())
            }
        }
    }
}

/// Um aviso curto, com o ícone na frente.
pub fn flag<'a, M: 'a>(theme: Theme, icon: Icon, tint: Color, words: String) -> Element<'a, M> {
    row![
        container(widgets::glyph(theme, icon, theme.px(15.0), tint)).padding(Padding { top: theme.px(3.0), ..Padding::ZERO }),
        text(words).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tint).width(Length::Fill),
    ]
    .spacing(theme.px(8.0))
    .into()
}

/// Um aviso que pode sair comprido (uma lista de nomes): tem altura limite e rola por dentro, para não empurrar para
/// fora da janela os botões que vêm depois dele.
pub fn long_flag<'a, M: 'a>(theme: Theme, icon: Icon, tint: Color, words: String) -> Element<'a, M> {
    let inner = container(flag(theme, icon, tint, words)).padding(Padding { right: theme.px(10.0), ..Padding::ZERO });
    container(scrollable(inner).direction(widgets::slim_bar()).style(widgets::slim_rail))
        .max_height(theme.px(62.0))
        .into()
}

/// O nome de uma raridade no filtro do site.
pub const fn rarity_key(rarity: SiteRarity) -> &'static str {
    match rarity {
        SiteRarity::Any => "mp.site.rarity.any",
        SiteRarity::Normal => "mp.site.rarity.normal",
        SiteRarity::Magic => "mp.site.rarity.magic",
        SiteRarity::Rare => "mp.site.rarity.rare",
    }
}

/// "Liga: … · tipo de anúncio": os dois vêm dos ajustes da checagem de preço.
pub fn meta(config: &AppConfig, dict: Dictionary) -> String {
    let league = Some(config.price.league.trim())
        .filter(|league| !league.is_empty())
        .map_or_else(|| dict.t("set.price.league.auto"), str::to_owned);
    let listing = dict.t(&format!("price.listing.{}", config.price.listing.option()));
    dict.tp("mp.trade.meta", &[("league", &league), ("listing", &listing)])
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::UiLang;

    #[test]
    fn o_botao_espera_avisa_e_volta_sozinho() {
        let dict = Dictionary::new(UiLang::PtBr);
        let agora = Instant::now();
        let mut pedido = Trade::default();
        assert!(pedido.face(dict, agora, true).2 && !pedido.face(dict, agora, false).2);
        pedido.sent();
        assert!(pedido.is_opening() && !pedido.face(dict, agora, true).2);

        pedido.done(Ok(()), agora);
        pedido.tick(agora + Duration::from_secs(1));
        assert!(matches!(pedido, Trade::Opened(_)), "a linha fica um pouco");
        pedido.tick(agora + SHOWN);
        assert_eq!(pedido, Trade::Idle);

        // O site pediu para esperar: o botão fica apagado, conta os segundos e volta sozinho.
        pedido.done(Err(("espere".into(), Some(30))), agora);
        let (_, palavras, aceita) = pedido.face(dict, agora + Duration::from_millis(500), true);
        assert!(!aceita && palavras.contains("30"), "{palavras}");
        pedido.tick(agora + Duration::from_secs(31));
        assert_eq!(pedido, Trade::Idle);

        // Erro sem prazo fica até o próximo clique, e o botão convida a tentar de novo.
        pedido.done(Err(("sem conexão".into(), None)), agora);
        pedido.tick(agora + Duration::from_secs(3600));
        assert!(matches!(pedido, Trade::Failed { wait: None, .. }));
        assert_eq!(pedido.face(dict, agora, true).1, dict.t("mp.trade.retry"));
    }
}
