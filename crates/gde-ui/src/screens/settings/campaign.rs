//! Campanha: o guia, o cronômetro e o HUD — porte do `CampaignSettingsComponent`, que até 09/12/2026 era a subaba
//! Ajustes da Campanha (e o HUD aparecia de novo em Overlays). Agora mora só aqui; a Campanha tem o botão "Ajustes".

use iced::widget::{column, Column};
use iced::Element;

use gde_core::config::{AppConfig, Hud, Timer};

use super::{Action, Scene, Section};
use crate::theme::{self as tk};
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

/// De quanto em quanto tempo sem mexer o cronômetro pode ser mandado parar, em segundos.
const AFK: std::ops::RangeInclusive<u32> = 5..=600;
const AFK_STEP: u32 = 5;

pub(super) fn update(message: Message, config: &mut AppConfig) -> Action {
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
        Message::Opacity(value) => hud.set_opacity(value),
        // O lugar de fábrica depende do monitor: quem sabe é a raiz.
        Message::ResetHud => return Action::ResetHud,
    }
    Action::Save
}

/// As teclas da campanha, na ordem da tela de atalhos.
const KEYS: [&str; 4] = ["next", "prev", "pause", "toggleHud"];

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, super::Message> {
    let Scene { theme, dict, pace, config, facts, .. } = scene;
    let (guide, timer, hud) = (&config.guide, &config.timer, &config.hud);
    let switch = |key: &str, about: Option<&str>, on: bool, message: fn(bool) -> Message| -> Element<'a, super::Message> {
        let message = move |on| super::Message::Campaign(message(on));
        widgets::switch_row(theme, pace, dict.t(key), about.map(|key| dict.t(key)), on, message)
    };
    let send = super::Message::Campaign;

    let guide = super::group(
        theme,
        dict.t("settings.guide"),
        vec![
            switch("settings.leagueStart", Some("fs.leagueStart.d"), guide.league_start, Message::LeagueStart),
            switch("settings.showOptionals", Some("fs.showOptionals.d"), guide.show_optionals, Message::Optionals),
            switch("settings.autoAdvance", Some("fs.autoAdvance.d"), guide.auto_advance, Message::AutoAdvance),
        ],
    );

    let mut focus = column![switch("settings.pauseFocus", None, timer.pause_on_focus_loss, Message::PauseFocus)];
    if !facts.focus_detection {
        focus = focus.push(super::note(theme, dict.t("settings.focusUnavailable"), tk::WARN));
    }
    let mut clock = vec![
        switch("settings.timerEnabled", None, timer.enabled, Message::Timer),
        switch("settings.autoStart", Some("fs.autoStart.d"), timer.auto_start, Message::AutoStart),
        focus.into(),
        switch("settings.pauseAfk", None, timer.pause_afk, Message::PauseAfk),
    ];
    if timer.pause_afk {
        let now = timer.afk_seconds;
        let to = |target: u32| (target != now).then_some(send(Message::AfkSeconds(target)));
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
                send(Message::AfkSeconds(Timer::default().afk_seconds)),
            ),
        ));
    }
    clock.push(switch("settings.pauseHideout", None, timer.pause_in_hideout, Message::PauseHideout));
    let timer = super::group(theme, dict.t("settings.timer"), clock);

    let overlay = super::group(
        theme,
        dict.t("settings.hud"),
        vec![
            switch("settings.hudEnabled", Some("fs.hud.d"), hud.enabled, Message::Hud),
            switch("settings.hudOnlyGame", None, hud.only_with_game, Message::OnlyWithGame),
            switch("settings.hudCampaignOnly", Some("fs.hudCampaignOnly.d"), hud.hide_outside_campaign, Message::CampaignOnly),
            switch("settings.hudTimers", None, hud.show_timers, Message::ShowTimers),
            widgets::setting_row(
                theme,
                dict.t("settings.hudOpacity"),
                Some(dict.t("set.hudOpacity.d")),
                widgets::percent_stepper(
                    theme,
                    pace,
                    Hud::OPACITY,
                    0.05,
                    hud.shown_opacity(),
                    move |value| send(Message::Opacity(value)),
                    send(Message::Opacity(Hud::default().opacity)),
                ),
            ),
            widgets::setting_row(
                theme,
                dict.t("fs.hudPos"),
                Some(dict.t("fs.hudPos.d")),
                widgets::btn(theme, dict.t("fs.hudPos.btn"), send(Message::ResetHud), false),
            ),
        ],
    );

    let keys = super::keys_group(scene, KEYS.iter().map(|id| (*id, dict.t(super::hotkeys::label_key(id)), None)).collect());
    super::sheet(
        theme,
        vec![super::head(scene, Section::Campaign), guide.into(), timer.into(), overlay.into(), Column::new().push(keys).into()],
    )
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
        let chaves: [(Liga, Le); 12] = [
            (Message::LeagueStart, |c| c.guide.league_start),
            (Message::Optionals, |c| c.guide.show_optionals),
            (Message::AutoAdvance, |c| c.guide.auto_advance),
            (Message::Timer, |c| c.timer.enabled),
            (Message::AutoStart, |c| c.timer.auto_start),
            (Message::PauseFocus, |c| c.timer.pause_on_focus_loss),
            (Message::PauseAfk, |c| c.timer.pause_afk),
            (Message::PauseHideout, |c| c.timer.pause_in_hideout),
            (Message::Hud, |c| c.hud.enabled),
            (Message::OnlyWithGame, |c| c.hud.only_with_game),
            (Message::CampaignOnly, |c| c.hud.hide_outside_campaign),
            (Message::ShowTimers, |c| c.hud.show_timers),
        ];
        for (i, (message, _)) in chaves.iter().enumerate() {
            let mut cfg = config();
            let antes: Vec<bool> = chaves.iter().map(|(_, le)| le(&cfg)).collect();
            assert_eq!(update(message(!antes[i]), &mut cfg), Action::Save);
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
        assert_eq!(update(Message::ResetHud, &mut cfg), Action::ResetHud);
        assert_eq!(cfg, antes);
    }

    /// As teclas mostradas são atalhos de verdade, do grupo da Campanha.
    #[test]
    fn as_teclas_sao_as_do_grupo_da_campanha() {
        for id in KEYS {
            assert_eq!(gde_core::hotkeys::field(id).map(|f| f.group), Some(gde_core::hotkeys::Group::Campaign), "{id}");
        }
    }
}
