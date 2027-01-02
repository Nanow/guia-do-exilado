//! `names-pt.json`: o nome oficial em português de cada coisa do jogo, vindo das páginas `/br/` do poe2db.tw (`/pt/` até
//! o fim de 2026). Porte do `import-poe2db-names.mjs`, do `import-boss-names.mjs`, do `import-reward-names.mjs` e do
//! `merge-names-extra.mjs`.
//!
//! **Diferença de propósito:** os scripts antigos refaziam o arquivo do zero. Aqui eles só **acrescentam** o que
//! falta. Desde 01/12/2026 o arquivo foi conferido e corrigido à mão contra o poe2db (áreas com o nome oficial,
//! missões e objetos novos, lixo como `Spirit_Gems` fora), e refazer do zero desfaria isso. Quando o site diz outra
//! coisa para um nome que já existe, o comando avisa e não troca: quem decide é quem mantém o app.

use std::collections::{HashMap, HashSet};

use regex::Regex;
use serde_json::{Map, Value};

use crate::base::{
    decodificar, endereco_do_nome, gravar_json, ler_json, nome_do_endereco, pausa, titulo_do_poe2db, Http, Pastas,
    Recuo, Resultado,
};

const ARQUIVO: &str = "data/names-pt.json";
/// A pasta do português. Até o fim de 2026 era `/pt/`, que em 02/01/2027 respondia 404.
const POE2DB_PT: &str = "https://poe2db.tw/br/";
const POE2DB_US: &str = "https://poe2db.tw/us/";
/// As moedas e os itens do câmbio no site oficial de trade, com os mesmos ids nas duas línguas.
const CAMBIO_EN: &str = "https://www.pathofexile.com/api/trade2/data/static";
const CAMBIO_PT: &str = "https://br.pathofexile.com/api/trade2/data/static";
/// Os grupos do câmbio que ficam em inglês: as Waystones, que a tela monta da base e do tier.
const CAMBIO_FORA: [&str; 1] = ["Waystones"];
/// Os itens do câmbio que ficam em inglês, pelo começo do id. Os Bloodvials e o Bloodstone of Sevira, por decisão de quem
/// mantém o app (14/12/2026, `docs/LIMITACOES.md`). Até 21/12/2026 o grupo Forgemarks inteiro ficava de fora, e até
/// 26/12/2026, a Sanguar Resin, a Thread e o Oil (`crimson-copper`, `-leather` e `-silver`), que o site em português
/// ainda chamava pelo nome de antes da 1.0.0c do jogo; o site trocou o id e o nome (`sanguar-resin`, Resina Sanguar).
const IDS_FORA: [&str; 2] = ["bloodvial-", "bloodstone-"];

/// As páginas de categoria do poe2db cujo título é o nome da classe e cujos links são os itens.
const CATEGORIAS: [&str; 44] = [
    "Claws",
    "Daggers",
    "Wands",
    "One_Hand_Swords",
    "One_Hand_Axes",
    "One_Hand_Maces",
    "Sceptres",
    "Spears",
    "Flails",
    "Bows",
    "Staves",
    "Two_Hand_Swords",
    "Two_Hand_Axes",
    "Two_Hand_Maces",
    "Quarterstaves",
    "Crossbows",
    "Traps",
    "Talismans",
    "Quivers",
    "Shields",
    // A 1.0 dividiu os escudos em três classes; a página `Shields` continua lá, com as três juntas.
    "Tower_Shields",
    "Crest_Shields",
    "Targes",
    "Bucklers",
    "Foci",
    "Gloves",
    "Boots",
    "Body_Armours",
    "Helmets",
    "Amulets",
    "Rings",
    "Belts",
    "Life_Flasks",
    "Mana_Flasks",
    "Charms",
    "Stackable_Currency",
    "Omen",
    "Waystones",
    "Tablet",
    "Jewels",
    "Relics",
    "Skill_Gems",
    "Support_Gems",
    "Spirit_Gems",
];

/// Os chefes que o guia cita.
const CHEFES: [&str; 55] = [
    "The Bloated Miller",
    "Beira of the Rotten Pack",
    "The Devourer",
    "The Brambleghast",
    "The Rust King",
    "The Rotten Druid",
    "Asinia, the Praetor's Consort",
    "Draven, the Eternal Praetor",
    "Lachlann of Endless Lament",
    "The Crowbell",
    "The King in the Mists",
    "The Executioner",
    "Candlemass, the Living Rite",
    "Count Geonor",
    "Rathbreaker",
    "Rudja, the Dread Engineer",
    "Balbala, the Traitor",
    "Jamanra, the Risen King",
    "Jamanra, the Abomination",
    "Kabala, Constrictor Queen",
    "Azarian, the Forsaken Son",
    "Iktab, the Deathlord",
    "Ekbab, Ancient Steed",
    "Zalmarath, the Colossus",
    "Tor Gul, the Defiler",
    "Mighty Silverfist",
    "Xyclucian, the Chimera",
    "Blackjaw, the Remnant",
    "Zicoatl, Warden of the Core",
    "Ignagduk, the Bog Witch",
    "The Queen of Filth",
    "Ketzuli, High Priest of the Sun",
    "Viper Napuatzi",
    "Doryani's Triumph",
    "Mektul, the Forgemaster",
    "Rootdredge",
    // Os Atos 5 e 6, da 1.0 do jogo.
    "Odyg, the Watch Sergeant",
    "Ursea, Matron of the Slumborn",
    "The Vermin Lord",
    "The Profane Colossus",
    "Thrax, Cyclops of Trarthus",
    "Phanos, Last Disciple of Auria",
    "Caelus, Blighted Knight",
    "Heart of the Blight",
    "Armando, the Showman",
    "Siro, the Tortured Beast",
    "Paulius, Protector of the Nine",
    "Nero, Pontifex of Utopia",
    "Magnus, Gavel of the Saviour",
    "Lumerius, the Saviour",
    "Asala, the Divine Sekhema",
    "Doryani, the Prodigium",
    "Tavakai, the Ngakuramakoi",
    "Oriana, the Fractured",
    "The Beast",
];

/// O arquivo aberto, com o que mudou contado para o resumo.
struct Nomes {
    dados: Value,
    novos: usize,
    diferentes: Vec<String>,
}

impl Nomes {
    fn abrir(pastas: &Pastas) -> Resultado<Self> {
        let dados = ler_json(&pastas.ler(ARQUIVO))?;
        if !dados.is_object() {
            return Err(format!("{ARQUIVO}: esperava um objeto").into());
        }
        Ok(Self { dados, novos: 0, diferentes: Vec::new() })
    }

    fn secao(&mut self, nome: &str) -> &mut Map<String, Value> {
        let raiz = self.dados.as_object_mut().expect("conferido em `abrir`");
        let secao = raiz.entry(nome).or_insert_with(|| Value::Object(Map::new()));
        if !secao.is_object() {
            *secao = Value::Object(Map::new());
        }
        secao.as_object_mut().expect("acabou de virar objeto")
    }

    fn tem(&mut self, secao: &str, ingles: &str) -> bool {
        self.secao(secao).contains_key(ingles)
    }

    /// Acrescenta se ainda não existe; se existe com outro nome, só anota a diferença. O nome que aqui ainda está em
    /// inglês conta como faltando: a página em português não tinha a tradução quando ele entrou.
    fn acrescentar(&mut self, secao: &str, ingles: &str, portugues: &str) {
        if !nome_aceitavel(ingles) || !nome_aceitavel(portugues) {
            return;
        }
        match self.secao(secao).get(ingles).and_then(Value::as_str).map(str::to_owned) {
            None => {
                self.secao(secao).insert(ingles.to_owned(), Value::from(portugues));
                self.novos += 1;
            }
            Some(atual) if atual == ingles && atual != portugues => {
                self.secao(secao).insert(ingles.to_owned(), Value::from(portugues));
                self.novos += 1;
            }
            Some(atual) if atual != portugues => {
                self.diferentes.push(format!("{secao}.{ingles}: aqui \"{atual}\", no site \"{portugues}\""));
            }
            Some(_) => {}
        }
    }

    fn gravar(self, pastas: &Pastas) -> Resultado<()> {
        gravar_json(&pastas.gravar(ARQUIVO), &self.dados, Recuo::Um)?;
        println!("{} nomes novos", self.novos);
        if !self.diferentes.is_empty() {
            println!("{} nomes que o site escreve diferente (não trocados):", self.diferentes.len());
            for linha in &self.diferentes {
                println!("  {linha}");
            }
        }
        Ok(())
    }
}

/// Nome vazio ou com `_` é o endereço da página, não um nome (a página sem tradução mostra o endereço no título);
/// `/` é endereço que escapou (`/pt/Shroud`); `DNT` ("do not translate") é item fora de uso no jogo, e o título da
/// página o traz sem os colchetes (`DNT-UNUSED Unused Staff`, que entrou assim até 26/12/2026).
fn nome_aceitavel(nome: &str) -> bool {
    !nome.trim().is_empty()
        && !nome.contains('_')
        && !nome.contains('/')
        && !nome.contains("[DNT")
        && !nome.starts_with("DNT ")
        && !nome.starts_with("DNT-")
}

/// O endereço do link sem a pasta do idioma: o poe2db escreve uns links relativos (`Shroud`) e outros com o caminho
/// inteiro (`/pt/Shroud`). O script antigo guardava o segundo tipo como `/pt/Shroud`.
fn sem_idioma(endereco: &str) -> &str {
    match endereco.strip_prefix('/') {
        Some(resto) => resto.split_once('/').map_or(resto, |(_, pagina)| pagina),
        None => endereco,
    }
}

/// Classes, bases, únicos e áreas.
pub fn nomes(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let mut nomes = Nomes::abrir(pastas)?;
    let links = Regex::new(
        r##"<a class="(?:whiteitem|uniqueitem|currencyitem|gemitem|item_currency)[^"]*"[^>]*href="([^"#?]+)"[^>]*>([^<]{2,80})</a>"##,
    )
    .expect("padrão fixo");
    for categoria in CATEGORIAS {
        let html = http.texto(&format!("{POE2DB_PT}{categoria}"))?;
        pausa(600);
        let Some(html) = html else {
            println!("falhou {categoria}");
            continue;
        };
        if let Some(titulo) = titulo_do_poe2db(&html) {
            nomes.acrescentar("classes", &nome_do_endereco(categoria), &titulo);
        }
        let mut vistos = HashSet::new();
        for link in links.captures_iter(&html) {
            let ingles = nome_do_endereco(sem_idioma(&link[1]));
            // A primeira vez que a base aparece na página é a que vale, como no script antigo.
            if vistos.insert(ingles.clone()) {
                nomes.acrescentar("bases", &ingles, &decodificar(&link[2]));
            }
        }
        println!("{categoria}: {} links", vistos.len());
    }

    let unicos = Regex::new(r##"href="/(?:br|pt)/([^"#?]+)"><span class="uniqueName">([^<]+)</span>"##).expect("padrão fixo");
    if let Some(html) = http.texto(&format!("{POE2DB_PT}Unique_item"))? {
        let mut vistos = HashSet::new();
        for link in unicos.captures_iter(&html) {
            let ingles = nome_do_endereco(&link[1]);
            if vistos.insert(ingles.clone()) {
                nomes.acrescentar("uniques", &ingles, &decodificar(&link[2]));
            }
        }
        println!("únicos: {} links", vistos.len());
    }
    pausa(600);

    // Áreas: só as que ainda não têm nome; no poe2db várias têm "The" no começo, e outras não.
    let areas = ler_json(&pastas.ler("data/areas.json"))?;
    for area in areas["areas"].as_array().into_iter().flatten() {
        let Some(nome) = area["name"].as_str() else { continue };
        if nomes.tem("areas", nome) {
            continue;
        }
        let sem_the = nome.strip_prefix("The ").unwrap_or(nome);
        for candidato in [nome.to_owned(), format!("The {nome}"), sem_the.to_owned()] {
            let html = http.texto(&format!("{POE2DB_PT}{}", endereco_do_nome(&candidato)))?;
            pausa(500);
            if let Some(titulo) = html.as_deref().and_then(titulo_do_poe2db) {
                nomes.acrescentar("areas", nome, &titulo);
                break;
            }
        }
    }
    nomes.gravar(pastas)
}

/// `monsters`: os chefes do guia, pelo título da página `/br/<chefe>` (com o nome inteiro ou o curto).
pub fn chefes(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let mut nomes = Nomes::abrir(pastas)?;
    for chefe in CHEFES {
        let curto = chefe.split(',').next().unwrap_or(chefe);
        if nomes.tem("monsters", chefe) || nomes.tem("monsters", curto) {
            continue;
        }
        let sem_the = curto.strip_prefix("The ").unwrap_or(curto);
        for candidato in [chefe.to_owned(), curto.to_owned(), format!("The {curto}"), sem_the.to_owned()] {
            let html = http.texto(&format!("{POE2DB_PT}{}", endereco_do_nome(&candidato).replace("%2C", ",")))?;
            pausa(450);
            if let Some(titulo) = html.as_deref().and_then(titulo_do_poe2db) {
                // Achou pelo nome curto: guarda o curto, que é como o guia escreve na maioria das vezes.
                nomes.acrescentar("monsters", if candidato == chefe { chefe } else { curto }, &titulo);
                break;
            }
        }
    }
    nomes.gravar(pastas)
}

/// "Uncut Skill Gem Level 5" → "Uncut Skill Gem"; "Verisium x30" → "Verisium"; "100 Gold" → "Gold".
fn item_da_recompensa(parte: &str) -> String {
    let niveis = Regex::new(r"(?i)\(Level \d+\)|Level \d+|\(Tier \d+\)|x\d+").expect("padrão fixo");
    let quantidade = Regex::new(r"^\d+\s+").expect("padrão fixo");
    let colchetes = Regex::new(r"\[.*?\]").expect("padrão fixo");
    // O script antigo não tirava o espaço antes de olhar a quantidade: ", 100 Gold" saía "100 Gold".
    let sem_nivel = niveis.replace_all(parte, "");
    let sem_quantidade = quantidade.replace(sem_nivel.trim(), "");
    colchetes.replace_all(&sem_quantidade, "").trim().to_owned()
}

/// `items`: os itens das recompensas de missão (`quests.json`).
pub fn itens_de_recompensa(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let mut nomes = Nomes::abrir(pastas)?;
    let missoes = ler_json(&pastas.ler("data/quests.json"))?;
    let passiva = Regex::new("(?i)passive").expect("padrão fixo");
    let mut itens: Vec<String> = Vec::new();
    for missao in missoes["quests"].as_array().into_iter().flatten() {
        for parte in missao["reward"].as_str().unwrap_or_default().split(',') {
            let item = item_da_recompensa(parte);
            if !item.is_empty() && !passiva.is_match(&item) && !itens.contains(&item) {
                itens.push(item);
            }
        }
    }
    for item in &itens {
        if nomes.tem("items", item) {
            continue;
        }
        let html = http.texto(&format!("{POE2DB_PT}{}", endereco_do_nome(item)))?;
        pausa(500);
        if let Some(titulo) = html.as_deref().and_then(titulo_do_poe2db) {
            nomes.acrescentar("items", item, &titulo);
        }
    }
    // Termos que não são itens com página própria.
    for (ingles, portugues) in [
        ("Gold", "Ouro"),
        ("Passive Skill Points", "pontos de habilidade passiva"),
        ("Passive Respec Points", "pontos de redistribuição"),
    ] {
        nomes.acrescentar("items", ingles, portugues);
    }
    nomes.gravar(pastas)
}

/// `items`: currencies, essências, presságios, runas e núcleos d'alma de `names-pt-extra.txt` (uma linha
/// `Endereço_em_inglês|Nome em português`, copiadas das páginas em português do poe2db). Sem rede.
pub fn nomes_extra(pastas: &Pastas) -> Resultado<()> {
    let mut nomes = Nomes::abrir(pastas)?;
    for (ingles, portugues) in ler_extra(include_str!("../names-pt-extra.txt")) {
        nomes.acrescentar("items", &ingles, &portugues);
    }
    nomes.gravar(pastas)
}

/// `items`: as moedas e os itens do câmbio, da lista oficial do site de trade nas duas línguas, e as gemas de linhagem
/// (o câmbio do site não as lista), da página de lista do poe2db. É o que a aba Economia mostra.
pub fn nomes_do_cambio(pastas: &Pastas, http: &Http) -> Resultado<()> {
    let mut nomes = Nomes::abrir(pastas)?;
    let cambio = pares_do_cambio(&http.json(CAMBIO_EN)?, &http.json(CAMBIO_PT)?);
    println!("câmbio: {} itens nas duas línguas", cambio.len());
    let pagina = |idioma: &str| -> Resultado<String> {
        pausa(600);
        http.texto(&format!("{idioma}Lineage_Supports"))?.ok_or_else(|| "a página Lineage_Supports não existe".into())
    };
    let gemas = pares_de_gemas(&pagina(POE2DB_US)?, &pagina(POE2DB_PT)?);
    println!("gemas de linhagem: {} nas duas línguas", gemas.len());
    for (ingles, portugues) in cambio.iter().chain(&gemas) {
        nomes.acrescentar("items", ingles, portugues);
    }
    nomes.gravar(pastas)
}

/// Os nomes das duas listas do câmbio, pareados pelo grupo e pelo id. O item de id `sep` é o título de uma divisão da
/// lista ("Flux", "Reliquary Keys"), que se repete: não é nome de nada.
fn pares_do_cambio(ingles: &Value, portugues: &Value) -> Vec<(String, String)> {
    let itens = |lista: &Value| -> Vec<((String, String), String)> {
        let grupos = lista["result"].as_array().into_iter().flatten();
        grupos
            .filter_map(|grupo| Some((grupo["id"].as_str()?, grupo["entries"].as_array()?)))
            .filter(|(grupo, _)| !CAMBIO_FORA.contains(grupo))
            .flat_map(|(grupo, itens)| {
                itens.iter().filter_map(move |item| {
                    let id = item["id"].as_str().filter(|id| *id != "sep" && !IDS_FORA.iter().any(|fora| id.starts_with(fora)))?;
                    Some(((grupo.to_owned(), id.to_owned()), item["text"].as_str()?.to_owned()))
                })
            })
            .collect()
    };
    let traduzidos: HashMap<(String, String), String> = itens(portugues).into_iter().collect();
    itens(ingles)
        .into_iter()
        .filter_map(|(id, nome)| traduzidos.get(&id).map(|traduzido| (nome, traduzido.clone())))
        .filter(|(nome, traduzido)| nome != traduzido)
        .collect()
}

/// As gemas das duas páginas de lista, pareadas pelo endereço. A página em português repete uma ou outra com o nome em
/// inglês: vale a primeira traduzida.
fn pares_de_gemas(ingles: &str, portugues: &str) -> Vec<(String, String)> {
    let links = Regex::new(r##"<a class="gem_[^"]*"[^>]*href="/[a-z]+/([^"#?]+)"[^>]*>([^<]{2,80})</a>"##)
        .expect("padrão fixo");
    let gemas = |html: &str| -> Vec<(String, String)> {
        links.captures_iter(html).map(|link| (link[1].to_owned(), decodificar(&link[2]))).collect()
    };
    let traduzidas = gemas(portugues);
    let mut vistas = HashSet::new();
    gemas(ingles)
        .into_iter()
        .filter(|(endereco, _)| vistas.insert(endereco.clone()))
        .filter_map(|(endereco, nome)| {
            let traduzida = traduzidas.iter().find(|(outro, traduzida)| *outro == endereco && *traduzida != nome)?;
            Some((nome, traduzida.1.clone()))
        })
        .collect()
}

fn ler_extra(texto: &str) -> Vec<(String, String)> {
    texto
        .lines()
        .filter_map(|linha| linha.split_once('|'))
        .map(|(ingles, portugues)| (ingles_do_endereco(ingles.trim()), portugues.trim().to_owned()))
        .filter(|(ingles, portugues)| !ingles.is_empty() && !portugues.is_empty())
        .collect()
}

/// Os endereços do site perdem os apóstrofos; aqui eles voltam (`Blacksmiths_Whetstone` → `Blacksmith's Whetstone`).
fn ingles_do_endereco(endereco: &str) -> String {
    let posse = Regex::new(
        r"\b(Blacksmith|Arcanist|Armourer|Glassblower|Gemcutter|Jeweller|Artificer|Architect|Hinekora|Yaomac|Kopec|Kamasa|Yugul|Esh|Tul|Xoph|Chayula|Uul-Netol|Runebinder|Runefather)s\b",
    )
    .expect("padrão fixo");
    let tese = Regex::new(r"^([A-Z][a-z]+)s (Soul Core of|Thesis)").expect("padrão fixo");
    let com_espacos = endereco.replace('_', " ");
    let com_posse = posse.replace_all(&com_espacos, "${1}'s");
    tese.replace(&com_posse, "${1}'s ${2}").into_owned()
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O item que o jogo marca como fora de uso não é nome: nem com os colchetes, nem como o título da página o
    /// escreve, sem eles.
    #[test]
    fn nome_de_item_fora_de_uso_nao_entra() {
        assert!(!nome_aceitavel("[DNT-UNUSED] Unused Staff"));
        assert!(!nome_aceitavel("DNT-UNUSED Unused Staff"));
        assert!(!nome_aceitavel("DNT Not shown to players"));
        assert!(nome_aceitavel("Runemastered Reckoner Jacket"));
    }

    #[test]
    fn itens_das_recompensas() {
        assert_eq!(item_da_recompensa(" Uncut Skill Gem Level 5"), "Uncut Skill Gem");
        assert_eq!(item_da_recompensa("Uncut Skill Gem (Level 1)"), "Uncut Skill Gem");
        assert_eq!(item_da_recompensa("Verisium x30"), "Verisium");
        assert_eq!(item_da_recompensa(" 100 Gold"), "Gold");
        assert_eq!(item_da_recompensa("Lesser Desert Rune [DNT-UNUSED]"), "Lesser Desert Rune");
    }

    #[test]
    fn o_cambio_se_pareia_pelo_id_e_deixa_os_bloodvials_em_ingles() {
        let lista = |nomes: [&str; 6]| {
            serde_json::json!({"result": [
                {"id": "Fragments", "entries": [
                    {"id": "sep", "text": nomes[1]}, {"id": "breachstone", "text": nomes[0]},
                    {"id": "simulacrum", "text": "Simulacrum"}
                ]},
                {"id": "Expedition", "entries": [{"id": "void", "text": nomes[1]}, {"id": "so-em-ingles", "text": nomes[2]}]},
                {"id": "Forgemarks", "entries": [
                    {"id": "crimson-iron", "text": nomes[4]}, {"id": "bloodvial-of-eldra", "text": nomes[3]},
                    {"id": "sanguar-resin", "text": nomes[5]}
                ]}
            ]})
        };
        let ingles = lista(["Breachstone", "Void Flux", "New Flux", "Bloodvial of Eldra", "Crimson Iron", "Sanguar Resin"]);
        let mut portugues =
            lista(["Pedra de Fenda", "Fluxo do Vazio", "", "Frasco de Sangue de Eldra", "Ferro Carmesim", "Resina Sanguar"]);
        portugues["result"][1]["entries"].as_array_mut().unwrap().pop();
        let par = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        // Os Forgemarks entram, a Sanguar Resin inclusive (desde 26/12/2026); os Bloodvials (decisão de 14/12/2026), não.
        assert_eq!(
            pares_do_cambio(&ingles, &portugues),
            [
                par("Breachstone", "Pedra de Fenda"),
                par("Void Flux", "Fluxo do Vazio"),
                par("Crimson Iron", "Ferro Carmesim"),
                par("Sanguar Resin", "Resina Sanguar")
            ]
        );
    }

    #[test]
    fn as_gemas_de_linhagem_se_pareiam_pelo_endereco() {
        let ingles = r##"<a class="gem_blue" data-hover="x" href="/us/Ahns_Citadel"><img></a>
            <a class="gem_blue" data-hover="x" href="/us/Ahns_Citadel">Ahn&#39;s Citadel</a>
            <a class="gem_red" href="/us/Sem_Par">Sem Par</a>"##;
        let portugues = r##"<a class="gem_blue" href="/pt/Ahns_Citadel">Ahn&#39;s Citadel</a>
            <a class="gem_blue" href="/pt/Ahns_Citadel">Cidadela de Ahn</a>"##;
        assert_eq!(pares_de_gemas(ingles, portugues), [("Ahn's Citadel".to_owned(), "Cidadela de Ahn".to_owned())]);
    }

    #[test]
    fn o_nome_que_ainda_estava_em_ingles_ganha_a_traducao() {
        let mut nomes = Nomes {
            dados: serde_json::json!({"bases": {"Crater": "Crater", "Parry": "Aparar"}}),
            novos: 0,
            diferentes: Vec::new(),
        };
        nomes.acrescentar("bases", "Crater", "Cratera");
        nomes.acrescentar("bases", "Parry", "Parry");
        assert_eq!(nomes.dados["bases"], serde_json::json!({"Crater": "Cratera", "Parry": "Aparar"}));
        assert_eq!((nomes.novos, nomes.diferentes.len()), (1, 1), "o já traduzido não volta ao inglês");
    }

    #[test]
    fn links_com_e_sem_a_pasta_do_idioma() {
        assert_eq!(sem_idioma("/pt/Shroud"), "Shroud");
        assert_eq!(sem_idioma("/br/Shroud"), "Shroud");
        assert_eq!(sem_idioma("Shroud"), "Shroud");
        assert_eq!(sem_idioma("/Shroud"), "Shroud");
    }

    #[test]
    fn apostrofos_voltam() {
        assert_eq!(ingles_do_endereco("Blacksmiths_Whetstone"), "Blacksmith's Whetstone");
        assert_eq!(ingles_do_endereco("Hinekoras_Lock"), "Hinekora's Lock");
        assert_eq!(ingles_do_endereco("Atmohuas_Soul_Core_of_Puhuarte"), "Atmohua's Soul Core of Puhuarte");
        assert_eq!(ingles_do_endereco("Chaos_Orb"), "Chaos Orb");
    }

    #[test]
    fn so_acrescenta_e_avisa_o_que_difere() {
        let mut nomes = Nomes {
            dados: serde_json::json!({"_source": "x", "items": {"Chaos Orb": "Orbe do Caos"}}),
            novos: 0,
            diferentes: Vec::new(),
        };
        nomes.acrescentar("items", "Chaos Orb", "Orbe Caótico");
        nomes.acrescentar("items", "Divine Orb", "Orbe Divino");
        nomes.acrescentar("items", "Spirit Gems", "Spirit_Gems");
        nomes.acrescentar("monsters", "Rootdredge", "Dragador de Raízes");
        nomes.acrescentar("bases", "DNT Greybeards Fuse", "[DNT] Greybeard's Fuse");
        nomes.acrescentar("bases", "/pt/Shroud", "Mortalha");
        assert_eq!(nomes.dados["items"]["Chaos Orb"], "Orbe do Caos");
        assert_eq!(nomes.dados["items"]["Divine Orb"], "Orbe Divino");
        assert!(nomes.dados["items"].get("Spirit Gems").is_none(), "endereço não é nome");
        assert_eq!(nomes.dados["monsters"]["Rootdredge"], "Dragador de Raízes");
        assert_eq!((nomes.novos, nomes.diferentes.len()), (2, 1));
    }

    /// O `names-pt-extra.txt` já está todo no `names-pt.json`, com o mesmo nome: rodar `nomes-extra` hoje não muda
    /// nada.
    #[test]
    fn o_extra_ja_esta_no_arquivo() {
        let caminho = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data/names-pt.json");
        let dados: Value = serde_json::from_str(&std::fs::read_to_string(caminho).unwrap()).unwrap();
        let extra = ler_extra(include_str!("../names-pt-extra.txt"));
        assert!(extra.len() > 300, "{}", extra.len());
        for (ingles, portugues) in extra {
            assert_eq!(dados["items"][&ingles], Value::from(portugues.as_str()), "{ingles}");
        }
    }
}
