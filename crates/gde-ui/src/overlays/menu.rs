//! O menu que aparece por cima do jogo: o de macros e o de regex (o `overlay-menu.scss`).
//!
//! Abre junto ao mouse e espera uma escolha: 1 a 9, as setas e Enter, ou o clique. Escolher devolve o
//! **número da linha**; o que ela quer dizer é de quem abriu o menu. Esc fecha.

use iced::border::Radius;
use iced::keyboard::key::{Code, Named, Physical};
use iced::keyboard::{self, Modifiers};
use iced::widget::{button, column, container, mouse_area, row, text, Column};
use iced::{Background, Border, Element, Length, Padding};

use gde_core::Dictionary;

use crate::overlays::measure;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// O menu tem até 9 linhas: uma por tecla.
pub const MAX_LINES: usize = 9;

/// O que o mouse pede.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// Clicou nesta linha.
    Run(usize),
    /// O mouse está em cima desta.
    Hover(usize),
}

// ───────────────────────── o teclado ─────────────────────────

/// As teclas do menu. **Só estas são olhadas.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// 1 a 9, da fileira de cima ou do teclado numérico.
    Digit(usize),
    Up,
    Down,
    Enter,
    Escape,
}

/// O que uma tecla faz no menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    Nothing,
    Select(usize),
    Run(usize),
    Close,
}

impl Key {
    /// A tecla, se for uma das do menu.
    ///
    /// O número sai da tecla **física**: num teclado francês a fileira de cima escreve `&é"'` sem o Shift.
    pub fn of(key: &keyboard::Key, physical: Physical, modifiers: Modifiers) -> Option<Self> {
        // Com Ctrl, Alt ou Super é outro atalho, e não uma escolha.
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return None;
        }
        match key {
            keyboard::Key::Named(Named::Escape) => return Some(Self::Escape),
            keyboard::Key::Named(Named::Enter) => return Some(Self::Enter),
            keyboard::Key::Named(Named::ArrowUp) => return Some(Self::Up),
            keyboard::Key::Named(Named::ArrowDown) => return Some(Self::Down),
            _ => {}
        }
        let Physical::Code(code) = physical else { return None };
        let digit = match code {
            Code::Digit1 | Code::Numpad1 => 1,
            Code::Digit2 | Code::Numpad2 => 2,
            Code::Digit3 | Code::Numpad3 => 3,
            Code::Digit4 | Code::Numpad4 => 4,
            Code::Digit5 | Code::Numpad5 => 5,
            Code::Digit6 | Code::Numpad6 => 6,
            Code::Digit7 | Code::Numpad7 => 7,
            Code::Digit8 | Code::Numpad8 => 8,
            Code::Digit9 | Code::Numpad9 => 9,
            _ => return None,
        };
        Some(Self::Digit(digit))
    }

    /// Segurar esta tecla repete? Só as setas: segurar o número mandaria a macro mais de uma vez.
    pub const fn repeats(self) -> bool {
        matches!(self, Self::Up | Self::Down)
    }

    /// O que fazer, com esta linha destacada num menu de tantas linhas.
    pub fn act(self, selected: usize, rows: usize) -> Act {
        match self {
            Self::Escape => Act::Close,
            Self::Digit(n) if n >= 1 && n <= rows.min(MAX_LINES) => Act::Run(n - 1),
            Self::Enter if selected < rows => Act::Run(selected),
            Self::Up if rows > 0 => Act::Select((selected + rows - 1) % rows),
            Self::Down if rows > 0 => Act::Select((selected + 1) % rows),
            Self::Digit(_) | Self::Enter | Self::Up | Self::Down => Act::Nothing,
        }
    }
}

// ───────────────────────── o desenho ─────────────────────────

/// O cabeçalho do menu.
pub struct Head {
    pub icon: Icon,
    pub title: String,
    /// A tecla que abre o menu. Vazia = nenhuma.
    pub key: String,
}

/// Uma linha do menu.
pub struct Line {
    pub icon: Option<Icon>,
    pub name: String,
    /// O nome é uma busca, e não um texto para ler: letra de largura fixa.
    pub code: bool,
    /// O que vem no fim da linha, apagado.
    pub note: String,
    /// Escolher abre outra lista.
    pub more: bool,
}

/// O menu. Recebe o mouse na área toda: um clique entre duas linhas não pode cair no jogo, embaixo dele.
/// `empty` é o que dizer quando não há linha nenhuma.
pub fn view<'a>(
    theme: Theme,
    dict: Dictionary,
    head: Head,
    lines: Vec<Line>,
    selected: usize,
    empty: &str,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if lines.is_empty() {
        container(say(theme, dict.t(empty), Fs::Md, tk::MUTED)).padding(Padding::from([14, 8])).into()
    } else {
        lines
            .into_iter()
            .take(MAX_LINES)
            .enumerate()
            .fold(Column::new().spacing(3), |rows, (i, item)| rows.push(line(theme, i, item, i == selected)))
            .into()
    };
    let menu = column![
        header(theme, head),
        widgets::hairline(tk::LINE_2),
        container(body).padding(Padding::from([6, 0])),
        widgets::hairline(tk::LINE_2),
        foot(theme, dict),
    ];
    let card = container(menu).width(Length::Fill).padding(Padding::from([8, 10])).style(|_| {
        container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::BG_2, 0.97))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        }
    });
    measure::hit(card)
}

fn say<'a>(
    theme: Theme,
    content: impl text::IntoFragment<'a>,
    size: Fs,
    color: iced::Color,
) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// O título e a tecla que abre o menu.
fn header<'a>(theme: Theme, head: Head) -> Element<'a, Message> {
    let title = text(tk::spaced(&widgets::ellipsis(&head.title, 24).to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Sm))
        .color(tk::COPPER_2)
        .wrapping(text::Wrapping::None);
    let mut line = row![
        widgets::glyph(theme, head.icon, 17.0, tk::COPPER_2),
        container(title).width(Length::Fill).clip(true),
    ]
    .spacing(10)
    .align_y(iced::Alignment::Center);
    if !head.key.is_empty() {
        line = line.push(widgets::chip(theme, head.key));
    }
    line.padding(Padding { top: 2.0, right: 8.0, bottom: 8.0, left: 8.0 }).into()
}

/// Quantas letras do nome cabem ao lado de uma nota deste tamanho. O iced só sabe cortar no meio da letra,
/// então quem põe as reticências é a conta: o espaço da linha, e a largura média de uma letra.
fn name_room(theme: Theme, item: &Line, note: &str) -> usize {
    const LINE: f32 = 268.0;
    let letter = |size: Fs| theme.fs(size) * 0.47;
    // Sem o desenho sobra o lugar dele; a letra de largura fixa é mais larga.
    let line = LINE + if item.icon.is_none() { 32.0 } else { 0.0 };
    let left = line - note.chars().count() as f32 * letter(Fs::Sm);
    let wide = if item.code { theme.fs(Fs::Md) * 0.62 } else { letter(Fs::Lg) };
    (left / wide).max(8.0) as usize
}

/// Uma linha: o número, o desenho, o nome e a nota.
fn line<'a>(theme: Theme, i: usize, item: Line, on: bool) -> Element<'a, Message> {
    let (ink, mark) = if on { (tk::FORGE_TEXT, tk::COPPER_2) } else { (tk::TEXT_2, tk::COPPER) };
    let number = container(text(i + 1).font(tk::body_font()).size(theme.fs(Fs::Md)).color(ink))
        .width(Length::Fixed(32.0))
        .height(Length::Fixed(32.0))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(move |_| container::Style {
            background: Some(if on {
                tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM)
            } else {
                Background::Color(tk::PANEL_2)
            }),
            border: Border {
                color: if on { tk::COPPER } else { tk::LINE },
                width: 1.0,
                radius: Radius::new(tk::RADIUS_SM),
            },
            ..Default::default()
        });
    // O nome fica com o espaço que sobrar, numa linha só; a nota é o que se corta primeiro.
    let note = widgets::ellipsis(&item.note, 16);
    let (font, size) =
        if item.code { (tk::code_font(), Fs::Md) } else { (tk::body_font(), Fs::Lg) };
    let name = container(
        text(widgets::ellipsis(&item.name, name_room(theme, &item, &note)))
            .font(font)
            .size(theme.fs(size))
            .color(if on { tk::TITLE } else { tk::TEXT })
            .wrapping(text::Wrapping::None),
    )
    .width(Length::Fill)
    .clip(true);
    let mut face = row![number].spacing(12).align_y(iced::Alignment::Center);
    if let Some(icon) = item.icon {
        face = face.push(widgets::glyph(theme, icon, 20.0, mark));
    }
    face = face.push(name);
    if !note.is_empty() {
        face = face.push(say(theme, note, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
    }
    if item.more {
        face = face.push(widgets::glyph(theme, Icon::ChevronRight, 16.0, tk::MUTED));
    }
    let pressable = button(face)
        .width(Length::Fill)
        .padding(Padding::from([7, 10]))
        .on_press(Message::Run(i))
        .style(move |_, status| {
            let touch = widgets::Touch::of(status);
            button::Style {
                background: if on {
                    Some(tk::here())
                } else {
                    Some(Background::Color(widgets::veil(touch, 0.03)))
                },
                border: Border {
                    color: if on { tk::COPPER_DIM } else { iced::Color::TRANSPARENT },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        });
    mouse_area(pressable).on_enter(Message::Hover(i)).into()
}

/// Como escolher e como fechar.
fn foot<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let hint = |key: &str| say(theme, dict.t(key), Fs::Sm, tk::MUTED);
    container(row![hint("macros.hintSelect"), hint("macros.hintClose")].spacing(22))
        .width(Length::Fill)
        .align_x(iced::alignment::Horizontal::Center)
        .padding(Padding { top: 8.0, bottom: 2.0, ..Padding::ZERO })
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    const NONE: Modifiers = Modifiers::empty();
    const OTHER: keyboard::Key = keyboard::Key::Unidentified;

    #[test]
    fn so_as_teclas_do_menu_sao_olhadas() {
        let code = |code| Key::of(&OTHER, Physical::Code(code), NONE);
        assert_eq!(code(Code::Digit1), Some(Key::Digit(1)));
        assert_eq!(code(Code::Numpad9), Some(Key::Digit(9)));
        let named = |named| Key::of(&keyboard::Key::Named(named), Physical::Code(Code::F1), NONE);
        assert_eq!(named(Named::Escape), Some(Key::Escape));
        assert_eq!(named(Named::ArrowDown), Some(Key::Down));
        // Letra, zero, espaço: nada disso interessa.
        for nada in [Code::KeyA, Code::Digit0, Code::Numpad0, Code::Space, Code::KeyW, Code::Tab] {
            assert_eq!(code(nada), None, "{nada:?}");
        }
        // Com Ctrl, Alt ou Super é outro atalho.
        for with in [Modifiers::CTRL, Modifiers::ALT, Modifiers::LOGO] {
            assert_eq!(Key::of(&OTHER, Physical::Code(Code::Digit1), with), None);
            assert_eq!(
                Key::of(&keyboard::Key::Named(Named::Escape), Physical::Code(Code::Escape), with),
                None
            );
        }
    }

    /// Num teclado francês a fileira de cima escreve `&é"` sem o Shift: o que vale é a tecla física.
    #[test]
    fn o_numero_vale_em_qualquer_teclado() {
        let key = keyboard::Key::Character("&".into());
        assert_eq!(Key::of(&key, Physical::Code(Code::Digit1), NONE), Some(Key::Digit(1)));
    }

    #[test]
    fn cada_tecla_faz_o_que_promete() {
        assert_eq!(Key::Digit(3).act(0, 6), Act::Run(2));
        assert_eq!(Key::Digit(7).act(0, 6), Act::Nothing, "não há a sétima");
        assert_eq!(Key::Enter.act(4, 6), Act::Run(4));
        assert_eq!(Key::Enter.act(9, 6), Act::Nothing);
        assert_eq!(Key::Down.act(5, 6), Act::Select(0), "dá a volta");
        assert_eq!(Key::Up.act(0, 6), Act::Select(5));
        assert_eq!(Key::Escape.act(0, 6), Act::Close);
        // Menu vazio não escolhe nada e não entra em pânico.
        for key in [Key::Digit(1), Key::Up, Key::Down, Key::Enter] {
            assert_eq!(key.act(0, 0), Act::Nothing);
        }
        // Segurar o número não manda duas vezes.
        assert!(!Key::Digit(1).repeats() && !Key::Enter.repeats() && !Key::Escape.repeats());
        assert!(Key::Up.repeats() && Key::Down.repeats());
    }

    #[test]
    fn o_menu_tem_todo_o_texto_nos_dois_idiomas() {
        for lang in gde_core::UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["macros.hintSelect", "macros.hintClose"] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// Sem linha nenhuma o menu explica por quê, em vez de aparecer vazio.
    #[test]
    fn o_menu_vazio_se_explica() {
        use crate::overlays::headless;
        let vazio = |lines| {
            let head = Head { icon: Icon::Chat, title: "x".into(), key: String::new() };
            let dict = Dictionary::new(gde_core::UiLang::PtBr);
            let menu = view(Theme::for_width(400.0), dict, head, lines, 0, "quick.empty");
            headless::measured(menu, 400.0)
        };
        let report = vazio(Vec::new());
        assert!(report.height > 100.0, "{report:?}");
        assert_eq!(report.hits.len(), 1, "e continua segurando o clique");
    }
}
