//! Combinação de teclas, como está no `config.json`.
//!
//! O app em Electron guarda o atalho no formato do Electron (`"Ctrl+Alt+D"`, `"F6"`, `"Capslock"`), escrito
//! pelo campo de atalho das Configurações (`hotkey-field.component.ts`). O porte lê **o mesmo
//! texto** — os dois apps dividem o `config.json` —, então aqui só se interpreta o que aquele campo
//! é capaz de escrever, mais os apelidos que o Electron aceita (`CmdOrCtrl`, `Super`, `Esc`).
//!
//! Isto é código puro: nenhuma leitura de teclado, nenhum arquivo. A tradução para o número de
//! tecla do kernel fica em `linux::keymap`, porque é ela que depende do sistema.

/// Uma combinação: modificadores + uma tecla.
///
/// A tecla fica num nome canônico em minúsculas (`"d"`, `"f6"`, `"capslock"`) para a comparação
/// não depender de como o jogador digitou.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Tecla Super/Meta (a "tecla do Windows"). O campo das Configurações não a escreve, mas o
    /// Electron aceita, e config antiga pode ter.
    pub meta: bool,
    pub key: String,
}

impl Chord {
    /// Lê o texto do `config.json`. `None` quando está vazio ou tem tecla que o app não conhece —
    /// o chamador transforma isso num aviso nas Configurações, em vez de derrubar o app.
    pub fn parse(accel: &str) -> Option<Self> {
        let mut chord = Self::default();
        let mut key = None;
        for token in accel.split('+') {
            let token = token.trim();
            if token.is_empty() {
                // "Ctrl+" ou "++": texto incompleto.
                return None;
            }
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmdorctrl" | "commandorcontrol" => chord.ctrl = true,
                "alt" | "option" | "altgr" => chord.alt = true,
                "shift" => chord.shift = true,
                "super" | "meta" | "cmd" | "command" => chord.meta = true,
                outro => {
                    if key.is_some() {
                        // Duas teclas na mesma combinação: o jogo recebe uma tecla por vez.
                        return None;
                    }
                    key = Some(canonical_key(outro)?.to_string());
                }
            }
        }
        chord.key = key?;
        Some(chord)
    }

    /// Só com uma tecla, sem modificador (usado pelo envio de tecla solta).
    pub fn key_only(key: &str) -> Option<Self> {
        Some(Self { key: canonical_key(&key.to_ascii_lowercase())?.to_string(), ..Self::default() })
    }

    /// Texto no formato do `config.json`. Serve para o `debug.log` e para comparar com o que o
    /// jogador escolheu.
    pub fn label(&self) -> String {
        let mut partes: Vec<&str> = Vec::new();
        if self.ctrl {
            partes.push("Ctrl");
        }
        if self.alt {
            partes.push("Alt");
        }
        if self.shift {
            partes.push("Shift");
        }
        if self.meta {
            partes.push("Super");
        }
        let tecla = self.key_label();
        partes.push(&tecla);
        partes.join("+")
    }

    /// Nome da tecla como as Configurações mostram (`"D"`, `"F6"`, `"Capslock"`).
    pub fn key_label(&self) -> String {
        if self.key.chars().count() == 1 {
            return self.key.to_ascii_uppercase();
        }
        match self.key.as_str() {
            "f1" | "f2" | "f3" | "f4" | "f5" | "f6" | "f7" | "f8" | "f9" | "f10" | "f11" | "f12"
            | "f13" | "f14" | "f15" | "f16" | "f17" | "f18" | "f19" | "f20" | "f21" | "f22"
            | "f23" | "f24" => self.key.to_ascii_uppercase(),
            "capslock" => "Capslock".into(),
            "pageup" => "PageUp".into(),
            "pagedown" => "PageDown".into(),
            // Pontuação volta como o caractere, que é o que o campo de atalho grava.
            "minus" => "-".into(),
            "equal" => "=".into(),
            "leftbracket" => "[".into(),
            "rightbracket" => "]".into(),
            "semicolon" => ";".into(),
            "apostrophe" => "'".into(),
            "grave" => "`".into(),
            "backslash" => "\\".into(),
            "comma" => ",".into(),
            "period" => ".".into(),
            "slash" => "/".into(),
            outro => {
                let mut texto = outro.to_string();
                if let Some(primeira) = texto.get_mut(0..1) {
                    primeira.make_ascii_uppercase();
                }
                texto
            }
        }
    }

    /// Tem algum modificador?
    pub fn has_mods(&self) -> bool {
        self.ctrl || self.alt || self.shift || self.meta
    }
}

/// Nome canônico de uma tecla, ou `None` se o app não sabe enviá-la nem vigiá-la.
///
/// A lista é a do campo de atalho de hoje: letra, dígito, F1–F24, as teclas de navegação e as de
/// pontuação que o teclado manda como um caractere só.
fn canonical_key(token: &str) -> Option<&'static str> {
    const LETRAS: [&str; 26] = [
        "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r",
        "s", "t", "u", "v", "w", "x", "y", "z",
    ];
    const DIGITOS: [&str; 10] = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"];
    const FUNCAO: [&str; 24] = [
        "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14",
        "f15", "f16", "f17", "f18", "f19", "f20", "f21", "f22", "f23", "f24",
    ];

    if let Some(pos) = LETRAS.iter().position(|l| *l == token) {
        return Some(LETRAS[pos]);
    }
    if let Some(pos) = DIGITOS.iter().position(|d| *d == token) {
        return Some(DIGITOS[pos]);
    }
    if let Some(pos) = FUNCAO.iter().position(|f| *f == token) {
        return Some(FUNCAO[pos]);
    }
    Some(match token {
        "space" | " " => "space",
        "tab" => "tab",
        "enter" | "return" => "enter",
        "escape" | "esc" => "escape",
        "backspace" => "backspace",
        "delete" | "del" => "delete",
        "insert" => "insert",
        "home" => "home",
        "end" => "end",
        "pageup" => "pageup",
        "pagedown" => "pagedown",
        "up" | "arrowup" => "up",
        "down" | "arrowdown" => "down",
        "left" | "arrowleft" => "left",
        "right" | "arrowright" => "right",
        "capslock" => "capslock",
        // Pontuação: o campo de atalho grava o caractere que o teclado mandou.
        "-" | "minus" => "minus",
        "=" | "equal" | "plus" => "equal",
        "[" => "leftbracket",
        "]" => "rightbracket",
        ";" => "semicolon",
        "'" => "apostrophe",
        "`" => "grave",
        "\\" => "backslash",
        "," => "comma",
        "." => "period",
        "/" => "slash",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_os_atalhos_padrao_do_app_atual() {
        // Exatamente os valores do `Hotkeys::default()` em `gde-core`.
        for (texto, esperado) in [
            ("Capslock", Chord { key: "capslock".into(), ..Chord::default() }),
            ("F5", Chord { key: "f5".into(), ..Chord::default() }),
            ("F3", Chord { key: "f3".into(), ..Chord::default() }),
            ("F6", Chord { key: "f6".into(), ..Chord::default() }),
            ("Ctrl+D", Chord { ctrl: true, key: "d".into(), ..Chord::default() }),
            ("Ctrl+Alt+D", Chord { ctrl: true, alt: true, key: "d".into(), ..Chord::default() }),
        ] {
            assert_eq!(Chord::parse(texto), Some(esperado), "atalho {texto}");
        }
    }

    #[test]
    fn a_ordem_dos_modificadores_nao_muda_a_combinacao() {
        assert_eq!(Chord::parse("Alt+Ctrl+D"), Chord::parse("Ctrl+Alt+D"));
        assert_eq!(Chord::parse("ctrl+alt+d"), Chord::parse("Ctrl+Alt+D"));
    }

    #[test]
    fn texto_estranho_vira_none_em_vez_de_panico() {
        for ruim in ["", "Ctrl+", "+D", "Ctrl+A+B", "Ctrl+Mouse3", "F99", "Ctrl++"] {
            assert_eq!(Chord::parse(ruim), None, "esperava recusar {ruim:?}");
        }
    }

    #[test]
    fn o_rotulo_volta_no_formato_do_config_json() {
        for texto in ["Ctrl+Alt+D", "F6", "Capslock", "Ctrl+Shift+PageUp", "Alt+Space", "Ctrl+,"] {
            let chord = Chord::parse(texto).unwrap();
            assert_eq!(chord.label(), texto, "ida e volta de {texto}");
        }
        // Apelidos do Electron voltam no nome que as Configurações usam.
        assert_eq!(Chord::parse("CmdOrCtrl+Esc").unwrap().label(), "Ctrl+Escape");
        assert_eq!(Chord::parse("Ctrl+ArrowUp").unwrap().label(), "Ctrl+Up");
    }

    #[test]
    fn aceita_as_teclas_de_pontuacao_que_o_campo_grava() {
        assert_eq!(Chord::parse("Ctrl+,").unwrap().key, "comma");
        assert_eq!(Chord::parse("Alt+/").unwrap().key, "slash");
        assert_eq!(Chord::parse("Ctrl+-").unwrap().key, "minus");
    }

    #[test]
    fn teclas_sem_modificador_sao_aceitas_porque_f6_e_capslock_existem() {
        assert!(!Chord::parse("F6").unwrap().has_mods());
        assert!(Chord::parse("Ctrl+D").unwrap().has_mods());
    }
}
