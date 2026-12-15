//! A busca de upgrades de ponta a ponta, sem tela: o PoB2 instalado calcula os pesos do slot, o **site de trade de
//! verdade** devolve os anúncios (1 busca, até 2 de ajuste, e uma página de anúncios por pedido) e cada anúncio volta
//! ao PoB2. Mostra os 10 melhores pela ordem escolhida. **Faz pedidos de verdade ao site**: rodar pouco.
//!
//! ```bash
//! cargo build -p gde-pob --bin gde-pob-motor
//! cargo run -p gde-ui --example buscar_upgrade -- <pasta do PoB2> <build.xml> Helmet --processo target/debug/gde-pob-motor
//! cargo run -p gde-ui --example buscar_upgrade -- <pasta do PoB2> <build.xml> "Ring 1" --paginas 2 --ordem preco
//! ```
//!
//! Opções: `--liga <nome>` (de fábrica, a sugerida pelo site), `--paginas <1 a 5>` (3), `--ordem
//! ganho|preco|ganho-preco|dps|ehp` (ganho), `--preco <máximo em exalted>`, `--item <arquivo com o Ctrl+C do jogo>` (o
//! item que fica no slot durante a conta dos pesos), `--mods <N>` (modificadores na busca; de fábrica, o
//! `ANON_MODS`), `--pesos` (o grupo de pesos do PoB2 no lugar do de contagem; o site recusa sem
//! login), `--sem-requisitos` (sem o filtro de requisitos com os atributos da build), `--moeda exalted|chaos|divine` (a do
//! `--preco`), `--exigir "Movement Speed=30; Rarity of Items found=11"` (o que o item precisa ter, pelo nome da tela em
//! inglês e o mínimo), `--pelo-menos <N>` (quantos desses bastam), `--proibir "Maximum Life; Dexterity"` (o que ele não pode
//! ter), `--encaixes <N>` (encaixes de runa vazios), `--sem-espelhados`, `--sem-corrupcao` (os modificadores de corrupção sem
//! peso) e `--classe Wands` (o tipo da arma, para o `--exigir` e o `--proibir`), `--conjunto <1 a 3>` (o conjunto de armas; de fábrica, o da
//! build) e `--principal <N>` (o grupo de gemas da habilidade principal).

use std::path::PathBuf;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::Instant;

use gde_core::pob::trade::{StatWeight, WeightOptions};
use gde_core::config::GameNames;
use gde_core::pob::upgrade::{counts, price_text, sort_candidates, Group, ItemHead, PriceUnit, Sort, UpgradeFilters};
use gde_core::pob::wanted::{catalog, value_in, Asked, SlotMod, Want};
use gde_core::UiLang;
use gde_net::{TradeApi, TradeClient};
use gde_pob::Client;
use gde_ui::comparator::{Motor, Using};
use gde_ui::upgrade_search::{self, Request, Shared};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str| option(name).and_then(|n| n.parse::<u32>().ok());
    let flag = |name: &str| args.iter().any(|a| a == name);
    let mut free = Vec::new();
    let mut skip = false;
    for arg in &args {
        if skip {
            skip = false;
        } else if ["--pesos", "--sem-requisitos", "--sem-espelhados", "--sem-corrupcao"].contains(&arg.as_str()) {
        } else if arg.starts_with("--") {
            skip = true;
        } else {
            free.push(arg.clone());
        }
    }
    let [program, build, slot] = &free[..] else {
        eprintln!("uso: buscar_upgrade <pasta do PoB2> <build.xml> <slot> [--processo <motor>] [--liga <liga>] [--paginas N] [--ordem ganho|preco|ganho-preco|dps|ehp] [--preco <máximo>] [--moeda exalted|chaos|divine] [--item <arquivo>] [--exigir \"<nome>=<mínimo>; ...\"] [--pelo-menos N] [--proibir \"<nome>; ...\"] [--encaixes N] [--sem-espelhados] [--sem-corrupcao] [--classe <classe>] [--conjunto N] [--principal N]");
        return ExitCode::from(2);
    };
    let exe = option("--processo").unwrap_or_else(|| "target/debug/gde-pob-motor".into());
    let sort = match option("--ordem").as_deref() {
        Some("preco") => Sort::Price,
        Some("ganho-preco") => Sort::GainPerPrice,
        Some("dps") => Sort::Dps,
        Some("ehp") => Sort::Ehp,
        _ => Sort::Gain,
    };
    let filters = UpgradeFilters {
        pages: option("--paginas").and_then(|n| n.parse().ok()).unwrap_or(3),
        max_price: option("--preco").and_then(|n| n.parse().ok()),
        unit: PriceUnit::ALL.into_iter().find(|unit| Some(unit.option()) == option("--moeda").as_deref()).unwrap_or_default(),
        max_mods: option("--mods").and_then(|n| n.parse().ok()).unwrap_or(gde_core::pob::upgrade::ANON_MODS),
        group: if flag("--pesos") { Group::Weight } else { Group::Count },
        ..UpgradeFilters::default()
    };
    let item = option("--item").and_then(|path| std::fs::read_to_string(path).ok());
    let list = catalog(slot, option("--classe").as_deref());
    let find = |name: &str| -> Option<&'static SlotMod> {
        let spec = list.iter().find(|spec| spec.name(GameNames::En).eq_ignore_ascii_case(name.trim()));
        if spec.is_none() {
            let names: Vec<&str> = list.iter().map(|spec| spec.name(GameNames::En)).collect();
            eprintln!("\"{}\" não está na lista de {slot}. Os nomes: {}", name.trim(), names.join(" · "));
        }
        spec
    };
    let parts = |name: &str| -> Vec<String> {
        let text = option(name).unwrap_or_default();
        text.split(';').filter(|part| !part.trim().is_empty()).map(str::to_owned).collect()
    };
    let mut asked = Asked {
        at_least: option("--pelo-menos").and_then(|n| n.parse().ok()),
        sockets: option("--encaixes").and_then(|n| n.parse().ok()).unwrap_or(0),
        no_mirrored: flag("--sem-espelhados"),
        ..Asked::default()
    };
    for part in parts("--exigir") {
        let (name, min) = part.split_once('=').unwrap_or((&part, "0"));
        let Some(spec) = find(name) else { return ExitCode::from(2) };
        asked.mods.push(Want { spec, min: min.trim().parse().unwrap_or_default() });
    }
    for part in parts("--proibir") {
        let Some(spec) = find(&part) else { return ExitCode::from(2) };
        asked.blocked.push(spec);
    }

    let dir = std::env::temp_dir().join(format!("gde-buscar-upgrade-{}", std::process::id()));
    let api: Arc<dyn TradeApi> =
        Arc::new(TradeClient::new(&dir, env!("CARGO_PKG_VERSION")).with_log(|line| println!("  {line}")));
    let motor = Motor::with_client(Client::new(move || {
        let mut command = Command::new(&exe);
        command.arg("--pob");
        command
    }));
    let request = Request {
        program: PathBuf::from(program),
        build: PathBuf::from(build),
        using: Using { main: number("--principal"), weapon_set: number("--conjunto") },
        slot: slot.clone(),
        item,
        weights: StatWeight::defaults(),
        options: WeightOptions { include_corrupted: !flag("--sem-corrupcao"), ..WeightOptions::default() },
        filters,
        asked,
        wearable: !flag("--sem-requisitos"),
        league: option("--liga").unwrap_or_default(),
        pt: None,
        api,
        names: Arc::new(gde_core::data::ReverseNames::default()),
    };
    let shared = Shared::default();
    let start = Instant::now();
    let outcome = upgrade_search::run(&motor, request, &shared, &std::thread::sleep);
    motor.close();
    let mut found = match outcome.result {
        Ok(found) => found,
        Err(problem) => {
            eprintln!("a busca não saiu: {problem:?}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "\n{} em {:.1} s · liga {} · {} modificadores na busca (de {} com ganho) · mínimo {:.1}",
        found.weights.slot,
        start.elapsed().as_secs_f32(),
        found.league,
        gde_core::pob::upgrade::weighted_count(&found.body),
        found.weights.mods.len(),
        found.weights.min_weight
    );
    println!(
        "site: {} achados · {} baixados · {} simulados · cortada: {} · ajustes: {} · parou: {} · rede: {:?} · motor: {:?}",
        found.total,
        found.fetched,
        found.candidates.len(),
        found.shrunk,
        found.adjusted,
        found.stopped,
        found.net_error,
        found.motor_error.as_ref().map(|f| f.code)
    );
    println!("tirados pelo Guia: {} com os encaixes cheios · {} com o proibido", found.dropped.sockets, found.dropped.blocked);
    if !found.search_id.is_empty() {
        println!("no site: {}", gde_core::price::check::trade_url(&found.league, &found.search_id));
    }
    println!("no slot durante a conta: {:?} (temporário: {})", found.weights.item, found.weights.temporary);
    for need in &found.needs {
        println!("exigido pela build: {:?} {} no total (sem o item: tem {}, os outros pedem {})", need.attr, need.min, need.have, need.need);
    }
    let tally = counts(&found.candidates);
    println!("melhoram {} · quase iguais {} · pioram {} · não lidos {}\n", tally.better, tally.same, tally.worse, tally.unread);
    sort_candidates(&mut found.candidates, sort);
    for spec in &found.asked.left_out {
        println!("fora da busca, sem filtro no site: {}", spec.name(GameNames::En));
    }
    for candidate in found.candidates.iter().take(10) {
        for want in &found.asked.mods {
            let value = value_in(&want.spec.key, &candidate.listing.item_text);
            println!("  exigido · {} (mín. {}): {value:?}", want.spec.name(GameNames::En), want.min);
        }
        println!("  encaixes vazios: {}", candidate.listing.empty_sockets);
        let head = ItemHead::read(&candidate.listing.item_text);
        let price = candidate.listing.price.as_ref().map_or("—".into(), |p| price_text(p, UiLang::PtBr));
        match &candidate.verdict {
            Some(v) => println!(
                "{:>9} · {:?} ({:?}{}) · nota {:+.2} · dano {:+.1}% · defesa {:+.1}% · {} ({})",
                price,
                v.band,
                v.reason,
                v.unmet.iter().map(|u| format!(" falta {:?} {}/{}", u.attr, u.have, u.need)).collect::<String>(),
                v.score,
                v.damage_pct.unwrap_or(0.0),
                v.defence_pct.unwrap_or(0.0),
                head.name,
                head.base.unwrap_or_default()
            ),
            None => println!("{:>9} · não lido · {}", price, head.name),
        }
    }
    ExitCode::SUCCESS
}
