//! Atalhos: o modo, cada atalho com a captura de tecla, os conflitos e os avisos de acesso.
//!
//! O que é de um sistema só (quais modos existem, o quadro de cada um, os avisos de acesso com a correção, as dicas como o
//! script do COSMIC) chega pronto do `gde-platform` ([`hotkey_setup::describe`]): esta tela desenha a descrição e não
//! sabe em qual sistema está. No Linux são dois modos — o atalho do sistema, de fábrica, e o que lê o teclado (evdev) —,
//! e a escolha **vale na próxima abertura**: a camada de sistema nasce com ela, junto do teclado virtual. As teclas, essas,
//! valem na hora.

use iced::widget::{column, container, row, Column};
use iced::{Alignment, Element, Length};

use gde_core::hotkeys::{self as keys, Group};
use gde_platform::hotkey_setup::{self, Extra, Notice, Tone};
use gde_platform::platform::RejectReason;

use super::{callout, Hint, Message, Scene, Section};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// O nome de um atalho na tela: o rótulo do campo, ou o do ESC que abre o Guia.
pub(super) fn label_key(id: &str) -> &'static str {
    match keys::field(id) {
        Some(field) => field.label_key,
        None => "set.esc",
    }
}

/// Um quadro da descrição do sistema, no ícone e na cor do tom dele.
fn notice<'a>(theme: Theme, dict: gde_core::Dictionary, quadro: &Notice) -> Element<'a, Message> {
    let (icon, color) = match quadro.tone {
        Tone::Info => (Icon::Info, tk::COPPER),
        Tone::Privacy => (Icon::Shield, tk::COPPER),
        Tone::Problem => (Icon::Danger, tk::WARN),
    };
    callout(theme, icon, dict.t(quadro.title), quadro.lines.iter().map(|line| dict.t(line)).collect(), color)
}

/// O campo de um atalho: a combinação (ou "nenhum"), que se clica para trocar, e os botões de limpar e de voltar ao
/// padrão. `clash` acende o campo quando ele se choca com outro.
pub(super) fn key_field<'a>(scene: Scene<'_>, id: &'static str) -> Element<'a, Message> {
    let Scene { theme, dict, config, state, .. } = scene;
    let armed = state.armed == Some(id);
    let current = keys::value(&config.hotkeys, id).unwrap_or_default();
    let shown = if armed {
        dict.t("set.hk.press")
    } else if current.trim().is_empty() {
        dict.t("settings.hk.none")
    } else {
        keys::pretty(current)
    };
    let clash = !keys::clashes_with(config, id).is_empty();
    let default = keys::default_value(id);
    row![
        widgets::pick(theme, shown, armed, clash, Message::Arm(id)),
        widgets::tool(
            theme,
            Icon::Trash,
            tk::TEXT_2,
            dict.t("set.hk.clear"),
            (!current.is_empty()).then_some(Message::ClearKey(id)),
        ),
        widgets::tool(
            theme,
            Icon::Reset,
            tk::TEXT_2,
            dict.t("set.reset"),
            (current != default).then_some(Message::DefaultKey(id)),
        ),
    ]
    .spacing(theme.px(4.0))
    .align_y(Alignment::Center)
    .into()
}

/// A linha de um atalho, com o que se precisa saber dele embaixo do nome: o comando do sistema (no modo em que as
/// teclas não são escolhidas no Guia), com quem ele se choca, ou o que a captura está dizendo.
pub(super) fn key_row<'a>(scene: Scene<'_>, id: &'static str, label: String) -> Element<'a, Message> {
    let Scene { theme, dict, config, state, .. } = scene;
    let clashes = keys::clashes_with(config, id);
    let about = if state.armed == Some(id) {
        Some(dict.t(match state.hint {
            Some(Hint::NeedsModifier) => "set.hk.needsMod",
            Some(Hint::Unsupported) => "set.hk.unsupported",
            None => "settings.hk.hint",
        }))
    } else if !clashes.is_empty() {
        let names: Vec<String> = clashes.iter().map(|other| dict.t(label_key(other))).collect();
        Some(dict.tp("set.hk.clash", &[("names", &names.join(", "))]))
    } else if !hotkey_setup::describe(config).keys_in_app() && crate::app::Outside::from_action(id).is_some() {
        // Só o que o app atende pelo `--acao`: mostrar o comando de uma ação que ainda não existe seria mentir.
        Some(hotkey_setup::action_command(id))
    } else {
        None
    };
    widgets::setting_row(theme, label, about, key_field(scene, id))
}

pub(super) fn view<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, config, facts, state, .. } = scene;
    let setup = hotkey_setup::describe(config);
    let mut parts: Vec<Element<'a, Message>> = vec![super::head(scene, Section::Hotkeys)];

    // ── o modo, quando o sistema oferece mais de um: um quadro por modo, com a explicação de cada um à vista, porque a
    // diferença entre eles (o Guia lê ou não lê o teclado) é o motivo da escolha ──
    if setup.can_choose() {
        let mut mode = Column::new().push(widgets::group_head(theme, &dict.t("set.hk.mode")));
        let chosen = setup.chosen.unwrap_or_default();
        let routes = setup
            .routes
            .iter()
            .map(|route| widgets::Radio::new(dict.t(route.label), Message::SetHotkeyMode(route.mode)).about(dict.t(route.about)))
            .collect();
        let selected = setup.routes.iter().position(|route| route.mode == chosen);
        mode = mode.push(
            container(widgets::radios(theme, routes, selected, true))
                .padding(iced::Padding { top: theme.px(14.0), bottom: theme.px(6.0), ..iced::Padding::ZERO }),
        );
        if super::running_mode(state).is_some_and(|running| Some(running) != setup.chosen) {
            mode = mode.push(super::note(theme, dict.t("set.hk.mode.restart"), tk::WARN));
        }
        parts.push(mode.into());
    }

    // ── avisos: o quadro do modo, acesso, jogo, conflito, recusa ──
    let mut warnings: Vec<Element<'a, Message>> = Vec::new();
    if let Some(quadro) = setup.notice() {
        warnings.push(notice(theme, dict, quadro));
    }
    if let Some(access) = &state.access {
        let avisos = hotkey_setup::access_warnings(setup.chosen, access);
        warnings.extend(avisos.iter().map(|aviso| notice(theme, dict, aviso)));
        if !avisos.is_empty() {
            warnings.push(
                row![
                    Column::new().width(Length::Fill),
                    widgets::btn(theme, dict.t("set.hk.recheck"), Message::CheckAccess, false),
                ]
                .into(),
            );
        }
    }
    if facts.game_open == Some(false) {
        warnings.push(callout(theme, Icon::Info, dict.t("set.hk.nogame"), vec![dict.t(setup.nogame_hint)], tk::COPPER));
    }
    let conflicts = keys::conflicts(config);
    if !conflicts.is_empty() {
        let lines = conflicts
            .iter()
            .map(|conflict| {
                let names: Vec<String> = conflict.ids.iter().map(|id| dict.t(label_key(id))).collect();
                format!("{} — {}", keys::pretty(&conflict.accel), names.join(", "))
            })
            .chain([dict.t(setup.conflict_hint)])
            .collect();
        warnings.push(callout(theme, Icon::Danger, dict.t("set.hk.conflict.title"), lines, tk::WARN));
    }
    if let Some(report) = state.report.as_ref().filter(|report| setup.registers_keys(report.mode)) {
        let lines: Vec<String> = report
            .rejected
            .iter()
            // Vazio não é erro, e a duplicata já está no aviso de conflito.
            .filter(|rejected| !matches!(rejected.reason, RejectReason::Empty | RejectReason::Duplicate))
            .map(|rejected| {
                format!(
                    "{} ({}) — {}",
                    dict.t(label_key(&rejected.id)),
                    keys::pretty(&rejected.accel),
                    dict.t(rejected.reason.i18n_key())
                )
            })
            .collect();
        if !lines.is_empty() {
            warnings.push(callout(theme, Icon::Danger, dict.t("set.hk.rejected"), lines, tk::WARN));
        }
    }
    if !warnings.is_empty() {
        parts.push(Column::with_children(warnings).spacing(theme.px(12.0)).into());
    }

    // ── os atalhos, por função, cada grupo com o caminho até a seção dela ──
    for group in Group::ALL {
        let rows = keys::fields_of(group).map(|field| key_row(scene, field.id, dict.t(field.label_key))).collect();
        let link = row![Column::new().width(Length::Fill), super::go_to(theme, dict, Section::of_keys(group))]
            .padding(iced::Padding { top: theme.px(8.0), ..iced::Padding::ZERO });
        parts.push(super::group(theme, dict.t(group.label_key()), rows).push(link).into());
    }

    // ── o que não é campo: as ações que só existem como atalho do sistema ──
    if let Some(extra) = setup.extra() {
        parts.push(more_actions(theme, dict, extra));
    }
    super::sheet(theme, parts)
}

/// As ações que não têm campo (no Linux, macro1 a macro9 e os botões do popup de item), com o comando que as cria.
fn more_actions<'a>(theme: Theme, dict: gde_core::Dictionary, extra: &Extra) -> Element<'a, Message> {
    column![
        widgets::group_head(theme, &dict.t(extra.title)),
        super::note(theme, dict.t(extra.before), tk::MUTED),
        super::say(theme, extra.command.to_owned(), Fs::Md, tk::COPPER_2),
        super::note(theme, dict.t(extra.after), tk::MUTED),
    ]
    .into()
}

#[cfg(test)]
mod testes {
    use super::super::testes::{config_de_teste, tecla};
    use super::super::{Facts, State};
    use super::*;
    use gde_core::{Dictionary, UiLang};
    use gde_platform::access::{Access, Door};
    use gde_platform::platform::Rejected;
    use gde_platform::{HotkeyMode, HotkeyReport};

    use crate::motion::Pace;

    /// Todo atalho da tela é uma ação que o app atende pelo `--acao` — desde a junção de 02/12/2026, os de preço
    /// também.
    #[test]
    fn todo_atalho_da_tela_e_uma_acao_do_app() {
        for field in keys::FIELDS {
            assert!(crate::app::Outside::from_action(field.id).is_some(), "{}", field.id);
        }
    }

    /// A lista que a camada de sistema registra e a regra de conflito do `gde-core` concordam sobre o que está no
    /// ar — senão a tela avisaria de um conflito que não existe, ou calaria um que existe.
    #[test]
    fn o_que_esta_no_ar_e_o_mesmo_para_a_tela_e_para_o_sistema() {
        let mut config = config_de_teste();
        config.hotkeys.next = "Ctrl+N".into();
        for (price, omnikey, esc) in [(true, true, true), (false, true, false), (true, false, true), (false, false, false)] {
            config.price.enabled = price;
            config.item_info.omnikey = omnikey;
            config.window.esc_menu = esc;
            let sistema: Vec<String> =
                gde_platform::platform::bindings_from_config(&config).into_iter().map(|b| b.id).collect();
            let mut tela: Vec<String> = keys::FIELDS
                .iter()
                .filter(|field| keys::active(&config, field.id))
                .map(|field| field.id.to_owned())
                .collect();
            if esc {
                tela.push(keys::ESC_MENU.to_owned());
            }
            let (mut a, mut b) = (sistema.clone(), tela.clone());
            a.sort();
            b.sort();
            assert_eq!(a, b, "preço {price}, omnikey {omnikey}, esc {esc}");
        }
    }

    /// A regra de comparação do `gde-core` e a leitura do `gde-platform` dizem o mesmo de cada texto: se uma acha
    /// iguais duas combinações, a outra também.
    #[test]
    fn as_duas_leituras_da_combinacao_concordam() {
        use gde_core::hotkeys::Combo;
        use gde_platform::keys::Chord;
        let textos = [
            "Ctrl+Alt+D", "alt+ctrl+d", "F6", "Capslock", "CmdOrCtrl+Esc", "Ctrl+Escape", "Ctrl+ArrowUp", "Ctrl+Up",
            "Alt+Space", "Ctrl+,", "Ctrl+-", "Shift+F12", "Super+A", "Ctrl+", "Ctrl++", "F99", "Ctrl+Mouse3", "",
            "PageUp", "Ctrl+=", "Ctrl+plus", "Alt+`", "Ctrl+\\",
        ];
        for a in textos {
            assert_eq!(Combo::parse(a).is_some(), Chord::parse(a).is_some(), "{a:?}");
            for b in textos {
                let core = Combo::parse(a).is_some() && Combo::parse(a) == Combo::parse(b);
                let platform = Chord::parse(a).is_some() && Chord::parse(a) == Chord::parse(b);
                assert_eq!(core, platform, "{a:?} × {b:?}");
            }
        }
    }

    /// O que a captura grava, a camada de sistema sabe vigiar.
    #[test]
    fn o_que_a_captura_grava_o_sistema_sabe_ler() {
        let mut tela = State::default();
        let mut config = config_de_teste();
        for (key, ctrl, alt, shift) in
            [("d", true, true, false), ("F6", false, false, false), ("CapsLock", false, false, false), (" ", false, true, false), ("ArrowLeft", true, false, false), (",", true, false, false)]
        {
            tela.update(Message::Arm("pause"), &mut config);
            tela.update(tecla(key, ctrl, alt, shift), &mut config);
            assert!(
                gde_platform::keys::Chord::parse(&config.hotkeys.pause).is_some(),
                "{key:?} virou {:?}",
                config.hotkeys.pause
            );
        }
    }

    /// Os avisos aparecem quando devem, nos dois idiomas, sem derrubar o desenho.
    #[test]
    fn a_secao_monta_com_todos_os_avisos() {
        let mut config = config_de_teste();
        // O modo que lê o teclado, onde o sistema o tem: é o que mostra mais avisos.
        hotkey_setup::store_mode(&mut config, HotkeyMode::Evdev);
        config.hotkeys.next = "Ctrl+D".into();
        let mut tela = State::default();
        tela.update(Message::SetSection(Section::Hotkeys), &mut config);
        tela.set_access(Access { input: Door::Denied, uinput: Door::Missing });
        tela.set_hotkey_report(HotkeyReport {
            mode: HotkeyMode::Compositor,
            accepted: vec![],
            rejected: vec![Rejected { id: "omnikey".into(), accel: "Capslock".into(), reason: RejectReason::NoAccess }],
        });
        tela.update(Message::Arm("prev"), &mut config);
        let facts = Facts { game_open: Some(false), ..Facts::default() };
        for lang in UiLang::ALL {
            let _ = tela.view(Theme::default(), Dictionary::new(lang), Pace::STILL, &config, facts);
        }
        config.hotkeys.linux_mode = None;
        config.hotkeys.next = String::new();
        let _ = tela.view(Theme::default(), Dictionary::new(UiLang::En), Pace::STILL, &config, facts);
    }

    #[test]
    fn os_textos_dos_atalhos_existem_nos_dois_idiomas() {
        // Os textos que vêm da descrição do sistema são cobrados no `gde-platform` (`hotkey_setup`); aqui, os da tela.
        let mut chaves = vec![
            "set.hk.mode", "set.hk.mode.pick", "set.hk.mode.restart", "set.hk.recheck", "set.hk.nogame",
            "set.hk.conflict.title", "set.hk.clash", "set.hk.rejected", "set.hk.press", "set.hk.clear", "set.hk.needsMod",
            "set.hk.unsupported", "settings.hk.hint", "settings.hk.none", "set.reset", "set.esc",
        ];
        chaves.extend(keys::FIELDS.iter().map(|field| field.label_key));
        chaves.extend(Group::ALL.iter().map(|group| group.label_key()));
        let motivos = [
            RejectReason::Empty,
            RejectReason::Unsupported,
            RejectReason::Duplicate,
            RejectReason::NoDevice,
            RejectReason::NoAccess,
            RejectReason::CompositorMode,
            RejectReason::Taken,
        ];
        chaves.extend(motivos.iter().map(|reason| reason.i18n_key()));
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in &chaves {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
            assert!(dict.tp("set.hk.clash", &[("names", "X")]).contains('X'));
        }
    }
}
