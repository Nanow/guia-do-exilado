//! Os ícones dos itens (moedas, essências, presságios, runas...) do poe.ninja, para dentro do app: as figuras vão para
//! `assets/icons/ninja/` e o mapa nome → arquivo para `assets/data/icons.json`. Porte do `import-icons.mjs`.
//!
//! O `gde-ui` embute tudo o que estiver em `assets/icons/` na compilação seguinte (`build.rs`), e o app acha o ícone
//! pelo nome em inglês, minúsculo. As figuras são arte do jogo (ver `docs/REGRAS.md`). Arquivo que já existe não é
//! pedido de novo.
//!
//! O site entrega PNG; aqui a figura vira **WebP sem perda** antes de gravar (os mesmos pixels, arquivo menor). As 576
//! que já estavam na pasta foram convertidas em 02/12/2026 com o `libwebp` no esforço máximo, que comprime uns 10% mais
//! que o codificador do crate `image` usado aqui; as que chegarem depois saem um pouco maiores, mas ainda sem perda.
//!
//! **Diferença de propósito:** o script antigo refazia o mapa só com o que o poe.ninja lista naquele dia, e item sem
//! negociação na liga (dezenas de runas e líquidos, em 02/12/2026) perdia o ícone, com a figura ainda na pasta. Aqui o
//! mapa de antes fica, e do poe.ninja entra só o nome que ainda não tem figura na pasta.

use std::collections::VecDeque;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use serde_json::{json, Map, Value};

use crate::base::{codificar_url, gravar_json, hoje, ler_json, pausa, Http, Pastas, Recuo, Resultado};

/// As listas do poe.ninja que têm figura de item.
const TIPOS: [&str; 15] = [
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
    "Verisium",
    "Forgemarks",
];

/// As três ligas (alloys) que entraram quando o poe.ninja ainda não as listava: figuras do PoE2DB. Hoje ele lista as
/// ligas no tipo `Verisium`, e estas três continuam com a figura que já estava no app.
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
                    // Nome que já tem figura na pasta fica com ela: o item que mudou de lista ou de id no poe.ninja, e o
                    // que já tinha a figura do PoE2DB, ganhariam outra igual (em 13/12/2026 seriam 90 repetidas).
                    let chave = nome.to_lowercase();
                    if nomes.get(&chave).and_then(Value::as_str).is_some_and(|atual| ja_existe(pastas, atual)) {
                        continue;
                    }
                    let id = match &item["id"] {
                        Value::String(s) => s.clone(),
                        outro => outro.to_string(),
                    };
                    let Some(url) = endereco_da_figura(figura) else {
                        println!("AVISO {tipo}: a figura de {nome} está em outro servidor e não foi pedida");
                        continue;
                    };
                    let arquivo = nome_de_arquivo(tipo, &id);
                    nomes.insert(chave, Value::from(format!("icons/ninja/{arquivo}")));
                    tarefas.push_back(Tarefa { url, arquivo });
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
                let baixado = http
                    .bytes(&tarefa.url)
                    .and_then(|bytes| para_webp(&bytes))
                    .and_then(|webp| gravar(pastas, &relativo, &webp));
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

/// Os servidores de onde o importador baixa figura: o de imagens do jogo e o do poe.ninja.
const SERVIDORES_DE_FIGURA: [&str; 2] = ["https://web.poecdn.com/", "https://assets.poe.ninja/"];

/// O endereço da figura: até 12/2026 o poe.ninja mandava só o caminho, no servidor de imagens do jogo; desde a 1.0 do
/// jogo manda o endereço inteiro, no servidor dele (`https://assets.poe.ninja/...webp`). Endereço de outro servidor
/// não é pedido (`None`): o importador não segue o que a resposta mandar.
fn endereco_da_figura(figura: &str) -> Option<String> {
    if figura.starts_with('/') && !figura.starts_with("//") {
        return Some(format!("https://web.poecdn.com{figura}"));
    }
    SERVIDORES_DE_FIGURA.iter().any(|servidor| figura.starts_with(servidor)).then(|| figura.to_owned())
}

/// `currency-alch.webp`: o tipo em minúscula, o id do poe.ninja, e só letras minúsculas, números, `.`, `_` e `-`.
fn nome_de_arquivo(tipo: &str, id: &str) -> String {
    format!("{}-{id}.webp", tipo.to_lowercase())
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c) { c } else { '_' })
        .collect()
}

/// Já baixada (na `--saida` ou em `assets/`) e não é um arquivo cortado.
pub(crate) fn ja_existe(pastas: &Pastas, relativo: &str) -> bool {
    fs::metadata(pastas.ler(relativo)).is_ok_and(|m| m.len() >= 100)
}

/// A figura baixada (PNG, ou o que o `image` abrir) em WebP sem perda. As do poe.ninja em PNG são RGBA de 8 bits, então
/// passar por `to_rgba8` não muda nenhum pixel. A que já chega em WebP fica como veio: regravar sem perda uma figura
/// comprimida com perda só a deixaria maior.
fn para_webp(bytes: &[u8]) -> Resultado<Vec<u8>> {
    if ja_e_webp(bytes) {
        // Conferida mesmo assim: arquivo cortado ou página de erro não entra na pasta.
        image::load_from_memory(bytes)?;
        return Ok(bytes.to_vec());
    }
    let figura = image::load_from_memory(bytes)?.to_rgba8();
    let mut webp = Vec::new();
    image::codecs::webp::WebPEncoder::new_lossless(&mut webp).encode(
        figura.as_raw(),
        figura.width(),
        figura.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(webp)
}

/// O cabeçalho de um WebP: `RIFF`, o tamanho e `WEBP`.
fn ja_e_webp(bytes: &[u8]) -> bool {
    bytes.len() > 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP"
}

pub(crate) fn gravar(pastas: &Pastas, relativo: &str, bytes: &[u8]) -> Resultado<()> {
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
    fn o_endereco_da_figura_vale_inteiro_ou_so_o_caminho() {
        assert_eq!(
            endereco_da_figura("https://assets.poe.ninja/poe2/items/stackablecurrency/crimsoniron.webp").as_deref(),
            Some("https://assets.poe.ninja/poe2/items/stackablecurrency/crimsoniron.webp")
        );
        assert_eq!(
            endereco_da_figura("/gen/image/abc/alch.png").as_deref(),
            Some("https://web.poecdn.com/gen/image/abc/alch.png")
        );
        // Outro servidor, outro protocolo ou endereço sem servidor: não é pedido.
        assert_eq!(endereco_da_figura("https://exemplo.invalid/a.webp"), None);
        assert_eq!(endereco_da_figura("https://assets.poe.ninja.exemplo.invalid/a.webp"), None);
        assert_eq!(endereco_da_figura("http://assets.poe.ninja/a.webp"), None);
        assert_eq!(endereco_da_figura("//exemplo.invalid/a.webp"), None);
    }

    #[test]
    fn figura_que_ja_e_webp_e_reconhecida_pelo_cabecalho() {
        assert!(ja_e_webp(b"RIFF\x1a\0\0\0WEBPVP8 \x0e\0\0\0"));
        assert!(!ja_e_webp(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR"));
        assert!(!ja_e_webp(b"RIFF"));
    }

    #[test]
    fn nomes_de_arquivo_como_os_de_hoje() {
        assert_eq!(nome_de_arquivo("Currency", "alch"), "currency-alch.webp");
        assert_eq!(nome_de_arquivo("SoulCores", "Atmohua's Core 2"), "soulcores-_tmohua_s__ore_2.webp");
    }

    /// O PNG que o site entrega vira WebP com os mesmos pixels, inclusive a cor debaixo do transparente.
    #[test]
    fn o_png_vira_webp_sem_perda() {
        let mut original = image::RgbaImage::new(16, 16);
        for (x, y, pixel) in original.enumerate_pixels_mut() {
            *pixel = image::Rgba([(x * 16) as u8, (y * 16) as u8, ((x + y) * 8) as u8, ((x * y) % 256) as u8]);
        }
        let mut png = Vec::new();
        original.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();

        let webp = para_webp(&png).unwrap();
        assert_eq!(image::guess_format(&webp).unwrap(), image::ImageFormat::WebP);
        assert_eq!(image::load_from_memory(&webp).unwrap().to_rgba8(), original);
    }

    /// Todo ícone do poe.ninja na pasta é WebP de verdade, não um PNG com o nome trocado.
    #[test]
    fn os_icones_da_pasta_sao_webp() {
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/icons/ninja");
        let mut quantos = 0;
        for arquivo in fs::read_dir(pasta).unwrap().flatten() {
            let caminho = arquivo.path();
            assert_eq!(caminho.extension().and_then(|e| e.to_str()), Some("webp"), "{}", caminho.display());
            let bytes = fs::read(&caminho).unwrap();
            assert_eq!(image::guess_format(&bytes).ok(), Some(image::ImageFormat::WebP), "{}", caminho.display());
            quantos += 1;
        }
        assert!(quantos >= 576, "{quantos}");
    }

    /// Todo caminho do `icons.json` de hoje segue a regra do nome de arquivo (ou é uma das ligas): os do poe.ninja,
    /// os do PoE2DB (comando `figuras`) e as bases do Craft.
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
            let regra = |a: &str| a.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c));
            let poe2db = arquivo.strip_prefix("icons/poe2db/").is_some_and(|a| a.ends_with(".webp") && regra(a));
            let base = arquivo.strip_prefix("icons/bases/").is_some_and(|a| a.ends_with(".webp") && !a.contains('/'));
            assert!(liga || ninja || poe2db || base, "{nome}: {arquivo}");
        }
    }
}
