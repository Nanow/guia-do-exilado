//! A tábua (tablet) na checagem de preço: a base que o site conhece, as utilizações e os modificadores que saem
//! marcados.
//!
//! Porte de `price-check/filters/tablet-mods.ts` e do que o `create-presets.ts` faz com a tábua, na versão do zahduk
//! (do último commit sob a licença MIT). A lista do que pesa no preço é a de lá: os preços do site de trade em
//! 22/12/2026 mais as escolhas do autor de lá. Não é dado do jogo, é opinião; quando a liga mudar, é aqui que se troca.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::{normalize_stat, LineMatch, StatFilter, StatHit, StatKind};
use crate::config::GameNames;
use crate::item::ParsedItem;
use crate::regex_tools::tablets::{tablets, StatLine, TradeStat};

/// A categoria da tábua no site.
pub const CATEGORY: &str = "map.tablet";
/// O filtro do site para as utilizações que restam (`# uses remaining (Tablets)`).
pub const USES_STAT: &str = "pseudo.pseudo_number_of_uses_remaining";
/// A chave do mesmo filtro na lista de modificadores do site, como o [`super::normalize_stat`] a escreve.
pub const USES_KEY: &str = "# uses remaining (tablets)";
/// Quantos modificadores saem marcados, no máximo.
pub const MAX_MODS: usize = 3;

// O número do modificador no site: é o mesmo em qualquer idioma do jogo, no singular e no plural.
const EFFECTIVENESS: &str = "2065500219";
const ITEM_RARITY: &str = "2306002879";
const PACK_SIZE: &str = "2017682521";
const RARE_MONSTERS: &str = "3793155082";
const MONSTER_RARITY: &str = "4142653832";
const EXPERIENCE: &str = "57434274";
const WAYSTONES: &str = "2777224821";
const ROGUE_EXILE: &str = "3550168289";
const ROGUE_EXILE_CHANCE: &str = "1352729973";
const RANDOM_MODIFIER: &str = "588512487";
const UNIQUE_RARE_MODIFIER: &str = "3371085671";

/// O que pesa no preço de uma base, do melhor para o pior. Os `weak` só valem quando a tábua não tem nenhum `strong`.
struct Worth {
    base: &'static str,
    strong: &'static [&'static str],
    weak: &'static [&'static str],
}

const WORTH: &[Worth] = &[
    Worth {
        base: "Ritual Tablet",
        strong: &[
            "4219853180", // Favours com mais chance de serem Omens
            "120737942",  // mais vezes para recriar os Favours
            RANDOM_MODIFIER,
            "159726667",  // mais Tribute
            "1345835998", // adiar Favours custa menos
            MONSTER_RARITY,
            PACK_SIZE,
        ],
        weak: &[EFFECTIVENESS, EXPERIENCE, ITEM_RARITY],
    },
    Worth {
        base: "Breach Tablet",
        strong: &[
            "2778285247", // Hiveblood
            "472809816",  // Wombgifts
            "3762913035", // monstros raros ao estabilizar
            EFFECTIVENESS,
            RANDOM_MODIFIER,
            UNIQUE_RARE_MODIFIER,
            EXPERIENCE,
            RARE_MONSTERS,
            MONSTER_RARITY,
        ],
        // O primeiro: a eficácia dos monstros raros da Breach.
        weak: &["2895378479", ITEM_RARITY],
    },
    Worth {
        base: "Delirium Tablet",
        strong: &[
            EFFECTIVENESS,
            "3962960008", // Unique Bosses
            "3836551197", // Simulacrum Splinters
            "551040294",  // Fracturing Mirrors
            "900933517",  // Mirror Shards
            RANDOM_MODIFIER,
            RARE_MONSTERS,
            "1769611692", // Deliriousness
            UNIQUE_RARE_MODIFIER,
        ],
        weak: &[MONSTER_RARITY, ITEM_RARITY, EXPERIENCE],
    },
    Worth {
        base: "Abyss Tablet",
        strong: &[
            EFFECTIVENESS,
            "2890355696", // quatro Abysses a mais
            RARE_MONSTERS,
            "2722831300", // Abyssal Depths
            RANDOM_MODIFIER,
            "243380454", // monstros raros dos Abysses
            ROGUE_EXILE,
            "664606484", // eficácia por Pit fechado
            MONSTER_RARITY,
            UNIQUE_RARE_MODIFIER,
        ],
        // Depois da raridade: Abyssal Modifiers, Desecrated Currency e um Abyss a mais.
        weak: &[ITEM_RARITY, "2789248444", "1710200734", "1070816711"],
    },
    Worth {
        base: "Expedition Tablet",
        strong: &[
            "3653794255", // Verisium Remnant a mais
            EFFECTIVENESS,
            RANDOM_MODIFIER,
            RARE_MONSTERS,
            "3871299443", // Runic Modifier a mais
            EXPERIENCE,
            "2905096233", // raridade dos monstros da Expedition
            UNIQUE_RARE_MODIFIER,
        ],
        weak: &[
            MONSTER_RARITY,
            "779964546", // Runic Monsters em dobro
            ITEM_RARITY,
            "2852112245", // Vaal Relics
            "181823691",  // Strongboxes enterradas
            "1183698646", // chefes no gelo
        ],
    },
    Worth {
        base: "Irradiated Tablet",
        strong: &[
            RANDOM_MODIFIER,
            EFFECTIVENESS,
            EXPERIENCE,
            ITEM_RARITY,
            WAYSTONES,
            UNIQUE_RARE_MODIFIER,
            ROGUE_EXILE,
            ROGUE_EXILE_CHANCE,
        ],
        weak: &[MONSTER_RARITY, RARE_MONSTERS, PACK_SIZE],
    },
    Worth {
        base: "Overseer Tablet",
        strong: &[
            EFFECTIVENESS,
            "3119172063", // quantidade dos Map Bosses
            "3040603554", // Strongboxes
            "775597083",  // Azmeri Spirits
            WAYSTONES,
            ROGUE_EXILE,
            RANDOM_MODIFIER,
            ITEM_RARITY,
            RARE_MONSTERS,
            UNIQUE_RARE_MODIFIER,
        ],
        // Raridade e Waystones dos Map Bosses, a raridade dos monstros e o Summoning Circle.
        weak: &["4255069232", "1457896329", MONSTER_RARITY, "2839545956"],
    },
    Worth {
        base: "Temple Tablet",
        // O primeiro: um Crystal a mais.
        strong: &["1940774881", EFFECTIVENESS, UNIQUE_RARE_MODIFIER, RANDOM_MODIFIER],
        // Barata e cara têm estes iguais: só evitam que a busca peça todo modificador.
        weak: &[EXPERIENCE, ITEM_RARITY, MONSTER_RARITY],
    },
];

/// Os grupos do site que são modificador da tábua (o implícito vem com a base, e o pseudo é a contagem de usos).
const MOD_TAGS: [&str; 4] = ["explicit", "fractured", "crafted", "desecrated"];

/// O número do modificador dentro do id do site (`explicit.stat_1345835998` → `1345835998`).
fn stat_number(id: &str) -> &str {
    let numero = id.rsplit_once("stat_").map_or("", |(_, numero)| numero);
    let fim = numero.find(|c: char| !c.is_ascii_digit()).unwrap_or(numero.len());
    &numero[..fim]
}

/// A base da tábua como o site a escreve. A mágica traz os afixos no nome (`Overseer Tablet of Compartments`), e o
/// site recusa isso como tipo: a base é a que estiver dentro do nome.
pub fn known_base(item: &ParsedItem) -> Option<&'static str> {
    let nomes = [item.base.as_str(), item.name.as_str()];
    let bases = &tablets().bases;
    nomes
        .iter()
        .find_map(|nome| bases.iter().find(|base| base.en == *nome))
        .or_else(|| nomes.iter().find_map(|nome| bases.iter().find(|base| nome.contains(base.en.as_str()))))
        .map(|base| base.en.as_str())
}

/// Cada forma em que o jogo escreve uma linha de tábua (plural e singular, em inglês e em português), do jeito que
/// o [`normalize_stat`] a deixa, e a linha dela.
static FORMS: LazyLock<HashMap<String, &'static StatLine>> = LazyLock::new(|| {
    let mut formas = HashMap::new();
    for line in &tablets().lines {
        for names in [GameNames::En, GameNames::Pt] {
            for forma in line.forms(names) {
                formas.entry(normalize_stat(&forma).0).or_insert(line);
            }
        }
    }
    formas
});

/// O modificador do site para uma linha de tábua, pela tabela do app (`assets/data/tablets.json`).
///
/// A lista do site não basta aqui: ela escreve várias linhas só no singular (`Expeditions contain 1 Vaal Relic in
/// Map`), e a tábua com 2 não achava nada; e quatro linhas têm dois ids com o mesmo texto, um de todo tipo de tábua
/// e outro só do `Overseer Tablet` (lá o sufixo, que rola até 2, é o próprio; o prefixo, o de todo tipo). `prefix`
/// vem do cabeçalho do modificador na cópia avançada; sem ele, vale a regra do sufixo.
pub(super) fn match_line(text: &str, base: &str, prefix: bool) -> Option<LineMatch> {
    let (chave, values) = normalize_stat(text);
    let line = FORMS.get(&chave)?;
    let cabe = |stat: &&TradeStat| stat.types.is_empty() || stat.types.iter().any(|tipo| tipo == base);
    let so_deste_tipo = |stat: &&TradeStat| stat.types.len() == 1;
    let candidatos = || tablets().trade_stats(&line.key).iter().filter(cabe);
    let stat = candidatos().find(|stat| so_deste_tipo(stat) != prefix).or_else(|| candidatos().next())?;
    let kind = stat.id.split('.').next().unwrap_or("explicit").to_string();
    Some(LineMatch { hit: StatHit { id: stat.id.clone(), text: line.key.clone(), kind }, values, negated: stat.neg })
}

/// O id que a lista do site deu a uma linha que a tabela não conhece, quando ele só vale para outro tipo de tábua
/// (o do `Overseer Tablet` numa `Ritual Tablet`): devolve o irmão que vale para a base. `None`: o id serve como está.
pub(super) fn id_for_base(id: &str, base: &str) -> Option<&'static str> {
    let dados = tablets();
    let cabe = |stat: &&TradeStat| stat.types.is_empty() || stat.types.iter().any(|tipo| tipo == base);
    let irmaos = dados.lines.iter().map(|line| dados.trade_stats(&line.key)).find(|stats| stats.iter().any(|stat| stat.id == id))?;
    if irmaos.iter().filter(|stat| stat.id == id).any(|stat| cabe(&stat)) {
        return None;
    }
    irmaos.iter().find(cabe).map(|stat| stat.id.as_str())
}

static USES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(\d+) uses? remaining").expect("padrão fixo"));

fn uses_in(text: &str) -> Option<u32> {
    USES.captures(text).and_then(|achado| achado[1].parse().ok()).filter(|n| *n != 0)
}

/// Uma linha do item só com as utilizações (`10 uses remaining`), que não vira filtro de modificador.
pub(super) fn is_uses_line(text: &str) -> bool {
    USES.find(text.trim()).is_some_and(|achado| achado.len() == text.trim().len())
}

/// Quantas utilizações restam na tábua. Vale também para a não identificada: a linha já vem nela.
pub fn uses_of(item: &ParsedItem) -> Option<u32> {
    item.mods.iter().flat_map(|modificador| modificador.text_lines()).find_map(|linha| uses_in(&linha))
}

/// As utilizações de um anúncio do site: vêm escritas no implícito (`Adds Ritual Altars to a Map \n10 uses remaining`),
/// como texto (formato antigo) ou em `description`.
pub fn listing_uses(item: &Value) -> Option<u32> {
    item.get("implicitMods")?.as_array()?.iter().find_map(|linha| {
        let texto = linha.as_str().or_else(|| linha.get("description").and_then(Value::as_str))?;
        uses_in(texto)
    })
}

/// O filtro das utilizações, já marcado, com as do item como mínimo: uma tábua com 3 usos não vale o mesmo que uma
/// com 10.
pub(super) fn uses_filter(uses: u32) -> StatFilter {
    let valor = f64::from(uses);
    StatFilter {
        key: USES_STAT.to_string(),
        kind: StatKind::Stat,
        trade_id: USES_STAT.to_string(),
        tag: "pseudo".to_string(),
        text: format!("{uses} uses remaining (Tablets)"),
        value: Some(valor),
        enabled: true,
        min: Some(valor),
        ..StatFilter::default()
    }
}

/// Marca só os modificadores que mais pesam no preço desta base, até [`MAX_MODS`]: os fortes na ordem da lista ou,
/// se a tábua não tem nenhum, os de reserva. Os outros ficam desmarcados. Devolve `false`, sem mexer em nada, quando
/// a base não está na lista ou a tábua não tem nenhum modificador dela.
pub(super) fn check_mods(stats: &mut [StatFilter], base: &str) -> bool {
    let Some(worth) = WORTH.iter().find(|worth| worth.base == base) else { return false };
    let e_mod = |stat: &StatFilter| stat.kind == StatKind::Stat && !stat.hidden && MOD_TAGS.contains(&stat.tag.as_str());
    let pick = |ids: &[&str]| -> Vec<usize> {
        ids.iter()
            .flat_map(|id| {
                stats.iter().enumerate().filter(move |(_, stat)| e_mod(stat) && stat_number(&stat.trade_id) == *id).map(|(i, _)| i)
            })
            .take(MAX_MODS)
            .collect()
    };
    let mut melhores = pick(worth.strong);
    if melhores.is_empty() {
        melhores = pick(worth.weak);
    }
    if melhores.is_empty() {
        return false;
    }
    for (posicao, stat) in stats.iter_mut().enumerate() {
        if e_mod(stat) {
            stat.enabled = melhores.contains(&posicao);
        }
    }
    true
}

#[cfg(test)]
mod testes {
    use super::*;

    fn filtro(id: &str) -> StatFilter {
        StatFilter { trade_id: id.to_string(), tag: "explicit".to_string(), ..StatFilter::default() }
    }

    fn marcados(stats: &[StatFilter]) -> Vec<&str> {
        stats.iter().filter(|stat| stat.enabled).map(|stat| stat.trade_id.as_str()).collect()
    }

    /// Erro de digitação num número não aparece em lugar nenhum: a tábua só deixaria de marcar o modificador.
    #[test]
    fn todo_numero_da_lista_e_de_um_modificador_de_tabua_e_toda_base_existe() {
        let dados = tablets();
        let conhecidos: Vec<&str> = dados
            .lines
            .iter()
            .flat_map(|linha| dados.trade_stats(&linha.key))
            .map(|stat| stat_number(&stat.id))
            .collect();
        for worth in WORTH {
            assert!(dados.base(worth.base).is_some(), "{} não é base de tábua", worth.base);
            for id in worth.strong.iter().chain(worth.weak) {
                assert!(conhecidos.contains(id), "{id} ({}) não é modificador de tábua", worth.base);
                assert_eq!(
                    worth.strong.iter().chain(worth.weak).filter(|outro| *outro == id).count(),
                    1,
                    "{id} repetido em {}",
                    worth.base
                );
            }
        }
        assert_eq!(WORTH.len(), dados.bases.len(), "uma lista por base");
    }

    #[test]
    fn marca_os_fortes_na_ordem_da_lista_ate_tres() {
        // Cinco modificadores do Ritual Tablet: três fortes, um de reserva e um fora da lista.
        let mut stats = vec![
            filtro("explicit.stat_2306002879"), // raridade (reserva)
            filtro("explicit.stat_2017682521"), // pack size (forte, o último da lista)
            filtro("explicit.stat_1345835998"), // adiar (forte)
            filtro("explicit.stat_4219853180"), // omens (forte, o primeiro)
            filtro("explicit.stat_9"),          // fora da lista
        ];
        stats[4].enabled = true;
        assert!(check_mods(&mut stats, "Ritual Tablet"));
        assert_eq!(marcados(&stats), ["explicit.stat_2017682521", "explicit.stat_1345835998", "explicit.stat_4219853180"]);

        // Com um quarto forte, o pior da lista (pack size) sai.
        stats.push(filtro("explicit.stat_159726667"));
        assert!(check_mods(&mut stats, "Ritual Tablet"));
        assert_eq!(marcados(&stats), ["explicit.stat_1345835998", "explicit.stat_4219853180", "explicit.stat_159726667"]);
    }

    #[test]
    fn sem_forte_entram_os_de_reserva_e_sem_nada_da_lista_nada_muda() {
        let mut stats = vec![filtro("explicit.stat_2306002879"), filtro("explicit.stat_9")];
        assert!(check_mods(&mut stats, "Ritual Tablet"));
        assert_eq!(marcados(&stats), ["explicit.stat_2306002879"]);

        let mut stats = vec![filtro("explicit.stat_9")];
        stats[0].enabled = true;
        assert!(!check_mods(&mut stats, "Ritual Tablet"));
        assert_eq!(marcados(&stats), ["explicit.stat_9"], "nada da lista: fica como estava");
        assert!(!check_mods(&mut stats, "Tábua de Mentira"), "base fora da lista");
    }

    #[test]
    fn o_implicito_e_as_utilizacoes_nao_entram_na_conta() {
        let mut implicito = filtro("implicit.stat_3166002380");
        implicito.tag = "implicit".to_string();
        let mut usos = uses_filter(10);
        usos.enabled = true;
        let mut stats = vec![usos, implicito, filtro("explicit.stat_1345835998")];
        assert!(check_mods(&mut stats, "Ritual Tablet"));
        assert_eq!(marcados(&stats), [USES_STAT, "explicit.stat_1345835998"]);
        assert_eq!((stats[0].min, stats[0].max), (Some(10.0), None));
    }

    #[test]
    fn as_utilizacoes_do_anuncio_e_da_linha() {
        let novo = serde_json::json!({ "implicitMods": [{ "description": "Adds [ContainsRitual|Ritual Altars] to a Map \n10 uses remaining" }] });
        let antigo = serde_json::json!({ "implicitMods": ["Adds Irradiated to a Map \n1 use remaining"] });
        assert_eq!(listing_uses(&novo), Some(10));
        assert_eq!(listing_uses(&antigo), Some(1));
        assert_eq!(listing_uses(&serde_json::json!({ "implicitMods": ["+25% to Fire Resistance"] })), None);
        assert_eq!(listing_uses(&serde_json::json!({})), None);
        assert!(is_uses_line("10 uses remaining"));
        assert!(is_uses_line("1 use remaining"));
        assert!(!is_uses_line("Adds Ritual Altars to a Map"));
        assert_eq!(stat_number("explicit.stat_1345835998"), "1345835998");
        assert_eq!(stat_number("explicit.stat_2954116742|62310"), "2954116742");
        assert_eq!(stat_number(USES_STAT), "");
    }
}
