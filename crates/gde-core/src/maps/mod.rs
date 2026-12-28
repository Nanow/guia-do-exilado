//! Mapas e waystones: rótulos, notas padrão e leitura do waystone copiado do jogo.
//!
//! Porte de `map-mods-pt.ts`, `map-parser.ts`, `map-info.service.ts` e `map-regex.ts`.

pub mod profiles;
pub mod tokens;

pub use tokens::build_map_tokens;

use std::sync::OnceLock;

use crate::data::{MapModDef, MapModType};

/// Quantas notas existem (0 a 4).
pub const RANK_COUNT: i64 = 5;
/// Quantas estrelas de interesse para o farm (0 a 2 na config; 3 posições na interface).
pub const STAR_COUNT: i64 = 3;

/// O nome de um modificador de mapa: o texto oficial nos dois idiomas e o rótulo curto da tela, que só usa palavras
/// dele (`assets/data/map-mods-nomes.tsv`).
///
/// **Não é texto de interface**: é termo do jogo, e segue o idioma do JOGO.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapModName {
    pub en: &'static str,
    /// Vazio quando o jogo de hoje não tem o texto (modificador antigo).
    pub pt: &'static str,
    pub label_en: &'static str,
    pub label_pt: &'static str,
}

const MAP_MOD_NAMES: &str = include_str!("../../../../assets/data/map-mods-nomes.tsv");

/// Os nomes de todos os modificadores e propriedades, pelo id. Linha sem tabulação é comentário.
pub fn map_mod_names() -> &'static HashMap<&'static str, MapModName> {
    static NAMES: OnceLock<HashMap<&'static str, MapModName>> = OnceLock::new();
    NAMES.get_or_init(|| {
        MAP_MOD_NAMES
            .lines()
            .filter_map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
                [id, en, pt, label_en, label_pt] => Some((id, MapModName { en, pt, label_en, label_pt })),
                _ => None,
            })
            .collect()
    })
}

/// Notas padrão: 0 neutro · 1 tranquilo · 2 atenção · 3 perigoso · 4 evitar. São só um ponto de
/// partida; cada jogador ajusta na página Mapas.
/// Notas que já vêm marcadas: mod desconhecido merece atenção, e Temporal Chains é para evitar.
pub const DEFAULT_RANKS: &[(&str, i64)] = &[("000", 3), ("048", 4)];

/// Mods que rolam nos waystones da versão atual (poe2db). Os demais vêm de versões antigas (via
/// Exile-UI) e ficam escondidos por padrão na página Mapas.
///
/// Conferido também no site de trade em 06/12/2026, na Runes of Aldur (0.5): numa amostra de 60 pedras-guia raras de
/// tier 15, apareceram todos estes e nenhum outro. O `013` ("Rare Monsters have # additional Modifier"), o `045`
/// ("Monsters fire # additional Projectiles") e o `046` ("Monsters have #% increased Area of Effect") saíram daqui: o
/// poe2db ainda os lista, mas nenhuma pedra-guia anunciada na liga os tinha (nem como profanado ou fraturado).
///
/// Os `301` a `317` são os modificadores abissais (profanados), que o PoE2DB lista à parte ("Desecrated Waystone Mods")
/// e o site de trade guarda no grupo `desecrated`. Entraram em 28/12/2026; nesse dia o site não tinha nenhuma
/// pedra-guia anunciada com eles, nem na liga nem na Standard.
pub const CURRENT_WAYSTONE_MODS: &[&str] = &[
    "026", "027", "028", "029", "030", "031", "032", "033", "034", "035", "036", "037", "038", "039", "040", "041",
    "042", "043", "044", "047", "048", "049", "050", "051", "052", "053", "054", "055", "056", "057", "058", "059",
    "301", "302", "303", "304", "305", "306", "307", "308", "309", "310", "311", "312", "313", "314", "315", "316", "317",
];

/// Propriedades do waystone tratadas como itens de interesse (estrela + valor mínimo).
pub const PROP_MODS: &[(&str, &str)] = &[
    ("p-rarity", "rarity"),
    ("p-quantity", "quantity"),
    ("p-pack", "pack"),
    ("p-monsterRarity", "monsterRarity"),
    ("p-waystones", "waystones"),
    ("p-effectiveness", "effectiveness"),
];

/// Propriedades que as pedras-guia de hoje não mostram mais: ficam só para os itens antigos e os perfis guardados, e
/// não entram na busca. Hoje é a "Item Quantity".
pub const LEGACY_PROPS: &[&str] = &["quantity"];

/// Nota que o modificador tem antes de o jogador mexer.
pub fn default_rank(id: &str) -> i64 {
    DEFAULT_RANKS
        .iter()
        .find(|(chave, _)| *chave == id)
        .map_or(0, |(_, nota)| *nota)
}

/// A lista completa de definições: primeiro as propriedades do waystone, depois os modificadores do
/// arquivo, cada um já marcado se é de versão antiga. Porte do `DataService.load`.
pub fn all_defs(from_file: Vec<MapModDef>) -> Vec<MapModDef> {
    let props = PROP_MODS.iter().map(|(id, chave)| MapModDef {
        id: (*id).to_string(),
        kind: MapModType::Props,
        patterns: Vec::new(),
        pt_patterns: Vec::new(),
        prop: Some((*chave).to_string()),
        legacy: LEGACY_PROPS.contains(chave),
    });
    let mods = from_file.into_iter().map(|mut def| {
        // O `000` é o "mods desconhecidos", que não é de versão nenhuma.
        def.legacy = def.id != "000" && !CURRENT_WAYSTONE_MODS.contains(&def.id.as_str());
        def
    });
    props.chain(mods).collect()
}

// ─────────────────────── leitura do waystone copiado ───────────────────────

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use serde::{Deserialize, Serialize};

use crate::config;
use crate::data::{AtlasMap, GameNames, GameView};
use crate::item::{ModKind, ModPart, ParsedItem};
use crate::regex_tools::SEARCH_LIMIT;

/// Caveiras na interface: 0 sem caveira, 1 = ☠ (atenção, nota 2), 2 = ☠☠ (perigoso, nota 3),
/// 3 = ☠☠☠ (evitar, nota 4). A nota 1 ("tranquilo") não ganha caveira.
pub fn skulls_of(rank: i64) -> i64 {
    if rank >= 2 {
        3.min(rank - 1)
    } else {
        0
    }
}

/// O caminho de volta: quantas caveiras valem que nota.
pub fn rank_of_skulls(skulls: i64) -> i64 {
    if skulls > 0 {
        skulls + 1
    } else {
        0
    }
}

/// Nota que o jogador deu ao modificador, ou a nota padrão.
pub fn rank(cfg: &config::MapInfo, id: &str) -> i64 {
    cfg.ranks.get(id).copied().unwrap_or_else(|| default_rank(id))
}

/// O jogador escondeu este modificador?
pub fn is_hidden(cfg: &config::MapInfo, id: &str) -> bool {
    cfg.hidden.get(id).copied().unwrap_or(false)
}

/// Interesse para o farm: 0 nenhum, 1 interessante, 2 desejável, 3 prioritário.
pub fn interest(cfg: &config::MapInfo, id: &str) -> i64 {
    cfg.interest.get(id).copied().unwrap_or(0)
}

/// Rótulo do modificador no idioma do **jogo**: o rótulo curto feito do texto oficial. Modificador antigo, que o jogo
/// de hoje não traduz, fica em inglês nos dois idiomas; id desconhecido volta como está.
pub fn mod_label(view: GameView<'_>, id: &str) -> String {
    let Some(name) = map_mod_names().get(id) else {
        return id.to_string();
    };
    if view.names == GameNames::Pt && !name.label_pt.is_empty() {
        name.label_pt.to_string()
    } else {
        name.label_en.to_string()
    }
}

/// O texto oficial do modificador no idioma do jogo, com `#` no lugar dos números. Modificador antigo sem português
/// fica com o inglês, que era o oficial dele; id desconhecido ou sem texto (o "desconhecidos") volta vazio.
pub fn mod_text(view: GameView<'_>, id: &str) -> String {
    let Some(name) = map_mod_names().get(id) else {
        return String::new();
    };
    if view.names == GameNames::Pt && !name.pt.is_empty() {
        name.pt.to_string()
    } else {
        name.en.to_string()
    }
}

/// Um modificador reconhecido no waystone.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapModHit {
    pub id: String,
    pub kind: MapModType,
    pub label: String,
    /// Os números do item, como apareceram.
    pub value: String,
    pub rank: i64,
    /// Interesse para o farm.
    pub interest: i64,
}

/// Uma linha do resumo (as propriedades que todo waystone tem).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapSummary {
    /// Chave do dicionário com o rótulo curto.
    ///
    /// No app em Electron este rótulo era texto fixo em português dentro do código; aqui ele passa pelo
    /// dicionário, como o resto da interface.
    pub label_key: &'static str,
    pub value: String,
    /// Rótulo da propriedade no item (`Item Rarity`).
    pub prop: String,
    /// A propriedade bate o mínimo que o jogador pediu.
    pub ok: bool,
}

/// O waystone lido.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapInfo {
    pub name: String,
    pub tier: Option<u32>,
    pub summary: Vec<MapSummary>,
    pub mods: Vec<MapModHit>,
    /// Linhas que o app não reconheceu.
    pub unknown: Vec<String>,
    pub corrupted: bool,
    /// Maior nota entre os modificadores: é ela que dá a cor da borda.
    pub danger: i64,
}

/// Propriedade do waystone → chave do rótulo curto.
const SUMMARY: &[(&str, &str)] = &[
    ("Item Quantity", "map.sum.quantity"),
    ("Item Rarity", "map.sum.rarity"),
    ("Monster Pack Size", "map.sum.pack"),
    ("Pack Size", "map.sum.pack"),
    ("Monster Rarity", "map.sum.monsterRarity"),
    ("Monster Effectiveness", "map.sum.effectiveness"),
    ("Waystone Drop Chance", "map.sum.waystones"),
    ("Revives Available", "map.sum.revives"),
];

static FAIXA_EM_PARENTESES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\((-?\d+(?:\.\d+)?)[-–](-?\d+(?:\.\d+)?)\)").expect("padrão fixo")
});
static NUMERO_COM_PORCENTO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?%?").expect("padrão fixo"));
static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));
static TIER_NO_NOME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Tier (\d+)").expect("padrão fixo"));

/// `21% increased Pack size` → `# increased pack size`.
pub fn normalize_mod_line(line: &str) -> String {
    let minusculo = line.to_lowercase();
    let sem_faixa = FAIXA_EM_PARENTESES.replace_all(&minusculo, "");
    let com_cerquilha = NUMERO_COM_PORCENTO.replace_all(&sem_faixa, "#");
    ESPACOS.replace_all(&com_cerquilha, " ").trim().to_string()
}

/// Os números da linha, fora das faixas.
fn numbers(line: &str) -> Vec<String> {
    let sem_faixa = FAIXA_EM_PARENTESES.replace_all(line, "");
    NUMERO_COM_PORCENTO
        .find_iter(&sem_faixa)
        .map(|achado| achado.as_str().to_string())
        .collect()
}

/// A linha normalizada casa com o padrão?
///
/// Padrão sem número casa por conteúdo (`increased pack size` dentro da linha); com número, tem de
/// ser igual.
fn line_matches(norm: &str, pattern: &str) -> bool {
    let padrao = normalize_mod_line(pattern);
    norm == padrao || (!padrao.contains('#') && norm.contains(&padrao))
}

/// A linha do modificador remontada em texto.
fn line_text(parts: &[ModPart]) -> String {
    parts.iter().map(ModPart::display).collect()
}

/// Lê um waystone já interpretado pelo [`crate::item`] e reconhece os modificadores de mapa.
///
/// `ranks` dá a nota de cada id, `hidden` diz quais o jogador escondeu e `label` o rótulo.
pub fn parse_map(
    item: &ParsedItem,
    defs: &[MapModDef],
    ranks: &dyn Fn(&str) -> i64,
    hidden: &dyn Fn(&str) -> bool,
    label: &dyn Fn(&str) -> String,
) -> MapInfo {
    let tier = item
        .property("Waystone Tier")
        .and_then(|valor| valor.trim().parse::<u32>().ok())
        .or_else(|| {
            let nome = if item.base.is_empty() {
                &item.name
            } else {
                &item.base
            };
            TIER_NO_NOME
                .captures(nome)
                .and_then(|achado| achado[1].parse().ok())
        });

    let summary: Vec<MapSummary> = item
        .properties
        .iter()
        .filter_map(|propriedade| {
            SUMMARY
                .iter()
                .find(|(rotulo, _)| *rotulo == propriedade.label)
                .map(|(_, chave)| MapSummary {
                    label_key: chave,
                    value: propriedade.value.clone(),
                    prop: propriedade.label.clone(),
                    ok: false,
                })
        })
        .collect();

    let mut info = MapInfo {
        name: item.name.clone(),
        tier,
        summary,
        mods: Vec::new(),
        unknown: Vec::new(),
        corrupted: item.corrupted,
        danger: 0,
    };

    // Mantém a ordem em que os modificadores aparecem, como o `Map` do app em Electron.
    let mut ordem: Vec<String> = Vec::new();
    let mut achados: HashMap<String, MapModHit> = HashMap::new();

    for modificador in &item.mods {
        if modificador.kind == ModKind::Implicit {
            continue;
        }
        let linhas: Vec<String> = modificador.lines.iter().map(|p| line_text(p)).collect();
        let normalizadas: Vec<String> = linhas.iter().map(|l| normalize_mod_line(l)).collect();
        let mut casou = false;
        for def in defs {
            for padrao in &def.patterns {
                // Padrão de várias linhas: todas as partes têm de aparecer no modificador.
                let posicoes: Vec<Option<usize>> = padrao
                    .iter()
                    .map(|parte| {
                        normalizadas
                            .iter()
                            .position(|norm| line_matches(norm, parte))
                    })
                    .collect();
                if posicoes.iter().any(Option::is_none) {
                    continue;
                }
                let valor = posicoes
                    .iter()
                    .flatten()
                    .filter_map(|posicao| numbers(&linhas[*posicao]).into_iter().next())
                    .collect::<Vec<_>>()
                    .join("/");
                if !hidden(&def.id) {
                    let anterior = achados.get(&def.id).map(|hit| hit.value.clone());
                    let juntos = match (&anterior, valor.is_empty()) {
                        (Some(antes), false) if !antes.is_empty() => format!("{antes} + {valor}"),
                        (_, false) => valor.clone(),
                        (Some(antes), true) => antes.clone(),
                        (None, true) => String::new(),
                    };
                    if !achados.contains_key(&def.id) {
                        ordem.push(def.id.clone());
                    }
                    achados.insert(
                        def.id.clone(),
                        MapModHit {
                            id: def.id.clone(),
                            kind: def.kind,
                            label: label(&def.id),
                            value: juntos,
                            rank: ranks(&def.id),
                            interest: 0,
                        },
                    );
                }
                casou = true;
                break;
            }
            if casou {
                break;
            }
        }
        if !casou && !linhas.is_empty() {
            info.unknown.push(linhas.join(" / "));
        }
    }

    info.mods = ordem
        .into_iter()
        .filter_map(|id| achados.remove(&id))
        .collect();
    // Nota mais alta primeiro; empate resolve pelo rótulo, sem considerar acento.
    info.mods.sort_by(|a, b| {
        b.rank.cmp(&a.rank).then_with(|| {
            crate::item::lang::strip_accents(&a.label).cmp(&crate::item::lang::strip_accents(&b.label))
        })
    });

    // Modificador desconhecido conta como perigo, se o jogador não escondeu o aviso.
    if !info.unknown.is_empty() && !hidden("000") {
        info.danger = info.danger.max(ranks("000"));
    }
    for modificador in &info.mods {
        info.danger = info.danger.max(modificador.rank);
    }
    info
}

/// É um waystone?
pub fn is_map(item: &ParsedItem) -> bool {
    let tem_waystone = |texto: &str| texto.to_lowercase().contains("waystone");
    tem_waystone(&item.item_class) || tem_waystone(&item.base)
}

/// O waystone lido com as notas, o interesse e os mínimos do jogador. Porte de `MapInfoService.parse`.
pub fn read_waystone(item: &ParsedItem, cfg: &config::MapInfo, view: GameView<'_>) -> MapInfo {
    let mut info = parse_map(
        item,
        &view.data.map_mods,
        &|id| rank(cfg, id),
        &|id| is_hidden(cfg, id),
        &|id| mod_label(view, id),
    );
    for modificador in &mut info.mods {
        modificador.interest = interest(cfg, &modificador.id);
    }

    // Propriedades com estrela (raridade, pack size…): batem o mínimo? As que batem entram no
    // overlay como modificador desejado.
    let mut extras: Vec<MapModHit> = Vec::new();
    for linha in &mut info.summary {
        let Some(busca) = PropSearch::of_label(&linha.prop) else {
            continue;
        };
        let id = format!("p-{}", busca.key);
        let estrela = interest(cfg, &id);
        let minimo: i64 = cfg.mins.get(busca.key).copied().unwrap_or(0);
        if estrela == 0 && minimo == 0 {
            continue;
        }
        let valor: i64 = linha
            .value
            .chars()
            .filter(|c| c.is_ascii_digit() || *c == '-')
            .collect::<String>()
            .parse()
            .unwrap_or(0);
        linha.ok = valor >= effective_min(minimo, cfg.round_mins);
        if estrela > 0 && linha.ok {
            extras.push(MapModHit {
                id: id.clone(),
                kind: MapModType::Props,
                label: mod_label(view, &id),
                value: linha.value.clone(),
                rank: 0,
                interest: estrela,
            });
        }
    }
    info.mods.extend(extras);
    info
}

// ─────────────────────── busca de waystone ───────────────────────

/// Uma propriedade do waystone que aceita valor mínimo na busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PropSearch {
    pub key: &'static str,
    /// Rótulo no item copiado.
    pub label: &'static str,
    /// Começo do termo da busca, com o jogo em inglês e em português. É curto de propósito: o `.*` chega até o
    /// número porque o jogo testa uma linha de cada vez.
    pub prefix: &'static str,
    pub pt_prefix: &'static str,
    /// O filtro de fim de jogo do site de trade (`map_filters`, em `/api/trade2/data/filters`). `None`: o site não
    /// tem (o "Item Quantity", que as pedras-guia de hoje não têm mais).
    pub trade: Option<&'static str>,
}

impl PropSearch {
    /// A propriedade pelo rótulo do item. O jogo de hoje escreve `Pack Size`; as cópias antigas e as traduzidas do
    /// português trazem `Monster Pack Size`.
    pub fn of_label(label: &str) -> Option<&'static Self> {
        let label = if label == "Pack Size" { "Monster Pack Size" } else { label };
        PROP_SEARCH.iter().find(|busca| busca.label == label)
    }

    fn of_key(key: &str) -> Option<&'static Self> {
        PROP_SEARCH.iter().find(|busca| busca.key == key)
    }

    const fn prefix_in(&self, names: GameNames) -> &'static str {
        match names {
            GameNames::En => self.prefix,
            GameNames::Pt => self.pt_prefix,
        }
    }
}

/// As propriedades que podem ter mínimo.
pub const PROP_SEARCH: &[PropSearch] = &[
    PropSearch {
        key: "rarity",
        label: "Item Rarity",
        prefix: "m rar.*",
        pt_prefix: "raridade de itens: .*",
        trade: Some("map_iir"),
    },
    PropSearch {
        key: "quantity",
        label: "Item Quantity",
        prefix: "tity: .*",
        pt_prefix: "quantidade de itens: .*",
        trade: None,
    },
    PropSearch {
        key: "pack",
        label: "Monster Pack Size",
        prefix: "k s.*",
        pt_prefix: "grupos de monstros: .*",
        trade: Some("map_packsize"),
    },
    PropSearch {
        key: "monsterRarity",
        label: "Monster Rarity",
        prefix: "r rar.*",
        pt_prefix: "raridade de monstros: .*",
        trade: Some("map_rare_monsters"),
    },
    PropSearch {
        key: "waystones",
        label: "Waystone Drop Chance",
        prefix: "p c.*",
        pt_prefix: "o de pedra-guia: .*",
        trade: Some("map_bonus"),
    },
    PropSearch {
        key: "effectiveness",
        label: "Monster Effectiveness",
        prefix: "r ef.*",
        pt_prefix: "efetividade dos? monstros?: .*",
        trade: Some("map_magic_monsters"),
    },
];

/// O mínimo que a busca usa de verdade, e o card do waystone compara com o mesmo número: de 1 a 199 e, com a "busca
/// mais curta" ligada, arredondado para a dezena de baixo (45 vira 40).
pub fn effective_min(n: i64, round: bool) -> i64 {
    let n = n.clamp(1, 199);
    if round && n >= 10 {
        n - n % 10
    } else {
        n
    }
}

/// `[a-b]`, ou só o algarismo quando os dois são o mesmo.
fn digits(from: i64, to: i64) -> String {
    if from == to {
        from.to_string()
    } else {
        format!("[{from}-{to}]")
    }
}

/// Expressão para inteiros maiores ou iguais a `n`, de 1 a 199: `25` → `(2[5-9]|[3-9].|\d..)`.
///
/// Feita para vir depois de um `.*` e antes do `%`: o primeiro caractere é sempre um algarismo, para o `+` do item
/// (`+25%`) não passar por um.
pub fn at_least_num(n: i64, round: bool) -> String {
    let n = effective_min(n, round);
    if n < 10 {
        return format!(r"({}|\d..?)", digits(n, 9));
    }
    let (dezena, unidade) = ((n % 100) / 10, n % 10);
    if n < 100 {
        let mut partes = vec![if unidade == 0 {
            format!("{}.", digits(dezena, 9))
        } else {
            format!("{dezena}{}", digits(unidade, 9))
        }];
        if unidade != 0 && dezena < 9 {
            partes.push(format!("{}.", digits(dezena + 1, 9)));
        }
        partes.push(r"\d..".to_owned());
        return format!("({})", partes.join("|"));
    }
    if n == 100 {
        return "[1-9]..".to_owned();
    }
    let cabeca = if unidade == 0 {
        format!("1{}.", digits(dezena, 9))
    } else if dezena < 9 {
        format!("1({dezena}{}|{}.)", digits(unidade, 9), digits(dezena + 1, 9))
    } else {
        format!("19{}", digits(unidade, 9))
    };
    format!("({cabeca}|[2-9]..)")
}

/// Termo de busca de uma propriedade com mínimo: `"m rar.*(5[3-9]|[6-9].|\d..)%"`.
pub fn min_term(key: &str, min: i64, names: GameNames) -> String {
    let Some(busca) = PropSearch::of_key(key) else {
        return String::new();
    };
    if min <= 0 {
        return String::new();
    }
    format!("\"{}{}%\"", busca.prefix_in(names), at_least_num(min, false))
}

/// Como combinar os modificadores desejados.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FindMode {
    /// Só os prioritários.
    Priority,
    /// Pelo menos um.
    #[default]
    Any,
    /// Todos.
    All,
}

/// O que entra na busca.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapSearchInput {
    /// Ids a evitar, do mais perigoso para o menos.
    pub avoid: Vec<String>,
    /// Ids desejados, do mais interessante para o menos.
    pub want: Vec<String>,
    pub find_mode: FindMode,
    /// Mínimo de cada propriedade.
    pub mins: HashMap<String, i64>,
    pub use_avoid: bool,
    pub use_find: bool,
    /// O idioma em que o jogo está: os termos dos mínimos saem nele.
    pub names: GameNames,
}

/// A busca pronta e o que não caiu nela.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MapSearch {
    /// Pronta para colar no jogo.
    pub text: String,
    pub avoid_used: Vec<String>,
    pub want_used: Vec<String>,
    /// Ids sem trecho único: não dá para procurá-los.
    pub no_token: Vec<String>,
    /// Ids que não couberam no limite do campo.
    pub cut: Vec<String>,
    pub mins_used: Vec<String>,
}

/// Junta as opções do "pelo menos um". Mínimos com o mesmo número dividem o número:
/// `m rar.*N%|r ef.*N%` vira `(m rar|r ef).*N%`.
fn join_any(parts: &[String]) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut por_numero: Vec<(&str, Vec<&str>)> = Vec::new();
    for parte in parts {
        match parte.split_once(".*") {
            Some((cabeca, numero))
                if !cabeca.is_empty() && !cabeca.contains(['|', '(', ')']) && numero.len() > 1 && numero.ends_with('%') =>
            {
                match por_numero.iter_mut().find(|(igual, _)| *igual == numero) {
                    Some((_, cabecas)) => cabecas.push(cabeca),
                    None => por_numero.push((numero, vec![cabeca])),
                }
            }
            _ => out.push(parte.clone()),
        }
    }
    for (numero, cabecas) in por_numero {
        out.push(match cabecas[..] {
            [uma] => format!("{uma}.*{numero}"),
            _ => format!("({}).*{numero}", cabecas.join("|")),
        });
    }
    out.join("|")
}

/// Monta a busca de waystones.
///
/// Os mínimos entram primeiro. Depois **o que o jogador procura reserva o seu espaço**, e só então entra o que ele
/// evita, até onde couber: numa lista longa de evitar, quem fica de fora são os mais leves (a lista vem do mais
/// perigoso para o menos), e não tudo o que ele procura.
pub fn build_map_search(input: &MapSearchInput, tokens: &HashMap<String, String>) -> MapSearch {
    let mut res = MapSearch::default();
    let mut terms: Vec<String> = Vec::new();
    // O campo do jogo conta como o `search_len`.
    let tamanho = |terms: &[String], extra: &[String]| -> usize {
        let juntos: Vec<&str> =
            terms.iter().chain(extra).map(String::as_str).filter(|termo| !termo.is_empty()).collect();
        crate::regex_tools::saved::search_len(&juntos.join(" "))
    };

    // Mínimos primeiro: são curtos e o jogador escolheu um a um.
    if input.use_find {
        for busca in PROP_SEARCH {
            let termo = min_term(busca.key, input.mins.get(busca.key).copied().unwrap_or(0), input.names);
            if termo.is_empty() {
                continue;
            }
            if tamanho(&terms, std::slice::from_ref(&termo)) > SEARCH_LIMIT {
                continue;
            }
            terms.push(termo);
            res.mins_used.push(busca.key.to_string());
        }
    }

    // Encontrar: `a|b` (pelo menos um) ou `"a" "b"` (todos).
    let termos_de = |partes: &[String]| -> Vec<String> {
        if input.find_mode == FindMode::All {
            partes.iter().map(|parte| format!("\"{parte}\"")).collect()
        } else if partes.is_empty() {
            Vec::new()
        } else {
            vec![format!("\"{}\"", join_any(partes))]
        }
    };
    let mut procurar: Vec<String> = Vec::new();
    let (mut sem_trecho, mut cortados) = (Vec::new(), Vec::new());
    if input.use_find {
        let mut partes: Vec<String> = Vec::new();
        for id in &input.want {
            let Some(trecho) = tokens.get(id) else {
                sem_trecho.push(id.clone());
                continue;
            };
            let mut tentativa = partes.clone();
            tentativa.push(trecho.clone());
            if tamanho(&terms, &termos_de(&tentativa)) > SEARCH_LIMIT {
                cortados.push(id.clone());
                continue;
            }
            partes.push(trecho.clone());
            res.want_used.push(id.clone());
        }
        procurar = termos_de(&partes);
    }

    // Evitar: um termo só, `!a|b|c`, no espaço que sobrou.
    if input.use_avoid {
        let mut partes: Vec<String> = Vec::new();
        for id in &input.avoid {
            let Some(trecho) = tokens.get(id) else {
                res.no_token.push(id.clone());
                continue;
            };
            let mut tentativa = partes.clone();
            tentativa.push(trecho.clone());
            let mut extra = vec![format!("\"!{}\"", tentativa.join("|"))];
            extra.extend(procurar.iter().cloned());
            if tamanho(&terms, &extra) > SEARCH_LIMIT {
                res.cut.push(id.clone());
                continue;
            }
            partes.push(trecho.clone());
            res.avoid_used.push(id.clone());
        }
        if !partes.is_empty() {
            terms.push(format!("\"!{}\"", partes.join("|")));
        }
    }
    terms.extend(procurar);
    // Na lista de avisos, o que se evita vem antes: é o que mais importa não perder de vista.
    res.no_token.extend(sem_trecho);
    res.cut.extend(cortados);

    res.text = terms.join(" ");
    res
}

/// Os trechos de busca mais as propriedades com estrela, que viram "valor maior ou igual ao mínimo".
///
/// Sem mínimo, qualquer valor positivo serve. `base` tem de ser a do mesmo idioma (`names`).
pub fn search_tokens(
    base: &HashMap<String, String>,
    cfg: &config::MapInfo,
    names: GameNames,
) -> HashMap<String, String> {
    let mut tokens = base.clone();
    for (id, chave) in PROP_MODS {
        let Some(busca) = PropSearch::of_key(chave) else {
            continue;
        };
        let minimo = cfg.mins.get(*chave).copied().unwrap_or(0).max(1);
        tokens.insert(
            (*id).to_string(),
            format!("{}{}%", busca.prefix_in(names), at_least_num(minimo, cfg.round_mins)),
        );
    }
    tokens
}

/// Sim, não ou tanto faz: os filtros do site de trade que só têm esses três estados.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Flag {
    #[default]
    Any,
    Yes,
    No,
}

lenient_enum!(Flag, [("any", Flag::Any), ("yes", Flag::Yes), ("no", Flag::No)]);

impl Flag {
    pub const ALL: [Self; 3] = [Self::Any, Self::Yes, Self::No];

    /// A opção do filtro no site. `None`: tanto faz, o filtro não vai.
    const fn option(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Yes => Some("true"),
            Self::No => Some("false"),
        }
    }
}

/// A raridade da pedra-guia no site de trade.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum WaystoneRarity {
    #[default]
    Any,
    Normal,
    Magic,
    Rare,
}

lenient_enum!(WaystoneRarity, [
    ("any", WaystoneRarity::Any),
    ("normal", WaystoneRarity::Normal),
    ("magic", WaystoneRarity::Magic),
    ("rare", WaystoneRarity::Rare),
]);

impl WaystoneRarity {
    pub const ALL: [Self; 4] = [Self::Any, Self::Normal, Self::Magic, Self::Rare];

    const fn option(self) -> Option<&'static str> {
        match self {
            Self::Any => None,
            Self::Normal => Some("normal"),
            Self::Magic => Some("magic"),
            Self::Rare => Some("rare"),
        }
    }
}

/// A moeda do preço no site de trade (o `option` do filtro `price`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PriceCoin {
    #[default]
    Exalted,
    Chaos,
    Divine,
}

lenient_enum!(PriceCoin, [("exalted", PriceCoin::Exalted), ("chaos", PriceCoin::Chaos), ("divine", PriceCoin::Divine)]);

impl PriceCoin {
    pub const ALL: [Self; 3] = [Self::Exalted, Self::Chaos, Self::Divine];

    pub const fn option(self) -> &'static str {
        match self {
            Self::Exalted => "exalted",
            Self::Chaos => "chaos",
            Self::Divine => "divine",
        }
    }
}

/// O menor e o maior tier de pedra-guia.
pub const TIER_MIN: i64 = 1;
pub const TIER_MAX: i64 = 16;

/// "Players in Area are #% Delirious": o encantamento que a Destilação deixa na pedra-guia (`/api/trade2/data/stats`,
/// grupo `enchant`, conferido em 28/12/2026).
pub const DELIRIOUS_STAT: &str = "enchant.stat_1715784068";

/// Os filtros que só a busca do site de trade tem: a regex do baú não sabe de tier, raridade nem preço.
///
/// Conferidos em `/api/trade2/data/filters` em 28/12/2026: `map_tier`, `rarity`, `corrupted`, `sanctified` e `price`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SiteFilters {
    pub tier_min: i64,
    pub tier_max: i64,
    pub rarity: WaystoneRarity,
    pub corrupted: Flag,
    pub delirious: Flag,
    pub sanctified: Flag,
    /// Zero: sem limite.
    pub price_min: i64,
    pub price_max: i64,
    pub coin: PriceCoin,
}

impl Default for SiteFilters {
    fn default() -> Self {
        Self {
            tier_min: TIER_MIN,
            tier_max: TIER_MAX,
            rarity: WaystoneRarity::Any,
            corrupted: Flag::Any,
            delirious: Flag::Any,
            sanctified: Flag::Any,
            price_min: 0,
            price_max: 0,
            coin: PriceCoin::Exalted,
        }
    }
}

impl SiteFilters {
    /// Valor estranho no arquivo cai no mais próximo que faz sentido; o tier mínimo nunca passa do máximo. O preço
    /// fica como foi digitado (quem escreve "50" passa pelo "5"): o máximo menor que o mínimo só não vai ao site
    /// ([`Self::price_cap`]).
    pub fn sane(self) -> Self {
        let tier_min = self.tier_min.clamp(TIER_MIN, TIER_MAX);
        Self {
            tier_min,
            tier_max: self.tier_max.clamp(tier_min, TIER_MAX),
            price_min: self.price_min.clamp(0, MAX_PRICE),
            price_max: self.price_max.clamp(0, MAX_PRICE),
            ..self
        }
    }

    /// O preço máximo que vai ao site: zero quando não há, ou quando ele é menor que o mínimo.
    pub fn price_cap(self) -> i64 {
        if self.price_max >= self.price_min { self.price_max } else { 0 }
    }

    /// Algum filtro ligado? A moeda sozinha não conta: sem preço, ela não vai ao site.
    pub fn any(self) -> bool {
        self != Self { coin: self.coin, ..Self::default() }
    }

    /// Quantos filtros estão ligados, para a tela resumir.
    pub fn count(self) -> usize {
        usize::from(self.tier_min > TIER_MIN || self.tier_max < TIER_MAX)
            + usize::from(self.rarity != WaystoneRarity::Any)
            + [self.corrupted, self.delirious, self.sanctified].iter().filter(|flag| **flag != Flag::Any).count()
            + usize::from(self.price_min > 0 || self.price_max > 0)
    }
}

/// O maior preço que o campo aceita.
pub const MAX_PRICE: i64 = 99_999;

/// As opções da busca de waystones: dois critérios independentes, e os filtros que só o site tem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SearchOptions {
    /// Excluir os perigosos, a partir de quantas caveiras.
    pub avoid: bool,
    pub avoid_skulls: i64,
    /// Procurar os interessantes, a partir de quantas estrelas.
    pub find: bool,
    pub min_stars: i64,
    /// Todos os procurados, e não pelo menos um.
    pub all: bool,
    pub site: SiteFilters,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self { avoid: true, avoid_skulls: 3, find: true, min_stars: 1, all: false, site: SiteFilters::default() }
    }
}

impl SearchOptions {
    /// Valor estranho no arquivo cai no mais próximo que a tela sabe mostrar.
    pub fn sane(self) -> Self {
        Self {
            avoid_skulls: self.avoid_skulls.clamp(1, 3),
            min_stars: self.min_stars.clamp(1, 3),
            site: self.site.sane(),
            ..self
        }
    }
}

/// Monta a busca a partir das notas e do interesse do jogador.
///
/// `base` são os trechos de [`build_map_tokens`] no idioma `names`, que não mudam: quem chama os guarda
/// ([`crate::GameData::map_tokens`]). Mods de versões antigas ficam de fora: economizam os 250 caracteres.
pub fn search_by(
    defs: &[MapModDef],
    base: &HashMap<String, String>,
    cfg: &config::MapInfo,
    options: SearchOptions,
    names: GameNames,
) -> MapSearch {
    let SearchOptions { avoid, find, all, .. } = options;
    let (a_evitar, desejados) = chosen(defs, cfg, options);
    build_map_search(
        &MapSearchInput {
            avoid: a_evitar.into_iter().map(|def| def.id.clone()).collect(),
            want: desejados.into_iter().map(|def| def.id.clone()).collect(),
            find_mode: if all { FindMode::All } else { FindMode::Any },
            mins: HashMap::new(),
            use_avoid: avoid,
            use_find: find,
            names,
        },
        &search_tokens(base, cfg, names),
    )
}

/// A busca do baú no idioma em que o jogo está: o atalho de [`search_by`] para quem tem os dados à mão.
pub fn search_for(view: GameView<'_>, cfg: &config::MapInfo, options: SearchOptions) -> MapSearch {
    search_by(&view.data.map_mods, view.data.map_tokens(view.names), cfg, options, view.names)
}

/// O que entra na busca, nas duas formas (a regex e a do site de trade): os modificadores a evitar, do mais perigoso
/// para o menos, e os procurados, do mais interessante para o menos. Mods de versões antigas e o "desconhecidos"
/// ficam de fora. É uma função só para as duas buscas escolherem sempre a mesma coisa.
fn chosen<'d>(
    defs: &'d [MapModDef],
    cfg: &config::MapInfo,
    options: SearchOptions,
) -> (Vec<&'d MapModDef>, Vec<&'d MapModDef>) {
    let atuais: Vec<&MapModDef> = defs
        .iter()
        .filter(|def| def.id != "000" && !def.legacy)
        .collect();

    let nota_minima = rank_of_skulls(options.avoid_skulls.max(1));
    let mut a_evitar: Vec<&MapModDef> = atuais
        .iter()
        .filter(|def| def.prop.is_none() && rank(cfg, &def.id) >= nota_minima)
        .copied()
        .collect();
    a_evitar.sort_by_key(|def| std::cmp::Reverse(rank(cfg, &def.id)));

    let mut desejados: Vec<&MapModDef> = atuais
        .iter()
        .filter(|def| interest(cfg, &def.id) >= options.min_stars.max(1))
        .copied()
        .collect();
    desejados.sort_by_key(|def| std::cmp::Reverse(interest(cfg, &def.id)));
    (a_evitar, desejados)
}

// ─────────────────────── a mesma busca, no site de trade ───────────────────────

/// O filtro do site de trade de cada modificador das pedras-guia de hoje: `/api/trade2/data/stats`, grupo `explicit`,
/// conferido em 03/12/2026. São os ids de stat do jogo, que não mudam de uma liga para outra. Modificador de duas
/// linhas (031, 039) leva o filtro da primeira: as duas vêm sempre juntas. O 057 ("less Cooldown Recovery Rate") é o
/// "more Cooldown Recovery Rate" do site, com valor negativo. Em 06/12/2026, na Runes of Aldur (0.5), cada um destes
/// apareceu com o mesmo id e o mesmo texto nos anúncios de pedras-guia (os `hash` dos `explicitMods`).
///
/// Os abissais (`301` a `317`) ficam no grupo `desecrated`, casados pelo texto em 28/12/2026. Também levam o filtro da
/// primeira linha, que nenhum outro modificador tem (a última do `304` é a do `302`, e por isso não serve). O `310`
/// ("always have Rewards") é o "twice as likely to have Rewards" do site, e o `314` ("less Movement and Skill Speed"),
/// o "more" com valor negativo.
pub const TRADE_STATS: &[(&str, &str)] = &[
    ("026", "explicit.stat_92381065"),
    ("027", "explicit.stat_211727"),
    ("028", "explicit.stat_512071314"),
    ("029", "explicit.stat_1890519597"),
    ("030", "explicit.stat_3909654181"),
    ("031", "explicit.stat_2753083623"),
    ("032", "explicit.stat_95249895"),
    ("033", "explicit.stat_1054098949"),
    ("034", "explicit.stat_2539290279"),
    ("035", "explicit.stat_2570249991"),
    ("036", "explicit.stat_2887760183"),
    ("037", "explicit.stat_95221307"),
    ("038", "explicit.stat_2506820610"),
    ("039", "explicit.stat_1994551050"),
    ("040", "explicit.stat_1879340377"),
    ("041", "explicit.stat_1588049749"),
    ("042", "explicit.stat_2200661314"),
    ("043", "explicit.stat_115425161"),
    ("044", "explicit.stat_3877264671"),
    ("047", "explicit.stat_2029171424"),
    ("048", "explicit.stat_1629357380"),
    ("049", "explicit.stat_554690751"),
    ("050", "explicit.stat_133340941"),
    ("051", "explicit.stat_349586058"),
    ("052", "explicit.stat_3477720557"),
    ("053", "explicit.stat_1898978455"),
    ("054", "explicit.stat_3376488707"),
    ("055", "explicit.stat_2549889921"),
    ("056", "explicit.stat_4181072906"),
    ("057", "explicit.stat_941368244"),
    ("058", "explicit.stat_337935900"),
    ("059", "explicit.stat_3796523155"),
    ("301", "desecrated.stat_2975078312"),
    ("302", "desecrated.stat_3490187949"),
    ("303", "desecrated.stat_944630113"),
    ("304", "desecrated.stat_243380454"),
    ("305", "desecrated.stat_2399592398"),
    ("306", "desecrated.stat_1827854662"),
    ("307", "desecrated.stat_4157613372"),
    ("308", "desecrated.stat_2278777540"),
    ("309", "desecrated.stat_360553763"),
    ("310", "desecrated.stat_4256531808"),
    ("311", "desecrated.stat_1168851547"),
    ("312", "desecrated.stat_1266185101"),
    ("313", "desecrated.stat_2408625104"),
    ("314", "desecrated.stat_4274247770"),
    ("315", "desecrated.stat_1751584857"),
    ("316", "desecrated.stat_436406826"),
    ("317", "desecrated.stat_3190283174"),
];

/// A categoria das pedras-guia no site (`type_filters` → `category`).
pub const TRADE_CATEGORY: &str = "map.waystone";

/// O filtro do site de um modificador. `None`: modificador antigo, ou sem filtro no site.
pub fn trade_stat(id: &str) -> Option<&'static str> {
    TRADE_STATS.iter().find(|(mod_id, _)| *mod_id == id).map(|(_, stat)| *stat)
}

/// O filtro de fim de jogo de uma propriedade da pedra-guia (`p-rarity` → `map_iir`), e a chave dela nos mínimos.
fn prop_trade(id: &str) -> Option<(&'static str, &'static str)> {
    let (_, key) = PROP_MODS.iter().find(|(prop_id, _)| *prop_id == id)?;
    let busca = PropSearch::of_key(key)?;
    Some((busca.key, busca.trade?))
}

/// A busca de pedras-guia no site de trade: a mesma da regex ([`search_by`]), no formato do site.
///
/// Evitar vira o grupo "Não"; procurar, o grupo "Contagem" com mínimo 1 (pelo menos um) ou o "E" (todos); as
/// propriedades com estrela viram filtros de fim de jogo com o mínimo do jogador. O que não fica igual sai nas listas
/// [`MapTrade::required`] e [`MapTrade::left_out`], para a tela avisar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapTrade {
    /// Corpo do `POST /api/trade2/search/poe2/<liga>`. `Null` quando não há o que buscar.
    pub query: serde_json::Value,
    /// No grupo "Não": nenhum deles.
    pub avoided: Vec<String>,
    /// Os modificadores procurados.
    pub wanted: Vec<String>,
    /// As propriedades com estrela que vão ao site, e o mínimo de cada uma (sem mínimo na config: 1, qualquer valor
    /// acima de zero).
    pub mins: Vec<(String, i64)>,
    /// Propriedades que na regex eram uma das opções do "pelo menos um", só com outras propriedades, e no site viram
    /// obrigatórias: o site não junta "ou" entre duas propriedades.
    pub required: Vec<String>,
    /// Propriedades que na regex eram uma das opções do "pelo menos um", junto de modificadores, e ficam de fora do
    /// site, com o mínimo que teriam: o site não junta "ou" entre modificador e propriedade, e exigir a propriedade
    /// esconderia as pedras-guia que têm só o modificador, que a regex marca. De fora, o site só perde as que têm só
    /// a propriedade.
    pub or_out: Vec<(String, i64)>,
    /// Sem filtro no site: ficam de fora.
    pub left_out: Vec<String>,
    /// Todos os procurados, e não pelo menos um.
    pub all: bool,
    /// Os filtros que só o site tem.
    pub site: SiteFilters,
}

impl MapTrade {
    /// Nada para buscar: sem isso, o site devolveria todas as pedras-guia.
    pub fn is_empty(&self) -> bool {
        self.avoided.is_empty() && self.wanted.is_empty() && self.mins.is_empty() && !self.site.any()
    }
}

/// Monta a busca do site com as mesmas notas, estrelas, mínimos e opções da regex. `listing` é o tipo de anúncio dos
/// ajustes da checagem de preço. A liga não entra aqui: ela vai no endereço do pedido.
pub fn trade_search_by(
    defs: &[MapModDef],
    cfg: &config::MapInfo,
    options: SearchOptions,
    listing: config::Listing,
) -> MapTrade {
    let (a_evitar, desejados) = chosen(defs, cfg, options);
    let mut out = MapTrade { all: options.all, site: options.site.sane(), ..MapTrade::default() };
    if options.avoid {
        for def in a_evitar {
            let lista = if trade_stat(&def.id).is_some() { &mut out.avoided } else { &mut out.left_out };
            lista.push(def.id.clone());
        }
    }
    if options.find {
        for def in desejados {
            if def.prop.is_some() {
                match prop_trade(&def.id) {
                    Some((key, _)) => {
                        // O mesmo mínimo da regex: com a busca mais curta, arredondado para baixo.
                        let minimo = effective_min(cfg.mins.get(key).copied().unwrap_or(0), cfg.round_mins);
                        out.mins.push((def.id.clone(), minimo));
                    }
                    None => out.left_out.push(def.id.clone()),
                }
            } else if trade_stat(&def.id).is_some() {
                out.wanted.push(def.id.clone());
            } else {
                out.left_out.push(def.id.clone());
            }
        }
        if !options.all && out.wanted.len() + out.mins.len() > 1 {
            if out.wanted.is_empty() {
                out.required = out.mins.iter().map(|(id, _)| id.clone()).collect();
            } else {
                out.or_out = std::mem::take(&mut out.mins);
            }
        }
    }
    if !out.is_empty() {
        out.query = trade_query(&out, listing);
    }
    out
}

/// O corpo do pedido, do jeito que o site monta: o grupo "E" sempre existe (vazio, se não for "todos").
fn trade_query(trade: &MapTrade, listing: config::Listing) -> serde_json::Value {
    use serde_json::{json, Map, Value};
    let filtro = |id: &String| json!({ "id": trade_stat(id), "disabled": false });
    let delirio = || json!({ "id": DELIRIOUS_STAT, "disabled": false });
    let site = trade.site;
    let procurados: Vec<Value> = trade.wanted.iter().map(filtro).collect();
    let mut exigidos = if trade.all { procurados.clone() } else { Vec::new() };
    if site.delirious == Flag::Yes {
        exigidos.push(delirio());
    }
    let mut stats = vec![json!({ "type": "and", "filters": exigidos })];
    let mut proibidos: Vec<Value> = trade.avoided.iter().map(filtro).collect();
    if site.delirious == Flag::No {
        proibidos.push(delirio());
    }
    if !proibidos.is_empty() {
        stats.push(json!({ "type": "not", "filters": proibidos }));
    }
    if !trade.all && !procurados.is_empty() {
        stats.push(json!({ "type": "count", "value": { "min": 1 }, "filters": procurados }));
    }

    let mut filters = Map::new();
    let mut tipo = Map::new();
    tipo.insert("category".into(), json!({ "option": TRADE_CATEGORY }));
    if let Some(raridade) = site.rarity.option() {
        tipo.insert("rarity".into(), json!({ "option": raridade }));
    }
    filters.insert("type_filters".into(), json!({ "filters": tipo }));

    let mut do_mapa: Map<String, Value> = trade
        .mins
        .iter()
        .filter_map(|(id, minimo)| prop_trade(id).map(|(_, chave)| (chave.to_owned(), json!({ "min": minimo }))))
        .collect();
    let mut tier = Map::new();
    if site.tier_min > TIER_MIN {
        tier.insert("min".into(), json!(site.tier_min));
    }
    if site.tier_max < TIER_MAX {
        tier.insert("max".into(), json!(site.tier_max));
    }
    if !tier.is_empty() {
        do_mapa.insert("map_tier".into(), Value::Object(tier));
    }
    if !do_mapa.is_empty() {
        // O site aplica os mínimos mesmo sem o `disabled`, mas a página desenha o grupo desligado, e uma nova busca
        // feita lá os perderia (conferido em 04/12/2026).
        filters.insert("map_filters".into(), json!({ "disabled": false, "filters": do_mapa }));
    }

    let outros: Map<String, Value> = [("corrupted", site.corrupted), ("sanctified", site.sanctified)]
        .into_iter()
        .filter_map(|(chave, estado)| estado.option().map(|opcao| (chave.to_owned(), json!({ "option": opcao }))))
        .collect();
    if !outros.is_empty() {
        filters.insert("misc_filters".into(), json!({ "disabled": false, "filters": outros }));
    }

    if site.price_min > 0 || site.price_cap() > 0 {
        let mut preco = Map::new();
        preco.insert("option".into(), json!(site.coin.option()));
        if site.price_min > 0 {
            preco.insert("min".into(), json!(site.price_min));
        }
        if site.price_cap() > 0 {
            preco.insert("max".into(), json!(site.price_cap()));
        }
        filters.insert("trade_filters".into(), json!({ "disabled": false, "filters": { "price": preco } }));
    }

    json!({
        "query": { "status": { "option": listing.option() }, "stats": stats, "filters": filters },
        "sort": { "price": "asc" },
    })
}

// ─────────────────────── modelos de farm ───────────────────────

/// Um modelo de perfil de farm: o que marcar com estrela.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FarmPreset {
    pub id: &'static str,
    /// Pares id do modificador → estrelas.
    pub interest: &'static [(&'static str, i64)],
    pub mins: &'static [(&'static str, i64)],
}

/// Os modelos prontos. Os nomes vêm do dicionário (`map.preset.<id>`).
pub const FARM_PRESETS: &[FarmPreset] = &[
    FarmPreset {
        id: "currency",
        // Até 28/12/2026 levava a "Item Quantity" com três estrelas, que as pedras-guia de hoje não têm mais.
        interest: &[("p-rarity", 3), ("p-monsterRarity", 2), ("p-pack", 2)],
        mins: &[],
    },
    FarmPreset {
        id: "sustain",
        interest: &[("p-waystones", 3), ("p-pack", 2)],
        mins: &[],
    },
    FarmPreset {
        id: "rares",
        // Até 06/12/2026 levava também o 013 ("Rare Monsters have # additional Modifier"), que não rola mais na 0.5.
        interest: &[("p-monsterRarity", 3), ("p-pack", 2)],
        mins: &[],
    },
    FarmPreset {
        id: "custom",
        interest: &[],
        mins: &[],
    },
];

/// Qual modelo o perfil de farm atual segue, ou `custom` se foi mexido. Estrela em propriedade antiga (a "Item
/// Quantity" que o perfil de fábrica traz) não conta: ela não entra em busca nenhuma.
pub fn farm_preset_id(cfg: &config::MapInfo) -> &'static str {
    let antiga = |id: &str| PROP_MODS.iter().any(|(prop, chave)| *prop == id && LEGACY_PROPS.contains(chave));
    let marcados: Vec<(&str, i64)> = cfg
        .interest
        .iter()
        .filter(|(id, estrelas)| **estrelas > 0 && !antiga(id))
        .map(|(id, estrelas)| (id.as_str(), *estrelas))
        .collect();
    for modelo in FARM_PRESETS {
        if modelo.id == "custom" {
            continue;
        }
        if modelo.interest.len() == marcados.len()
            && modelo.interest.iter().all(|(id, estrelas)| {
                marcados
                    .iter()
                    .any(|(marcado, valor)| marcado == id && valor == estrelas)
            })
        {
            return modelo.id;
        }
    }
    "custom"
}

// ─────────────────────── registro das passadas ───────────────────────

/// Uma passada por um mapa do atlas.
///
/// Os nomes dos campos são os do app em Electron, que guarda isto no `localStorage`. O porte não tem
/// `localStorage`; **onde** o arquivo fica é decisão da tela, e por isso o tipo só carrega
/// o dado.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MapRun {
    pub map_id: String,
    pub seed: Option<String>,
    /// Nível da área, como o log informou.
    pub level: i64,
    /// Quando começou, em milissegundos.
    pub at: i64,
    /// Segundos dentro do mapa, somando as idas e voltas da mesma instância.
    pub secs: i64,
    pub deaths: u32,
}

/// Quantas passadas ficam guardadas.
const MAX_RUNS: usize = 2000;

/// Nome de chefe para mostrar: `beira + ignagduk` → `Beira + Ignagduk`; `blackjaw2` → `Blackjaw`.
pub fn boss_label(boss: &str) -> String {
    if boss.is_empty() {
        return String::new();
    }
    // O número no fim é variante do mesmo chefe.
    let sem_numero = boss.trim_end_matches(|c: char| c.is_ascii_digit());
    sem_numero
        .split(' ')
        .map(|palavra| {
            if matches!(palavra, "+" | "of" | "the") {
                palavra.to_string()
            } else {
                let mut letras = palavra.chars();
                match letras.next() {
                    Some(primeira) => {
                        primeira.to_uppercase().collect::<String>() + letras.as_str()
                    }
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// `mapaugury` → `augury`. A variante só do chefe (`_noboss`) conta como o mesmo mapa. `None`
/// quando a área não é mapa do atlas.
pub fn map_key(area_id: &str) -> Option<String> {
    let id = area_id.to_lowercase();
    if !id.starts_with("map") || id.starts_with("maphideout") {
        return None;
    }
    Some(id[3..].trim_end_matches("_noboss").to_string())
}

/// Estatísticas de um mapa.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MapStats {
    pub runs: usize,
    pub avg_secs: i64,
    pub best_secs: i64,
    /// Quantas passadas tiveram pelo menos uma morte.
    pub death_runs: usize,
    pub deaths: u32,
}

/// Tempo e mortes em cada mapa do atlas, tudo a partir do `Client.txt`.
///
/// Porte de `map-tracker.service.ts`. Não lê a tela nem o jogo: só o texto que o próprio jogo grava.
/// O relógio entra como parâmetro.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapTracker {
    pub runs: Vec<MapRun>,
    /// Mapa em que o jogador está agora.
    pub current: Option<AtlasMap>,
    /// A passada aberta: posição na lista e desde quando o jogador está dentro.
    open: Option<(usize, i64)>,
}

impl MapTracker {
    /// Começa das passadas guardadas.
    pub fn from_runs(runs: Vec<MapRun>) -> Self {
        Self {
            runs,
            current: None,
            open: None,
        }
    }

    /// As passadas que vão para o arquivo (as mais recentes).
    pub fn to_save(&self) -> &[MapRun] {
        let comeco = self.runs.len().saturating_sub(MAX_RUNS);
        &self.runs[comeco..]
    }

    /// O personagem entrou numa área.
    pub fn on_area(
        &mut self,
        area_id: &str,
        level: i64,
        seed: Option<&str>,
        now: i64,
        maps: &[AtlasMap],
    ) {
        self.close_open(now);
        let mapa = map_key(area_id)
            .and_then(|chave| maps.iter().find(|mapa| mapa.id == chave))
            .cloned();
        self.current = mapa.clone();
        let Some(mapa) = mapa else { return };

        // Voltou à mesma instância (portal): continua a passada anterior.
        if let Some(ultima) = self.runs.len().checked_sub(1) {
            let passada = &self.runs[ultima];
            if seed.is_some() && passada.seed.as_deref() == seed && passada.map_id == mapa.id {
                self.open = Some((ultima, now));
                return;
            }
        }
        self.runs.push(MapRun {
            map_id: mapa.id,
            seed: seed.map(str::to_string),
            level,
            at: now,
            secs: 0,
            deaths: 0,
        });
        self.open = Some((self.runs.len() - 1, now));
    }

    /// Onde o personagem já estava quando o app abriu. É o mapa de agora, mas não uma passada: o log não diz há
    /// quanto tempo ele está lá dentro.
    pub fn already_in(&mut self, area_id: &str, maps: &[AtlasMap]) {
        self.current =
            map_key(area_id).and_then(|chave| maps.iter().find(|mapa| mapa.id == chave)).cloned();
    }

    /// O personagem saiu do jogo: a passada aberta acaba agora, e ele não está em mapa nenhum.
    pub fn left(&mut self, now: i64) {
        self.close_open(now);
        self.current = None;
    }

    /// Fecha a passada aberta, somando o tempo que o jogador ficou dentro.
    pub fn close_open(&mut self, now: i64) {
        let Some((posicao, desde)) = self.open.take() else {
            return;
        };
        let Some(passada) = self.runs.get_mut(posicao) else {
            return;
        };
        // Arredonda como o app em Electron, para o total não escorregar a cada portal.
        let somar = ((now - desde) as f64 / 1000.0).round() as i64;
        passada.secs += somar;
    }

    /// O personagem morreu dentro do mapa.
    pub fn on_death(&mut self) {
        let Some((posicao, _)) = self.open else { return };
        if let Some(passada) = self.runs.get_mut(posicao) {
            passada.deaths += 1;
        }
    }

    /// Estatísticas de um mapa, só das passadas com nível de área a partir de `min_level`.
    pub fn stats_of(&self, map_id: &str, min_level: i64) -> MapStats {
        let passadas: Vec<&MapRun> = self
            .runs
            .iter()
            .filter(|passada| {
                passada.map_id == map_id && passada.level >= min_level && passada.secs > 0
            })
            .collect();
        if passadas.is_empty() {
            return MapStats::default();
        }
        let total: i64 = passadas.iter().map(|passada| passada.secs).sum();
        MapStats {
            runs: passadas.len(),
            avg_secs: ((total as f64) / (passadas.len() as f64)).round() as i64,
            best_secs: passadas
                .iter()
                .map(|passada| passada.secs)
                .min()
                .unwrap_or(0),
            death_runs: passadas
                .iter()
                .filter(|passada| passada.deaths > 0)
                .count(),
            deaths: passadas.iter().map(|passada| passada.deaths).sum(),
        }
    }

    /// Joga o histórico fora.
    pub fn clear(&mut self) {
        self.runs.clear();
        self.open = None;
    }
}

// ─────────────────────────────── testes ───────────────────────────────

#[cfg(test)]
mod testes {
    use super::*;

    fn opcoes(avoid: bool, avoid_skulls: i64, find: bool, min_stars: i64, all: bool) -> SearchOptions {
        SearchOptions { avoid, avoid_skulls, find, min_stars, all, site: SiteFilters::default() }
    }
    use crate::data::{GameData, UiLang};
    use crate::item::parse_item;

    /// Um waystone copiado com Ctrl+Alt+C, com dois modificadores que existem no `map-mods.json` e
    /// um que o app não conhece.
    const WAYSTONE: &str = "\
Item Class: Waystones
Rarity: Rare
Waystone of Dread
Waystone (Tier 10)
--------
Waystone Tier: 10
Item Quantity: +25% (augmented)
Item Rarity: +40% (augmented)
Monster Pack Size: +12% (augmented)
--------
Item Level: 75
--------
{ Prefix Modifier \"Dread\" (Tier: 3) }
40% increased Monster Damage
{ Suffix Modifier \"of Chains\" (Tier: 1) }
Players are periodically Cursed with Temporal Chains
{ Suffix Modifier \"of Nothing\" (Tier: 1) }
Algo que o app não conhece de 7%";

    fn dados() -> GameData {
        GameData::load().expect("dados embutidos")
    }

    fn sem_nota(_id: &str) -> i64 {
        0
    }

    fn nada_escondido(_id: &str) -> bool {
        false
    }

    #[test]
    fn as_caveiras_vem_da_nota() {
        assert_eq!(skulls_of(0), 0);
        assert_eq!(skulls_of(1), 0, "tranquilo não ganha caveira");
        assert_eq!(skulls_of(2), 1);
        assert_eq!(skulls_of(3), 2);
        assert_eq!(skulls_of(4), 3);
        // E a volta.
        assert_eq!(rank_of_skulls(0), 0);
        assert_eq!(rank_of_skulls(1), 2);
        assert_eq!(rank_of_skulls(3), 4);
    }

    #[test]
    fn a_nota_padrao_vale_ate_o_jogador_mexer() {
        let mut cfg = config::MapInfo::default();
        // Mod desconhecido já nasce com nota 3; Temporal Chains com 4.
        assert_eq!(rank(&cfg, "000"), 3);
        assert_eq!(rank(&cfg, "048"), 4);
        assert_eq!(rank(&cfg, "029"), 0);
        cfg.ranks.insert("048".into(), 1);
        assert_eq!(rank(&cfg, "048"), 1, "a escolha do jogador vence");
        assert!(!is_hidden(&cfg, "048"));
        cfg.hidden.insert("048".into(), true);
        assert!(is_hidden(&cfg, "048"));
        // A config padrão já nasce com o modelo de farm de moedas marcado.
        assert_eq!(interest(&cfg, "p-rarity"), 2);
        assert_eq!(interest(&cfg, "029"), 0);
        cfg.interest.insert("p-rarity".into(), 3);
        assert_eq!(interest(&cfg, "p-rarity"), 3);
    }

    #[test]
    fn a_linha_do_mod_e_normalizada() {
        assert_eq!(
            normalize_mod_line("21% increased Pack size"),
            "# increased pack size"
        );
        assert_eq!(
            normalize_mod_line("# increased Monster Damage"),
            "# increased monster damage"
        );
        // A faixa entre parênteses sai antes.
        assert_eq!(
            normalize_mod_line("(10-20)% increased Monster Damage"),
            "% increased monster damage"
        );
        assert_eq!(normalize_mod_line("  texto   com  espaços  "), "texto com espaços");
    }

    #[test]
    fn le_o_waystone_e_reconhece_os_mods() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        assert!(is_map(&item));

        let info = parse_map(
            &item,
            &dados.map_mods,
            &sem_nota,
            &nada_escondido,
            &|id| id.to_string(),
        );
        assert_eq!(info.name, "Waystone of Dread");
        assert_eq!(info.tier, Some(10));
        assert!(!info.corrupted);

        // Os dois modificadores conhecidos entraram, com o número do item.
        let ids: Vec<&str> = info.mods.iter().map(|hit| hit.id.as_str()).collect();
        assert!(ids.contains(&"029"), "{ids:?}");
        assert!(ids.contains(&"048"), "{ids:?}");
        let dano = info.mods.iter().find(|hit| hit.id == "029").expect("tem 029");
        assert_eq!(dano.value, "40%");
        assert_eq!(dano.kind, MapModType::Monsters);

        // A linha que o app não conhece fica guardada.
        assert_eq!(info.unknown.len(), 1);
        assert!(info.unknown[0].contains("não conhece"));

        // O resumo veio das propriedades, com chave de dicionário no rótulo.
        let chaves: Vec<&str> = info.summary.iter().map(|linha| linha.label_key).collect();
        assert_eq!(
            chaves,
            vec!["map.sum.quantity", "map.sum.rarity", "map.sum.pack"]
        );
        assert_eq!(info.summary[1].value, "+40%");
    }

    /// Esquisitice do app em Electron que o porte mantém: no texto básico (Ctrl+C), uma seção de
    /// modificadores em que **alguma** linha não tem número é descartada inteira — e o
    /// "Players are periodically Cursed with Temporal Chains" não tem número nenhum.
    ///
    /// Quem copia waystone com Ctrl+Alt+C não sente; com Ctrl+C, o mod some. Está anotado como
    /// defeito do app em Electron, para o autor decidir.
    #[test]
    fn no_texto_basico_a_linha_sem_numero_derruba_a_secao() {
        let dados = dados();
        let texto = "\
Item Class: Waystones
Rarity: Rare
Waystone of Dread
Waystone (Tier 10)
--------
Item Level: 75
--------
40% increased Monster Damage
Players are periodically Cursed with Temporal Chains";
        let item = parse_item(texto).expect("é um item");
        assert!(item.mods.is_empty(), "a seção inteira cai");
        let info = parse_map(&item, &dados.map_mods, &sem_nota, &nada_escondido, &|id| {
            id.to_string()
        });
        assert!(info.mods.is_empty());
        assert!(info.unknown.is_empty());
        // O resumo e o tier, que vêm das propriedades, continuam valendo.
        assert_eq!(info.tier, Some(10));
    }

    #[test]
    fn a_nota_mais_alta_define_o_perigo() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        let notas = |id: &str| match id {
            "029" => 2,
            "048" => 4,
            _ => 0,
        };
        let info = parse_map(&item, &dados.map_mods, &notas, &nada_escondido, &|id| {
            id.to_string()
        });
        assert_eq!(info.danger, 4);
        // E vem ordenado da nota mais alta para a mais baixa.
        assert_eq!(info.mods[0].id, "048");
    }

    /// Mod desconhecido também conta como perigo, com a nota do `000`.
    #[test]
    fn o_mod_desconhecido_conta_como_perigo() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        let info = parse_map(
            &item,
            &dados.map_mods,
            &|id| if id == "000" { 3 } else { 0 },
            &nada_escondido,
            &|id| id.to_string(),
        );
        assert_eq!(info.danger, 3);
        // A menos que o jogador esconda o aviso.
        let info = parse_map(
            &item,
            &dados.map_mods,
            &|id| if id == "000" { 3 } else { 0 },
            &|id| id == "000",
            &|id| id.to_string(),
        );
        assert_eq!(info.danger, 0);
    }

    #[test]
    fn mod_escondido_nao_entra_na_lista() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        let info = parse_map(
            &item,
            &dados.map_mods,
            &sem_nota,
            &|id| id == "048",
            &|id| id.to_string(),
        );
        assert!(!info.mods.iter().any(|hit| hit.id == "048"));
        // E não vira desconhecido: ele foi reconhecido, só não aparece.
        assert_eq!(info.unknown.len(), 1);
    }

    /// Os nomes dos modificadores de mapa: todo id tem nome; o que rola hoje tem o texto oficial em português; e o
    /// rótulo só usa palavras do texto oficial, nos dois idiomas ("Resist." vale por "resistências").
    #[test]
    fn os_nomes_dos_modificadores_de_mapa_sao_os_do_jogo() {
        let dados = dados();
        let nomes = map_mod_names();
        let ids: std::collections::BTreeSet<&str> = dados.map_mods.iter().map(|def| def.id.as_str()).collect();
        let tabela: std::collections::BTreeSet<&str> = nomes.keys().copied().collect();
        assert_eq!(ids, tabela, "o arquivo de nomes e o de padrões têm de ter os mesmos ids");
        for id in CURRENT_WAYSTONE_MODS {
            assert!(!nomes[id].pt.is_empty() && !nomes[id].label_pt.is_empty(), "{id} rola hoje e não tem português");
        }
        for (id, chave) in PROP_MODS.iter().filter(|(_, chave)| *chave != "quantity") {
            assert!(!nomes[id].pt.is_empty(), "{id} ({chave})");
        }
        let palavras = |texto: &str| -> Vec<String> {
            crate::maps::profiles::fold(texto)
                .split(|c: char| !c.is_alphanumeric())
                .filter(|palavra| palavra.chars().count() >= 4)
                .map(str::to_owned)
                .collect()
        };
        let mut fora = Vec::new();
        for (id, nome) in nomes.iter().filter(|(id, _)| **id != "000") {
            for (rotulo, oficial) in [(nome.label_en, nome.en), (nome.label_pt, nome.pt)] {
                if oficial.is_empty() {
                    assert!(rotulo.is_empty(), "{id}: rótulo \"{rotulo}\" sem texto oficial");
                    continue;
                }
                let do_jogo = palavras(oficial);
                for palavra in palavras(rotulo) {
                    if !do_jogo.iter().any(|oficial| oficial.starts_with(&palavra)) {
                        fora.push(format!("{id}: \"{palavra}\" em \"{rotulo}\", fora de \"{oficial}\""));
                    }
                }
            }
        }
        assert!(fora.is_empty(), "{}", fora.join("\n"));
    }

    #[test]
    fn o_rotulo_do_mod_segue_o_idioma_do_jogo() {
        let dados = dados();
        let em_portugues = dados.view(UiLang::PtBr, GameNames::Pt);
        let em_ingles = dados.view(UiLang::PtBr, GameNames::En);
        assert_eq!(mod_label(em_portugues, "048"), "Amaldiçoados com Grilhões Temporais");
        assert_eq!(mod_label(em_ingles, "048"), "Cursed with Temporal Chains");
        assert_eq!(mod_label(em_portugues, "027"), "Monstros: dano de frio adicional");
        // Propriedade do waystone usa o nome do item.
        assert_eq!(mod_label(em_ingles, "p-rarity"), "Item Rarity");
        assert_eq!(mod_label(em_portugues, "p-rarity"), "Raridade de Itens");
        // Modificador antigo, que o jogo de hoje não traduz, fica com o texto oficial em inglês.
        assert_eq!(mod_label(em_portugues, "017"), "packs of Undead");
        // O texto inteiro também segue o jogo.
        assert_eq!(mod_text(em_portugues, "027"), "Monstros causam #% do dano como dano de frio adicional");
        assert_eq!(mod_text(em_ingles, "027"), "Monsters deal #% of Damage as Extra Cold");
        assert_eq!(mod_text(em_portugues, "017"), "Area contains # additional packs of Undead");
        assert_eq!(mod_text(em_ingles, "000"), "");
        // Id que não existe volta como id.
        assert_eq!(mod_label(em_ingles, "zzz"), "zzz");
        assert_eq!(mod_label(em_ingles, "000"), "Unknown modifiers");
    }

    #[test]
    fn a_propriedade_com_estrela_entra_quando_bate_o_minimo() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        let mut cfg = config::MapInfo::default();
        // A raridade já vem com estrela na config padrão; aqui entra o mínimo de 30. O item tem 40%.
        cfg.mins.insert("rarity".into(), 30);
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        let raridade = info
            .summary
            .iter()
            .find(|linha| linha.prop == "Item Rarity")
            .expect("tem raridade");
        assert!(raridade.ok);
        assert!(info.mods.iter().any(|hit| hit.id == "p-rarity"));

        // Com mínimo 50 já não bate, e some da lista de desejados.
        cfg.mins.insert("rarity".into(), 50);
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        let raridade = info
            .summary
            .iter()
            .find(|linha| linha.prop == "Item Rarity")
            .expect("tem raridade");
        assert!(!raridade.ok);
        assert!(!info.mods.iter().any(|hit| hit.id == "p-rarity"));
    }

    #[test]
    fn o_interesse_do_jogador_vai_para_o_mod_lido() {
        let dados = dados();
        let item = parse_item(WAYSTONE).expect("é um item");
        let mut cfg = config::MapInfo::default();
        cfg.interest.insert("029".into(), 2);
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        assert!(!info.mods.is_empty());
        let dano = info.mods.iter().find(|hit| hit.id == "029").expect("tem 029");
        assert_eq!(dano.interest, 2);
    }

    // ── os mínimos das propriedades ──

    #[test]
    fn maior_ou_igual_a_sai_curto() {
        assert_eq!(at_least_num(0, false), r"([1-9]|\d..?)", "o mínimo é 1");
        assert_eq!(at_least_num(1, false), r"([1-9]|\d..?)");
        assert_eq!(at_least_num(7, false), r"([7-9]|\d..?)");
        assert_eq!(at_least_num(9, false), r"(9|\d..?)");
        assert_eq!(at_least_num(25, false), r"(2[5-9]|[3-9].|\d..)");
        assert_eq!(at_least_num(50, false), r"([5-9].|\d..)");
        assert_eq!(at_least_num(95, false), r"(9[5-9]|\d..)");
        assert_eq!(at_least_num(99, false), r"(99|\d..)");
        assert_eq!(at_least_num(100, false), "[1-9]..");
        assert_eq!(at_least_num(145, false), r"(1(4[5-9]|[5-9].)|[2-9]..)");
        assert_eq!(at_least_num(150, false), r"(1[5-9].|[2-9]..)");
        assert_eq!(at_least_num(195, false), r"(19[5-9]|[2-9]..)");
        // Passa de 199 e é limitado a 199, que vira um padrão exato.
        assert_eq!(at_least_num(500, false), r"(199|[2-9]..)");
        // A busca mais curta arredonda para a dezena de baixo; abaixo de 10 não há o que arredondar.
        assert_eq!(at_least_num(45, true), at_least_num(40, false));
        assert_eq!(at_least_num(145, true), at_least_num(140, false));
        assert_eq!(at_least_num(7, true), at_least_num(7, false));
        assert_eq!(effective_min(45, true), 40);
        assert_eq!(effective_min(45, false), 45);
        assert_eq!(effective_min(0, true), 1);
        assert_eq!(effective_min(500, true), 190);
    }

    /// A expressão vai depois do `.*` do prefixo e antes do `%`, numa linha como a do item (`Item Rarity: +45%
    /// (augmented)`): casa de `n` para cima, e o `+` nunca passa por algarismo.
    #[test]
    fn o_minimo_casa_do_numero_para_cima_e_so() {
        for arredondar in [false, true] {
            for minimo in 1..=199i64 {
                let padrao = at_least_num(minimo, arredondar);
                let expressao = regex::Regex::new(&format!("m rar.*{padrao}%")).expect("padrão válido");
                let de_verdade = effective_min(minimo, arredondar);
                for valor in (1..=220i64).chain([250, 300, 999]) {
                    let linha = format!("item rarity: +{valor}% (augmented)");
                    assert_eq!(
                        expressao.is_match(&linha),
                        valor >= de_verdade,
                        "mínimo {minimo} (arredondar: {arredondar}) com {valor}: {padrao}"
                    );
                }
            }
        }
    }

    #[test]
    fn o_termo_do_minimo_sai_pronto() {
        assert_eq!(min_term("rarity", 53, GameNames::En), r#""m rar.*(5[3-9]|[6-9].|\d..)%""#);
        assert_eq!(min_term("rarity", 53, GameNames::Pt), r#""raridade de itens: .*(5[3-9]|[6-9].|\d..)%""#);
        assert_eq!(min_term("rarity", 0, GameNames::En), "", "sem mínimo, sem termo");
        assert_eq!(min_term("naoexiste", 50, GameNames::En), "");
    }

    /// Cada prefixo acerta só a linha da sua propriedade, nos dois idiomas e nas duas formas do "Pack Size".
    #[test]
    fn o_prefixo_de_cada_propriedade_so_acerta_a_linha_dela() {
        let en = [
            ("rarity", "Item Rarity: +16% (augmented)"),
            ("quantity", "Item Quantity: +16% (augmented)"),
            ("pack", "Pack Size: +16% (augmented)"),
            ("pack", "Monster Pack Size: +16% (augmented)"),
            ("monsterRarity", "Monster Rarity: +16% (augmented)"),
            ("waystones", "Waystone Drop Chance: +16% (augmented)"),
            ("effectiveness", "Monster Effectiveness: +16% (augmented)"),
        ];
        let pt = [
            ("rarity", "Raridade de Itens: +16% (augmented)"),
            ("quantity", "Quantidade de Itens: +16% (augmented)"),
            ("pack", "Tamanho de Grupos de Monstros: +16% (augmented)"),
            ("monsterRarity", "Raridade de Monstros: +16% (augmented)"),
            ("waystones", "Chance de obtenção de Pedra-guia: +16% (augmented)"),
            ("effectiveness", "Efetividade do Monstro: +16% (augmented)"),
            ("effectiveness", "Efetividade dos Monstros: +16% (augmented)"),
        ];
        for (names, linhas) in [(GameNames::En, &en), (GameNames::Pt, &pt)] {
            for busca in PROP_SEARCH {
                let termo = min_term(busca.key, 10, names);
                let expressao = regex::Regex::new(termo.trim_matches('"')).expect("padrão válido");
                for (chave, linha) in linhas {
                    assert_eq!(
                        expressao.is_match(&linha.to_lowercase()),
                        *chave == busca.key,
                        "{termo} com {linha}"
                    );
                }
            }
        }
        // E o rótulo do item acha a propriedade nas duas formas.
        assert_eq!(PropSearch::of_label("Pack Size").map(|busca| busca.key), Some("pack"));
        assert_eq!(PropSearch::of_label("Monster Pack Size").map(|busca| busca.key), Some("pack"));
        assert!(PropSearch::of_label("Revives Available").is_none());
    }

    /// O `Pack Size` das pedras-guia de hoje (sem o `Monster` na frente) também conta para a estrela e o mínimo.
    #[test]
    fn o_pack_size_de_hoje_bate_o_minimo() {
        let dados = dados();
        let texto = WAYSTONE.replace("Monster Pack Size: +12%", "Pack Size: +12%");
        let item = parse_item(&texto).expect("é um item");
        let mut cfg = config::MapInfo::default();
        cfg.interest.insert("p-pack".into(), 2);
        cfg.mins.insert("pack".into(), 10);
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        assert!(info.mods.iter().any(|hit| hit.id == "p-pack"), "{:?}", info.mods);
        cfg.mins.insert("pack".into(), 15);
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        assert!(!info.mods.iter().any(|hit| hit.id == "p-pack"));
        // Com a busca mais curta, 15 vale por 10: a busca acende a pedra-guia, e o card concorda com ela.
        cfg.round_mins = true;
        let info = read_waystone(&item, &cfg, dados.view(UiLang::PtBr, GameNames::En));
        assert!(info.mods.iter().any(|hit| hit.id == "p-pack"));
    }

    // ── a busca ──

    fn tokens_de_teste() -> HashMap<String, String> {
        [("a", "enf"), ("b", "temp"), ("c", "rari")]
            .into_iter()
            .map(|(id, trecho)| (id.to_string(), trecho.to_string()))
            .collect()
    }

    #[test]
    fn evitar_vira_um_termo_so_com_negacao() {
        let busca = build_map_search(
            &MapSearchInput {
                avoid: vec!["a".into(), "b".into()],
                use_avoid: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(busca.text, "\"!enf|temp\"");
        assert_eq!(busca.avoid_used, vec!["a", "b"]);
        assert!(busca.no_token.is_empty());
    }

    #[test]
    fn encontrar_aceita_qualquer_um_ou_todos() {
        let qualquer = build_map_search(
            &MapSearchInput {
                want: vec!["a".into(), "c".into()],
                find_mode: FindMode::Any,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(qualquer.text, "\"enf|rari\"");

        let todos = build_map_search(
            &MapSearchInput {
                want: vec!["a".into(), "c".into()],
                find_mode: FindMode::All,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(todos.text, "\"enf\" \"rari\"");
    }

    #[test]
    fn mod_sem_trecho_e_avisado() {
        let busca = build_map_search(
            &MapSearchInput {
                avoid: vec!["nao-tem".into()],
                want: vec!["tambem-nao".into()],
                use_avoid: true,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(busca.text, "");
        assert_eq!(busca.no_token, vec!["nao-tem", "tambem-nao"]);
    }

    #[test]
    fn o_minimo_entra_antes_dos_mods() {
        let busca = build_map_search(
            &MapSearchInput {
                want: vec!["a".into()],
                mins: [("rarity".to_string(), 50i64)].into_iter().collect(),
                find_mode: FindMode::Any,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(busca.text, r#""m rar.*([5-9].|\d..)%" "enf""#);
        assert_eq!(busca.mins_used, vec!["rarity"]);
    }

    /// Evitar vem antes no texto, mas quem escolhe o espaço primeiro é o que o jogador procura.
    #[test]
    fn evitar_e_procurar_saem_nessa_ordem() {
        let busca = build_map_search(
            &MapSearchInput {
                avoid: vec!["b".into()],
                want: vec!["a".into(), "c".into()],
                use_avoid: true,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens_de_teste(),
        );
        assert_eq!(busca.text, "\"!temp\" \"enf|rari\"");
    }

    #[test]
    fn o_que_nao_cabe_no_campo_e_cortado() {
        // Trechos longos: só alguns cabem em 250 caracteres.
        let tokens: HashMap<String, String> = (0..40)
            .map(|i| (format!("m{i}"), format!("trecho longo numero {i:03}")))
            .collect();
        let mut ids: Vec<String> = (0..40).map(|i| format!("m{i}")).collect();
        ids.sort();
        let busca = build_map_search(
            &MapSearchInput {
                avoid: ids,
                use_avoid: true,
                ..MapSearchInput::default()
            },
            &tokens,
        );
        assert!(busca.text.len() <= SEARCH_LIMIT, "{} letras", busca.text.len());
        assert!(!busca.cut.is_empty(), "alguns tinham de sobrar de fora");
        assert_eq!(busca.avoid_used.len() + busca.cut.len(), 40);
    }

    /// Com a lista de evitar longa demais, quem fica de fora são os últimos dela (os mais leves), e o que o jogador
    /// procura continua inteiro na busca. Antes era o contrário: o evitar enchia o campo e o procurado sumia.
    #[test]
    fn o_procurado_reserva_o_espaco_antes_do_evitar() {
        let mut tokens: HashMap<String, String> = (0..40)
            .map(|i| (format!("m{i:02}"), format!("trecho longo numero {i:03}")))
            .collect();
        tokens.insert("quero".into(), "ouro".into());
        let busca = build_map_search(
            &MapSearchInput {
                avoid: (0..40).map(|i| format!("m{i:02}")).collect(),
                want: vec!["quero".into()],
                use_avoid: true,
                use_find: true,
                ..MapSearchInput::default()
            },
            &tokens,
        );
        assert!(busca.text.ends_with(" \"ouro\""), "{}", busca.text);
        assert_eq!(busca.want_used, ["quero"]);
        assert!(busca.text.chars().count() <= SEARCH_LIMIT);
        // Os que couberam são os primeiros da lista, em ordem; os cortados, os últimos.
        let usados = busca.avoid_used.len();
        assert!(usados > 3 && usados < 40, "{usados}");
        assert_eq!(busca.avoid_used, (0..usados).map(|i| format!("m{i:02}")).collect::<Vec<_>>());
        assert_eq!(busca.cut, (usados..40).map(|i| format!("m{i:02}")).collect::<Vec<_>>());
    }

    /// No "pelo menos um", dois mínimos com o mesmo número dividem o número; com números diferentes, cada um leva o
    /// seu; e modificador comum entra antes, como sempre.
    #[test]
    fn minimos_iguais_dividem_o_numero() {
        let partes = |lista: &[&str]| lista.iter().map(|parte| (*parte).to_owned()).collect::<Vec<_>>();
        assert_eq!(join_any(&partes(&["m rar.*(1|\\d..?)%", "r ef.*(1|\\d..?)%"])), "(m rar|r ef).*(1|\\d..?)%");
        assert_eq!(
            join_any(&partes(&["m rar.*([4-9].|\\d..)%", "enf", "r ef.*(1|\\d..?)%", "k s.*([4-9].|\\d..)%"])),
            "enf|(m rar|k s).*([4-9].|\\d..)%|r ef.*(1|\\d..?)%"
        );
        assert_eq!(join_any(&partes(&["enf", "temp"])), "enf|temp");
        assert_eq!(join_any(&[]), "");
    }

    #[test]
    fn a_busca_a_partir_das_notas_do_jogador() {
        let dados = dados();
        let cfg = config::MapInfo::default();
        let base = dados.map_tokens(GameNames::En);
        // Temporal Chains já vem com nota 4, e a raridade já vem com estrela.

        let so_evitar = search_by(&dados.map_mods, base, &cfg, opcoes(true, 3, false, 1, false), GameNames::En);
        assert!(so_evitar.text.starts_with("\"!"), "{}", so_evitar.text);
        assert!(so_evitar.avoid_used.contains(&"048".to_string()));
        assert!(so_evitar.want_used.is_empty());

        let so_encontrar = search_by(&dados.map_mods, base, &cfg, opcoes(false, 3, true, 1, false), GameNames::En);
        assert!(!so_encontrar.text.contains("\"!"), "{}", so_encontrar.text);
        assert!(so_encontrar.want_used.contains(&"p-rarity".to_string()));

        let os_dois = search_by(&dados.map_mods, base, &cfg, opcoes(true, 3, true, 1, false), GameNames::En);
        assert!(os_dois.text.contains("\"!"));
        assert!(os_dois.text.len() <= SEARCH_LIMIT);
        // Sem nenhum dos dois, não sai busca.
        let nada = search_by(&dados.map_mods, base, &cfg, opcoes(false, 3, false, 1, false), GameNames::En);
        assert_eq!(nada.text, "");
    }

    /// A busca de fábrica, nos dois idiomas do jogo: Grilhões Temporais fora, e uma das duas propriedades do perfil
    /// de fábrica com qualquer valor. Se este texto mudar, vale conferir a busca dentro do jogo.
    #[test]
    fn a_busca_de_fabrica_nos_dois_idiomas() {
        let dados = dados();
        let cfg = config::MapInfo::default();
        let em_ingles = search_for(dados.view(UiLang::PtBr, GameNames::En), &cfg, SearchOptions::default());
        assert_eq!(em_ingles.text, r#""!mpo" "(m rar|r rar).*([1-9]|\d..?)%""#);
        let em_portugues = search_for(dados.view(UiLang::PtBr, GameNames::Pt), &cfg, SearchOptions::default());
        assert_eq!(
            em_portugues.text,
            r#""!gril" "(raridade de itens: |raridade de monstros: ).*([1-9]|\d..?)%""#
        );
        assert_eq!(em_ingles.avoid_used, em_portugues.avoid_used);
        // A "Item Quantity" do perfil de fábrica tem três estrelas e fica de fora: é propriedade antiga.
        assert_eq!(em_ingles.want_used, ["p-rarity", "p-monsterRarity"]);
    }

    /// A propriedade com estrela entra com o mínimo que o jogador pôs.
    #[test]
    fn a_propriedade_entra_na_busca_com_o_minimo() {
        let dados = dados();
        let mut cfg = config::MapInfo::default();
        cfg.mins.insert("rarity".into(), 55);
        let tokens = search_tokens(dados.map_tokens(GameNames::En), &cfg, GameNames::En);
        assert_eq!(tokens.get("p-rarity").map(String::as_str), Some(r"m rar.*(5[5-9]|[6-9].|\d..)%"));
        // Sem mínimo, qualquer valor positivo serve.
        assert_eq!(tokens.get("p-pack").map(String::as_str), Some(r"k s.*([1-9]|\d..?)%"));
        // Com a busca mais curta, o mínimo desce para a dezena.
        cfg.round_mins = true;
        let tokens = search_tokens(dados.map_tokens(GameNames::Pt), &cfg, GameNames::Pt);
        assert_eq!(tokens.get("p-rarity").map(String::as_str), Some(r"raridade de itens: .*([5-9].|\d..)%"));
    }

    /// A "Item Quantity" saiu das pedras-guia: é propriedade antiga, não entra na busca nem no site, mesmo com a
    /// estrela que os perfis guardados antes de 28/12/2026 trazem.
    #[test]
    fn a_item_quantity_antiga_fica_fora_da_busca() {
        let dados = dados();
        let quantidade = dados.map_mods.iter().find(|def| def.id == "p-quantity").expect("a propriedade existe");
        assert!(quantidade.legacy);
        assert!(dados.map_mods.iter().filter(|def| def.prop.is_some() && def.legacy).count() == 1);
        let mut cfg = config::MapInfo::default();
        cfg.interest.clear();
        cfg.interest.insert("p-quantity".into(), 3);
        let busca = search_for(dados.view(UiLang::PtBr, GameNames::En), &cfg, opcoes(false, 3, true, 1, false));
        assert_eq!(busca.text, "");
        let site = trade_search_by(&dados.map_mods, &cfg, opcoes(false, 3, true, 1, false), config::Listing::default());
        assert!(site.is_empty() && site.left_out.is_empty());
    }

    // ── a mesma busca, no site de trade ──

    /// A config do exemplo da tela: o perfil de risco com Grilhões Temporais (☠☠☠) e os desconhecidos (☠☠), e o de
    /// farm "Currency" com a raridade a partir de 40% e uma estrela nos monstros evasivos.
    fn cfg_do_exemplo() -> config::MapInfo {
        let mut cfg = config::MapInfo::default();
        cfg.mins.insert("rarity".into(), 40);
        cfg.interest.insert("035".into(), 1);
        cfg
    }

    /// Todo modificador das pedras-guia de hoje tem filtro no site, e só eles: os comuns no grupo `explicit`, os
    /// abissais no `desecrated`.
    #[test]
    fn todo_modificador_atual_tem_filtro_no_site() {
        let dados = dados();
        for id in CURRENT_WAYSTONE_MODS {
            let stat = trade_stat(id).unwrap_or_else(|| panic!("{id} sem filtro no site"));
            let abissal = dados.map_mods.iter().any(|def| def.id == *id && def.kind == MapModType::Abyss);
            let grupo = if abissal { "desecrated.stat_" } else { "explicit.stat_" };
            let numero = stat.strip_prefix(grupo).unwrap_or_else(|| panic!("{id}: {stat} fora do grupo {grupo}"));
            assert!(!numero.is_empty() && numero.chars().all(|c| c.is_ascii_digit()), "{stat}");
        }
        assert_eq!(TRADE_STATS.len(), CURRENT_WAYSTONE_MODS.len());
        let mut stats: Vec<&str> = TRADE_STATS.iter().map(|(_, stat)| *stat).collect();
        stats.sort_unstable();
        stats.dedup();
        assert_eq!(stats.len(), TRADE_STATS.len(), "dois modificadores com o mesmo filtro");
        // Só o "Item Quantity", que o jogo de hoje não tem, fica sem filtro de fim de jogo.
        let sem: Vec<&str> = PROP_SEARCH.iter().filter(|busca| busca.trade.is_none()).map(|busca| busca.key).collect();
        assert_eq!(sem, ["quantity"]);
        assert_eq!(dados.map_mods.iter().filter(|def| def.kind == MapModType::Abyss).count(), 17);
    }

    /// As duas buscas escolhem os mesmos modificadores, em qualquer combinação de opções.
    #[test]
    fn a_busca_do_site_escolhe_o_mesmo_que_a_regex() {
        use std::collections::BTreeSet;
        let dados = dados();
        let mut cfg = cfg_do_exemplo();
        cfg.ranks.insert("029".into(), 2);
        cfg.ranks.insert("304".into(), 4);
        cfg.interest.insert("p-pack".into(), 3);
        cfg.interest.insert("302".into(), 2);
        for avoid in [false, true] {
            for find in [false, true] {
                for skulls in 1..=3 {
                    for stars in 1..=3 {
                        for all in [false, true] {
                            let opcoes = opcoes(avoid, skulls, find, stars, all);
                            let regex =
                                search_by(&dados.map_mods, dados.map_tokens(GameNames::En), &cfg, opcoes, GameNames::En);
                            let site = trade_search_by(&dados.map_mods, &cfg, opcoes, config::Listing::default());
                            let da_regex: BTreeSet<&String> = regex
                                .avoid_used
                                .iter()
                                .chain(&regex.want_used)
                                .chain(&regex.no_token)
                                .chain(&regex.cut)
                                .collect();
                            let do_site: BTreeSet<&String> = site
                                .avoided
                                .iter()
                                .chain(&site.wanted)
                                .chain(site.mins.iter().map(|(id, _)| id))
                                .chain(site.or_out.iter().map(|(id, _)| id))
                                .chain(&site.left_out)
                                .collect();
                            assert_eq!(da_regex, do_site, "{opcoes:?}");
                            // Nada que o site exige fica fora da regex: no "pelo menos um" com modificador procurado,
                            // nenhuma propriedade é exigida.
                            if !all && !site.wanted.is_empty() {
                                assert!(site.mins.is_empty() && site.required.is_empty(), "{opcoes:?}");
                            }
                            assert_eq!(site.is_empty(), site.query.is_null(), "{opcoes:?}");
                        }
                    }
                }
            }
        }
    }

    /// O exemplo da tela, com as opções de fábrica da aba Buscar (a partir de ☠☠☠, ★ ou mais, pelo menos um).
    #[test]
    fn o_exemplo_da_tela_no_site() {
        let dados = dados();
        let site = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), SearchOptions::default(), config::Listing::default());
        assert_eq!(site.avoided, ["048"]);
        assert_eq!(site.wanted, ["035"]);
        assert!(site.mins.is_empty() && site.required.is_empty());
        assert_eq!(site.or_out, [("p-rarity".to_string(), 40), ("p-monsterRarity".to_string(), 1)]);
        // A "Item Quantity" do perfil de fábrica nem chega ao site: é propriedade antiga.
        assert!(site.left_out.is_empty());

        let q = &site.query["query"];
        assert_eq!(q["status"]["option"], "securable");
        assert_eq!(q["filters"]["type_filters"]["filters"]["category"]["option"], "map.waystone");
        assert!(q["filters"]["type_filters"]["filters"].get("rarity").is_none());
        for grupo in ["map_filters", "misc_filters", "trade_filters"] {
            assert!(q["filters"].get(grupo).is_none(), "{grupo} só vai com filtro ligado");
        }
        let grupos = q["stats"].as_array().expect("os grupos");
        assert_eq!(grupos[0]["type"], "and");
        assert_eq!(grupos[0]["filters"].as_array().map(Vec::len), Some(0));
        assert_eq!(grupos[1]["type"], "not");
        assert_eq!(grupos[1]["filters"][0]["id"], "explicit.stat_1629357380");
        assert_eq!(grupos[2]["type"], "count");
        assert_eq!(grupos[2]["value"]["min"], 1);
        assert_eq!(grupos[2]["filters"][0]["id"], "explicit.stat_2570249991");
        assert_eq!(site.query["sort"]["price"], "asc");
    }

    /// Com "todos" a busca do site é igual à da regex: os procurados vão no grupo "E", os mínimos também valem, e
    /// nada vira obrigatório nem fica de fora pelo "ou".
    #[test]
    fn com_todos_nada_muda_de_sentido() {
        let dados = dados();
        let opcoes = SearchOptions { all: true, ..SearchOptions::default() };
        let site = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), opcoes, config::Listing::Online);
        assert!(site.required.is_empty() && site.or_out.is_empty());
        assert_eq!(site.mins, [("p-rarity".to_string(), 40), ("p-monsterRarity".to_string(), 1)]);
        let q = &site.query["query"];
        let grupos = q["stats"].as_array().expect("os grupos");
        assert_eq!(grupos[0]["type"], "and");
        assert_eq!(grupos[0]["filters"][0]["id"], "explicit.stat_2570249991");
        assert!(grupos.iter().all(|grupo| grupo["type"] != "count"));
        assert_eq!(q["status"]["option"], "online");
        assert_eq!(q["filters"]["map_filters"]["disabled"], false);
        assert_eq!(q["filters"]["map_filters"]["filters"]["map_iir"]["min"], 40);
        assert_eq!(q["filters"]["map_filters"]["filters"]["map_rare_monsters"]["min"], 1);
    }

    /// Só propriedades no "pelo menos um": sem modificador para o "ou", elas viram obrigatórias.
    #[test]
    fn so_propriedades_no_pelo_menos_um_viram_obrigatorias() {
        let dados = dados();
        let mut cfg = config::MapInfo::default();
        cfg.interest.clear();
        cfg.interest.insert("p-pack".into(), 2);
        cfg.interest.insert("p-waystones".into(), 2);
        cfg.mins.insert("waystones".into(), 55);
        let site = trade_search_by(&dados.map_mods, &cfg, SearchOptions::default(), config::Listing::default());
        assert!(site.wanted.is_empty() && site.or_out.is_empty());
        assert_eq!(site.mins.len(), 2);
        assert_eq!(site.required.len(), 2);
        let filtros = &site.query["query"]["filters"]["map_filters"]["filters"];
        assert_eq!(filtros["map_packsize"]["min"], 1);
        assert_eq!(filtros["map_bonus"]["min"], 55);
        // Com a busca mais curta, o site pede o mesmo mínimo que a regex: a dezena de baixo.
        cfg.round_mins = true;
        let site = trade_search_by(&dados.map_mods, &cfg, SearchOptions::default(), config::Listing::default());
        assert_eq!(site.query["query"]["filters"]["map_filters"]["filters"]["map_bonus"]["min"], 50);
    }

    /// Uma propriedade sozinha no "pelo menos um" continua com o mesmo sentido: não há "ou" para perder.
    #[test]
    fn uma_propriedade_sozinha_nao_vira_obrigatoria() {
        let dados = dados();
        let mut cfg = config::MapInfo::default();
        cfg.interest.clear();
        cfg.interest.insert("p-pack".into(), 2);
        let site = trade_search_by(&dados.map_mods, &cfg, SearchOptions::default(), config::Listing::default());
        assert_eq!(site.mins, [("p-pack".to_string(), 1)]);
        assert!(site.required.is_empty() && site.or_out.is_empty() && site.left_out.is_empty());
        assert_eq!(site.query["query"]["filters"]["map_filters"]["disabled"], false);
        assert_eq!(site.query["query"]["filters"]["map_filters"]["filters"]["map_packsize"]["min"], 1);
    }

    /// Sem critério ligado e sem filtro do site, não há busca, como na regex.
    #[test]
    fn sem_criterio_nao_ha_busca_no_site() {
        let dados = dados();
        let opcoes = opcoes(false, 3, false, 1, false);
        let site = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), opcoes, config::Listing::default());
        assert!(site.is_empty());
        assert!(site.query.is_null());
    }

    /// Os abissais vão ao site pelo grupo `desecrated`, no "Não" e na "Contagem", como os outros.
    #[test]
    fn os_abissais_vao_ao_site_pelo_grupo_dos_profanados() {
        let dados = dados();
        let mut cfg = config::MapInfo::default();
        cfg.interest.clear();
        cfg.ranks.insert("048".into(), 0);
        cfg.ranks.insert("304".into(), 4);
        cfg.interest.insert("302".into(), 2);
        let site = trade_search_by(&dados.map_mods, &cfg, SearchOptions::default(), config::Listing::default());
        assert_eq!((site.avoided.as_slice(), site.wanted.as_slice()), (&["304".to_string()][..], &["302".to_string()][..]));
        let grupos = site.query["query"]["stats"].as_array().expect("os grupos");
        // O 304 leva a linha que só ele tem, e não a "additional Abysses", que é a do 302.
        assert_eq!(grupos[1]["filters"][0]["id"], "desecrated.stat_243380454");
        assert_eq!(grupos[2]["filters"][0]["id"], "desecrated.stat_3490187949");
    }

    /// Os filtros que só o site tem: tier, raridade, corrompida, santificada, Delírio e preço.
    #[test]
    fn os_filtros_do_site_entram_na_busca() {
        let dados = dados();
        let site = SiteFilters {
            tier_min: 15,
            tier_max: 16,
            rarity: WaystoneRarity::Rare,
            corrupted: Flag::No,
            delirious: Flag::No,
            sanctified: Flag::Yes,
            price_min: 0,
            price_max: 5,
            coin: PriceCoin::Chaos,
        };
        assert!(site.any());
        assert_eq!(site.count(), 6);
        let opcoes = SearchOptions { site, ..SearchOptions::default() };
        let busca = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), opcoes, config::Listing::default());
        let q = &busca.query["query"];
        assert_eq!(q["filters"]["type_filters"]["filters"]["rarity"]["option"], "rare");
        // Máximo 16 é o teto: só o mínimo vai.
        assert_eq!(q["filters"]["map_filters"]["filters"]["map_tier"], serde_json::json!({ "min": 15 }));
        assert_eq!(q["filters"]["misc_filters"]["filters"]["corrupted"]["option"], "false");
        assert_eq!(q["filters"]["misc_filters"]["filters"]["sanctified"]["option"], "true");
        assert_eq!(
            q["filters"]["trade_filters"]["filters"]["price"],
            serde_json::json!({ "option": "chaos", "max": 5 })
        );
        // "Sem Delírio" entra no grupo "Não", junto dos modificadores a evitar.
        let grupos = q["stats"].as_array().expect("os grupos");
        assert_eq!(grupos[1]["type"], "not");
        assert_eq!(grupos[1]["filters"][1]["id"], DELIRIOUS_STAT);

        // "Com Delírio" entra no grupo "E", que existe mesmo sem o "todos".
        let com = SearchOptions { site: SiteFilters { delirious: Flag::Yes, ..SiteFilters::default() }, ..opcoes };
        let busca = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), com, config::Listing::default());
        let grupos = busca.query["query"]["stats"].as_array().expect("os grupos");
        assert_eq!(grupos[0]["type"], "and");
        assert_eq!(grupos[0]["filters"][0]["id"], DELIRIOUS_STAT);
    }

    /// Só com filtro do site (nada a evitar nem a procurar) a busca do site existe: "pedras-guia raras de tier 15".
    #[test]
    fn so_com_filtro_do_site_ja_ha_busca() {
        let dados = dados();
        let opcoes = SearchOptions {
            avoid: false,
            find: false,
            site: SiteFilters { tier_min: 15, ..SiteFilters::default() },
            ..SearchOptions::default()
        };
        let busca = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), opcoes, config::Listing::default());
        assert!(!busca.is_empty());
        assert_eq!(busca.query["query"]["filters"]["map_filters"]["filters"]["map_tier"]["min"], 15);
        // A moeda sozinha não é filtro.
        let so_moeda = SiteFilters { coin: PriceCoin::Divine, ..SiteFilters::default() };
        assert!(!so_moeda.any());
        assert_eq!(so_moeda.count(), 0);
    }

    /// O que vem do arquivo é acertado: tier dentro de 1 a 16, mínimo abaixo do máximo, preço sem negativo.
    #[test]
    fn os_filtros_do_site_estranhos_sao_acertados() {
        let estranho =
            SiteFilters { tier_min: 20, tier_max: 3, price_min: 50, price_max: 10, ..SiteFilters::default() }.sane();
        assert_eq!((estranho.tier_min, estranho.tier_max), (16, 16));
        // O máximo menor que o mínimo fica como foi digitado, e só não vai ao site.
        assert_eq!((estranho.price_min, estranho.price_max, estranho.price_cap()), (50, 10, 0));
        let dados = GameData::load().expect("dados");
        let opcoes = SearchOptions { site: estranho, ..SearchOptions::default() };
        let busca = trade_search_by(&dados.map_mods, &cfg_do_exemplo(), opcoes, config::Listing::default());
        assert_eq!(
            busca.query["query"]["filters"]["trade_filters"]["filters"]["price"],
            serde_json::json!({ "option": "exalted", "min": 50 })
        );
        let negativo = SiteFilters { tier_min: -4, price_min: -1, price_max: -9, ..SiteFilters::default() }.sane();
        assert_eq!((negativo.tier_min, negativo.price_min, negativo.price_max), (1, 0, 0));
        // Valor desconhecido no arquivo cai no padrão, e o resto das opções continua valendo.
        let lido: SearchOptions = serde_json::from_value(serde_json::json!({
            "avoidSkulls": 2,
            "site": { "rarity": "lendária", "corrupted": "no", "coin": "divine", "tierMin": 14 },
        }))
        .expect("as opções leem");
        assert_eq!(lido.avoid_skulls, 2);
        assert_eq!(lido.site.rarity, WaystoneRarity::Any);
        assert_eq!(lido.site.corrupted, Flag::No);
        assert_eq!(lido.site.coin, PriceCoin::Divine);
        assert_eq!(lido.site.tier_min, 14);
        // E o que o app grava, ele lê de volta igual.
        let gravado = serde_json::to_value(lido).expect("as opções gravam");
        assert_eq!(serde_json::from_value::<SearchOptions>(gravado).expect("e leem"), lido);
    }

    // ── modelos de farm ──

    #[test]
    fn o_modelo_de_farm_e_reconhecido() {
        // A config padrão traz as estrelas de fábrica da 0.6.0 (com a "Item Quantity"), que não são mais as do
        // modelo de moedas de hoje.
        let mut cfg = config::MapInfo::default();
        assert_eq!(farm_preset_id(&cfg), "custom");

        // Com as estrelas do modelo, ele é reconhecido, e a estrela antiga na "Item Quantity" não atrapalha.
        let moedas = FARM_PRESETS.iter().find(|modelo| modelo.id == "currency").expect("o modelo existe");
        assert_eq!(moedas.interest, [("p-rarity", 3), ("p-monsterRarity", 2), ("p-pack", 2)]);
        cfg.interest = moedas.interest.iter().map(|(id, estrelas)| ((*id).to_string(), *estrelas)).collect();
        assert_eq!(farm_preset_id(&cfg), "currency");
        cfg.interest.insert("p-quantity".into(), 3);
        assert_eq!(farm_preset_id(&cfg), "currency");

        // Uma estrela a mais e já não é o modelo.
        cfg.interest.insert("035".into(), 1);
        assert_eq!(farm_preset_id(&cfg), "custom");

        // Perfil vazio também não é modelo nenhum.
        cfg.interest.clear();
        assert_eq!(farm_preset_id(&cfg), "custom");

        // E trocando para outro modelo, ele é reconhecido.
        let sustento = FARM_PRESETS
            .iter()
            .find(|modelo| modelo.id == "sustain")
            .expect("o modelo existe");
        for (id, estrelas) in sustento.interest {
            cfg.interest.insert((*id).to_string(), *estrelas);
        }
        assert_eq!(farm_preset_id(&cfg), "sustain");
    }

    #[test]
    fn estrela_apagada_nao_conta_para_o_modelo() {
        let mut cfg = config::MapInfo::default();
        cfg.interest.clear();
        let sustento = FARM_PRESETS
            .iter()
            .find(|modelo| modelo.id == "sustain")
            .expect("o modelo existe");
        for (id, estrelas) in sustento.interest {
            cfg.interest.insert((*id).to_string(), *estrelas);
        }
        // Zero é "sem interesse": não entra na comparação.
        cfg.interest.insert("029".into(), 0);
        assert_eq!(farm_preset_id(&cfg), "sustain");
    }
}

#[cfg(test)]
mod testes_tracker {
    use super::*;
    use crate::data::GameData;

    /// Um segundo em milissegundos, para as contas de tempo ficarem legíveis.
    const SEGUNDO: i64 = 1_000;

    fn mapas() -> Vec<AtlasMap> {
        GameData::load().expect("dados embutidos").atlas_maps
    }

    #[test]
    fn o_nome_do_chefe_fica_apresentavel() {
        assert_eq!(boss_label("beira + ignagduk"), "Beira + Ignagduk");
        assert_eq!(boss_label("blackjaw2"), "Blackjaw");
        assert_eq!(boss_label("the king of the mists"), "the King of the Mists");
        assert_eq!(boss_label(""), "");
    }

    #[test]
    fn so_area_de_mapa_conta() {
        assert_eq!(map_key("MapAugury").as_deref(), Some("augury"));
        // A variante sem chefe é o mesmo mapa.
        assert_eq!(map_key("mapaugury_noboss").as_deref(), Some("augury"));
        // Hideout e área de campanha não são mapa.
        assert_eq!(map_key("MapHideoutLuxurious"), None);
        assert_eq!(map_key("g1_1"), None);
        assert_eq!(map_key(""), None);
    }

    #[test]
    fn uma_passada_soma_o_tempo_dentro_do_mapa() {
        let mapas = mapas();
        let primeiro = mapas[0].id.clone();
        let area = format!("Map{primeiro}");
        let mut tracker = MapTracker::default();

        tracker.on_area(&area, 80, Some("seed-1"), 0, &mapas);
        assert_eq!(tracker.current.as_ref().map(|m| m.id.as_str()), Some(primeiro.as_str()));
        assert_eq!(tracker.runs.len(), 1);

        // Saiu para a cidade depois de 90 segundos.
        tracker.on_area("g1_town", 10, None, 90 * SEGUNDO, &mapas);
        assert_eq!(tracker.current, None);
        assert_eq!(tracker.runs[0].secs, 90);
        assert_eq!(tracker.runs.len(), 1, "cidade não abre passada");
    }

    /// Os mapas que chegaram com a 1.0 do jogo (lista do Exile-UI 1.67.1): fora da lista, a passada não era gravada.
    #[test]
    fn os_mapas_da_1_0_entram_no_registro() {
        let mapas = mapas();
        for (area, nome) in [
            ("MapAcademy", "Academy"),
            ("MapBirdColony", "Colony"),
            ("MapKingdomsEdge", "Kingdom's Edge"),
            ("MapUrbanPark_NoBoss", "Urban Park"),
            ("MapTrail", "Trail"),
        ] {
            let mut tracker = MapTracker::default();
            tracker.on_area(area, 80, Some("seed-1"), 0, &mapas);
            assert_eq!(tracker.current.as_ref().map(|m| m.name.as_str()), Some(nome), "{area}");
            assert_eq!(tracker.runs.len(), 1, "{area}");
        }
    }

    #[test]
    fn voltar_pela_mesma_instancia_continua_a_passada() {
        let mapas = mapas();
        let area = format!("Map{}", mapas[0].id);
        let mut tracker = MapTracker::default();

        tracker.on_area(&area, 80, Some("seed-1"), 0, &mapas);
        tracker.on_area("g1_town", 10, None, 60 * SEGUNDO, &mapas);
        // Volta pelo portal: mesma seed, mesma passada.
        tracker.on_area(&area, 80, Some("seed-1"), 70 * SEGUNDO, &mapas);
        assert_eq!(tracker.runs.len(), 1);
        tracker.close_open(100 * SEGUNDO);
        assert_eq!(tracker.runs[0].secs, 90, "60 + 30");

        // Outra instância do mesmo mapa abre passada nova.
        tracker.on_area(&area, 80, Some("seed-2"), 200 * SEGUNDO, &mapas);
        assert_eq!(tracker.runs.len(), 2);
    }

    #[test]
    fn mapa_sem_seed_sempre_abre_passada_nova() {
        let mapas = mapas();
        let area = format!("Map{}", mapas[0].id);
        let mut tracker = MapTracker::default();
        tracker.on_area(&area, 80, None, 0, &mapas);
        tracker.on_area(&area, 80, None, 10 * SEGUNDO, &mapas);
        assert_eq!(tracker.runs.len(), 2);
    }

    #[test]
    fn a_morte_conta_na_passada_aberta() {
        let mapas = mapas();
        let area = format!("Map{}", mapas[0].id);
        let mut tracker = MapTracker::default();

        // Fora de mapa, a morte não conta em passada nenhuma.
        tracker.on_death();
        assert!(tracker.runs.is_empty());

        tracker.on_area(&area, 80, Some("seed-1"), 0, &mapas);
        tracker.on_death();
        tracker.on_death();
        assert_eq!(tracker.runs[0].deaths, 2);

        // Saiu do mapa: a morte na cidade não conta.
        tracker.on_area("g1_town", 10, None, 60 * SEGUNDO, &mapas);
        tracker.on_death();
        assert_eq!(tracker.runs[0].deaths, 2);
    }

    #[test]
    fn as_estatisticas_do_mapa() {
        let mapas = mapas();
        let id = mapas[0].id.clone();
        let passada = |secs: i64, level: i64, deaths: u32| MapRun {
            map_id: id.clone(),
            seed: None,
            level,
            at: 0,
            secs,
            deaths,
        };
        let tracker = MapTracker::from_runs(vec![
            passada(100, 80, 0),
            passada(200, 80, 2),
            passada(50, 70, 1),
            // Passada sem tempo não entra na conta.
            passada(0, 80, 5),
        ]);

        let todas = tracker.stats_of(&id, 0);
        assert_eq!(todas.runs, 3);
        assert_eq!(todas.avg_secs, 117, "(100+200+50)/3 arredondado");
        assert_eq!(todas.best_secs, 50);
        assert_eq!(todas.death_runs, 2);
        assert_eq!(todas.deaths, 3);

        // Só as de nível 80 para cima.
        let altas = tracker.stats_of(&id, 80);
        assert_eq!(altas.runs, 2);
        assert_eq!(altas.best_secs, 100);
        assert_eq!(altas.deaths, 2);

        // Mapa sem passada devolve tudo zerado.
        assert_eq!(tracker.stats_of("nao-existe", 0), MapStats::default());
    }

    #[test]
    fn o_historico_vai_e_volta_com_os_nomes_de_hoje() {
        let passada = MapRun {
            map_id: "augury".into(),
            seed: Some("abc".into()),
            level: 80,
            at: 1_700_000_000_000,
            secs: 120,
            deaths: 1,
        };
        let texto = serde_json::to_string(&passada).unwrap();
        assert!(texto.contains("\"mapId\":\"augury\""), "{texto}");
        assert_eq!(serde_json::from_str::<MapRun>(&texto).unwrap(), passada);
    }

    #[test]
    fn zerar_apaga_o_historico() {
        let mapas = mapas();
        let area = format!("Map{}", mapas[0].id);
        let mut tracker = MapTracker::default();
        tracker.on_area(&area, 80, Some("s"), 0, &mapas);
        tracker.clear();
        assert!(tracker.runs.is_empty());
        // E a morte depois de zerar não quebra nada.
        tracker.on_death();
        assert!(tracker.runs.is_empty());
    }
}
