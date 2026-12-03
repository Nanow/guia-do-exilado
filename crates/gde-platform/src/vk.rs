//! Nome de tecla do `config.json` → código virtual do Windows (o `VK_*` do Win32).
//!
//! Porte do `vkOf()` do `electron/win32.cjs` (a 0.6.0), em tabela fixa como a do Linux (`linux::keymap`): o app só vigia
//! e só envia tecla que está aqui, e as duas tabelas têm as mesmas teclas (um teste cobra). Fica fora de um módulo do
//! Windows para ser conferida no Linux; quem a usa é a camada do Windows, quando ela entrar, nos atalhos e no envio de tecla.
//!
//! O **scancode** não está aqui, de propósito: a 0.6.0 o pede ao Windows na hora de enviar
//! (`MapVirtualKeyW(vk, MAPVK_VK_TO_VSC)`), porque ele depende do layout do teclado do jogador.
//!
//! A pontuação (`minus`, `comma`…) não existia no `vkOf()`, que devolvia 0 para ela. Entra porque o campo de atalho
//! grava essas teclas; os códigos são os `VK_OEM_*` da posição no teclado americano, a mesma posição que a tabela do
//! Linux usa.

use crate::keys::Chord;

/// `VK_CONTROL`, `VK_MENU` (Alt), `VK_SHIFT` e `VK_LWIN` (a tecla do Windows): os modificadores que o app envia. Os
/// mesmos números do `MOD_VK` da 0.6.0; o `VK_LWIN` é novo (a 0.6.0 não enviava a tecla do Windows).
pub const CTRL: u16 = 0x11;
pub const ALT: u16 = 0x12;
pub const SHIFT: u16 = 0x10;
pub const META: u16 = 0x5B;

/// Todas as teclas que o app sabe vigiar e enviar no Windows.
pub fn table() -> &'static [(&'static str, u16)] {
    &[
        ("a", 0x41),
        ("b", 0x42),
        ("c", 0x43),
        ("d", 0x44),
        ("e", 0x45),
        ("f", 0x46),
        ("g", 0x47),
        ("h", 0x48),
        ("i", 0x49),
        ("j", 0x4A),
        ("k", 0x4B),
        ("l", 0x4C),
        ("m", 0x4D),
        ("n", 0x4E),
        ("o", 0x4F),
        ("p", 0x50),
        ("q", 0x51),
        ("r", 0x52),
        ("s", 0x53),
        ("t", 0x54),
        ("u", 0x55),
        ("v", 0x56),
        ("w", 0x57),
        ("x", 0x58),
        ("y", 0x59),
        ("z", 0x5A),
        ("0", 0x30),
        ("1", 0x31),
        ("2", 0x32),
        ("3", 0x33),
        ("4", 0x34),
        ("5", 0x35),
        ("6", 0x36),
        ("7", 0x37),
        ("8", 0x38),
        ("9", 0x39),
        ("f1", 0x70),
        ("f2", 0x71),
        ("f3", 0x72),
        ("f4", 0x73),
        ("f5", 0x74),
        ("f6", 0x75),
        ("f7", 0x76),
        ("f8", 0x77),
        ("f9", 0x78),
        ("f10", 0x79),
        ("f11", 0x7A),
        ("f12", 0x7B),
        ("f13", 0x7C),
        ("f14", 0x7D),
        ("f15", 0x7E),
        ("f16", 0x7F),
        ("f17", 0x80),
        ("f18", 0x81),
        ("f19", 0x82),
        ("f20", 0x83),
        ("f21", 0x84),
        ("f22", 0x85),
        ("f23", 0x86),
        ("f24", 0x87),
        ("space", 0x20),
        ("tab", 0x09),
        ("enter", 0x0D),
        ("escape", 0x1B),
        ("backspace", 0x08),
        ("delete", 0x2E),
        ("insert", 0x2D),
        ("home", 0x24),
        ("end", 0x23),
        ("pageup", 0x21),
        ("pagedown", 0x22),
        ("up", 0x26),
        ("down", 0x28),
        ("left", 0x25),
        ("right", 0x27),
        ("capslock", 0x14),
        ("minus", 0xBD),        // VK_OEM_MINUS
        ("equal", 0xBB),        // VK_OEM_PLUS
        ("leftbracket", 0xDB),  // VK_OEM_4
        ("rightbracket", 0xDD), // VK_OEM_6
        ("semicolon", 0xBA),    // VK_OEM_1
        ("apostrophe", 0xDE),   // VK_OEM_7
        ("grave", 0xC0),        // VK_OEM_3
        ("backslash", 0xDC),    // VK_OEM_5
        ("comma", 0xBC),        // VK_OEM_COMMA
        ("period", 0xBE),       // VK_OEM_PERIOD
        ("slash", 0xBF),        // VK_OEM_2
    ]
}

/// Código virtual de um nome canônico (o que o [`Chord`] guarda).
pub fn vk_of(key: &str) -> Option<u16> {
    table().iter().find(|(nome, _)| *nome == key).map(|(_, vk)| *vk)
}

/// Código virtual da tecla de uma combinação (sem os modificadores).
pub fn vk_of_chord(chord: &Chord) -> Option<u16> {
    vk_of(&chord.key)
}

/// Os modificadores de uma combinação, na ordem em que o app os aperta: Ctrl, Alt, Shift, Windows.
pub fn modifiers(chord: &Chord) -> Vec<u16> {
    [(chord.ctrl, CTRL), (chord.alt, ALT), (chord.shift, SHIFT), (chord.meta, META)]
        .into_iter()
        .filter_map(|(ligado, vk)| ligado.then_some(vk))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O `vkOf()` da 0.6.0, reescrito como estava, para conferir a tabela contra ele.
    fn vk_of_da_0_6_0(token: &str) -> u16 {
        let baixo = token.to_lowercase();
        if let [c] = token.as_bytes() {
            if c.is_ascii_alphabetic() {
                return u16::from(c.to_ascii_uppercase());
            }
            if c.is_ascii_digit() {
                return u16::from(*c);
            }
        }
        if let Some(n) = baixo.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
            if (1..=24).contains(&n) {
                return 0x70 + n - 1;
            }
        }
        match baixo.as_str() {
            "space" => 0x20,
            "tab" => 0x09,
            "enter" | "return" => 0x0d,
            "backspace" => 0x08,
            "delete" => 0x2e,
            "insert" => 0x2d,
            "home" => 0x24,
            "end" => 0x23,
            "pageup" => 0x21,
            "pagedown" => 0x22,
            "up" => 0x26,
            "down" => 0x28,
            "left" => 0x25,
            "right" => 0x27,
            "capslock" => 0x14,
            _ => 0,
        }
    }

    #[test]
    fn os_codigos_sao_os_da_0_6_0() {
        let mut conferidas = 0;
        for (nome, vk) in table() {
            let antigo = vk_of_da_0_6_0(nome);
            // A 0.6.0 devolvia 0 para o ESC e para a pontuação: essas entraram agora.
            if antigo != 0 {
                assert_eq!(*vk, antigo, "{nome}");
                conferidas += 1;
            }
        }
        assert_eq!(conferidas, 26 + 10 + 24 + 15, "letras, dígitos, F1–F24 e as 15 teclas com nome");
        assert_eq!([CTRL, ALT, SHIFT], [0x11, 0x12, 0x10], "o `MOD_VK` da 0.6.0");
    }

    #[test]
    fn toda_tecla_que_o_chord_aceita_tem_codigo_virtual() {
        // Se o campo de atalho grava, o app tem de saber vigiar e enviar. A mesma lista do teste do Linux.
        let aceitas = [
            "A", "Z", "0", "9", "F1", "F12", "F24", "Space", "Tab", "Enter", "Escape", "Backspace", "Delete", "Insert",
            "Home", "End", "PageUp", "PageDown", "Up", "Down", "Left", "Right", "Capslock", "-", "=", "[", "]", ";",
            "'", "`", "\\", ",", ".", "/",
        ];
        for texto in aceitas {
            let chord = Chord::parse(texto).unwrap_or_else(|| panic!("{texto} tinha de ser lido"));
            assert!(vk_of_chord(&chord).is_some(), "{texto} sem código virtual");
        }
    }

    #[test]
    fn a_tabela_nao_tem_nome_repetido_nem_codigo_repetido() {
        let mut nomes: Vec<&str> = table().iter().map(|(n, _)| *n).collect();
        let total = nomes.len();
        nomes.sort_unstable();
        nomes.dedup();
        assert_eq!(nomes.len(), total, "nome repetido na tabela");

        let mut codigos: Vec<u16> = table().iter().map(|(_, vk)| *vk).collect();
        codigos.sort_unstable();
        codigos.dedup();
        assert_eq!(codigos.len(), total, "código repetido na tabela");
        for modificador in [CTRL, ALT, SHIFT, META] {
            assert!(!codigos.contains(&modificador), "modificador {modificador:#x} na tabela de teclas");
        }
    }

    /// O atalho que funciona no Linux funciona no Windows, e o contrário.
    #[cfg(target_os = "linux")]
    #[test]
    fn as_teclas_sao_as_mesmas_do_linux() {
        let mut windows: Vec<&str> = table().iter().map(|(n, _)| *n).collect();
        let mut linux: Vec<&str> = crate::linux::keymap::table().iter().map(|(n, _)| *n).collect();
        windows.sort_unstable();
        linux.sort_unstable();
        assert_eq!(windows, linux);
    }

    #[test]
    fn os_modificadores_saem_na_ordem_em_que_o_app_aperta() {
        assert_eq!(modifiers(&Chord::parse("Alt+Ctrl+D").unwrap()), vec![CTRL, ALT]);
        assert_eq!(modifiers(&Chord::parse("Ctrl+Shift+Super+F1").unwrap()), vec![CTRL, SHIFT, META]);
        assert!(modifiers(&Chord::parse("F6").unwrap()).is_empty());
        // O Ctrl+Alt+C da omnikey.
        let omnikey = Chord::parse("Ctrl+Alt+C").unwrap();
        assert_eq!((modifiers(&omnikey), vk_of_chord(&omnikey)), (vec![CTRL, ALT], Some(0x43)));
    }
}
