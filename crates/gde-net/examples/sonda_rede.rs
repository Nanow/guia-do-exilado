//! Sonda manual da rede: **faz pedidos de verdade** (4 no total) — as ligas (site de trade e poe.ninja), um overview
//! de moedas do poe.ninja e a última Release do GitHub. Nunca roda no `cargo test`.
//!
//! ```bash
//! cargo run -p gde-net --example sonda_rede
//! ```

use gde_net::updater::Updater;
use gde_net::{TradeApi, TradeClient};

fn main() {
    let dir = std::env::temp_dir().join(format!("gde-sonda-rede-{}", std::process::id()));
    let client = TradeClient::new(&dir, env!("CARGO_PKG_VERSION")).with_log(|line| println!("  {line}"));
    match client.leagues() {
        Ok(leagues) => {
            println!("ligas: {:?}", leagues.list.iter().map(|l| l.id.as_str()).collect::<Vec<_>>());
            println!("sugerida: {}", leagues.suggested);
            match client.ninja(&leagues.suggested, "Currency") {
                Ok(Some(prices)) => {
                    println!("poe.ninja: {} linhas, primária {}, taxas {:?}", prices.lines.len(), prices.primary, prices.rates);
                    for id in ["divine", "exalted", "chaos"] {
                        if let Some(line) = prices.lines.get(id) {
                            println!("  {id}: {} = {} div ({:?} %, {} dias)", line.name, line.value, line.change, line.spark.len());
                        }
                    }
                }
                other => println!("poe.ninja: {other:?}"),
            }
        }
        Err(err) => println!("ligas: erro {err}"),
    }
    let updater = Updater::new(env!("CARGO_PKG_VERSION"));
    println!("instalação: {:?}", updater.install());
    match updater.check() {
        Ok(Some(release)) => println!(
            "Release nova: {} ({} arquivos; com SHA-256: {})",
            release.version,
            release.assets.len(),
            release.assets.iter().filter(|a| a.sha256.is_some()).count()
        ),
        Ok(None) => println!("Release: em dia"),
        Err(err) => println!("Release: erro {err:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}
