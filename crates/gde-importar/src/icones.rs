//! Os ícones dos itens (moedas, essências, presságios, runas...) do poe.ninja, para dentro do app: as figuras vão para
//! `assets/icons/ninja/` e o mapa nome → arquivo para `assets/data/icons.json`. Porte do `import-icons.mjs`.
//!
//! O `gde-ui` embute tudo o que estiver em `assets/icons/` na compilação seguinte (`build.rs`), e o app acha o ícone
//! pelo nome em inglês, minúsculo. As figuras são arte do jogo (ver `docs/REGRAS.md`). Arquivo que já existe não é
//! pedido de novo.
//!
//! **Diferença de propósito:** o script antigo refazia o mapa só com o que o poe.ninja lista naquele dia, e item sem
//! negociação na liga (dezenas de runas e líquidos, em 02/12/2026) perdia o ícone, com a figura ainda na pasta. Aqui o
//! mapa de antes fica, e o do poe.ninja entra por cima.

use std::collections::VecDeque;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use serde_json::{json, Map, Value};

use crate::base::{codificar_url, gravar_json, hoje, ler_json, pausa, Http, Pastas, Recuo, Resultado};

/// As listas do poe.ninja que têm figura de item.
const TIPOS: [&str; 13] = [
    "Currency",
    "Fragments",
    "Runes",
    "SoulCores",
    "Essences",
    "Idols",
    "UncutGems",
    "LineageSupportGems",
    "Abyss",
    "Ritual",
    "Expedition",
    "Delirium",
    "Breach",
];

/// As ligas (alloys), que o poe.ninja não lista: figuras do PoE2DB.
const LIGAS: [(&str, &str); 3] =
    [("expansive alloy", "StandardVerisium"), ("cyclonic alloy", "ImbuedVerisium"), ("sovereign alloy", "Alloy1")];

/// Quantos downloads de figura ao mesmo tempo (os mesmos 6 do script antigo).
const DOWNLOADS_JUNTOS: usize = 6;

struct Tarefa {
    url: String,
    arquivo: String,
}

pub fn importar(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let estado = http.json("https://poe.ninja/poe2/api/data/index-state")?;
    let liga = estado["economyLeagues"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|l| l["hardcore"] != Value::Bool(true) && l["name"] != "Standard")
        .and_then(|l| l["name"].as_str())
        .unwrap_or("Standard")
        .to_owned();
    println!("liga: {liga}");

    let antes = pastas.ler("data/icons.json");
    let mut nomes: Map<String, Value> = if antes.exists() {
        ler_json(&antes)?["names"].as_object().cloned().unwrap_or_default()
    } else {
        Map::new()
    };
    let quantos_antes = nomes.len();
    let mut tarefas = VecDeque::new();
    for tipo in TIPOS {
        let url = format!(
            "https://poe.ninja/poe2/api/economy/exchange/current/overview?league={}&type={tipo}",
            codificar_url(&liga)
        );
        match http.json(&url) {
            Ok(lista) => {
                let itens = lista["items"].as_array().cloned().unwrap_or_default();
                for item in &itens {
                    let (Some(figura), Some(nome)) = (item["image"].as_str(), item["name"].as_str()) else { continue };
                    if figura.is_empty() {
                        continue;
                    }
                    let id = match &item["id"] {
                        Value::String(s) => s.clone(),
                        outro => outro.to_string(),
                    };
                    let arquivo = nome_de_arquivo(tipo, &id);
                    nomes.insert(nome.to_lowercase(), Value::from(format!("icons/ninja/{arquivo}")));
                    tarefas.push_back(Tarefa { url: format!("https://web.poecdn.com{figura}"), arquivo });
                }
                println!("{tipo} {}", itens.len());
            }
            Err(erro) => println!("ERRO {tipo} {erro}"),
        }
        pausa(400);
    }

    let total = tarefas.len();
    let fila = Mutex::new(tarefas);
    let novos = AtomicUsize::new(0);
    let falhas = Mutex::new(Vec::new());
    // A trava da fila é solta dentro do `and_then`, antes do download: as seis linhas baixam ao mesmo tempo.
    let proxima = || fila.lock().ok().and_then(|mut fila| fila.pop_front());
    std::thread::scope(|escopo| {
        for _ in 0..DOWNLOADS_JUNTOS {
            escopo.spawn(|| while let Some(tarefa) = proxima() {
                let relativo = format!("icons/ninja/{}", tarefa.arquivo);
                if ja_existe(pastas, &relativo) {
                    continue;
                }
                let baixado = http.bytes(&tarefa.url).and_then(|bytes| gravar(pastas, &relativo, &bytes));
                match baixado {
                    Ok(()) => {
                        novos.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(erro) => {
                        println!("ERRO {} {erro}", tarefa.arquivo);
                        if let Ok(mut falhas) = falhas.lock() {
                            falhas.push(relativo);
                        }
                    }
                }
            });
        }
    });
    // Figura que não veio (nem estava aqui) sai do mapa: o app mostra só o nome, em vez de procurar um arquivo que
    // não existe.
    let falhas = falhas.into_inner().unwrap_or_default();
    nomes.retain(|_, caminho| !falhas.iter().any(|f| caminho.as_str() == Some(f.as_str())));

    for (nome, arquivo) in LIGAS {
        let relativo = format!("icons/misc/{arquivo}.webp");
        if !ja_existe(pastas, &relativo) {
            let url = format!("https://cdn.poe2db.tw/image/Art/2DItems/Currency/Expedition2/{arquivo}.webp");
            gravar(pastas, &relativo, &http.bytes(&url)?)?;
        }
        nomes.insert(nome.to_owned(), Value::from(relativo));
    }

    let quantos = nomes.len();
    let saida = json!({ "league": liga, "generated": hoje(), "names": nomes });
    gravar_json(&pastas.gravar("data/icons.json"), &saida, Recuo::Compacto)?;
    println!(
        "{quantos} nomes ({} a mais que antes), {total} figuras no poe.ninja ({} baixadas agora)",
        quantos.saturating_sub(quantos_antes),
        novos.load(Ordering::Relaxed)
    );
    Ok(())
}

/// `currency-alch.png`: o tipo em minúscula, o id do poe.ninja, e só letras minúsculas, números, `.`, `_` e `-`.
fn nome_de_arquivo(tipo: &str, id: &str) -> String {
    format!("{}-{id}.png", tipo.to_lowercase())
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c) { c } else { '_' })
        .collect()
}

/// Já baixada (na `--saida` ou em `assets/`) e não é um arquivo cortado.
fn ja_existe(pastas: &Pastas, relativo: &str) -> bool {
    fs::metadata(pastas.ler(relativo)).is_ok_and(|m| m.len() >= 100)
}

fn gravar(pastas: &Pastas, relativo: &str, bytes: &[u8]) -> Resultado<()> {
    let destino = pastas.gravar(relativo);
    if let Some(pasta) = destino.parent() {
        fs::create_dir_all(pasta)?;
    }
    fs::write(&destino, bytes)?;
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn nomes_de_arquivo_como_os_de_hoje() {
        assert_eq!(nome_de_arquivo("Currency", "alch"), "currency-alch.png");
        assert_eq!(nome_de_arquivo("SoulCores", "Atmohua's Core 2"), "soulcores-_tmohua_s__ore_2.png");
    }

    /// Todo caminho do `icons.json` de hoje segue a regra do nome de arquivo (ou é uma das ligas).
    #[test]
    fn o_icons_json_de_hoje_segue_a_regra() {
        let caminho = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/icons.json");
        let dados: Value = serde_json::from_str(&fs::read_to_string(caminho).unwrap()).unwrap();
        for (nome, arquivo) in dados["names"].as_object().unwrap() {
            let arquivo = arquivo.as_str().unwrap();
            let liga = LIGAS.iter().any(|(n, a)| n == nome && arquivo == format!("icons/misc/{a}.webp"));
            let ninja = arquivo.strip_prefix("icons/ninja/").is_some_and(|a| {
                a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
                    && TIPOS.iter().any(|t| a.starts_with(&format!("{}-", t.to_lowercase())))
            });
            assert!(liga || ninja, "{nome}: {arquivo}");
        }
    }
}
