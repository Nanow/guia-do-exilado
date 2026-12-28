//! A busca de tábuas contra tábuas copiadas do jogo, em inglês e em português: o trecho de um modificador acende a
//! tábua **se e só se** ela tem o modificador, e o mínimo, se e só se o valor chega lá.
//!
//! As tábuas de `tabuas/` vêm dos exemplos e dos testes do Guia do Exilado de origem (commit `305b480`, de 26/12/2026,
//! licença MIT) e de `itens/` deste projeto.

use gde_core::config::Listing;
use gde_core::data::GameNames;
use gde_core::regex_tools::tablets::{search, tablets, trade, Mode, Rarity, Selection, StatLine};

const EN: &str = include_str!("tabuas/en.txt");
const PT: &str = include_str!("tabuas/pt.txt");

fn itens(texto: &str) -> Vec<&str> {
    texto.split("=====").map(str::trim).filter(|item| !item.is_empty()).collect()
}

/// As linhas do item como o jogo as mostra: sem o cabeçalho de cada modificador (`{ Prefix Modifier … }`), sem a
/// faixa de valores (`(12-14)`) e sem o aviso do fim da linha (`— Unscalable Value`), que só a cópia avançada traz.
fn linhas(item: &str) -> Vec<String> {
    let faixa = regex::Regex::new(r"\(-?\d+(?:\.\d+)?[-–]-?\d+(?:\.\d+)?\)").expect("padrão fixo");
    item.lines()
        .map(str::trim)
        .filter(|linha| !linha.is_empty() && !linha.starts_with('{') && !linha.starts_with("----"))
        .map(|linha| linha.split(" — ").next().unwrap_or(linha))
        .map(|linha| faixa.replace_all(linha, "").to_lowercase())
        .collect()
}

/// A busca do jogo: cada termo entre aspas precisa acertar alguma linha do item; o que começa com `!`, nenhuma.
fn acende(busca: &str, do_item: &[String]) -> bool {
    let termos: Vec<&str> = busca.split('"').skip(1).step_by(2).collect();
    assert!(!termos.is_empty(), "busca sem termo: {busca:?}");
    termos.iter().all(|termo| {
        let (nega, padrao) = termo.strip_prefix('!').map_or((false, *termo), |resto| (true, resto));
        let rx = regex::Regex::new(padrao).unwrap_or_else(|erro| panic!("{padrao:?} não é uma busca válida: {erro}"));
        do_item.iter().any(|linha| rx.is_match(linha)) != nega
    })
}

/// O valor do modificador no item, se ele tem a linha (em qualquer forma: plural, singular).
fn valor(line: &StatLine, names: GameNames, do_item: &[String]) -> Option<f64> {
    let numero = regex::Regex::new(r"\d+(?:\.\d+)?").expect("padrão fixo");
    let formas = line.forms(names);
    do_item.iter().find_map(|linha| {
        // O singular vem escrito sem número ("an additional Shrine") ou com o 1 no texto ("1 essência adicional").
        let igual = formas.contains(linha) || formas.contains(&numero.replace_all(linha, "#").into_owned());
        igual.then(|| numero.find(linha).and_then(|achado| achado.as_str().parse().ok()).unwrap_or(1.0))
    })
}

fn so(key: &str, min: i64, bases: &[&str]) -> Selection {
    let mut sel = Selection { bases: bases.iter().map(|base| (*base).to_owned()).collect(), ..Selection::default() };
    sel.toggle_want(key);
    sel.set_min(key, min);
    sel
}

#[test]
fn o_trecho_acende_a_tabua_que_tem_o_modificador_e_so_ela() {
    let dados = tablets();
    let mut vistos = 0;
    for (names, texto, quantas) in [(GameNames::En, EN, 5), (GameNames::Pt, PT, 3)] {
        let tabuas = itens(texto);
        assert_eq!(tabuas.len(), quantas, "{names:?}");
        for tabua in tabuas {
            let visto = linhas(tabua);
            for line in &dados.lines {
                let termo = dados.term(&line.key, 0, names);
                assert!(!termo.is_empty(), "{names:?}: sem trecho para {}", line.key);
                let tem = valor(line, names, &visto);
                let acendeu = acende(&format!("\"{termo}\""), &visto);
                assert_eq!(
                    acendeu,
                    tem.is_some(),
                    "{names:?}: o trecho {termo:?} de {:?}; a tábua tem a linha: {tem:?}\n{tabua}",
                    line.key
                );
                vistos += usize::from(tem.is_some());
            }
        }
    }
    assert_eq!(vistos, 22, "quantas linhas de modificador os exemplos têm");
}

#[test]
fn o_minimo_acende_a_tabua_que_chega_la_e_so_ela() {
    let dados = tablets();
    let mut vistos = 0;
    for (names, texto) in [(GameNames::En, EN), (GameNames::Pt, PT)] {
        for tabua in itens(texto) {
            let visto = linhas(tabua);
            for line in dados.lines.iter().filter(|line| line.has_min()) {
                let Some(valor) = valor(line, names, &visto) else { continue };
                let valor = valor as i64;
                for (min, espera) in [(valor, true), (valor + 1, false), (2, valor >= 2)] {
                    let termo = dados.term(&line.key, min, names);
                    let acendeu = acende(&format!("\"{termo}\""), &visto);
                    assert_eq!(acendeu, espera, "{names:?}: {termo:?} com mínimo {min} em {:?}\n{tabua}", line.key);
                    vistos += 1;
                }
            }
        }
    }
    assert!(vistos >= 30, "os exemplos cobrem pouco: {vistos}");
}

#[test]
fn as_utilizacoes_contam_nos_dois_idiomas() {
    let uma_en = linhas(itens(EN)[4]);
    let dez_en = linhas(itens(EN)[3]);
    let oito_pt = linhas(itens(PT)[0]);
    let uma_pt: Vec<String> =
        ["classe do item: tábua", "raridade: único", "tábua do abismo", "resta 1 utilização"].map(str::to_owned).into();
    let com = |usos: i64, names| search(&Selection { min_uses: usos, ..Selection::default() }, names).text;
    // Um uso é o que toda tábua tem: não vira busca.
    assert_eq!(com(1, GameNames::En), "");
    assert!(!acende(&com(2, GameNames::En), &uma_en));
    assert!(acende(&com(2, GameNames::En), &dez_en));
    assert!(acende(&com(10, GameNames::En), &dez_en));
    assert!(!acende(&com(11, GameNames::En), &dez_en));
    assert!(!acende(&com(2, GameNames::Pt), &uma_pt));
    assert!(acende(&com(8, GameNames::Pt), &oito_pt));
    assert!(!acende(&com(9, GameNames::Pt), &oito_pt));
}

#[test]
fn sem_tipo_marcado_a_busca_so_pega_tabuas() {
    let pedra: Vec<String> = [
        "item class: waystones", "rarity: rare", "stained charge", "waystone (tier 15)", "monster level: 79",
        "item rarity: +16% (augmented)", "pack size: +8% (augmented)", "monster rarity: +19% (augmented)",
        "monster effectiveness: +13% (augmented)", "item level: 81", "monster damage penetrates 14% elemental resistances",
        "monsters have 30% increased effectiveness", "25% increased experience gain in map",
    ]
    .map(str::to_owned)
    .into();
    let dados = tablets();
    let raro = Selection { rarity: Rarity::Rare, ..Selection::default() };
    assert!(!acende(&search(&raro, GameNames::En).text, &pedra));
    for line in dados.lines.iter().filter(|line| dados.everywhere(line)) {
        for modo in [Mode::All, Mode::Any] {
            let mut sel = so(&line.key, 0, &[]);
            sel.mode = modo;
            let busca = search(&sel, GameNames::En);
            assert!(busca.cut.is_empty(), "{}", line.key);
            assert!(!acende(&busca.text, &pedra), "{:?} pega a pedra-guia", busca.text);
        }
    }
    // E pega a tábua que tem o que foi pedido, pelo tipo ou sem ele.
    let ritual = linhas(itens(EN)[3]);
    let efetividade = "Monsters have #% increased Effectiveness";
    let mut sel = so(efetividade, 10, &[]);
    sel.rarity = Rarity::Rare;
    assert!(acende(&search(&sel, GameNames::En).text, &ritual), "{}", search(&sel, GameNames::En).text);
    sel.set_min(efetividade, 11);
    assert!(!acende(&search(&sel, GameNames::En).text, &ritual));
    assert!(acende(&search(&so(efetividade, 0, &["Ritual Tablet"]), GameNames::En).text, &ritual));
    assert!(!acende(&search(&so(efetividade, 0, &["Breach Tablet"]), GameNames::En).text, &ritual));
    // Em português, o tipo e a raridade.
    let supervisor = linhas(itens(PT)[0]);
    let um = |base: &str| Selection { bases: vec![base.to_owned()], rarity: Rarity::Rare, ..Selection::default() };
    assert!(acende(&search(&um("Overseer Tablet"), GameNames::Pt).text, &supervisor));
    assert!(!acende(&search(&um("Ritual Tablet"), GameNames::Pt).text, &supervisor));
    let pedra_pt: Vec<String> = ["classe do item: pedras-guia", "raridade: raro"].map(str::to_owned).into();
    assert!(!acende(&search(&raro, GameNames::Pt).text, &pedra_pt));
}

#[test]
fn evitar_tira_a_tabua_que_tem_o_modificador() {
    let ritual = linhas(itens(EN)[3]);
    let mut sel = Selection { bases: vec!["Ritual Tablet".to_owned()], ..Selection::default() };
    assert!(acende(&search(&sel, GameNames::En).text, &ritual));
    sel.toggle_avoid("#% increased Pack Size in Map");
    assert!(!acende(&search(&sel, GameNames::En).text, &ritual), "{}", search(&sel, GameNames::En).text);
    sel.toggle_avoid("#% increased Pack Size in Map");
    sel.toggle_avoid("#% increased Gold found in Map");
    assert!(acende(&search(&sel, GameNames::En).text, &ritual));
}

#[test]
fn a_busca_do_site_leva_as_mesmas_escolhas() {
    let mut sel = Selection { bases: vec!["Ritual Tablet".to_owned()], rarity: Rarity::Rare, min_uses: 8, ..Selection::default() };
    sel.toggle_want("#% increased Pack Size in Map");
    sel.set_min("#% increased Pack Size in Map", 5);
    sel.toggle_want("Map contains # additional Shrines");
    sel.toggle_avoid("#% increased Gold found in Map");
    let busca = trade(&sel, Listing::Securable);
    assert!(busca.skipped.is_empty(), "{:?}", busca.skipped);
    let query = &busca.query["query"];
    assert_eq!(query["type"], "Ritual Tablet");
    assert_eq!(query["status"]["option"], "securable");
    assert_eq!(query["filters"]["type_filters"]["filters"]["category"]["option"], "map.tablet");
    assert_eq!(query["filters"]["type_filters"]["filters"]["rarity"]["option"], "rare");
    let grupos = query["stats"].as_array().expect("grupos");
    // As utilizações, os pedidos (todos) e os evitados.
    assert_eq!(grupos[0]["filters"][0]["id"], "pseudo.pseudo_number_of_uses_remaining");
    assert_eq!(grupos[0]["filters"][0]["value"]["min"], 8);
    assert_eq!(grupos[1]["type"], "and");
    assert_eq!(grupos[1]["filters"][0]["value"]["min"], 5);
    // Numa Ritual Tablet os altares só têm o filtro comum: o da Overseer fica de fora.
    assert_eq!(grupos[1]["filters"][1]["id"], "explicit.stat_1468737867");
    assert_eq!(grupos[2]["type"], "not");
    assert_eq!(grupos[2]["filters"][0]["id"], "explicit.stat_1276056105");

    // Vários tipos: "um destes implícitos", e a linha que tem um filtro por tipo vira "um destes".
    let mut sel = Selection {
        bases: vec!["Ritual Tablet".to_owned(), "Overseer Tablet".to_owned()],
        ..Selection::default()
    };
    sel.toggle_want("Map contains # additional Shrines");
    let busca = trade(&sel, Listing::Any);
    let query = &busca.query["query"];
    assert!(query.get("type").is_none());
    let grupos = query["stats"].as_array().expect("grupos");
    assert_eq!(grupos[0]["type"], "count");
    assert_eq!(grupos[0]["filters"].as_array().map(Vec::len), Some(2));
    assert_eq!(grupos[1]["type"], "count");
    assert_eq!(grupos[1]["filters"].as_array().map(Vec::len), Some(2));

    // "Pelo menos 2" conta no site; com um pedido só, não pede mais do que há.
    let mut sel = Selection { mode: Mode::AtLeast2, ..Selection::default() };
    sel.toggle_want("#% increased Pack Size in Map");
    assert_eq!(trade(&sel, Listing::Any).query["query"]["stats"][0]["value"]["min"], 1);
    sel.toggle_want("#% increased Gold found in Map");
    sel.toggle_want("#% increased Experience gain in Map");
    assert_eq!(trade(&sel, Listing::Any).query["query"]["stats"][0]["value"]["min"], 2);
    // O "slower" do jogo é o "faster" do site, com o sinal trocado.
    let neblina = "Delirium Fog in Map dissipates #% slower";
    let busca = trade(&so(neblina, 20, &["Delirium Tablet"]), Listing::Any);
    assert_eq!(busca.query["query"]["stats"][0]["filters"][0]["value"]["max"], -20);
    // Sem escolha, não há busca.
    assert!(trade(&Selection::default(), Listing::Any).is_empty());
}
