//! Ajustes da Campanha: o guia, o cronômetro e o HUD — porte do `CampaignSettingsComponent`.
//!
//! As mesmas chaves das Configurações, onde quem está na Campanha as procura. As teclas são do sistema: aqui se
//! mostra o comando que cada uma roda.

use iced::widget::{column, container, Column};
use iced::{Element, Padding};

use gde_core::config::{AppConfig, Hud, Timer};

use super::{page, say, Scene};
use crate::theme::{self as tk, Fs};
use crate::widgets;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Message {
    LeagueStart(bool),
    Optionals(bool),
    AutoAdvance(bool),
    Timer(bool),
    AutoStart(bool),
    PauseFocus(bool),
    PauseAfk(bool),
    AfkSeconds(u32),
    PauseHideout(bool),
    Hud(bool),
    OnlyWithGame(bool),
    CampaignOnly(bool),
    ShowTimers(bool),
    Opacity(f64),
    ResetHud,
}

/// O que a raiz faz depois.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A config mudou: grave.
    Save,
    /// O HUD volta para o lugar de fábrica, que depende do monitor.
    ResetHud,
}

/// De quanto em quanto tempo sem mexer o cronômetro pode ser mandado parar, em segundos.
const AFK: std::ops::RangeInclusive<u32> = 5..=600;
const AFK_STEP: u32 = 5;
const OPACITY: std::ops::RangeInclusive<f64> = 0.4..=1.0;

pub fn update(message: Message, config: &mut AppConfig) -> Outcome {
    let (guide, timer, hud) = (&mut config.guide, &mut config.timer, &mut config.hud);
    match message {
        Message::LeagueStart(on) => guide.league_start = on,
        Message::Optionals(on) => guide.show_optionals = on,
        Message::AutoAdvance(on) => guide.auto_advance = on,
        Message::Timer(on) => timer.enabled = on,
        Message::AutoStart(on) => timer.auto_start = on,
        Message::PauseFocus(on) => timer.pause_on_focus_loss = on,
        Message::PauseAfk(on) => timer.pause_afk = on,
        Message::AfkSeconds(seconds) => timer.afk_seconds = seconds.clamp(*AFK.start(), *AFK.end()),
        Message::PauseHideout(on) => timer.pause_in_hideout = on,
        Message::Hud(on) => hud.enabled = on,
        Message::OnlyWithGame(on) => hud.only_with_game = on,
        Message::CampaignOnly(on) => hud.hide_outside_campaign = on,
        Message::ShowTimers(on) => hud.show_timers = on,
        Message::Opacity(value) => {
            let rounded = (value * 50.0).round() / 50.0;
            hud.opacity = rounded.clamp(*OPACITY.start(), *OPACITY.end());
        }
        Message::ResetHud => return Outcome::ResetHud,
    }
    Outcome::Save
}

/// As ações que o jogador registra no sistema, e o nome de cada uma.
const ACTIONS: [(&str, &str); 4] = [
    ("prev", "settings.hk.prev"),
    ("next", "settings.hk.next"),
    ("pause", "settings.hk.pause"),
    ("toggleHud", "settings.hk.toggleHud"),
];

pub(super) fn view<'a>(scene: Scene<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, env, .. } = scene;
    let (guide, timer, hud) = (&config.guide, &config.timer, &config.hud);
    let switch = |key: &str, about: Option<&str>, on: bool, message: fn(bool) -> Message| {
        widgets::switch_row(theme, pace, dict.t(key), about.map(|key| dict.t(key)), on, message)
    };
    // Um grupo é o título e as linhas, com um fio entre elas.
    let group = |title: &str, rows: Vec<Element<'a, Message>>| {
        let mut list = Column::new().push(widgets::group_head(theme, &dict.t(title)));
        for (index, line) in rows.into_iter().enumerate() {
            if index > 0 {
                list = list.push(widgets::hairline(tk::LINE));
            }
            list = list.push(line);
        }
        list
    };
    let note = |content: String| {
        container(say(theme, content, Fs::Sm, tk::WARN))
            .padding(Padding { bottom: theme.px(14.0), ..Padding::ZERO })
    };

    let guide = group(
        "settings.guide",
        vec![
            switch("settings.leagueStart", Some("fs.leagueStart.d"), guide.league_start, Message::LeagueStart),
            switch("settings.showOptionals", Some("fs.showOptionals.d"), guide.show_optionals, Message::Optionals),
            switch("settings.autoAdvance", Some("fs.autoAdvance.d"), guide.auto_advance, Message::AutoAdvance),
        ],
    );

    let mut focus = column![switch(
        "settings.pauseFocus",
        None,
        timer.pause_on_focus_loss,
        Message::PauseFocus
    )];
    if !env.focus_detection {
        focus = focus.push(note(dict.t("settings.focusUnavailable")));
    }
    let mut clock = vec![
        switch("settings.timerEnabled", None, timer.enabled, Message::Timer),
        switch("settings.autoStart", Some("fs.autoStart.d"), timer.auto_start, Message::AutoStart),
        focus.into(),
        switch("settings.pauseAfk", None, timer.pause_afk, Message::PauseAfk),
    ];
    if timer.pause_afk {
        let now = timer.afk_seconds;
        let to = |target: u32| (target != now).then_some(Message::AfkSeconds(target));
        clock.push(widgets::setting_row(
            theme,
            dict.t("settings.afkSeconds"),
            None,
            widgets::stepper(
                theme,
                pace,
                format!("{now} s"),
                to(now.saturating_sub(AFK_STEP).max(*AFK.start()).min(now)),
                to(now.saturating_add(AFK_STEP).min(*AFK.end()).max(now)),
                Message::AfkSeconds(Timer::default().afk_seconds),
            ),
        ));
    }
    clock.push(switch("settings.pauseHideout", None, timer.pause_in_hideout, Message::PauseHideout));
    let timer = group("settings.timer", clock);

    let overlay = group(
        "settings.hud",
        vec![
            switch("settings.hudEnabled", Some("fs.hud.d"), hud.enabled, Message::Hud),
            switch("settings.hudOnlyGame", None, hud.only_with_game, Message::OnlyWithGame),
            switch(
                "settings.hudCampaignOnly",
                Some("fs.hudCampaignOnly.d"),
                hud.hide_outside_campaign,
                Message::CampaignOnly,
            ),
            switch("settings.hudTimers", None, hud.show_timers, Message::ShowTimers),
            widgets::setting_row(
                theme,
                dict.t("settings.hudOpacity"),
                None,
                widgets::percent_stepper(
                    theme,
                    pace,
                    OPACITY,
                    0.05,
                    // Valor estranho no arquivo desenha opaco; é o que se mostra.
                    if hud.opacity > 0.0 { hud.opacity.min(1.0) } else { 1.0 },
                    Message::Opacity,
                    Message::Opacity(Hud::default().opacity),
                ),
            ),
            widgets::setting_row(
                theme,
                dict.t("fs.hudPos"),
                Some(dict.t("fs.hudPos.d")),
                widgets::btn(theme, dict.t("fs.hudPos.btn"), Message::ResetHud, false),
            ),
        ],
    );

    let keys = ACTIONS.iter().fold(
        column![
            widgets::group_head(theme, &dict.t("set.group.ovKeys")),
            container(say(theme, dict.t("set.ovKeys.d"), Fs::Sm, tk::MUTED))
                .padding(Padding { top: theme.px(10.0), bottom: theme.px(4.0), ..Padding::ZERO }),
        ],
        |list, (id, label)| {
            let command = say(theme, crate::screens::settings::shortcut_text(config, dict, id), Fs::Md, tk::COPPER_2);
            list.push(widgets::setting_row(theme, dict.t(label), None, command))
        },
    );

    page(theme, column![guide, timer, overlay, keys].spacing(theme.px(36.0)), 720.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::UiLang;

    fn config() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    #[test]
    fn cada_chave_mexe_so_na_sua() {
        type Liga = fn(bool) -> Message;
        type Le = fn(&AppConfig) -> bool;
        let chaves: [(Liga, Le); 11] = [
            (Message::LeagueStart, |c| c.guide.league_start),
            (Message::Optionals, |c| c.guide.show_optionals),
            (Message::AutoAdvance, |c| c.guide.auto_advance),
            (Message::Timer, |c| c.timer.enabled),
            (Message::AutoStart, |c| c.timer.auto_start),
            (Message::PauseFocus, |c| c.timer.pause_on_focus_loss),
            (Message::PauseAfk, |c| c.timer.pause_afk),
            (Message::PauseHideout, |c| c.timer.pause_in_hideout),
            (Message::OnlyWithGame, |c| c.hud.only_with_game),
            (Message::CampaignOnly, |c| c.hud.hide_outside_campaign),
            (Message::ShowTimers, |c| c.hud.show_timers),
        ];
        for (i, (message, _)) in chaves.iter().enumerate() {
            let mut cfg = config();
            let antes: Vec<bool> = chaves.iter().map(|(_, le)| le(&cfg)).collect();
            assert_eq!(update(message(!antes[i]), &mut cfg), Outcome::Save);
            for (j, (_, le)) in chaves.iter().enumerate() {
                assert_eq!(le(&cfg), antes[j] != (i == j), "a chave {i} mexeu na {j}");
            }
        }
    }

    #[test]
    fn os_numeros_ficam_dentro_da_faixa() {
        let mut cfg = config();
        for (pedido, vale) in [(0, 5), (4, 5), (37, 37), (9_999, 600)] {
            update(Message::AfkSeconds(pedido), &mut cfg);
            assert_eq!(cfg.timer.afk_seconds, vale);
        }
        for (pedido, vale) in [(0.0, 0.4), (0.94, 0.94), (2.0, 1.0)] {
            update(Message::Opacity(pedido), &mut cfg);
            assert!((cfg.hud.opacity - vale).abs() < 1e-9, "{pedido}");
        }
    }

    #[test]
    fn voltar_o_hud_ao_lugar_e_pedido_da_raiz() {
        let mut cfg = config();
        let antes = cfg.clone();
        assert_eq!(update(Message::ResetHud, &mut cfg), Outcome::ResetHud);
        assert_eq!(cfg, antes);
    }
}
