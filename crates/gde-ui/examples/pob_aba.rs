//! Desenha as subabas do PoB2 dentro da Minha build em PNG, **sem abrir janela, sem rede e sem o PoB2 de verdade**, nos dois idiomas: o
//! "Antes de começar" (sem o PoB2 e sem build) e a bancada: o Trocar de build e a lista das habilidades abertos, o Comparar
//! vazio, com um veredito (e o histórico) e com as diferenças, e o Buscar upgrade nos filtros, nos filtros avançados,
//! nos resultados e com modificadores exigidos (a lista do slot, os resultados e ninguém vendendo). O PoB2 é uma pasta de
//! mentira, criada na pasta temporária, com uma build de itens inventados; o veredito é calculado pelas regras do Guia,
//! sem o PoB2.
//!
//! ```bash
//! cargo run -p gde-ui --example pob_aba -- /tmp/pob-aba
//! ```

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use iced::{Element, Size};

use gde_core::config::GameNames;
use gde_core::pob::skills::SkillDps;
use gde_core::pob::trade::{ListingPrice, ListingSeller, TradeListing, TradeWeights};
use gde_core::pob::upgrade::{Candidate, PriceUnit};
use gde_core::pob::wanted::{catalog, Asked, SlotMod, Want};
use gde_core::pob::{Comparison, ItemInfo, SlotChange, Stats};
use gde_core::price::check::{CurrencyValues, Presence};
use gde_core::pob::verdict as pob_verdict;
use gde_core::{Dictionary, GameData, UiLang};
use gde_ui::comparator::{latest_tested, Outcome};
use gde_ui::motion::Pace;
use gde_ui::follow_desk::FollowDesk;
use gde_ui::overlays::headless;
use gde_ui::screens::mine;
use gde_ui::screens::pob::{self, compare, upgrade};
use gde_ui::theme::{self as tk, Theme};
use gde_ui::upgrade_search::{Dropped, Found};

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

/// A altura das capturas: a bancada ocupa a janela, sem rolar.
const ALTURA: f32 = 820.0;

/// O anel colado no "Testar um item", como o Ctrl+C do jogo.
const ANEL: &str = "Item Class: Rings\nRarity: Rare\nBitter Coil\nLazuli Ring\n--------\nRequirements:\nLevel: 60\n--------\nItem Level: 81\n--------\n+10% to maximum Mana (implicit)\n--------\nAdds 4 to 21 Lightning damage to Attacks\n+76 to maximum Mana\n+34% to Lightning Resistance\n+17% to Cold Resistance\n+11 to Intelligence";

/// Os itens da build: um por slot, com nomes inventados e bases do jogo (para as figuras). Os anéis, que o Comparar
/// mostra no lado "Sai", vêm com as linhas como o PoB2 grava (as marcas dele e a contagem dos implícitos).
const ITENS: &[(&str, &str, &str, &str, &str)] = &[
    ("Weapon 1", "RARE", "Storm Song", "Attuned Wand", ""),
    ("Weapon 1 Swap", "RARE", "Cinder Reach", "Voltaic Staff", ""),
    ("Helmet", "RARE", "Gale Crown", "Twig Circlet", ""),
    ("Body Armour", "RARE", "Dusk Shell", "Grand Regalia", ""),
    ("Gloves", "RARE", "Doom Grip", "Stocky Mitts", ""),
    (
        "Boots",
        "RARE",
        "Grim Spur",
        "Braced Sabatons",
        "Item Level: 80\nSockets: S\nRune: None\nImplicits: 0\n25% increased Movement Speed\n+64 to maximum Life\n+31% to Fire Resistance\n+12 to Strength",
    ),
    ("Amulet", "RARE", "Rune Locket", "Solar Amulet", ""),
    (
        "Ring 1",
        "MAGIC",
        "Precise Lazuli Ring of Absorption",
        "",
        "Item Level: 44\nImplicits: 1\n+10% to maximum Mana\n+81 to Accuracy Rating\nGain 6 Mana per enemy killed",
    ),
    (
        "Ring 2",
        "RARE",
        "Woe Coil",
        "Ruby Ring",
        "Item Level: 78\nLevelReq: 52\nImplicits: 1\n+22% to Fire Resistance\n+48 to maximum Life\n{crafted}+38% to Cold Resistance\n+14 to Dexterity\n+29% to Lightning Resistance",
    ),
    ("Belt", "RARE", "Golem Cord", "Heavy Belt", ""),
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
        // A build da pasta de mentira, seguida: a faixa e as contas são as dela.
        let mut desk = FollowDesk::open(&mesa.join(format!("guia-{}", lang.tag())), &data);
        let seguida = com_build.join("userdata/Path of Building (PoE2)/Builds/Stormweaver Spark.xml");
        config.follow.active_id = desk.import_file(&seguida, 1.0).expect("a build de mentira entra");
        let tela = std::cell::RefCell::new(mine::State::default());
        let draw = |state: &pob::State, name: &str, height: f32, config: &gde_core::config::AppConfig| {
            let units = Size::new(1320.0 / scale, height / scale);
            let theme = Theme::for_width(units.width).at(scale);
            let scene = mine::Scene {
                theme,
                dict,
                pace: Pace::POSED,
                config,
                desk: &desk,
                pob: state,
                sub: Some(state.sub()),
                closes_in: Some(4),
                level: Some(88),
                art: None,
                data: &data,
                catalog: false,
            };
            let tela = tela.borrow();
            save(&dir, &format!("{name}-{}", lang.tag()), tela.view(scene), units, scale);
        };

        // Antes de começar: sem o PoB2, e com o PoB2 mas sem build.
        draw(&pob::State::default(), "inicio-sem-pob", 900.0, &config);
        let mut sem = pob::State::default();
        sem.compare.scan(&sem_build.display().to_string());
        draw(&sem, "inicio-sem-build", 900.0, &config);

        // A build seguida: o Comparar vazio, e com o Trocar de build aberto.
        let mut state = pob::State::default();
        state.compare.scan(&com_build.display().to_string());
        state.set_basis(compare::Basis::Own { path: seguida.clone(), name: "Stormweaver Spark".into() }, &config);
        draw(&state, "comparar-vazio", ALTURA, &config);
        tela.borrow_mut().update(mine::Message::Choose);
        draw(&state, "comparar-trocar", ALTURA, &config);
        tela.borrow_mut().close_popovers();

        // "Testar outro item aqui", nas Etapas: o slot espera o próximo item.
        state.test_slot("Ring 2");
        draw(&state, "comparar-slot", ALTURA, &config);
        let _ = state.compare.update(compare::Message::Unaim, &mut config.pob);

        // Sem build seguida: o item chegou pelo card do jogo.
        let mut sozinha = config.clone();
        sozinha.follow.active_id.clear();
        draw(&state, "comparar-sem-seguida", ALTURA, &sozinha);

        // A lista das habilidades, com o DPS de cada uma já calculado pelo PoB2 (aqui, inventado).
        let _ = state.compare.update(compare::Message::SkillMenu, &mut config.pob);
        let Some(compare::EngineJob::Skills { build, .. }) = state.compare.take_engine_jobs().into_iter().next() else {
            panic!("a lista pede o DPS de cada habilidade")
        };
        let dps = vec![
            SkillDps { index: 1, name: "Spark".into(), dps: Some(48_210.0), minion: false },
            SkillDps { index: 2, name: "Lightning Conduit".into(), dps: Some(21_430.0), minion: false },
            SkillDps { index: 3, name: "Frost Bomb".into(), dps: None, minion: false },
            SkillDps { index: 4, name: "Raise Zombie".into(), dps: Some(3_120.0), minion: true },
            SkillDps { index: 5, name: "Flame Wall".into(), dps: Some(0.0), minion: false },
        ];
        let _ = state.compare.update(compare::Message::SkillsLoaded(build, Ok(dps)), &mut config.pob);
        draw(&state, "habilidade", ALTURA, &config);
        let _ = state.compare.update(compare::Message::ClosePopover, &mut config.pob);

        // Três itens comparados: dois pelo jogo e um colado (com o texto); o último fica no meio.
        let agora = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let do_jogo = |nome: &str, base: &str, dps: f64, raio: f64| Outcome { text: copiado(nome, base), ..resultado(nome, base, dps, raio) };
        state.compare.show(Ok(do_jogo("Vile Loop", "Sapphire Ring", 47_100.0, 75.0)), Some(agora - 3_600_000));
        state.compare.show(Ok(do_jogo("Gloom Band", "Ruby Ring", 50_960.0, 60.0)), Some(agora - 600_000));
        let _ = state.compare.update(compare::Message::PasteRun, &mut config.pob);
        let _ = state.compare.update(compare::Message::Pasted(Some(ANEL.into())), &mut config.pob);
        state.compare.show(Ok(resultado("Bitter Coil", "Lazuli Ring", 51_720.0, 75.0)), None);
        draw(&state, "comparar", ALTURA, &config);
        let _ = state.compare.update(compare::Message::Pane(compare::Pane::Changes), &mut config.pob);
        draw(&state, "comparar-diferencas", ALTURA, &config);
        let _ = state.compare.update(compare::Message::Recall(1), &mut config.pob);
        let _ = state.compare.update(compare::Message::ShowText, &mut config.pob);
        let mut sem_tecla = config.clone();
        sem_tecla.hotkeys.pob_compare.clear();
        draw(&state, "comparar-sem-tecla", ALTURA, &sem_tecla);

        // O Buscar upgrade: os slots, com o Anel 1 escolhido; os filtros avançados; os resultados.
        state.show(pob::Sub::Upgrade);
        let _ = state.upgrade.update(upgrade::Message::Slot("Ring 1".into()), &mut config, Default::default());
        draw(&state, "upgrade", ALTURA, &config);
        let _ = state.upgrade.update(upgrade::Message::Advanced, &mut config, Default::default());
        draw(&state, "upgrade-avancado", ALTURA, &config);
        let _ = state.upgrade.update(upgrade::Message::Advanced, &mut config, Default::default());
        state.upgrade.finished(Ok(achados()));
        draw(&state, "upgrade-resultados", ALTURA, &config);

        // O que o item precisa ter: as botas com a lista de modificadores aberta, três exigidos, os anúncios que os têm e
        // ninguém vendendo. O preço, em Orbe do Caos.
        let botas = |key: &str| -> &'static SlotMod {
            catalog("Boots", None).iter().find(|spec| spec.key == key).expect("o modificador das botas")
        };
        let (ms, raridade) = (botas("#% increased movement speed"), botas("#% increased rarity of items found"));
        let gelo = botas("#% reduced freeze duration on you");
        for mensagem in [
            upgrade::Message::Slot("Boots".into()),
            upgrade::Message::Mods,
            upgrade::Message::Want(ms),
            upgrade::Message::WantMin(ms, 30.0),
            upgrade::Message::Want(raridade),
            upgrade::Message::MaxPrice("40".into()),
            upgrade::Message::Unit(upgrade::Choice::new(dict.t("pob.trade.unit.chaos"), PriceUnit::Chaos)),
        ] {
            let _ = state.update(pob::Message::Upgrade(mensagem), &mut config);
        }
        draw(&state, "upgrade-modificadores", ALTURA, &config);
        let _ = state.update(pob::Message::Upgrade(upgrade::Message::ModSearch("resist chaos".into())), &mut config);
        draw(&state, "upgrade-modificadores-procura", ALTURA, &config);
        let _ = state.update(pob::Message::Upgrade(upgrade::Message::Mods), &mut config);
        let _ = state.update(pob::Message::Upgrade(upgrade::Message::Want(gelo)), &mut config);
        draw(&state, "upgrade-exigir", ALTURA, &config);
        draw(&state, "upgrade-exigir-inteira", 1200.0, &config);
        let asked = |at_least: Option<usize>| Asked {
            mods: vec![Want { spec: ms, min: 30.0 }, Want { spec: raridade, min: 11.0 }, Want { spec: gelo, min: 36.0 }],
            at_least,
            ..Asked::default()
        };
        state.upgrade.finished(Ok(botas_achadas(asked(Some(2)))));
        draw(&state, "upgrade-exigidos", ALTURA, &config);
        let ninguem = Found { total: 0, fetched: 0, candidates: Vec::new(), adjusted: 2, ..botas_achadas(asked(None)) };
        state.upgrade.finished(Ok(ninguem));
        draw(&state, "upgrade-ninguem", ALTURA, &config);
        // O que o item não pode ter, os encaixes vazios, os espelhados e a corrupção.
        let (regen, mana) = (botas("# life regeneration per second"), botas("# to maximum mana"));
        for mensagem in [
            upgrade::Message::Edit,
            upgrade::Message::Want(gelo),
            upgrade::Message::Sockets(1),
            upgrade::Message::Block(regen),
            upgrade::Message::Block(mana),
            upgrade::Message::ModSearch(String::new()),
            upgrade::Message::Mods,
        ] {
            let _ = state.update(pob::Message::Upgrade(mensagem), &mut config);
        }
        draw(&state, "upgrade-proibir", ALTURA, &config);
        draw(&state, "upgrade-proibir-inteira", 1200.0, &config);
        for mensagem in [upgrade::Message::Advanced, upgrade::Message::NoMirrored(true), upgrade::Message::Corrupted(false)] {
            let _ = state.update(pob::Message::Upgrade(mensagem), &mut config);
        }
        draw(&state, "upgrade-filtros-avancados", 1200.0, &config);
        let pedido = |sockets: u32| Asked {
            mods: vec![Want { spec: ms, min: 30.0 }, Want { spec: raridade, min: 11.0 }],
            blocked: vec![regen, mana],
            sockets,
            no_mirrored: true,
            ..Asked::default()
        };
        let tirados = Dropped { sockets: 3, blocked: 1 };
        state.upgrade.finished(Ok(Found { dropped: tirados, ..botas_achadas(pedido(1)) }));
        draw(&state, "upgrade-proibidos", ALTURA, &config);
        let ninguem = Found { total: 3, fetched: 3, candidates: Vec::new(), dropped: Dropped { sockets: 3, blocked: 0 }, ..botas_achadas(pedido(2)) };
        state.upgrade.finished(Ok(ninguem));
        draw(&state, "upgrade-nenhum-serve", ALTURA, &config);
        // A mão vazia: sem item, não há lista.
        let _ = state.update(pob::Message::Upgrade(upgrade::Message::Slot("Weapon 2".into())), &mut config);
        draw(&state, "upgrade-mao-vazia", ALTURA, &config);
        // O segundo conjunto de armas; e, com a habilidade principal que só usa o segundo, o primeiro não serve.
        for mensagem in [upgrade::Message::Slot("Weapon 1".into()), upgrade::Message::WeaponSet(2)] {
            let _ = state.update(pob::Message::Upgrade(mensagem), &mut config);
        }
        draw(&state, "upgrade-conjunto", ALTURA, &config);
        let _ = state.update(pob::Message::Compare(compare::Message::PickSkill(Some(2))), &mut config);
        let _ = state.update(pob::Message::Upgrade(upgrade::Message::WeaponSet(1)), &mut config);
        draw(&state, "upgrade-conjunto-sem-uso", ALTURA, &config);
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
        "<PathOfBuilding2><Build level=\"92\" className=\"Sorceress\" ascendClassName=\"Stormweaver\" mainSocketGroup=\"1\">",
    );
    for (stat, value) in NUMEROS {
        xml.push_str(&format!("<PlayerStat stat=\"{stat}\" value=\"{value}\"/>"));
    }
    xml.push_str("</Build><Items activeItemSet=\"1\">");
    for (index, (_, rarity, name, base, lines)) in ITENS.iter().enumerate() {
        xml.push_str(&format!("<Item id=\"{}\">Rarity: {rarity}\n{name}\n{base}\n{lines}</Item>", index + 1));
    }
    xml.push_str("<ItemSet id=\"1\">");
    for (index, (slot, ..)) in ITENS.iter().enumerate() {
        xml.push_str(&format!("<Slot name=\"{slot}\" itemId=\"{}\"/>", index + 1));
    }
    xml.push_str("<Slot name=\"Weapon 2\" itemId=\"0\"/></ItemSet></Items>");
    // Os grupos de gemas: o primeiro é o principal gravado no PoB2; o terceiro está desligado.
    xml.push_str("<Skills activeSkillSet=\"1\"><SkillSet id=\"1\">");
    // O segundo só é usado com o segundo conjunto de armas.
    for (gem, on) in [("Spark", true), ("Lightning Conduit", true), ("Frost Bomb", false), ("Raise Zombie", true), ("Flame Wall", true)] {
        let id = gem.replace(' ', "");
        let first = gem != "Lightning Conduit";
        xml.push_str(&format!(
            "<Skill mainActiveSkill=\"1\" enabled=\"{on}\" set1=\"{first}\" set2=\"true\"><Gem nameSpec=\"{gem}\" gemId=\"Metadata/Items/Gems/SkillGem{id}\"/></Skill>"
        ));
    }
    xml.push_str("</SkillSet></Skills></PathOfBuilding2>");
    xml
}

/// Uma busca de upgrade para o Anel 1 que já voltou: cinco anúncios inventados, simulados pelas regras do Guia.
fn achados() -> Found {
    let anuncio = |nome: &str, base: &str, dps: f64, preco: f64, moeda: &str, presence: Presence| {
        let texto = format!(
            "Item Class: Rings\nRarity: Rare\n{nome}\n{base}\n--------\nItem Level: 79\n--------\n+71 to maximum Mana\n+31% to Lightning Resistance\n+12 to Intelligence"
        );
        let listing = TradeListing {
            id: nome.replace(' ', ""),
            item_text: texto,
            price: Some(ListingPrice { amount: preco, currency: moeda.into(), kind: "~price".into() }),
            seller: ListingSeller { account: "Exilado#1234".into(), character: "Exilado".into(), presence, instant: false },
            indexed: None,
            weight_sum: None,
            empty_sockets: 1,
        };
        let verdict = resultado(nome, base, dps, 75.0).verdict.slots.first().cloned();
        Candidate::new(listing, verdict, &CurrencyValues::default())
    };
    let candidates = vec![
        anuncio("Rune Loop", "Sapphire Ring", 53_900.0, 12.0, "exalted", Presence::Online),
        anuncio("Storm Band", "Lazuli Ring", 51_400.0, 1.0, "divine", Presence::Online),
        anuncio("Grim Circle", "Ruby Ring", 49_100.0, 35.0, "exalted", Presence::Afk),
        anuncio("Woe Knot", "Sapphire Ring", 47_900.0, 4.0, "exalted", Presence::Online),
        anuncio("Dread Coil", "Iron Ring", 44_300.0, 2.0, "exalted", Presence::Offline),
    ];
    Found {
        weights: TradeWeights {
            slot: "Ring 1".into(),
            category: "accessory.ring".into(),
            pob_category: "Ring".into(),
            item: None,
            temporary: false,
            stats: Vec::new(),
            min_weight: 0.0,
            mods: Vec::new(),
            query: None,
            attributes: Vec::new(),
        },
        league: "Fate of the Vaal".into(),
        body: serde_json::Value::Null,
        search_id: "exemplo".into(),
        total: 412,
        fetched: candidates.len(),
        candidates,
        pages: 2,
        stopped: false,
        net_error: None,
        motor_error: None,
        needs: Vec::new(),
        shrunk: false,
        adjusted: 0,
        asked: Asked::default(),
        dropped: Dropped::default(),
        coins: HashMap::new(),
    }
}

/// Uma busca de botas com modificadores exigidos que já voltou: quatro anúncios inventados, com tudo ou com parte do que
/// foi exigido.
fn botas_achadas(asked: Asked) -> Found {
    let anuncio = |nome: &str, dps: f64, preco: f64, linhas: &str| {
        let texto = format!("Item Class: Boots\nRarity: Rare\n{nome}\nWrapped Sandals\n--------\nEnergy Shield: 96\n--------\nItem Level: 81\n--------\n{linhas}");
        let listing = TradeListing {
            id: nome.replace(' ', ""),
            item_text: texto,
            price: Some(ListingPrice { amount: preco, currency: "chaos".into(), kind: "~price".into() }),
            seller: ListingSeller {
                account: "Exilado#1234".into(),
                character: "Exilado".into(),
                presence: Presence::Online,
                instant: true,
            },
            indexed: None,
            weight_sum: None,
            empty_sockets: 1,
        };
        let verdict = resultado(nome, "Wrapped Sandals", dps, 75.0).verdict.slots.first().cloned().map(|mut slot| {
            slot.slot = "Boots".into();
            slot.replacing = Some("Grim Spur, Braced Sabatons".into());
            slot
        });
        Candidate::new(listing, verdict, &CurrencyValues::default())
    };
    let candidates = vec![
        anuncio("Dusk Trail", 50_400.0, 18.0, "30% increased Movement Speed\n12% increased Rarity of Items found\n38% reduced Freeze Duration on you\n+58 to maximum Energy Shield"),
        anuncio("Gale Road", 49_600.0, 25.0, "35% increased Movement Speed (fractured)\n15% increased Rarity of Items found\n+41% to Cold Resistance"),
        anuncio("Rift Pace", 48_300.0, 9.0, "30% increased Movement Speed\n45% reduced Freeze Duration on you\n+92 to maximum Mana"),
        anuncio("Woe Stride", 46_900.0, 5.0, "30% increased Movement Speed\n11% increased Rarity of Items found\n+19 to Dexterity"),
    ];
    let mut found = achados();
    found.weights.slot = "Boots".into();
    found.weights.category = "armour.boots".into();
    found.weights.pob_category = "Boots".into();
    Found { asked, total: 186, fetched: candidates.len(), candidates, ..found }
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
                replacing: Some("Woe Coil, Ruby Ring".into()),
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
        text: String::new(),
    }
}

/// Um anel como o Ctrl+C do jogo o copia (o card manda o texto junto com a comparação).
fn copiado(nome: &str, base: &str) -> String {
    format!(
        "Item Class: Rings\nRarity: Rare\n{nome}\n{base}\n--------\nRequirements:\nLevel: 56\n--------\nItem Level: 80\n--------\n+25% to Fire Resistance (implicit)\n--------\n+71 to maximum Life\n+33% to Lightning Resistance\n+19% to Chaos Resistance\nAdds 3 to 14 Fire damage to Attacks"
    )
}

fn save<M: 'static>(dir: &Path, name: &str, content: Element<'_, M>, units: Size, scale: f32) {
    let (w, h, pixels) = headless::picture(content, units, scale, tk::BG);
    let file = dir.join(format!("{name}.png"));
    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
    println!("{name}: {w}x{h}");
}
