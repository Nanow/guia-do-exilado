//! Ajustes dos Mapas: o popup do waystone e o do item.

use iced::widget::{column, container, row, Column};
use iced::{Alignment, Element, Length, Padding};

use gde_core::map_profiles;

use super::{page, say, Action, Desk, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    Enabled(bool),
    Compact(bool),
    HideNeutral(bool),
    AskReset,
    CancelReset,
    Reset,
    ItemInfo(bool),
    Omnikey(bool),
}

#[derive(Debug, Default)]
pub struct State {
    /// A pergunta de voltar as notas ao padrão está aberta.
    resetting: bool,
}

impl State {
    pub(super) fn disarm(&mut self) {
        self.resetting = false;
    }

    pub(super) fn update(&mut self, message: Message, desk: &mut Desk<'_>) -> Action {
        let asked = std::mem::take(&mut self.resetting);
        let (map, item) = (&mut desk.config.map_info, &mut desk.config.item_info);
        match message {
            Message::Enabled(on) => map.enabled = on,
            Message::Compact(on) => map.compact = on,
            Message::HideNeutral(on) => map.hide_neutral = on,
            Message::ItemInfo(on) => item.enabled = on,
            Message::Omnikey(on) => item.omnikey = on,
            Message::AskReset => {
                self.resetting = true;
                return Action::None;
            }
            Message::Reset if asked => map_profiles::reset_ranks(map),
            Message::Reset | Message::CancelReset => return Action::None,
        }
        Action::Save
    }

    pub(super) fn view<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, .. } = scene;
        let (map, item) = (&config.map_info, &config.item_info);
        let switch = |key: &str, about: Option<&str>, on: bool, message: fn(bool) -> Message| {
            widgets::switch_row(theme, pace, dict.t(key), about.map(|key| dict.t(key)), on, message)
        };
        let reset: Element<'a, Message> = if self.resetting {
            row![
                say(theme, dict.t("map.resetConfirm"), Fs::Md, tk::TEXT).width(Length::Fill),
                widgets::small_btn(theme, dict.t("tools.cancel"), Message::CancelReset, false),
                widgets::small_btn(theme, dict.t("map.reset.btn"), Message::Reset, true),
            ]
            .spacing(theme.px(10.0))
            .padding(Padding::from([theme.px(14.0), 0.0]))
            .align_y(Alignment::Center)
            .into()
        } else {
            widgets::setting_row(
                theme,
                dict.t("map.reset"),
                Some(dict.t("map.reset.d")),
                widgets::btn(theme, dict.t("map.reset.btn"), Message::AskReset, false),
            )
        };
        let line = || widgets::hairline(tk::LINE);
        let waystone = column![
            widgets::group_head(theme, &dict.t("map.overlay")),
            switch("map.enabled", None, map.enabled, Message::Enabled),
            line(),
            switch("map.compact", Some("map.compact.d"), map.compact, Message::Compact),
            line(),
            switch("map.hideNeutral", None, map.hide_neutral, Message::HideNeutral),
            line(),
            reset,
        ];
        let note = |key: &str| {
            container(say(theme, dict.t(key), Fs::Sm, tk::MUTED))
                .padding(Padding { top: theme.px(10.0), ..Padding::ZERO })
        };
        let command = say(theme, crate::screens::settings::shortcut_text(config, dict, "omnikey"), Fs::Md, tk::COPPER_2);
        let item = column![
            widgets::group_head(theme, &dict.t("settings.itemInfo")),
            switch("settings.itemInfoEnabled", Some("fs.itemInfo.d"), item.enabled, Message::ItemInfo),
            line(),
            switch("settings.omnikeyEnabled", Some("fs.omnikey.d"), item.omnikey, Message::Omnikey),
            line(),
            widgets::setting_row(theme, dict.t("settings.hk.omnikey"), Some(dict.t("set.ovKeys.d")), command),
            note("fs.omnikey.note"),
        ];
        page(theme, Column::new().spacing(theme.px(36.0)).push(waystone).push(item), 720.0)
    }
}

#[cfg(test)]
mod testes {
    use super::super::testes::Mesa;
    use super::super::{Message as Root, State as Tela};
    use super::*;

    use gde_core::maps::{interest, rank};

    fn manda(mesa: &mut Mesa, tela: &mut Tela, message: Message) -> Action {
        mesa.manda(tela, Root::Options(message))
    }

    #[test]
    fn cada_chave_mexe_so_na_sua() {
        let mut mesa = Mesa::nova("ajustes");
        let mut tela = Tela::default();
        for message in [Message::Enabled(false), Message::Compact(false), Message::HideNeutral(true)] {
            assert_eq!(manda(&mut mesa, &mut tela, message), Action::Save);
        }
        let map = &mesa.config.map_info;
        assert!(!map.enabled && !map.compact && map.hide_neutral);
        assert!(mesa.config.item_info.enabled && mesa.config.item_info.omnikey);
        manda(&mut mesa, &mut tela, Message::ItemInfo(false));
        assert!(!mesa.config.item_info.enabled && mesa.config.item_info.omnikey);
        manda(&mut mesa, &mut tela, Message::Omnikey(false));
        assert!(!mesa.config.item_info.omnikey);
    }

    #[test]
    fn voltar_as_notas_ao_padrao_pede_confirmacao() {
        let mut mesa = Mesa::nova("padrao");
        let mut tela = Tela::default();
        map_profiles::click_skull(&mut mesa.config.map_info, "010", 2);
        map_profiles::click_star(&mut mesa.config.map_info, "010", 2);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Reset), Action::None);
        manda(&mut mesa, &mut tela, Message::AskReset);
        manda(&mut mesa, &mut tela, Message::CancelReset);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Reset), Action::None);
        assert!(rank(&mesa.config.map_info, "010") > 0);
        manda(&mut mesa, &mut tela, Message::AskReset);
        assert_eq!(manda(&mut mesa, &mut tela, Message::Reset), Action::Save);
        assert_eq!((rank(&mesa.config.map_info, "010"), interest(&mesa.config.map_info, "010")), (0, 2));
    }
}
