//! Ajustes do menu rápido — porte do `RegexSettingsComponent`.

use iced::widget::{column, container, scrollable, text};
use iced::{Element, Length, Padding};

use gde_core::config::AppConfig;

use super::{say, Action, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets;

#[derive(Debug, Clone, Copy)]
pub enum Message {
    OnlyFavorites(bool),
    CloseAfter(bool),
    Remember(bool),
    AutoPaste(bool),
}

pub fn update(message: Message, config: &mut AppConfig) -> Action {
    let quick = &mut config.regex.quick;
    match message {
        Message::OnlyFavorites(on) => quick.only_favorites = on,
        Message::CloseAfter(on) => quick.close_after = on,
        Message::Remember(on) => quick.remember = on,
        Message::AutoPaste(on) => quick.auto_paste = on,
    }
    Action::Save
}

pub fn view<'a>(scene: Scene<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config } = scene;
    let quick = &config.regex.quick;
    let head = widgets::section_head(theme, dict.t("settings.quick"), dict.t("fs.quick.d"));
    // No modo do sistema, o comando que a tecla roda; no que lê o teclado, a tecla (Configurações → Atalhos).
    let key = widgets::setting_row(
        theme,
        dict.t("fs.quickKey"),
        Some(dict.t("set.ovKeys.d")),
        text(crate::screens::settings::shortcut_text(config, dict, "regexMenu"))
            .font(tk::body_font())
            .size(theme.fs(Fs::Md))
            .color(tk::COPPER_2),
    );
    let switches = column![
        key,
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("settings.quickFavs"),
            Some(dict.t("fs.quickFavs.d")),
            quick.only_favorites,
            Message::OnlyFavorites,
        ),
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("settings.quickClose"),
            None,
            quick.close_after,
            Message::CloseAfter
        ),
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("settings.quickRemember"),
            None,
            quick.remember,
            Message::Remember
        ),
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("fs.quickPaste"),
            Some(dict.t("fs.quickPaste.d")),
            quick.auto_paste,
            Message::AutoPaste,
        ),
    ];
    let note = say(theme, dict.t("regex.englishOnly"), Fs::Sm, tk::MUTED);
    let page = container(column![head, switches, note].spacing(theme.px(30.0)).max_width(theme.px(720.0)))
        .width(Length::Fill)
        .padding(Padding { top: theme.px(34.0), right: theme.px(34.0), bottom: theme.px(34.0), left: theme.px(100.0) });
    scrollable(page).height(Length::Fill).into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::config;
    use super::*;

    #[test]
    fn cada_chave_mexe_so_na_sua() {
        let mut cfg = config();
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
