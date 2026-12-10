//! Desenha a aba PoB2 inteira em PNG, **sem abrir janela, sem rede e sem o PoB2 de verdade**, nos dois idiomas: o
//! "Antes de começar" (sem o PoB2 e sem build), a faixa da build com a lista aberta, o Comparar vazio e com um
//! veredito (e o histórico), e o Buscar upgrade com a grade dos slots. O PoB2 é uma pasta de mentira, criada na pasta
//! temporária, com uma build de itens inventados; o veredito é calculado pelas regras do Guia, sem o PoB2.
//!
//! ```bash
//! cargo run -p gde-ui --example pob_aba -- /tmp/pob-aba
//! ```

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use iced::{Element, Size};

use gde_core::config::GameNames;
use gde_core::pob::{Comparison, ItemInfo, SlotChange, Stats};
use gde_core::pob::verdict as pob_verdict;
use gde_core::{Dictionary, GameData, UiLang};
use gde_ui::comparator::{latest_tested, Outcome};
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::pob::{self, compare, upgrade};
use gde_ui::theme::{self as tk, Theme};

/// Os números que o PoB2 grava na build (os mesmos que a faixa mostra).
const NUMEROS: &[(&str, f64)] = &[
    ("CombinedDPS", 48_210.0),
    ("TotalEHP", 31_840.0),
    ("Life", 2_104.0),
    ("EnergyShield", 3_960.0),
    ("Mana", 1_312.0),
    ("Spirit", 100.0),
    ("FireResist", 75.0),
    ("FireResistOverCap", 14.0),
    ("ColdResist", 75.0),
    ("ColdResistOverCap", 0.0),
    ("LightningResist", 68.0),
    ("LightningResistOverCap", 0.0),
    ("ChaosResist", 21.0),
    ("ChaosResistOverCap", 0.0),
];

/// Os itens da build: um por slot, com nomes inventados e bases do jogo (para as figuras).
const ITENS: &[(&str, &str, &str, &str)] = &[
    ("Weapon 1", "RARE", "Storm Song", "Attuned Wand"),
    ("Helmet", "RARE", "Gale Crown", "Twig Circlet"),
    ("Body Armour", "RARE", "Dusk Shell", "Grand Regalia"),
    ("Gloves", "RARE", "Doom Grip", "Stocky Mitts"),
    ("Boots", "RARE", "Grim Spur", "Braced Sabatons"),
    ("Amulet", "RARE", "Rune Locket", "Solar Amulet"),
    ("Ring 1", "MAGIC", "Precise Lazuli Ring of Absorption", ""),
    ("Ring 2", "RARE", "Woe Coil", "Ruby Ring"),
    ("Belt", "RARE", "Golem Cord", "Heavy Belt"),
];

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("pob-aba"), PathBuf::from);
    fs::create_dir_all(&dir).expect("a pasta das capturas");
    let mesa = std::env::temp_dir().join(format!("gde-pob-aba-{}", std::process::id()));
    let _ = fs::remove_dir_all(&mesa);
    let com_build = pob_falso(&mesa.join("com-build"), true);
    let sem_build = pob_falso(&mesa.join("sem-build"), false);
    let data = GameData::load().expect("os dados do jogo");
    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        config.price.league = "Fate of the Vaal".into();
        config.hotkeys.pob_compare = "F7".into();
        let scale = config.app_scale() as f32;
        let dict = Dictionary::new(lang).with_game(names);
        let draw = |state: &pob::State, name: &str, height: f32, config: &gde_core::config::AppConfig| {
            let units = Size::new(1320.0 / scale, height / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = pob::Scene { theme, dict, pace: Pace::POSED, config, closes_in: Some(4), data: &data };
            save(&dir, &format!("{name}-{}", lang.tag()), state.view(scene), units, scale);
        };

        // Antes de começar: sem o PoB2, e com o PoB2 mas sem build.
        draw(&pob::State::default(), "inicio-sem-pob", 900.0, &config);
        let mut sem = pob::State::default();
        sem.compare.scan(&sem_build.display().to_string());
        draw(&sem, "inicio-sem-build", 900.0, &config);

        // A build escolhida: o Comparar vazio, com a lista de builds aberta.
        let mut state = pob::State::default();
        state.compare.scan(&com_build.display().to_string());
        let _ = state.compare.update(compare::Message::Picker, &mut config.pob);
        draw(&state, "comparar-lista", 1300.0, &config);
        let _ = state.compare.update(compare::Message::Picker, &mut config.pob);

        // Três itens comparados: dois pelo jogo e um colado; o último fica no resultado.
        let agora = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        state.compare.show(Ok(resultado("Vile Loop", "Sapphire Ring", 47_100.0, 75.0)), Some(agora - 3_600_000));
        state.compare.show(Ok(resultado("Gloom Band", "Ruby Ring", 50_960.0, 60.0)), None);
        state.compare.show(Ok(resultado("Bitter Coil", "Lazuli Ring", 51_720.0, 75.0)), Some(agora));
        draw(&state, "comparar", 1500.0, &config);
        let mut sem_tecla = config.clone();
        sem_tecla.hotkeys.pob_compare.clear();
        draw(&state, "comparar-sem-tecla", 1500.0, &sem_tecla);

        // O Buscar upgrade: a grade dos slots, com o Anel 1 escolhido.
        state.show(pob::Sub::Upgrade);
        let _ = state.upgrade.update(upgrade::Message::Slot("Ring 1".into()), &config);
        draw(&state, "upgrade", 1100.0, &config);
    }
    let _ = fs::remove_dir_all(&mesa);
    println!("capturas em {}", dir.display());
}

/// Um PoB2 de mentira: o `Launch.lua`, a versão testada e, se pedido, três builds (a mais nova com os itens).
fn pob_falso(program: &Path, builds: bool) -> PathBuf {
    let pasta = program.join("userdata/Path of Building (PoE2)/Builds");
    fs::create_dir_all(&pasta).expect("a pasta das builds");
    fs::write(program.join("Launch.lua"), "-- PoB2").expect("o Launch.lua");
    fs::write(program.join("manifest.xml"), format!("<PoBVersion><Version number=\"{}\"/>", latest_tested())).expect("a versão");
    if builds {
        escrever(&pasta.join("Stormweaver Spark.xml"), &build_xml(), 40 * 60);
        escrever(&pasta.join("Leveling/Spark Act 3.xml"), "<PathOfBuilding2><Build className=\"Sorceress\" level=\"38\"/></PathOfBuilding2>", 3 * 86_400);
        escrever(&pasta.join("Chronomancer test.xml"), "<PathOfBuilding2><Build className=\"Sorceress\" level=\"71\"/></PathOfBuilding2>", 9 * 86_400);
    }
    program.to_path_buf()
}

fn escrever(path: &Path, texto: &str, idade: u64) {
    fs::create_dir_all(path.parent().expect("a pasta")).expect("a pasta");
    fs::write(path, texto).expect("a build");
    let quando = SystemTime::now() - Duration::from_secs(idade);
    fs::File::options().write(true).open(path).and_then(|f| f.set_modified(quando)).expect("a data da build");
}

fn build_xml() -> String {
    let mut xml = String::from(
        "<PathOfBuilding2><Build level=\"92\" className=\"Sorceress\" ascendClassName=\"Stormweaver\">",
    );
    for (stat, value) in NUMEROS {
        xml.push_str(&format!("<PlayerStat stat=\"{stat}\" value=\"{value}\"/>"));
    }
    xml.push_str("</Build><Items activeItemSet=\"1\">");
    for (index, (_, rarity, name, base)) in ITENS.iter().enumerate() {
        xml.push_str(&format!("<Item id=\"{}\">Rarity: {rarity}\n{name}\n{base}\n</Item>", index + 1));
    }
    xml.push_str("<ItemSet id=\"1\">");
    for (index, (slot, ..)) in ITENS.iter().enumerate() {
        xml.push_str(&format!("<Slot name=\"{slot}\" itemId=\"{}\"/>", index + 1));
    }
    xml.push_str("<Slot name=\"Weapon 2\" itemId=\"0\"/></ItemSet></Items></PathOfBuilding2>");
    xml
}

fn numeros(pares: &[(&str, f64)]) -> Stats {
    Stats { player: pares.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(), minion: BTreeMap::new() }
}

/// Um anel comparado nos dois slots de anel: `dps` e `raio` são os do Anel 2, o recomendado ou não.
fn resultado(nome: &str, base: &str, dps: f64, raio: f64) -> Outcome {
    let antes = numeros(NUMEROS);
    let depois = |muda: &[(&str, f64)]| {
        let mut stats = antes.clone();
        for (stat, value) in muda {
            stats.player.insert((*stat).to_owned(), *value);
        }
        stats
    };
    let comparison = Comparison {
        item: ItemInfo { name: nome.into(), base: base.into(), rarity: "RARE".into(), unread: 0 },
        before: antes.clone(),
        slots: vec![
            SlotChange {
                slot: "Ring 1".into(),
                replacing: Some("Precise Lazuli Ring of Absorption".into()),
                after: depois(&[("CombinedDPS", dps * 0.98), ("TotalEHP", 31_200.0), ("Life", 2_060.0)]),
            },
            SlotChange {
                slot: "Ring 2".into(),
                replacing: Some("Woe Coil".into()),
                after: depois(&[
                    ("CombinedDPS", dps),
                    ("TotalEHP", 32_410.0),
                    ("LightningResist", raio),
                    ("Mana", 1_388.0),
                    ("Life", 2_151.0),
                ]),
            },
        ],
    };
    let verdict = pob_verdict::judge(&comparison);
    Outcome {
        comparison,
        verdict,
        version: Some(latest_tested().into()),
        class: "Sorceress".into(),
        saved_ms: Some(0),
        build: PathBuf::from("Stormweaver Spark.xml"),
    }
}

fn save<M: 'static>(dir: &Path, name: &str, content: Element<'_, M>, units: Size, scale: f32) {
    let (w, h, pixels) = headless::picture(content, units, scale, tk::BG);
    let file = dir.join(format!("{name}.png"));
    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
    println!("{name}: {w}x{h}");
}
