//! O menu de macros de chat — porte de `macro-menu.component.ts`.
//!
//! O desenho e as teclas são do [`menu`]; aqui só se diz o que vai em cada linha. Quem manda a mensagem é o
//! app, e só com o jogo em foco.

use iced::Element;

use gde_core::macros::MacroIcon;
use gde_core::Dictionary;

use crate::overlays::menu::{self, Head, Line, Message};
use crate::overlays::MacroFrame;
use crate::theme::Theme;
use crate::widgets::Icon;

pub(crate) const fn icon(icon: MacroIcon) -> Icon {
    match icon {
        MacroIcon::House => Icon::House,
        MacroIcon::Logout => Icon::Logout,
        MacroIcon::BellOff => Icon::BellOff,
        MacroIcon::Moon => Icon::Moon,
        MacroIcon::Timer => Icon::Timer,
        MacroIcon::Skull => Icon::Skull,
        MacroIcon::Chat => Icon::Chat,
        MacroIcon::Star => Icon::Star,
        MacroIcon::Sword => Icon::Sword,
        MacroIcon::Heart => Icon::Heart,
        MacroIcon::Gem => Icon::Gem,
        MacroIcon::Compass => Icon::Compass,
    }
}

pub fn view<'a>(theme: Theme, dict: Dictionary, frame: &MacroFrame, selected: usize) -> Element<'a, Message> {
    let head = Head { icon: Icon::Chat, title: dict.t("macros.menuTitle"), trail: None, key: frame.key.clone() };
    let lines = frame
        .rows
        .iter()
        .map(|row| Line {
            icon: Some(icon(row.icon)),
            name: row.label.clone(),
            code: false,
            note: row.command.clone(),
            more: false,
        })
        .collect();
    menu::view(theme, dict, head, lines, selected, "macros.empty")
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::Macros;
    use gde_core::macros::menu_rows;
    use gde_core::overlay::{Overlay, Point, Screen};
    use gde_core::UiLang;

    use crate::overlays::headless;
    use crate::overlays::Spot;

    fn frame(lang: UiLang) -> MacroFrame {
        let cfg = gde_core::config::prepare(None, lang).config;
        MacroFrame {
            serial: 1,
            rows: menu_rows(&cfg.macros),
            key: "F3".into(),
            lang,
            motion: Default::default(),
            spot: Spot {
                monitor: String::new(),
                screen: Screen::new(2560, 1440),
                scale: 1.0,
                cursor: Point { x: 100, y: 100 },
            },
        }
    }

    /// Quantos pixels da tela vale uma unidade, na tela destes testes.
    fn zoom() -> f64 {
        Overlay::MacroMenu.zoom(Screen::new(2560, 1440), 1.0)
    }

    #[test]
    fn o_menu_tem_todo_o_texto_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in ["macros.menuTitle", "macros.empty"] {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    /// O clique no menu nunca cai no jogo, e cada linha pede a sua macro.
    #[test]
    fn o_menu_inteiro_recebe_o_mouse_e_cada_linha_pede_a_sua() {
        for lang in UiLang::ALL {
            let frame = frame(lang);
            let width = (Overlay::MacroMenu.width(frame.spot.screen, 1.0) as f64 / zoom()) as f32;
            let theme = Theme::for_width(width);
            let draw = || view(theme, Dictionary::new(lang), &frame, 0);
            let report = headless::measured(draw(), width);
            assert_eq!(report.hits.len(), 1);
            assert!((report.hits[0].width - width).abs() < 0.5, "{:?}", report.hits);
            assert!((report.hits[0].height - report.height).abs() < 0.5, "{:?}", report.hits);

            // Percorre o menu de cima a baixo: o que cada altura pede.
            let mut pedidos = Vec::new();
            let mut y = 1.0;
            while y < report.height {
                for pedido in headless::click(draw(), width, report.height, iced::Point::new(width / 2.0, y)) {
                    if matches!(pedido, Message::Run(_)) && pedidos.last() != Some(&pedido) {
                        pedidos.push(pedido);
                    }
                }
                y += 4.0;
            }
            assert_eq!(pedidos, (0..frame.rows.len()).map(Message::Run).collect::<Vec<_>>());
        }
    }

    /// Nove macros de nome comprido cabem na tela, e o nome não empurra o menu para os lados.
    #[test]
    fn nove_macros_compridas_cabem() {
        let longo = |n: usize| gde_core::config::ChatMacro {
            id: n.to_string(),
            label: "um nome de macro que o jogador escreveu sem economizar letras".into(),
            command: "/global 1234 um comando comprido demais".into(),
            ..Default::default()
        };
        let cheio = MacroFrame {
            rows: menu_rows(&Macros { items: (0..9).map(longo).collect(), ..Macros::default() }),
            ..frame(UiLang::PtBr)
        };
        let width = 400.0;
        let theme = Theme::for_width(width);
        let report = headless::measured(view(theme, Dictionary::new(UiLang::PtBr), &cheio, 8), width);
        let pixels = report.pixels(zoom());
        assert!(pixels < 1440 - 20, "{pixels} px num 1440p");
        assert!(report.hits.iter().all(|hit| hit.x >= 0.0 && hit.x + hit.width <= width + 0.01));
    }
}
