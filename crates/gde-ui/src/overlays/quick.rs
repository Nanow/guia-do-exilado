//! O menu rápido de regex — porte de `quick-regex.component.ts`.
//!
//! Mostra as buscas favoritas. A que tem mais de uma variação abre outra lista com elas, no mesmo menu: essa
//! troca é do processo dos overlays, que não precisa perguntar nada ao app.

use iced::Element;

use gde_core::regex_tools::library::SearchIcon;
use gde_core::regex_tools::saved::QuickItem;
use gde_core::Dictionary;

use crate::overlays::menu::{self, Head, Line, Message};
use crate::overlays::RegexFrame;
use crate::theme::Theme;
use crate::widgets::Icon;

/// O desenho de uma busca.
pub const fn icon(icon: SearchIcon) -> Icon {
    match icon {
        SearchIcon::Steps => Icon::Steps,
        SearchIcon::Shield => Icon::Shield,
        SearchIcon::Heart => Icon::Heart,
        SearchIcon::Drop => Icon::Drop,
        SearchIcon::Gem => Icon::Gem,
        SearchIcon::Spark => Icon::Spark,
        SearchIcon::Sword => Icon::Sword,
        SearchIcon::Flame => Icon::Flame,
        SearchIcon::Bolt => Icon::Bolt,
        SearchIcon::Bookmark => Icon::Bookmark,
    }
}

/// O que escolher uma linha faz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Nothing,
    /// Abre as variações desta busca.
    Open(usize),
    /// Usa esta busca.
    Pick { id: String, variant: usize },
}

/// Quantas linhas o menu tem agora. `open` é a busca cujas variações estão à vista.
pub fn rows(items: &[QuickItem], open: Option<usize>) -> usize {
    match open.and_then(|open| items.get(open)) {
        Some(item) => item.variants.len().min(menu::MAX_LINES),
        None => items.len().min(menu::MAX_LINES),
    }
}

/// O jogador escolheu esta linha.
pub fn choose(items: &[QuickItem], open: Option<usize>, row: usize) -> Choice {
    if row >= rows(items, open) {
        return Choice::Nothing;
    }
    match open.and_then(|open| items.get(open)) {
        Some(item) => Choice::Pick { id: item.id.clone(), variant: row },
        None => match &items[row] {
            item if item.variants.len() > 1 => Choice::Open(row),
            item => Choice::Pick { id: item.id.clone(), variant: 0 },
        },
    }
}

pub fn view<'a>(
    theme: Theme,
    dict: Dictionary,
    frame: &RegexFrame,
    open: Option<usize>,
    selected: usize,
) -> Element<'a, Message> {
    let opened = open.and_then(|open| frame.items.get(open));
    // Aberta uma busca, o título é o nome dela, e "RegEx favoritos ›" fica em cima, como o caminho de volta.
    let head = match opened {
        Some(item) => Head {
            icon: Icon::StarFull,
            title: item.name.clone(),
            trail: Some(dict.t("quick.titleCompact")),
            key: frame.key.clone(),
        },
        None => Head { icon: Icon::StarFull, title: dict.t("quick.titleCompact"), trail: None, key: frame.key.clone() },
    };
    let lines = match opened {
        Some(item) => item
            .variants
            .iter()
            .map(|variant| Line {
                icon: None,
                name: variant.clone(),
                code: true,
                note: String::new(),
                more: false,
            })
            .collect(),
        None => frame
            .items
            .iter()
            .map(|item| Line {
                icon: Some(icon(item.icon)),
                name: item.name.clone(),
                code: false,
                note: String::new(),
                more: item.variants.len() > 1,
            })
            .collect(),
    };
    menu::view(theme, dict, head, lines, selected, "quick.empty")
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::overlay::{Overlay, Point, Screen};
    use gde_core::UiLang;

    use crate::overlays::{headless, Spot};

    fn item(id: &str, variants: usize) -> QuickItem {
        QuickItem {
            id: id.into(),
            name: format!("busca {id}"),
            icon: SearchIcon::Steps,
            variants: (0..variants).map(|n| format!("\"v{n}\"")).collect(),
        }
    }

    fn frame(items: Vec<QuickItem>) -> RegexFrame {
        RegexFrame {
            serial: 1,
            items,
            first: 0,
            key: "F6".into(),
            lang: UiLang::PtBr,
            motion: Default::default(),
            spot: Spot {
                monitor: String::new(),
                screen: Screen::new(2560, 1440),
                scale: 1.0,
                cursor: Point { x: 100, y: 100 },
            },
        }
    }

    fn escolhe(itens: &[QuickItem], aberto: Option<usize>, linha: usize) -> Choice {
        choose(itens, aberto, linha)
    }

    /// Quantos pixels da tela vale uma unidade, na tela destes testes.
    fn zoom() -> f64 {
        Overlay::RegexMenu.zoom(Screen::new(2560, 1440), 1.0)
    }

    #[test]
    fn a_busca_de_uma_variacao_vai_direto_e_a_de_varias_abre_a_lista() {
        let itens = [item("a", 1), item("b", 3)];
        assert_eq!(escolhe(&itens, None, 0), Choice::Pick { id: "a".into(), variant: 0 });
        assert_eq!(escolhe(&itens, None, 1), Choice::Open(1));
        assert_eq!(rows(&itens, Some(1)), 3);
        assert_eq!(escolhe(&itens, Some(1), 2), Choice::Pick { id: "b".into(), variant: 2 });
        // Linha que não existe, nem na lista nem nas variações, não faz nada.
        assert_eq!(escolhe(&itens, None, 2), Choice::Nothing);
        assert_eq!(escolhe(&itens, Some(1), 3), Choice::Nothing);
        assert_eq!(escolhe(&[], None, 0), Choice::Nothing);
    }

    /// Uma busca com dez variações mostra as nove que têm tecla, e a décima não é escolhida sem aparecer.
    #[test]
    fn so_ha_tecla_para_nove() {
        let itens = [item("a", 10)];
        assert_eq!(rows(&itens, Some(0)), 9);
        assert_eq!(escolhe(&itens, Some(0), 9), Choice::Nothing);
    }

    #[test]
    fn o_menu_desenha_aberto_fechado_e_vazio() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            assert!(dict.has("quick.titleCompact") && dict.has("quick.empty"));
            let cheio = frame((0..9).map(|n| item(&n.to_string(), 9)).collect());
            let width = (f64::from(Overlay::RegexMenu.width(cheio.spot.screen, 1.0)) / zoom()) as f32;
            let theme = Theme::for_width(width);
            for (f, aberto) in [(&cheio, None), (&cheio, Some(3)), (&frame(Vec::new()), None)] {
                let report = headless::measured(view(theme, dict, f, aberto, 0), width);
                assert_eq!(report.hits.len(), 1);
                assert!(report.pixels(zoom()) < 1440 - 20);
            }
        }
    }
}
