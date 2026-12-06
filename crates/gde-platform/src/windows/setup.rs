//! Como os atalhos chegam ao Guia no Windows, descrito para as telas ([`crate::hotkey_setup`]).
//!
//! Um caminho só, o da 0.6.0: o Guia registra cada combinação no Windows ([`HotkeyMode::Registered`]), só com o jogo em
//! foco, e o Windows avisa o aperto. Não há o que escolher, e o Guia não lê o teclado. O aviso de acesso é o de
//! administrador: com o jogo como administrador e o Guia não, os atalhos ainda chegam (o `RegisterHotKey` não esbarra
//! na diferença), mas o Windows recusa a tecla que o Guia manda ao jogo, e o ESC fica de fora do registro.

use gde_core::config::AppConfig;

use crate::access::{Access, Door};
use crate::hotkey_setup::{HotkeySetup, Notice, Route, Tone};
use crate::platform::HotkeyMode;

pub fn chosen_mode(_config: &AppConfig) -> Option<HotkeyMode> {
    Some(HotkeyMode::Registered)
}

/// Um modo só: não há o que gravar, e a config fica como está (a 0.6.0 também não guardava modo nenhum).
pub fn store_mode(_config: &mut AppConfig, _mode: HotkeyMode) {}

pub fn describe(config: &AppConfig) -> HotkeySetup {
    let registrado = Route {
        mode: HotkeyMode::Registered,
        label: "set.hk.mode.registered",
        about: "set.hk.mode.registered.d",
        keys_in_app: true,
        notice: Some(Notice { tone: Tone::Info, title: "set.hk.win", lines: vec!["set.hk.win.1", "set.hk.win.2"] }),
        help_note: None,
        extra: None,
    };
    HotkeySetup {
        routes: vec![registrado],
        chosen: chosen_mode(config),
        unavailable: None,
        nogame_hint: "set.hk.nogame.d",
        // A outra recusa do Windows (combinação de outro programa) tem o quadro dela, com o motivo de cada uma.
        conflict_hint: "set.hk.conflict.linux",
        access_alert: "alert.admin",
    }
}

pub fn access_warnings(_mode: Option<HotkeyMode>, access: &Access) -> Vec<Notice> {
    if access.uinput == Door::Denied {
        vec![Notice { tone: Tone::Problem, title: "set.hk.admin", lines: vec!["set.hk.admin.d"] }]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_windows_tem_um_modo_so_e_registra_as_teclas() {
        let mut config = AppConfig::default();
        let setup = describe(&config);
        assert!(!setup.can_choose());
        assert!(setup.keys_in_app(), "as teclas são escolhidas no Guia, e o ESC segurado existe");
        assert!(setup.registers_keys(HotkeyMode::Registered));
        assert_eq!(setup.notice().map(|quadro| quadro.title), Some("set.hk.win"));
        assert_eq!(setup.access_alert, "alert.admin", "o (!) fala do administrador, não do teclado");
        let antes = config.clone();
        store_mode(&mut config, HotkeyMode::Evdev);
        assert_eq!(config, antes, "nada a gravar");
    }

    #[test]
    fn o_aviso_de_administrador_so_com_a_porta_fechada() {
        assert!(access_warnings(Some(HotkeyMode::Registered), &Access::default()).is_empty());
        let fechado = Access { input: Door::Unknown, uinput: Door::Denied };
        let avisos = access_warnings(Some(HotkeyMode::Registered), &fechado);
        assert_eq!(avisos.iter().map(|aviso| aviso.title).collect::<Vec<_>>(), ["set.hk.admin"]);
    }
}
