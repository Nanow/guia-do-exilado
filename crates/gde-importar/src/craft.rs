//! Os dados do simulador de Craft, do PoE2DB para `assets/data/craft/` (um arquivo por classe de item e o
//! `index.json`), em inglês e em português. Porte (11/12/2026) do `scripts/importar-craft-poe2db.py`, que já era o
//! porte do `scripts/import-poe2db-craft.mjs` do app em Electron (`git show 5968c5e:scripts/import-poe2db-craft.mjs`):
//! o mesmo formato de arquivo, campo a campo e na mesma ordem, e as mesmas regras de leitura, para o motor
//! (`gde-core/src/craft/`) ler as classes sem mudar nada.
//!
//! ```text
//! cargo run -p gde-importar -- craft                    # todas as classes da lista
//! cargo run -p gde-importar -- craft Gloves_str Bows    # só algumas (o índice é refeito do mesmo jeito)
//! cargo run -p gde-importar -- craft --so-indice        # só refaz o index.json com os arquivos que já existem
//! cargo run -p gde-importar -- craft --sem-imagens      # sem baixar as figuras das bases
//! cargo run -p gde-importar -- craft --cache <pasta>    # onde guardar as páginas baixadas
//! ```
//!
//! Cada página de classe do PoE2DB (ex.: `/us/Bows`) traz um objeto JSON `new ModsView({...})` com os modificadores
//! (tier a tier: nível, peso, família, texto com faixas), as essências, os profanados, os soquetáveis e as outras
//! fontes, e a lista de bases em HTML. A página em português (`/br/Bows`; até o fim de 2026 era `/pt/Bows`, que em
//! 02/01/2027 já respondia 404) dá os textos traduzidos: as linhas são
//! pareadas pela posição e conferidas pelo nível e pela família; a que não confere é procurada pela família, pelo lado,
//! pelo nível e pelos números do texto (ver [`parear`]), e só a que não for achada fica sem português (a essência e a
//! liga ainda ganham o português que outra classe já tinha para a mesma linha: [`PortuguesDasOutras`]; e a linha que a
//! página em português manda em inglês fica com o português do arquivo de antes: [`portugues_de_antes`]). Nas classes
//! de [`MODIFICADORES_DE_ANTES`], os modificadores ficam os do arquivo de antes e o resto vem da página. As páginas
//! ficam guardadas na pasta de `--cache` (sem ela, numa pasta temporária do sistema; nunca dentro do projeto) e há
//! uma pausa de 1,5 s antes de cada pedido à rede. Fonte creditada no app e no NOTICE.md: PoE2DB (poe2db.tw). Os pesos
//! são os do arquivo do jogo que o site publica.
//!
//! **As figuras das bases** vão para `assets/icons/bases/` (o cartão do item da bancada as mostra, embutidas no
//! executável): só a que ainda não existe é baixada, só do `cdn.poe2db.tw`, com a mesma pausa, e só fica se for um
//! WebP de verdade. Falha vira aviso. O `img` de cada base guarda o caminho local (`icons/bases/...webp`); sem rede, o
//! caminho fica assim mesmo e o teste `toda_base_do_craft_tem_a_figura` (gde-ui) aponta o arquivo que falta.
//!
//! **Uma classe que falha não para as outras** (página que não existe, página sem bases, página sem modificadores): o
//! arquivo que já existia fica como estava, o erro aparece como `ERRO <slug>: ...`, o índice é refeito com as classes
//! que têm arquivo e o comando sai com erro no fim.
//!
//! # O id de cada modificador
//!
//! É a única regra que mudou no porte. Até a importação de 02/12/2026 o id saía do `hover` da linha, que trazia o
//! endereço do modificador nos dados do jogo (o fim dele era o id: `Dexterity1`). Com a 1.0 o PoE2DB passou a mandar o
//! `hover` ofuscado (`"hover":"?s=LZ4ujEwczH6dppHQ43lqeKNgyyzg%2BynDaE%3D"`): o id sairia ilegível e trocaria a cada
//! mudança do site. Este importador **não tenta decodificar o `hover`**; o id sai do que a própria linha diz:
//!
//! - a linha que traz `Code` não vazio usa o `Code`: `Strength2`. Até 21/12/2026 eram as das essências e das ligas e
//!   as de algumas fontes (as do Thrud's Might, `destruction`); em 22/12/2026 o `Code` sumiu das páginas, e essas
//!   linhas também ganham o id montado. O id só vale dentro do arquivo da classe: nada o grava na config;
//! - as outras ganham um id montado, `<lista>:<família>:<gen>:<nível>`. A `<lista>` não aparece (nem os dois-pontos
//!   dela) nos modificadores normais, e é `Essence`, `Emotion`, `Desecrated` ou o id da fonte (`soul`, `corrupted`,
//!   `sacrifice`...) nas outras listas; a `<família>` é a primeira de `ModFamilyList` (`x` se não houver); o `<gen>` é
//!   o `ModGenerationTypeID` (1 prefixo, 2 sufixo); o `<nível>` é o `Level`. Ex.: `Intelligence:2:1`,
//!   `Essence:SpellSkillLevel:1:72`, `corrupted:IncreasedMana:5:1`;
//! - o id é **único no arquivo inteiro da classe**, todas as listas juntas: o motor acha a linha pelo id e soma as
//!   chances por ele, e duas linhas com o mesmo id virariam uma só. Quando repete, a segunda ganha `#2`, a terceira
//!   `#3`, na ordem da página, que é a do arquivo: os `mods`, as essências (`essence` e depois `perfect_essence`), os
//!   `desecrated` e as `sources`. A linha que o filtro dos `mods` deixa de fora não conta para a numeração.
//!
//! # O peso provisório
//!
//! O modificador que chega num patch vem do PoE2DB com `"DropChance":1` em número ("pode sair"), sem o peso de
//! verdade. Nos modificadores normais, a linha assim que não é da classe fica de fora, e a que é ganha um peso estimado
//! pelos dados de antes e a marca `"est":true`: as regras e o porquê estão em [`crate::pesos`]. Os dados de antes são
//! os arquivos de `assets/data/craft/` como estão na hora (ou os da pasta de `--pesos-de`).

use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::{Captures, Regex};
use serde::Serialize;
use serde_json::Value;

use crate::base::{self, hoje, ler_json, pausa, Http, Pastas, Resultado};
use crate::pesos::{self, Pesos};
use crate::figuras::e_webp;
use crate::icones::{gravar, ja_existe};

const POE2DB: &str = "https://poe2db.tw/";
/// O começo de toda figura aceita.
const CDN: &str = "https://cdn.poe2db.tw/";
const PASTA: &str = "data/craft";
const PASTA_DAS_FIGURAS: &str = "icons/bases";
/// Antes de cada pedido à rede (página ou figura), como no script antigo.
const PAUSA_MS: u64 = 1500;
/// A pasta das páginas quando não vem `--cache`, dentro da pasta temporária do sistema.
const CACHE_PADRAO: &str = "gde-importar-cache-poe2db";
/// As figuras das bases têm dezenas de KB; maior que isto não é figura de base.
const MAIOR_FIGURA: usize = 5_000_000;
/// Quanto da página vale como lista de bases quando ela não tem a calculadora (`id="ModifiersCalc"`) para marcar o fim.
const MAIOR_BLOCO_DE_BASES: usize = 400_000;

// ─────────────────────────────── as classes ───────────────────────────────

/// Uma classe de item: o slug da página do PoE2DB, o grupo (decide os ossos), o tipo (decide os soquetes) e o atributo,
/// quando a página é por atributo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Classe {
    slug: &'static str,
    group: &'static str,
    kind: &'static str,
    attr: &'static str,
}

const fn classe(slug: &'static str, group: &'static str, kind: &'static str, attr: &'static str) -> Classe {
    Classe { slug, group, kind, attr }
}

/// O grupo dos jewels.
const JEWEL: &str = "jewel";

/// As 13 primeiras são as do app em Electron; as outras são a expansão de 02/12/2026 e, no fim, as quatro classes que
/// chegaram com a 1.0 do jogo (11/12/2026) e os oito jewels (02/01/2027). A ordem é a do `index.json`.
///
/// Cada jewel é uma classe daqui porque tem a pool dele, numa página que é a do **item** (`/us/Ruby`), e não a da classe:
/// a base sai do cartão do item ([`base_do_item`]).
///
/// Os três escudos eram `Shields_str`, `Shields_str_dex` e `Shields_str_int` (uma classe só, com a página dividida
/// pelo atributo) até a 1.0, que os fez três classes: Tower Shields, Targes e Crest Shields. Em 11/12/2026 as páginas
/// novas do PoE2DB ainda não tinham a calculadora de modificadores: os arquivos são os de antes, com o nome novo, e
/// a importação deles dá erro até o site publicar.
const CLASSES: [Classe; 55] = [
    classe("Bows", "weapon", "bow", ""),
    classe("Rings", "jewellery", "ring", ""),
    classe("Amulets", "jewellery", "amulet", ""),
    classe("Belts", "jewellery", "belt", ""),
    classe("Body_Armours_str", "armour", "body", "str"),
    classe("Body_Armours_dex", "armour", "body", "dex"),
    classe("Body_Armours_int", "armour", "body", "int"),
    classe("Body_Armours_str_dex", "armour", "body", "str_dex"),
    classe("Body_Armours_str_int", "armour", "body", "str_int"),
    classe("Body_Armours_dex_int", "armour", "body", "dex_int"),
    classe("Tower_Shields", "offhand", "shield", ""),
    classe("Targes", "offhand", "shield", ""),
    classe("Crest_Shields", "offhand", "shield", ""),
    classe("Helmets_str", "armour", "helmet", "str"),
    classe("Helmets_dex", "armour", "helmet", "dex"),
    classe("Helmets_int", "armour", "helmet", "int"),
    classe("Helmets_str_dex", "armour", "helmet", "str_dex"),
    classe("Helmets_str_int", "armour", "helmet", "str_int"),
    classe("Helmets_dex_int", "armour", "helmet", "dex_int"),
    classe("Gloves_str", "armour", "gloves", "str"),
    classe("Gloves_dex", "armour", "gloves", "dex"),
    classe("Gloves_int", "armour", "gloves", "int"),
    classe("Gloves_str_dex", "armour", "gloves", "str_dex"),
    classe("Gloves_str_int", "armour", "gloves", "str_int"),
    classe("Gloves_dex_int", "armour", "gloves", "dex_int"),
    classe("Boots_str", "armour", "boots", "str"),
    classe("Boots_dex", "armour", "boots", "dex"),
    classe("Boots_int", "armour", "boots", "int"),
    classe("Boots_str_dex", "armour", "boots", "str_dex"),
    classe("Boots_str_int", "armour", "boots", "str_int"),
    classe("Boots_dex_int", "armour", "boots", "dex_int"),
    classe("Bucklers", "offhand", "buckler", "dex"),
    classe("Foci", "offhand", "focus", "int"),
    classe("Quivers", "offhand", "quiver", ""),
    classe("Wands", "weapon", "wand", ""),
    classe("Staves", "weapon", "staff", ""),
    classe("Sceptres", "weapon", "sceptre", ""),
    classe("One_Hand_Maces", "weapon", "onemace", ""),
    classe("Two_Hand_Maces", "weapon", "twomace", ""),
    classe("Quarterstaves", "weapon", "quarterstaff", ""),
    classe("Crossbows", "weapon", "crossbow", ""),
    classe("Spears", "weapon", "spear", ""),
    classe("Talismans", "weapon", "talisman", ""),
    classe("One_Hand_Swords", "weapon", "onesword", ""),
    classe("Two_Hand_Swords", "weapon", "twosword", ""),
    classe("Daggers", "weapon", "dagger", ""),
    classe("Traps", "weapon", "trap", ""),
    classe("Ruby", JEWEL, "jewel", ""),
    classe("Emerald", JEWEL, "jewel", ""),
    classe("Sapphire", JEWEL, "jewel", ""),
    classe("Diamond", JEWEL, "jewel", ""),
    classe("Time-Lost_Ruby", JEWEL, "timelost", ""),
    classe("Time-Lost_Emerald", JEWEL, "timelost", ""),
    classe("Time-Lost_Sapphire", JEWEL, "timelost", ""),
    classe("Time-Lost_Diamond", JEWEL, "timelost", ""),
];

/// As outras fontes de modificador: a lista do `ModsView` e o id que ela ganha no arquivo.
const FONTES: [(&str, &str); 12] = [
    ("soul", "soul"),
    ("destruction", "destruction"),
    ("chronomancy", "chronomancy"),
    ("marksman", "marksman"),
    ("decay", "decay"),
    ("berserking", "berserking"),
    ("breach_otherworldly", "otherworldly"),
    ("breach_minion", "genesis_minion"),
    ("breach_caster", "genesis_caster"),
    ("corrupted", "corrupted"),
    ("corruption_upgrade", "sacrifice"),
    // Os Bloodmarks da 1.0 do jogo, que um Bloodvial põe no lugar de um sufixo (a lista chegou ao site em 13/12/2026).
    ("bloodmark", "bloodmark"),
];

/// As fontes que ficam em inglês também na página em português: o mantenedor pediu (14/12/2026) os Bloodmarks em inglês,
/// por enquanto, e em 16/12/2026 o PoE2DB passou a ter a lista em português. Para traduzi-los, tirar o nome daqui e
/// importar de novo.
const FONTES_EM_INGLES: [&str; 1] = ["bloodmark"];

/// As classes cuja calculadora o PoE2DB ainda não tem inteira: os modificadores (`mods`) ficam os do arquivo de antes, e
/// o resto da classe (bases, essências, ligas, profanados, soquetáveis e outras fontes) vem da página.
///
/// São os três escudos que a 1.0 do jogo separou. Em 14/12/2026 a calculadora deles veio sem os modificadores de
/// armadura e de atributo e sem peso, e só as bases foram trocadas ([`trocar_bases`]). Em 26/12/2026 a lista de
/// modificadores continuava assim (16 famílias na página, contra 20 a 22 no arquivo), mas o resto das páginas já era o
/// do jogo: as runas com os valores da 1.0 e os Bloodmarks do Bloodvial of Eldra, que a 1.0.1 deu aos escudos. O resumo
/// da importação diz quantas famílias a página e o arquivo têm: tirar a classe daqui quando a página tiver as que faltam.
const MODIFICADORES_DE_ANTES: [&str; 3] = ["Tower_Shields", "Targes", "Crest_Shields"];

/// As listas do `ModsView` que viram `mods`, `essences`/`alloys`, `emotions`, `desecrated` e `sockets` (as das fontes
/// estão em [`FONTES`]). Lista com linhas fora destas aparece no resumo da classe, para quem mantém o app saber que existe.
const LISTAS_LIDAS: [&str; 6] = ["normal", "essence", "perfect_essence", "liquid", "desecrated", "socketable"];

// ─────────────────────────────── o formato do arquivo ───────────────────────────────

// A ordem dos campos é a do arquivo: não mudar sem mudar o motor (`gde-core/src/craft/mod.rs`).

#[derive(Debug, Serialize)]
struct DadosDaClasse {
    slug: &'static str,
    group: &'static str,
    kind: &'static str,
    attr: &'static str,
    code: String,
    title: Bilingue,
    bases: Vec<Base>,
    mods: Vec<Linha>,
    essences: Vec<Linha>,
    alloys: Vec<Linha>,
    /// O que cada Liquid Emotion garante no jewel (a lista `liquid`). As outras classes não têm, e o campo não sai no
    /// arquivo delas.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    emotions: Vec<Linha>,
    desecrated: Vec<Linha>,
    sockets: Vec<Soquetavel>,
    sources: Vec<Fonte>,
}

#[derive(Debug, Serialize)]
struct Bilingue {
    en: String,
    pt: String,
}

#[derive(Debug, Serialize)]
struct Base {
    name: String,
    img: String,
    props: Vec<String>,
    req: String,
    lvl: u32,
    implicit: Vec<String>,
    pt: String,
    #[serde(rename = "ptProps")]
    pt_props: Vec<String>,
    #[serde(rename = "ptImplicit")]
    pt_implicit: Vec<String>,
}

/// Um tier de uma família. `name` só nos normais, nos profanados e nas fontes; `lord` só nos profanados; `vials` só
/// nos Bloodmarks; os campos da essência só nas essências.
#[derive(Debug, Serialize)]
struct Linha {
    id: String,
    fam: String,
    #[serde(rename = "gen")]
    lado: Value,
    lvl: Value,
    w: Value,
    tags: Vec<String>,
    en: String,
    pt: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<NomeDaLinha>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lord: Option<String>,
    /// Nos Bloodmarks, de qual Bloodvial a linha sai ([`donos_do_bloodmark`]).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    vials: Vec<String>,
    #[serde(flatten)]
    essencia: Option<DaEssencia>,
    /// O peso é estimado ([`crate::pesos`]): a página só dizia que o modificador pode sair.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    est: bool,
}

/// O `Name` da linha como a página o manda (nos normais, o afixo: "of the Mongoose").
#[derive(Debug, Serialize)]
struct NomeDaLinha {
    en: Value,
    pt: Value,
}

#[derive(Debug, Serialize)]
struct DaEssencia {
    essence: Bilingue,
    perfect: bool,
    alloy: bool,
    removes: bool,
    req: Value,
    items: Vec<Value>,
}

#[derive(Debug, Serialize)]
struct Soquetavel {
    name: Bilingue,
    fam: String,
    en: String,
    pt: String,
}

#[derive(Debug, Serialize)]
struct Fonte {
    id: &'static str,
    title: Bilingue,
    rows: Vec<Linha>,
}

#[derive(Debug, Serialize)]
struct Indice {
    source: &'static str,
    generated: String,
    classes: Vec<ClasseDoIndice>,
    tags: BTreeMap<String, NomeNoIndice>,
}

#[derive(Debug, Serialize)]
struct ClasseDoIndice {
    slug: &'static str,
    group: &'static str,
    kind: &'static str,
    attr: &'static str,
    title: Value,
    bases: usize,
}

/// O nome de uma etiqueta no índice: o que já estava no arquivo volta como estava; o desta importação, nos dois
/// idiomas.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum NomeNoIndice {
    Antigo(Value),
    Novo(Bilingue),
}

// ─────────────────────────────── o comando ───────────────────────────────

#[derive(Debug, Default, PartialEq, Eq)]
struct Opcoes {
    cache: Option<PathBuf>,
    /// A pasta com os arquivos de classe de antes, de onde sai o peso estimado; sem ela, a de `assets/`.
    pesos_de: Option<PathBuf>,
    sem_imagens: bool,
    so_indice: bool,
    /// Só troca as bases no arquivo que já existe ([`trocar_bases`]).
    so_bases: bool,
    slugs: Vec<String>,
}

fn opcoes(parametros: &[String]) -> Resultado<Opcoes> {
    let mut opcoes = Opcoes::default();
    let mut lista = parametros.iter();
    while let Some(parametro) = lista.next() {
        match parametro.as_str() {
            "--cache" => opcoes.cache = Some(PathBuf::from(lista.next().ok_or("--cache precisa de uma pasta")?)),
            "--pesos-de" => {
                opcoes.pesos_de = Some(PathBuf::from(lista.next().ok_or("--pesos-de precisa de uma pasta")?));
            }
            "--sem-imagens" => opcoes.sem_imagens = true,
            "--so-indice" => opcoes.so_indice = true,
            "--so-bases" => opcoes.so_bases = true,
            outra if outra.starts_with("--") => {
                return Err(format!("craft não tem a opção {outra} (veja --help)").into());
            }
            slug if CLASSES.iter().any(|classe| classe.slug == slug) => opcoes.slugs.push(slug.to_owned()),
            slug => return Err(format!("craft não tem a classe {slug} (a lista está em CLASSES, no craft.rs)").into()),
        }
    }
    Ok(opcoes)
}

pub fn importar(pastas: &Pastas, http: &Http, parametros: &[String]) -> Resultado<()> {
    let opcoes = opcoes(parametros)?;
    let mut nomes = NomesDasEtiquetas::default();
    if opcoes.so_indice {
        return indice(pastas, &nomes);
    }
    let cache = opcoes.cache.unwrap_or_else(|| std::env::temp_dir().join(CACHE_PADRAO));
    println!("páginas guardadas em {} (a que já está lá não é pedida de novo)", cache.display());
    // Os pesos e o português de antes são lidos agora, antes de qualquer arquivo ser trocado.
    let pasta_de_antes = pastas.ler(&format!("{PASTA}/index.json")).parent().map(Path::to_path_buf).unwrap_or_default();
    let de_antes = DeAntes {
        pesos: Pesos::ler(opcoes.pesos_de.as_deref().unwrap_or(&pasta_de_antes)),
        portugues: PortuguesDasOutras::ler(&pasta_de_antes),
    };
    // Sempre na ordem da lista, como o índice.
    let pedida = |classe: &&Classe| opcoes.slugs.is_empty() || opcoes.slugs.iter().any(|slug| slug == classe.slug);
    let mut erros = 0;
    for classe in CLASSES.iter().filter(pedida) {
        let importada = if opcoes.so_bases {
            trocar_bases(classe, pastas, http, &cache, !opcoes.sem_imagens)
        } else {
            importar_classe(classe, pastas, http, &cache, !opcoes.sem_imagens, &mut nomes, &de_antes)
        };
        match importada {
            Ok(resumo) => println!("{resumo}"),
            Err(erro) => {
                erros += 1;
                println!("ERRO {}: {erro}", classe.slug);
            }
        }
    }
    indice(pastas, &nomes)?;
    match erros {
        0 => Ok(()),
        1 => Err("1 classe com erro (o arquivo dela, se existia, ficou como estava)".into()),
        n => Err(format!("{n} classes com erro (os arquivos delas, se existiam, ficaram como estavam)").into()),
    }
}

/// Uma página de classe: a do cache, ou a do site, que fica guardada para a próxima vez.
fn pagina(cache: &Path, http: &Http, idioma: &str, slug: &str) -> Resultado<String> {
    let arquivo = cache.join(format!("{idioma}_{slug}.html"));
    if arquivo.exists() {
        return Ok(fs::read_to_string(&arquivo).map_err(|e| format!("{}: {e}", arquivo.display()))?);
    }
    pausa(PAUSA_MS);
    let url = format!("{POE2DB}{idioma}/{slug}");
    let corpo = http.texto(&url)?.ok_or_else(|| format!("{url}: o site respondeu com erro (a página não existe?)"))?;
    // Página sem a calculadora (um aviso do site, uma classe que mudou de nome) não fica guardada: na próxima vez o
    // pedido é feito de novo.
    if corpo.contains(MODS_VIEW) {
        fs::create_dir_all(cache).map_err(|e| format!("{}: {e}", cache.display()))?;
        fs::write(&arquivo, &corpo).map_err(|e| format!("{}: {e}", arquivo.display()))?;
    }
    Ok(corpo)
}

fn importar_classe(
    classe: &Classe,
    pastas: &Pastas,
    http: &Http,
    cache: &Path,
    com_figuras: bool,
    nomes: &mut NomesDasEtiquetas,
    de_todas: &DeAntes,
) -> Resultado<String> {
    let us = pagina(cache, http, "us", classe.slug)?;
    let pt = pagina(cache, http, "br", classe.slug)?;
    let mut montada = montar(classe, &us, &pt, nomes, &de_todas.pesos)?;
    let de_outra_classe = de_todas.portugues.completar(&mut montada.dados);
    // O arquivo de antes (o da `--saida`, se já houver, ou o de `assets/`), lido antes de ser trocado.
    let de_antes = pastas.ler(&format!("{PASTA}/{}.json", classe.slug));
    let mut guardados = None;
    let (sem_texto, sem_implicito, em_ingles) = if de_antes.exists() {
        let antes = ler_json(&de_antes)?;
        portugues_de_antes_nas_fontes_em_ingles(&mut montada.dados.sources, &antes);
        if MODIFICADORES_DE_ANTES.contains(&classe.slug) {
            guardados = antes["mods"].as_array().cloned();
        }
        (
            textos_de_antes(&mut montada.dados, &antes),
            implicitos_de_antes(&mut montada.dados.bases, &antes),
            portugues_de_antes(&mut montada.dados, &antes),
        )
    } else {
        (0, 0, 0)
    };
    let mut baixadas = 0;
    if com_figuras {
        for figura in &montada.figuras {
            baixadas += usize::from(baixar_figura(pastas, http, figura));
        }
    }
    let destino = pastas.gravar(&format!("{PASTA}/{}.json", classe.slug));
    let dos_guardados = match guardados {
        Some(guardados) => {
            let aviso = aviso_dos_modificadores_de_antes(&guardados, &montada.dados.mods);
            // Os pesos estimados e os de outra classe eram dos modificadores da página, que não entram.
            montada.estimados = [0; 4];
            montada.de_outra_classe = 0;
            let mut dados = serde_json::to_value(&montada.dados)?;
            dados["mods"] = Value::Array(guardados);
            gravar_compacto(&destino, &dados)?;
            Some(aviso)
        }
        None => {
            gravar_compacto(&destino, &montada.dados)?;
            None
        }
    };
    let mut resumo = montada.resumo(baixadas);
    if let Some(aviso) = dos_guardados {
        resumo.push_str(&format!("\n  {aviso}"));
    }
    if em_ingles > 0 {
        resumo.push_str(&format!(
            "\n  em inglês na página em português, ficou o português do arquivo de antes: {em_ingles}"
        ));
    }
    if sem_texto > 0 {
        resumo.push_str(&format!("\n  sem texto em inglês na página, ficou o do arquivo de antes: {sem_texto}"));
    }
    if sem_implicito > 0 {
        resumo.push_str(&format!("\n  {}", aviso_dos_implicitos(sem_implicito)));
    }
    if de_outra_classe > 0 {
        resumo.push_str(&format!(
            "\n  essências e ligas sem português na página, com o texto que outra classe já tinha: {de_outra_classe}"
        ));
    }
    Ok(resumo)
}

/// O que se lê dos arquivos de antes, de todas as classes, antes de qualquer um ser trocado.
struct DeAntes {
    pesos: Pesos,
    portugues: PortuguesDasOutras,
}

/// O português que **outra classe** já tem para a mesma essência ou liga: o texto, pela linha de mesmo id e mesmo
/// inglês, e o nome do material, pelo nome em inglês.
///
/// Visto em 21/12/2026: a 1.0.0c do jogo passou a aceitar nas armadilhas 8 essências e 5 ligas que outras armas já
/// tinham. A página em inglês das armadilhas ganhou as 13 linhas, e a página em português ainda não. São os mesmos
/// modificadores (o mesmo id, o mesmo texto em inglês), e o PoE2DB já os mostra em português na página das outras
/// classes: é esse texto que entra, em vez de a linha ficar em inglês até a página mudar.
#[derive(Debug, Default)]
struct PortuguesDasOutras {
    /// Pelo nome em inglês da essência ou da liga e pelo texto em inglês da linha. Até 21/12/2026 a chave era o id da
    /// linha, que saía do `Code` do PoE2DB; em 22/12/2026 o `Code` sumiu das páginas e o id passou a ser montado, com
    /// outra cara: o id de antes e o de agora não se encontram mais.
    textos: BTreeMap<(String, String), String>,
    /// Por nome em inglês da essência ou da liga.
    nomes: BTreeMap<String, String>,
}

impl PortuguesDasOutras {
    /// Dos arquivos de classe de uma pasta, na ordem dos nomes. O que não abre fica de fora.
    fn ler(pasta: &Path) -> Self {
        let mut das_outras = Self::default();
        let mut caminhos: Vec<PathBuf> = fs::read_dir(pasta)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entrada| entrada.path())
            .filter(|caminho| caminho.extension().is_some_and(|extensao| extensao == "json"))
            .filter(|caminho| caminho.file_stem().is_some_and(|nome| nome != "index"))
            .collect();
        caminhos.sort();
        for caminho in caminhos {
            if let Ok(arquivo) = ler_json(&caminho) {
                das_outras.guardar(&arquivo);
            }
        }
        das_outras
    }

    /// Guarda o que um arquivo de classe tem em português de verdade (não vazio e diferente do inglês). Vale o primeiro.
    fn guardar(&mut self, arquivo: &Value) {
        let linhas = ["essences", "alloys"].into_iter().filter_map(|lista| arquivo[lista].as_array()).flatten();
        for linha in linhas {
            let traduzido = |en: &str, pt: &Value| pt.as_str().filter(|pt| !pt.is_empty() && *pt != en).map(str::to_owned);
            if let (Some(material), Some(en)) = (linha["essence"]["en"].as_str(), linha["en"].as_str()) {
                if let Some(pt) = traduzido(en, &linha["pt"]) {
                    self.textos.entry((material.to_owned(), en.to_owned())).or_insert(pt);
                }
            }
            if let Some(en) = linha["essence"]["en"].as_str() {
                if let Some(pt) = traduzido(en, &linha["essence"]["pt"]) {
                    self.nomes.entry(en.to_owned()).or_insert(pt);
                }
            }
        }
    }

    /// Põe o português na essência e na liga que a classe trouxe sem ele; devolve quantas linhas ganharam o texto.
    fn completar(&self, dados: &mut DadosDaClasse) -> usize {
        let mut quantas = 0;
        for linha in dados.essences.iter_mut().chain(&mut dados.alloys) {
            let material = linha.essencia.as_ref().map(|essencia| essencia.essence.en.clone()).unwrap_or_default();
            if linha.pt.is_empty() {
                if let Some(pt) = self.textos.get(&(material, linha.en.clone())) {
                    linha.pt.clone_from(pt);
                    quantas += 1;
                }
            }
            if let Some(nome) = linha.essencia.as_mut().map(|essencia| &mut essencia.essence) {
                if nome.pt.is_empty() || nome.pt == nome.en {
                    if let Some(pt) = self.nomes.get(&nome.en) {
                        nome.pt.clone_from(pt);
                    }
                }
            }
        }
        quantas
    }
}

fn aviso_dos_implicitos(quantas: usize) -> String {
    format!("bases sem o implícito em português na página, ficou o do arquivo de antes: {quantas}")
}

/// Só as bases de uma classe, no arquivo que já existe: os modificadores e o resto ficam como estavam. É para a classe
/// cuja calculadora o site ainda não tem inteira. Visto em 14/12/2026: a dos Tower Shields e a dos Targes vieram iguais
/// uma à outra, sem os modificadores de armadura e de atributo e sem peso, e a dos Crest Shields, vazia; as bases das
/// três páginas já eram as da 1.0. Importar a classe inteira trocaria os modificadores de antes por essa lista.
fn trocar_bases(classe: &Classe, pastas: &Pastas, http: &Http, cache: &Path, com_figuras: bool) -> Resultado<String> {
    let us = pagina(cache, http, "us", classe.slug)?;
    let pt = pagina(cache, http, "br", classe.slug)?;
    let de_antes = pastas.ler(&format!("{PASTA}/{}.json", classe.slug));
    if !de_antes.exists() {
        return Err("--so-bases troca as bases de um arquivo que já existe, e esta classe ainda não tem um".into());
    }
    let mut dados = ler_json(&de_antes)?;
    let (mut novas, figuras) = bases_da_classe(classe, &us, &pt)?;
    let sem_implicito = implicitos_de_antes(&mut novas, &dados);
    let antes = dados["bases"].as_array().map_or(0, Vec::len);
    let agora = novas.len();
    dados["bases"] = serde_json::to_value(novas)?;
    let mut baixadas = 0;
    if com_figuras {
        for figura in &figuras {
            baixadas += usize::from(baixar_figura(pastas, http, figura));
        }
    }
    gravar_compacto(&pastas.gravar(&format!("{PASTA}/{}.json", classe.slug)), &dados)?;
    let mut resumo = format!("{}: {agora} bases (eram {antes}); os modificadores ficaram como estavam", classe.slug);
    if baixadas > 0 {
        resumo.push_str(&format!("; {baixadas} figuras baixadas"));
    }
    if sem_implicito > 0 {
        resumo.push_str(&format!("\n  {}", aviso_dos_implicitos(sem_implicito)));
    }
    Ok(resumo)
}

/// A base que a página em português manda sem o implícito fica com o implícito em português do arquivo de antes, se o
/// nome e o implícito em inglês são os mesmos, e a função diz quantas foram. Visto em 14/12/2026: a página em português
/// ainda não lista a habilidade que a base concede ("Grants Skill: Raise Shield"), e trocar as bases dos escudos apagaria
/// o "Concede Habilidade: Erguer Escudo" delas. Se o inglês mudou (os Targes passaram a conceder Parry), o português de
/// antes já não serve: fica vazio, e o app mostra o inglês.
fn implicitos_de_antes(bases: &mut [Base], antes: &Value) -> usize {
    let textos = |lista: &Value| -> Vec<String> {
        lista.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let mut de_antes: BTreeMap<(String, Vec<String>), Vec<String>> = BTreeMap::new();
    for base in antes["bases"].as_array().into_iter().flatten() {
        let traduzido = textos(&base["ptImplicit"]);
        if !traduzido.is_empty() {
            de_antes.insert((base["name"].as_str().unwrap_or_default().to_owned(), textos(&base["implicit"])), traduzido);
        }
    }
    let mut quantas = 0;
    for base in bases.iter_mut().filter(|base| base.pt_implicit.is_empty() && !base.implicit.is_empty()) {
        if let Some(traduzido) = de_antes.get(&(base.name.clone(), base.implicit.clone())) {
            base.pt_implicit.clone_from(traduzido);
            quantas += 1;
        }
    }
    quantas
}

/// A linha que a página em inglês manda sem texto fica com o texto em inglês do arquivo de antes, achado pelo id, e a
/// função diz quantas foram. Visto em 13/12/2026: um modificador das luvas (`MarksmanInfluenceMarkSkillLevels2`) veio
/// com o texto vazio na página em inglês e inteiro na página em português, e importar assim apagaria o inglês dele.
fn textos_de_antes(dados: &mut DadosDaClasse, antes: &Value) -> usize {
    let mut de_antes: BTreeMap<&str, &str> = BTreeMap::new();
    let das_fontes = antes["sources"].as_array().into_iter().flatten().flat_map(|fonte| fonte["rows"].as_array());
    let das_listas = ["mods", "essences", "alloys", "emotions", "desecrated"].into_iter().filter_map(|lista| antes[lista].as_array());
    for linha in das_listas.chain(das_fontes).flatten() {
        if let (Some(id), Some(texto)) = (linha["id"].as_str(), linha["en"].as_str().filter(|texto| !texto.is_empty())) {
            de_antes.insert(id, texto);
        }
    }
    let linhas = dados
        .mods
        .iter_mut()
        .chain(&mut dados.essences)
        .chain(&mut dados.alloys)
        .chain(&mut dados.emotions)
        .chain(&mut dados.desecrated)
        .chain(dados.sources.iter_mut().flat_map(|fonte| &mut fonte.rows));
    let mut quantas = 0;
    for linha in linhas.filter(|linha| linha.en.is_empty()) {
        if let Some(texto) = de_antes.get(linha.id.as_str()) {
            linha.en = (*texto).to_owned();
            quantas += 1;
        }
    }
    quantas
}

/// A linha que a página em português manda em inglês (ou sem texto) fica com o português do arquivo de antes, se a lista
/// e o inglês são os mesmos, e a função diz quantas foram. Vale para os modificadores, as essências, as ligas, as
/// emoções, os profanados, os soquetáveis, as outras fontes (menos as de [`FONTES_EM_INGLES`]) e o implícito das bases.
///
/// Visto em 26/12/2026, depois da 1.0.1 do jogo: a página em português passou a mostrar em inglês o "Surpassing chance
/// to Pierce a target" (21 linhas, em dez classes) e o implícito "Fissures Branch an additional time" de dois bordões,
/// que antes vinham traduzidos. O inglês das linhas era o mesmo de antes: reimportar as classes apagaria um português
/// que o app já mostrava.
fn portugues_de_antes(dados: &mut DadosDaClasse, antes: &Value) -> usize {
    let traduzido = |en: &str, pt: &Value| pt.as_str().filter(|pt| !pt.is_empty() && *pt != en).map(str::to_owned);
    let em_ingles = |id: &str| FONTES.iter().any(|(chave, da_fonte)| *da_fonte == id && FONTES_EM_INGLES.contains(chave));
    // Pela lista e pelo texto em inglês. Vale o primeiro.
    let mut de_antes: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut guardar = |lista: &str, linhas: &Value| {
        for linha in linhas.as_array().into_iter().flatten() {
            if let Some(en) = linha["en"].as_str() {
                if let Some(pt) = traduzido(en, &linha["pt"]) {
                    de_antes.entry((lista.to_owned(), en.to_owned())).or_insert(pt);
                }
            }
        }
    };
    for lista in ["mods", "essences", "alloys", "emotions", "desecrated", "sockets"] {
        guardar(lista, &antes[lista]);
    }
    for fonte in antes["sources"].as_array().into_iter().flatten() {
        if let Some(id) = fonte["id"].as_str().filter(|id| !em_ingles(id)) {
            guardar(id, &fonte["rows"]);
        }
    }
    let mut quantas = 0;
    let mut completar = |lista: &str, en: &str, pt: &mut String| {
        if pt.is_empty() || pt == en {
            if let Some(de_antes) = de_antes.get(&(lista.to_owned(), en.to_owned())) {
                pt.clone_from(de_antes);
                quantas += 1;
            }
        }
    };
    let listas = [
        ("mods", &mut dados.mods),
        ("essences", &mut dados.essences),
        ("alloys", &mut dados.alloys),
        ("emotions", &mut dados.emotions),
        ("desecrated", &mut dados.desecrated),
    ];
    for (lista, linhas) in listas {
        for linha in linhas.iter_mut() {
            completar(lista, &linha.en, &mut linha.pt);
        }
    }
    for soquetavel in &mut dados.sockets {
        completar("sockets", &soquetavel.en, &mut soquetavel.pt);
    }
    for fonte in dados.sources.iter_mut().filter(|fonte| !em_ingles(fonte.id)) {
        for linha in &mut fonte.rows {
            completar(fonte.id, &linha.en, &mut linha.pt);
        }
    }
    // O implícito da base, um a um: a página manda a lista inteira, com um deles em inglês.
    let textos = |lista: &Value| -> Vec<String> {
        lista.as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_owned).collect()
    };
    let mut das_bases: BTreeMap<(String, Vec<String>), Vec<String>> = BTreeMap::new();
    for base in antes["bases"].as_array().into_iter().flatten() {
        let (implicito, portugues) = (textos(&base["implicit"]), textos(&base["ptImplicit"]));
        if !implicito.is_empty() && implicito.len() == portugues.len() {
            das_bases.entry((base["name"].as_str().unwrap_or_default().to_owned(), implicito)).or_insert(portugues);
        }
    }
    for base in dados.bases.iter_mut().filter(|base| base.pt_implicit.len() == base.implicit.len()) {
        let Some(portugues) = das_bases.get(&(base.name.clone(), base.implicit.clone())) else {
            continue;
        };
        for ((en, pt), de_antes) in base.implicit.iter().zip(&mut base.pt_implicit).zip(portugues) {
            if pt == en && !de_antes.is_empty() && de_antes != en {
                pt.clone_from(de_antes);
                quantas += 1;
            }
        }
    }
    quantas
}

/// O aviso da classe de [`MODIFICADORES_DE_ANTES`]: quantos tiers e famílias o arquivo guarda e quantos a página tem.
fn aviso_dos_modificadores_de_antes(guardados: &[Value], da_pagina: &[Linha]) -> String {
    let do_arquivo: BTreeSet<&str> = guardados.iter().filter_map(|linha| linha["fam"].as_str()).collect();
    let na_pagina: BTreeSet<&str> = da_pagina.iter().map(|linha| linha.fam.as_str()).collect();
    format!(
        "a calculadora da página está incompleta: os modificadores ficaram os do arquivo de antes ({} tiers de {} \
         famílias; a página tem {} de {})",
        guardados.len(),
        do_arquivo.len(),
        da_pagina.len(),
        na_pagina.len()
    )
}

/// A fonte de [`FONTES_EM_INGLES`] que o arquivo de antes já tinha em português continua como estava: o título, e o
/// texto e o nome de cada linha que tem o mesmo id e o mesmo inglês. Devolve quantas linhas ficaram com o de antes.
///
/// É o caso das armadilhas: os Bloodmarks delas entraram em português antes de o mantenedor pedir os Bloodmarks em
/// inglês (14/12/2026), e ficaram assim. Reimportar a classe (em 21/12/2026, pelas essências novas) não pode trocar
/// isso sozinho: passar tudo para uma língua só é decisão de quem mantém o app.
fn portugues_de_antes_nas_fontes_em_ingles(fontes: &mut [Fonte], antes: &Value) -> usize {
    let em_ingles = |id: &str| FONTES.iter().any(|(chave, da_fonte)| *da_fonte == id && FONTES_EM_INGLES.contains(chave));
    let mut quantas = 0;
    for fonte in fontes.iter_mut().filter(|fonte| em_ingles(fonte.id)) {
        let outras = antes["sources"].as_array().into_iter().flatten();
        let Some(de_antes) = outras.into_iter().find(|outra| outra["id"].as_str() == Some(fonte.id)) else {
            continue;
        };
        if let (Some(ingles), Some(portugues)) = (de_antes["title"]["en"].as_str(), de_antes["title"]["pt"].as_str()) {
            if ingles == fonte.title.en && portugues != ingles && !portugues.is_empty() {
                fonte.title.pt = portugues.to_owned();
            }
        }
        for linha in &mut fonte.rows {
            let mesma = |outra: &&Value| {
                outra["id"].as_str() == Some(linha.id.as_str()) && outra["en"].as_str() == Some(linha.en.as_str())
            };
            let Some(outra) = de_antes["rows"].as_array().into_iter().flatten().find(mesma) else {
                continue;
            };
            let Some(portugues) = outra["pt"].as_str().filter(|portugues| !portugues.is_empty() && *portugues != linha.en)
            else {
                continue;
            };
            linha.pt = portugues.to_owned();
            if let (Some(nome), Some(traduzido)) = (linha.name.as_mut(), outra["name"].get("pt")) {
                if outra["name"].get("en") == Some(&nome.en) && !traduzido.is_null() {
                    nome.pt = traduzido.clone();
                }
            }
            quantas += 1;
        }
    }
    quantas
}

/// O JSON numa linha só, sem espaços e sem quebra no fim, com os acentos como são: o formato dos arquivos do Craft.
fn gravar_compacto<T: Serialize>(caminho: &Path, valor: &T) -> Resultado<()> {
    if let Some(pasta) = caminho.parent() {
        fs::create_dir_all(pasta)?;
    }
    fs::write(caminho, serde_json::to_vec(valor)?).map_err(|e| format!("{}: {e}", caminho.display()))?;
    Ok(())
}

// ─────────────────────────────── a classe ───────────────────────────────

/// Uma classe lida das duas páginas, pronta para gravar.
#[derive(Debug)]
struct Montada {
    dados: DadosDaClasse,
    /// O endereço da figura de cada base, como a página o dá.
    figuras: Vec<String>,
    ids: Ids,
    /// As listas do `ModsView` com linhas que o importador não lê, e quantas linhas cada uma tem.
    fora: Vec<(String, usize)>,
    /// Os modificadores de peso provisório que a página listava e não são da classe ([`crate::pesos`]).
    de_outra_classe: usize,
    /// Os pesos estimados, por origem: pela classe, por outra classe, pelo nível mais perto, pelo típico do nível.
    estimados: [usize; 4],
}

impl Montada {
    fn resumo(&self, figuras_baixadas: usize) -> String {
        let dados = &self.dados;
        let mut texto = format!(
            "{}: {} bases, {} tiers, {} essências, {} ligas, {} emoções, {} profanados, {} soquetáveis, {} outras fontes; \
             ids: {} pelo Code, {} montados, {} repetidos (com #2, #3...)",
            dados.slug,
            dados.bases.len(),
            dados.mods.len(),
            dados.essences.len(),
            dados.alloys.len(),
            dados.emotions.len(),
            dados.desecrated.len(),
            dados.sockets.len(),
            dados.sources.len(),
            self.ids.pelo_code,
            self.ids.montados,
            self.ids.repetidos,
        );
        if figuras_baixadas > 0 {
            texto.push_str(&format!("; {figuras_baixadas} figuras baixadas"));
        }
        if self.de_outra_classe > 0 {
            texto.push_str(&format!("\n  de peso provisório e de outra classe, fora: {}", self.de_outra_classe));
        }
        let [classe, outra, perto, tipico] = self.estimados;
        if classe + outra + perto + tipico > 0 {
            texto.push_str(&format!(
                "\n  pesos estimados: {} (pela classe {classe}, por outra classe {outra}, pelo nível mais perto {perto}, \
                 pelo típico do nível {tipico})",
                classe + outra + perto + tipico
            ));
        }
        if !self.fora.is_empty() {
            let listas: Vec<String> = self.fora.iter().map(|(chave, linhas)| format!("{chave} ({linhas})")).collect();
            texto.push_str(&format!("\n  listas da página que o importador não lê: {}", listas.join(", ")));
        }
        texto
    }
}

/// Os modificadores normais que rolam no item: têm peso e são prefixo ou sufixo.
fn rola_no_item(linha: &Value) -> bool {
    let lado = match linha.get("ModGenerationTypeID") {
        Some(Value::String(lado)) => lado == "1" || lado == "2",
        Some(Value::Number(lado)) => matches!(lado.as_i64(), Some(1 | 2)),
        _ => false,
    };
    lado && valor_numerico(linha.get("DropChance")) > 0.0
}

fn montar(classe: &Classe, us: &str, pt: &str, nomes: &mut NomesDasEtiquetas, pesos: &Pesos) -> Resultado<Montada> {
    let en = mods_view(us)?;
    let br = mods_view(pt)?;
    let (lista_de_bases, figuras) = bases_da_classe(classe, us, pt)?;

    // A ordem das chamadas é a da numeração dos ids repetidos (ver o comentário do módulo).
    let mut ids = Ids::default();
    let normais = lista(&en, "normal");
    let de_fora = |linha: &Value| pesos::de_outra_classe(classe.kind, classe.attr, linha);
    let fica = |linha: &Value| rola_no_item(linha) && !de_fora(linha);
    let mut mods = juntar(normais, lista(&br, "normal"), Origem::Normal, Some(&fica), &mut ids, nomes);
    let de_outra_classe = normais.iter().filter(|linha| rola_no_item(linha) && de_fora(linha)).count();
    // O peso provisório vira estimado, na mesma ordem das linhas que ficaram.
    let mut estimados = [0; 4];
    let provisorias = normais.iter().filter(|linha| fica(linha)).map(pesos::provisorio);
    for (linha, provisoria) in mods.iter_mut().zip(provisorias) {
        // Nos jewels toda linha vem com o 1: o site não publica o peso de nenhuma. Ficam todas com 1, a mesma chance
        // cada, sem estimar pelos dados das outras classes (o peso de um anel não diz nada sobre um jewel).
        if !provisoria || classe.group == JEWEL {
            continue;
        }
        let (peso, origem) = pesos.estimar(classe.slug, &linha.fam, &linha.en, linha.lvl.as_i64().unwrap_or(0));
        linha.w = base::numero(peso);
        linha.est = true;
        estimados[match origem {
            pesos::Origem::DaClasse => 0,
            pesos::Origem::DeOutraClasse => 1,
            pesos::Origem::NivelPerto => 2,
            pesos::Origem::Tipico => 3,
        }] += 1;
    }
    // As essências comuns e as perfeitas (com as ligas) numa lista só, como no script antigo.
    let das_essencias = |view: &Value| [lista(view, "essence"), lista(view, "perfect_essence")].concat();
    let essencias = juntar(&das_essencias(&en), &das_essencias(&br), Origem::Essencia, None, &mut ids, nomes);
    let emotions = juntar(lista(&en, "liquid"), lista(&br, "liquid"), Origem::Emocao, None, &mut ids, nomes);
    let profanados = (lista(&en, "desecrated"), lista(&br, "desecrated"));
    let desecrated = juntar(profanados.0, profanados.1, Origem::Profanado, None, &mut ids, nomes);
    let sources = fontes(&en, &br, &mut ids, nomes);
    let code = en.get("opt").and_then(|opt| opt.get("ItemClassesCode")).and_then(Value::as_str).unwrap_or_default();
    let (alloys, essences): (Vec<Linha>, Vec<Linha>) =
        essencias.into_iter().partition(|linha| linha.essencia.as_ref().is_some_and(|essencia| essencia.alloy));
    if mods.is_empty() {
        return Err("página sem modificadores".into());
    }
    let dados = DadosDaClasse {
        slug: classe.slug,
        group: classe.group,
        kind: classe.kind,
        attr: classe.attr,
        code: code.to_owned(),
        // O título do script em Node sai sempre igual ao slug (o padrão dele procura "s+" em vez de espaço): fica
        // igual.
        title: Bilingue { en: classe.slug.to_owned(), pt: classe.slug.to_owned() },
        bases: lista_de_bases,
        mods,
        essences,
        alloys,
        emotions,
        desecrated,
        sockets: soquetaveis(&en, &br),
        sources,
    };
    Ok(Montada { dados, figuras, ids, fora: listas_fora(&en), de_outra_classe, estimados })
}

// ─────────────────────────────── o texto e os números ───────────────────────────────

/// O `text()` do script em Node: `<br>` vira quebra de linha, as marcas somem e só seis entidades são trocadas (numa
/// passada só: o que a troca escreve não é trocado de novo).
fn texto(html: &str) -> String {
    static QUEBRA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)<br\s*/?>").expect("padrão fixo"));
    static MARCA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]+>").expect("padrão fixo"));
    static ENTIDADE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"&(amp|lt|gt|quot|#39|nbsp);").expect("padrão fixo"));
    static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t]+").expect("padrão fixo"));
    let saida = QUEBRA.replace_all(html, "\n");
    let saida = MARCA.replace_all(&saida, "");
    let saida = ENTIDADE.replace_all(&saida, |achado: &Captures| match &achado[1] {
        "amp" => "&",
        "lt" => "<",
        "gt" => ">",
        "quot" => "\"",
        "#39" => "'",
        _ => " ",
    });
    let saida = ESPACOS.replace_all(&saida, " ");
    faixas_em_ordem(sem_texto_cru(saida.trim()).trim())
}

/// O texto sem o que o PoE2DB ainda mostra cru, com o nome interno da estatística. Visto nos jewels em 02/01/2027:
///
/// - `local jewel effect base radius [300]`, numa linha só dele, embaixo do "Upgrades Radius to Large" (que é o que o
///   jogo escreve): a linha sai;
/// - `minion area of effect +% [3,6]`, num profanado dos jewels: é a mesma estatística do "Minions have (5—8)%
///   increased Area of Effect" da lista normal, com os valores entre colchetes, e fica com o texto dela. Na página em
///   português ele vem igual, e o texto sai em inglês ([`lacaios_em_portugues`] o traduz).
fn sem_texto_cru(texto: &str) -> std::borrow::Cow<'_, str> {
    static RAIO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^\s*local jewel effect base radius \[\d+\]\s*(?:\n|\z)").expect("padrão fixo"));
    static LACAIOS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"minion area of effect \+% \[(\d+),(\d+)\]").expect("padrão fixo"));
    if !texto.contains("local jewel effect") && !texto.contains("minion area of effect") {
        return std::borrow::Cow::Borrowed(texto);
    }
    let sem_raio = RAIO.replace_all(texto, "");
    std::borrow::Cow::Owned(LACAIOS.replace_all(&sem_raio, "Minions have ($1—$2)% increased Area of Effect").into_owned())
}

/// O "Minions have (3—6)% increased Area of Effect" que [`sem_texto_cru`] escreveu na página em português, com a frase
/// que a mesma página usa para essa estatística na lista normal.
fn lacaios_em_portugues(texto: &str) -> String {
    static LACAIOS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"Minions have (\(\d+—\d+\))% increased Area of Effect").expect("padrão fixo"));
    LACAIOS.replace_all(texto, "Lacaios têm a área de efeito aumentada em $1%").into_owned()
}

/// A faixa com o menor número primeiro: `(20—12)% reduced` vira `(12—20)% reduced`.
///
/// Em 21/12/2026 a página em inglês do PoE2DB passou a escrever do maior para o menor a faixa de 266 linhas (as de
/// "reduced", que o jogo guarda com o sinal trocado); a página em português e os arquivos do app continuaram do menor
/// para o maior. Sem isto, reimportar uma classe trocava o texto dessas linhas sem nada ter mudado no jogo.
fn faixas_em_ordem(texto: &str) -> String {
    static FAIXA: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)—(-?\d+(?:\.\d+)?)\)").expect("padrão fixo"));
    FAIXA
        .replace_all(texto, |achado: &Captures| {
            let numero = |i: usize| achado[i].parse::<f64>().unwrap_or(0.0);
            if numero(1) > numero(2) {
                format!("({}—{})", &achado[2], &achado[1])
            } else {
                achado[0].to_owned()
            }
        })
        .into_owned()
}

/// O texto de um valor do `ModsView`: o que não veio é texto vazio.
fn texto_de(valor: Option<&Value>) -> String {
    match valor {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(html)) => texto(html),
        Some(outro) => texto(&outro.to_string()),
    }
}

/// O nome dentro de um link (`<a ...><img ... />Lesser Essence of the Infinite</a>`); sem link, o texto inteiro.
fn nome_do_link(valor: Option<&Value>) -> String {
    static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r">([^<]+)</a>").expect("padrão fixo"));
    match valor.and_then(Value::as_str).and_then(|html| LINK.captures(html)) {
        Some(achado) => texto(&achado[1]),
        None => texto_de(valor),
    }
}

/// O `Number()` do JavaScript: o número, o texto que é um número, ou zero.
fn valor_numerico(valor: Option<&Value>) -> f64 {
    let lido = match valor {
        Some(Value::Number(numero)) => numero.as_f64(),
        Some(Value::String(texto)) => texto.trim().parse().ok(),
        Some(Value::Bool(sim)) => Some(f64::from(u8::from(*sim))),
        _ => None,
    };
    lido.filter(|numero| numero.is_finite()).unwrap_or(0.0)
}

/// O número como vai para o arquivo: inteiro como inteiro (`"1000"` → `1000`), fração como fração (`"2.5"` → `2.5`).
fn numero(valor: Option<&Value>) -> Value {
    base::numero(valor_numerico(valor))
}

/// O `!!` do JavaScript (o texto `"0"` é verdadeiro lá, e continua sendo aqui).
fn verdade(valor: Option<&Value>) -> bool {
    match valor {
        None | Some(Value::Null) => false,
        Some(Value::Bool(sim)) => *sim,
        Some(Value::Number(numero)) => numero.as_f64().is_some_and(|numero| numero != 0.0),
        Some(Value::String(texto)) => !texto.is_empty(),
        Some(_) => true,
    }
}

// ─────────────────────────────── o ModsView ───────────────────────────────

const MODS_VIEW: &str = "new ModsView(";

/// O objeto do `new ModsView({...})`, achado contando as chaves e os colchetes e respeitando os textos entre aspas.
fn mods_view(html: &str) -> Resultado<Value> {
    let inicio = html.find(MODS_VIEW).ok_or("ModsView não encontrado")? + MODS_VIEW.len();
    let corpo = &html[inicio..];
    let (mut fundo, mut em_texto, mut escape) = (0_i32, false, false);
    // Byte a byte: tudo o que conta aqui é ASCII, e nenhum byte de uma letra acentuada se confunde com eles.
    for (i, byte) in corpo.bytes().enumerate() {
        if em_texto {
            if escape {
                escape = false;
            } else if byte == b'\\' {
                escape = true;
            } else if byte == b'"' {
                em_texto = false;
            }
            continue;
        }
        match byte {
            b'"' => em_texto = true,
            b'{' | b'[' => fundo += 1,
            b'}' | b']' => {
                fundo -= 1;
                if fundo == 0 {
                    return Ok(serde_json::from_str(&corpo[..=i]).map_err(|e| format!("ModsView ilegível: {e}"))?);
                }
            }
            _ => {}
        }
    }
    Err("ModsView sem fim".into())
}

/// Uma lista do `ModsView` (`normal`, `essence`...); a que não veio é vazia.
fn lista<'a>(view: &'a Value, chave: &str) -> &'a [Value] {
    view.get(chave).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn listas_fora(view: &Value) -> Vec<(String, usize)> {
    let lida = |chave: &str, linhas: &[Value]| {
        LISTAS_LIDAS.contains(&chave) || FONTES.iter().any(|(da_fonte, _)| *da_fonte == chave) || de_soquetaveis(linhas)
    };
    view.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(chave, valor)| {
            let linhas = valor.as_array()?;
            (!linhas.is_empty() && !lida(chave, linhas)).then(|| (chave.clone(), linhas.len()))
        })
        .collect()
}

/// As listas de runas, núcleos d'alma, ídolos e o resto do que vai no soquete, na ordem da página, com o nome de cada
/// uma. Até 21/12/2026 o PoE2DB mandava tudo em `socketable`; em 22/12/2026 passou a mandar uma lista por tipo
/// (`Rune`, `SoulCore`, `UniqueRune`, `Idol`, `AbyssalEye`, `CongealedMist`...), com `"type":"socketable"` em cada
/// linha. Vale o que a linha diz, para o tipo novo que aparecer depois entrar sozinho.
fn listas_de_soquetaveis(view: &Value) -> Vec<(&str, &[Value])> {
    view.as_object()
        .into_iter()
        .flatten()
        .filter_map(|(chave, valor)| Some((chave.as_str(), valor.as_array()?.as_slice())))
        .filter(|(chave, linhas)| *chave == "socketable" || de_soquetaveis(linhas))
        .collect()
}

/// A lista é de soquetáveis: a primeira linha diz `"type":"socketable"`.
fn de_soquetaveis(linhas: &[Value]) -> bool {
    linhas.first().and_then(|linha| linha.get("type")).and_then(Value::as_str) == Some("socketable")
}

// ─────────────────────────────── os ids ───────────────────────────────

/// De que lista do `ModsView` a linha veio: decide o começo do id montado e os campos que a linha leva.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Origem {
    Normal,
    Essencia,
    /// O que uma Liquid Emotion garante num jewel: leva os mesmos campos da essência.
    Emocao,
    Profanado,
    /// Uma das [`FONTES`], com o id dela.
    Fonte(&'static str),
}

/// O id de uma linha antes de conferir a repetição, e se ele veio do `Code` (ver o comentário do módulo).
fn id_de(linha: &Value, origem: Origem) -> (String, bool) {
    if let Some(code) = linha.get("Code").and_then(Value::as_str).filter(|code| !code.is_empty()) {
        return (code.to_owned(), true);
    }
    let familia = Some(familia(linha)).filter(|familia| !familia.is_empty()).unwrap_or("x");
    let lado = numero(linha.get("ModGenerationTypeID"));
    let nivel = numero(linha.get("Level"));
    let montado = format!("{familia}:{lado}:{nivel}");
    let id = match origem {
        Origem::Normal => montado,
        Origem::Essencia => format!("Essence:{montado}"),
        Origem::Emocao => format!("Emotion:{montado}"),
        Origem::Profanado => format!("Desecrated:{montado}"),
        Origem::Fonte(fonte) => format!("{fonte}:{montado}"),
    };
    (id, false)
}

/// Os ids já usados no arquivo de uma classe, com a conta para o resumo.
#[derive(Debug, Default)]
struct Ids {
    usados: HashSet<String>,
    pelo_code: usize,
    montados: usize,
    repetidos: usize,
}

impl Ids {
    fn novo(&mut self, linha: &Value, origem: Origem) -> String {
        let (id, do_code) = id_de(linha, origem);
        if do_code {
            self.pelo_code += 1;
        } else {
            self.montados += 1;
        }
        self.unico(id)
    }

    /// O id como está, se ainda não foi usado; senão com `#2`, `#3`... (o primeiro número livre).
    fn unico(&mut self, id: String) -> String {
        if self.usados.insert(id.clone()) {
            return id;
        }
        self.repetidos += 1;
        let mut vez = 2_u32;
        loop {
            let candidato = format!("{id}#{vez}");
            if self.usados.insert(candidato.clone()) {
                return candidato;
            }
            vez += 1;
        }
    }
}

// ─────────────────────────────── as linhas ───────────────────────────────

/// A primeira família da linha; sem família, texto vazio.
fn familia(linha: &Value) -> &str {
    lista(linha, "ModFamilyList").first().and_then(Value::as_str).unwrap_or_default()
}

/// As etiquetas da linha (`<span ... data-tag="lightning">Lightning</span>` → `lightning`), na ordem da página.
fn etiquetas(linha: &Value) -> Vec<String> {
    static ETIQUETA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"data-tag="([^"]+)""#).expect("padrão fixo"));
    lista(linha, "mod_no")
        .iter()
        .filter_map(|marca| ETIQUETA.captures(marca.as_str()?).map(|achado| achado[1].to_owned()))
        .collect()
}

#[derive(Debug, Clone, Copy)]
enum Idioma {
    En,
    Pt,
}

#[derive(Debug, Default)]
struct NomeDaEtiqueta {
    en: Option<String>,
    pt: Option<String>,
}

/// Os nomes das etiquetas como a página mostra (`<span data-tag="lightning">Lightning</span>`, "Eletricidade" na página
/// em português), de todas as classes desta importação: vão para o `tags` do `index.json`, que a tela do Craft usa.
#[derive(Debug, Default)]
struct NomesDasEtiquetas(BTreeMap<String, NomeDaEtiqueta>);

impl NomesDasEtiquetas {
    fn guardar(&mut self, linha: &Value, idioma: Idioma) {
        static NOME: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"data-tag="([^"]+)">([^<]*)<"#).expect("padrão fixo"));
        for marca in lista(linha, "mod_no") {
            let Some(achado) = marca.as_str().and_then(|marca| NOME.captures(marca)) else { continue };
            let nome = texto(&achado[2]);
            if achado[1].ends_with("_mod") || nome.is_empty() {
                continue;
            }
            let entrada = self.0.entry(achado[1].to_owned()).or_default();
            match idioma {
                Idioma::En => entrada.en = Some(nome),
                Idioma::Pt => entrada.pt = Some(nome),
            }
        }
    }
}

/// O povo de cada conquistador da liga, como a página marca a linha de Bloodmark (`conquerors_karui_mod`), e o dono do
/// Bloodvial dele. O par sai do `Type` de cada Bloodvial no PoE2DB: `ConquerorsReforgeKarui` é o Bloodvial of Komaki
/// (arma), `...Ezomyte` o of Eldra (armadura), `...Maraketh` o of Rithva (amuleto ou anel) e `...VampireJewellery` o of
/// Sevira (amuleto ou cinto).
const CONQUISTADORES: [(&str, &str); 4] =
    [("karui", "komaki"), ("ezomyte", "eldra"), ("maraketh", "rithva"), ("vampire", "sevira")];

/// De qual Bloodvial sai uma linha de Bloodmark (`komaki`, `eldra`, `rithva`, `sevira`): no amuleto, onde servem o de
/// Rithva e o de Sevira, é isto que separa as linhas de um e de outro, e duas delas saem dos dois. A marca fica no
/// `fossil_no` da linha, fora das etiquetas que a página mostra. O povo que o importador não conhece fica com o nome
/// da página, para a linha não sumir sem aviso (o motor só usa os quatro que conhece).
fn donos_do_bloodmark(linha: &Value) -> Vec<String> {
    lista(linha, "fossil_no")
        .iter()
        .filter_map(|marca| marca.as_str()?.strip_prefix("conquerors_")?.strip_suffix("_mod"))
        .map(|povo| CONQUISTADORES.iter().find(|(de, _)| *de == povo).map_or(povo, |(_, dono)| dono).to_owned())
        .collect()
}

fn linha_mod(linha: &Value, pt: Option<&Value>, origem: Origem, ids: &mut Ids, nomes: &mut NomesDasEtiquetas) -> Linha {
    nomes.guardar(linha, Idioma::En);
    if let Some(pt) = pt {
        nomes.guardar(pt, Idioma::Pt);
    }
    let etiquetas = etiquetas(linha);
    let de_material = matches!(origem, Origem::Essencia | Origem::Emocao);
    let name = (!de_material).then(|| {
        let en = linha.get("Name").cloned().unwrap_or(Value::Null);
        let pt = pt.and_then(|pt| pt.get("Name")).filter(|nome| !nome.is_null()).cloned().unwrap_or_else(|| en.clone());
        NomeDaLinha { en, pt }
    });
    // O lorde do Abismo vem como etiqueta (`amanamu_mod`), fora das `tags`.
    let lord = (origem == Origem::Profanado)
        .then(|| etiquetas.iter().find_map(|etiqueta| etiqueta.strip_suffix("_mod")).unwrap_or_default().to_owned());
    let vials = if matches!(origem, Origem::Fonte("bloodmark")) { donos_do_bloodmark(linha) } else { Vec::new() };
    let essencia = de_material.then(|| DaEssencia {
        essence: Bilingue {
            en: nome_do_link(linha.get("Name")),
            pt: nome_do_link(pt.unwrap_or(linha).get("Name")),
        },
        perfect: match linha.get("IsPerfect") {
            Some(Value::String(perfeita)) => perfeita == "1",
            Some(Value::Number(perfeita)) => perfeita.as_f64() == Some(1.0),
            Some(Value::Bool(perfeita)) => *perfeita,
            _ => false,
        },
        alloy: verdade(linha.get("IsAlloy")),
        // A emoção sempre tira um modificador ("Removes a random modifer and Augments a Rare Basic Jewel with a new
        // guaranteed Crafted modifier"); a linha dela não traz o `Removes` que a essência tem.
        removes: origem == Origem::Emocao || verdade(linha.get("Removes")),
        req: numero(linha.get("reqlvl")),
        items: lista(linha, "spawn_no").to_vec(),
    });
    Linha {
        id: ids.novo(linha, origem),
        fam: familia(linha).to_owned(),
        lado: numero(linha.get("ModGenerationTypeID")),
        lvl: numero(linha.get("Level")),
        w: numero(linha.get("DropChance")),
        tags: etiquetas.into_iter().filter(|etiqueta| !etiqueta.ends_with("_mod")).collect(),
        en: texto_de(linha.get("str")),
        pt: pt.map_or_else(String::new, |pt| lacaios_em_portugues(&texto_de(pt.get("str")))),
        name,
        lord,
        vials,
        essencia,
        est: false,
    }
}

/// Os números do texto de uma linha (`+(5—8) to Strength` → `5,8`): são os mesmos nos dois idiomas.
fn numeros_do_texto(linha: &Value) -> String {
    static NUMERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+").expect("padrão fixo"));
    let texto = texto_de(linha.get("str"));
    NUMERO.find_iter(&texto).map(|achado| achado.as_str()).collect::<Vec<_>>().join(",")
}

/// O que identifica uma linha nas duas páginas quando a posição não serve: a família, o lado (prefixo ou sufixo), o
/// nível e os números do texto.
fn chave_da_linha(linha: &Value) -> String {
    let campo = |nome: &str| linha.get(nome).map(Value::to_string).unwrap_or_default();
    format!("{}|{}|{}|{}", campo("ModFamilyList"), campo("ModGenerationTypeID"), campo("Level"), numeros_do_texto(linha))
}

/// Para cada linha em inglês, a linha em português dela (ou nenhuma).
///
/// Primeiro a da mesma posição, se o nível e a família forem os mesmos: é a regra de sempre, e com as duas páginas no
/// passo é a única que age. Depois, para a linha que ficou sem par, a primeira linha em português ainda livre com a
/// mesma [`chave_da_linha`]. Isso existe porque as páginas saem do passo: em 12 e 13/12/2026 a página em português de
/// cada classe tinha nove linhas a mais no meio dos modificadores normais (linhas provisórias que a página em inglês
/// já tinha tirado), e pela posição todas as linhas dali para a frente perdiam o português (umas 250 no total).
fn parear<'a>(en: &[Value], pt: &'a [Value]) -> Vec<Option<&'a Value>> {
    let confere = |linha: &Value, traduzida: &Value| {
        traduzida.get("Level") == linha.get("Level") && traduzida.get("ModFamilyList") == linha.get("ModFamilyList")
    };
    let mut pares: Vec<Option<usize>> =
        en.iter().enumerate().map(|(i, linha)| pt.get(i).filter(|traduzida| confere(linha, traduzida)).map(|_| i)).collect();
    if pares.iter().any(Option::is_none) {
        let usadas: HashSet<usize> = pares.iter().flatten().copied().collect();
        let mut livres: BTreeMap<String, VecDeque<usize>> = BTreeMap::new();
        for (i, traduzida) in pt.iter().enumerate() {
            if !usadas.contains(&i) {
                livres.entry(chave_da_linha(traduzida)).or_default().push_back(i);
            }
        }
        for (par, linha) in pares.iter_mut().zip(en) {
            if par.is_none() {
                *par = livres.get_mut(&chave_da_linha(linha)).and_then(VecDeque::pop_front);
            }
        }
    }
    pares.into_iter().map(|par| par.and_then(|i| pt.get(i))).collect()
}

/// Une as listas em inglês e em português, pareadas por [`parear`]. O filtro olha a linha em inglês e vem depois do
/// pareamento (a posição é a da página).
fn juntar(
    en: &[Value],
    pt: &[Value],
    origem: Origem,
    filtro: Option<&dyn Fn(&Value) -> bool>,
    ids: &mut Ids,
    nomes: &mut NomesDasEtiquetas,
) -> Vec<Linha> {
    let mut linhas = Vec::new();
    for (linha, traduzida) in en.iter().zip(parear(en, pt)) {
        if filtro.is_some_and(|filtro| !filtro(linha)) {
            continue;
        }
        linhas.push(linha_mod(linha, traduzida, origem, ids, nomes));
    }
    linhas
}

/// Runas, núcleos d'alma e ídolos: o nome, a família e o texto. O português sai da lista de mesmo nome na página em
/// português, pela posição; a lista que lá tem outro tamanho fica sem tradução (o nome e o texto em inglês).
fn soquetaveis(en: &Value, br: &Value) -> Vec<Soquetavel> {
    let traduzidas = listas_de_soquetaveis(br);
    let mut saida = Vec::new();
    for (chave, linhas) in listas_de_soquetaveis(en) {
        let pt = traduzidas
            .iter()
            .find(|(outra, traduzidas)| *outra == chave && traduzidas.len() == linhas.len())
            .map_or(&[][..], |(_, traduzidas)| *traduzidas);
        saida.extend(soquetaveis_da_lista(linhas, pt));
    }
    saida
}

fn soquetaveis_da_lista(en: &[Value], pt: &[Value]) -> Vec<Soquetavel> {
    en.iter()
        .enumerate()
        .map(|(i, linha)| {
            let traduzida = pt.get(i);
            Soquetavel {
                name: Bilingue {
                    en: nome_do_link(linha.get("Name")),
                    pt: nome_do_link(traduzida.unwrap_or(linha).get("Name")),
                },
                fam: familia(linha).to_owned(),
                en: texto_de(linha.get("str")),
                pt: traduzida.map_or_else(String::new, |traduzida| texto_de(traduzida.get("str"))),
            }
        })
        .collect()
}

/// O título de uma fonte no `config` da página (um link, um ícone e o nome); sem título, o id dela.
fn titulo_da_fonte(view: &Value, chave: &str, id: &str) -> String {
    static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));
    let titulo = view.get("config").and_then(|config| config.get(chave)).and_then(|fonte| fonte.get("title"));
    let titulo = match titulo.filter(|titulo| verdade(Some(titulo))) {
        Some(titulo) => texto_de(Some(titulo)),
        None => id.to_owned(),
    };
    ESPACOS.replace_all(&titulo, " ").into_owned()
}

/// As outras fontes que a página tiver, na ordem de [`FONTES`]. Aqui a linha em português só confere o nível.
fn fontes(en: &Value, pt: &Value, ids: &mut Ids, nomes: &mut NomesDasEtiquetas) -> Vec<Fonte> {
    let mut saida = Vec::new();
    for (chave, id) in FONTES {
        let linhas = lista(en, chave);
        if linhas.is_empty() {
            continue;
        }
        let traduzidas = if FONTES_EM_INGLES.contains(&chave) { &[] } else { lista(pt, chave) };
        let mut rows = Vec::with_capacity(linhas.len());
        for (i, linha) in linhas.iter().enumerate() {
            let traduzida = traduzidas.get(i).filter(|traduzida| traduzida.get("Level") == linha.get("Level"));
            rows.push(linha_mod(linha, traduzida, Origem::Fonte(id), ids, nomes));
        }
        // A página em português que ainda não tem a lista não tem o título dela: vale o da página em inglês.
        let titulo = titulo_da_fonte(en, chave, id);
        let traduzido = if traduzidas.is_empty() { titulo.clone() } else { titulo_da_fonte(pt, chave, id) };
        let title = Bilingue { en: titulo, pt: traduzido };
        saida.push(Fonte { id, title, rows });
    }
    saida
}

// ─────────────────────────────── as bases ───────────────────────────────

/// Uma base como a página a mostra (o `img` ainda é o endereço no CDN).
#[derive(Debug, PartialEq, Eq)]
struct BaseLida {
    name: String,
    img: String,
    props: Vec<String>,
    req: String,
    lvl: u32,
    implicit: Vec<String>,
}

/// As bases da classe: os cartões entre a aba dos itens (`id="BowsItem"`) e a calculadora de modificadores. As maças
/// vêm como `OneHandMacesItem` (o slug sem os sublinhados). Cartão sem o nome de item comum (um único) fica de fora.
fn bases(html: &str, slug: &str) -> Resultado<Vec<BaseLida>> {
    let sem_sublinhado = slug.replace('_', "");
    let aba = format!(r#"id="({}Item|{}Item|[A-Za-z]+BaseItem)""#, regex::escape(slug), regex::escape(&sem_sublinhado));
    let Some(inicio) = Regex::new(&aba)?.find(html).map(|achado| achado.start()) else {
        return Ok(Vec::new());
    };
    Ok(bases_da_aba(html, inicio))
}

/// As bases da página em português. Nas armas e nas joias o id da aba vem traduzido (`ArcosItem`, `AljavasItem`,
/// `EspadasdeUmaMãoItem`), e a procura pelo slug não acha nada: aí vale a única aba `...Item` da página, desde que ela
/// tenha tantas bases quantas a página em inglês (senão é outra coisa, e as bases ficam sem português).
fn bases_em_portugues(html: &str, slug: &str, quantas: usize) -> Resultado<Vec<BaseLida>> {
    static ABA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"id="[^" ]+Item""#).expect("padrão fixo"));
    let pelo_slug = bases(html, slug)?;
    if !pelo_slug.is_empty() {
        return Ok(pelo_slug);
    }
    let mut abas = ABA.find_iter(html);
    let (Some(unica), None) = (abas.next(), abas.next()) else {
        return Ok(Vec::new());
    };
    let lidas = bases_da_aba(html, unica.start());
    Ok(if lidas.len() == quantas { lidas } else { Vec::new() })
}

/// Os cartões de base a partir do começo da aba, até a calculadora de modificadores.
fn bases_da_aba(html: &str, inicio: usize) -> Vec<BaseLida> {
    static NOME: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<a class="whiteitem[^"]*"[^>]*>([^<]+)</a>"#).expect("padrão fixo"));
    static FIGURA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<img[^>]*src="([^"]+)""#).expect("padrão fixo"));
    static PROPRIEDADE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<div class="property">(.*?)</div>"#).expect("padrão fixo"));
    static REQUISITOS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<div class="requirements">(.*?)</div>"#).expect("padrão fixo"));
    static IMPLICITO: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<div class="implicitMod">(.*?)</div>"#).expect("padrão fixo"));
    static NIVEL_EN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Level (\d+)").expect("padrão fixo"));
    static NIVEL_PT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Nível (\d+)").expect("padrão fixo"));

    let resto = &html[inicio..];
    let fim = resto
        .find(r#"id="ModifiersCalc""#)
        .or_else(|| resto.char_indices().nth(MAIOR_BLOCO_DE_BASES).map(|(i, _)| i))
        .unwrap_or(resto.len());
    let mut saida = Vec::new();
    for cartao in resto[..fim].split(r#"<div class="flex-shrink-0">"#).skip(1) {
        let Some(nome) = NOME.captures(cartao) else { continue };
        let req = REQUISITOS.captures(cartao).map_or_else(String::new, |achado| texto(&achado[1]));
        let nivel = NIVEL_EN.captures(&req).or_else(|| NIVEL_PT.captures(&req));
        let lvl = nivel.and_then(|achado| achado[1].parse().ok()).unwrap_or(0);
        let mut implicit = Vec::new();
        for achado in IMPLICITO.captures_iter(cartao) {
            implicit.extend(texto(&achado[1]).split('\n').filter(|linha| !linha.is_empty()).map(str::to_owned));
        }
        saida.push(BaseLida {
            name: texto(&nome[1]),
            img: FIGURA.captures(cartao).map_or_else(String::new, |achado| achado[1].to_owned()),
            props: PROPRIEDADE.captures_iter(cartao).map(|achado| texto(&achado[1])).collect(),
            req,
            lvl,
            implicit,
        });
    }
    saida
}

/// A base que a página lista com a marca de quem faz o jogo para o que não é usado (`[DNT-UNUSED] Unused Staff`,
/// `[DNT-UNUSED] Venerable Defender`): não existe para o jogador.
fn fora_do_jogo(nome: &str) -> bool {
    nome.starts_with("[DNT")
}

/// As bases da classe e as figuras delas: as da lista da página ou, no jewel, a do próprio item da página.
fn bases_da_classe(classe: &Classe, us: &str, pt: &str) -> Resultado<(Vec<Base>, Vec<String>)> {
    if classe.group != JEWEL {
        return bases_das_paginas(us, pt, classe.slug);
    }
    let base = base_do_item(us).ok_or("página sem o cartão do item")?;
    let figura = base.img.clone();
    let traduzida: Vec<BaseLida> = base_do_item(pt).into_iter().collect();
    Ok((bases_pareadas(vec![base], &traduzida), vec![figura]))
}

/// A base de uma página que é a do próprio item (os jewels): o nome do cartão (`<span class="lc">Ruby</span>`) e a figura
/// do lado dele. O cartão diz `Jewels` como propriedade, que é a classe, e o raio do Time-Lost como texto cru do jogo
/// (`local jewel effect base radius [1000]`): nenhum dos dois entra. Jewel não pede nível (o `DropLevel` da página é o de
/// queda).
fn base_do_item(html: &str) -> Option<BaseLida> {
    static NOME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)class="newItemPopup NormalPopup.*?<span class="lc">([^<]+)</span>"#).expect("padrão fixo")
    });
    static FIGURA: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r#"(?s)<div class="itemboximage">.*?<img[^>]*src="([^"]+)""#).expect("padrão fixo")
    });
    let nome = NOME.captures(html)?;
    let depois = &html[nome.get(0)?.end()..];
    Some(BaseLida {
        name: texto(&nome[1]),
        img: FIGURA.captures(depois).map_or_else(String::new, |achado| achado[1].to_owned()),
        props: Vec::new(),
        req: String::new(),
        lvl: 0,
        implicit: Vec::new(),
    })
}

/// As bases da classe nos dois idiomas, e o endereço da figura de cada uma, como a página o dá.
fn bases_das_paginas(us: &str, pt: &str, slug: &str) -> Resultado<(Vec<Base>, Vec<String>)> {
    let bases_en = bases(us, slug)?;
    if bases_en.is_empty() {
        return Err("página sem bases".into());
    }
    let bases_pt = bases_em_portugues(pt, slug, bases_en.len())?;
    let figuras = bases_en.iter().filter(|base| !fora_do_jogo(&base.name)).map(|base| base.img.clone()).collect();
    Ok((bases_pareadas(bases_en, &bases_pt), figuras))
}

/// Cada base com a tradução da mesma posição; sem tradução, vale o inglês. A base fora do jogo sai aqui, depois de
/// pareada: a página em português a lista sem a marca, na mesma posição, e tirá-la antes desalinharia as outras.
fn bases_pareadas(bases_en: Vec<BaseLida>, bases_pt: &[BaseLida]) -> Vec<Base> {
    bases_en
        .into_iter()
        .enumerate()
        .filter(|(_, base)| !fora_do_jogo(&base.name))
        .map(|(i, base)| {
            let traduzida = bases_pt.get(i);
            Base {
                img: caminho_da_imagem(&base.img),
                pt: traduzida.map_or_else(|| base.name.clone(), |p| p.name.clone()),
                pt_props: traduzida.map_or_else(|| base.props.clone(), |p| p.props.clone()),
                pt_implicit: traduzida.map_or_else(|| base.implicit.clone(), |p| p.implicit.clone()),
                name: base.name,
                props: base.props,
                req: base.req,
                lvl: base.lvl,
                implicit: base.implicit,
            }
        })
        .collect()
}

/// O caminho local da figura de uma base: o nome do arquivo no CDN, só com letras, números, ponto, traço e sublinhado.
fn caminho_da_imagem(url: &str) -> String {
    if url.is_empty() {
        return String::new();
    }
    let arquivo: String = url
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' })
        .collect();
    format!("{PASTA_DAS_FIGURAS}/{arquivo}")
}

/// Baixa a figura da base, se ainda não estiver na pasta. Falha vira aviso, não erro: sem a figura a classe ainda
/// serve. Devolve se baixou.
fn baixar_figura(pastas: &Pastas, http: &Http, url: &str) -> bool {
    if url.is_empty() {
        return false;
    }
    let relativo = caminho_da_imagem(url);
    if ja_existe(pastas, &relativo) {
        return false;
    }
    if !(url.starts_with(CDN) && url.ends_with(".webp")) {
        println!("aviso: figura fora do cdn.poe2db.tw, não baixada: {url}");
        return false;
    }
    pausa(PAUSA_MS);
    let baixada = http.bytes(url).and_then(|bytes| {
        if bytes.len() <= MAIOR_FIGURA && e_webp(&bytes) {
            gravar(pastas, &relativo, &bytes)
        } else {
            Err(format!("não é WebP ({} bytes)", bytes.len()).into())
        }
    });
    match baixada {
        Ok(()) => true,
        Err(erro) => {
            println!("aviso: figura não baixada ({relativo}): {erro}");
            false
        }
    }
}

// ─────────────────────────────── o índice ───────────────────────────────

/// O `index.json`, na ordem da lista, com as classes que têm arquivo (na `--saida` ou em `assets/`).
fn indice(pastas: &Pastas, nomes: &NomesDasEtiquetas) -> Resultado<()> {
    let mut classes = Vec::new();
    for classe in &CLASSES {
        let arquivo = pastas.ler(&format!("{PASTA}/{}.json", classe.slug));
        if !arquivo.exists() {
            continue;
        }
        let dados = ler_json(&arquivo)?;
        classes.push(ClasseDoIndice {
            slug: classe.slug,
            group: classe.group,
            kind: classe.kind,
            attr: classe.attr,
            title: dados.get("title").cloned().unwrap_or(Value::Null),
            bases: dados.get("bases").and_then(Value::as_array).map_or(0, Vec::len),
        });
    }
    // Os nomes das etiquetas: os desta importação por cima dos que já estavam (importar só uma classe, ou só o índice,
    // não apaga os nomes das outras).
    let antigo = pastas.ler(&format!("{PASTA}/index.json"));
    let antigos = if antigo.exists() { ler_json(&antigo)? } else { Value::Null };
    let mut tags: BTreeMap<String, NomeNoIndice> = antigos
        .get("tags")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(etiqueta, nome)| (etiqueta.clone(), NomeNoIndice::Antigo(nome.clone())))
        .collect();
    for (etiqueta, nome) in &nomes.0 {
        let velho = |idioma: &str| match tags.get(etiqueta) {
            Some(NomeNoIndice::Antigo(velho)) => {
                velho.get(idioma).and_then(Value::as_str).filter(|texto| !texto.is_empty()).map(str::to_owned)
            }
            _ => None,
        };
        let en = nome.en.clone().or_else(|| velho("en")).unwrap_or_else(|| etiqueta.clone());
        let pt = nome.pt.clone().or_else(|| velho("pt")).unwrap_or_else(|| en.clone());
        tags.insert(etiqueta.clone(), NomeNoIndice::Novo(Bilingue { en, pt }));
    }
    let indice = Indice { source: "poe2db.tw", generated: hoje(), classes, tags };
    gravar_compacto(&pastas.gravar(&format!("{PASTA}/index.json")), &indice)?;
    println!("index.json: {} classes, {} etiquetas", indice.classes.len(), indice.tags.len());
    Ok(())
}

#[cfg(test)]
mod testes {
    use serde_json::json;

    use super::*;

    #[test]
    fn texto_tira_as_marcas_e_troca_so_as_seis_entidades() {
        let faixa = r#"<span class='mod-value'>+(5<span class="ndash">—</span>8)</span> to  <span class="KeywordPopups">Dexterity</span> "#;
        assert_eq!(texto(faixa), "+(5—8) to Dexterity");
        assert_eq!(texto("a<br>b<BR />c<br/>d"), "a\nb\nc\nd");
        assert_eq!(texto("Tom &amp; Jerry &lt;x&gt; &quot;y&quot; &#39;z&#39;&nbsp;w"), "Tom & Jerry <x> \"y\" 'z' w");
        // Uma passada só: o que a troca escreve não é trocado de novo, e entidade fora das seis fica como veio.
        assert_eq!(texto("&amp;lt; &apos; &#x41;"), "&lt; &apos; &#x41;");
        assert_eq!(texto(" \t a \t\t b \n"), "a b");
        assert_eq!(texto_de(None), "");
        assert_eq!(texto_de(Some(&Value::Null)), "");
        assert_eq!(texto_de(Some(&json!("<i>x</i>"))), "x");
    }

    /// O PoE2DB em inglês passou a escrever a faixa de "reduced" do maior para o menor (21/12/2026): no arquivo ela
    /// continua do menor para o maior, como na página em português e como já estava.
    #[test]
    fn a_faixa_sai_com_o_menor_numero_primeiro() {
        let invertida = r#"<span class='mod-value'>(20<span class="ndash">—</span>12)</span>% reduced Slowing Potency of Debuffs on You"#;
        assert_eq!(texto(invertida), "(12—20)% reduced Slowing Potency of Debuffs on You");
        assert_eq!(texto("(24—26)% increased Movement Speed\n(15—10)% reduced"), "(24—26)% increased Movement Speed\n(10—15)% reduced");
        assert_eq!(texto("Curse Skills have (30—-50)% reduced Skill Effect Duration"), "Curse Skills have (-50—30)% reduced Skill Effect Duration");
        // A que já está em ordem, a negativa e a de casas decimais ficam como vieram.
        for em_ordem in ["+(5—8) to Dexterity", "(-25—-15)% to all Elemental Resistances", "(0.5—1.25) Life Regeneration per second"] {
            assert_eq!(texto(em_ordem), em_ordem);
        }
        assert_eq!(texto("(1.25—0.5) Life Regeneration per second"), "(0.5—1.25) Life Regeneration per second");
        // Os números do pareamento saem na mesma ordem nas duas línguas.
        let ingles = json!({"str": "(20—12)% reduced"});
        let portugues = json!({"str": "Redução de (12—20)%"});
        assert_eq!(numeros_do_texto(&ingles), numeros_do_texto(&portugues));
    }

    #[test]
    fn o_nome_sai_de_dentro_do_link() {
        let essencia = json!(r#"<a class="item_currency" data-hover="?s=LZ4" href="Lesser_Essence_of_the_Infinite"><img src="x.webp" height="16" />Lesser Essence of the Infinite</a>"#);
        assert_eq!(nome_do_link(Some(&essencia)), "Lesser Essence of the Infinite");
        assert_eq!(nome_do_link(Some(&json!("Sem link &amp; sem marca"))), "Sem link & sem marca");
        assert_eq!(nome_do_link(None), "");
    }

    #[test]
    fn o_mods_view_sai_do_html_contando_as_chaves() {
        let html = r#"<script>$(function(){ new ModsView({"opt":{"ItemClassesCode":"Quiver"},"normal":[{"str":"chave } e colchete ] no texto, \"aspas\" e barra \\"}],"config":{}});
});</script><p>{"depois": "não entra"}</p>"#;
        let view = mods_view(html).unwrap();
        assert_eq!(view["opt"]["ItemClassesCode"], "Quiver");
        assert_eq!(view["normal"][0]["str"], "chave } e colchete ] no texto, \"aspas\" e barra \\");
        assert_eq!(view["config"], json!({}));
        assert_eq!(view.as_object().unwrap().len(), 3);
        assert_eq!(lista(&view, "normal").len(), 1);
        assert!(lista(&view, "essence").is_empty());
        assert!(lista(&view, "opt").is_empty(), "o que não é lista é lista vazia");
    }

    #[test]
    fn mods_view_que_falta_ou_nao_fecha_e_erro() {
        assert_eq!(mods_view("<html>sem nada</html>").unwrap_err().to_string(), "ModsView não encontrado");
        assert_eq!(mods_view(r#"new ModsView({"normal":[{"str":"}"}]"#).unwrap_err().to_string(), "ModsView sem fim");
        assert!(mods_view("new ModsView({nada});").unwrap_err().to_string().starts_with("ModsView ilegível"));
    }

    #[test]
    fn numero_guarda_inteiro_como_inteiro_e_fracao_como_fracao() {
        let escrito = |valor: Value| numero(Some(&valor)).to_string();
        assert_eq!(escrito(json!("1000")), "1000");
        assert_eq!(escrito(json!(1)), "1");
        assert_eq!(escrito(json!(1.0)), "1");
        assert_eq!(escrito(json!("2.50")), "2.5");
        assert_eq!(escrito(json!(0.25)), "0.25");
        assert_eq!(escrito(json!(" 7 ")), "7");
        assert_eq!(escrito(json!(true)), "1");
        assert_eq!(escrito(json!("abc")), "0");
        assert_eq!(escrito(json!("")), "0");
        assert_eq!(escrito(json!(null)), "0");
        assert_eq!(escrito(json!([1])), "0");
        assert_eq!(numero(None).to_string(), "0");
    }

    #[test]
    fn verdade_e_a_do_javascript() {
        for falso in [json!(null), json!(false), json!(0), json!(0.0), json!("")] {
            assert!(!verdade(Some(&falso)), "{falso}");
        }
        for verdadeiro in [json!(true), json!(1), json!("0"), json!("1"), json!([]), json!({})] {
            assert!(verdade(Some(&verdadeiro)), "{verdadeiro}");
        }
        assert!(!verdade(None));
    }

    #[test]
    fn o_id_e_o_code_ou_e_montado_com_a_lista_a_familia_o_lado_e_o_nivel() {
        let id = |linha: Value, origem: Origem| id_de(&linha, origem);
        // O `hover` ofuscado não entra no id.
        let normal = json!({"ModFamilyList": ["Intelligence"], "ModGenerationTypeID": "2", "Level": "1",
            "hover": "?s=LZ4ujEwczH6dppHQ43lqeKNgyyzg%2BynDaE%3D"});
        assert_eq!(id(normal.clone(), Origem::Normal), ("Intelligence:2:1".to_owned(), false));
        assert_eq!(id(normal.clone(), Origem::Profanado), ("Desecrated:Intelligence:2:1".to_owned(), false));
        assert_eq!(id(normal.clone(), Origem::Fonte("corrupted")), ("corrupted:Intelligence:2:1".to_owned(), false));
        assert_eq!(id(normal, Origem::Fonte("sacrifice")), ("sacrifice:Intelligence:2:1".to_owned(), false));

        let essencia = json!({"ModFamilyList": ["SpellSkillLevel", "Outra"], "ModGenerationTypeID": 1, "Level": 72});
        assert_eq!(id(essencia, Origem::Essencia), ("Essence:SpellSkillLevel:1:72".to_owned(), false));
        let com_code = json!({"Code": "Strength2", "ModFamilyList": ["Strength"], "ModGenerationTypeID": "2", "Level": "11"});
        assert_eq!(id(com_code.clone(), Origem::Essencia), ("Strength2".to_owned(), true));
        assert_eq!(id(com_code, Origem::Normal), ("Strength2".to_owned(), true), "o Code vale em qualquer lista");

        let code_vazio = json!({"Code": "", "ModFamilyList": [], "ModGenerationTypeID": "1", "Level": "10"});
        assert_eq!(id(code_vazio, Origem::Normal), ("x:1:10".to_owned(), false), "sem família");
        assert_eq!(id(json!({}), Origem::Essencia), ("Essence:x:0:0".to_owned(), false));
    }

    #[test]
    fn id_repetido_ganha_numero_na_ordem_da_pagina() {
        let mut ids = Ids::default();
        let vida = json!({"ModFamilyList": ["IncreasedLife"], "ModGenerationTypeID": "1", "Level": "5"});
        let essencia = json!({"Code": "IncreasedLife3", "ModFamilyList": ["IncreasedLife"], "ModGenerationTypeID": "1", "Level": "5"});
        assert_eq!(ids.novo(&vida, Origem::Normal), "IncreasedLife:1:5");
        assert_eq!(ids.novo(&vida, Origem::Normal), "IncreasedLife:1:5#2");
        assert_eq!(ids.novo(&vida, Origem::Normal), "IncreasedLife:1:5#3");
        // Outra lista é outro id; o mesmo Code duas vezes repete como qualquer outro.
        assert_eq!(ids.novo(&vida, Origem::Profanado), "Desecrated:IncreasedLife:1:5");
        assert_eq!(ids.novo(&essencia, Origem::Essencia), "IncreasedLife3");
        assert_eq!(ids.novo(&essencia, Origem::Essencia), "IncreasedLife3#2");
        assert_eq!((ids.pelo_code, ids.montados, ids.repetidos), (2, 4, 3));
        // Um id que já termina como a repetição de outro não é dado duas vezes.
        let mut ids = Ids::default();
        assert_eq!(ids.unico("A#2".to_owned()), "A#2");
        assert_eq!(ids.unico("A".to_owned()), "A");
        assert_eq!(ids.unico("A".to_owned()), "A#3");
    }

    /// Os três casos em que a figura não é pedida ao site (o teste não usa a rede).
    #[test]
    fn figura_que_ja_existe_ou_de_fora_do_cdn_nao_e_pedida() {
        let raiz = std::env::temp_dir().join(format!("gde-importar-craft-figuras-{}", std::process::id()));
        let (assets, saida) = (raiz.join("assets"), raiz.join("saida"));
        fs::create_dir_all(assets.join(PASTA_DAS_FIGURAS)).unwrap();
        fs::write(assets.join(PASTA_DAS_FIGURAS).join("Bow01.webp"), [0_u8; 200]).unwrap();
        let pastas = Pastas::em(assets, saida.clone());
        let http = Http::new();
        assert!(!baixar_figura(&pastas, &http, ""));
        assert!(!baixar_figura(&pastas, &http, "https://cdn.poe2db.tw/image/Art/2DItems/Weapons/Bow01.webp"), "já está em assets/");
        assert!(!baixar_figura(&pastas, &http, "https://outro.site/image/Bow02.webp"), "fora do CDN");
        assert!(!baixar_figura(&pastas, &http, "https://cdn.poe2db.tw/image/Art/2DItems/Weapons/Bow02.png"), "não é .webp");
        assert!(!saida.exists(), "nada foi gravado");
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn caminho_da_imagem_e_o_nome_do_arquivo_no_cdn() {
        assert_eq!(
            caminho_da_imagem("https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Basetypes/QuiverBroadhead.webp"),
            "icons/bases/QuiverBroadhead.webp"
        );
        assert_eq!(
            caminho_da_imagem("https://cdn.poe2db.tw/image/Art/2DItems/Armours/Doryani's Boots.webp?v=2"),
            "icons/bases/Doryani_s_Boots.webp_v_2"
        );
        assert_eq!(caminho_da_imagem("Solta-1_b.webp"), "icons/bases/Solta-1_b.webp");
        assert_eq!(caminho_da_imagem(""), "");
    }

    /// Um cartão de base como o da página de hoje: a figura num link, o nome em outro.
    fn cartao(nome: &str, arquivo: &str, corpo: &str) -> String {
        format!(
            r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="whiteitem Quiver" data-hover="https://cdn.poe2db.tw/cache2/us/x" href="x"><img loading="lazy" decoding="async" src="https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Basetypes/{arquivo}.webp" alt="{arquivo}" class="w2" /></a></div><div class="flex-grow-1 ms-2"><a class="whiteitem Quiver" data-hover="https://cdn.poe2db.tw/cache2/us/x" href="x">{nome}</a><div>{corpo}</div></div></div></div>"#
        )
    }

    const UNICO: &str = r#"<div class="col"><div class="d-flex border-top rounded"><div class="flex-shrink-0"><a class="UniqueItems UniqueItem" href="Blackgleam"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Uniques/Blackgleam.webp" alt="Blackgleam" class="w2" /></a></div><div class="flex-grow-1 ms-2"><div><a class="UniqueItem" href="/us/Blackgleam"><span class="uniqueName">Blackgleam</span> <span class="uniqueTypeLine">Fire Quiver</span></a></div><div class="implicitMod">de um único</div></div></div></div>"#;

    /// Uma página de classe pequena: a aba dos itens, a calculadora e o `ModsView`.
    fn pagina_de_teste(aba: &str, cartoes: &str, view: &Value) -> String {
        format!(
            r#"<html><div id="{aba}" class="tab-pane fade"><h5 class="card-header">Item /2 </h5>{cartoes}</div><div id="ModifiersCalc" class="tab-pane"><script>$(function(){{ new ModsView({view});
}});</script>{depois}</div></html>"#,
            depois = cartao("Depois da calculadora", "Fora", "")
        )
    }

    #[test]
    fn as_bases_saem_dos_cartoes_da_aba_dos_itens() {
        let fogo = cartao(
            "Fire Quiver",
            "QuiverFire",
            r#"<div class="property">Block chance: <span class="colourDefault">25%</span></div><div class="property">Armour: 10</div><div class="requirements">Requires:  <span class="colourDefault">Level 8</span>, 11 Dex</div><div class="implicitMod">Adds <span class='mod-value'>3</span> to <span class='mod-value'>5</span> Fire damage<br>Segunda linha</div><div class="implicitMod">Outro &amp; mais</div>"#,
        );
        let simples = cartao("Broadhead Quiver", "QuiverBroadhead", "");
        let html = pagina_de_teste("QuiversItem", &format!("{fogo}{UNICO}{simples}"), &json!({}));
        assert_eq!(
            bases(&html, "Quivers").unwrap(),
            [
                BaseLida {
                    name: "Fire Quiver".to_owned(),
                    img: "https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Basetypes/QuiverFire.webp".to_owned(),
                    props: vec!["Block chance: 25%".to_owned(), "Armour: 10".to_owned()],
                    req: "Requires: Level 8, 11 Dex".to_owned(),
                    lvl: 8,
                    implicit: vec!["Adds 3 to 5 Fire damage".to_owned(), "Segunda linha".to_owned(), "Outro & mais".to_owned()],
                },
                BaseLida {
                    name: "Broadhead Quiver".to_owned(),
                    img: "https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Basetypes/QuiverBroadhead.webp".to_owned(),
                    props: vec![],
                    req: String::new(),
                    lvl: 0,
                    implicit: vec![],
                },
            ]
        );
        assert!(bases(&html, "Bows").unwrap().is_empty(), "a aba é a da classe pedida");
    }

    #[test]
    fn a_base_fora_do_jogo_sai_depois_de_pareada() {
        let base = |nome: &str| BaseLida {
            name: nome.to_owned(),
            img: String::new(),
            props: vec![],
            req: String::new(),
            lvl: 0,
            implicit: vec![],
        };
        // A página em português lista a base sem a marca, na mesma posição.
        let en = vec![base("Venerable Defender"), base("[DNT-UNUSED] Venerable Defender"), base("Runeforged Grand Targe")];
        let pt = [base("Defensor Respeitável"), base("Defensor Respeitável"), base("Broquel Grandioso Runiforjado")];
        let pareadas = bases_pareadas(en, &pt);
        assert_eq!(
            pareadas.iter().map(|b| (b.name.as_str(), b.pt.as_str())).collect::<Vec<_>>(),
            [("Venerable Defender", "Defensor Respeitável"), ("Runeforged Grand Targe", "Broquel Grandioso Runiforjado")]
        );
        // Sem a página em português, o nome em inglês vale nos dois idiomas.
        assert_eq!(bases_pareadas(vec![base("Golden Shield")], &[])[0].pt, "Golden Shield");
        assert!(fora_do_jogo("[DNT-UNUSED] Unused Staff") && !fora_do_jogo("Golden Shield"));
    }

    #[test]
    fn o_implicito_em_portugues_de_antes_fica_se_o_ingles_e_o_mesmo() {
        let base = |nome: &str, implicito: &str| BaseLida {
            name: nome.to_owned(),
            img: String::new(),
            props: vec![],
            req: String::new(),
            lvl: 0,
            implicit: if implicito.is_empty() { vec![] } else { vec![implicito.to_owned()] },
        };
        let antes = json!({"bases": [
            {"name": "Splintered Tower Shield", "implicit": ["Grants Skill: Raise Shield"], "ptImplicit": ["Concede Habilidade: Erguer Escudo"]},
            {"name": "Hardwood Targe", "implicit": ["Grants Skill: Raise Shield"], "ptImplicit": ["Concede Habilidade: Erguer Escudo"]},
            {"name": "Sem português", "implicit": ["Grants Skill: Parry"], "ptImplicit": []},
        ]});
        // A página em português lista as bases sem a habilidade concedida; a última, com o implícito traduzido.
        let en = vec![
            base("Splintered Tower Shield", "Grants Skill: Raise Shield"),
            base("Hardwood Targe", "Grants Skill: Parry"),
            base("Sem português", "Grants Skill: Parry"),
            base("Sem implícito", ""),
            base("Traduzida", "+10 to Armour"),
        ];
        let pt = [base("a", ""), base("b", ""), base("c", ""), base("d", ""), base("e", "+10 de Armadura")];
        let mut pareadas = bases_pareadas(en, &pt);
        assert_eq!(implicitos_de_antes(&mut pareadas, &antes), 1);
        let traduzidos: Vec<&[String]> = pareadas.iter().map(|b| b.pt_implicit.as_slice()).collect();
        assert_eq!(traduzidos[0], ["Concede Habilidade: Erguer Escudo"], "o inglês é o mesmo: fica o de antes");
        assert!(traduzidos[1].is_empty(), "o inglês mudou: o português de antes não serve");
        assert!(traduzidos[2].is_empty() && traduzidos[3].is_empty());
        assert_eq!(traduzidos[4], ["+10 de Armadura"], "o que a página traduz não muda");
    }

    #[test]
    fn as_bases_em_portugues_e_as_das_macas() {
        let aljava = cartao(
            "Aljava de Fogo",
            "QuiverFire",
            r#"<div class="requirements">Requer:  <span class="colourDefault">Nível 16</span></div>"#,
        );
        // As maças vêm com o slug sem os sublinhados; outras classes, com `...BaseItem`.
        let das_macas = pagina_de_teste("OneHandMacesItem", &aljava, &json!({}));
        let lidas = bases(&das_macas, "One_Hand_Maces").unwrap();
        assert_eq!((lidas.len(), lidas[0].name.as_str(), lidas[0].req.as_str(), lidas[0].lvl), (1, "Aljava de Fogo", "Requer: Nível 16", 16));
        let generica = pagina_de_teste("ArmourBaseItem", &aljava, &json!({}));
        assert_eq!(bases(&generica, "Body_Armours_str").unwrap().len(), 1);
        // Nas armas e nas joias, a página em português traduz o id da aba: vale a única aba `...Item`, se a conta de
        // bases bater com a da página em inglês.
        let traduzida = pagina_de_teste("EspadasdeUmaMãoItem", &aljava, &json!({}));
        assert!(bases(&traduzida, "One_Hand_Swords").unwrap().is_empty(), "pelo slug não acha");
        let lidas = bases_em_portugues(&traduzida, "One_Hand_Swords", 1).unwrap();
        assert_eq!(lidas.iter().map(|base| base.name.as_str()).collect::<Vec<_>>(), ["Aljava de Fogo"]);
        assert!(bases_em_portugues(&traduzida, "One_Hand_Swords", 2).unwrap().is_empty(), "outra conta: outra coisa");
        assert_eq!(bases_em_portugues(&das_macas, "One_Hand_Maces", 9).unwrap().len(), 1, "achou pelo slug: vale");
        // O U+3164 (o "espaço" invisível que a página em português põe em alguns textos) fica como veio: quem o tira é
        // o motor, ao abrir o arquivo (`without_filler`, no `gde-core`).
        assert_eq!(texto("\u{3164}(20—23)% mais dano mágico"), "\u{3164}(20—23)% mais dano mágico");
    }

    fn etiqueta(id: &str, nome: &str) -> String {
        format!(r#"<span class="badge bg-primary crafting{id}" data-tag="{id}">{nome}</span>"#)
    }

    fn view_de_teste(pt: bool) -> Value {
        let escolhe = |en: &str, br: &str| if pt { br.to_owned() } else { en.to_owned() };
        let link = |nome: &str| format!(r#"<a class="item_currency" data-hover="?s=LZ4ujEwc" href="x"><img src="x.webp" height="16" />{nome}</a>"#);
        json!({
            "opt": {"ItemClassesCode": "Quiver"},
            "config": {"corrupted": {"class": "x", "title": escolhe("<span class=\"corrupted\">Corrupted</span>", "<span class=\"corrupted\">Corrompido</span>")}},
            "normal": [
                {"Name": escolhe("of the Mongoose", "do Mangusto"), "Level": "1", "ModGenerationTypeID": "2",
                 "ModFamilyList": ["Dexterity"], "DropChance": "1000", "hover": "?s=LZ4ujEwczH6dppHQ4DupfOEnSygn7M%3D",
                 "mod_no": [etiqueta("attribute", &escolhe("Attribute", "Atributo"))],
                 "str": escolhe("<span class='mod-value'>+(5<span class=\"ndash\">—</span>8)</span> to Dexterity",
                                "<span class='mod-value'>+(5<span class=\"ndash\">—</span>8)</span> à Destreza")},
                {"Name": "sem peso", "Level": "5", "ModGenerationTypeID": "2", "ModFamilyList": ["Dexterity"],
                 "DropChance": "0", "mod_no": [etiqueta("fora", "Fora")], "str": "fora"},
                {"Name": "implícito", "Level": "5", "ModGenerationTypeID": "3", "ModFamilyList": ["Dexterity"],
                 "DropChance": "10", "mod_no": [], "str": "fora"},
                // Mesma família, lado e nível da primeira: o id repete. Em português o nível não confere.
                {"Name": "of the Twin", "Level": if pt { "2" } else { "1" }, "ModGenerationTypeID": "2",
                 "ModFamilyList": ["Dexterity"], "DropChance": 0.5, "mod_no": [], "str": escolhe("gêmeo", "outro")},
            ],
            "essence": [
                {"Code": "Strength2", "Name": link(&escolhe("Lesser Essence of the Infinite", "Essência de Infinitude Inferior")),
                 "Level": "11", "ModGenerationTypeID": "2", "ModFamilyList": ["Strength"], "DropChance": 0,
                 "IsAlloy": false, "IsPerfect": "0", "Removes": false, "reqlvl": 8,
                 "mod_no": [etiqueta("attribute", &escolhe("Attribute", "Atributo"))], "spawn_no": ["quiver", "default"],
                 "str": escolhe("+(9—12) to Strength", "+(9—12) à Força")},
            ],
            "perfect_essence": [
                {"Code": "AlloyChanceToChain1", "Name": link(&escolhe("Mystic Alloy", "Liga Mística")), "Level": "45",
                 "ModGenerationTypeID": "2", "ModFamilyList": ["Chain"], "DropChance": 0, "IsAlloy": true,
                 "IsPerfect": "1", "Removes": true, "reqlvl": "36", "mod_no": [], "spawn_no": ["default"],
                 "str": escolhe("Chain", "Propaga")},
                {"Name": link("Sem Code"), "Level": "72", "ModGenerationTypeID": "1", "ModFamilyList": ["SpellSkillLevel"],
                 "DropChance": 0, "IsAlloy": false, "IsPerfect": 1, "Removes": true, "mod_no": [], "str": "x"},
            ],
            "desecrated": [
                {"Name": escolhe("Amanamu's", "(Amanamu)"), "Level": "65", "ModGenerationTypeID": "1",
                 "ModFamilyList": ["ProjectileDamage"], "DropChance": 1, "type": "Desecrated",
                 "mod_no": [r#"<span class="badge bg-primary craftingamanamu_mod" data-tag="amanamu_mod"><i>amanamu</i></span>"#,
                            etiqueta("damage", &escolhe("Damage", "Dano"))],
                 "str": escolhe("<span class=\"KeywordPopups\" data-hover=\"?s=LZ4\">Projectiles</span> deal more", "Projéteis causam mais")},
            ],
            "socketable": [
                {"Name": link(&escolhe("Desert Rune", "Runa do Deserto")), "ModFamilyList": ["FireResistance"],
                 "str": escolhe("+12% to Fire Resistance", "+12% de Resistência a Fogo")},
            ],
            "soul": [],
            "corrupted": [
                {"Name": "CorruptionIncreasedMana1", "Level": "1", "ModGenerationTypeID": "5", "ModFamilyList": ["IncreasedMana"],
                 "DropChance": 1, "mod_no": [etiqueta("mana", "Mana")], "str": escolhe("+(20—25) to maximum Mana", "+(20—25) de mana máximo")},
            ],
            "corruption_upgrade": [
                {"Level": "1", "ModGenerationTypeID": "3", "ModFamilyList": [], "DropChance": 1, "mod_no": [], "str": "y"},
            ],
            "bonded": [{"str": "a"}, {"str": "b"}],
            "rotmother": [],
        })
    }

    fn classe_de_teste() -> Montada {
        let quivers = CLASSES.iter().find(|classe| classe.slug == "Quivers").unwrap();
        let us = pagina_de_teste(
            "QuiversItem",
            &cartao("Fire Quiver", "QuiverFire", r#"<div class="requirements">Requires: Level 8</div><div class="implicitMod">Adds 3 to 5 Fire damage</div>"#),
            &view_de_teste(false),
        );
        let pt = pagina_de_teste(
            "QuiversItem",
            &cartao("Aljava de Fogo", "QuiverFire", r#"<div class="requirements">Requer: Nível 8</div><div class="implicitMod">Adiciona de 3 a 5 de dano de fogo</div>"#),
            &view_de_teste(true),
        );
        let mut nomes = NomesDasEtiquetas::default();
        let montada = montar(quivers, &us, &pt, &mut nomes, &Pesos::default()).unwrap();
        let guardados: Vec<_> = nomes.0.iter().map(|(etiqueta, nome)| (etiqueta.as_str(), nome.en.as_deref(), nome.pt.as_deref())).collect();
        assert_eq!(
            guardados,
            [
                ("attribute", Some("Attribute"), Some("Atributo")),
                ("damage", Some("Damage"), Some("Dano")),
                ("mana", Some("Mana"), Some("Mana")),
            ],
            "só as etiquetas das linhas que ficam, sem as de lorde"
        );
        montada
    }

    /// O arquivo de uma classe, campo a campo e na ordem do script antigo. Só o `id` mudou.
    /// Uma linha de modificador como a página a manda, só com o que o pareamento olha.
    fn linha_de_teste(familia: &str, nivel: &str, texto: &str) -> Value {
        json!({"Level": nivel, "ModGenerationTypeID": "2", "ModFamilyList": [familia], "DropChance": "1000", "str": texto})
    }

    /// Com as duas páginas no passo, o par é o da mesma posição, como sempre foi.
    #[test]
    fn no_passo_o_par_e_o_da_mesma_posicao() {
        let en = [linha_de_teste("Strength", "1", "+(5—8) to Strength"), linha_de_teste("Strength", "11", "+(9—12) to Strength")];
        let pt = [linha_de_teste("Strength", "1", "+(5—8) à Força"), linha_de_teste("Strength", "11", "+(9—12) à Força")];
        let pares = parear(&en, &pt);
        assert_eq!(pares, [Some(&pt[0]), Some(&pt[1])]);
        // Sem números no texto e com o nível diferente, não há por onde achar: fica sem português.
        let en = [linha_de_teste("Dexterity", "1", "gêmeo")];
        let pt = [linha_de_teste("Dexterity", "2", "outro")];
        assert_eq!(parear(&en, &pt), [None]);
    }

    /// As páginas de 12 e 13/12/2026: a em português com linhas a mais no meio. Pela posição, tudo dali para a frente
    /// ficava sem português; pela chave, cada linha acha a dela.
    #[test]
    fn fora_do_passo_a_linha_e_achada_pela_chave() {
        let en = [
            linha_de_teste("Strength", "1", "+(5—8) to Strength"),
            linha_de_teste("FireResistance", "1", "+(6—10)% to Fire Resistance"),
            linha_de_teste("FireResistance", "12", "+(11—15)% to Fire Resistance"),
            linha_de_teste("Life", "1", "+(10—19) to maximum Life"),
        ];
        let pt = [
            linha_de_teste("Strength", "1", "+(5—8) à Força"),
            // Duas linhas provisórias que a página em inglês já não tem.
            linha_de_teste("FreezeBuildup", "1", "(10—20)% de acúmulo de congelamento"),
            linha_de_teste("ShockChance", "1", "(10—20)% de chance de eletrizar"),
            linha_de_teste("FireResistance", "1", "+(6—10)% à resistência a fogo"),
            linha_de_teste("FireResistance", "12", "+(11—15)% à resistência a fogo"),
            linha_de_teste("Life", "1", "+(10—19) de vida máxima"),
        ];
        let pares = parear(&en, &pt);
        assert_eq!(pares, [Some(&pt[0]), Some(&pt[3]), Some(&pt[4]), Some(&pt[5])]);
    }

    /// Mesma família, lado e nível, mas outros números: é outra linha, e fica sem português em vez de ganhar o texto
    /// errado. E a linha em português que já é par de uma (pela posição) não vira par de outra.
    #[test]
    fn a_chave_nao_junta_linhas_de_numeros_diferentes_nem_repete_o_par() {
        let en = [
            linha_de_teste("Mana", "5", "+(10—14) to maximum Mana"),
            linha_de_teste("Life", "5", "+(20—29) to maximum Life"),
            linha_de_teste("Life", "5", "+(20—29) to maximum Life"),
            linha_de_teste("Life", "5", "+(20—29) to maximum Life"),
        ];
        let pt = [
            linha_de_teste("Extra", "5", "a mais"),
            linha_de_teste("Mana", "5", "+(15—19) de mana máximo"),
            linha_de_teste("Life", "5", "+(20—29) de vida máxima (a)"),
            linha_de_teste("Life", "5", "+(20—29) de vida máxima (b)"),
        ];
        let pares = parear(&en, &pt);
        assert_eq!(pares[0], None, "os números da Mana não batem");
        // As das posições 2 e 3 conferem pela posição; a da 1 vai à procura e não sobrou linha de vida livre.
        assert_eq!(pares[1], None);
        assert_eq!(pares[2], Some(&pt[2]));
        assert_eq!(pares[3], Some(&pt[3]));

        // Três iguais na chave, todas fora de posição: ganham as duas que há, na ordem, cada uma só uma vez.
        let en = [en[1].clone(), en[2].clone(), en[3].clone()];
        let pt = [pt[0].clone(), pt[0].clone(), pt[0].clone(), pt[2].clone(), pt[3].clone()];
        assert_eq!(parear(&en, &pt), [Some(&pt[3]), Some(&pt[4]), None]);
    }

    /// A lista que a página em português ainda não tem (os Bloodmarks, em 13/12/2026): as linhas ficam sem português e
    /// o título é o da página em inglês, não o id da fonte.
    #[test]
    fn fonte_que_falta_na_pagina_em_portugues_fica_com_o_titulo_em_ingles() {
        let en = json!({
            "config": {"bloodmark": {"title": "<a class=\"KeywordPopups\" href=\"Bloodmarks\">Bloodmarks</a>"}},
            "bloodmark": [{"Name": "of Blood", "Level": "65", "ModGenerationTypeID": "2", "ModFamilyList": [],
                           "DropChance": 1, "mod_no": [], "str": "Grants Skill: Unleash"}],
        });
        let pt = json!({"config": {}});
        let fontes = fontes(&en, &pt, &mut Ids::default(), &mut NomesDasEtiquetas::default());
        assert_eq!(fontes.len(), 1);
        assert_eq!((fontes[0].id, fontes[0].title.en.as_str(), fontes[0].title.pt.as_str()), ("bloodmark", "Bloodmarks", "Bloodmarks"));
        assert_eq!((fontes[0].rows[0].en.as_str(), fontes[0].rows[0].pt.as_str()), ("Grants Skill: Unleash", ""));
        assert_eq!(fontes[0].rows[0].id, "bloodmark:x:2:65");
    }

    /// A página em português já tem a lista dos Bloodmarks (16/12/2026), mas eles ficam em inglês até o mantenedor pedir:
    /// o título, o nome e o texto. As outras fontes continuam traduzidas.
    #[test]
    fn os_bloodmarks_ficam_em_ingles_mesmo_com_a_pagina_traduzida() {
        let view = |titulo: &str, nome: &str, texto: &str| {
            let linha = json!({"Name": nome, "Level": "65", "ModGenerationTypeID": "2", "ModFamilyList": [],
                               "DropChance": 1, "mod_no": [], "str": texto});
            json!({
                "config": {"bloodmark": {"title": titulo}, "corrupted": {"title": titulo}},
                "bloodmark": [linha.clone()],
                "corrupted": [linha],
            })
        };
        let en = view("Title", "of Blood", "Grants Skill: Unleash");
        let pt = view("Título", "de Sangue", "Concede Habilidade: Desencadear");
        let fontes = fontes(&en, &pt, &mut Ids::default(), &mut NomesDasEtiquetas::default());
        let vista = |id: &str| {
            let fonte = fontes.iter().find(|fonte| fonte.id == id).unwrap();
            let nome = fonte.rows[0].name.as_ref().unwrap().pt.as_str().unwrap().to_owned();
            (fonte.title.pt.clone(), nome, fonte.rows[0].pt.clone())
        };
        assert_eq!(vista("bloodmark"), ("Title".into(), "of Blood".into(), String::new()));
        assert_eq!(vista("corrupted"), ("Título".into(), "de Sangue".into(), "Concede Habilidade: Desencadear".into()));
    }

    /// A linha de Bloodmark guarda de qual Bloodvial ela sai, pela marca do povo do conquistador; no amuleto, uma linha
    /// pode sair de dois. As outras fontes e os modificadores normais não ganham o campo.
    #[test]
    fn o_bloodmark_guarda_o_dono_do_bloodvial() {
        let linha = |marcas: Value| {
            json!({"Name": "of Blood", "Level": "65", "ModGenerationTypeID": "2", "ModFamilyList": [], "DropChance": 1,
                   "mod_no": [], "fossil_no": marcas, "str": "Grants Skill: Unleash"})
        };
        let en = json!({
            "bloodmark": [
                linha(json!(["conquerors_maraketh_mod", "conquerors_vampire_mod"])),
                linha(json!(["poison", "conquerors_karui_mod", "chaos"])),
                linha(json!(["defences", "conquerors_ezomyte_mod"])),
                linha(json!(["conquerors_novo_mod"])),
            ],
            "corrupted": [linha(json!(["conquerors_karui_mod"]))],
        });
        let fontes = fontes(&en, &json!({}), &mut Ids::default(), &mut NomesDasEtiquetas::default());
        let donos = |fonte: &str| -> Vec<Vec<String>> {
            fontes.iter().find(|f| f.id == fonte).unwrap().rows.iter().map(|linha| linha.vials.clone()).collect()
        };
        assert_eq!(donos("bloodmark"), [vec!["rithva", "sevira"], vec!["komaki"], vec!["eldra"], vec!["novo"]]);
        assert_eq!(donos("corrupted"), [Vec::<String>::new()]);
        let gravada = serde_json::to_string(&fontes).unwrap();
        assert!(gravada.contains(r#""vials":["rithva","sevira"]"#), "{gravada}");
        assert_eq!(gravada.matches("\"vials\"").count(), 4, "só as linhas de Bloodmark ganham o campo");
    }

    /// A linha que chega sem texto em inglês fica com o do arquivo de antes; a que tem texto não é mexida, e a que não
    /// existia antes fica vazia.
    #[test]
    fn linha_sem_texto_em_ingles_fica_com_o_de_antes() {
        let mut montada = classe_de_teste();
        let id = montada.dados.mods[0].id.clone();
        let outro = montada.dados.sources[0].rows[0].id.clone();
        let com_texto = montada.dados.essences[0].en.clone();
        montada.dados.mods[0].en.clear();
        montada.dados.sources[0].rows[0].en.clear();
        montada.dados.desecrated[0].en.clear();
        let antes = json!({
            "mods": [{"id": id, "en": "+(5—8) to Dexterity"}],
            "essences": [{"id": montada.dados.essences[0].id, "en": "texto velho que não entra"}],
            "desecrated": [{"id": "outra linha", "en": "x"}],
            "sources": [{"id": "corrupted", "rows": [{"id": outro, "en": "+(20—25) to maximum Mana"}]}],
        });
        assert_eq!(textos_de_antes(&mut montada.dados, &antes), 2);
        assert_eq!(montada.dados.mods[0].en, "+(5—8) to Dexterity");
        assert_eq!(montada.dados.sources[0].rows[0].en, "+(20—25) to maximum Mana");
        assert_eq!(montada.dados.essences[0].en, com_texto);
        assert_eq!(montada.dados.desecrated[0].en, "");
    }

    /// A linha que a página em português manda em inglês, ou sem texto, fica com o português do arquivo de antes se a
    /// lista e o inglês são os mesmos. A que a página traduz não muda, a de inglês diferente fica em inglês, e os
    /// Bloodmarks (em inglês por decisão) não entram na conta.
    #[test]
    fn linha_em_ingles_na_pagina_em_portugues_fica_com_o_portugues_de_antes() {
        let mut montada = classe_de_teste();
        let dados = &mut montada.dados;
        let (normal, profanado, da_fonte) = (dados.mods[0].en.clone(), dados.desecrated[0].en.clone(), dados.sources[0].rows[0].en.clone());
        let (essencia, traduzida) = (dados.essences[0].en.clone(), dados.essences[0].pt.clone());
        let (runa, implicito) = (dados.sockets[0].en.clone(), dados.bases[0].implicit[0].clone());
        dados.mods[0].pt.clone_from(&normal);
        dados.desecrated[0].pt.clear();
        dados.sources[0].rows[0].pt.clone_from(&da_fonte);
        dados.sockets[0].pt.clone_from(&runa);
        dados.bases[0].pt_implicit = vec![implicito.clone()];
        dados.sources.push(Fonte {
            id: "bloodmark",
            title: Bilingue { en: "Bloodmarks".to_owned(), pt: "Bloodmarks".to_owned() },
            rows: vec![Linha { en: "Grants Skill: Impurity".to_owned(), ..linha_vazia() }],
        });
        let antes = json!({
            "bases": [{"name": dados.bases[0].name, "implicit": [implicito], "ptImplicit": ["o implícito de antes"]}],
            "mods": [{"en": normal, "pt": "o normal de antes"}, {"en": "outro texto", "pt": "que não entra"}],
            "essences": [{"en": essencia, "pt": "a essência de antes, que não entra"}],
            // O mesmo inglês em outra lista não serve.
            "alloys": [{"en": profanado, "pt": "de outra lista"}],
            "desecrated": [{"en": profanado, "pt": "o profanado de antes"}],
            "sockets": [{"en": runa, "pt": "a runa de antes"}],
            "sources": [
                {"id": "corrupted", "rows": [{"en": da_fonte, "pt": "o corrompido de antes"}]},
                {"id": "bloodmark", "rows": [{"en": "Grants Skill: Impurity", "pt": "Concede Habilidade: Impureza"}]},
            ],
        });
        assert_eq!(portugues_de_antes(dados, &antes), 5);
        assert_eq!(dados.mods[0].pt, "o normal de antes");
        assert_eq!(dados.desecrated[0].pt, "o profanado de antes");
        assert_eq!(dados.sources[0].rows[0].pt, "o corrompido de antes");
        assert_eq!(dados.sockets[0].pt, "a runa de antes");
        assert_eq!(dados.bases[0].pt_implicit, ["o implícito de antes"]);
        assert_eq!(dados.essences[0].pt, traduzida, "o que a página traduz não muda");
        assert_eq!(dados.sources.last().unwrap().rows[0].pt, "", "os Bloodmarks ficam como a outra regra deixou");
        // De novo: não há mais nada em inglês para completar. E o arquivo de antes em inglês não dá português.
        assert_eq!(portugues_de_antes(dados, &antes), 0);
        dados.mods[0].pt.clone_from(&normal);
        assert_eq!(portugues_de_antes(dados, &json!({"mods": [{"en": normal, "pt": normal}, {"en": normal, "pt": ""}]})), 0);
    }

    /// Os três escudos ficam com os modificadores do arquivo de antes, e o aviso conta os tiers e as famílias dos dois
    /// lados: é por ele que se vê quando a calculadora da página ficou inteira.
    #[test]
    fn o_aviso_dos_modificadores_de_antes_conta_tiers_e_familias() {
        assert_eq!(MODIFICADORES_DE_ANTES, ["Tower_Shields", "Targes", "Crest_Shields"]);
        assert!(MODIFICADORES_DE_ANTES.iter().all(|slug| CLASSES.iter().any(|classe| classe.slug == *slug)));
        let guardados = [json!({"fam": "Strength"}), json!({"fam": "Strength"}), json!({"fam": "BaseLocalDefences"})];
        let da_pagina = [Linha { fam: "Strength".to_owned(), ..linha_vazia() }];
        assert_eq!(
            aviso_dos_modificadores_de_antes(&guardados, &da_pagina),
            "a calculadora da página está incompleta: os modificadores ficaram os do arquivo de antes (3 tiers de 2 \
             famílias; a página tem 1 de 1)"
        );
    }

    fn linha_vazia() -> Linha {
        Linha {
            id: String::new(),
            fam: String::new(),
            lado: json!(2),
            lvl: json!(65),
            w: json!(1),
            tags: vec![],
            en: String::new(),
            pt: String::new(),
            name: None,
            lord: None,
            vials: vec![],
            essencia: None,
            est: false,
        }
    }

    /// Os Bloodmarks ficam em inglês, menos onde o arquivo de antes já os tinha em português (as armadilhas): ali o
    /// título, o texto e o nome continuam como estavam. A linha nova, a de texto mudado e as outras fontes não ganham nada.
    #[test]
    fn o_bloodmark_que_ja_estava_em_portugues_continua() {
        let linha = |id: &str, en: &str| Linha {
            id: id.to_owned(),
            fam: "Familia".to_owned(),
            lado: json!(2),
            lvl: json!(65),
            w: json!(1),
            tags: Vec::new(),
            en: en.to_owned(),
            pt: String::new(),
            name: Some(NomeDaLinha { en: json!("of Blood"), pt: json!("of Blood") }),
            lord: None,
            vials: vec!["komaki".to_owned()],
            essencia: None,
            est: false,
        };
        let titulo = || Bilingue { en: "Bloodmarks".to_owned(), pt: "Bloodmarks".to_owned() };
        let mut fontes = vec![
            Fonte { id: "corrupted", title: Bilingue { en: "Corrupted".to_owned(), pt: "Corrupted".to_owned() }, rows: vec![linha("c", "x")] },
            Fonte {
                id: "bloodmark",
                title: titulo(),
                rows: vec![linha("a", "Freeze can be Consumed"), linha("b", "Leech 30%"), linha("nova", "New line")],
            },
        ];
        let antes = json!({"sources": [
            {"id": "corrupted", "title": {"en": "Corrupted", "pt": "Corrompido"}, "rows": [{"id": "c", "en": "x", "pt": "xis"}]},
            {"id": "bloodmark", "title": {"en": "Bloodmarks", "pt": "Marcas de Sangue"}, "rows": [
                {"id": "a", "en": "Freeze can be Consumed", "pt": "O congelamento pode ser consumido", "name": {"en": "of Blood", "pt": "de Sangue"}},
                {"id": "b", "en": "Leech 1%", "pt": "Drena 1%", "name": {"en": "of Blood", "pt": "de Sangue"}},
            ]},
        ]});
        assert_eq!(portugues_de_antes_nas_fontes_em_ingles(&mut fontes, &antes), 1);
        let bloodmarks = &fontes[1];
        assert_eq!(bloodmarks.title.pt, "Marcas de Sangue");
        assert_eq!(bloodmarks.rows[0].pt, "O congelamento pode ser consumido");
        assert_eq!(bloodmarks.rows[0].name.as_ref().unwrap().pt, json!("de Sangue"));
        assert_eq!(bloodmarks.rows[1].pt, "", "o inglês mudou: o português de antes não serve");
        assert_eq!(bloodmarks.rows[2].pt, "", "linha nova fica em inglês");
        assert_eq!((fontes[0].title.pt.as_str(), fontes[0].rows[0].pt.as_str()), ("Corrupted", ""), "só as fontes em inglês");
        // Sem português no arquivo de antes (as outras classes), nada muda.
        let mut em_ingles = vec![Fonte { id: "bloodmark", title: titulo(), rows: vec![linha("a", "Freeze can be Consumed")] }];
        let antes = json!({"sources": [{"id": "bloodmark", "title": {"en": "Bloodmarks", "pt": "Bloodmarks"}, "rows": [
            {"id": "a", "en": "Freeze can be Consumed", "pt": "", "name": {"en": "of Blood", "pt": "of Blood"}},
        ]}]});
        assert_eq!(portugues_de_antes_nas_fontes_em_ingles(&mut em_ingles, &antes), 0);
        assert_eq!((em_ingles[0].title.pt.as_str(), em_ingles[0].rows[0].pt.as_str()), ("Bloodmarks", ""));
    }

    /// A essência e a liga que a página em português da classe ainda não tem ficam com o português que outra classe já
    /// tinha para a mesma linha (o mesmo material e o mesmo inglês) e para o mesmo material. A que já veio traduzida
    /// não é mexida.
    #[test]
    fn a_essencia_sem_portugues_fica_com_o_de_outra_classe() {
        let mut das_outras = PortuguesDasOutras::default();
        das_outras.guardar(&json!({
            "essences": [
                {"id": "Strength2", "en": "+(9—12) to Strength", "pt": "outro texto, que não entra",
                 "essence": {"en": "Lesser Essence of the Infinite", "pt": "outro nome, que não entra"}},
                {"id": "sem tradução", "en": "x", "pt": "", "essence": {"en": "Essence of X", "pt": "Essence of X"}},
            ],
            "alloys": [
                {"id": "AlloyChanceToChain1", "en": "Chain", "pt": "Propaga", "essence": {"en": "Mystic Alloy", "pt": "Liga Mística"}},
                {"id": "AlloyChanceToChain1", "en": "Chain twice", "pt": "Propaga duas vezes", "essence": {"en": "Mystic Alloy", "pt": "segundo nome, que não entra"}},
            ],
            "mods": [{"id": "AlloyChanceToChain1", "en": "Chain", "pt": "de outra lista, que não entra"}],
        }));
        assert_eq!(das_outras.textos.len(), 3);
        assert_eq!(das_outras.nomes.len(), 2);

        let mut montada = classe_de_teste();
        let liga = montada.dados.alloys.iter().position(|linha| linha.id == "AlloyChanceToChain1").expect("a liga de teste");
        assert_eq!(montada.dados.alloys[liga].pt, "Propaga");
        // Como a página em português das armadilhas em 21/12/2026: a linha sem texto e o nome em inglês.
        montada.dados.alloys[liga].pt.clear();
        let nome = &mut montada.dados.alloys[liga].essencia.as_mut().unwrap().essence;
        nome.pt.clone_from(&nome.en);
        assert_eq!(das_outras.completar(&mut montada.dados), 1);
        assert_eq!(montada.dados.alloys[liga].pt, "Propaga");
        assert_eq!(montada.dados.alloys[liga].essencia.as_ref().unwrap().essence.pt, "Liga Mística");
        // A essência que a página trouxe em português fica com o da página.
        assert_eq!(montada.dados.essences[0].pt, "+(9—12) à Força");
        assert_eq!(montada.dados.essences[0].essencia.as_ref().unwrap().essence.pt, "Essência de Infinitude Inferior");
        // O inglês mudou: o português de antes não serve, e a linha fica em inglês.
        montada.dados.alloys[liga].pt.clear();
        montada.dados.alloys[liga].en = "Chain three times".to_owned();
        assert_eq!(das_outras.completar(&mut montada.dados), 0);
        assert_eq!(montada.dados.alloys[liga].pt, "");
        // Sem nada lido (a primeira importação, uma pasta vazia), nada muda.
        assert_eq!(PortuguesDasOutras::ler(Path::new("pasta que não existe")).completar(&mut montada.dados), 0);
    }

    #[test]
    fn o_arquivo_da_classe_sai_no_formato_do_script_antigo() {
        let montada = classe_de_teste();
        let esperado = concat!(
            r#"{"slug":"Quivers","group":"offhand","kind":"quiver","attr":"","code":"Quiver","title":{"en":"Quivers","pt":"Quivers"},"#,
            r#""bases":[{"name":"Fire Quiver","img":"icons/bases/QuiverFire.webp","props":[],"req":"Requires: Level 8","lvl":8,"#,
            r#""implicit":["Adds 3 to 5 Fire damage"],"pt":"Aljava de Fogo","ptProps":[],"ptImplicit":["Adiciona de 3 a 5 de dano de fogo"]}],"#,
            r#""mods":[{"id":"Dexterity:2:1","fam":"Dexterity","gen":2,"lvl":1,"w":1000,"tags":["attribute"],"en":"+(5—8) to Dexterity","#,
            r#""pt":"+(5—8) à Destreza","name":{"en":"of the Mongoose","pt":"do Mangusto"}},"#,
            r#"{"id":"Dexterity:2:1#2","fam":"Dexterity","gen":2,"lvl":1,"w":0.5,"tags":[],"en":"gêmeo","pt":"","#,
            r#""name":{"en":"of the Twin","pt":"of the Twin"}}],"#,
            r#""essences":[{"id":"Strength2","fam":"Strength","gen":2,"lvl":11,"w":0,"tags":["attribute"],"en":"+(9—12) to Strength","#,
            r#""pt":"+(9—12) à Força","essence":{"en":"Lesser Essence of the Infinite","pt":"Essência de Infinitude Inferior"},"#,
            r#""perfect":false,"alloy":false,"removes":false,"req":8,"items":["quiver","default"]},"#,
            r#"{"id":"Essence:SpellSkillLevel:1:72","fam":"SpellSkillLevel","gen":1,"lvl":72,"w":0,"tags":[],"en":"x","pt":"x","#,
            r#""essence":{"en":"Sem Code","pt":"Sem Code"},"perfect":true,"alloy":false,"removes":true,"req":0,"items":[]}],"#,
            r#""alloys":[{"id":"AlloyChanceToChain1","fam":"Chain","gen":2,"lvl":45,"w":0,"tags":[],"en":"Chain","pt":"Propaga","#,
            r#""essence":{"en":"Mystic Alloy","pt":"Liga Mística"},"perfect":true,"alloy":true,"removes":true,"req":36,"items":["default"]}],"#,
            r#""desecrated":[{"id":"Desecrated:ProjectileDamage:1:65","fam":"ProjectileDamage","gen":1,"lvl":65,"w":1,"tags":["damage"],"#,
            r#""en":"Projectiles deal more","pt":"Projéteis causam mais","name":{"en":"Amanamu's","pt":"(Amanamu)"},"lord":"amanamu"}],"#,
            r#""sockets":[{"name":{"en":"Desert Rune","pt":"Runa do Deserto"},"fam":"FireResistance","en":"+12% to Fire Resistance","#,
            r#""pt":"+12% de Resistência a Fogo"}],"#,
            r#""sources":[{"id":"corrupted","title":{"en":"Corrupted","pt":"Corrompido"},"rows":[{"id":"corrupted:IncreasedMana:5:1","#,
            r#""fam":"IncreasedMana","gen":5,"lvl":1,"w":1,"tags":["mana"],"en":"+(20—25) to maximum Mana","pt":"+(20—25) de mana máximo","#,
            r#""name":{"en":"CorruptionIncreasedMana1","pt":"CorruptionIncreasedMana1"}}]},"#,
            r#"{"id":"sacrifice","title":{"en":"sacrifice","pt":"sacrifice"},"rows":[{"id":"sacrifice:x:3:1","fam":"","gen":3,"lvl":1,"w":1,"#,
            r#""tags":[],"en":"y","pt":"y","name":{"en":null,"pt":null}}]}]}"#,
        );
        assert_eq!(serde_json::to_string(&montada.dados).unwrap(), esperado);
        assert_eq!(montada.figuras, ["https://cdn.poe2db.tw/image/Art/2DItems/Quivers/Basetypes/QuiverFire.webp"]);
        assert_eq!((montada.ids.pelo_code, montada.ids.montados, montada.ids.repetidos), (2, 6, 1));
        assert_eq!(montada.fora, [("bonded".to_owned(), 2)], "a lista que o importador não lê aparece no resumo");
        assert!(montada.resumo(0).starts_with("Quivers: 1 bases, 2 tiers, 2 essências, 1 ligas, 0 emoções, 1 profanados, 1 soquetáveis, 2 outras fontes; ids: 2 pelo Code, 6 montados, 1 repetidos"));
        assert!(montada.resumo(0).ends_with("listas da página que o importador não lê: bonded (2)"));
    }

    /// O jewel: a página é a do item, com a base no cartão dele, a lista `liquid` das emoções e todo peso em 1.
    #[test]
    fn o_jewel_sai_da_pagina_do_item_com_as_emocoes() {
        let pagina = |nome: &str, view: &Value| {
            format!(
                concat!(
                    r#"<html><div id="RubyJewelStr" class="tab-pane"><div realm="poe2" class="newItemPopup NormalPopup item-popup--poe2 ">"#,
                    r#"<div class="itemName typeLine"><span class="lc">{}</span></div><div class="property">Jewels</div>"#,
                    r#"<div class="implicitMod">local jewel effect base radius [1000]</div></div>"#,
                    r#"<div class="itemboximage"><img loading="lazy" src="https://cdn.poe2db.tw/image/Art/2DItems/Jewels/SpecialRubyJewel.webp"/></div></div>"#,
                    "<script>new ModsView({});</script></html>"
                ),
                nome, view
            )
        };
        let raio = |texto: &str| json!({"Level": "1", "ModGenerationTypeID": "1", "ModFamilyList": ["JewelRadiusLargerRadius"], "DropChance": 1, "str": texto});
        let emocao = |link: &str, texto: &str| {
            json!({"Name": format!(r#"<a class="whiteitem" href="x">{link}</a>"#), "Level": "1", "reqlvl": 0, "ModGenerationTypeID": "2", "ModFamilyList": ["AncientX"], "str": texto})
        };
        let profanado = json!({"Level": "1", "ModGenerationTypeID": "1", "ModFamilyList": ["AbyssJewelMod"], "DropChance": 1, "str": "(5—8)% increased Minion Damage<br>minion area of effect +% [3,6]"});
        let en = json!({
            "normal": [raio("Upgrades Radius to Large<br>local jewel effect base radius [300]")],
            "liquid": [emocao("Ancient Diluted Liquid Ire", "Small Passive Skills in Radius also grant 1% x")],
            "desecrated": [profanado.clone()],
        });
        let br = json!({
            "normal": [raio("Melhora o Raio para Grande<br>local jewel effect base radius [300]")],
            "liquid": [emocao("Ira Líquida Diluída Antiga", "Habilidades Passivas Pequenas no Raio concedem 1% x")],
            "desecrated": [profanado],
        });
        let classe = CLASSES.iter().find(|classe| classe.slug == "Time-Lost_Ruby").unwrap();
        let montada =
            montar(classe, &pagina("Time-Lost Ruby", &en), &pagina("Rubi Perdido no Tempo", &br), &mut NomesDasEtiquetas::default(), &Pesos::default())
                .unwrap();
        let dados = &montada.dados;
        let base = &dados.bases[0];
        assert_eq!((dados.bases.len(), base.name.as_str(), base.pt.as_str()), (1, "Time-Lost Ruby", "Rubi Perdido no Tempo"));
        assert_eq!((base.img.as_str(), base.lvl), ("icons/bases/SpecialRubyJewel.webp", 0));
        assert!(base.props.is_empty() && base.req.is_empty() && base.implicit.is_empty(), "a classe e o raio cru não entram");
        assert_eq!(montada.figuras, ["https://cdn.poe2db.tw/image/Art/2DItems/Jewels/SpecialRubyJewel.webp"]);
        assert_eq!((dados.mods[0].en.as_str(), dados.mods[0].pt.as_str()), ("Upgrades Radius to Large", "Melhora o Raio para Grande"));
        assert_eq!(dados.mods[0].w, 1.0, "sem estimar o peso");
        let emocao = &dados.emotions[0];
        assert_eq!((emocao.id.as_str(), emocao.pt.as_str()), ("Emotion:AncientX:2:1", "Habilidades Passivas Pequenas no Raio concedem 1% x"));
        let material = emocao.essencia.as_ref().expect("a emoção diz o material");
        assert_eq!((material.essence.en.as_str(), material.essence.pt.as_str()), ("Ancient Diluted Liquid Ire", "Ira Líquida Diluída Antiga"));
        assert!(material.removes && !material.perfect && !material.alloy);
        assert_eq!(dados.desecrated[0].en, "(5—8)% increased Minion Damage\nMinions have (3—6)% increased Area of Effect");
        assert!(dados.desecrated[0].pt.ends_with("\nLacaios têm a área de efeito aumentada em (3—6)%"), "{}", dados.desecrated[0].pt);
        assert!(montada.fora.is_empty(), "{:?}", montada.fora);
    }

    #[test]
    fn pagina_sem_bases_ou_sem_modificadores_e_erro() {
        let quivers = CLASSES.iter().find(|classe| classe.slug == "Quivers").unwrap();
        let mut nomes = NomesDasEtiquetas::default();
        let base = cartao("Fire Quiver", "QuiverFire", "");
        let sem_bases = pagina_de_teste("QuiversItem", UNICO, &view_de_teste(false));
        assert_eq!(montar(quivers, &sem_bases, &sem_bases, &mut nomes, &Pesos::default()).unwrap_err().to_string(), "página sem bases");
        let mut view = view_de_teste(false);
        view["normal"] = json!([{"Level": "1", "ModGenerationTypeID": "2", "ModFamilyList": ["Dexterity"], "DropChance": "0"}]);
        let sem_mods = pagina_de_teste("QuiversItem", &base, &view);
        assert_eq!(montar(quivers, &sem_mods, &sem_mods, &mut nomes, &Pesos::default()).unwrap_err().to_string(), "página sem modificadores");
        let sem_view = "<html><div id=\"QuiversItem\"></div></html>";
        assert_eq!(montar(quivers, sem_view, sem_view, &mut nomes, &Pesos::default()).unwrap_err().to_string(), "ModsView não encontrado");
    }

    #[test]
    fn so_rola_no_item_o_que_tem_peso_e_e_prefixo_ou_sufixo() {
        assert!(rola_no_item(&json!({"DropChance": "1000", "ModGenerationTypeID": "1"})));
        assert!(rola_no_item(&json!({"DropChance": 1, "ModGenerationTypeID": 2})));
        assert!(!rola_no_item(&json!({"DropChance": "0", "ModGenerationTypeID": "1"})));
        assert!(!rola_no_item(&json!({"DropChance": "1000", "ModGenerationTypeID": "3"})));
        assert!(!rola_no_item(&json!({"DropChance": "1000"})));
        assert!(!rola_no_item(&json!({"ModGenerationTypeID": "1"})));
    }

    #[test]
    fn as_classes_sao_as_43_do_script_antigo_as_4_da_1_0_e_os_8_jewels() {
        assert_eq!(CLASSES.len(), 55);
        let slugs: HashSet<&str> = CLASSES.iter().map(|classe| classe.slug).collect();
        assert_eq!(slugs.len(), 55, "slug repetido");
        assert_eq!(CLASSES[0], classe("Bows", "weapon", "bow", ""));
        assert_eq!(CLASSES[13], classe("Helmets_str", "armour", "helmet", "str"));
        assert_eq!(CLASSES[30], classe("Boots_dex_int", "armour", "boots", "dex_int"));
        assert_eq!(CLASSES[42], classe("Talismans", "weapon", "talisman", ""));
        // Os escudos, que a 1.0 do jogo dividiu em três classes, ficam onde estavam.
        assert_eq!(CLASSES[10..13].iter().map(|classe| classe.slug).collect::<Vec<_>>(), ["Tower_Shields", "Targes", "Crest_Shields"]);
        assert_eq!(CLASSES[43..47].iter().map(|classe| classe.kind).collect::<Vec<_>>(), ["onesword", "twosword", "dagger", "trap"]);
        assert_eq!(
            CLASSES[47..].iter().map(|classe| (classe.slug, classe.kind)).collect::<Vec<_>>(),
            [
                ("Ruby", "jewel"),
                ("Emerald", "jewel"),
                ("Sapphire", "jewel"),
                ("Diamond", "jewel"),
                ("Time-Lost_Ruby", "timelost"),
                ("Time-Lost_Emerald", "timelost"),
                ("Time-Lost_Sapphire", "timelost"),
                ("Time-Lost_Diamond", "timelost"),
            ]
        );
        assert!(CLASSES[47..].iter().all(|classe| classe.group == JEWEL) && CLASSES[..47].iter().all(|classe| classe.group != JEWEL));
        for classe in CLASSES.iter().filter(|classe| classe.group == "armour") {
            assert!(classe.slug.ends_with(&format!("_{}", classe.attr)), "{}", classe.slug);
        }
    }

    #[test]
    fn as_opcoes_do_comando() {
        let lidas = |parametros: &[&str]| opcoes(&parametros.iter().map(|p| (*p).to_owned()).collect::<Vec<_>>());
        assert_eq!(lidas(&[]).unwrap(), Opcoes::default());
        assert_eq!(
            lidas(&["--cache", "pasta", "--sem-imagens", "Quivers", "Bows"]).unwrap(),
            Opcoes { cache: Some(PathBuf::from("pasta")), pesos_de: None, sem_imagens: true, so_indice: false, so_bases: false, slugs: vec!["Quivers".to_owned(), "Bows".to_owned()] }
        );
        assert!(lidas(&["--so-indice"]).unwrap().so_indice);
        assert!(lidas(&["--so-bases", "Targes"]).unwrap().so_bases);
        assert_eq!(lidas(&["--cache"]).unwrap_err().to_string(), "--cache precisa de uma pasta");
        assert!(lidas(&["--nada"]).unwrap_err().to_string().contains("--nada"));
        assert!(lidas(&["Quiver"]).unwrap_err().to_string().contains("classe Quiver"));
    }

    #[test]
    fn o_indice_lista_o_que_tem_arquivo_e_guarda_os_nomes_das_etiquetas() {
        let raiz = std::env::temp_dir().join(format!("gde-importar-craft-{}", std::process::id()));
        let (assets, saida) = (raiz.join("assets"), raiz.join("saida"));
        fs::create_dir_all(assets.join(PASTA)).unwrap();
        // Uma classe só em `assets/`, outra já gravada na saída (com outra conta de bases), e o índice antigo.
        fs::write(assets.join(PASTA).join("Bows.json"), r#"{"title":{"en":"Bows","pt":"Bows"},"bases":[{},{},{}]}"#).unwrap();
        fs::write(assets.join(PASTA).join("Quivers.json"), r#"{"title":{"en":"Velho","pt":"Velho"},"bases":[{},{},{},{},{}]}"#).unwrap();
        fs::write(
            assets.join(PASTA).join("index.json"),
            r#"{"source":"poe2db.tw","generated":"2026-12-02","classes":[],"tags":{"speed":{"en":"Speed","pt":"Velocidade"},"mana":{"en":"Mana velho","pt":"Mana velha"},"attribute":{"en":"Attribute","pt":"Atributo"}}}"#,
        )
        .unwrap();
        let pastas = Pastas::em(assets, saida.clone());
        let montada = classe_de_teste();
        gravar_compacto(&pastas.gravar("data/craft/Quivers.json"), &montada.dados).unwrap();

        let mut nomes = NomesDasEtiquetas::default();
        nomes.0.insert("mana".to_owned(), NomeDaEtiqueta { en: Some("Mana".to_owned()), pt: None });
        nomes.0.insert("zeta".to_owned(), NomeDaEtiqueta { en: None, pt: None });
        nomes.0.insert("damage".to_owned(), NomeDaEtiqueta { en: Some("Damage".to_owned()), pt: Some("Dano".to_owned()) });
        indice(&pastas, &nomes).unwrap();

        let gravado = fs::read_to_string(saida.join(PASTA).join("index.json")).unwrap();
        let esperado = format!(
            concat!(
                r#"{{"source":"poe2db.tw","generated":"{}","classes":["#,
                r#"{{"slug":"Bows","group":"weapon","kind":"bow","attr":"","title":{{"en":"Bows","pt":"Bows"}},"bases":3}},"#,
                r#"{{"slug":"Quivers","group":"offhand","kind":"quiver","attr":"","title":{{"en":"Quivers","pt":"Quivers"}},"bases":1}}],"#,
                r#""tags":{{"attribute":{{"en":"Attribute","pt":"Atributo"}},"damage":{{"en":"Damage","pt":"Dano"}},"#,
                r#""mana":{{"en":"Mana","pt":"Mana velha"}},"speed":{{"en":"Speed","pt":"Velocidade"}},"zeta":{{"en":"zeta","pt":"zeta"}}}}}}"#,
            ),
            hoje()
        );
        assert_eq!(gravado, esperado);
        fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn os_soquetaveis_numa_lista_por_tipo_como_o_poe2db_manda_desde_22_12() {
        let link = |nome: &str| format!(r#"<a class="whiteitem SoulCore" data-hover="?s=LZ4" href="x">{nome}</a>"#);
        let runa = |nome: &str, texto: &str| {
            json!({"type": "socketable", "Type": "Rune", "Name": link(nome), "ModFamilyList": ["F"], "str": texto})
        };
        let nucleo =
            |nome: &str| json!({"type": "socketable", "Type": "SoulCore", "Name": link(nome), "ModFamilyList": ["G"], "str": "x"});
        let en = json!({
            "normal": [],
            "Rune": [runa("Desert Rune", "+12% to Fire Resistance"), runa("Glacial Rune", "+12% to Cold Resistance")],
            "SoulCore": [nucleo("Soul Core of Atmohua"), nucleo("Soul Core of Cholotl")],
            "bonded": [{"str": "a"}],
        });
        // Na página em português a lista dos núcleos tem outro tamanho: fica sem tradução, e os pares não se misturam.
        let pt = json!({
            "Rune": [runa("Runa do Deserto", "+12% de Resistência a Fogo"), runa("Runa Glacial", "+12% de Resistência a Frio")],
            "SoulCore": [nucleo("Núcleo d'Alma de Atmohua")],
        });
        let lidos = soquetaveis(&en, &pt);
        let nomes: Vec<_> = lidos.iter().map(|s| (s.name.en.as_str(), s.name.pt.as_str(), s.pt.as_str())).collect();
        assert_eq!(
            nomes,
            [
                ("Desert Rune", "Runa do Deserto", "+12% de Resistência a Fogo"),
                ("Glacial Rune", "Runa Glacial", "+12% de Resistência a Frio"),
                ("Soul Core of Atmohua", "Soul Core of Atmohua", ""),
                ("Soul Core of Cholotl", "Soul Core of Cholotl", ""),
            ]
        );
        assert_eq!(listas_fora(&en), [("bonded".to_owned(), 1)], "as listas de soquetáveis contam como lidas");
    }
}
