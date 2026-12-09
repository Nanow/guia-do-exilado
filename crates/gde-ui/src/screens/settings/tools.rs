//! Ferramentas: o som dos alarmes e o alarme por cima do jogo, que até 09/12/2026 ficavam no rodapé da página
//! Alarmes, e as teclas do menu de macros e do hideout.
//!
//! Esses ajustes ficam no `ferramentas.json`, não na config: quem grava é a aba Ferramentas. A seção desenha o que ela
//! guarda (`Facts::tools`) e devolve os cliques como [`Message::Alarm`], que a raiz entrega à aba — o mesmo caminho do
//! rodapé de antes, então o "Testar" toca do mesmo jeito.

use iced::widget::Column;
use iced::Element;

use crate::screens::tools::alarms::Message as Alarm;
use crate::theme::{self as tk};
use crate::widgets;

use super::{Message, Scene, Section};

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, facts, .. } = scene;
    let mut parts = vec![super::head(scene, Section::Tools)];
    // Sem a aba (testes, exemplos), a seção mostra só as teclas.
    if let Some(tools) = facts.tools {
        let mut rows = vec![widgets::switch_row(
            theme,
            pace,
            dict.t("tools.sound"),
            Some(dict.t("set.tools.sound.d")),
            tools.sound,
            |on| Message::Alarm(Alarm::Sound(on)),
        )];
        if tools.sound {
            rows.push(widgets::setting_row(
                theme,
                dict.t("set.tools.volume"),
                None,
                widgets::percent_stepper(
                    theme,
                    pace,
                    0.1..=1.0,
                    0.05,
                    tools.volume,
                    |value| Message::Alarm(Alarm::Volume(value)),
                    Message::Alarm(Alarm::Volume(0.6)),
                ),
            ));
            rows.push(widgets::setting_row(
                theme,
                dict.t("set.tools.test"),
                None,
                widgets::btn(theme, dict.t("tools.test"), Message::Alarm(Alarm::Test), false),
            ));
        }
        // Fechado no X conta como desligado até o próximo alarme, como no rodapé de antes.
        let shown = tools.overlay && !tools.overlay_closed;
        rows.push(widgets::switch_row(
            theme,
            pace,
            dict.t("tools.overlay"),
            Some(dict.t("tools.overlayHint")),
            shown,
            |on| Message::Alarm(Alarm::Overlay(on)),
        ));
        parts.push(super::group(theme, dict.t("tools.tab.alarm"), rows).into());
    }
    parts.push(super::keys_group(
        scene,
        vec![
            ("macroMenu", dict.t("settings.hk.macroMenu"), None),
            ("hideout", dict.t("settings.hk.hideout"), None),
        ],
    ));
    parts.push(Column::new().push(super::note(theme, dict.t("set.tools.foot"), tk::MUTED)).into());
    super::sheet(theme, parts)
}

#[cfg(test)]
mod testes {
    use super::super::testes::config_de_teste;
    use super::super::{Action, Facts, State};
    use super::*;
    use crate::motion::Pace;
    use crate::theme::Theme;
    use gde_core::{Dictionary, UiLang};

    /// O que é da aba Ferramentas não mexe na config: a tela só devolve, e a raiz entrega à aba.
    #[test]
    fn os_cliques_dos_alarmes_vao_para_a_aba() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        let antes = config.clone();
        for clique in [Alarm::Sound(false), Alarm::Volume(0.3), Alarm::Test, Alarm::Overlay(false)] {
            assert_eq!(tela.update(Message::Alarm(clique), &mut config), Action::None);
        }
        assert_eq!(config, antes);
    }

    #[test]
    fn a_secao_monta_com_e_sem_os_alarmes() {
        let config = config_de_teste();
        let mut tela = State::default();
        tela.update(Message::SetSection(Section::Tools), &mut config.clone());
        let mut tools = gde_core::tools::Tools::default();
        for som in [true, false] {
            tools.sound = som;
            for lang in UiLang::ALL {
                let facts = Facts { tools: Some(&tools), ..Facts::default() };
                let _ = tela.view(Theme::default(), Dictionary::new(lang), Pace::STILL, &config, facts);
                let _ = tela.view(Theme::default(), Dictionary::new(lang), Pace::STILL, &config, Facts::default());
            }
        }
    }
}
