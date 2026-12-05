//! Compara um item copiado do jogo com uma build, pelo PoB2 instalado, e mostra o antes e depois em cada slot.
//!
//! ```bash
//! cargo run -p gde-pob --example avaliar -- <pasta do PoB2> <build.xml> <item.txt>
//! cargo run -p gde-pob --example avaliar -- <pasta do PoB2> <build.xml> <item.txt> --processo target/debug/gde-pob-motor
//! ```
//!
//! Sem `--processo`, o motor roda dentro do exemplo; com ele, pelo processo à parte, como o app faz (`guia-do-exilado
//! --pob` também serve). O item vai como está: o texto do Ctrl+C do jogo **em inglês** (o português é traduzido pelo app
//! antes, com os dicionários da checagem de preço). A pasta do PoB2 é a da `Launch.lua`; a build pode estar em qualquer
//! lugar, inclusive na `userdata/` do PoB2 (quem a lê é o Rust, não o Lua, que a cerca mantém fora de lá).

use std::path::Path;
use std::process::{Command, ExitCode};
use std::time::Instant;

use gde_core::pob::{whole, BuildSummary, Comparison, MINION_STATS, PLAYER_STATS};
use gde_core::UiLang;
use gde_pob::{Client, Engine, Failure};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let process = args.iter().position(|a| a == "--processo").and_then(|i| args.get(i + 1)).cloned();
    let free: Vec<&String> = args.iter().filter(|a| !a.starts_with("--") && Some(*a) != process.as_ref()).collect();
    let [program, build, item] = free[..] else {
        eprintln!("uso: avaliar <pasta do PoB2> <build.xml> <item.txt> [--processo <executável do motor>]");
        return ExitCode::from(2);
    };
    let item = match std::fs::read_to_string(item) {
        Ok(text) => text,
        Err(err) => {
            eprintln!("não abriu o item: {err}");
            return ExitCode::FAILURE;
        }
    };
    let outcome = match process {
        Some(exe) => by_process(&exe, Path::new(program), Path::new(build), &item),
        None => in_place(Path::new(program), Path::new(build), &item),
    };
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            eprintln!("erro: {failure}");
            ExitCode::FAILURE
        }
    }
}

fn in_place(program: &Path, build: &Path, item: &str) -> Result<(), Failure> {
    let start = Instant::now();
    let mut engine = Engine::open(program)?;
    let version = engine.status().version.unwrap_or_else(|| "?".into());
    println!("PoB2 {version} aberto em {:.1} s", start.elapsed().as_secs_f32());
    let start = Instant::now();
    let summary = engine.load_build(build)?;
    println!("build carregada em {:.1} s", start.elapsed().as_secs_f32());
    show_summary(&summary);
    let start = Instant::now();
    let comparison = engine.evaluate(item)?;
    println!("item comparado em {:.3} s", start.elapsed().as_secs_f32());
    show_comparison(&comparison);
    println!("aberturas de arquivo recusadas pela cerca: {}", engine.denied());
    Ok(())
}

fn by_process(exe: &str, program: &Path, build: &Path, item: &str) -> Result<(), Failure> {
    let exe = exe.to_owned();
    let mut client = Client::new(move || {
        let mut command = Command::new(&exe);
        // O executável do app precisa do argumento; o `gde-pob-motor`, não (e o ignora).
        command.arg("--pob");
        command
    });
    let start = Instant::now();
    let status = client.open(program)?;
    println!(
        "processo {} com o PoB2 {} aberto em {:.1} s",
        client.pid().unwrap_or(0),
        status.version.as_deref().unwrap_or("?"),
        start.elapsed().as_secs_f32()
    );
    show_summary(&client.load_build(build)?);
    let start = Instant::now();
    let comparison = client.evaluate(item)?;
    println!("item comparado em {:.3} s", start.elapsed().as_secs_f32());
    show_comparison(&comparison);
    client.close();
    println!("processo fechado: {}", !client.is_running());
    Ok(())
}

fn show_summary(summary: &BuildSummary) {
    println!("{} {} nível {}", summary.class, summary.ascendancy, summary.level);
    let line: Vec<String> = PLAYER_STATS
        .iter()
        .filter_map(|stat| summary.player(stat).map(|v| format!("{stat} {}", whole(v, UiLang::PtBr))))
        .chain(MINION_STATS.iter().filter_map(|stat| summary.minion(stat).map(|v| format!("Minion {stat} {}", whole(v, UiLang::PtBr)))))
        .collect();
    println!("  {}", line.join(" · "));
}

fn show_comparison(comparison: &Comparison) {
    let item = &comparison.item;
    println!("item: {} ({}, {})", item.name, item.base, item.rarity);
    if comparison.slots.is_empty() {
        println!("  não cabe em nenhum slot ativo da build");
    }
    for slot in &comparison.slots {
        println!("  {} (no lugar de {})", slot.slot, slot.replacing.as_deref().unwrap_or("nada"));
        let stats = PLAYER_STATS.iter().map(|s| (*s, false)).chain(MINION_STATS.iter().map(|s| (*s, true)));
        let mut changed = false;
        for (stat, minion) in stats {
            let Some(delta) = comparison.delta(slot, stat, minion).filter(|d| d.abs() >= 0.5) else { continue };
            let before = comparison.before.get(stat, minion).unwrap_or(0.0);
            let label = if minion { format!("Minion {stat}") } else { stat.to_owned() };
            println!(
                "    {label:<22} {:>10} → {:>10}  ({}{})",
                whole(before, UiLang::PtBr),
                whole(before + delta, UiLang::PtBr),
                if delta > 0.0 { "+" } else { "" },
                whole(delta, UiLang::PtBr)
            );
            changed = true;
        }
        if !changed {
            println!("    nada muda");
        }
    }
}
