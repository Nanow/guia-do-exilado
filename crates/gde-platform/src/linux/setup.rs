//! Como os atalhos chegam ao Guia no Linux, descrito para as telas ([`crate::hotkey_setup`]).
//!
//! No Wayland um app comum não pode registrar atalho global, então há dois caminhos:
//!
//! - **atalho do sistema** (padrão): o jogador cria no COSMIC um atalho que chama `guia-do-exilado --acao <id>` — o
//!   script `scripts/atalhos-cosmic.py` faz isso. O Guia não lê o teclado, e o sistema consome a tecla;
//! - **ler o teclado** (evdev): o Guia lê `/dev/input`, com o filtro de privacidade. Vem com o quadro que explica isso.
//!
//! O equivalente do "aviso de administrador" do app em Electron é o acesso aos dispositivos: `/dev/input` legível (para ler os
//! atalhos) e `/dev/uinput` gravável (para mandar a tecla ao jogo).

use gde_core::config::{AppConfig, LinuxHotkeys};

use crate::access::Access;
use crate::hotkey_setup::{Extra, HotkeySetup, Notice, Route, Tone};
use crate::platform::HotkeyMode;

pub fn chosen_mode(config: &AppConfig) -> Option<HotkeyMode> {
    Some(match config.hotkeys.linux_mode.unwrap_or_default() {
        LinuxHotkeys::Compositor => HotkeyMode::Compositor,
        LinuxHotkeys::Evdev => HotkeyMode::Evdev,
    })
}

pub fn store_mode(config: &mut AppConfig, mode: HotkeyMode) {
    config.hotkeys.linux_mode = Some(match mode {
        HotkeyMode::Compositor => LinuxHotkeys::Compositor,
        HotkeyMode::Evdev => LinuxHotkeys::Evdev,
        // O modo do Windows não é oferecido aqui ([`describe`]): não há o que gravar.
        HotkeyMode::Registered => return,
    });
}

pub fn describe(config: &AppConfig) -> HotkeySetup {
    let compositor = Route {
        mode: HotkeyMode::Compositor,
        label: "set.hk.mode.compositor",
        about: "set.hk.mode.compositor.d",
        keys_in_app: false,
        notice: Some(Notice { tone: Tone::Info, title: "set.hk.system", lines: vec!["set.hk.system.1", "set.hk.system.2"] }),
        help_note: Some("help.compositor"),
        extra: Some(Extra {
            title: "set.hk.more",
            before: "set.ovKeys.more",
            command: "python3 -I scripts/atalhos-cosmic.py",
            after: "set.hk.script.d",
        }),
    };
    let evdev = Route {
        mode: HotkeyMode::Evdev,
        label: "set.hk.mode.evdev",
        about: "set.hk.mode.evdev.d",
        keys_in_app: true,
        notice: Some(Notice {
            tone: Tone::Privacy,
            title: "set.hk.privacy",
            lines: vec!["set.hk.privacy.1", "set.hk.privacy.2", "set.hk.privacy.3"],
        }),
        help_note: None,
        extra: None,
    };
    HotkeySetup {
        routes: vec![compositor, evdev],
        chosen: chosen_mode(config),
        unavailable: None,
        nogame_hint: "set.hk.nogame.linux",
        conflict_hint: "set.hk.conflict.linux",
        access_alert: "alert.access",
    }
}

/// Sem ler o teclado, o `/dev/input` fechado não atrapalha nada; o `/dev/uinput` fechado sempre atrapalha (é por ele
/// que a omnikey, as macros e o colar na busca chegam ao jogo).
pub fn access_warnings(mode: Option<HotkeyMode>, access: &Access) -> Vec<Notice> {
    let mut avisos = Vec::new();
    if mode == Some(HotkeyMode::Evdev) && access.input.blocked() {
        avisos.push(Notice {
            tone: Tone::Problem,
            title: "set.hk.noInput",
            lines: vec!["set.hk.noInput.d", "set.hk.fix.input"],
        });
    }
    if access.uinput.blocked() {
        avisos.push(Notice {
            tone: Tone::Problem,
            title: "set.hk.noUinput",
            lines: vec!["set.hk.noUinput.d", "set.hk.fix.uinput"],
        });
    }
    avisos
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::Door;

    #[test]
    fn o_modo_padrao_nao_le_o_teclado() {
        let mut config = AppConfig::default();
        assert_eq!(chosen_mode(&config), Some(HotkeyMode::Compositor));
        store_mode(&mut config, HotkeyMode::Evdev);
        assert_eq!(config.hotkeys.linux_mode, Some(LinuxHotkeys::Evdev));
        assert_eq!(chosen_mode(&config), Some(HotkeyMode::Evdev));
    }

    /// Os dois modos, com escolha; só o que lê o teclado registra as teclas e mostra o ESC segurado.
    #[test]
    fn o_linux_oferece_os_dois_modos() {
        let mut config = AppConfig::default();
        let setup = describe(&config);
        assert!(setup.can_choose());
        assert!(!setup.keys_in_app(), "de fábrica, o atalho é do sistema");
        assert_eq!(setup.help_note(), Some("help.compositor"));
        assert!(setup.extra().is_some_and(|extra| extra.command.contains("atalhos-cosmic.py")));
        assert_eq!(setup.notice().map(|quadro| quadro.title), Some("set.hk.system"));
        assert!(setup.registers_keys(HotkeyMode::Evdev) && !setup.registers_keys(HotkeyMode::Compositor));

        store_mode(&mut config, HotkeyMode::Evdev);
        let setup = describe(&config);
        assert!(setup.keys_in_app());
        assert_eq!(setup.notice().map(|quadro| quadro.tone), Some(Tone::Privacy));
        assert!(setup.help_note().is_none() && setup.extra().is_none());
    }

    #[test]
    fn os_avisos_de_acesso_dependem_do_modo() {
        let input_fechado = Access { input: Door::Denied, uinput: Door::Open };
        assert!(access_warnings(Some(HotkeyMode::Compositor), &input_fechado).is_empty());
        assert!(access_warnings(None, &input_fechado).is_empty());
        let avisos = access_warnings(Some(HotkeyMode::Evdev), &input_fechado);
        assert_eq!(avisos.iter().map(|aviso| aviso.title).collect::<Vec<_>>(), ["set.hk.noInput"]);

        let uinput_fechado = Access { input: Door::Open, uinput: Door::Missing };
        for modo in [None, Some(HotkeyMode::Compositor), Some(HotkeyMode::Evdev)] {
            let avisos = access_warnings(modo, &uinput_fechado);
            assert_eq!(avisos.iter().map(|aviso| aviso.title).collect::<Vec<_>>(), ["set.hk.noUinput"], "{modo:?}");
        }
        assert!(access_warnings(Some(HotkeyMode::Evdev), &Access::default()).is_empty(), "sem resposta, sem aviso");
    }
}
