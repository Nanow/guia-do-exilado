//! Desenha a janela de checagem de preço e a prévia do anúncio em PNG, **sem abrir janela e sem rede**: o estado
//! de verdade (`gde_ui::price`), alimentado por um site de mentira, e o desenho de verdade, em software.
//!
//! ```bash
//! cargo run -p gde-ui --example preco -- /tmp/preco
//! ```

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use iced::{Element, Size};
use serde_json::{json, Value};

use gde_core::config::AppConfig;
use gde_core::data::ReverseNames;
use gde_core::overlay::{Overlay, Point, Screen};
use gde_core::price::check::NumKey;
use gde_core::UiLang;
use gde_net::{
    ExchangeResult, Leagues, NetError, NetErrorKind, NinjaLine, NinjaPrices, NinjaUnique, NinjaUniques, SearchResult, TradeApi,
    TradeData,
};
use gde_ui::motion::Pace;
use gde_ui::overlays::price::{self, Dropdown, PriceCommand, PriceFrame, Target, TypeKey};
use gde_ui::overlays::{headless, PopupFrame, Spot};
use gde_ui::price::{run, Ask, Message, State};
use gde_ui::theme::{self as tk, Theme};

const ARMADURA: &str = include_str!("../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");
const MOEDA: &str = include_str!("../../gde-core/tests/itens/moeda-swift-alloy.txt");
const GEMA: &str = include_str!("../../gde-core/tests/itens/gema-herald-of-ice.txt");
const ELMO: &str = include_str!("../../gde-core/tests/itens/elmo-unico-ironride.txt");
const CINTO: &str = "Item Class: Belts\nRarity: Unique\nHeavy Belt\n--------\nItem Level: 82\n--------\nUnidentified\n";
const TABUA: &str = include_str!("../../gde-core/tests/itens/tablet-rara-voidtouched-invocation.txt");
const LANCA: &str = include_str!("../../gde-core/tests/itens/lanca-rara-rune-edge.txt");

/// O site de mentira.
struct Site {
    limite: bool,
    /// Preços longos (milhar, decimal), para ver se o número cabe na coluna.
    caros: bool,
    /// Os anúncios são de tábua: trazem as utilizações no implícito.
    tabua: bool,
}

impl TradeApi for Site {
    fn leagues(&self) -> Result<Leagues, NetError> {
        Ok(Leagues { list: Vec::new(), suggested: "Fate of the Vaal".into() })
    }
    fn data(&self) -> Result<Arc<TradeData>, NetError> {
        Ok(Arc::new(TradeData {
            stats: json!([{ "id": "explicit", "entries": [
                { "id": "explicit.life", "text": "+# to maximum Life", "type": "explicit" },
                { "id": "explicit.es", "text": "+# to maximum Energy Shield", "type": "explicit" },
                { "id": "explicit.esinc", "text": "#% increased Energy Shield", "type": "explicit" },
                { "id": "explicit.lifeinc", "text": "#% increased maximum Life", "type": "explicit" },
                { "id": "explicit.regen", "text": "# Life Regeneration per second", "type": "explicit" },
                { "id": "explicit.attrreq", "text": "#% reduced Attribute Requirements", "type": "explicit" },
                { "id": "explicit.stat_709508406", "text": "Adds # to # Fire Damage", "type": "explicit" },
                { "id": "explicit.stat_387439868", "text": "#% increased Elemental Damage with Attacks", "type": "explicit" },
                { "id": "explicit.stat_1940865751", "text": "Adds # to # Physical Damage", "type": "explicit" },
                { "id": "explicit.stat_587431675", "text": "#% increased Critical Hit Chance", "type": "explicit" },
                { "id": "explicit.stat_2375316951", "text": "#% increased Critical Hit Chance", "type": "explicit" },
                { "id": "explicit.stat_3261801346", "text": "# to Dexterity", "type": "explicit" },
                { "id": "explicit.stat_791928121", "text": "Causes #% increased Stun Buildup", "type": "explicit" }
            ]}, { "id": "implicit", "entries": [
                { "id": "implicit.stat_3552135623", "text": "Prevent +#% of Damage from Deflected Hits", "type": "implicit" },
                { "id": "implicit.rech", "text": "#% increased Energy Shield Recharge Rate", "type": "implicit" },
                { "id": "implicit.stat_3166002380", "text": "Adds Ritual Altars to a Map \n# use remaining", "type": "implicit" }
            ]}, { "id": "pseudo", "entries": [
                { "id": "pseudo.pseudo_number_of_uses_remaining", "text": "# uses remaining (Tablets)", "type": "pseudo" }
            ]}, { "id": "crafted", "entries": [
                { "id": "crafted.critred", "text": "Hits against you have #% reduced Critical Damage Bonus", "type": "crafted" }
            ]}, { "id": "desecrated", "entries": [
                { "id": "desecrated.esinc", "text": "#% increased Energy Shield", "type": "desecrated" },
                { "id": "desecrated.life", "text": "+# to maximum Life", "type": "desecrated" }
            ]}, { "id": "rune", "entries": [
                { "id": "rune.ward", "text": "+# to maximum Runic Ward", "type": "rune" },
                { "id": "rune.defences", "text": "#% increased Armour, Evasion and Energy Shield", "type": "rune" }
            ]}]),
            items: json!([{ "entries": [
                { "name": "Headhunter", "type": "Heavy Belt", "flags": { "unique": true } },
                { "name": "Waistgate", "type": "Heavy Belt", "flags": { "unique": true } },
                { "name": "Zerphi's Genesis", "type": "Heavy Belt", "flags": { "unique": true } }
            ]}]),
            statics: json!([{ "id": "Currency", "entries": [
                { "id": "exalted", "text": "Exalted Orb" },
                { "id": "divine", "text": "Divine Orb" },
                { "id": "chaos", "text": "Chaos Orb" },
                { "id": "swift-alloy", "text": "Swift Alloy" }
            ]}]),
        }))
    }
    fn stats_pt(&self) -> Result<Arc<TradeData>, NetError> {
        self.data()
    }
    fn search(&self, _: &str, _: &Value) -> Result<SearchResult, NetError> {
        if self.limite {
            return Err(NetError::retry_in(NetErrorKind::RateLimited, 42));
        }
        Ok(SearchResult { id: "Q1w2e3".into(), result: (0..14).map(|i| format!("id{i}")).collect(), total: 87, inexact: false, complexity: None })
    }
    fn fetch_listings(&self, ids: &[String], _: &str) -> Result<Vec<Value>, NetError> {
        Ok(ids
            .iter()
            .enumerate()
            .map(|(i, id)| {
                const CAROS: [(f64, &str); 7] =
                    [(1234.0, "exalted"), (12500.0, "exalted"), (88.8, "divine"), (0.25, "divine"), (99.5, "exalted"), (450.0, "exalted"), (2.75, "divine")];
                let (valor, moeda) = if self.caros {
                    CAROS[i % CAROS.len()]
                } else if i < 6 {
                    ((40 + i * 15) as f64, "exalted")
                } else {
                    ((1 + i / 4) as f64, "divine")
                };
                let tabua = json!({
                    "name": "Godless Summons", "typeLine": "Ritual Tablet", "frameType": 2, "ilvl": 79 + (i % 3),
                    "implicitMods": [{ "description": format!("Adds [ContainsRitual|Ritual Altars] to a Map \n{} uses remaining", 10 + i % 3) }],
                    "explicitMods": [
                        { "description": "10% increased [Rarity] of Items found in Map", "mods": [{ "tier": "P1" }] },
                        { "description": "Deferring Favours at [ContainsRitual|Ritual Altars] in Map costs 29% reduced Tribute", "mods": [{ "tier": "S1" }] }
                    ]
                });
                json!({
                    "id": id,
                    "listing": {
                        "indexed": format!("2026-12-0{}T{:02}:00:00Z", 1 + i % 2, 3 + i),
                        "price": { "amount": valor, "currency": moeda },
                        "fee": if i % 3 == 0 { json!(5) } else { Value::Null },
                        "account": { "name": format!("Exilado{i}"), "lastCharacterName": format!("Bruxa_{i}"),
                                     "online": if i % 4 == 3 { Value::Null } else if i % 5 == 0 { json!({ "status": "afk" }) } else { json!({}) } }
                    },
                    "item": if self.tabua { tabua } else { json!({
                        "name": "Pain Guardian", "typeLine": "Sacramental Robe", "frameType": 2, "ilvl": 79 + (i % 4),
                        "corrupted": i == 4,
                        "properties": [{ "name": "Energy Shield", "values": [["612", 1]], "displayMode": 0 }],
                        "requirements": [{ "name": "Level", "values": [["75", 0]] }, { "name": "[Intelligence|Int]", "values": [["84", 1]] }],
                        "implicitMods": ["20% increased Energy Shield Recharge Rate"],
                        "explicitMods": [
                            { "description": "+77 to maximum Energy Shield", "mods": [{ "tier": "P3" }] },
                            { "description": "+46 to maximum Life", "mods": [{ "tier": "P1" }] },
                            { "description": "+38% to [Resistances|Cold Resistance]", "mods": [{ "tier": "S2" }] }
                        ]
                    }) }
                })
            })
            .collect())
    }
    fn exchange(&self, _: &str, _: &Value) -> Result<ExchangeResult, NetError> {
        let oferta = |moeda: &str, paga: f64, leva: f64, estoque: u32| {
            json!({ "listing": {
                "indexed": "2026-12-02T10:00:00Z",
                "account": { "name": "Vendedor", "online": {} },
                "offers": [{ "exchange": { "currency": moeda, "amount": paga }, "item": { "amount": leva, "stock": estoque } }]
            }})
        };
        Ok(ExchangeResult {
            id: "Ex9".into(),
            total: 4,
            result: vec![oferta("exalted", 3.0, 1.0, 40), oferta("chaos", 1.0, 1.0, 12), oferta("divine", 1.0, 30.0, 300), oferta("exalted", 5.0, 2.0, 8)],
        })
    }
    fn ninja(&self, _: &str, _: &str) -> Result<Option<NinjaPrices>, NetError> {
        let linha = |nome: &str, valor: f64, variacao: f64| NinjaLine {
            name: nome.into(),
            value: valor,
            change: Some(variacao),
            details_id: nome.to_lowercase().replace(' ', "-"),
            spark: vec![Some(0.0), Some(2.0), Some(-1.0), Some(4.0), Some(5.5), Some(3.0), Some(variacao)],
            ..Default::default()
        };
        let mut lines = std::collections::BTreeMap::new();
        lines.insert("exalted".to_owned(), linha("Exalted Orb", 0.008, 1.0));
        lines.insert("chaos".to_owned(), linha("Chaos Orb", 0.04, -2.0));
        lines.insert("swift-alloy".to_owned(), linha("Swift Alloy", 0.03, 7.5));
        lines.insert("regal".to_owned(), linha("Regal Orb", 0.02, 0.0));
        lines.insert("vaal".to_owned(), linha("Vaal Orb", 0.05, 0.0));
        let mut rates = std::collections::BTreeMap::new();
        rates.insert("exalted".to_owned(), 125.0);
        rates.insert("chaos".to_owned(), 25.0);
        Ok(Some(NinjaPrices { rates, primary: "divine".into(), lines, fetched_at: 0 }))
    }
    fn ninja_uniques(&self, _: &str, _: &str) -> Result<Option<NinjaUniques>, NetError> {
        let unico = |nome: &str, base: &str, valor: f64, variacao: f64, anuncios: u64| NinjaUnique {
            name: nome.into(),
            base: base.into(),
            value: valor,
            change: Some(variacao),
            listings: Some(anuncios),
            details_id: format!("{nome}-{base}").to_lowercase().replace(' ', "-").replace('\'', ""),
            spark: vec![None, None, Some(0.0), Some(-6.0), Some(4.0), Some(9.5), Some(variacao)],
            ..Default::default()
        };
        let lines = vec![
            unico("Ironride", "Visored Helm", 0.35, 12.0, 340),
            unico("Headhunter", "Heavy Belt", 118.0, -4.5, 46),
            unico("Waistgate", "Heavy Belt", 0.02, 0.0, 900),
        ];
        Ok(Some(NinjaUniques { lines, fetched_at: 0 }))
    }
}

fn roda(state: &mut State, site: &Site, cfg: &AppConfig) {
    loop {
        let jobs = state.take_jobs();
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            let answer = run(job, site);
            state.update(answer, cfg);
        }
    }
}

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("preco"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let agora = gde_core::price::check::iso_ms("2026-12-02T12:00:00Z").unwrap_or_default();
    let dados = gde_core::GameData::load().expect("os dados embutidos abrem");
    for screen in [Screen::new(1920, 1080), Screen::new(2560, 1440)] {
        for lang in UiLang::ALL {
            let cfg = gde_core::config::prepare(None, lang).config;
            let spot = Spot { monitor: String::new(), screen, scale: 1.0, cursor: Point { x: screen.width - 300, y: 500 } };
            let shot = |name: &str, texto: &str, locked: bool, limite: bool, mexe: &[PriceCommand], cfg: &AppConfig| {
                let site = Site { limite, caros: name == "precos-longos", tabua: name.starts_with("tabua") };
                let mut state = State::default();
                let ask = Ask { text: texto.into(), locked, spot: spot.clone(), blocked: false };
                state.start(ask, cfg, &ReverseNames::default(), Instant::now());
                roda(&mut state, &site, cfg);
                for comando in mexe {
                    state.update(Message::Command(comando.clone()), cfg);
                }
                let frame = state.frame(cfg, &dados, agora).expect("à vista");
                save(&dir, name, &frame, |theme| price::view(theme, frame.dict(), Pace::STILL, &frame, true).map(|_| ()));
                frame
            };
            let frame = shot("raro", ARMADURA, false, false, &[], &cfg);
            let mut vendedor = cfg.clone();
            vendedor.price.show_seller = true;
            shot("raro-vendedor-travada", ARMADURA, true, false, &[PriceCommand::Drop(Dropdown::Listed)], &vendedor);
            // O campo do primeiro mínimo aberto, com um número digitado.
            let digita = [PriceCommand::Edit(Target::StatMin(0)), PriceCommand::Type(TypeKey::Digit(5))];
            shot("raro-digitando", ARMADURA, true, false, &digita, &cfg);
            // A quantidade de prefixos e de sufixos: um chip marcado, e o outro ligado pela roda no mínimo.
            let afixos = [
                PriceCommand::ToggleNum(NumKey::Prefixes),
                PriceCommand::Nudge(Target::NumMin(NumKey::Suffixes), -1),
            ];
            shot("raro-afixos", ARMADURA, true, false, &afixos, &cfg);
            shot("raro-mexido", ARMADURA, false, false, &[PriceCommand::ShowHidden, PriceCommand::ToggleStat(0), PriceCommand::Rarity], &cfg);
            shot("limite", ARMADURA, false, true, &[], &cfg);
            // O limite do site para a busca sem login: a lança cheia abre com três filtros desmarcados e o aviso;
            // com um filtro marcado a mais, a janela diz quantos desmarcar e o Pesquisar espera.
            shot("lanca-coube", LANCA, false, false, &[], &cfg);
            shot("lanca-filtro-a-mais", LANCA, false, false, &[PriceCommand::ToggleNum(NumKey::Ilvl), PriceCommand::NoMirrored], &cfg);
            shot("precos-longos", ARMADURA, false, false, &[], &cfg);
            shot("cambio", MOEDA, false, false, &[], &cfg);
            // Com o jogo em português: os nomes das moedas são os oficiais do PoE2DB.
            let mut jogo_pt = cfg.clone();
            jogo_pt.ui.game_names = gde_core::config::GameNames::Pt;
            shot("raro-jogo-pt", ARMADURA, false, false, &[PriceCommand::Drop(Dropdown::Currency)], &jogo_pt);
            shot("cambio-jogo-pt", MOEDA, false, false, &[], &jogo_pt);
            shot("gema", GEMA, false, false, &[PriceCommand::Collapse], &cfg);
            // A tábua: a base, as utilizações e só o que pesa no preço marcado; a coluna do nível vira a das utilizações.
            shot("tabua", TABUA, false, false, &[], &cfg);
            shot("tabua-jogo-pt", TABUA, true, false, &[], &jogo_pt);
            // O editor de runas fica nos filtros: no único, só no Ctrl+D (o Ctrl+Alt+D mostra o poe.ninja).
            shot("runas", ELMO, true, false, &[PriceCommand::AugToggle, PriceCommand::AugPick(2)], &cfg);
            // O único pelo poe.ninja: no Ctrl+Alt+D, o preço em destaque; no Ctrl+D, em cima dos filtros.
            shot("unico-ninja", ELMO, false, false, &[], &cfg);
            shot("unico-ninja-travada", ELMO, true, false, &[], &cfg);
            shot("unico-nao-identificado", CINTO, false, false, &[], &cfg);
            shot("unico-escolhido", CINTO, false, false, &[PriceCommand::PickUnique("Headhunter".into())], &jogo_pt);
            // A prévia do primeiro anúncio.
            if let Some(item) = frame.view.result.rows.first().and_then(|r| r.tip.as_ref()) {
                let zoom = frame.zoom() as f32;
                let width = (price::TIP_WIDTH as f32 * zoom).round() / zoom;
                let theme = Theme::for_width(width).at(zoom);
                let draw = || price::tip::<()>(theme, item);
                let height = headless::measured(draw(), width).pixels(f64::from(zoom)) as f32 / zoom;
                let (w, h, pixels) = headless::picture(draw(), Size::new(width, height), zoom, tk::BG);
                let file = dir.join(format!("previa-{}-{}p.png", lang.tag(), screen.height));
                if let Some(image) = image::RgbaImage::from_raw(w, h, pixels) {
                    image.save(&file).expect("o PNG");
                }
                println!("previa {} {}p: {w}x{h}", lang.tag(), screen.height);
            }
        }
    }
    // Carregando: sem rodar nada.
    let cfg = gde_core::config::prepare(None, UiLang::PtBr).config;
    let spot = Spot { monitor: String::new(), screen: Screen::new(1920, 1080), scale: 1.0, cursor: Point { x: 300, y: 500 } };
    let mut state = State::default();
    state.start(Ask { text: ARMADURA.into(), locked: false, spot, blocked: false }, &cfg, &ReverseNames::default(), Instant::now());
    let frame = state.frame(&cfg, &dados, agora).expect("à vista");
    save(&dir, "carregando", &frame, |theme| price::view(theme, frame.dict(), Pace::STILL, &frame, true).map(|_| ()));
    println!("capturas em {}", dir.display());
}

fn save<'f>(dir: &Path, name: &str, frame: &PriceFrame, draw: impl Fn(Theme) -> Element<'f, ()>) {
    let zoom = frame.zoom() as f32;
    let screen = frame.spot.screen;
    let width = Overlay::Price.width(screen, frame.spot.scale) as f32 / zoom;
    let theme = Theme::for_width(width).at(zoom);
    let height = headless::measured(draw(theme), width).pixels(frame.zoom()) as f32 / zoom;
    let (w, h, pixels) = headless::picture(draw(theme), Size::new(width, height), zoom, tk::BG);
    let file = dir.join(format!("{name}-{}-{}p.png", frame.lang.tag(), screen.height));
    match image::RgbaImage::from_raw(w, h, pixels) {
        Some(image) => image.save(&file).expect("o PNG"),
        None => println!("{name}: os bytes não formaram imagem"),
    }
    println!("{name} {} {}p: {w}x{h}", frame.lang.tag(), screen.height);
}
