//! Itens e waystones: o popup do item (com a omnikey) e o do waystone. Até 09/12/2026 eram a subaba Ajustes dos Mapas,
//! e as duas chaves de ligar apareciam de novo em Overlays. Agora moram só aqui; os Mapas têm o botão "Ajustes".

use iced::widget::{row, Column};
use iced::{Alignment, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::maps::profiles as map_profiles;

use super::{Action, Scene, Section};
use crate::theme::{self as tk, Fs};
use crate::widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Mostrar o popup ao copiar um waystone.
    Enabled(bool),
    Compact(bool),
    HideNeutral(bool),
    /// "Restaurar" as notas padrão: abre a pergunta.
    AskReset,
    CancelReset,
    /// A resposta "Restaurar" da pergunta.
    Reset,
    ItemInfo(bool),
    Omnikey(bool),
}

/// O que a tela faz depois.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// Abra a pergunta de voltar as notas ao padrão.
    Ask,
    Done(Action),
}

/// `asked`: a pergunta estava aberta (só então o "Restaurar" vale).
pub(super) fn update(message: Message, config: &mut AppConfig, asked: bool) -> Outcome {
    let (map, item) = (&mut config.map_info, &mut config.item_info);
    match message {
        Message::Enabled(on) => map.enabled = on,
        Message::Compact(on) => map.compact = on,
        Message::HideNeutral(on) => map.hide_neutral = on,
        Message::ItemInfo(on) => item.enabled = on,
        // A omnikey é um atalho: ligar e desligar mexe no que está no ar.
        Message::Omnikey(on) => {
            item.omnikey = on;
            return Outcome::Done(Action::Hotkeys);
        }
        Message::AskReset => return Outcome::Ask,
        Message::Reset if asked => map_profiles::reset_ranks(map),
        Message::Reset | Message::CancelReset => return Outcome::Done(Action::None),
    }
    Outcome::Done(Action::Save)
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, super::Message> {
    let Scene { theme, dict, pace, config, state, .. } = scene;
    let (map, item) = (&config.map_info, &config.item_info);
    let send = super::Message::Items;
    let switch = |key: &str, about: Option<&str>, on: bool, message: fn(bool) -> Message| -> Element<'a, super::Message> {
        widgets::switch_row(theme, pace, dict.t(key), about.map(|key| dict.t(key)), on, move |on| send(message(on)))
    };

    let item = super::group(
        theme,
        dict.t("set.ov.itemPopup"),
        vec![
            switch("settings.itemInfoEnabled", Some("fs.itemInfo.d"), item.enabled, Message::ItemInfo),
            switch("settings.omnikeyEnabled", Some("fs.omnikey.d"), item.omnikey, Message::Omnikey),
            super::note(theme, dict.t("fs.omnikey.note"), tk::MUTED),
        ],
    );

    let reset: Element<'a, super::Message> = if state.resetting {
        row![
            super::say(theme, dict.t("map.resetConfirm"), Fs::Md, tk::TEXT).width(Length::Fill),
            widgets::small_btn(theme, dict.t("tools.cancel"), send(Message::CancelReset), false),
            widgets::small_btn(theme, dict.t("map.reset.btn"), send(Message::Reset), true),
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
            widgets::btn(theme, dict.t("map.reset.btn"), send(Message::AskReset), false),
        )
    };
    let waystone = super::group(
        theme,
        dict.t("set.ov.wayPopup"),
        vec![
            switch("map.enabled", Some("set.ov.map.d"), map.enabled, Message::Enabled),
            switch("map.compact", Some("map.compact.d"), map.compact, Message::Compact),
            switch("map.hideNeutral", None, map.hide_neutral, Message::HideNeutral),
            reset,
        ],
    );

    let keys = super::keys_group(scene, vec![("omnikey", dict.t("settings.hk.omnikey"), Some(dict.t("fs.omnikey.d")))]);
    super::sheet(theme, vec![super::head(scene, Section::Items), item.into(), waystone.into(), Column::new().push(keys).into()])
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::{Message as Tela, State};
    use super::*;

    use gde_core::maps::{interest, rank};

    #[test]
    fn cada_chave_mexe_so_na_sua() {
        let mut config = config_de_teste();
        for message in [Message::Enabled(false), Message::Compact(false), Message::HideNeutral(true)] {
            assert_eq!(update(message, &mut config, false), Outcome::Done(Action::Save));
        }
        let map = &config.map_info;
        assert!(!map.enabled && !map.compact && map.hide_neutral);
        assert!(config.item_info.enabled && config.item_info.omnikey);
        update(Message::ItemInfo(false), &mut config, false);
        assert!(!config.item_info.enabled && config.item_info.omnikey);
        assert_eq!(update(Message::Omnikey(false), &mut config, false), Outcome::Done(Action::Hotkeys), "a omnikey é atalho");
        assert!(!config.item_info.omnikey);
    }

    /// O "Restaurar" só vale com a pergunta aberta, e qualquer outro clique a fecha.
    #[test]
    fn voltar_as_notas_ao_padrao_pede_confirmacao() {
        let mut config = config_de_teste();
        let mut tela = State::default();
        map_profiles::click_skull(&mut config.map_info, "010", 2);
        map_profiles::click_star(&mut config.map_info, "010", 2);
        assert_eq!(tela.update(Tela::Items(Message::Reset), &mut config), Action::None);
        tela.update(Tela::Items(Message::AskReset), &mut config);
        assert!(tela.resetting);
        tela.update(Tela::Items(Message::CancelReset), &mut config);
        assert_eq!(tela.update(Tela::Items(Message::Reset), &mut config), Action::None);
        tela.update(Tela::Items(Message::AskReset), &mut config);
        tela.update(Tela::Items(Message::Compact(true)), &mut config);
        assert!(!tela.resetting, "outro clique fecha a pergunta");
        assert!(rank(&config.map_info, "010") > 0);
        tela.update(Tela::Items(Message::AskReset), &mut config);
        assert_eq!(tela.update(Tela::Items(Message::Reset), &mut config), Action::Save);
        assert_eq!((rank(&config.map_info, "010"), interest(&config.map_info, "010")), (0, 2));
    }
}
