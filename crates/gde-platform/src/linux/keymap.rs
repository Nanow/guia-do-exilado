//! Nome de tecla do `config.json` → número de tecla do kernel.
//!
//! No Windows isto é o `vkOf()` do `win32.cjs` (código virtual do Win32). No Linux o número é o do
//! `linux/input-event-codes.h`, o mesmo que o evdev lê e que o uinput escreve — os dois lados usam
//! esta tabela, para o atalho vigiado e a tecla enviada nunca saírem de listas diferentes.
//!
//! A tabela é fixa de propósito: o app só vigia e só envia tecla que está aqui.

use evdev::KeyCode;

use crate::keys::Chord;

/// Modificadores, com as duas teclas físicas de cada um.
///
/// O jogador pode usar o Ctrl da esquerda ou o da direita; o app vigia os dois e **envia** sempre
/// o da esquerda, como o `keybd_event` do Windows faz.
pub const CTRL: (KeyCode, KeyCode) = (KeyCode::KEY_LEFTCTRL, KeyCode::KEY_RIGHTCTRL);
pub const ALT: (KeyCode, KeyCode) = (KeyCode::KEY_LEFTALT, KeyCode::KEY_RIGHTALT);
pub const SHIFT: (KeyCode, KeyCode) = (KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_RIGHTSHIFT);
pub const META: (KeyCode, KeyCode) = (KeyCode::KEY_LEFTMETA, KeyCode::KEY_RIGHTMETA);

/// Todas as teclas que o app sabe vigiar e enviar.
pub fn table() -> &'static [(&'static str, KeyCode)] {
    &[
        ("a", KeyCode::KEY_A),
        ("b", KeyCode::KEY_B),
        ("c", KeyCode::KEY_C),
        ("d", KeyCode::KEY_D),
        ("e", KeyCode::KEY_E),
        ("f", KeyCode::KEY_F),
        ("g", KeyCode::KEY_G),
        ("h", KeyCode::KEY_H),
        ("i", KeyCode::KEY_I),
        ("j", KeyCode::KEY_J),
        ("k", KeyCode::KEY_K),
        ("l", KeyCode::KEY_L),
        ("m", KeyCode::KEY_M),
        ("n", KeyCode::KEY_N),
        ("o", KeyCode::KEY_O),
        ("p", KeyCode::KEY_P),
        ("q", KeyCode::KEY_Q),
        ("r", KeyCode::KEY_R),
        ("s", KeyCode::KEY_S),
        ("t", KeyCode::KEY_T),
        ("u", KeyCode::KEY_U),
        ("v", KeyCode::KEY_V),
        ("w", KeyCode::KEY_W),
        ("x", KeyCode::KEY_X),
        ("y", KeyCode::KEY_Y),
        ("z", KeyCode::KEY_Z),
        ("0", KeyCode::KEY_0),
        ("1", KeyCode::KEY_1),
        ("2", KeyCode::KEY_2),
        ("3", KeyCode::KEY_3),
        ("4", KeyCode::KEY_4),
        ("5", KeyCode::KEY_5),
        ("6", KeyCode::KEY_6),
        ("7", KeyCode::KEY_7),
        ("8", KeyCode::KEY_8),
        ("9", KeyCode::KEY_9),
        ("f1", KeyCode::KEY_F1),
        ("f2", KeyCode::KEY_F2),
        ("f3", KeyCode::KEY_F3),
        ("f4", KeyCode::KEY_F4),
        ("f5", KeyCode::KEY_F5),
        ("f6", KeyCode::KEY_F6),
        ("f7", KeyCode::KEY_F7),
        ("f8", KeyCode::KEY_F8),
        ("f9", KeyCode::KEY_F9),
        ("f10", KeyCode::KEY_F10),
        ("f11", KeyCode::KEY_F11),
        ("f12", KeyCode::KEY_F12),
        ("f13", KeyCode::KEY_F13),
        ("f14", KeyCode::KEY_F14),
        ("f15", KeyCode::KEY_F15),
        ("f16", KeyCode::KEY_F16),
        ("f17", KeyCode::KEY_F17),
        ("f18", KeyCode::KEY_F18),
        ("f19", KeyCode::KEY_F19),
        ("f20", KeyCode::KEY_F20),
        ("f21", KeyCode::KEY_F21),
        ("f22", KeyCode::KEY_F22),
        ("f23", KeyCode::KEY_F23),
        ("f24", KeyCode::KEY_F24),
        ("space", KeyCode::KEY_SPACE),
        ("tab", KeyCode::KEY_TAB),
        ("enter", KeyCode::KEY_ENTER),
        ("escape", KeyCode::KEY_ESC),
        ("backspace", KeyCode::KEY_BACKSPACE),
        ("delete", KeyCode::KEY_DELETE),
        ("insert", KeyCode::KEY_INSERT),
        ("home", KeyCode::KEY_HOME),
        ("end", KeyCode::KEY_END),
        ("pageup", KeyCode::KEY_PAGEUP),
        ("pagedown", KeyCode::KEY_PAGEDOWN),
        ("up", KeyCode::KEY_UP),
        ("down", KeyCode::KEY_DOWN),
        ("left", KeyCode::KEY_LEFT),
        ("right", KeyCode::KEY_RIGHT),
        ("capslock", KeyCode::KEY_CAPSLOCK),
        ("minus", KeyCode::KEY_MINUS),
        ("equal", KeyCode::KEY_EQUAL),
        ("leftbracket", KeyCode::KEY_LEFTBRACE),
        ("rightbracket", KeyCode::KEY_RIGHTBRACE),
        ("semicolon", KeyCode::KEY_SEMICOLON),
        ("apostrophe", KeyCode::KEY_APOSTROPHE),
        ("grave", KeyCode::KEY_GRAVE),
        ("backslash", KeyCode::KEY_BACKSLASH),
        ("comma", KeyCode::KEY_COMMA),
        ("period", KeyCode::KEY_DOT),
        ("slash", KeyCode::KEY_SLASH),
    ]
}

/// Tecla do kernel para um nome canônico (o que o [`Chord`] guarda).
pub fn code_of(key: &str) -> Option<KeyCode> {
    table().iter().find(|(nome, _)| *nome == key).map(|(_, code)| *code)
}

/// Tecla do kernel de uma combinação.
pub fn code_of_chord(chord: &Chord) -> Option<KeyCode> {
    code_of(&chord.key)
}

/// É uma tecla modificadora? Devolve qual bit ela liga.
pub fn modifier_bit(code: KeyCode) -> Option<u8> {
    for (bit, (esquerda, direita)) in [CTRL, ALT, SHIFT, META].into_iter().enumerate() {
        if code == esquerda || code == direita {
            return Some(1 << bit);
        }
    }
    None
}

/// Bits dos modificadores de uma combinação, para comparar com o estado do teclado.
pub fn mod_bits(chord: &Chord) -> u8 {
    let mut bits = 0;
    if chord.ctrl {
        bits |= 1;
    }
    if chord.alt {
        bits |= 1 << 1;
    }
    if chord.shift {
        bits |= 1 << 2;
    }
    if chord.meta {
        bits |= 1 << 3;
    }
    bits
}

/// Todas as teclas que o teclado virtual precisa declarar ao nascer: o uinput só emite o que foi
/// anunciado na criação do dispositivo.
pub fn all_keys() -> Vec<KeyCode> {
    let mut teclas: Vec<KeyCode> = table().iter().map(|(_, code)| *code).collect();
    for (esquerda, direita) in [CTRL, ALT, SHIFT, META] {
        teclas.push(esquerda);
        teclas.push(direita);
    }
    teclas
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_tecla_que_o_chord_aceita_tem_numero_no_kernel() {
        // Se o campo de atalho grava, o app tem de saber vigiar e enviar.
        let aceitas = [
            "A", "Z", "0", "9", "F1", "F12", "F24", "Space", "Tab", "Enter", "Escape", "Backspace",
            "Delete", "Insert", "Home", "End", "PageUp", "PageDown", "Up", "Down", "Left", "Right",
            "Capslock", "-", "=", "[", "]", ";", "'", "`", "\\", ",", ".", "/",
        ];
        for texto in aceitas {
            let chord = Chord::parse(texto).unwrap_or_else(|| panic!("{texto} tinha de ser lido"));
            assert!(code_of_chord(&chord).is_some(), "{texto} sem número de tecla");
        }
    }

    #[test]
    fn a_tabela_nao_tem_nome_repetido_nem_numero_repetido() {
        let mut nomes: Vec<&str> = table().iter().map(|(n, _)| *n).collect();
        let total = nomes.len();
        nomes.sort_unstable();
        nomes.dedup();
        assert_eq!(nomes.len(), total, "nome repetido na tabela");

        let mut codigos: Vec<u16> = table().iter().map(|(_, c)| c.code()).collect();
        codigos.sort_unstable();
        codigos.dedup();
        assert_eq!(codigos.len(), total, "número de tecla repetido na tabela");
    }

    #[test]
    fn os_modificadores_valem_dos_dois_lados_do_teclado() {
        assert_eq!(modifier_bit(KeyCode::KEY_LEFTCTRL), Some(1));
        assert_eq!(modifier_bit(KeyCode::KEY_RIGHTCTRL), Some(1));
        assert_eq!(modifier_bit(KeyCode::KEY_LEFTALT), Some(2));
        assert_eq!(modifier_bit(KeyCode::KEY_RIGHTSHIFT), Some(4));
        assert_eq!(modifier_bit(KeyCode::KEY_LEFTMETA), Some(8));
        assert_eq!(modifier_bit(KeyCode::KEY_D), None);
    }

    #[test]
    fn os_bits_da_combinacao_batem_com_os_do_teclado() {
        let chord = Chord::parse("Ctrl+Alt+D").unwrap();
        assert_eq!(mod_bits(&chord), 1 | 2);
        let estado = modifier_bit(KeyCode::KEY_LEFTCTRL).unwrap() | modifier_bit(KeyCode::KEY_RIGHTALT).unwrap();
        assert_eq!(estado, mod_bits(&chord), "Ctrl da esquerda + Alt da direita é a mesma combinação");
        assert_eq!(mod_bits(&Chord::parse("F6").unwrap()), 0);
    }

    #[test]
    fn o_teclado_virtual_declara_as_teclas_da_tabela_e_os_modificadores() {
        let teclas = all_keys();
        assert!(teclas.contains(&KeyCode::KEY_C), "o Ctrl+Alt+C da omnikey");
        assert!(teclas.contains(&KeyCode::KEY_V), "o Ctrl+V das macros de chat");
        assert!(teclas.contains(&KeyCode::KEY_ENTER), "o Enter que abre o chat");
        assert!(teclas.contains(&KeyCode::KEY_LEFTCTRL) && teclas.contains(&KeyCode::KEY_LEFTALT));
        assert_eq!(teclas.len(), table().len() + 8);
    }
}
