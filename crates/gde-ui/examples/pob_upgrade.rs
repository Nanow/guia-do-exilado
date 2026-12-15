//! Desenha a subaba PoB2 → Buscar upgrade em PNG, **sem abrir janela e sem rede**, nos dois idiomas: os filtros com os
//! avançados abertos, a busca no meio (esperando o site) e os resultados, com anúncios de exemplo (nomes de item
//! inventados; o veredito é montado à mão, sem o PoB2).
//!
//! ```bash
//! cargo run -p gde-ui --example pob_upgrade -- /tmp/pob-upgrade
//! ```

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use iced::{Element, Size};

use gde_core::config::GameNames;
use gde_core::pob::trade::{ListingPrice, ListingSeller, StatWeight, TradeListing, TradeWeights};
use gde_core::pob::upgrade::{Candidate, UpgradeFilters};
use gde_core::pob::verdict::{Band, Reason, Row, SlotVerdict, StatKey};
use gde_core::price::check::{CurrencyValues, Presence};
use gde_core::{Dictionary, GameData, UiLang};
use gde_net::batch::Watch;
use gde_ui::motion::Pace;
use gde_ui::overlays::headless;
use gde_ui::screens::pob::{self, upgrade};
use gde_ui::theme::{self as tk, Theme};
use gde_ui::upgrade_search::{Found, Shared, Step};

fn main() {
    let dir = std::env::args().nth(1).map_or_else(|| std::env::temp_dir().join("pob-upgrade"), PathBuf::from);
    std::fs::create_dir_all(&dir).expect("a pasta das capturas");
    let data = GameData::load().expect("os dados do jogo");
    for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
        let mut config = gde_core::config::prepare(None, lang).config;
        config.ui.game_names = names;
        config.price.league = "Fate of the Vaal".into();
        let scale = config.app_scale() as f32;
        let units = Size::new(1320.0 / scale, 1500.0 / scale);
        let theme = Theme::for_width(units.width).at(scale);
        let dict = Dictionary::new(lang).with_game(names);
        let mut state = pob::State::default();
        state.show(pob::Sub::Upgrade);
        // Só a subaba: sem um PoB2 achado, a aba inteira mostraria o "Antes de começar" (a aba toda, com a faixa da
        // build, fica no exemplo `pob_aba`).
        let draw = |state: &pob::State, name: &str, config: &gde_core::config::AppConfig| {
            let scene = upgrade::Scene {
                theme,
                dict,
                pace: Pace::POSED,
                config,
                name: Some("Stormweaver Spark".into()),
                build: Default::default(),
                data: &data,
            };
            save(&dir, &format!("{name}-{}", lang.tag()), state.upgrade.view(scene), units, scale);
        };

        // Os filtros, com o item do popup e os avançados abertos.
        state.upgrade.from_item(
            "Item Class: Body Armours\nRarity: Rare\nVile Mantle\nVotive Raiment\n--------\nEnergy Shield: 280".into(),
            "Body Armours",
        );
        for message in [upgrade::Message::MaxPrice("50".into()), upgrade::Message::Advanced] {
            let _ = state.upgrade.update(message, &mut config, Default::default());
        }
        draw(&state, "filtros", &config);

        // A busca no meio: baixando a página 2 de 3, esperando o site.
        let shared = Arc::new(Shared::default());
        shared.step(Step::Fetch);
        shared.fetched(20, 30);
        shared.waiting(2);
        state.upgrade.started(shared);
        state.upgrade.tick();
        let _ = state.upgrade.update(upgrade::Message::Advanced, &mut config, Default::default());
        draw(&state, "lote", &config);

        // Os resultados.
        state.upgrade.finished(Ok(found()));
        draw(&state, "resultados", &config);
    }
    println!("capturas em {}", dir.display());
}

fn save<M: 'static>(dir: &std::path::Path, name: &str, content: Element<'_, M>, units: Size, scale: f32) {
    let (w, h, pixels) = headless::picture(content, units, scale, tk::BG);
    let file = dir.join(format!("{name}.png"));
    image::RgbaImage::from_raw(w, h, pixels).expect("a imagem").save(&file).expect("o PNG");
    println!("{name}: {w}x{h}");
}

fn row(stat: StatKey, before: f64, after: f64) -> Row {
    Row {
        stat,
        before,
        after,
        delta: after - before,
        pct: (before > 0.0).then(|| (after - before) / before * 100.0),
        capped_before: None,
        capped_after: None,
    }
}

fn verdict(band: Band, reason: Reason, damage: f64, defence: f64, rows: Vec<Row>) -> SlotVerdict {
    SlotVerdict {
        slot: "Body Armour".into(),
        replacing: Some("Vile Mantle".into()),
        band,
        reason,
        damage_pct: Some(damage),
        defence_pct: Some(defence),
        score: damage + defence * 0.5,
        rows,
        unmet: Vec::new(),
    }
}

fn listing(name: &str, base: &str, (amount, currency): (f64, &str), presence: Presence, mods: &[&str]) -> TradeListing {
    let text = format!(
        "Item Class: Body Armours\nRarity: Rare\n{name}\n{base}\n--------\nEnergy Shield: 412\n--------\nRequires: Level 80, 140 Int\n--------\nItem Level: 81\n--------\n{}",
        mods.join("\n")
    );
    TradeListing {
        id: name.to_lowercase(),
        item_text: text,
        price: Some(ListingPrice { amount, currency: currency.into(), kind: "~price".into() }),
        seller: ListingSeller { account: "Vendedor#1234".into(), character: "Exilado".into(), presence, instant: false },
        indexed: None,
        weight_sum: None,
            empty_sockets: 0,
    }
}

fn found() -> Found {
    let values = CurrencyValues::new([("exalted", 0.01)], [("exalted", 100.0)], "divine");
    let mut capped = row(StatKey::FireRes, 75.0, 61.0);
    capped.capped_before = Some(true);
    capped.capped_after = Some(false);
    let candidates = vec![
        Candidate::new(
            listing("Rapture Shell", "Sacramental Robe", (40.0, "exalted"), Presence::Online, &[
                "+112 to maximum Energy Shield",
                "42% increased Energy Shield",
                "+84 to maximum Life",
                "+31% to Fire Resistance",
                "+27 to Intelligence",
            ]),
            Some(verdict(Band::Better, Reason::BothUp, 18.4, 1.0, vec![
                row(StatKey::Dps, 12_480.0, 14_776.0),
                row(StatKey::Life, 1_204.0, 1_288.0),
                row(StatKey::TotalEhp, 9_310.0, 9_402.0),
                row(StatKey::EnergyShield, 2_100.0, 2_290.0),
            ])),
            &values,
        ),
        Candidate::new(
            listing("Corpse Wrap", "Sacramental Robe", (1.0, "divine"), Presence::Online, &["+96 to maximum Energy Shield"]),
            Some(verdict(Band::Better, Reason::BothUp, 11.0, 3.1, vec![row(StatKey::Dps, 12_480.0, 13_853.0)])),
            &values,
        ),
        Candidate::new(
            listing("Wrath Coat", "Votive Raiment", (8.0, "chaos"), Presence::Afk, &["+40 to maximum Life"]),
            Some(verdict(Band::Tradeoff, Reason::DamageForDefence, 9.2, -3.8, vec![row(StatKey::Dps, 12_480.0, 13_628.0)])),
            &values,
        ),
        Candidate::new(
            listing("Gale Shell", "Sacramental Robe", (2.0, "annul"), Presence::Online, &["+20% to Cold Resistance"]),
            Some(verdict(Band::Worse, Reason::Cap(StatKey::FireRes), -2.1, 0.4, vec![capped])),
            &values,
        ),
    ];
    let mut more: Vec<Candidate> = (0..6)
        .map(|i| {
            Candidate::new(
                listing(&format!("Doom Loop {i}"), "Silk Robe", (3.0 + f64::from(i), "exalted"), Presence::Online, &[
                    "+10 to Intelligence",
                ]),
                Some(verdict(Band::Worse, Reason::BothDown, -1.0, -2.0, Vec::new())),
                &values,
            )
        })
        .collect();
    let mut all = candidates;
    all.append(&mut more);
    Found {
        weights: TradeWeights {
            slot: "Body Armour".into(),
            category: "armour.chest".into(),
            pob_category: "Body Armour".into(),
            item: None,
            temporary: true,
            stats: StatWeight::defaults(),
            min_weight: 0.0,
            mods: Vec::new(),
            query: None,
            attributes: Vec::new(),
        },
        league: "Fate of the Vaal".into(),
        body: serde_json::json!({}),
        search_id: "Ab12Cd".into(),
        total: 87,
        fetched: all.len(),
        candidates: all,
        pages: UpgradeFilters::default().pages,
        stopped: false,
        net_error: None,
        motor_error: None,
        needs: Vec::new(),
        shrunk: false,
        adjusted: 0,
        dropped: gde_ui::upgrade_search::Dropped::default(),
        asked: gde_core::pob::wanted::Asked::default(),
        // O que a lista do site daria; a moeda sem nome aqui (nenhuma) cairia no texto curto.
        coins: HashMap::from([("annul".to_owned(), "Orb of Annulment".to_owned())]),
    }
}
