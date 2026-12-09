//! Regex: o menu rápido — porte do `RegexSettingsComponent`, que até 09/12/2026 era a subaba Ajustes da Regex. Agora
//! mora só aqui; a Regex tem o botão "Ajustes".

use iced::widget::Column;
use iced::Element;

use gde_core::config::AppConfig;

use super::{Action, Scene, Section};
use crate::theme::{self as tk};
use crate::widgets;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    OnlyFavorites(bool),
    CloseAfter(bool),
    Remember(bool),
    AutoPaste(bool),
}

pub(super) fn update(message: Message, config: &mut AppConfig) -> Action {
    let quick = &mut config.regex.quick;
    match message {
        Message::OnlyFavorites(on) => quick.only_favorites = on,
        Message::CloseAfter(on) => quick.close_after = on,
        Message::Remember(on) => quick.remember = on,
        Message::AutoPaste(on) => quick.auto_paste = on,
    }
    Action::Save
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, super::Message> {
    let Scene { theme, dict, pace, config, .. } = scene;
    let quick = &config.regex.quick;
    let switch = |key: &str, about: Option<&str>, on: bool, message: fn(bool) -> Message| -> Element<'a, super::Message> {
        widgets::switch_row(theme, pace, dict.t(key), about.map(|key| dict.t(key)), on, move |on| {
            super::Message::Regex(message(on))
        })
    };
    let menu = super::group(
        theme,
        dict.t("settings.quick"),
        vec![
            switch("settings.quickFavs", Some("fs.quickFavs.d"), quick.only_favorites, Message::OnlyFavorites),
            switch("settings.quickClose", None, quick.close_after, Message::CloseAfter),
            switch("settings.quickRemember", None, quick.remember, Message::Remember),
            switch("fs.quickPaste", Some("fs.quickPaste.d"), quick.auto_paste, Message::AutoPaste),
        ],
    );
    let keys = super::keys_group(scene, vec![("regexMenu", dict.t("fs.quickKey"), None)]);
    let foot = Column::new()
        .push(super::note(theme, dict.t("regex.englishOnly"), tk::MUTED))
        .push(super::note(theme, dict.t("set.regex.foot"), tk::MUTED));
    super::sheet(theme, vec![super::head(scene, Section::Regex), menu.into(), keys, foot.into()])
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::*;

    #[test]
    fn cada_chave_mexe_so_na_sua() {
        let mut cfg = config_de_teste();
        for message in [
            Message::OnlyFavorites(false),
            Message::CloseAfter(false),
            Message::Remember(false),
            Message::AutoPaste(false),
        ] {
            assert_eq!(update(message, &mut cfg), Action::Save);
        }
        let quick = &cfg.regex.quick;
        assert!(!quick.only_favorites && !quick.close_after && !quick.remember && !quick.auto_paste);
        update(Message::Remember(true), &mut cfg);
        assert!(cfg.regex.quick.remember && !cfg.regex.quick.auto_paste);
    }
}
