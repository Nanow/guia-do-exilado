//! A busca de tábuas contra tábuas copiadas do jogo, em inglês e em português: o trecho de um modificador acende a
//! tábua **se e só se** ela tem o modificador, e o mínimo, se e só se o valor chega lá.
//!
//! As tábuas de `tabuas/` vêm dos exemplos e dos testes do Guia do Exilado de origem (commit `305b480`, de 26/12/2026,
//! licença MIT) e de `itens/` deste projeto.

use gde_core::config::Listing;
use gde_core::data::GameNames;
use gde_core::item::parse_item;
use gde_core::price::{build_plan, build_search_query, PriceData, RarityOption, RawStat, RawStatGroup};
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

// ─────────────────────────── a tábua na checagem de preço ───────────────────────────

const SITE: &str = include_str!("tabuas/site.tsv");

/// O recorte da lista de modificadores do site de trade só com o que é de tábua (grupo, id e texto, de 28/12/2026).
fn site() -> PriceData {
    let mut grupos: Vec<RawStatGroup> = Vec::new();
    for linha in SITE.lines() {
        let mut campos = linha.splitn(3, '\t');
        let (Some(grupo), Some(id), Some(texto)) = (campos.next(), campos.next(), campos.next()) else { continue };
        let entrada = RawStat { id: id.into(), text: texto.replace("\\n", "\n"), kind: grupo.into(), option: None };
        match grupos.iter_mut().find(|g| g.id == grupo) {
            Some(achado) => achado.entries.push(entrada),
            None => grupos.push(RawStatGroup { id: grupo.into(), entries: vec![entrada] }),
        }
    }
    PriceData::new(&grupos, &[], &[])
}

/// Uma tábua rara só com um modificador, como a cópia avançada do jogo a escreve.
fn tabua(base: &str, lado: &str, linha: &str) -> String {
    format!(
        "Item Class: Tablet\nRarity: Rare\nTest Name\n{base}\n--------\nItem Level: 80\n--------\n\
         {{ {lado} Modifier \"X\" (Tier: 1) }}\n{linha}\n--------\n"
    )
}

/// O id que a checagem de preço deu ao único modificador da tábua.
fn id_de(site: &PriceData, base: &str, lado: &str, linha: &str) -> String {
    let item = parse_item(&tabua(base, lado, linha)).expect("é item");
    let plano = build_plan(&item, site, 10.0);
    let achados: Vec<&str> = plano.stats.iter().filter(|s| s.tag == "explicit").map(|s| s.trade_id.as_str()).collect();
    assert_eq!(achados.len(), 1, "{base} | {linha}: {achados:?}, sem id {:?}", plano.unmatched);
    achados[0].to_owned()
}

/// A lista do site escreve várias linhas de tábua só no singular (`Expeditions contain 1 Vaal Relic in Map`), e até
/// 28/12/2026 a tábua com 2 caía em "linha não reconhecida". Aqui toda linha, em toda base e em toda forma, acha um
/// id que vale para aquela base.
#[test]
fn toda_linha_de_tabua_acha_um_id_do_site_que_vale_para_a_base() {
    let dados = tablets();
    let site = site();
    let mut vistas = 0;
    for base in &dados.bases {
        for line in dados.lines.iter().filter(|line| line.subs.contains(&base.sub)) {
            let certos: Vec<&str> = dados
                .trade_stats(&line.key)
                .iter()
                .filter(|stat| stat.types.is_empty() || stat.types.contains(&base.en))
                .map(|stat| stat.id.as_str())
                .collect();
            let lado = if line.gen == 1 { "Prefix" } else { "Suffix" };
            for forma in line.forms(GameNames::En) {
                let escrita = forma.replace('#', &line.max_on(&[base.sub.as_str()]).to_string());
                let achado = id_de(&site, &base.en, lado, &escrita);
                assert!(certos.contains(&achado.as_str()), "{} | {escrita}: {achado}, e o certo é {certos:?}", base.en);
                vistas += 1;
            }
        }
    }
    assert!(vistas > 300, "{vistas} linhas vistas");
}

/// Quatro linhas têm dois ids com o mesmo texto: o de todo tipo de tábua e o que só o Overseer Tablet tem (o sufixo
/// dele, que rola até 2). Antes, o singular de qualquer tábua pegava o id do Overseer, e a busca não achava nada.
#[test]
fn a_linha_com_dois_ids_fica_com_o_do_tipo_da_tabua() {
    let site = site();
    let id = |base: &str, lado: &str, linha: &str| id_de(&site, base, lado, linha);
    assert_eq!(id("Ritual Tablet", "Suffix", "Map contains an additional Strongbox"), "explicit.stat_3240183538");
    assert_eq!(id("Overseer Tablet", "Suffix", "Map contains 2 additional Strongboxes"), "explicit.stat_3040603554");
    assert_eq!(id("Ritual Tablet", "Prefix", "Map contains an additional Essence"), "explicit.stat_395808938");
    assert_eq!(id("Overseer Tablet", "Prefix", "Map contains an additional Essence"), "explicit.stat_395808938");
    assert_eq!(id("Overseer Tablet", "Suffix", "Map contains 2 additional Essences"), "explicit.stat_2162684861");
    assert_eq!(id("Overseer Tablet", "Suffix", "Map contains 2 additional Azmeri Spirits"), "explicit.stat_775597083");
    assert_eq!(id("Abyss Tablet", "Prefix", "Map contains 1 additional Azmeri Spirit"), "explicit.stat_358129101");
    // Uma forma que a tabela não tem: a lista do site só a conhece com o id do Overseer, que aqui não serve.
    assert_eq!(id("Abyss Tablet", "Prefix", "Map contains an additional Azmeri Spirit"), "explicit.stat_358129101");
    assert_eq!(id("Overseer Tablet", "Suffix", "Map contains 2 additional Shrines"), "explicit.stat_3042527515");
    assert_eq!(id("Temple Tablet", "Suffix", "Map contains an additional Shrine"), "explicit.stat_1468737867");
}

/// A tábua rara do jogo (a `Voidtouched Invocation` de `itens/`, a segunda de `tabuas/en.txt`): a busca é pela base,
/// com as utilizações num filtro próprio, e só o modificador que pesa no preço sai marcado, no valor do item.
#[test]
fn a_tabua_rara_procura_pela_base_e_marca_so_o_que_pesa_no_preco() {
    let texto = itens(EN)[1];
    let item = parse_item(texto).expect("é item");
    assert_eq!(item.name, "Voidtouched Invocation");
    let mut plano = build_plan(&item, &site(), 10.0);
    assert!(plano.unmatched.is_empty(), "{:?}", plano.unmatched);
    assert_eq!(plano.base_type.as_deref(), Some("Ritual Tablet"));
    assert!(plano.filters.by_base && plano.can_toggle_base);
    assert_eq!((plano.filters.rarity_enabled, plano.filters.rarity), (true, RarityOption::NonUnique));
    assert!(plano.fixed_range && plano.own_choice);
    assert_eq!(plano.reason.as_deref(), Some("price.r.tablet"));

    let marcados = |plano: &gde_core::price::PricePlan| -> Vec<(String, Option<f64>, Option<f64>)> {
        plano.stats.iter().filter(|s| s.enabled).map(|s| (s.trade_id.clone(), s.min, s.max)).collect()
    };
    // As utilizações e o "adiar custa menos" (28% reduced): o único forte da lista do Ritual Tablet que ela tem.
    let esperado = vec![
        ("pseudo.pseudo_number_of_uses_remaining".to_owned(), Some(10.0), None),
        ("explicit.stat_1345835998".to_owned(), Some(28.0), None),
    ];
    assert_eq!(marcados(&plano), esperado);
    // O implícito fica à vista, desmarcado e sem número: a base e as utilizações já dizem o que ele diz.
    let implicito = plano.stats.iter().find(|s| s.tag == "implicit").expect("o implícito aparece");
    assert_eq!((implicito.enabled, implicito.min, implicito.max), (false, None, None));
    // Os outros três modificadores aparecem desmarcados, no valor do item, sem a folga de 10%.
    let raridade = plano.stats.iter().find(|s| s.trade_id == "explicit.stat_2306002879").expect("a raridade aparece");
    assert_eq!((raridade.enabled, raridade.min), (false, Some(11.0)));
    assert_eq!(plano.stats.iter().filter(|s| s.tag == "explicit").count(), 4);

    // O Ctrl+Alt+D marca tudo nos outros itens; na tábua a escolha do plano fica.
    plano.select_all();
    assert_eq!(marcados(&plano), esperado);

    let corpo = build_search_query(&plano, Listing::Securable, None);
    let query = &corpo["query"];
    assert_eq!(query["type"], "Ritual Tablet");
    assert_eq!(query["filters"]["type_filters"]["filters"]["rarity"]["option"], "nonunique");
    assert!(query["filters"]["type_filters"]["filters"].get("category").is_none());
    let filtros = query["stats"][0]["filters"].as_array().expect("lista de filtros");
    assert_eq!(filtros.len(), 2);
    assert_eq!(filtros[0]["id"], "pseudo.pseudo_number_of_uses_remaining");
    assert_eq!(filtros[0]["value"]["min"], 10);
    // "28% reduced" é "-28% increased" no site: pelo menos 28 de redução vira no máximo -28.
    assert_eq!(filtros[1]["id"], "explicit.stat_1345835998");
    assert_eq!(filtros[1]["value"]["max"], -28);
    assert!(filtros[1]["value"].get("min").is_none());
}

/// Todas as tábuas de `tabuas/en.txt`: nenhuma linha fica sem id, nunca mais de três modificadores marcados, e o
/// implícito nunca entra.
#[test]
fn nas_tabuas_do_jogo_saem_no_maximo_tres_modificadores_marcados() {
    let site = site();
    let mut vistas = 0;
    // Só as que estão como o jogo copia, com as seções separadas. A única fica de fora: os modificadores dela não são
    // de tábua comum.
    let copiadas = itens(EN).into_iter().filter(|texto| texto.contains("--------"));
    for item in copiadas.map(|texto| parse_item(texto).expect("é item")).filter(|item| item.rarity != "Unique") {
        vistas += 1;
        let plano = build_plan(&item, &site, 10.0);
        assert!(plano.unmatched.is_empty(), "{}: {:?}", item.name, plano.unmatched);
        let marcados: Vec<&str> = plano.stats.iter().filter(|s| s.enabled && s.tag != "pseudo").map(|s| s.tag.as_str()).collect();
        assert!(marcados.len() <= 3 && marcados.iter().all(|tag| *tag == "explicit"), "{}: {marcados:?}", item.name);
        assert_eq!(plano.stats.first().map(|s| s.trade_id.as_str()), Some("pseudo.pseudo_number_of_uses_remaining"), "{}", item.name);
    }
    assert!(vistas >= 2, "{vistas} tábuas vistas");
}

/// A mágica traz os afixos no nome, que o site recusa como tipo; a normal e a não identificada ficam só na base e nas
/// utilizações; a única não muda (o preço dela vem do poe.ninja).
#[test]
fn a_tabua_magica_a_normal_e_a_unica() {
    let site = site();
    let magica = parse_item(
        "Item Class: Tablet\nRarity: Magic\nCollector's Overseer Tablet of Compartments\n--------\nItem Level: 80\n--------\n\
         { Implicit Modifier }\nEmpowers the Map Boss of a Map\n10 uses remaining\n--------\n\
         { Prefix Modifier \"Collector's\" (Tier: 1) }\n9(8-12)% increased Rarity of Items found in Map\n\
         { Suffix Modifier \"of Compartments\" (Tier: 1) }\nMap contains 2 additional Strongboxes\n--------\n",
    )
    .expect("é item");
    let plano = build_plan(&magica, &site, 10.0);
    assert_eq!(plano.base_type.as_deref(), Some("Overseer Tablet"));
    assert!(plano.filters.by_base);
    // Os dois estão entre os fortes do Overseer Tablet; as Strongboxes ficam com o id que só ele tem.
    let marcados: Vec<&str> = plano.stats.iter().filter(|s| s.enabled).map(|s| s.trade_id.as_str()).collect();
    assert_eq!(marcados, ["pseudo.pseudo_number_of_uses_remaining", "explicit.stat_2306002879", "explicit.stat_3040603554"]);

    let normal = parse_item(
        "Item Class: Tablet\nRarity: Normal\nBreach Tablet\n--------\nItem Level: 78\n--------\n\
         { Implicit Modifier }\nAdds a Breach to a Map\n7 uses remaining\n--------\n",
    )
    .expect("é item");
    let plano = build_plan(&normal, &site, 10.0);
    assert_eq!(plano.base_type.as_deref(), Some("Breach Tablet"));
    assert_eq!((plano.filters.by_base, plano.filters.rarity_enabled, plano.filters.rarity), (true, true, RarityOption::Normal));
    assert!(!plano.own_choice && plano.reason.is_none());
    let marcados: Vec<(&str, Option<f64>)> = plano.stats.iter().filter(|s| s.enabled).map(|s| (s.trade_id.as_str(), s.min)).collect();
    assert_eq!(marcados, [("pseudo.pseudo_number_of_uses_remaining", Some(7.0))]);

    let unica = parse_item(include_str!("itens/tablet-unica-freedom-of-faith.txt")).expect("é item");
    let plano = build_plan(&unica, &site, 10.0);
    assert!(plano.unique.is_some() && plano.category.is_none());
    assert!(!plano.fixed_range && !plano.own_choice);
    assert!(plano.stats.iter().all(|s| s.tag != "pseudo"), "a única não ganha o filtro das utilizações");
}
