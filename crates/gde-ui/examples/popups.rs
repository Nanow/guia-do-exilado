//! Desenha o popup de item, a análise de waystone e os menus de macros e de RegEx em PNG, **sem abrir
//! janela**: é o desenho de verdade, em software, no tamanho que teria na tela.
//!
//! ```bash
//! cargo run -p gde-ui --example popups -- /tmp/popups              # todos, em 1080p e 1440p, nos dois idiomas
//! cargo run -p gde-ui --example popups -- /tmp/popups item.txt     # um item copiado do jogo
//! ```

use std::path::{Path, PathBuf};

use iced::{Element, Size};

use gde_core::config::{AppConfig, GameNames};
use gde_core::item::card::{CopiedItem, ItemCard, ItemLink};
use gde_core::macros::menu_rows;
use gde_core::regex_tools::library::{SearchIcon, REGEX_LIBRARY};
use gde_core::regex_tools::saved::QuickItem;
use gde_core::overlay::{Point, Screen};
use gde_core::{Dictionary, GameData, UiLang};
use gde_ui::motion::Pace;
use gde_ui::overlays::{headless, item, macros, quick, BuildTiles, ItemFrame, MacroFrame, MenuFrame, PopupFrame, RegexFrame, Spot};
use gde_ui::theme::{self as tk, Theme};

const WAYSTONE: &str = include_str!("../../gde-core/tests/itens/waystone-t15-barren-frontier.txt");
const WAYSTONE_CTRL_C: &str = include_str!("../../gde-core/tests/itens/waystone-t13-putrid-navigation.txt");
const ARMADURA: &str = include_str!("../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");

fn main() {
    let mut args = std::env::args().skip(1);
    let dir = args.next().map_or_else(|| std::env::temp_dir().join("popups"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados embutidos abrem");
    let only = args.next().map(|file| std::fs::read_to_string(file).expect("o item"));

    for screen in [Screen::new(1920, 1080), Screen::new(2560, 1440)] {
        for lang in UiLang::ALL {
            let cfg = gde_core::config::prepare(None, lang).config;
            let names = if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En };
            let spot =
                Spot { monitor: String::new(), screen, scale: 1.0, cursor: Point { x: 100, y: 100 } };
            let shot = Shot { dir: &dir, lang, spot: &spot };

            let card = |raw: &str, cfg: &AppConfig, expanded: bool| {
                CopiedItem::read(raw, &data).expect("um item").card(cfg, data.view(lang, names), expanded)
            };
            if let Some(raw) = &only {
                shot.item("item", card(raw, &cfg, false), false);
                shot.item("item-aberto", card(raw, &cfg, true), false);
                continue;
            }

            shot.item("botoes", card(ARMADURA, &cfg, false), false);
            shot.item("botoes-sem-wiki", ItemCard::Links(vec![ItemLink::Mods, ItemLink::Craft]), true);

            // As quatro categorias, mudando a nota dos modificadores como o jogador faria.
            let ItemCard::Waystone(plain) = card(WAYSTONE, &cfg, false) else { panic!("waystone") };
            let rated = |ranks: &[i64]| {
                let mut cfg = cfg.clone();
                for (hit, rank) in plain.rest.iter().zip(ranks) {
                    cfg.map_info.ranks.insert(hit.id.clone(), *rank);
                }
                cfg
            };
            shot.item("waystone-bom", card(WAYSTONE, &cfg, false), false);
            shot.item("waystone-baixo", card(WAYSTONE, &rated(&[2, 2, 2]), false), false);
            shot.item("waystone-medio", card(WAYSTONE, &rated(&[3, 3, 1]), false), true);
            shot.item("waystone-alto", card(WAYSTONE, &rated(&[4, 4, 3, 2, 1]), false), false);
            shot.item("waystone-aberto", card(WAYSTONE, &rated(&[4, 3, 2, 1]), true), false);
            shot.item("waystone-ctrl-c", card(WAYSTONE_CTRL_C, &cfg, false), false);

            let mut menu = MacroFrame {
                serial: 1,
                rows: menu_rows(&cfg.macros),
                key: cfg.hotkeys.macro_menu.clone(),
                lang,
                motion: Default::default(),
                spot: spot.clone(),
            };
            shot.menu("macros", &menu, 1);
            let mut long = menu.rows[0].clone();
            long.label = "Um nome comprido demais para caber numa linha só do menu".into();
            long.command = "/global 820 procurando grupo".into();
            menu.rows.resize(9, long);
            shot.menu("macros-cheio", &menu, 7);

            // O menu de RegEx: as buscas prontas da biblioteca, mais uma do jogador com três variações.
            let mut items: Vec<QuickItem> = REGEX_LIBRARY
                .iter()
                .take(4)
                .map(|entry| QuickItem {
                    id: entry.id.into(),
                    name: entry.name(names).into(),
                    icon: entry.icon,
                    variants: vec![entry.id.into()],
                })
                .collect();
            items.insert(
                0,
                QuickItem {
                    id: "exemplo".into(),
                    name: if lang == UiLang::PtBr { "Equipamento da campanha" } else { "Campaign gear" }.into(),
                    icon: SearchIcon::Bookmark,
                    variants: vec![
                        "\"s: boo\" \"movement speed\"".into(),
                        "\"(fire|cold|lightning) res|all elemental res\"".into(),
                        "\"to maximum life\"".into(),
                    ],
                },
            );
            let regex = RegexFrame {
                serial: 1,
                items,
                first: 0,
                key: cfg.hotkeys.regex_menu.clone(),
                lang,
                motion: Default::default(),
                spot: spot.clone(),
            };
            shot.regex("regex", &regex, None, 0);
            shot.regex("regex-variacoes", &regex, Some(0), 1);
        }
    }
    println!("capturas em {}", dir.display());
}

struct Shot<'a> {
    dir: &'a Path,
    lang: UiLang,
    spot: &'a Spot,
}

impl Shot<'_> {
    fn item(&self, name: &str, card: ItemCard, clicks_blocked: bool) {
        let frame = ItemFrame {
            serial: 1,
            card,
            lang: self.lang,
            names: Default::default(),
            motion: Default::default(),
            spot: self.spot.clone(),
            clicks_blocked,
            // Os botões "Na sua build" (C4), com o atalho de fábrica do comparador vazio.
            build: Some(BuildTiles { key: String::new() }),
        };
        let draw = |theme| item::view(theme, Dictionary::new(self.lang), Pace::STILL, &frame);
        self.save(name, &frame, draw);
    }

    fn menu(&self, name: &str, frame: &MacroFrame, selected: usize) {
        let menu = MenuFrame::Macros(frame.clone());
        self.save(name, &menu, |theme| macros::view(theme, Dictionary::new(self.lang), frame, selected));
    }

    fn regex(&self, name: &str, frame: &RegexFrame, open: Option<usize>, selected: usize) {
        let menu = MenuFrame::Regex(frame.clone());
        self.save(name, &menu, |theme| quick::view(theme, Dictionary::new(self.lang), frame, open, selected));
    }

    fn save<'f, F: PopupFrame, M: 'static>(
        &self,
        name: &str,
        frame: &F,
        draw: impl Fn(Theme) -> Element<'f, M>,
    ) {
        let zoom = frame.zoom() as f32;
        let width = frame.kind().width(self.spot.screen, self.spot.scale) as f32 / zoom;
        let theme = Theme::for_width(width).at(zoom);
        let height = headless::measured(draw(theme), width).pixels(frame.zoom()) as f32 / zoom;
        let (w, h, pixels) = headless::picture(draw(theme), Size::new(width, height), zoom, tk::BG);
        let file =
            self.dir.join(format!("{name}-{}-{}p.png", self.lang.tag(), self.spot.screen.height));
        match image::RgbaImage::from_raw(w, h, pixels) {
            Some(image) => image.save(&file).expect("o PNG"),
            None => println!("{name}: os bytes não formaram imagem"),
        }
        println!("{name} {} {}p: {w}x{h}", self.lang.tag(), self.spot.screen.height);
    }
}
