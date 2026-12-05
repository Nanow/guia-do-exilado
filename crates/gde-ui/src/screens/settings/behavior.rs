//! Comportamento: o ESC que abre o Guia por cima do jogo e o começo escondido na bandeja.
//!
//! O "Desenhar o app sem a placa de vídeo" do app em Electron não vem: o porte desenha sempre com a placa de vídeo
//! (decisão do autor, 01/12/2026), e a chave `window.disableGpu` continua no arquivo, intacta, para o app em Electron.

use iced::Element;

use super::{Message, Scene, Section};
use crate::widgets;

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, .. } = scene;
    let window = &config.window;
    let rows = vec![
        widgets::switch_row(theme, pace, dict.t("set.esc"), Some(dict.t("set.esc.linux")), window.esc_menu, Message::SetEscMenu),
        widgets::switch_row(
            theme,
            pace,
            dict.t("set.tray"),
            Some(dict.t("set.tray.d")),
            window.start_minimized,
            Message::SetStartMinimized,
        ),
    ];
    let group = super::group(theme, dict.t("set.group.window"), rows);
    super::sheet(theme, vec![super::head(scene, Section::Behavior), group.into()])
}

#[cfg(test)]
mod testes {
    use gde_core::{Dictionary, UiLang};

    #[test]
    fn os_textos_do_comportamento_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["set.esc", "set.esc.linux", "set.tray", "set.tray.d", "set.group.window"] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
