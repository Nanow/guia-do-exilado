//! Por cima do jogo: o tamanho de todos os overlays e a lista do que aparece por cima do jogo, cada um com o estado
//! (ligado, desligado, a tecla que o abre) e o caminho até a seção da função, onde ele se ajusta.
//!
//! Até 09/12/2026 esta seção era "Overlays" e repetia as chaves do HUD, do popup do item e do waystone, a opacidade e
//! o lugar do HUD, que também estavam na Campanha e nos Mapas. Agora cada ajuste mora na seção da função; aqui fica só o
//! que vale para todos (o tamanho) e o mapa.

use iced::widget::{row, Column};
use iced::{Alignment, Element};

use gde_core::config::AppConfig;
use gde_core::hotkeys as keys;
use gde_platform::hotkey_setup;

use super::{Action, Message, Scene, Section};
use crate::theme::{self as tk, Fs};
use crate::widgets;

/// A faixa do ajuste de tamanho, a mesma do app em Electron.
pub(super) const OVERLAY_SCALE: std::ops::RangeInclusive<f64> = 0.6..=1.6;

/// Grava o tamanho dos overlays, de cinco em cinco e dentro da faixa.
pub(super) fn set_scale(config: &mut AppConfig, scale: f64) -> Action {
    let rounded = (scale * 20.0).round() / 20.0;
    config.hud.scale = rounded.clamp(*OVERLAY_SCALE.start(), *OVERLAY_SCALE.end());
    Action::Save
}

/// Como um overlay aparece agora.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Shown {
    On,
    Off,
    /// Abre por estas teclas.
    Keys(Vec<String>),
    /// Abre pelo atalho do sistema (as teclas não são escolhidas no Guia).
    System,
    /// Abriria por tecla, mas nenhuma foi escolhida.
    NoKey,
}

/// Como abre um overlay que só aparece pela tecla: as teclas escolhidas, o atalho do sistema ou "sem tecla".
fn by_keys(config: &AppConfig, ids: &[&str]) -> Shown {
    if !hotkey_setup::describe(config).keys_in_app() {
        return Shown::System;
    }
    let set: Vec<String> = ids
        .iter()
        .filter_map(|id| keys::value(&config.hotkeys, id).map(str::trim).filter(|accel| !accel.is_empty()))
        .map(keys::pretty)
        .collect();
    if set.is_empty() {
        Shown::NoKey
    } else {
        Shown::Keys(set)
    }
}

const fn switch(on: bool) -> Shown {
    if on {
        Shown::On
    } else {
        Shown::Off
    }
}

/// Os overlays, na ordem das seções: o nome, a explicação, a seção e como aparece agora. `alarm` é o widget dos alarmes
/// (do `ferramentas.json`), que só a raiz conhece; sem ele, a linha não aparece.
fn list(config: &AppConfig, alarm: Option<bool>) -> Vec<(&'static str, &'static str, Section, Shown)> {
    let mut rows = vec![
        ("set.ov.hud", "set.ov.hud.d", Section::Campaign, switch(config.hud.enabled)),
        ("set.ov.itemPopup", "set.ov.item.d", Section::Items, switch(config.item_info.enabled)),
        ("set.ov.wayPopup", "set.ov.map.d", Section::Items, switch(config.map_info.enabled)),
        ("settings.hk.regexMenu", "set.ov.regex.d", Section::Regex, by_keys(config, &["regexMenu"])),
        ("set.ov.pob", "set.ov.pob.d", Section::Pob, by_keys(config, &["pobCompare"])),
        (
            "set.follow.on",
            "set.ov.build.d",
            Section::Pob,
            if config.follow.enabled { by_keys(config, &["followBuild"]) } else { Shown::Off },
        ),
        (
            "set.ov.price",
            "set.ov.price.d",
            Section::Price,
            if config.price.enabled { by_keys(config, &["priceCheck", "priceLocked"]) } else { Shown::Off },
        ),
        ("set.ov.macros", "set.ov.macros.d", Section::Tools, by_keys(config, &["macroMenu"])),
    ];
    if let Some(on) = alarm {
        rows.push(("set.ov.alarm", "set.ov.alarm.d", Section::Tools, switch(on)));
    }
    rows
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, facts, .. } = scene;
    let all = super::group(
        theme,
        dict.t("set.group.ovAll"),
        vec![widgets::setting_row(
            theme,
            dict.t("set.ovScale"),
            Some(dict.t("set.ovScale.d")),
            widgets::percent_stepper(
                theme,
                pace,
                OVERLAY_SCALE,
                0.05,
                // Config estranha vale 100%, como em todo overlay.
                if config.hud.scale.is_finite() && config.hud.scale > 0.0 { config.hud.scale } else { 1.0 },
                Message::SetOverlayScale,
                Message::SetOverlayScale(1.0),
            ),
        )],
    );

    let alarm = facts.tools.map(|tools| tools.overlay && !tools.overlay_closed);
    let mut rows: Vec<Element<'a, Message>> = list(config, alarm)
        .into_iter()
        .map(|(label, about, section, shown)| {
            let (word, color) = match shown {
                Shown::On => (dict.t("set.st.on"), tk::OK),
                Shown::Off => (dict.t("set.st.off"), tk::MUTED),
                Shown::Keys(keys) => (keys.join(" · "), tk::COPPER_2),
                Shown::System => (dict.t("set.st.system"), tk::COPPER_2),
                Shown::NoKey => (dict.t("set.st.noKey"), tk::MUTED),
            };
            widgets::setting_row(
                theme,
                dict.t(label),
                Some(dict.t(about)),
                row![widgets::state_pill(theme, word, Fs::Xs, color), super::go_to(theme, dict, section)]
                    .spacing(theme.px(14.0))
                    .align_y(Alignment::Center),
            )
        })
        .collect();
    rows.push(super::note(theme, dict.t("set.ov.notes"), tk::MUTED));
    let shown = super::group(theme, dict.t("set.group.ovList"), rows);
    super::sheet(theme, vec![super::head(scene, Section::Overlays), all.into(), Column::new().push(shown).into()])
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::State;
    use super::*;
    use gde_core::{Dictionary, UiLang};

    /// A faixa é a do app em Electron: fora dela, ele abriria o arquivo com um valor que não sabe mostrar.
    #[test]
    fn o_tamanho_dos_overlays_fica_na_faixa() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        for (pedido, fica) in [(1.0749, 1.05), (9.0, 1.6), (0.1, 0.6), (1.0, 1.0)] {
            assert_eq!(tela.update(Message::SetOverlayScale(pedido), &mut config), Action::Save);
            assert!((config.hud.scale - fica).abs() < 1e-9, "{pedido} virou {}", config.hud.scale);
        }
    }

    /// A lista segue a config: desligar o HUD, o popup ou a checagem de preço aparece aqui.
    #[test]
    fn a_lista_mostra_o_estado_de_cada_um() {
        let mut config = config_de_teste();
        let estado = |config: &AppConfig, chave: &str| {
            list(config, Some(true)).into_iter().find(|(label, ..)| *label == chave).map(|(.., shown)| shown).unwrap()
        };
        assert_eq!(estado(&config, "set.ov.hud"), Shown::On);
        config.hud.enabled = false;
        config.map_info.enabled = false;
        assert_eq!(estado(&config, "set.ov.hud"), Shown::Off);
        assert_eq!(estado(&config, "set.ov.wayPopup"), Shown::Off);
        config.price.enabled = false;
        assert_eq!(estado(&config, "set.ov.price"), Shown::Off, "checagem desligada");
        assert!(list(&config, None).iter().all(|(label, ..)| *label != "set.ov.alarm"), "sem a aba, sem o alarme");
        // Toda linha leva a uma seção de função.
        for (_, _, section, _) in list(&config, Some(false)) {
            assert!(Section::FEATURES.contains(&section), "{section:?}");
        }
    }

    /// No modo em que o Guia escolhe as teclas, o menu mostra a tecla; sem tecla, diz que não tem.
    #[test]
    fn os_menus_mostram_a_tecla() {
        let mut config = config_de_teste();
        if !hotkey_setup::describe(&config).keys_in_app() {
            assert_eq!(by_keys(&config, &["regexMenu"]), Shown::System);
            return;
        }
        config.hotkeys.regex_menu = "F6".into();
        assert_eq!(by_keys(&config, &["regexMenu"]), Shown::Keys(vec!["F6".into()]));
        config.hotkeys.regex_menu = String::new();
        assert_eq!(by_keys(&config, &["regexMenu"]), Shown::NoKey);
    }

    #[test]
    fn os_textos_da_lista_existem_nos_dois_idiomas() {
        let config = config_de_teste();
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let mut chaves = vec![
                "set.ovScale", "set.ovScale.d", "set.group.ovAll", "set.group.ovList", "set.ov.notes", "set.st.on",
                "set.st.off", "set.st.system", "set.st.noKey", "set.go",
            ];
            for (label, about, ..) in list(&config, Some(true)) {
                chaves.extend([label, about]);
            }
            for chave in chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
