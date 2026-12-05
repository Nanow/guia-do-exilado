//! Macros de chat: o que aparece no menu e o que vai para o chat do jogo.
//!
//! Porte de `macroItems()` e `sendChatCommand()` do `main.cjs`, e do `macro-icons.ts`. Quem põe o texto
//! na área de transferência e aperta as teclas é a camada de sistema; aqui só se decide **o quê**.

use serde::{Deserialize, Serialize};

use crate::config::{ChatMacro, Macros};

/// O menu mostra até 9: uma por tecla.
pub const MAX_ITEMS: usize = 9;

/// O chat do jogo não aceita mais que isto.
const MAX_CHARS: usize = 256;

/// O comando da macro que já tem atalho próprio (`hotkeys.hideout`).
pub const HIDEOUT: &str = "/hideout";

/// O desenho ao lado da macro. Os nomes são os do `config.json`, que o app em Electron também lê.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MacroIcon {
    House,
    Logout,
    BellOff,
    Moon,
    Timer,
    Skull,
    #[default]
    Chat,
    Star,
    Sword,
    Heart,
    Gem,
    Compass,
}

impl MacroIcon {
    /// Os que o jogador pode escolher, na ordem do app em Electron.
    pub const ALL: [Self; 12] = [
        Self::House, Self::Logout, Self::BellOff, Self::Moon, Self::Timer, Self::Skull, Self::Chat,
        Self::Star, Self::Sword, Self::Heart, Self::Gem, Self::Compass,
    ];

    /// O nome no arquivo.
    pub const fn name(self) -> &'static str {
        match self {
            Self::House => "house",
            Self::Logout => "logout",
            Self::BellOff => "bellOff",
            Self::Moon => "moon",
            Self::Timer => "timer",
            Self::Skull => "skull",
            Self::Chat => "chat",
            Self::Star => "star",
            Self::Sword => "sword",
            Self::Heart => "heart",
            Self::Gem => "gem",
            Self::Compass => "compass",
        }
    }

    /// O escolhido pelo jogador, ou um palpite pelo comando. Nome que este app não conhece (escrito por
    /// outra versão) cai no palpite, em vez de deixar a linha sem desenho.
    pub fn of(item: &ChatMacro) -> Self {
        let chosen = item.icon.as_deref().unwrap_or_default();
        if let Some(icon) = Self::ALL.into_iter().find(|icon| icon.name() == chosen) {
            return icon;
        }
        let command = item.command.trim().to_lowercase();
        let is = |prefixes: &[&str]| prefixes.iter().any(|prefix| command.starts_with(prefix));
        if is(&["/hideout"]) {
            Self::House
        } else if is(&["/exit", "/kick", "/logout"]) {
            Self::Logout
        } else if is(&["/dnd"]) {
            Self::BellOff
        } else if is(&["/afk"]) {
            Self::Moon
        } else if is(&["/played", "/age"]) {
            Self::Timer
        } else if is(&["/death"]) {
            Self::Skull
        } else {
            Self::Chat
        }
    }
}

/// Uma linha do menu, pronta para desenhar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroRow {
    /// O nome, ou o comando quando o jogador não deu nome.
    pub label: String,
    pub command: String,
    pub icon: MacroIcon,
}

/// As macros que o menu mostra: as que têm comando, até 9, na ordem do jogador.
pub fn menu_rows(macros: &Macros) -> Vec<MacroRow> {
    macros
        .items
        .iter()
        .filter(|item| !item.command.is_empty())
        .take(MAX_ITEMS)
        .map(|item| MacroRow {
            label: if item.label.is_empty() { item.command.clone() } else { item.label.clone() },
            command: item.command.clone(),
            icon: MacroIcon::of(item),
        })
        .collect()
}

/// O texto que vai para o chat. `None` quando não sobra nada para mandar.
///
/// **Uma escolha do jogador = uma mensagem**: só a primeira linha vale, porque uma quebra de linha no
/// texto enviaria mais de uma.
pub fn chat_line(command: &str) -> Option<String> {
    let first = command.split(['\r', '\n']).next().unwrap_or_default().trim();
    let text: String = first.chars().take(MAX_CHARS).collect();
    (!text.is_empty()).then_some(text)
}

// ───────────────────────── a edição, na aba Ferramentas → Macros ─────────────────────────

/// A chave da descrição pronta dos comandos conhecidos (`macros.d./hideout`). Quem mostra confere se ela existe.
pub fn desc_key(command: &str) -> String {
    format!("macros.d.{}", command.trim().to_lowercase())
}

/// A macro em edição pode ser gravada: tem nome e o comando começa com `/`.
pub fn can_commit(draft: &ChatMacro) -> bool {
    !draft.label.trim().is_empty() && draft.command.trim().starts_with('/')
}

/// Corta cada campo no limite do chat, como o `patch` do app em Electron.
pub fn clip(value: &str) -> String {
    value.chars().take(MAX_CHARS).collect()
}

/// Grava a macro em edição: nova vai para o fim (até 9), a que existe troca no lugar. Sem descrição, a
/// descrição sai do arquivo e volta a ser a pronta. `false` = não dava para gravar.
pub fn commit(macros: &mut Macros, draft: &ChatMacro, is_new: bool) -> bool {
    if !can_commit(draft) || (is_new && macros.items.len() >= MAX_ITEMS) {
        return false;
    }
    let desc = draft.desc.as_deref().map(str::trim).filter(|desc| !desc.is_empty()).map(str::to_owned);
    let clean = ChatMacro {
        id: draft.id.clone(),
        label: draft.label.trim().to_owned(),
        command: draft.command.trim().to_owned(),
        desc,
        icon: draft.icon.clone().filter(|icon| !icon.is_empty()),
        // A chave que o app em Electron gravou e este não conhece volta intacta (risco 9).
        extra: draft.extra.clone(),
    };
    if is_new {
        macros.items.push(clean);
        return true;
    }
    match macros.items.iter_mut().find(|item| item.id == clean.id) {
        Some(item) => {
            *item = clean;
            true
        }
        None => false,
    }
}

/// Troca a macro de lugar com a vizinha (`up` = para cima). `false` na ponta.
pub fn shift(macros: &mut Macros, index: usize, up: bool) -> bool {
    let Some(other) = (if up { index.checked_sub(1) } else { index.checked_add(1) }) else { return false };
    if index >= macros.items.len() || other >= macros.items.len() {
        return false;
    }
    macros.items.swap(index, other);
    true
}

pub fn remove(macros: &mut Macros, id: &str) {
    macros.items.retain(|item| item.id != id);
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn editar_ordenar_e_tirar_macros() {
        let mut macros = Macros::default();
        let total = macros.items.len();
        let mut nova = item("  Trade  ", " /trade ", Some(""));
        nova.id = "nova".into();
        nova.desc = Some("   ".into());
        assert!(commit(&mut macros, &nova, true));
        let gravada = macros.items.last().unwrap();
        assert_eq!((gravada.label.as_str(), gravada.command.as_str()), ("Trade", "/trade"));
        assert_eq!((gravada.desc.clone(), gravada.icon.clone()), (None, None), "vazio sai do arquivo");
        assert!(!commit(&mut macros, &item("sem barra", "trade", None), true), "comando sem / não vale");
        assert!(!commit(&mut macros, &item("  ", "/trade", None), true), "sem nome não vale");
        let mut trocada = macros.items[0].clone();
        trocada.label = "Casa".into();
        trocada.icon = Some("gem".into());
        assert!(commit(&mut macros, &trocada, false));
        assert_eq!((macros.items[0].label.as_str(), MacroIcon::of(&macros.items[0])), ("Casa", MacroIcon::Gem));
        assert!(shift(&mut macros, 0, false));
        assert_eq!(macros.items[1].label, "Casa");
        assert!(!shift(&mut macros, 0, true), "a primeira não sobe");
        assert!(!shift(&mut macros, total, false), "a última não desce");
        remove(&mut macros, "nova");
        assert_eq!(macros.items.len(), total);
        while macros.items.len() < MAX_ITEMS {
            macros.items.push(item("m", "/m", None));
        }
        assert!(!commit(&mut macros, &nova, true), "o menu mostra até 9");
        assert_eq!(desc_key(" /HIDEOUT "), "macros.d./hideout");
        assert_eq!(clip(&"x".repeat(300)).len(), MAX_CHARS);
    }

    fn item(label: &str, command: &str, icon: Option<&str>) -> ChatMacro {
        ChatMacro {
            id: "x".into(),
            label: label.into(),
            command: command.into(),
            desc: None,
            icon: icon.map(Into::into),
            ..ChatMacro::default()
        }
    }

    #[test]
    fn o_menu_mostra_so_o_que_tem_comando_e_ate_nove() {
        let mut macros = Macros { items: vec![item("vazia", "", None)], ..Macros::default() };
        for n in 0..12 {
            macros.items.push(item(&format!("m{n}"), &format!("/cmd{n}"), None));
        }
        let rows = menu_rows(&macros);
        assert_eq!(rows.len(), MAX_ITEMS);
        assert_eq!(rows[0].command, "/cmd0", "a vazia não ocupa número");
        assert_eq!(rows[8].command, "/cmd8");
    }

    #[test]
    fn sem_nome_vale_o_comando() {
        let rows = menu_rows(&Macros { items: vec![item("", "/played", None)], ..Macros::default() });
        assert_eq!(rows[0].label, "/played");
    }

    /// As macros que vêm de fábrica, como no app em Electron.
    #[test]
    fn as_macros_de_fabrica_tem_o_desenho_certo() {
        let icons: Vec<_> = menu_rows(&Macros::default()).into_iter().map(|row| row.icon).collect();
        assert_eq!(
            icons,
            [
                MacroIcon::House, MacroIcon::Logout, MacroIcon::BellOff, MacroIcon::Moon,
                MacroIcon::Timer, MacroIcon::Skull
            ]
        );
    }

    #[test]
    fn o_desenho_escolhido_ganha_do_palpite() {
        assert_eq!(MacroIcon::of(&item("", "/hideout", Some("gem"))), MacroIcon::Gem);
        assert_eq!(MacroIcon::of(&item("", " /HIDEOUT fulano", None)), MacroIcon::House);
        assert_eq!(MacroIcon::of(&item("", "/age", None)), MacroIcon::Timer);
        assert_eq!(MacroIcon::of(&item("", "/death", None)), MacroIcon::Skull);
        assert_eq!(MacroIcon::of(&item("", "/oi", None)), MacroIcon::Chat);
        // Vazio (o "Auto" do app em Electron) e nome desconhecido caem no palpite.
        assert_eq!(MacroIcon::of(&item("", "/dnd", Some(""))), MacroIcon::BellOff);
        assert_eq!(MacroIcon::of(&item("", "/dnd", Some("foguete"))), MacroIcon::BellOff);
    }

    #[test]
    fn todo_desenho_tem_nome_proprio() {
        let mut names: Vec<_> = MacroIcon::ALL.iter().map(|icon| icon.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), MacroIcon::ALL.len());
    }

    /// Uma quebra de linha no comando mandaria duas mensagens com uma tecla.
    #[test]
    fn uma_escolha_manda_uma_mensagem_so() {
        assert_eq!(chat_line("/hideout").as_deref(), Some("/hideout"));
        assert_eq!(chat_line("  /hideout  \n/exit").as_deref(), Some("/hideout"));
        assert_eq!(chat_line("/hideout\r\n/exit").as_deref(), Some("/hideout"));
        assert_eq!(chat_line("/hideout\r/exit").as_deref(), Some("/hideout"), "o retorno sozinho também quebra");
        assert_eq!(chat_line("\n/exit"), None, "a primeira linha é a que vale, mesmo vazia");
        assert_eq!(chat_line("   "), None);
        assert_eq!(chat_line(&"ç".repeat(300)).unwrap().chars().count(), MAX_CHARS);
    }
}
