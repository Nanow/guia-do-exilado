//! Versão: a busca automática de atualização e o painel do atualizador.
//!
//! O atualizador mora em `crate::updates`, com uma `view` própria: esta seção desenha o cartão dele em
//! [`update_slot`], e o clique volta como `Message::Updates`, que a raiz atende (é o mesmo atualizador da barra de
//! estado e do relógio de 6 h).

use iced::widget::{column, Space};
use iced::Element;

use super::{Message, Scene, Section};
use crate::theme::{self as tk, Fs};
use crate::widgets;

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, facts, .. } = scene;
    let auto = widgets::switch_row(
        theme,
        pace,
        dict.t("set.upd.auto"),
        Some(dict.t("set.upd.auto.d")),
        config.updates.auto_check,
        Message::SetAutoCheck,
    );
    let current = widgets::setting_row(
        theme,
        dict.tp("set.upd.version", &[("v", facts.version)]),
        None,
        super::say(theme, dict.t("set.upd.port"), Fs::Sm, tk::MUTED),
    );
    let group = super::group(theme, dict.t("set.updates"), vec![auto, current]);
    super::sheet(theme, vec![super::head(scene, Section::Version), group.into(), update_slot(scene)])
}

/// O cartão do atualizador (estado da busca, "Verificar agora", "Atualizar agora", progresso do download). Sem
/// atualizador (testes, exemplos), fica vazio. Nada aqui abre endereço nenhum: o repositório só existe dentro do
/// atualizador (docs/MIGRACAO_RUST.md, "Fora do escopo").
fn update_slot<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    match scene.facts.updates {
        Some(updates) => updates.view(scene.theme, scene.dict).map(Message::Updates),
        None => column![Space::new().height(0)].into(),
    }
}

#[cfg(test)]
mod testes {
    use gde_core::{Dictionary, UiLang};

    #[test]
    fn os_textos_da_versao_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["set.upd.auto", "set.upd.auto.d", "set.upd.version", "set.upd.port", "set.updates"] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
            assert!(dict.tp("set.upd.version", &[("v", "0.6.0")]).contains("0.6.0"));
        }
    }
}
