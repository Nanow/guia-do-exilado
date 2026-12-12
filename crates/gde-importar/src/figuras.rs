//! As figuras dos itens que o poe.ninja não lista, do PoE2DB para dentro do app (pedido do mantenedor, 04/12/2026):
//! únicos, frascos, charms, jewels, waystones, tablets, relíquias, gemas, as armas fora do Craft e as moedas que faltam.
//! Os arquivos vão para `assets/icons/poe2db/` e o mapa nome → arquivo para `assets/data/icons.json`, o mesmo do
//! comando `icones`.
//!
//! **O que buscar** é a lista do site de trade (`/api/trade2/data/items`, em inglês): o que se negocia no jogo hoje,
//! sem as bases que o PoE2DB lista e o jogo ainda não tem. Do único vale o nome; do resto, o tipo.
//!
//! **De onde:** primeiro as páginas de lista do PoE2DB (uma por classe, com o nome e a figura de cada item), depois, para
//! o que sobrar, a página do próprio item (a figura do `og:image`, só se o título da página for o nome procurado). Só
//! figura do `cdn.poe2db.tw`, de `Art/2DItems/`, e só se for WebP de verdade: os bytes ficam como o site entrega, como
//! as das bases do Craft (o comando `craft`, em `craft.rs`). Item novo da liga, que o PoE2DB ainda não tem, fica sem
//! figura e aparece no resumo.
//!
//! As bases do Craft já têm figura em `icons/bases/`: entram no mapa sem download, para a janela de preço achar a figura
//! de um item raro pela base. Nome que já está no mapa não muda (o do poe.ninja fica), e arquivo que já existe não é
//! pedido de novo.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::fs;
use std::sync::{LazyLock, Mutex};

use regex::Regex;
use serde_json::{Map, Value};

use crate::base::{codificar_url, gravar_json, ler_json, pausa, texto_do_html, titulo_do_poe2db, Http, Pastas, Recuo};
use crate::base::Resultado;
use crate::icones::{gravar, ja_existe};

const LISTA_DO_TRADE: &str = "https://www.pathofexile.com/api/trade2/data/items";
const POE2DB: &str = "https://poe2db.tw/us/";
/// O começo de toda figura aceita: a arte dos itens no CDN do PoE2DB.
const FIGURAS: &str = "https://cdn.poe2db.tw/image/Art/2DItems/";
const PASTA: &str = "icons/poe2db";

/// As páginas de lista do PoE2DB: cada cartão traz o nome e a figura de um item. As classes do Craft ficam de fora (as
/// bases delas já têm figura), menos as de armadura e escudo, que também listam os únicos daquela peça.
const PAGINAS: [&str; 26] = [
    "Unique_item",
    "Flasks",
    "Life_Flasks",
    "Mana_Flasks",
    "Charms",
    "Jewels",
    "Waystones",
    "Tablet",
    "Relics",
    "Wombgifts",
    "Stackable_Currency",
    "Lineage_Supports",
    "Support_Gems",
    "Daggers",
    "Claws",
    "One_Hand_Axes",
    "Two_Hand_Axes",
    "One_Hand_Swords",
    "Two_Hand_Swords",
    "Flails",
    "Traps",
    "Body_Armours",
    "Helmets",
    "Gloves",
    "Boots",
    "Shields",
];

/// Entre um pedido e outro ao poe2db.tw (a mesma pausa do comando `nomes`).
const PAUSA_MS: u64 = 600;
/// Quantos downloads de figura ao mesmo tempo, do CDN.
const DOWNLOADS_JUNTOS: usize = 4;

/// Um item do site de trade.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Alvo {
    nome: String,
    /// A seção do site (`weapon`, `gem`, `currency`...), para o resumo.
    grupo: String,
}

impl Alvo {
    fn chave(&self) -> String {
        self.nome.to_lowercase()
    }
}

pub fn importar(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let caminho = pastas.ler("data/icons.json");
    let mut icones = ler_json(&caminho)?;
    let mut nomes: Map<String, Value> = icones["names"].as_object().cloned().unwrap_or_default();
    let antes = nomes.len();

    let mut do_craft = 0;
    for (nome, img) in bases_do_craft(pastas)? {
        if !img.is_empty() && ja_existe(pastas, &img) && !nomes.contains_key(&nome.to_lowercase()) {
            nomes.insert(nome.to_lowercase(), Value::from(img));
            do_craft += 1;
        }
    }
    println!("{do_craft} bases do Craft entram no mapa, com a figura que já tinham");

    let lista = http.json(LISTA_DO_TRADE)?;
    let todos = alvos(&lista);
    let faltam: Vec<Alvo> = todos.iter().filter(|a| !nomes.contains_key(&a.chave())).cloned().collect();
    println!("{} itens no site de trade, {} sem figura", todos.len(), faltam.len());

    let mut nas_listas: HashMap<String, String> = HashMap::new();
    for slug in PAGINAS {
        match http.texto(&format!("{POE2DB}{slug}")) {
            Ok(Some(html)) => {
                let cartoes = cartoes(&html);
                println!("{slug} {}", cartoes.len());
                for (nome, figura) in cartoes {
                    nas_listas.entry(nome.to_lowercase()).or_insert(figura);
                }
            }
            Ok(None) => println!("ERRO {slug}: a página não existe"),
            Err(erro) => println!("ERRO {slug} {erro}"),
        }
        pausa(PAUSA_MS);
    }

    let mut achadas: Vec<(String, String)> = Vec::new();
    let mut sem_lista: Vec<&Alvo> = Vec::new();
    for alvo in &faltam {
        match nas_listas.get(&alvo.chave()) {
            Some(figura) => achadas.push((alvo.chave(), figura.clone())),
            None => sem_lista.push(alvo),
        }
    }
    println!("{} achados nas listas; {} vão pela página do item", achadas.len(), sem_lista.len());

    let mut sem_figura: Vec<&Alvo> = Vec::new();
    for (i, alvo) in sem_lista.iter().enumerate() {
        let figura = match http.texto(&format!("{POE2DB}{}", endereco_do_item(&alvo.nome))) {
            Ok(Some(html)) => figura_da_pagina(&html, &alvo.nome),
            Ok(None) => None,
            Err(erro) => {
                println!("ERRO {} {erro}", alvo.nome);
                None
            }
        };
        match figura {
            Some(figura) => achadas.push((alvo.chave(), figura)),
            None => sem_figura.push(alvo),
        }
        pausa(PAUSA_MS);
        if (i + 1) % 50 == 0 {
            println!("{} de {} páginas de item", i + 1, sem_lista.len());
        }
    }

    let enderecos: BTreeSet<String> = achadas.iter().map(|(_, figura)| figura.clone()).collect();
    let (novas, falhas) = baixar(pastas, http, enderecos);
    for (chave, figura) in achadas {
        let Some(arquivo) = nome_de_arquivo(&figura) else { continue };
        let relativo = format!("{PASTA}/{arquivo}");
        if falhas.contains(&figura) || !ja_existe(pastas, &relativo) {
            continue;
        }
        nomes.entry(chave).or_insert(Value::from(relativo));
    }

    let depois = nomes.len();
    icones["names"] = Value::Object(nomes);
    gravar_json(&pastas.gravar("data/icons.json"), &icones, Recuo::Compacto)?;
    println!("{} nomes a mais no mapa ({antes} → {depois}), {novas} figuras baixadas agora", depois - antes);

    let mut por_grupo: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for alvo in &sem_figura {
        por_grupo.entry(alvo.grupo.as_str()).or_default().push(alvo.nome.as_str());
    }
    for (grupo, nomes) in por_grupo {
        println!("sem figura no PoE2DB ({grupo}, {}): {}", nomes.len(), nomes.join(", "));
    }
    Ok(())
}

/// Os itens da lista do site de trade, sem repetir nome e sem os de teste (`[DNT] ...`).
fn alvos(lista: &Value) -> Vec<Alvo> {
    let mut vistos = HashSet::new();
    let mut saida = Vec::new();
    for grupo in lista["result"].as_array().into_iter().flatten() {
        let id = grupo["id"].as_str().unwrap_or_default();
        for entrada in grupo["entries"].as_array().into_iter().flatten() {
            let unico = entrada["flags"]["unique"].as_bool() == Some(true);
            let nome = if unico { entrada["name"].as_str() } else { entrada["type"].as_str() };
            let Some(nome) = nome.map(str::trim).filter(|n| !n.is_empty() && !n.starts_with('[')) else { continue };
            if vistos.insert(nome.to_lowercase()) {
                saida.push(Alvo { nome: nome.to_owned(), grupo: id.to_owned() });
            }
        }
    }
    saida
}

/// O nome e a figura de cada base das classes do Craft (`data/craft/*.json`).
fn bases_do_craft(pastas: &Pastas) -> Resultado<Vec<(String, String)>> {
    let mut arquivos: Vec<_> = fs::read_dir(pastas.ler("data/craft"))?
        .flatten()
        .map(|entrada| entrada.path())
        .filter(|caminho| caminho.extension().is_some_and(|e| e == "json"))
        .filter(|caminho| caminho.file_stem().is_some_and(|nome| nome != "index"))
        .collect();
    arquivos.sort();
    let mut saida = Vec::new();
    for arquivo in arquivos {
        for base in ler_json(&arquivo)?["bases"].as_array().into_iter().flatten() {
            if let (Some(nome), Some(img)) = (base["name"].as_str(), base["img"].as_str()) {
                saida.push((nome.to_owned(), img.to_owned()));
            }
        }
    }
    Ok(saida)
}

/// Os cartões de uma página de lista do PoE2DB: a figura vem no primeiro bloco do cartão, e o nome no primeiro link do
/// segundo (no único, o `uniqueName`, sem a base que vem junto). Cartão sem figura aceita fica de fora.
fn cartoes(html: &str) -> Vec<(String, String)> {
    static FIGURA: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<img[^>]*src="(https://cdn\.poe2db\.tw/image/Art/2DItems/[^"]+)""#).expect("padrão fixo"));
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)<a [^>]*href="[^"]*"[^>]*>(.*?)</a>"#).expect("padrão fixo"));
    static UNICO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?s)<span class="uniqueName">(.*?)</span>"#).expect("padrão fixo"));
    let mut saida = Vec::new();
    for peca in html.split(r#"<div class="flex-shrink-0">"#).skip(1) {
        let (cabeca, resto) = peca.split_once("</div>").unwrap_or((peca, ""));
        let Some(figura) = FIGURA.captures(cabeca).map(|c| c[1].to_owned()).filter(|f| figura_aceita(f)) else {
            continue;
        };
        let Some(link) = LINK.captures(resto) else { continue };
        let corpo = link.get(1).map_or("", |m| m.as_str());
        let nome = UNICO.captures(corpo).and_then(|c| c.get(1)).map_or(corpo, |m| m.as_str());
        let nome = texto_do_html(nome);
        if !nome.is_empty() {
            saida.push((nome, figura));
        }
    }
    saida
}

/// A figura da página de um item (o `og:image`), só se a página for mesmo a do item procurado.
fn figura_da_pagina(html: &str, nome: &str) -> Option<String> {
    static OG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<meta property="og:image" content="([^"]+)""#).expect("padrão fixo"));
    let titulo = titulo_do_poe2db(html)?;
    if titulo.to_lowercase() != nome.to_lowercase() {
        return None;
    }
    OG.captures(html).map(|c| c[1].to_owned()).filter(|f| figura_aceita(f))
}

/// Só a arte dos itens no CDN do PoE2DB, em WebP, sem nada depois do nome do arquivo.
fn figura_aceita(endereco: &str) -> bool {
    endereco
        .strip_prefix(FIGURAS)
        .and_then(|resto| resto.strip_suffix(".webp"))
        .is_some_and(|resto| !resto.is_empty() && !resto.contains("..") && !resto.contains(['?', '#', '"']))
}

/// `Weapons/OneHandWeapons/Daggers/Dagger01.webp` → `weapons-onehandweapons-daggers-dagger01.webp`: o caminho inteiro,
/// para duas figuras de pastas diferentes com o mesmo nome não se misturarem.
fn nome_de_arquivo(endereco: &str) -> Option<String> {
    if !figura_aceita(endereco) {
        return None;
    }
    let caminho = endereco.strip_prefix(FIGURAS)?.strip_suffix(".webp")?;
    let nome: String = caminho
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '/' => '-',
            c if c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c) => c,
            _ => '_',
        })
        .collect();
    Some(format!("{nome}.webp"))
}

/// O endereço da página de um item no PoE2DB: sem apóstrofo (`Wylund's Stake` → `Wylunds_Stake`), espaço vira `_`.
fn endereco_do_item(nome: &str) -> String {
    codificar_url(&nome.replace(['\'', '’'], "").replace(' ', "_"))
}

pub(crate) fn e_webp(bytes: &[u8]) -> bool {
    bytes.len() >= 100 && bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP".as_slice())
}

/// Baixa as figuras que ainda não estão na pasta. Devolve quantas vieram agora e os endereços que falharam.
fn baixar(pastas: &Pastas, http: &Http, enderecos: BTreeSet<String>) -> (usize, HashSet<String>) {
    let fila: Mutex<VecDeque<String>> = Mutex::new(enderecos.into_iter().collect());
    let novas = Mutex::new(0usize);
    let falhas = Mutex::new(HashSet::new());
    // A trava da fila é solta dentro do `and_then`, antes do download: as linhas baixam ao mesmo tempo.
    let proxima = || fila.lock().ok().and_then(|mut fila| fila.pop_front());
    std::thread::scope(|escopo| {
        for _ in 0..DOWNLOADS_JUNTOS {
            escopo.spawn(|| {
                while let Some(endereco) = proxima() {
                    let Some(arquivo) = nome_de_arquivo(&endereco) else { continue };
                    let relativo = format!("{PASTA}/{arquivo}");
                    if ja_existe(pastas, &relativo) {
                        continue;
                    }
                    let baixado = http.bytes(&endereco).and_then(|bytes| {
                        if e_webp(&bytes) {
                            gravar(pastas, &relativo, &bytes)
                        } else {
                            Err(format!("não é WebP ({} bytes)", bytes.len()).into())
                        }
                    });
                    match baixado {
                        Ok(()) => {
                            if let Ok(mut novas) = novas.lock() {
                                *novas += 1;
                            }
                        }
                        Err(erro) => {
                            println!("ERRO {endereco} {erro}");
                            if let Ok(mut falhas) = falhas.lock() {
                                falhas.insert(endereco);
                            }
                        }
                    }
                    pausa(100);
                }
            });
        }
    });
    (novas.into_inner().unwrap_or_default(), falhas.into_inner().unwrap_or_default())
}

#[cfg(test)]
mod testes {
    use super::*;

    const UNICO: &str = r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="UniqueItems UniqueItem" data-hover="?s=x" href="The_Wicked_Quill"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Weapons/OneHandWeapons/Wands/Uniques/TheWickedQuill.webp" alt="TheWickedQuill" class="w1" /></a></div><div class="flex-grow-1 ms-2"><div><a class="UniqueItem" data-hover="?s=x" href="/us/The_Wicked_Quill"><span class="uniqueName">The Wicked Quill</span> <span class="uniqueTypeLine">Withered Wand</span></a></div><div>Wands</div></div></div></div>"#;
    const BASE: &str = r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="whiteitem Dagger" href="Glass_Shank"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Weapons/OneHandWeapons/Daggers/Basetypes/Dagger01.webp" alt="Dagger01" class="w1" /></a></div><div class="flex-grow-1 ms-2"><a class="whiteitem Dagger" href="Glass_Shank">Glass Shank</a><div><div class="property">Physical Damage: 3-10</div></div></div></div></div>"#;
    /// A moeda traz a figura pequena de novo, dentro do link do nome.
    const MOEDA: &str = r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="item_currency StackableCurrency" href="Blacksmiths_Whetstone"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Currency/CurrencyWeaponQuality.webp" alt="CurrencyWeaponQuality" class="w1" /></a></div><div class="flex-grow-1 ms-2"><a class="item_currency StackableCurrency" href="Blacksmiths_Whetstone"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Currency/CurrencyWeaponQuality.webp" alt="CurrencyWeaponQuality" height="16" />Blacksmith&#39;s Whetstone</a></div></div></div>"#;
    /// A gema da lista traz o ícone da habilidade, que não é a figura do item.
    const GEMA: &str = r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="gem_red" href="/us/Leap_Slam"><img loading="lazy" src="https://cdn.poe2db.tw/image/art/2dart/skillicons/4k/bruteleapslam.webp" alt="bruteleapslam" class="w1" /></a></div><div class="flex-grow-1 ms-2"><div><a class="gem_red" href="/us/Leap_Slam">Leap Slam</a></div></div></div></div>"#;

    #[test]
    fn os_cartoes_dao_o_nome_e_a_figura() {
        let html = format!("<div>{UNICO}{BASE}{MOEDA}{GEMA}</div>");
        assert_eq!(
            cartoes(&html),
            [
                (
                    "The Wicked Quill".to_owned(),
                    "https://cdn.poe2db.tw/image/Art/2DItems/Weapons/OneHandWeapons/Wands/Uniques/TheWickedQuill.webp".to_owned()
                ),
                (
                    "Glass Shank".to_owned(),
                    "https://cdn.poe2db.tw/image/Art/2DItems/Weapons/OneHandWeapons/Daggers/Basetypes/Dagger01.webp".to_owned()
                ),
                (
                    "Blacksmith's Whetstone".to_owned(),
                    "https://cdn.poe2db.tw/image/Art/2DItems/Currency/CurrencyWeaponQuality.webp".to_owned()
                ),
            ]
        );
    }

    #[test]
    fn a_pagina_do_item_so_vale_com_o_titulo_certo() {
        let pagina = |titulo: &str, figura: &str| {
            format!(r#"<html><head><title>{titulo} - PoE2DB, Path of Exile Wiki us</title><meta property="og:image" content="{figura}" /></head></html>"#)
        };
        let runa = "https://cdn.poe2db.tw/image/Art/2DItems/Currency/Expedition2/WardRegenerationNormal.webp";
        assert_eq!(figura_da_pagina(&pagina("Charging Rune", runa), "Charging Rune").as_deref(), Some(runa));
        assert_eq!(figura_da_pagina(&pagina("Charging Rune", runa), "charging rune").as_deref(), Some(runa));
        assert_eq!(figura_da_pagina(&pagina("Inspiration Rune", runa), "Charging Rune"), None, "outra página");
        // O único anunciado que ainda não está nos arquivos do jogo: a figura é a do anúncio, de outro site.
        let anuncio = "https://web.poecdn.com/protected/image/poe2/announcements/items/Beetlebite.png?key=x";
        assert_eq!(figura_da_pagina(&pagina("Beetlebite", anuncio), "Beetlebite"), None);
    }

    #[test]
    fn so_aceita_a_arte_dos_itens_do_cdn() {
        assert!(figura_aceita("https://cdn.poe2db.tw/image/Art/2DItems/Flasks/FlaskLife01.webp"));
        assert!(!figura_aceita("https://cdn.poe2db.tw/image/art/2dart/skillicons/4k/bruteleapslam.webp"));
        assert!(!figura_aceita("https://cdn.poe2db.tw/image/Art/2DItems/Flasks/FlaskLife01.png"));
        assert!(!figura_aceita("https://cdn.poe2db.tw/image/Art/2DItems/../x.webp"));
        assert!(!figura_aceita("https://web.poecdn.com/image/Art/2DItems/Flasks/FlaskLife01.webp"));
        assert!(!figura_aceita("https://cdn.poe2db.tw/image/Art/2DItems/.webp"));
    }

    #[test]
    fn o_arquivo_leva_o_caminho_inteiro() {
        assert_eq!(
            nome_de_arquivo("https://cdn.poe2db.tw/image/Art/2DItems/Weapons/OneHandWeapons/Daggers/Basetypes/Dagger01.webp")
                .as_deref(),
            Some("weapons-onehandweapons-daggers-basetypes-dagger01.webp")
        );
        assert_eq!(
            nome_de_arquivo("https://cdn.poe2db.tw/image/Art/2DItems/Armours/Boots/Uniques/Doryani's Boots.webp").as_deref(),
            Some("armours-boots-uniques-doryani_s_boots.webp")
        );
        assert_eq!(nome_de_arquivo("https://cdn.poe2db.tw/image/Art/2DItems/x.png"), None);
    }

    #[test]
    fn o_endereco_do_item_e_o_do_poe2db() {
        assert_eq!(endereco_do_item("Wylund's Stake"), "Wylunds_Stake");
        assert_eq!(endereco_do_item("Charging Rune"), "Charging_Rune");
        assert_eq!(endereco_do_item("Waystone (Tier 1)"), "Waystone_(Tier_1)");
    }

    #[test]
    fn os_alvos_sao_o_nome_do_unico_e_o_tipo_do_resto() {
        let lista = serde_json::json!({"result": [
            {"id": "weapon", "entries": [
                {"type": "Glass Shank"},
                {"name": "Bluetongue", "type": "Glass Shank", "flags": {"unique": true}},
                {"type": "glass shank"},
            ]},
            {"id": "currency", "entries": [{"type": "[DNT] Not shown to players"}, {"type": " Charging Rune "}]},
        ]});
        let nomes: Vec<(String, String)> = alvos(&lista).into_iter().map(|a| (a.nome, a.grupo)).collect();
        assert_eq!(
            nomes,
            [
                ("Glass Shank".to_owned(), "weapon".to_owned()),
                ("Bluetongue".to_owned(), "weapon".to_owned()),
                ("Charging Rune".to_owned(), "currency".to_owned()),
            ]
        );
    }

    #[test]
    fn webp_de_verdade() {
        let mut webp = b"RIFF\0\0\0\0WEBPVP8X".to_vec();
        webp.resize(200, 0);
        assert!(e_webp(&webp));
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.resize(200, 0);
        assert!(!e_webp(&png));
        assert!(!e_webp(b"RIFF\0\0\0\0WEBP"), "cortado");
    }
}
