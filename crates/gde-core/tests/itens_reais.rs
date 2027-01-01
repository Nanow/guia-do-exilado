//! Conferência contra itens **copiados do jogo de verdade**.
//!
//! Os textos estão em `tests/itens/`; de onde vieram e o que cada um exercita está no
//! `tests/itens/README.md`. Este arquivo passa cada um pelo caminho completo do app — ler o item,
//! montar a busca de preço, ler o waystone — e confere o resultado contra o que o item diz.
//!
//! É o que o aceite do núcleo (`gde-core`) pede. O que ainda falta: um item copiado de um cliente **em
//! português**. O item em português daqui é montado com a tabela oficial de textos do cliente em
//! pt-BR, não copiado de um cliente de verdade.

use std::collections::HashMap;

use gde_core::config;
use gde_core::data::{GameData, GameNames, UiLang};
use gde_core::item::{parse_item, ModKind, ModOrigin, ParsedItem};
use gde_core::item::lang::{build_stat_map, translate_item_text, PtDicts, StatEntry, StatGroup};
use gde_core::maps::{is_map, read_waystone};
use gde_core::price::{
    budget, build_plan, build_search_query, Corrupted, Place, PriceData, PriceMode, RawStatGroup,
    RawStaticEntry, RawStaticGroup, StatKind,
};

// ─────────────────────────── os itens ───────────────────────────

const ARMADURA: &str = include_str!("itens/armadura-rara-pain-guardian.txt");
const ARCO: &str = include_str!("itens/arco-raro-brood-fletch.txt");
const BESTA: &str = include_str!("itens/besta-rara-blood-core.txt");
const CAJADO: &str = include_str!("itens/cajado-magico-ashen-staff.txt");
const TALISMA: &str = include_str!("itens/talisma-magico-lumbering.txt");
const CINTO_UNICO: &str = include_str!("itens/cinto-unico-headhunter-corrompido.txt");
const GEMA: &str = include_str!("itens/gema-herald-of-ice.txt");
const GEMA_BRUTA: &str = include_str!("itens/gema-bruta-uncut-skill-gem.txt");
const MOEDA: &str = include_str!("itens/moeda-swift-alloy.txt");
const WAYSTONE_T1: &str = include_str!("itens/waystone-t1-forsaken-bearings.txt");
const WAYSTONE_T13: &str = include_str!("itens/waystone-t13-putrid-navigation.txt");
const WAYSTONE_T15: &str = include_str!("itens/waystone-t15-barren-resolve.txt");
const WAYSTONE_T15_B: &str = include_str!("itens/waystone-t15-barren-frontier.txt");
const TABLET: &str = include_str!("itens/tablet-rara-voidtouched-invocation.txt");
const TABLET_UNICA: &str = include_str!("itens/tablet-unica-freedom-of-faith.txt");
const RUNA: &str = include_str!("itens/runa-voranas-carnage.txt");
const CLASSE_DESCONHECIDA: &str = include_str!("itens/arco-magico-classe-desconhecida.txt");
const BESTA_AVANCADA: &str = include_str!("itens/besta-rara-gloom-core.txt");
const BASTAO: &str = include_str!("itens/bastao-raro-kraken-pillar.txt");
const CETRO: &str = include_str!("itens/cetro-magico-rattling.txt");
const JOIA_UNICA: &str = include_str!("itens/joia-unica-megalomaniac.txt");
const JOIA: &str = include_str!("itens/joia-rara-soul-bliss.txt");
const RELIQUIA: &str = include_str!("itens/reliquia-magica-urna.txt");
const FRASCO: &str = include_str!("itens/frasco-de-vida-magico.txt");
const PATUA: &str = include_str!("itens/patua-magico.txt");
const ALJAVA: &str = include_str!("itens/aljava-normal-nao-utilizavel.txt");
const BROQUEL: &str = include_str!("itens/broquel-magico.txt");
const BOTAS: &str = include_str!("itens/botas-raras-loath-tread.txt");
const BOTAS_UNICAS: &str = include_str!("itens/botas-unicas-knight-errant.txt");
const ELMO_UNICO: &str = include_str!("itens/elmo-unico-ironride.txt");
const FRAGMENTO: &str = include_str!("itens/fragmento-sacred-bloom.txt");
const CINTO_DUAS_VEZES: &str = include_str!("itens/cinto-unico-headhunter-duas-vezes.txt");
const CINTO_RARO: &str = include_str!("itens/cinto-raro-gloom-lash.txt");
const ESSENCIA: &str = include_str!("itens/essencia-of-enhancement.txt");
const GEMA_ESPIRITO: &str = include_str!("itens/gema-bruta-de-espirito.txt");
const LANCA: &str = include_str!("itens/lanca-rara-rune-edge.txt");
const ANEL_UNICO: &str = include_str!("itens/anel-unico-ventors-gamble.txt");

const TODOS: &[(&str, &str)] = &[
    ("armadura rara", ARMADURA),
    ("arco raro", ARCO),
    ("besta rara", BESTA),
    ("cajado mágico", CAJADO),
    ("talismã mágico", TALISMA),
    ("cinto único", CINTO_UNICO),
    ("gema de habilidade", GEMA),
    ("gema bruta", GEMA_BRUTA),
    ("moeda", MOEDA),
    ("waystone T1", WAYSTONE_T1),
    ("waystone T13", WAYSTONE_T13),
    ("waystone T15", WAYSTONE_T15),
    ("waystone T15 (o outro)", WAYSTONE_T15_B),
    ("tablet rara", TABLET),
    ("tablet única", TABLET_UNICA),
    ("runa", RUNA),
    ("arco de classe desconhecida", CLASSE_DESCONHECIDA),
    ("besta rara avançada", BESTA_AVANCADA),
    ("bastão raro", BASTAO),
    ("cetro mágico", CETRO),
    ("joia única", JOIA_UNICA),
    ("joia rara", JOIA),
    ("relíquia mágica", RELIQUIA),
    ("frasco de vida", FRASCO),
    ("patuá", PATUA),
    ("aljava não utilizável", ALJAVA),
    ("broquel mágico", BROQUEL),
    ("botas raras", BOTAS),
    ("botas únicas", BOTAS_UNICAS),
    ("elmo único", ELMO_UNICO),
    ("fragmento de mapa", FRAGMENTO),
    ("cinto corrompido duas vezes", CINTO_DUAS_VEZES),
    ("cinto raro", CINTO_RARO),
    ("essência", ESSENCIA),
    ("gema bruta de espírito", GEMA_ESPIRITO),
    ("lança rara", LANCA),
    ("anel único", ANEL_UNICO),
];

fn ler(texto: &str) -> ParsedItem {
    parse_item(texto).expect("todo item daqui veio do jogo e tem de ser lido")
}

#[test]
fn todo_item_copiado_do_jogo_e_lido() {
    for (nome, texto) in TODOS {
        let item = ler(texto);
        assert!(!item.item_class.is_empty(), "{nome}: sem classe");
        assert!(!item.rarity.is_empty(), "{nome}: sem raridade");
        assert!(!item.name.is_empty(), "{nome}: sem nome");
    }
}

// ─────────────────────────── armadura rara, Ctrl+Alt+C ───────────────────────────

#[test]
fn a_armadura_rara_traz_tudo_o_que_o_ctrl_alt_c_tem() {
    let item = ler(ARMADURA);
    assert_eq!(item.item_class, "Body Armours");
    assert_eq!(item.rarity, "Rare");
    assert_eq!(item.name, "Pain Guardian");
    assert_eq!(item.base, "Sacramental Robe");
    assert_eq!(item.item_level, Some(79));
    assert_eq!(item.quality, Some(20));
    assert_eq!(item.level_req, Some(75));
    assert!(item.advanced);
    assert_eq!(item.sockets.as_deref(), Some("S S"), "o espaço sobrando do jogo sai");

    // Defesas, com o `(augmented)` descartado.
    assert_eq!(item.property("Energy Shield"), Some("600"));
    assert_eq!(item.property("Runic Ward"), Some("30"));

    // Três prefixos e três sufixos, um implícito e duas runas.
    assert_eq!(item.prefixes, 3);
    assert_eq!(item.suffixes, 3);
    assert_eq!(item.mods.len(), 9);
    assert_eq!(
        item.mods
            .iter()
            .filter(|modificador| modificador.kind == ModKind::Rune)
            .count(),
        2
    );
    assert_eq!(
        item.mods
            .iter()
            .filter(|modificador| modificador.kind == ModKind::Implicit)
            .count(),
        1
    );

    // O prefixo profanado traz origem, nome, tier, etiquetas e duas linhas.
    let profanado = item
        .mods
        .iter()
        .find(|modificador| modificador.origin == Some(ModOrigin::Desecrated))
        .expect("tem um prefixo profanado");
    assert_eq!(profanado.kind, ModKind::Prefix);
    assert_eq!(profanado.name.as_deref(), Some("Pope's"));
    assert_eq!(profanado.tier, Some(1));
    assert_eq!(profanado.tags.as_deref(), Some("Life, Energy Shield"));
    assert_eq!(
        profanado.text_lines(),
        vec!["42% increased Energy Shield", "+46 to maximum Life"]
    );

    // E o criado também.
    let criado = item
        .mods
        .iter()
        .find(|modificador| modificador.origin == Some(ModOrigin::Crafted))
        .expect("tem um sufixo criado");
    assert_eq!(criado.kind, ModKind::Suffix);
    assert_eq!(criado.name.as_deref(), Some("of the Essence"));
    assert_eq!(criado.tier, None, "o criado não tem tier");
}

/// `4.7(4.1-6)` tem casa decimal num lado da faixa e não no outro.
#[test]
fn a_rolagem_com_casa_decimal_e_lida() {
    let item = ler(ARMADURA);
    let regeneracao = item
        .mods
        .iter()
        .find(|modificador| modificador.text_lines()[0].contains("Life Regeneration"))
        .expect("tem regeneração de vida");
    let pedaco = &regeneracao.lines[0][0];
    assert_eq!(pedaco.value, Some(4.7));
    assert_eq!(pedaco.min, Some(4.1));
    assert_eq!(pedaco.max, Some(6.0));
    // 4,7 entre 4,1 e 6: pouco mais de um terço da faixa.
    let rolagem = regeneracao.roll.expect("tem faixa");
    assert!((rolagem - 0.6 / 1.9).abs() < 1e-9, "deu {rolagem}");
}

/// Defeito do app em Electron, confirmado com item de verdade: o `(augmented)` no meio da linha de
/// exigências faz o atributo se perder. O porte mantém igual; está em `docs/MIGRACAO_RUST.md`, nas pendências
/// conhecidas do Linux.
#[test]
fn o_augmented_no_meio_da_exigencia_come_o_atributo() {
    let item = ler(ARMADURA);
    // A linha do jogo é `Requires: Level 75, 84 (augmented) Int`.
    assert_eq!(item.level_req, Some(75), "o nível é lido");
    assert!(
        item.attrs.is_empty(),
        "o atributo deveria ser Int 84, mas o app em Electron não lê: {:?}",
        item.attrs
    );
}

// ─────────────────────────── armas ───────────────────────────

#[test]
fn o_arco_traz_o_bloco_de_requisitos_em_varias_linhas() {
    let item = ler(ARCO);
    assert_eq!(item.item_class, "Bows");
    assert_eq!(item.base, "Expert Composite Bow");
    assert_eq!(item.level_req, Some(72));
    // `Dex: 125 (augmented)` — no bloco de várias linhas o `(augmented)` não atrapalha.
    assert_eq!(item.attrs.len(), 1);
    assert_eq!(item.attrs[0].label, "Dex");
    assert_eq!(item.attrs[0].value, "125");
    assert_eq!(item.property("Physical Damage"), Some("177-289"));
    assert_eq!(item.property("Attacks per Second"), Some("1.20"));
}

#[test]
fn a_besta_tem_duas_faixas_de_dano_elemental_na_mesma_linha() {
    let item = ler(BESTA);
    assert_eq!(
        item.property("Elemental Damage"),
        Some("20-31 (fire), 2-91 (lightning)")
    );
    assert_eq!(item.property("Reload Time"), Some("0.80"));
    assert_eq!(item.attrs.len(), 2, "força e destreza");
}

#[test]
fn o_cajado_magico_aceita_exigencia_nao_atendida() {
    let item = ler(CAJADO);
    assert_eq!(item.rarity, "Magic");
    assert_eq!(item.max_affixes, 1);
    // `Int: 133 (unmet)`: o número é lido mesmo com o aviso.
    assert_eq!(item.level_req, Some(58));
    assert_eq!(item.attrs[0].label, "Int");
    assert_eq!(item.attrs[0].value, "133");
    // Sem cabeçalho de mod, não há nome de afixo para tirar: a base fica sendo o nome inteiro.
    assert_eq!(item.base, "Chalybeous Ashen Staff of the Augur");
}

#[test]
fn o_talisma_magico_tem_requer_numa_linha_so() {
    let item = ler(TALISMA);
    assert_eq!(item.rarity, "Magic");
    assert_eq!(item.level_req, Some(52));
    assert_eq!(item.attrs.len(), 2);
    assert_eq!(item.attrs[0].label, "Str");
    assert_eq!(item.attrs[1].label, "Int");
}

// ─────────────────────────── único corrompido ───────────────────────────

#[test]
fn o_unico_corrompido_e_lido_sem_o_texto_de_ambiente() {
    let item = ler(CINTO_UNICO);
    assert_eq!(item.rarity, "Unique");
    assert_eq!(item.name, "Headhunter");
    assert_eq!(item.base, "Heavy Belt");
    assert!(item.corrupted);
    assert_eq!(item.item_level, Some(82));
    assert_eq!(item.max_affixes, 0);

    // A melhoria entra como tal.
    assert_eq!(
        item.mods
            .iter()
            .filter(|modificador| modificador.kind == ModKind::Enchant)
            .count(),
        1
    );
    // Dois implícitos e quatro mods de único.
    assert_eq!(
        item.mods
            .iter()
            .filter(|modificador| modificador.kind == ModKind::Implicit)
            .count(),
        2
    );
    assert_eq!(
        item.mods
            .iter()
            .filter(|modificador| modificador.kind == ModKind::Unique)
            .count(),
        4
    );
    // O texto de ambiente entre aspas e a nota de preço ficam fora.
    let tudo = item
        .mods
        .iter()
        .flat_map(|modificador| modificador.text_lines())
        .collect::<Vec<_>>()
        .join(" | ");
    assert!(!tudo.contains("Lavianga"), "{tudo}");
    assert!(!tudo.contains("b/o"), "{tudo}");
}

// ─────────────────────────── gemas e moeda ───────────────────────────

#[test]
fn a_gema_de_habilidade_ignora_a_linha_de_etiquetas() {
    let item = ler(GEMA);
    assert_eq!(item.item_class, "Skill Gems");
    assert_eq!(item.rarity, "Gem");
    assert_eq!(item.name, "Herald of Ice");
    assert_eq!(item.property("Level"), Some("18"));
    assert_eq!(item.quality, Some(20));
    assert_eq!(item.sockets.as_deref(), Some("G G G G"));
    // A linha `Buff, Attack, Persistent, …` não tem `:` e não vira propriedade.
    assert!(
        !item
            .properties
            .iter()
            .any(|propriedade| propriedade.label.contains("Persistent")),
        "{:?}",
        item.properties
    );
    // Dos dois `Requires:` da mesma seção, o app lê o primeiro.
    assert_eq!(item.level_req, Some(78));
    assert_eq!(item.attrs.len(), 2);
}

#[test]
fn a_moeda_traz_o_tamanho_da_pilha() {
    let item = ler(MOEDA);
    assert_eq!(item.rarity, "Currency");
    assert_eq!(item.name, "Swift Alloy");
    assert_eq!(item.property("Stack Size"), Some("6/10"));
}

#[test]
fn a_gema_bruta_e_moeda_com_nivel_no_nome() {
    let item = ler(GEMA_BRUTA);
    assert_eq!(item.item_class, "Uncut Skill Gems");
    assert_eq!(item.rarity, "Currency");
    assert_eq!(item.name, "Uncut Skill Gem (Level 9)");
}

/// A gema bruta vai ao câmbio, como moeda; a lapidada continua na busca de gema. Pela busca de item, com
/// "compra imediata", o site não devolvia nenhuma bruta (07/12/2026).
#[test]
fn a_gema_bruta_vai_ao_cambio_e_a_lapidada_nao() {
    let bruta = |id: &str, texto: &str| RawStaticEntry {
        id: id.to_string(),
        text: texto.to_string(),
        image: None,
    };
    let statics = vec![RawStaticGroup {
        id: "UncutGems".into(),
        entries: vec![
            bruta("uncut-skill-gem-9", "Uncut Skill Gem (Level 9)"),
            bruta("uncut-spirit-gem-16", "Uncut Spirit Gem (Level 16)"),
        ],
    }];
    let dados = PriceData::new(&[], &[], &statics);

    for (texto, id) in [
        (GEMA_BRUTA, "uncut-skill-gem-9"),
        (GEMA_ESPIRITO, "uncut-spirit-gem-16"),
    ] {
        let plan = build_plan(&ler(texto), &dados, 10.0);
        assert_eq!(plan.mode, PriceMode::Bulk, "{id}");
        assert_eq!(plan.gem, None, "{id}");
        let bulk = plan.bulk.expect("vai ao câmbio");
        assert_eq!(
            (bulk.id.as_str(), bulk.group.as_str(), bulk.stack),
            (id, "UncutGems", 1)
        );
    }

    // A lapidada não passa pelo câmbio.
    let gema = build_plan(&ler(GEMA), &dados, 10.0);
    assert_eq!(gema.mode, PriceMode::Search);
    assert_eq!(gema.gem.as_deref(), Some("Herald of Ice"));

    // Lista velha, sem a bruta: ela ainda procura pelo nome, em vez de dizer que não tem busca.
    let sem_lista = build_plan(&ler(GEMA_BRUTA), &PriceData::new(&[], &[], &[]), 10.0);
    assert_eq!(sem_lista.mode, PriceMode::Search);
    assert_eq!(sem_lista.gem.as_deref(), Some("Uncut Skill Gem (Level 9)"));
}

// ─────────────────────────── waystones ───────────────────────────
//
// Os dois waystones de dezembro de 2025 e os dois de outubro de 2026 mostram que o texto do
// waystone mudou de forma no jogo: antes os modificadores vinham como linhas soltas sem nome, hoje
// vêm com cabeçalho (`{ Prefix Modifier "Infernal" (Tier: 1) }`), e a linha `Waystone Tier:`
// desapareceu — o tier só aparece no nome da base.

/// O waystone **atual** é lido inteiro: oito modificadores, nenhum desconhecido.
///
/// É a prova de que o `map-mods.json` que o app distribui está em dia com o jogo.
#[test]
fn o_waystone_atual_e_lido_inteiro() {
    let dados = GameData::load().expect("dados embutidos");
    let item = ler(WAYSTONE_T15);
    assert!(is_map(&item));
    assert!(item.corrupted);
    assert_eq!(item.mods.len(), 8);

    let info = read_waystone(
        &item,
        &config::MapInfo::default(),
        dados.view(UiLang::PtBr, GameNames::En),
    );
    // Sem a linha `Waystone Tier:`, o tier sai do nome da base (`Waystone (Tier 15)`).
    assert_eq!(item.property("Waystone Tier"), None);
    assert_eq!(info.tier, Some(15));

    let do_mapa = info
        .mods
        .iter()
        .filter(|hit| !hit.id.starts_with("p-"))
        .count();
    assert_eq!(do_mapa, 8, "os oito modificadores são reconhecidos");
    assert!(info.unknown.is_empty(), "{:?}", info.unknown);
    assert_eq!(info.danger, 0, "nenhum deles tem nota por padrão");

    // `Pack Size` perdeu o `Monster` na frente; o resumo aceita as duas formas.
    let chaves: Vec<&str> = info.summary.iter().map(|linha| linha.label_key).collect();
    assert!(chaves.contains(&"map.sum.pack"), "{chaves:?}");
    assert!(chaves.contains(&"map.sum.effectiveness"), "{chaves:?}");
}

#[test]
fn o_outro_waystone_atual_tambem() {
    let dados = GameData::load().expect("dados embutidos");
    let item = ler(WAYSTONE_T15_B);
    let info = read_waystone(
        &item,
        &config::MapInfo::default(),
        dados.view(UiLang::PtBr, GameNames::En),
    );
    assert_eq!(item.mods.len(), 8);
    assert!(info.unknown.is_empty(), "{:?}", info.unknown);
    // O dano dos monstros é um dos reconhecidos, com o número do item.
    let dano = info
        .mods
        .iter()
        .find(|hit| hit.id == "029")
        .expect("tem dano dos monstros");
    assert_eq!(dano.value, "18%");
}

/// Faixa invertida (`29(30-25)%`, mínimo maior que máximo) existe no jogo de verdade. A qualidade da
/// rolagem não pode estourar nem virar número inválido.
#[test]
fn faixa_invertida_do_jogo_nao_quebra_a_rolagem() {
    let item = ler(WAYSTONE_T15);
    let invertida = item
        .mods
        .iter()
        .find(|modificador| modificador.text_lines()[0].contains("Cooldown Recovery"))
        .expect("tem o mod de recarga");
    let rolagem = invertida.roll.expect("tem faixa");
    assert!((0.0..=1.0).contains(&rolagem), "deu {rolagem}");
}

/// O waystone de **dezembro de 2025** é de outro patch: os modificadores eram linhas soltas, com
/// texto que não existe mais. O app reconhece 1 de 9 e marca o mapa como perigoso pelo que sobrou.
///
/// Não é defeito do `map-mods.json` — é item velho. Fica aqui como registro de que o texto do jogo
/// muda, e de que o arquivo de mods precisa ser gerado de novo quando isso acontecer.
#[test]
fn o_waystone_de_um_patch_antigo_quase_nao_e_reconhecido() {
    let dados = GameData::load().expect("dados embutidos");
    let item = ler(WAYSTONE_T1);
    assert_eq!(item.mods.len(), 9);

    let info = read_waystone(
        &item,
        &config::MapInfo::default(),
        dados.view(UiLang::PtBr, GameNames::En),
    );
    assert_eq!(info.tier, Some(1));
    let do_mapa = info
        .mods
        .iter()
        .filter(|hit| !hit.id.starts_with("p-"))
        .count();
    assert_eq!(do_mapa, 1, "só o dano dos monstros ainda bate");
    assert_eq!(info.unknown.len(), 8, "{:?}", info.unknown);
    // E é o desconhecido que acende o alerta: nota 3 por padrão.
    assert_eq!(info.danger, 3);
}

/// Defeito do app em Electron, ainda vivo: no texto básico (Ctrl+C), uma seção de modificadores em
/// que **alguma** linha não tem número é descartada inteira.
///
/// O waystone T13 de dezembro de 2025 mostra o caso com item de verdade (`Area has patches of
/// Ignited Ground`). E continua valendo hoje: o waystone atual tem `Monsters are Evasive`, também
/// sem número — com Ctrl+Alt+C não dá, porque aí cada mod tem cabeçalho, mas com Ctrl+C dá.
#[test]
fn no_texto_basico_a_linha_sem_numero_derruba_a_secao() {
    let dados = GameData::load().expect("dados embutidos");

    // Item de verdade, do patch em que o waystone vinha sem cabeçalho.
    let antigo = ler(WAYSTONE_T13);
    assert_eq!(antigo.item_level, Some(80));
    assert!(
        antigo.mods.is_empty(),
        "deveriam ser oito modificadores: {:?}",
        antigo.mods
    );
    let info = read_waystone(
        &antigo,
        &config::MapInfo::default(),
        dados.view(UiLang::PtBr, GameNames::En),
    );
    assert_eq!(info.tier, Some(13));
    assert!(!info.summary.is_empty(), "o resumo vem das propriedades");
    assert!(info.unknown.is_empty(), "nem desconhecidos sobram");
    assert!(
        info.mods.iter().all(|hit| hit.id.starts_with("p-")),
        "o que aparece vem só das propriedades com estrela: {:?}",
        info.mods
    );

    // O mesmo no waystone de hoje: tirando os cabeçalhos (que é o que o Ctrl+C faz), a linha
    // `Monsters are Evasive` derruba os oito mods.
    let sem_cabecalho: String = WAYSTONE_T15
        .lines()
        .filter(|linha| !linha.starts_with('{'))
        .collect::<Vec<_>>()
        .join("\n");
    let atual = parse_item(&sem_cabecalho).expect("é um item");
    assert!(
        atual.mods.is_empty(),
        "deveriam ser oito modificadores: {:?}",
        atual.mods
    );
}


// ─────────────────────────── checagem de preço ───────────────────────────

/// Um pedaço da lista **de verdade** do site de trade (textos e ids copiados da lista de 02/12/2026), com as linhas
/// dos itens daqui que o texto do jogo não acha direto: a versão `(Local)`, o `increased` no lugar do `reduced`, o
/// número fixo no texto, o plural, o `(Charm)`, a frase de duas linhas, o grupo da relíquia.
fn site_de_verdade() -> PriceData {
    let grupo = |id: &str, pares: &[(&str, &str)]| RawStatGroup {
        id: id.into(),
        entries: pares
            .iter()
            .map(|(id, text)| gde_core::price::RawStat {
                id: (*id).into(),
                text: (*text).into(),
                kind: String::new(),
                option: None,
            })
            .collect(),
    };
    let stats = vec![
        grupo(
            "explicit",
            &[
                ("explicit.stat_3299347043", "# to maximum Life"),
                ("explicit.stat_4052037485", "# to maximum Energy Shield (Local)"),
                ("explicit.stat_4015621042", "#% increased Energy Shield"),
                ("explicit.stat_3639275092", "#% increased Attribute Requirements"),
                ("explicit.stat_3489782002", "# to maximum Energy Shield"),
                ("explicit.stat_210067635", "#% increased Attack Speed (Local)"),
                ("explicit.stat_681332047", "#% increased Attack Speed"),
                ("explicit.stat_388617051", "#% increased Charges per use"),
                ("explicit.stat_849987426", "Allies in your Presence deal # to # added Attack Fire Damage"),
                ("explicit.stat_2541588185", "#% increased Duration (Charm)"),
                ("explicit.stat_1345835998", "Deferring Favours at Ritual Altars in Map costs #% increased Tribute"),
                ("explicit.stat_1256719186", "#% increased Duration (Flask)"),
                ("explicit.stat_2913235441", "When you kill a Rare monster, you gain its Modifiers for 60 seconds"),
                ("explicit.stat_2954116742|40990", "Allocates Exposed to the Storm"),
                ("explicit.stat_2954116742|62310", "Allocates Incendiary"),
            ],
        ),
        grupo(
            "implicit",
            &[
                ("implicit.stat_1416292992", "Has # Charm Slot"),
                ("implicit.stat_3166002380", "Adds Ritual Altars to a Map \n# use remaining"),
            ],
        ),
        grupo("crafted", &[("crafted.stat_3035140377", "# to Level of all Attack Skills")]),
        grupo("enchant", &[("enchant.stat_210067635", "#% increased Attack Speed (Local)")]),
        grupo(
            "sanctum",
            &[
                ("sanctum.stat_2363402715", "Fountains have #% chance to grant double Sacred Water"),
                ("sanctum.stat_1583320325", "#% increased Honour restored"),
            ],
        ),
    ];
    PriceData::new(&stats, &[], &[])
}

/// Até 02/12/2026 cada uma destas linhas virava "linha não reconhecida" (só contada na janela) ou achava a versão
/// global do site, que não acha o item na busca. A lista do site aqui é um pedaço da de verdade.
#[test]
fn as_linhas_dos_itens_reais_acham_o_modificador_certo_do_site() {
    let site = site_de_verdade();
    let casos: &[(&str, &str, &str, &str, bool)] = &[
        // (item, linha, id esperado, grupo, sentido trocado)
        (ARCO, "35% reduced Attribute Requirements", "explicit.stat_3639275092", "explicit", true),
        (ARMADURA, "30% reduced Attribute Requirements", "explicit.stat_3639275092", "explicit", true),
        (ARMADURA, "+24 to maximum Energy Shield", "explicit.stat_4052037485", "explicit", false),
        (BOTAS, "+47 to maximum Energy Shield", "explicit.stat_4052037485", "explicit", false),
        (BASTAO, "7% increased Attack Speed", "enchant.stat_210067635", "enchant", false),
        (BASTAO, "11% increased Attack Speed", "explicit.stat_210067635", "explicit", false),
        (BESTA_AVANCADA, "+4(3) to Level of all Attack Skills", "crafted.stat_3035140377", "crafted", false),
        (CETRO, "Allies in your Presence deal 9 to 13 additional Attack Fire Damage", "explicit.stat_849987426", "explicit", false),
        (CINTO_UNICO, "Has 2 Charm Slots", "implicit.stat_1416292992", "implicit", false),
        (
            CINTO_UNICO,
            "When you kill a Rare monster, you gain its Modifiers for 60 seconds",
            "explicit.stat_2913235441",
            "explicit",
            false,
        ),
        (FRASCO, "26% reduced Charges per use", "explicit.stat_388617051", "explicit", true),
        (PATUA, "21% increased Duration", "explicit.stat_2541588185", "explicit", false),
        (PATUA, "19% reduced Charges per use", "explicit.stat_388617051", "explicit", true),
        (RELIQUIA, "Fountains have 6% chance to grant double Sacred Water", "sanctum.stat_2363402715", "sanctum", false),
        (RELIQUIA, "9% increased Honour restored", "sanctum.stat_1583320325", "sanctum", false),
        (TABLET, "Adds Ritual Altars to a Map\n10 uses remaining", "implicit.stat_3166002380", "implicit", false),
        (
            TABLET,
            "Deferring Favours at Ritual Altars in Map costs 28% reduced Tribute",
            "explicit.stat_1345835998",
            "explicit",
            true,
        ),
        (JOIA_UNICA, "Allocates Incendiary()", "explicit.stat_2954116742|62310", "explicit", false),
        (JOIA_UNICA, "Allocates Exposed to the Storm()", "explicit.stat_2954116742|40990", "explicit", false),
    ];
    for (item, linha, id, grupo, trocado) in casos {
        let plano = build_plan(&ler(item), &site, 10.0);
        let filtro = plano
            .stats
            .iter()
            .find(|stat| stat.text == *linha)
            .unwrap_or_else(|| panic!("{linha:?} não virou filtro; não reconhecidas: {:?}", plano.unmatched));
        assert_eq!(
            (filtro.trade_id.as_str(), filtro.tag.as_str(), filtro.negated),
            (*id, *grupo, *trocado),
            "{linha:?}"
        );
        assert!(!plano.unmatched.contains(&(*linha).to_string()), "{linha:?}");
    }

    // O "reduced" vai para a busca com o sinal trocado: pelo menos 31% reduced = no máximo -31% increased.
    let mut plano = build_plan(&ler(ARCO), &site, 10.0);
    for stat in &mut plano.stats {
        stat.enabled = stat.trade_id == "explicit.stat_3639275092";
    }
    let corpo = build_search_query(&plano, config::Listing::Securable, None);
    let filtro = &corpo["query"]["stats"][0]["filters"][0];
    assert_eq!(filtro["id"], "explicit.stat_3639275092");
    assert_eq!(filtro["value"]["max"], -31, "{filtro}");
    assert!(filtro["value"]["min"].is_null(), "{filtro}");
}

/// As linhas da lança na lista **de verdade** do site (textos e ids de 31/12/2026). O texto do crítico vem duas vezes
/// no mesmo grupo, sem o `(Local)`: o primeiro id é o global, e só o segundo acha arma.
fn site_da_lanca() -> PriceData {
    let grupo = |id: &str, pares: &[(&str, &str)]| RawStatGroup {
        id: id.into(),
        entries: pares
            .iter()
            .map(|(id, text)| gde_core::price::RawStat {
                id: (*id).into(),
                text: (*text).into(),
                kind: String::new(),
                option: None,
            })
            .collect(),
    };
    let stats = vec![
        grupo(
            "explicit",
            &[
                ("explicit.stat_709508406", "Adds # to # Fire Damage"),
                ("explicit.stat_387439868", "#% increased Elemental Damage with Attacks"),
                ("explicit.stat_1940865751", "Adds # to # Physical Damage"),
                ("explicit.stat_587431675", "#% increased Critical Hit Chance"),
                ("explicit.stat_2375316951", "#% increased Critical Hit Chance"),
                ("explicit.stat_3261801346", "# to Dexterity"),
                ("explicit.stat_791928121", "Causes #% increased Stun Buildup"),
            ],
        ),
        grupo("implicit", &[("implicit.stat_3552135623", "Prevent +#% of Damage from Deflected Hits")]),
        grupo(
            "fractured",
            &[
                ("fractured.stat_587431675", "#% increased Critical Hit Chance"),
                ("fractured.stat_2375316951", "#% increased Critical Hit Chance"),
            ],
        ),
    ];
    PriceData::new(&stats, &[], &[])
}

/// O relato do mantenedor (31/12/2026): o Ctrl+Alt+D nesta lança, com os 9 filtros marcados, fazia o site responder
/// "Query is too complex. […] Logging in will increase this limit.". A busca dava nota 125, e o teto de quem busca sem
/// login é 100. O corpo que sai daqui foi mandado ao site no mesmo dia: passou, com a nota 100.
#[test]
fn a_lanca_rara_com_tudo_marcado_cabe_no_teto_do_site() {
    let listing = config::Listing::Securable;
    let mut plan = build_plan(&ler(LANCA), &site_da_lanca(), 10.0);
    assert_eq!(plan.category.as_deref(), Some("weapon.spear"));
    assert!(plan.unmatched.is_empty(), "{:?}", plan.unmatched);
    plan.select_all();
    assert_eq!(plan.stats.iter().filter(|stat| stat.enabled).count(), 9);
    // Com tudo marcado, o "agrupar por vendedor" já fica de fora, e ainda sobram 3 filtros.
    assert_eq!(budget::score(&build_search_query(&plan, listing, None)), 115);
    assert_eq!(plan.excess(listing), 3);

    // Saem a quantidade de prefixos e a de sufixos (os 3 de cada lado já estão exigidos um a um) e o "Espelhado: Não".
    assert_eq!(plan.fit(listing), 3);
    assert_eq!(plan.excess(listing), 0);
    assert_eq!(plan.stats.iter().filter(|stat| stat.enabled).count(), 9, "nenhuma linha saiu");
    let f = &plan.filters;
    assert!(!f.prefixes.enabled && !f.suffixes.enabled && !f.no_mirrored);
    assert!(f.no_sanctified);
    assert_eq!(f.corrupted, Corrupted::No);

    let corpo = build_search_query(&plan, listing, None);
    assert_eq!(budget::score(&corpo), budget::CEILING);
    let filtros = &corpo["query"]["filters"];
    assert_eq!(filtros["type_filters"]["filters"]["category"]["option"], "weapon.spear");
    assert_eq!(filtros["equipment_filters"]["filters"], serde_json::json!({ "edps": { "min": 128 }, "pdps": { "min": 89 } }));
    assert_eq!(
        filtros["misc_filters"]["filters"],
        serde_json::json!({ "corrupted": { "option": "false" }, "sanctified": { "option": "false" } })
    );
    assert!(filtros.get("trade_filters").is_none(), "{filtros}");
    let grupos = corpo["query"]["stats"].as_array().expect("os grupos");
    assert_eq!(grupos.len(), 1);
    let minimos: Vec<(&str, i64)> = grupos[0]["filters"]
        .as_array()
        .expect("a lista")
        .iter()
        .map(|filtro| (filtro["id"].as_str().unwrap_or_default(), filtro["value"]["min"].as_i64().unwrap_or_default()))
        .collect();
    assert_eq!(
        minimos,
        [
            ("implicit.stat_3552135623", 5),
            ("explicit.stat_709508406", 89),
            ("explicit.stat_387439868", 91),
            ("explicit.stat_1940865751", 5),
            // O crítico da arma: o segundo id do site, não o primeiro.
            ("explicit.stat_2375316951", 37),
            ("explicit.stat_3261801346", 25),
            ("explicit.stat_791928121", 55),
        ]
    );
}

/// O mesmo texto fora da arma fica com o primeiro id do site, o global; na arma, com o da arma, também no grupo do
/// trincado.
#[test]
fn o_critico_usa_o_id_da_arma_so_na_arma() {
    let site = site_da_lanca();
    let id = |classe: &str, grupos: &[&str]| {
        site.match_line("38% increased Critical Hit Chance", grupos, Place::of(classe)).map(|achado| achado.hit.id)
    };
    assert_eq!(id("Spears", &["explicit"]).as_deref(), Some("explicit.stat_2375316951"));
    assert_eq!(id("Bows", &["fractured", "explicit"]).as_deref(), Some("fractured.stat_2375316951"));
    assert_eq!(id("Amulets", &["explicit"]).as_deref(), Some("explicit.stat_587431675"));
    assert_eq!(id("Quivers", &["explicit"]).as_deref(), Some("explicit.stat_587431675"));
}

/// O relato do mantenedor (01/01/2027): neste anel, as três resistências não iam para a busca. A faixa delas vem com o
/// `+` no máximo (`(-40-+40)`), o leitor não a entendia, e a linha ia inteira procurar o modificador no site. Textos e
/// ids da lista do site desse dia.
#[test]
fn o_anel_unico_com_faixa_de_negativo_a_positivo_vai_inteiro_para_a_busca() {
    let grupo = |id: &str, pares: &[(&str, &str)]| RawStatGroup {
        id: id.into(),
        entries: pares
            .iter()
            .map(|(id, text)| gde_core::price::RawStat {
                id: (*id).into(),
                text: (*text).into(),
                kind: String::new(),
                option: None,
            })
            .collect(),
    };
    let site = PriceData::new(
        &[
            grupo(
                "explicit",
                &[
                    ("explicit.stat_3299347043", "# to maximum Life"),
                    ("explicit.stat_3981240776", "# to Spirit"),
                    ("explicit.stat_3917489142", "#% increased Rarity of Items found"),
                    ("explicit.stat_3372524247", "#% to Fire Resistance"),
                    ("explicit.stat_4220027924", "#% to Cold Resistance"),
                    ("explicit.stat_1671376347", "#% to Lightning Resistance"),
                ],
            ),
            grupo("implicit", &[("implicit.stat_3917489142", "#% increased Rarity of Items found")]),
        ],
        &[],
        &[],
    );
    let mut plan = build_plan(&ler(ANEL_UNICO), &site, 10.0);
    assert!(plan.unmatched.is_empty(), "{:?}", plan.unmatched);

    // Como o Ctrl+Alt+D abre: tudo marcado, e o mínimo com a folga de 10% da faixa.
    plan.select_all();
    let corpo = build_search_query(&plan, config::Listing::Securable, None);
    let enviados: Vec<(&str, i64)> = corpo["query"]["stats"][0]["filters"]
        .as_array()
        .expect("a lista")
        .iter()
        .map(|filtro| (filtro["id"].as_str().unwrap_or_default(), filtro["value"]["min"].as_i64().unwrap_or_default()))
        .collect();
    assert_eq!(
        enviados,
        [
            ("implicit.stat_3917489142", 12),
            ("explicit.stat_3299347043", 71),
            ("explicit.stat_3981240776", 13),
            ("explicit.stat_3917489142", -1),
            ("explicit.stat_3372524247", 12),
            ("explicit.stat_4220027924", 26),
            ("explicit.stat_1671376347", 12),
        ]
    );
}

/// As listas do site de trade, só com os modificadores que os itens daqui têm.
fn dados_do_trade() -> PriceData {
    let texto = |id: &str, texto: &str| gde_core::price::RawStat {
        id: id.to_string(),
        text: texto.to_string(),
        kind: "explicit".to_string(),
        option: None,
    };
    let stats = vec![RawStatGroup {
        id: "explicit".into(),
        entries: vec![
            texto("explicit.es", "#% increased Energy Shield"),
            texto("explicit.es_flat", "+# to maximum Energy Shield"),
            texto("explicit.life", "+# to maximum Life"),
            texto("explicit.phys", "#% increased Physical Damage"),
            texto("explicit.cold", "Adds # to # Cold Damage"),
            texto("explicit.proj", "+# to Level of all Projectile Skills"),
        ],
    }];
    PriceData::new(&stats, &[], &[])
}

#[test]
fn a_armadura_rara_monta_a_busca_de_preco() {
    let item = ler(ARMADURA);
    let plan = build_plan(&item, &dados_do_trade(), 10.0);

    assert_eq!(plan.mode, PriceMode::Search);
    assert_eq!(plan.category.as_deref(), Some("armour.chest"));
    assert_eq!(plan.base_type.as_deref(), Some("Sacramental Robe"));
    assert_eq!(plan.item_quality, 20.0);
    // Dois soquetes, os dois com runa.
    assert_eq!(plan.sockets_total, 2);
    assert_eq!(plan.sockets_empty, 0);
    assert_eq!(plan.filters.corrupted, Corrupted::No);

    // A vida vira pseudo-mod já marcado; o escudo de energia é defesa pura e também.
    let pseudo = plan
        .stats
        .iter()
        .find(|stat| stat.tag == "pseudo")
        .expect("tem pseudo-mod de vida");
    assert_eq!(pseudo.text, "+46 total maximum Life");
    assert!(pseudo.enabled);
    let escudo = plan
        .stats
        .iter()
        .find(|stat| stat.prop_key.as_deref() == Some("es"))
        .expect("tem escudo de energia");
    assert_eq!(escudo.value, Some(600.0));
    assert!(escudo.enabled, "defesa pura vem marcada");

    // O corpo da busca sai com a categoria e o escudo, e sem nenhum mod desmarcado.
    let corpo = build_search_query(&plan, config::Listing::Securable, None);
    assert_eq!(
        corpo["query"]["filters"]["type_filters"]["filters"]["category"]["option"],
        "armour.chest"
    );
    assert_eq!(
        corpo["query"]["filters"]["equipment_filters"]["filters"]["es"]["min"],
        540
    );
    let lista = corpo["query"]["stats"][0]["filters"]
        .as_array()
        .expect("lista de mods");
    assert_eq!(lista.len(), 1, "só o pseudo-mod de vida: {lista:?}");
}

#[test]
fn o_arco_marca_o_dano_fisico_por_segundo() {
    let item = ler(ARCO);
    let plan = build_plan(&item, &dados_do_trade(), 10.0);
    let por_chave = |chave: &str| {
        plan.stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some(chave))
            .cloned()
    };
    // Físico: média de 177–289 (233) × 1,20 = 279,6. Frio: média de 39–75 (57) × 1,20 = 68,4.
    let pdps = por_chave("pdps").expect("tem dano físico");
    assert!((pdps.value.unwrap_or_default() - 279.6).abs() < 1e-9);
    assert!(pdps.enabled, "é a maior parte do dano");
    let edps = por_chave("edps").expect("tem dano elemental");
    assert!((edps.value.unwrap_or_default() - 68.4).abs() < 1e-9);
    assert!(edps.enabled, "passa de 15% do dano");
}

#[test]
fn a_besta_nao_marca_o_fisico_porque_o_elemental_e_maior() {
    let item = ler(BESTA);
    let plan = build_plan(&item, &dados_do_trade(), 10.0);
    let por_chave = |chave: &str| {
        plan.stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some(chave))
            .cloned()
    };
    // As duas faixas da linha de dano elemental somam: 25,5 + 46,5 = 72, × 1,60 = 115,2.
    let edps = por_chave("edps").expect("tem dano elemental");
    assert!((edps.value.unwrap_or_default() - 115.2).abs() < 1e-9);
    assert!(edps.enabled);
    let pdps = por_chave("pdps").expect("tem dano físico");
    assert!(!pdps.enabled, "menos de dois terços do dano");
}

#[test]
fn o_unico_procura_por_nome_e_a_moeda_vai_para_o_cambio() {
    let unico = build_plan(&ler(CINTO_UNICO), &dados_do_trade(), 10.0);
    let nome = unico.unique.clone().expect("é único");
    assert_eq!(nome.name, "Headhunter");
    assert_eq!(nome.r#type, "Heavy Belt");
    assert_eq!(unico.category, None);
    assert_eq!(unico.filters.corrupted, Corrupted::Yes);

    // A moeda só vai para o câmbio se o site a conhecer; sem a lista, cai na busca normal.
    let moeda = build_plan(&ler(MOEDA), &dados_do_trade(), 10.0);
    assert_ne!(moeda.mode, PriceMode::Bulk, "sem a lista do site, não há id");
}

#[test]
fn o_waystone_procura_pelo_tier_e_pelas_propriedades() {
    let plan = build_plan(&ler(WAYSTONE_T15), &dados_do_trade(), 10.0);
    assert!(plan.is_waystone);
    assert_eq!(plan.title, "Waystone (Tier 15)");
    assert!(plan.filters.tier.enabled);
    assert_eq!(plan.filters.tier.min, Some(15.0));
    assert_eq!(plan.filters.corrupted, Corrupted::Any);

    // A raridade de itens vem marcada; o tamanho dos packs, não.
    let por_chave = |chave: &str| {
        plan.stats
            .iter()
            .find(|stat| stat.prop_key.as_deref() == Some(chave))
            .cloned()
    };
    let raridade = por_chave("map_iir").expect("tem raridade de itens");
    assert_eq!(raridade.kind, StatKind::Map);
    assert_eq!(raridade.text, "Item Rarity: 26%");
    assert!(raridade.enabled);
    assert!(por_chave("map_bonus").is_some_and(|stat| !stat.enabled));

    let corpo = build_search_query(&plan, config::Listing::Securable, None);
    assert_eq!(
        corpo["query"]["filters"]["map_filters"]["filters"]["map_tier"]["min"],
        15
    );
    assert_eq!(
        corpo["query"]["filters"]["map_filters"]["filters"]["map_iir"]["min"],
        23
    );
}

// ─────────────────────────── item em português ───────────────────────────
//
// Montado com a tabela oficial de textos do cliente em pt-BR (`data/poe2/pt/texts.json` do
// Sidekick): `Classe do Item`, `Raridade`, `Requisitos`, `For`/`Des`, `Modificador de Prefixo`,
// `(Ranque: #)`, `Sem Identificação`. Não é um item copiado de um cliente de verdade — é o formato
// que o cliente usa, com os rótulos certos.

const BESTA_EM_PORTUGUES: &str = "\
Classe do Item: Bestas
Raridade: Raro
Blood Core
Besta Desolada
--------
Dano Físico: 23-92
Chance de Golpe Crítico: 5.00%
Ataques por Segundo: 1.60
Tempo de Recarregamento: 0.80
Salvaguarda Rúnica: 30 (aumentado)
--------
Requisitos:
Nível: 62
For: 78
Des: 78
--------
Nível do Item: 69
--------
{ Modificador de Prefixo \"Sanguinário\" (Ranque: 2) — Dano }
73% de dano físico aumentado
{ Modificador de Sufixo \"do Augúrio\" (Categoria: 3, Nv.: 62) }
+20 de Inteligência
--------
Corrompido";

fn dicts_pt() -> PtDicts {
    let pt = vec![StatGroup {
        entries: vec![
            StatEntry {
                id: "explicit.phys".into(),
                text: "#% de dano físico aumentado".into(),
            },
            StatEntry {
                id: "explicit.int".into(),
                text: "+# de Inteligência".into(),
            },
        ],
    }];
    let en = vec![StatGroup {
        entries: vec![
            StatEntry {
                id: "explicit.phys".into(),
                text: "#% increased Physical Damage".into(),
            },
            StatEntry {
                id: "explicit.int".into(),
                text: "+# to Intelligence".into(),
            },
        ],
    }];
    let mut nomes = gde_core::data::ReverseNames::default();
    nomes.classes.insert("Bestas".into(), "Crossbows".into());
    nomes
        .bases
        .insert("Besta Desolada".into(), "Bleak Crossbow".into());
    PtDicts::new(&nomes, build_stat_map(&pt, &en), HashMap::new())
}

#[test]
fn item_em_portugues_vira_item_em_ingles_e_e_lido() {
    let dicts = dicts_pt();
    let em_ingles = translate_item_text(BESTA_EM_PORTUGUES, &dicts);
    let item = parse_item(&em_ingles).expect("depois da tradução tem de virar item");

    assert_eq!(item.item_class, "Crossbows");
    assert_eq!(item.rarity, "Rare");
    assert_eq!(item.name, "Blood Core");
    assert_eq!(item.base, "Bleak Crossbow");
    assert_eq!(item.item_level, Some(69));
    assert!(item.corrupted);
    assert!(item.advanced);

    // Propriedades: o `(aumentado)` virou `(augmented)` e saiu do valor.
    assert_eq!(item.property("Physical Damage"), Some("23-92"));
    assert_eq!(item.property("Attacks per Second"), Some("1.60"));
    assert_eq!(item.property("Reload Time"), Some("0.80"));
    // `Salvaguarda Rúnica` faltava na tabela do app em Electron.
    assert_eq!(item.property("Runic Ward"), Some("30"));

    // Exigências do bloco em várias linhas.
    assert_eq!(item.level_req, Some(62));
    assert_eq!(item.attrs.len(), 2);
    assert_eq!(item.attrs[0].label, "Str");
    assert_eq!(item.attrs[1].label, "Dex");

    // Os dois modificadores, com os números do item no texto em inglês.
    assert_eq!(item.mods.len(), 2);
    assert_eq!(item.mods[0].kind, ModKind::Prefix);
    assert_eq!(item.mods[0].name.as_deref(), Some("Sanguinário"));
    assert_eq!(
        item.mods[0].text_lines(),
        vec!["73% increased Physical Damage"]
    );
    assert_eq!(item.mods[1].kind, ModKind::Suffix);
    assert_eq!(item.mods[1].text_lines(), vec!["+20 to Intelligence"]);
}

/// `(Ranque: #)` e `(Categoria: #, Nv.: #)` são o que o cliente em pt-BR escreve; o app em Electron só
/// entende `(Nível: #)` e perde o tier nos outros dois.
#[test]
fn o_tier_do_mod_e_lido_nas_tres_formas_do_cliente_em_portugues() {
    let dicts = dicts_pt();
    let item = parse_item(&translate_item_text(BESTA_EM_PORTUGUES, &dicts)).expect("é um item");
    assert_eq!(item.mods[0].tier, Some(2), "(Ranque: 2)");
    assert_eq!(item.mods[1].tier, Some(3), "(Categoria: 3, Nv.: 62)");
}

/// `Sem Identificação` é o texto do cliente em pt-BR. O app em Electron procura `Não identificado`, que
/// não existe, e por isso não marca o item como sem identificação.
#[test]
fn item_sem_identificacao_em_portugues_e_reconhecido() {
    let dicts = dicts_pt();
    let texto = "\
Classe do Item: Bestas
Raridade: Raro
Blood Core
Besta Desolada
--------
Nível do Item: 69
--------
Sem Identificação";
    let item = parse_item(&translate_item_text(texto, &dicts)).expect("é um item");
    assert!(item.unidentified);
    assert!(!item.corrupted);
}

// ─────────────────────────── tablets, joias e o resto ───────────────────────────
//
// Os itens desta parte são os mais novos da coleção (jun a nov/2026) e foram eles que mostraram
// quatro defeitos que os itens de 2025 não pegavam.

/// `Item Class: Tablet`, no singular. O app em Electron só tem `Tablets` na tabela de categorias, então
/// toda tablet caía em "o site não tem categoria para esta classe".
#[test]
fn a_tablet_tem_classe_no_singular() {
    let item = ler(TABLET);
    assert_eq!(item.item_class, "Tablet");
    assert_eq!(item.base, "Ritual Tablet");

    let plan = build_plan(&item, &dados_do_trade(), 10.0);
    assert_eq!(plan.mode, PriceMode::Search);
    assert_eq!(plan.category.as_deref(), Some("map.tablet"));
}

#[test]
fn a_tablet_tem_implicito_de_duas_linhas() {
    let item = ler(TABLET);
    let implicito = item
        .mods
        .iter()
        .find(|modificador| modificador.kind == ModKind::Implicit)
        .expect("a tablet tem implícito");
    assert_eq!(
        implicito.text_lines(),
        vec!["Adds Ritual Altars to a Map", "10 uses remaining"]
    );
    // Quatro afixos com nome e tier.
    assert_eq!(item.prefixes, 2);
    assert_eq!(item.suffixes, 2);
    assert!(item.mods.iter().all(|modificador| modificador.kind != ModKind::Implicit
        || modificador.tier.is_none()));
}

/// O cabeçalho da melhoria vem só como `{ Enhancement }`, sem a palavra `Modifier` que o app em Electron
/// exige — e o de corrupção, como `{ Corruption Enhancement — Mana }`.
#[test]
fn o_cabecalho_de_melhoria_vem_sem_a_palavra_modifier() {
    let joia = ler(JOIA_UNICA);
    assert_eq!(joia.rarity, "Unique");
    assert!(joia.corrupted);
    assert_eq!(joia.mods.len(), 2);
    assert!(
        joia.mods
            .iter()
            .all(|modificador| modificador.kind == ModKind::Enchant),
        "{:?}",
        joia.mods.iter().map(|m| m.kind).collect::<Vec<_>>()
    );
    // A marca `— Unscalable Value` sai da linha; os parênteses vazios do jogo ficam.
    assert_eq!(joia.mods[0].text_lines(), vec!["Allocates Incendiary()"]);

    let elmo = ler(ELMO_UNICO);
    let melhoria = elmo
        .mods
        .iter()
        .find(|modificador| modificador.kind == ModKind::Enchant)
        .expect("o elmo tem melhoria de corrupção");
    assert_eq!(melhoria.origin, Some(ModOrigin::Corrupted));
    assert_eq!(melhoria.tags.as_deref(), Some("Mana"));
}

/// Item que o personagem ainda não pode usar: o jogo põe o aviso onde vai o nome, e o nome na seção
/// seguinte. O app em Electron mostra o aviso como se fosse o nome do item.
#[test]
fn o_aviso_de_item_inutilizavel_nao_rouba_o_nome() {
    let item = ler(ALJAVA);
    assert_eq!(item.item_class, "Quivers");
    assert_eq!(item.rarity, "Normal");
    assert_eq!(item.name, "Fire Quiver");
    assert!(
        !item.name.contains("cannot use"),
        "o aviso não pode virar o nome"
    );
    // O implícito da aljava é lido.
    assert_eq!(item.mods.len(), 1);
    assert_eq!(item.mods[0].kind, ModKind::Implicit);
}

/// Segunda confirmação do `(augmented)`/`(unmet)` no meio da linha de exigências, agora com dois
/// atributos: o primeiro passa, o segundo se perde.
#[test]
fn o_aviso_no_meio_da_exigencia_come_o_atributo_seguinte() {
    let item = ler(BOTAS_UNICAS);
    // `Requires: Level 38, 29 Str, 29 (unmet) Dex`
    assert_eq!(item.level_req, Some(38));
    assert_eq!(item.attrs.len(), 1, "{:?}", item.attrs);
    assert_eq!(item.attrs[0].label, "Str");

    // No elmo os dois vêm com aviso, e os dois se perdem.
    let elmo = ler(ELMO_UNICO);
    assert_eq!(elmo.level_req, Some(16));
    assert!(elmo.attrs.is_empty(), "{:?}", elmo.attrs);
}

/// `Twice Corrupted` é um estado que existe no jogo. Sem conhecê-lo, o app marcava o item como
/// **não** corrompido — e a busca de preço procurava item sem corrupção.
#[test]
fn item_corrompido_duas_vezes_conta_como_corrompido() {
    let item = ler(CINTO_DUAS_VEZES);
    assert_eq!(item.name, "Headhunter");
    assert!(item.corrupted);
    let plan = build_plan(&item, &dados_do_trade(), 10.0);
    assert_eq!(plan.filters.corrupted, Corrupted::Yes);
}

/// O jogo às vezes não sabe a classe do item e escreve `Unknown`. Aí não há o que procurar.
#[test]
fn classe_desconhecida_cai_em_nao_suportado() {
    let item = ler(CLASSE_DESCONHECIDA);
    assert_eq!(item.item_class, "Unknown");
    assert_eq!(item.rarity, "Magic");
    // Nome de arma mágica numa linha só, e a base vem como propriedade sem `:` (é descartada).
    assert_eq!(item.name, "Advanced Cultist Bow of the Parched");
    assert_eq!(item.property("Chaos Damage"), Some("41-69"));
    assert_eq!(item.property("Weapon Range"), Some("11"));
    // Nome antigo da propriedade: hoje o jogo escreve `Critical Hit Chance`.
    assert_eq!(item.property("Critical Strike Chance"), Some("5.00%"));

    let plan = build_plan(&item, &dados_do_trade(), 10.0);
    assert_eq!(plan.mode, PriceMode::Unsupported);
    assert_eq!(plan.reason_arg.as_deref(), Some("Unknown"));
}

#[test]
fn a_runa_e_a_essencia_sao_moeda_empilhavel() {
    let runa = ler(RUNA);
    assert_eq!(runa.item_class, "Augment");
    assert_eq!(runa.rarity, "Currency");
    assert_eq!(runa.name, "Vorana's Carnage");
    assert_eq!(runa.property("Stack Size"), Some("2/10"));
    assert_eq!(runa.property("Limited to"), Some("1"));
    // `Helmets: Can roll Berserking modifiers` tem `:` e entra como propriedade.
    assert_eq!(
        runa.property("Helmets"),
        Some("Can roll Berserking modifiers")
    );

    let essencia = ler(ESSENCIA);
    assert_eq!(essencia.property("Stack Size"), Some("1/10"));
    let gema = ler(GEMA_ESPIRITO);
    assert_eq!(gema.item_class, "Uncut Spirit Gems");
}

#[test]
fn reliquia_frasco_patua_broquel_e_joia_viram_categoria_do_site() {
    let por_classe = |texto: &str| {
        let item = ler(texto);
        let plan = build_plan(&item, &dados_do_trade(), 10.0);
        (item.item_class.clone(), plan.category.clone())
    };
    assert_eq!(
        por_classe(RELIQUIA),
        ("Relics".into(), Some("sanctum.relic".into()))
    );
    assert_eq!(
        por_classe(FRASCO),
        ("Life Flasks".into(), Some("flask.life".into()))
    );
    assert_eq!(
        por_classe(PATUA),
        ("Charms".into(), Some("flask.charm".into()))
    );
    assert_eq!(
        por_classe(BROQUEL),
        ("Bucklers".into(), Some("armour.buckler".into()))
    );
    assert_eq!(por_classe(JOIA), ("Jewels".into(), Some("jewel".into())));
    assert_eq!(
        por_classe(BASTAO),
        ("Quarterstaves".into(), Some("weapon.warstaff".into()))
    );
    assert_eq!(
        por_classe(CETRO),
        ("Sceptres".into(), Some("weapon.sceptre".into()))
    );
}

/// As propriedades do frasco são frases sem `:` (`Recovers 920 Life over 3 Seconds`), então não
/// entram na lista de propriedades. O app em Electron faz igual, e nada depende delas — mas fica fixado,
/// porque é o tipo de coisa que passa despercebida.
#[test]
fn as_frases_sem_dois_pontos_nao_viram_propriedade() {
    let frasco = ler(FRASCO);
    assert!(
        frasco.properties.is_empty(),
        "{:?}",
        frasco.properties
    );
    // Os modificadores, que vêm depois do nível do item, são lidos normalmente.
    assert_eq!(frasco.mods.len(), 2);

    // No broquel, o que vem **antes** do nível do item e tem `:` entra como propriedade.
    assert_eq!(ler(BROQUEL).property("Block chance"), Some("20%"));
    assert_eq!(ler(BROQUEL).property("Evasion Rating"), Some("16"));
    // Mas `Grants Skill: Parry` vem depois do nível do item, onde o app espera modificador — e sem
    // número a seção cai inteira, pela mesma regra do waystone. A habilidade concedida se perde.
    assert_eq!(ler(BROQUEL).property("Grants Skill"), None);
    assert!(
        !ler(BROQUEL)
            .mods
            .iter()
            .any(|modificador| modificador.text_lines().iter().any(|l| l.contains("Parry"))),
        "a habilidade concedida não aparece em lugar nenhum"
    );
}

#[test]
fn o_patua_tem_implicito_de_condicao() {
    let patua = ler(PATUA);
    assert_eq!(patua.item_class, "Charms");
    let implicito = patua
        .mods
        .iter()
        .find(|modificador| modificador.kind == ModKind::Implicit)
        .expect("o patuá tem implícito");
    assert_eq!(
        implicito.text_lines(),
        vec!["Used when you become Stunned"]
    );
    assert_eq!(patua.mods.len(), 3, "o implícito e dois explícitos");
}

#[test]
fn as_botas_e_o_cinto_raro_com_cabecalho_sao_lidos() {
    let botas = ler(BOTAS);
    assert_eq!(botas.item_class, "Boots");
    assert!(botas.advanced);
    assert!(botas.prefixes + botas.suffixes > 0);

    let cinto = ler(CINTO_RARO);
    assert_eq!(cinto.item_class, "Belts");
    assert!(cinto.advanced);
    assert!(cinto.mods.iter().any(|modificador| modificador.tier.is_some()));
}

#[test]
fn a_besta_avancada_tem_tier_em_todos_os_afixos() {
    let item = ler(BESTA_AVANCADA);
    assert!(item.advanced);
    let com_nome: Vec<&str> = item
        .mods
        .iter()
        .filter(|modificador| {
            matches!(modificador.kind, ModKind::Prefix | ModKind::Suffix)
        })
        .filter_map(|modificador| modificador.name.as_deref())
        .collect();
    assert!(com_nome.len() >= 4, "{com_nome:?}");
    for modificador in &item.mods {
        // O criado não tem tier; os rolados têm.
        if matches!(modificador.kind, ModKind::Prefix | ModKind::Suffix)
            && modificador.origin != Some(ModOrigin::Crafted)
        {
            assert!(
                modificador.tier.is_some(),
                "afixo sem tier: {:?}",
                modificador.name
            );
        }
    }
}

#[test]
fn a_tablet_unica_e_o_fragmento_de_mapa() {
    let unica = ler(TABLET_UNICA);
    assert_eq!(unica.rarity, "Unique");
    assert_eq!(unica.item_class, "Tablet");
    let plan = build_plan(&unica, &dados_do_trade(), 10.0);
    assert!(plan.unique.is_some(), "procura por nome e base");

    let fragmento = ler(FRAGMENTO);
    assert_eq!(fragmento.item_class, "Map Fragments");
    assert_eq!(fragmento.rarity, "Currency");
    // Sem a lista do site não há id de câmbio, então cai na busca normal.
    assert_eq!(fragmento.name, "Sacred Bloom");
}
