//! Regras dos atalhos das Configurações: quais existem, como a tecla apertada vira texto e quando dois se chocam.
//!
//! Porte de `shared/hotkey-field.component.ts` (a captura) e da parte de `registerHotkeys()` do `main.cjs` que decide
//! quais atalhos estão no ar. O texto gravado é o do Electron (`"Ctrl+Alt+D"`, `"F6"`, `"Capslock"`): os dois apps
//! dividem o `config.json`, então o que este módulo escreve o app em Electron lê, e vice-versa.
//!
//! Código puro: nada de teclado, de iced ou de sistema. A tela converte o evento do iced no nome que o navegador
//! daria à tecla ([`Pressed`]) e a camada de sistema lê o texto gravado (`gde_platform::keys::Chord`). Um teste do
//! `gde-ui` confere que as duas leituras da mesma combinação concordam.

use crate::config::{AppConfig, Hotkeys};

/// Em que grupo das Configurações o atalho aparece: a função dele, na ordem das seções "Por função" (09/12/2026; antes
/// eram os três grupos do app em Electron, Campanha, No jogo e Checagem de preço).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Campaign,
    Regex,
    Items,
    Pob,
    Price,
    Tools,
}

impl Group {
    pub const ALL: [Self; 6] = [Self::Campaign, Self::Regex, Self::Items, Self::Pob, Self::Price, Self::Tools];

    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Campaign => "set.hk.group.campaign",
            Self::Regex => "set.hk.group.regex",
            Self::Items => "set.hk.group.items",
            Self::Pob => "set.hk.group.pob",
            Self::Price => "set.hk.group.price",
            Self::Tools => "set.hk.group.tools",
        }
    }
}

/// Um campo de `config.hotkeys`: o nome do campo (que é também o `id` da ação), o rótulo e o grupo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    pub id: &'static str,
    pub label_key: &'static str,
    pub group: Group,
}

/// Todos os atalhos que o jogador escolhe, na ordem das Configurações: grupo a grupo, como [`Group::ALL`].
pub const FIELDS: [Field; 12] = [
    Field { id: "next", label_key: "settings.hk.next", group: Group::Campaign },
    Field { id: "prev", label_key: "settings.hk.prev", group: Group::Campaign },
    Field { id: "pause", label_key: "settings.hk.pause", group: Group::Campaign },
    Field { id: "toggleHud", label_key: "settings.hk.toggleHud", group: Group::Campaign },
    Field { id: "regexMenu", label_key: "settings.hk.regexMenu", group: Group::Regex },
    Field { id: "omnikey", label_key: "settings.hk.omnikey", group: Group::Items },
    Field { id: "pobCompare", label_key: "settings.hk.pobCompare", group: Group::Pob },
    Field { id: "followBuild", label_key: "settings.hk.followBuild", group: Group::Pob },
    Field { id: "priceCheck", label_key: "settings.hk.priceCheck", group: Group::Price },
    Field { id: "priceLocked", label_key: "settings.hk.priceLocked", group: Group::Price },
    Field { id: "macroMenu", label_key: "settings.hk.macroMenu", group: Group::Tools },
    Field { id: "hideout", label_key: "settings.hk.hideout", group: Group::Tools },
];

/// Os atalhos de um grupo, na ordem da tela.
pub fn fields_of(group: Group) -> impl Iterator<Item = Field> {
    FIELDS.into_iter().filter(move |field| field.group == group)
}

/// O campo de um `id`, se existir.
pub fn field(id: &str) -> Option<Field> {
    FIELDS.iter().copied().find(|field| field.id == id)
}

/// O texto gravado de um atalho.
pub fn value<'a>(hotkeys: &'a Hotkeys, id: &str) -> Option<&'a str> {
    let text = match id {
        "prev" => &hotkeys.prev,
        "next" => &hotkeys.next,
        "pause" => &hotkeys.pause,
        "toggleHud" => &hotkeys.toggle_hud,
        "omnikey" => &hotkeys.omnikey,
        "hideout" => &hotkeys.hideout,
        "macroMenu" => &hotkeys.macro_menu,
        "regexMenu" => &hotkeys.regex_menu,
        "priceCheck" => &hotkeys.price_check,
        "priceLocked" => &hotkeys.price_locked,
        "pobCompare" => &hotkeys.pob_compare,
        "followBuild" => &hotkeys.follow_build,
        _ => return None,
    };
    Some(text.as_str())
}

/// Grava o texto de um atalho. `false` quando o `id` não é um campo de `config.hotkeys`.
pub fn set(hotkeys: &mut Hotkeys, id: &str, accel: &str) -> bool {
    let slot = match id {
        "prev" => &mut hotkeys.prev,
        "next" => &mut hotkeys.next,
        "pause" => &mut hotkeys.pause,
        "toggleHud" => &mut hotkeys.toggle_hud,
        "omnikey" => &mut hotkeys.omnikey,
        "hideout" => &mut hotkeys.hideout,
        "macroMenu" => &mut hotkeys.macro_menu,
        "regexMenu" => &mut hotkeys.regex_menu,
        "priceCheck" => &mut hotkeys.price_check,
        "priceLocked" => &mut hotkeys.price_locked,
        "pobCompare" => &mut hotkeys.pob_compare,
        "followBuild" => &mut hotkeys.follow_build,
        _ => return false,
    };
    accel.clone_into(slot);
    true
}

/// O atalho de fábrica (o `DEFAULT_CONFIG` do app em Electron). Vazio para os que nascem sem tecla.
pub fn default_value(id: &str) -> String {
    value(&Hotkeys::default(), id).unwrap_or_default().to_owned()
}

/// O atalho fica no ar com esta config? Mesma regra do `registerHotkeys()`: os de preço só com a checagem de
/// preço ligada, a omnikey só com ela ligada. Campo vazio nunca está no ar.
pub fn active(config: &AppConfig, id: &str) -> bool {
    let on = match id {
        "priceCheck" | "priceLocked" => config.price.enabled,
        "omnikey" => config.item_info.omnikey,
        // Só com uma build seguida: quem não usa a "Minha build" não perde o Alt+B no jogo.
        "followBuild" => config.follow.enabled && !config.follow.active_id.is_empty(),
        _ => field(id).is_some(),
    };
    on && value(&config.hotkeys, id).is_some_and(|text| !text.trim().is_empty())
}

/// O `id` do ESC que abre o Guia. Não é um campo do jogador: é a tecla fixa `Escape`, no ar com
/// `window.escMenu` ligado — e entra na conta dos conflitos.
pub const ESC_MENU: &str = "escMenu";

/// Quanto o ESC tem de ficar apertado para abrir o Guia (o `escHoldMs` padrão do app em Electron). Menos que isso é um
/// toque, que é do jogo: no Windows, onde o atalho consome a tecla, o Guia o devolve.
pub const ESC_HOLD: std::time::Duration = std::time::Duration::from_millis(250);

// ───────────────────────── a combinação, para comparar ─────────────────────────

/// Uma combinação lida do texto gravado, num formato que dá para comparar: a ordem dos modificadores, as
/// maiúsculas e os apelidos do Electron (`Esc`, `CmdOrCtrl`, `ArrowUp`) não importam.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Combo {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
    /// Nome da tecla, em minúsculas e sem apelido (`"d"`, `"f6"`, `"capslock"`, `"comma"`).
    pub key: String,
}

impl Combo {
    /// Lê o texto gravado. `None` quando está vazio ou tem tecla que o Guia não sabe vigiar.
    ///
    /// A lista de teclas é a mesma de `gde_platform::keys`, que é quem de fato vigia o teclado no Linux.
    pub fn parse(accel: &str) -> Option<Self> {
        let mut combo = Self::default();
        let mut key = None;
        for token in accel.split('+') {
            let token = token.trim();
            if token.is_empty() {
                return None;
            }
            match token.to_ascii_lowercase().as_str() {
                "ctrl" | "control" | "cmdorctrl" | "commandorcontrol" => combo.ctrl = true,
                "alt" | "option" | "altgr" => combo.alt = true,
                "shift" => combo.shift = true,
                "super" | "meta" | "cmd" | "command" => combo.meta = true,
                other => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(canonical(other)?);
                }
            }
        }
        combo.key = key?.to_owned();
        Some(combo)
    }
}

/// Nome canônico de uma tecla, ou `None` se o Guia não sabe vigiá-la.
fn canonical(token: &str) -> Option<&'static str> {
    const ONE: &str = "abcdefghijklmnopqrstuvwxyz0123456789";
    const FUNCTION: [&str; 24] = [
        "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "f13", "f14", "f15", "f16", "f17",
        "f18", "f19", "f20", "f21", "f22", "f23", "f24",
    ];
    if token.len() == 1 {
        if let Some(position) = ONE.find(token) {
            return ONE.get(position..position + 1);
        }
    }
    if let Some(name) = FUNCTION.iter().find(|name| **name == token) {
        return Some(name);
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

// ───────────────────────── conflitos ─────────────────────────

/// Dois ou mais atalhos no ar com a mesma combinação. Só o primeiro valeria, como no app em Electron — por isso a tela
/// avisa antes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// Os `id` que se chocam, na ordem de [`FIELDS`] (com [`ESC_MENU`] no fim, quando é ele).
    pub ids: Vec<&'static str>,
    /// A combinação, como o primeiro deles a escreveu.
    pub accel: String,
}

/// Os conflitos entre os atalhos que estão no ar. Atalho desligado (preço desligado, omnikey desligada) ou vazio
/// não conta, e combinação que o Guia não sabe ler também não — essa é recusada por outro motivo.
pub fn conflicts(config: &AppConfig) -> Vec<Conflict> {
    let mut seen: Vec<(Combo, Conflict)> = Vec::new();
    let live = FIELDS
        .iter()
        .filter(|field| active(config, field.id))
        .filter_map(|field| value(&config.hotkeys, field.id).map(|text| (field.id, text.trim().to_owned())));
    let esc = config.window.esc_menu.then(|| (ESC_MENU, "Escape".to_owned()));
    for (id, accel) in live.chain(esc) {
        let Some(combo) = Combo::parse(&accel) else { continue };
        match seen.iter_mut().find(|(known, _)| *known == combo) {
            Some((_, conflict)) => conflict.ids.push(id),
            None => seen.push((combo, Conflict { ids: vec![id], accel })),
        }
    }
    seen.into_iter().map(|(_, conflict)| conflict).filter(|conflict| conflict.ids.len() > 1).collect()
}

/// Com quem este atalho se choca (vazio = com ninguém).
pub fn clashes_with(config: &AppConfig, id: &str) -> Vec<&'static str> {
    conflicts(config)
        .into_iter()
        .find(|conflict| conflict.ids.contains(&id))
        .map(|conflict| conflict.ids.into_iter().filter(|other| *other != id).collect())
        .unwrap_or_default()
}

// ───────────────────────── a captura ─────────────────────────

/// A tecla apertada, com o nome que o navegador daria (`KeyboardEvent.key`): `"a"`, `"F6"`, `"CapsLock"`,
/// `"ArrowUp"`, `" "`, `"Control"`. É o que o campo de atalho do app em Electron recebe, e a regra foi escrita para
/// ele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pressed<'a> {
    pub key: &'a str,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// O que o campo faz com a tecla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    /// Esc, Backspace ou Delete: o atalho fica vazio.
    Clear,
    /// Só um modificador: o campo continua esperando a tecla.
    Wait,
    /// Tecla comum sem modificador (o jogo precisa dela): o campo continua esperando, e a tela explica por quê.
    NeedsModifier,
    /// Tecla que o Guia não sabe vigiar (`+`, mídia, tecla morta).
    Unsupported,
    /// O texto a gravar, no formato do Electron.
    Set(String),
}

/// Porte do `capture()` de `hotkey-field.component.ts`, com uma conferência a mais: o texto gravado tem de ser
/// uma combinação que o Guia sabe vigiar ([`Combo::parse`]).
pub fn capture(pressed: Pressed<'_>) -> Captured {
    let key = pressed.key;
    if matches!(key, "Escape" | "Backspace" | "Delete") {
        return Captured::Clear;
    }
    if matches!(key, "Control" | "Shift" | "Alt" | "Meta" | "Super" | "AltGraph" | "Hyper") {
        return Captured::Wait;
    }
    if key == "CapsLock" {
        return Captured::Set("Capslock".to_owned());
    }
    let mut name = if key.chars().count() == 1 { key.to_uppercase() } else { key.to_owned() };
    if let Some(rest) = name.strip_prefix("Arrow") {
        name = rest.to_owned();
    }
    if name == " " {
        name = "Space".to_owned();
    }
    let function = name.len() >= 2
        && name.len() <= 3
        && name.starts_with('F')
        && name[1..].chars().all(|c| c.is_ascii_digit());
    let mods: Vec<&str> = [(pressed.ctrl, "Ctrl"), (pressed.alt, "Alt"), (pressed.shift, "Shift")]
        .into_iter()
        .filter_map(|(on, label)| on.then_some(label))
        .collect();
    if mods.is_empty() && !function && !matches!(name.as_str(), "PageUp" | "PageDown" | "Home" | "End" | "Insert") {
        // O app em Electron só ignora a tecla; aqui a tela diz por quê.
        return if Combo::parse(&name).is_some() { Captured::NeedsModifier } else { Captured::Unsupported };
    }
    let text = mods.into_iter().chain([name.as_str()]).collect::<Vec<_>>().join("+");
    if Combo::parse(&text).is_none() {
        return Captured::Unsupported;
    }
    Captured::Set(text)
}

/// O atalho como a tela mostra: `Capslock` (formato do Electron) vira `Caps Lock`; o resto fica como foi gravado.
pub fn pretty(accel: &str) -> String {
    if accel.trim().eq_ignore_ascii_case("capslock") {
        return "Caps Lock".to_owned();
    }
    accel.trim().to_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn tecla(key: &str) -> Pressed<'_> {
        Pressed { key, ctrl: false, alt: false, shift: false }
    }

    fn com(key: &str, ctrl: bool, alt: bool, shift: bool) -> Pressed<'_> {
        Pressed { key, ctrl, alt, shift }
    }

    #[test]
    fn todo_campo_le_e_grava_o_seu() {
        let mut hk = Hotkeys::default();
        for field in FIELDS {
            assert!(set(&mut hk, field.id, "Ctrl+F12"), "{}", field.id);
            assert_eq!(value(&hk, field.id), Some("Ctrl+F12"));
        }
        assert!(!set(&mut hk, "naoExiste", "F1"));
        assert_eq!(value(&hk, "naoExiste"), None);
        assert_eq!(field("omnikey").map(|f| f.group), Some(Group::Items));
    }

    /// A lista anda grupo a grupo, na ordem dos grupos, e todo grupo tem pelo menos um atalho.
    #[test]
    fn os_atalhos_vem_grupo_a_grupo() {
        let ordem: Vec<usize> = FIELDS.iter().map(|f| Group::ALL.iter().position(|g| *g == f.group).unwrap()).collect();
        assert!(ordem.windows(2).all(|par| par[0] <= par[1]), "{ordem:?}");
        for group in Group::ALL {
            assert!(fields_of(group).next().is_some(), "{group:?}");
        }
        assert_eq!(Group::ALL.iter().map(|g| fields_of(*g).count()).sum::<usize>(), FIELDS.len());
    }

    #[test]
    fn os_padroes_sao_os_do_app_atual() {
        assert_eq!(default_value("omnikey"), "Capslock");
        assert_eq!(default_value("hideout"), "F5");
        assert_eq!(default_value("macroMenu"), "F3");
        assert_eq!(default_value("regexMenu"), "F6");
        assert_eq!(default_value("priceCheck"), "Ctrl+Alt+D");
        assert_eq!(default_value("priceLocked"), "Ctrl+D");
        assert_eq!(default_value("next"), "");
    }

    /// A captura do app em Electron, caso a caso.
    #[test]
    fn a_captura_escreve_o_texto_do_electron() {
        assert_eq!(capture(tecla("Escape")), Captured::Clear);
        assert_eq!(capture(tecla("Backspace")), Captured::Clear);
        assert_eq!(capture(tecla("Delete")), Captured::Clear);
        assert_eq!(capture(com("Control", true, false, false)), Captured::Wait);
        assert_eq!(capture(com("Shift", false, false, true)), Captured::Wait);
        assert_eq!(capture(tecla("CapsLock")), Captured::Set("Capslock".into()));
        assert_eq!(capture(tecla("F6")), Captured::Set("F6".into()));
        assert_eq!(capture(tecla("F12")), Captured::Set("F12".into()));
        assert_eq!(capture(com("d", true, false, false)), Captured::Set("Ctrl+D".into()));
        assert_eq!(capture(com("d", true, true, false)), Captured::Set("Ctrl+Alt+D".into()));
        assert_eq!(capture(com("F2", false, false, true)), Captured::Set("Shift+F2".into()));
        assert_eq!(capture(com("ArrowUp", true, false, false)), Captured::Set("Ctrl+Up".into()));
        assert_eq!(capture(com(" ", false, true, false)), Captured::Set("Alt+Space".into()));
        assert_eq!(capture(com(",", true, false, false)), Captured::Set("Ctrl+,".into()));
        assert_eq!(capture(tecla("PageUp")), Captured::Set("PageUp".into()));
        assert_eq!(capture(tecla("Insert")), Captured::Set("Insert".into()));
    }

    /// Letra, número e espaço sozinhos são do jogo: o campo espera um modificador.
    #[test]
    fn tecla_comum_sozinha_pede_modificador() {
        for key in ["d", "1", " ", "ArrowLeft", "Enter", "Tab"] {
            assert_eq!(capture(tecla(key)), Captured::NeedsModifier, "{key:?}");
        }
    }

    #[test]
    fn tecla_que_o_guia_nao_vigia_e_recusada() {
        assert_eq!(capture(com("+", true, false, false)), Captured::Unsupported, "o + é o separador");
        assert_eq!(capture(com("MediaPlayPause", true, false, false)), Captured::Unsupported);
        assert_eq!(capture(com("Dead", true, false, false)), Captured::Unsupported);
        assert_eq!(capture(tecla("ç")), Captured::Unsupported);
        assert_eq!(capture(com("F99", false, false, false)), Captured::Unsupported);
    }

    #[test]
    fn tudo_o_que_a_captura_escreve_volta_como_a_mesma_combinacao() {
        for (pressed, esperado) in [
            (com("d", true, true, false), Combo { ctrl: true, alt: true, key: "d".into(), ..Combo::default() }),
            (tecla("CapsLock"), Combo { key: "capslock".into(), ..Combo::default() }),
            (com(" ", false, true, false), Combo { alt: true, key: "space".into(), ..Combo::default() }),
        ] {
            let Captured::Set(text) = capture(pressed) else { panic!("{pressed:?}") };
            assert_eq!(Combo::parse(&text), Some(esperado), "{text}");
        }
    }

    #[test]
    fn a_combinacao_nao_depende_da_ordem_nem_do_apelido() {
        assert_eq!(Combo::parse("Alt+Ctrl+D"), Combo::parse("ctrl+alt+d"));
        assert_eq!(Combo::parse("CmdOrCtrl+Esc"), Combo::parse("Ctrl+Escape"));
        assert_eq!(Combo::parse("Ctrl+ArrowUp"), Combo::parse("Ctrl+Up"));
        assert_ne!(Combo::parse("Ctrl+D"), Combo::parse("Ctrl+Shift+D"));
        for ruim in ["", "Ctrl+", "+D", "Ctrl+A+B", "Ctrl+Mouse3", "F99", "Ctrl++"] {
            assert_eq!(Combo::parse(ruim), None, "{ruim:?}");
        }
    }

    /// A regra de conflito: dois atalhos no ar na mesma combinação, escrita de qualquer jeito.
    #[test]
    fn dois_atalhos_na_mesma_combinacao_se_chocam() {
        let mut config = AppConfig::default();
        assert!(conflicts(&config).is_empty(), "os padrões não se chocam: {:?}", conflicts(&config));

        config.hotkeys.next = "alt+ctrl+d".into(); // a mesma do priceCheck, escrita de outro jeito
        let found = conflicts(&config);
        assert_eq!(found, vec![Conflict { ids: vec!["next", "priceCheck"], accel: "alt+ctrl+d".into() }]);
        assert_eq!(clashes_with(&config, "priceCheck"), vec!["next"]);
        assert_eq!(clashes_with(&config, "next"), vec!["priceCheck"]);
        assert!(clashes_with(&config, "hideout").is_empty());

        // Três na mesma tecla: um conflito só, com os três.
        config.hotkeys.prev = "Ctrl+Alt+D".into();
        assert_eq!(conflicts(&config)[0].ids, vec!["next", "prev", "priceCheck"]);
    }

    /// Atalho desligado não está no ar, então não se choca com ninguém.
    #[test]
    fn atalho_desligado_ou_vazio_nao_conta() {
        let mut config = AppConfig::default();
        config.hotkeys.next = "Ctrl+D".into();
        assert_eq!(conflicts(&config).len(), 1);
        config.price.enabled = false;
        assert!(conflicts(&config).is_empty(), "sem checagem de preço o Ctrl+D é só do next");

        config.hotkeys.pause = "Capslock".into();
        assert_eq!(clashes_with(&config, "pause"), vec!["omnikey"]);
        config.item_info.omnikey = false;
        assert!(clashes_with(&config, "pause").is_empty());

        config.hotkeys.prev = String::new();
        config.hotkeys.next = String::new();
        assert!(!active(&config, "prev"));
    }

    /// O ESC que abre o Guia é tecla fixa: escolher Esc para outra coisa se choca com ele.
    #[test]
    fn o_esc_do_guia_entra_na_conta() {
        let mut config = AppConfig::default();
        config.hotkeys.pause = "Esc".into();
        assert_eq!(clashes_with(&config, "pause"), vec![ESC_MENU]);
        config.window.esc_menu = false;
        assert!(clashes_with(&config, "pause").is_empty());
    }

    #[test]
    fn texto_estranho_no_arquivo_nao_e_conflito() {
        let mut config = AppConfig::default();
        config.hotkeys.next = "Ctrl+Mouse3".into();
        config.hotkeys.prev = "Ctrl+Mouse3".into();
        assert!(conflicts(&config).is_empty(), "isso é recusa por tecla desconhecida, não conflito");
    }

    #[test]
    fn o_capslock_aparece_por_extenso() {
        assert_eq!(pretty("Capslock"), "Caps Lock");
        assert_eq!(pretty("Ctrl+Alt+D"), "Ctrl+Alt+D");
        assert_eq!(pretty(""), "");
    }
}
