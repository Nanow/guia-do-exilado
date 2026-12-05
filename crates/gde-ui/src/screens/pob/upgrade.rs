//! PoB2 → Buscar upgrade (Fase C5 de `docs/PLANO_COMPARADOR_POB2.md`): busca anúncios no site de trade público e simula
//! cada um na build pelo PoB2.

use iced::widget::{column, text};
use iced::Element;

use gde_core::config::AppConfig;
use gde_core::Dictionary;

use crate::motion::Pace;
use crate::screens::tools::{card, card_head};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::Icon;

#[derive(Debug, Clone)]
pub enum Message {}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    SaveConfig,
}

#[derive(Debug, Default)]
pub struct State {
    /// O slot escolhido (o nome do PoB2: `Helmet`, `Ring 1`).
    slot: String,
    /// O item copiado no jogo (pelo popup), que a busca põe no slot antes de calcular os pesos.
    item: Option<String>,
}

impl State {
    /// Abre a busca para este slot (do "Buscar upgrade para…" da subaba Comparar ou do popup da omnikey).
    pub fn pick_slot(&mut self, slot: &str) {
        slot.clone_into(&mut self.slot);
    }

    /// O item copiado no jogo, pelo "Buscar upgrade" do popup.
    pub fn from_item(&mut self, text: String) {
        self.item = Some(text);
    }

    pub fn update(&mut self, message: Message, _config: &mut AppConfig) -> Action {
        match message {}
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, _pace: Pace, _config: &'a AppConfig) -> Element<'a, Message> {
        card(
            theme,
            column![
                card_head(theme, Icon::Search, dict.t("pob.trade.title"), None),
                text(dict.t("pob.card.loading")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT_2),
            ]
            .spacing(theme.px(10.0)),
        )
    }
}
