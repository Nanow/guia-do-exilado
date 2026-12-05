//! Overlays: o que aparece por cima do jogo, o tamanho de todos eles, a opacidade e o lugar do HUD.
//!
//! Os ajustes finos de cada função ficam na aba dela, como no app em Electron (o "Ajustes" ao lado de cada chave): o
//! guia, o cronômetro e o HUD na Campanha (a opacidade do HUD também está aqui, onde se procura); o popup do waystone e
//! o do item nos Mapas; o menu rápido na Regex. Daqui se chega a cada um com um clique.

use iced::widget::{column, container, text, Column};
use iced::{Element, Padding};

use gde_core::config::{AppConfig, Hud};

use super::{Action, Feature, Message, Scene, Section};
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

/// Os Ajustes de cada aba: o nome, a explicação e para onde o botão leva.
const FEATURES: [(&str, &str, Feature); 3] = [
    ("set.feat.campaign", "set.feat.campaign.d", Feature::Campaign),
    ("set.feat.maps", "set.feat.maps.d", Feature::Maps),
    ("set.feat.regex", "set.feat.regex.d", Feature::Regex),
];

pub(super) fn view<'a>(scene: super::Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, .. } = scene;
    let toggles = column![
        widgets::switch_row(
            theme,
            pace,
            dict.t("set.ov.hud"),
            Some(dict.t("set.ov.hud.d")),
            config.hud.enabled,
            Message::SetHud
        ),
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("set.ov.item"),
            Some(dict.t("set.ov.item.d")),
            config.item_info.enabled,
            Message::SetItemInfo,
        ),
        widgets::hairline(tk::LINE),
        widgets::switch_row(
            theme,
            pace,
            dict.t("set.ov.map"),
            Some(dict.t("set.ov.map.d")),
            config.map_info.enabled,
            Message::SetMapInfo,
        ),
    ];
    let place = column![
        widgets::group_head(theme, &dict.t("set.group.ovPlace")),
        widgets::setting_row(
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
        ),
        widgets::hairline(tk::LINE),
        widgets::setting_row(
            theme,
            dict.t("set.hudOpacity"),
            Some(dict.t("set.hudOpacity.d")),
            widgets::percent_stepper(
                theme,
                pace,
                Hud::OPACITY,
                0.05,
                config.hud.shown_opacity(),
                Message::SetHudOpacity,
                Message::SetHudOpacity(Hud::default().opacity),
            ),
        ),
        widgets::hairline(tk::LINE),
        widgets::setting_row(
            theme,
            dict.t("fs.hudPos"),
            Some(dict.t("fs.hudPos.d")),
            widgets::btn(theme, dict.t("fs.hudPos.btn"), Message::ResetHudPosition, false),
        ),
    ];
    let more = FEATURES.iter().fold(
        Column::new().push(widgets::group_head(theme, &dict.t("set.group.feat"))),
        |list, (label, about, feature)| {
            list.push(widgets::setting_row(
                theme,
                dict.t(label),
                Some(dict.t(about)),
                widgets::btn(theme, dict.t("set.more"), Message::Open(*feature), false),
            ))
        },
    );
    let menus = container(text(dict.t("set.overlays.keys")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED))
        .padding(Padding { top: theme.px(6.0), ..Padding::ZERO });
    super::sheet(
        theme,
        vec![super::head(scene, Section::Overlays), toggles.into(), place.into(), more.into(), menus.into()],
    )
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

    /// A opacidade daqui é a mesma da Campanha → Ajustes: a mesma chave e a mesma faixa.
    #[test]
    fn a_opacidade_do_hud_e_a_mesma_da_campanha() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let mut pela_campanha = config.clone();
        for pedido in [0.1, 0.5, 0.731, 0.94, 3.0] {
            assert_eq!(tela.update(Message::SetHudOpacity(pedido), &mut config), Action::Save);
            crate::screens::campaign::options::update(
                crate::screens::campaign::options::Message::Opacity(pedido),
                &mut pela_campanha,
            );
            assert_eq!(config, pela_campanha, "{pedido}");
        }
    }

    /// O "Ajustes" de cada linha é pedido para a raiz, que troca de aba.
    #[test]
    fn os_ajustes_de_cada_aba_sao_pedidos_para_a_raiz() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        for (_, _, feature) in FEATURES {
            assert_eq!(tela.update(Message::Open(feature), &mut config), Action::Open(feature));
        }
    }

    #[test]
    fn os_textos_dos_overlays_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let mut chaves = vec![
                "set.ov.hud", "set.ov.hud.d", "set.ov.item", "set.ov.item.d", "set.ov.map", "set.ov.map.d",
                "set.ovScale", "set.ovScale.d", "set.hudOpacity", "set.hudOpacity.d", "fs.hudPos", "fs.hudPos.d", "fs.hudPos.btn", "set.group.ovPlace",
                "set.group.feat", "set.more", "set.overlays.keys",
            ];
            for (label, about, _) in FEATURES {
                chaves.extend([label, about]);
            }
            for chave in chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
