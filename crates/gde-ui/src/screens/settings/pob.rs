//! PoB2: onde está o Path of Building 2 que o Guia usa (na Minha build e no card por cima do jogo). Até 09/12/2026 a
//! pasta se escolhia na própria aba ("Usar outra pasta…"); agora mora aqui, e o link da aba traz para cá.
//!
//! Quem sabe do PoB2 achado é a aba PoB2 (`screens::pob::compare`): a seção desenha o que ela conta
//! ([`crate::screens::pob::compare::FolderView`], em `Facts::pob`) e devolve os cliques como [`Folder`], que a raiz
//! entrega à aba.

use std::path::Path;

use iced::widget::{column, row, Column};
use iced::{Alignment, Element, Length};

use crate::screens::pob::compare::{self, FolderView};
use crate::theme::{self as tk, Fs};
use crate::widgets::{self, DotState, Icon};

use super::{Message, Scene, Section};

/// Um clique na pasta do PoB2. A raiz troca pelo `compare::Message` da aba PoB2 ([`Folder::message`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Folder {
    /// O texto do campo.
    Draft(String),
    /// Enter ou "Salvar": grava a pasta, se ela tiver o PoB2 (vazia: volta a procurar sozinho).
    Save,
    /// "Procurar sozinho": esquece a pasta escolhida.
    Auto,
    /// Procura o PoB2 de novo.
    Rescan,
}

impl Folder {
    /// A mensagem da aba PoB2 que faz o mesmo.
    pub fn message(self) -> compare::Message {
        match self {
            Self::Draft(text) => compare::Message::Folder(text),
            Self::Save => compare::Message::SaveFolder,
            Self::Auto => compare::Message::ClearFolder,
            Self::Rescan => compare::Message::Rescan,
        }
    }
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, facts, .. } = scene;
    let mut rows: Vec<Element<'a, Message>> = Vec::new();

    // Sem a aba (testes, exemplos), a seção mostra só as teclas.
    if let Some(found) = facts.pob.map(|pob| pob.folder_view()) {
        rows.push(status(scene, &found));
        rows.push(folder(scene, &found));
    }
    let program = super::group(theme, dict.t("set.pob.group"), rows);
    let follow = super::group(
        theme,
        dict.t("set.follow.group"),
        vec![
            widgets::switch_row(
                theme,
                scene.pace,
                dict.t("set.follow.on"),
                Some(dict.t("set.follow.on.d")),
                scene.config.follow.enabled,
                Message::SetFollow,
            ),
            widgets::switch_row(
                theme,
                scene.pace,
                dict.t("set.follow.notify"),
                Some(dict.t("set.follow.notify.d")),
                scene.config.follow.notify,
                Message::SetFollowNotify,
            ),
        ],
    );
    let keys = super::keys_group(
        scene,
        vec![
            ("pobCompare", dict.t("settings.hk.pobCompare"), None),
            ("followBuild", dict.t("settings.hk.followBuild"), Some(dict.t("set.follow.key.d"))),
        ],
    );
    let foot = super::note(theme, dict.t("set.pob.foot"), tk::MUTED);
    super::sheet(theme, vec![super::head(scene, Section::Pob), program.into(), follow.into(), keys, column![foot].into()])
}

/// O PoB2 em uso: a versão, onde ele está e o tipo (achado sozinho, escolhido), com o "Procurar de novo".
fn status<'a>(scene: Scene<'a>, found: &FolderView<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, pace, .. } = scene;
    let (label, about, dot, state) = match found.install {
        Some(install) => (
            format!("PoB2 · {}", compare::version_text(dict, install)),
            format!("{} · {}", compare::home_short(&install.program), dict.t(compare::kind_key(install.kind))),
            DotState::On,
            "set.pob.found",
        ),
        None => (dict.t("set.pob.group"), dict.t("set.pob.none"), DotState::Bad, "set.pob.missing"),
    };
    let dot = if found.scanned { dot } else { DotState::Idle };
    widgets::setting_row(
        theme,
        label,
        Some(about),
        row![
            widgets::status_dot(theme, pace, dot),
            super::say(theme, dict.t(state), Fs::Sm, tk::TEXT_2),
            widgets::tool(theme, Icon::Reset, tk::TEXT_2, dict.t("pob.install.rescan"), Some(Message::Pob(Folder::Rescan))),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center),
    )
}

/// A pasta escolhida à mão: o campo, o Salvar, o "Procurar sozinho" e o porquê de não ter gravado.
fn folder<'a>(scene: Scene<'a>, found: &FolderView<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, .. } = scene;
    let value = found.draft.unwrap_or(found.saved).to_owned();
    let changed = found.draft.is_some_and(|draft| draft.trim() != found.saved);
    let mut line = row![
        widgets::field(theme, &dict.t("pob.folder.ph"), &value, |text| Message::Pob(Folder::Draft(text)))
            .on_submit(Message::Pob(Folder::Save))
            .width(Length::Fill),
        widgets::small_btn_maybe(theme, dict.t("tools.save"), changed.then_some(Message::Pob(Folder::Save)), true),
    ]
    .spacing(theme.px(8.0))
    .align_y(Alignment::Center);
    if !found.saved.is_empty() {
        line = line.push(widgets::small_btn(theme, dict.t("pob.folder.auto"), Message::Pob(Folder::Auto), false));
    }
    let (about, color) = match (found.error, found.broken) {
        (Some(err), _) => (dict.t(compare::pick_key(err)), tk::DANGER),
        (None, true) => (dict.tp("pob.folder.broken", &[("path", &compare::home_short(Path::new(found.saved)))]), tk::WARN),
        (None, false) => (dict.t("pob.folder.hint"), tk::MUTED),
    };
    Column::new()
        .spacing(theme.px(6.0))
        .padding(iced::Padding::from([theme.px(14.0), 0.0]))
        .push(super::say(theme, dict.t("pob.folder.title"), Fs::Md, tk::TEXT))
        .push(line)
        .push(super::say(theme, about, Fs::Sm, color).line_height(1.45))
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;
    use gde_core::{Dictionary, UiLang};

    /// Cada clique da seção vira a mensagem da aba que faz o mesmo.
    #[test]
    fn cada_clique_vira_a_mensagem_da_aba() {
        assert!(matches!(Folder::Draft("x".into()).message(), compare::Message::Folder(text) if text == "x"));
        assert!(matches!(Folder::Save.message(), compare::Message::SaveFolder));
        assert!(matches!(Folder::Auto.message(), compare::Message::ClearFolder));
        assert!(matches!(Folder::Rescan.message(), compare::Message::Rescan));
    }

    #[test]
    fn os_textos_da_secao_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in [
                "set.pob.group", "set.pob.found", "set.pob.missing", "set.pob.none", "set.pob.foot", "pob.folder.title",
                "pob.folder.ph", "pob.folder.auto", "pob.folder.hint", "pob.folder.broken", "pob.install.rescan",
            ] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
