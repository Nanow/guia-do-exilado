//! O que falta para achar o modificador do site quando o texto sozinho não basta.
//!
//! São dois casos, levantados na revisão de todos os ids de 01/01/2027:
//!
//! - o site guarda o **mesmo texto com dois ou três ids**, sem dizer qual é qual (`#% more Spell Damage` tem um id na
//!   varinha, um no cajado e um no foco): quem decide é o item ([`TWINS`]);
//! - o jogo escreve **outra frase** para o mesmo modificador (`Minions Revive 10% slower`, e o site só tem `Minions
//!   Revive #% faster`; `Always Poison on Hit`, e o site só tem `#% chance to Poison on Hit`): a tabela
//!   `assets/data/textos-do-trade.tsv`, que também traz a frase em português.

use std::collections::HashMap;
use std::sync::OnceLock;

use super::{normalize_trade, preferred_qualifiers, Attempt, LineMatch, StatHit, CLASS_TO_CATEGORY};

// ─────────────────────────── onde a linha está ───────────────────────────

/// O item da linha: é o que escolhe entre as versões que o site guarda do mesmo texto.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Place<'a> {
    /// A classe, como o jogo escreve (`Quarterstaves`).
    pub item_class: &'a str,
    /// O nome, quando o item é único; vazio nos outros.
    pub unique: &'a str,
}

impl<'a> Place<'a> {
    /// Um item que não é único.
    pub const fn of(item_class: &'a str) -> Self {
        Self { item_class, unique: "" }
    }

    /// A categoria do site (`weapon.warstaff`); vazia para classe que o site não tem.
    fn category(&self) -> &'static str {
        CLASS_TO_CATEGORY.iter().find(|(classe, _)| *classe == self.item_class).map_or("", |(_, categoria)| *categoria)
    }

    fn weapon(&self) -> bool {
        self.category().starts_with("weapon.")
    }

    /// Peça com defesa própria. A aljava está no grupo `armour` do site, mas não tem defesa.
    fn armour(&self) -> bool {
        let categoria = self.category();
        categoria.starts_with("armour.") && categoria != "armour.quiver"
    }

    /// Os qualificadores que o site usa para este item ([`preferred_qualifiers`]).
    pub(super) fn qualifiers(&self, key: &str) -> &'static [&'static str] {
        preferred_qualifiers(self.item_class, key)
    }
}

// ─────────────────────────── o mesmo texto com mais de um id ───────────────────────────

/// Se o id vale para o item, no grupo do site (`explicit`, `rune`…).
type When = fn(&Place, &str) -> bool;

/// Os textos que o site guarda com mais de um id no mesmo grupo, e quando vale um que **não** é o primeiro da lista: o
/// texto normalizado, o id sem o grupo na frente e a condição. Sem condição que sirva, fica o primeiro.
///
/// As condições saem de duas fontes que não dependem uma da outra, o PoB2 (os ids de cada modificador) e o Exiled
/// Exchange 2 (a regra por tipo de item), e foram conferidas no site em 01/01/2027 pela quantidade de anúncios: com o id
/// errado a busca não dá erro, ela só não acha nada. Dois ficam de fora de propósito, em que o Exiled Exchange 2 manda usar o
/// segundo id: `# to all Attributes` na arma (838 anúncios, e 21.399 no primeiro) e `Every 10 seconds, gain a random
/// non-damaging Shrine buff` (nenhum, e 13.097 no primeiro).
const TWINS: &[(&str, &str, When)] = &[
    // O crítico da própria arma; o primeiro id é o do personagem (luva, amuleto, elmo).
    ("#% increased critical hit chance", "stat_2375316951", |item, _| item.weapon()),
    // Cajado: o primeiro. Varinha e foco têm um id cada.
    ("#% more spell damage", "stat_586295982", |item, _| item.category() == "weapon.wand"),
    ("#% more spell damage", "stat_3217704906", |item, _| item.category() == "armour.focus"),
    ("#% more spell fire damage", "stat_2819922232", |item, _| item.category() == "weapon.staff"),
    // O da própria arma só existe no único; o prefixo e o sufixo usam o outro também na arma.
    ("dazes on hit", "stat_2933846633", |item, _| item.weapon() && !item.unique.is_empty()),
    // O primeiro é o das tábuas e das pedras-guia.
    ("#% increased experience gain", "stat_3666934677", |item, _| !item.category().starts_with("map.")),
    // O primeiro é o espírito do próprio cetro.
    ("#% increased spirit", "stat_1416406066", |item, _| item.category() != "weapon.sceptre"),
    ("# to spirit", "stat_2704225257", |item, grupo| grupo == "rune" && item.category() == "armour.chest"),
    // A proteção rúnica da própria peça de armadura, e a do personagem no resto (o implícito é sempre a do personagem).
    ("# to maximum runic ward", "stat_774059442", |item, grupo| item.armour() && grupo != "implicit"),
    ("# to maximum runic ward", "stat_3336230913", |item, grupo| !item.armour() || grupo == "implicit"),
    ("enemies in your presence are blinded", "stat_1464727508", |item, _| item.unique == "Sandstorm Visage"),
    (
        "#% increased rarity of items found your other modifiers to rarity of items found do not apply",
        "stat_2261942307",
        |item, _| item.category() == "armour.chest",
    ),
];

/// As habilidades-chave que a joia única concede: o site as guarda numa lista só (`stat_3831171903|4`), e cada uma tem
/// também um id próprio, que é o dos outros únicos.
const JEWEL_KEYSTONE: &str = "stat_3831171903|";

/// O id do site sem o grupo na frente (`explicit.stat_1` → `stat_1`).
fn bare(id: &str) -> &str {
    id.split_once('.').map_or(id, |(_, resto)| resto)
}

/// O modificador certo entre os que o site guarda com o mesmo texto, no mesmo grupo. Um só: é ele.
pub(super) fn choose<'h>(hits: &'h [StatHit], key: &str, group: &str, place: &Place) -> Option<&'h StatHit> {
    if hits.len() < 2 {
        return hits.first();
    }
    let da_joia = (place.category() == "jewel").then(|| hits.iter().find(|hit| bare(&hit.id).starts_with(JEWEL_KEYSTONE)));
    da_joia
        .flatten()
        .or_else(|| {
            TWINS
                .iter()
                .filter(|(texto, _, vale)| *texto == key && vale(place, group))
                .find_map(|(_, id, _)| hits.iter().find(|hit| bare(&hit.id) == *id))
        })
        .or_else(|| hits.first())
}

/// Os textos que em português são um só e em inglês são dois, cada um com o seu id: o que a tradução escolhe, o que vale
/// no lugar dele e quando. A tradução não sabe de que item é a linha; aqui dá para saber.
const SAME_IN_PT: &[(&str, &str, When)] = &[
    // O da própria arma e o do personagem (luva, anel, amuleto), como no PoB2.
    (
        "leech #% of physical attack damage as life",
        "leeches #% of physical damage as life",
        |item, _| item.weapon(),
    ),
    (
        "leech #% of physical attack damage as mana",
        "leeches #% of physical damage as mana",
        |item, _| item.weapon(),
    ),
    // A runa do escudo (Aegis Aurora) e a da bota (Legionstride).
    (
        "#% to block chance",
        "#% chance to block",
        |item, grupo| grupo == "rune" && matches!(item.category(), "armour.shield" | "armour.buckler"),
    ),
    ("#% increased experience gain in map", "#% increased experience gain", |item, _| !item.category().starts_with("map.")),
];

/// O texto do site que vale no lugar de `key` neste item ([`SAME_IN_PT`]).
pub(super) fn instead(key: &str, group: &str, place: &Place) -> Option<&'static str> {
    SAME_IN_PT.iter().find(|(texto, _, vale)| *texto == key && vale(place, group)).map(|(_, outro, _)| *outro)
}

// ─────────────────────────── a mesma coisa com outra frase ───────────────────────────

/// Uma frase do jogo que o site guarda de outro jeito.
#[derive(Debug, Clone, PartialEq)]
pub struct Wording {
    /// O texto do site, normalizado (com o qualificador, quando tem).
    pub site: String,
    /// A frase do jogo diz o contrário da do site: o valor vai com o sinal trocado.
    pub negated: bool,
    /// O valor que a frase sem número quer dizer (`Always Poison on Hit` = 100).
    pub implied: Option<f64>,
}

impl Wording {
    /// O achado para a linha do item, com o valor e o sentido que a frase dela quer dizer.
    pub(super) fn to_match(&self, hit: StatHit, line: &Attempt) -> LineMatch {
        let (values, negated) = match self.implied {
            // Sem número no texto do site não há onde pôr o valor, e "pelo menos 0" acharia o contrário da frase.
            Some(valor) if valor == 0.0 || !self.site.contains('#') => (Vec::new(), false),
            Some(valor) => (vec![valor.abs()], self.negated != (valor < 0.0)),
            // Com outra quantidade de números nas duas frases, não há como dizer qual é qual: vale só ter o modificador.
            None if self.site.matches('#').count() != line.values.len() => (Vec::new(), false),
            // O `-` faz parte do texto do site (`-# second to base Energy Shield Recharge delay`), e o valor dele é positivo.
            None if self.site.contains("-#") => (line.values.iter().map(|valor| valor.abs()).collect(), self.negated),
            None => (line.values.clone(), self.negated != line.negated),
        };
        LineMatch { hit, implied: self.implied.is_some() && !values.is_empty(), values, negated }
    }
}

const WORDINGS: &str = include_str!("../../../../assets/data/textos-do-trade.tsv");

/// As colunas da tabela: o sentido, o valor, a frase do jogo em inglês, a do site e a do jogo em português.
fn rows() -> impl Iterator<Item = [String; 5]> {
    WORDINGS.lines().filter_map(|linha| {
        let colunas: Vec<String> = linha.split('\t').map(|coluna| coluna.replace("\\n", "\n")).collect();
        colunas.try_into().ok()
    })
}

/// As frases do site para uma frase do jogo em inglês, já normalizada ([`normalize_trade`]).
pub(super) fn of_game(key: &str) -> &'static [Wording] {
    static POR_FRASE: OnceLock<HashMap<String, Vec<Wording>>> = OnceLock::new();
    let por_frase = POR_FRASE.get_or_init(|| {
        let mut out: HashMap<String, Vec<Wording>> = HashMap::new();
        for [sentido, valor, do_jogo, do_site, _] in rows() {
            let frase = Wording { site: normalize_trade(&do_site), negated: sentido == "-", implied: valor.parse().ok() };
            // O `-` do número do item é lido junto com ele; o do texto do site (`-# second to base…`) some da chave.
            let do_jogo = if do_site.contains("-#") { do_jogo.replace("-#", "#") } else { do_jogo };
            let lista = out.entry(normalize_trade(&do_jogo)).or_default();
            if !lista.contains(&frase) {
                lista.push(frase);
            }
        }
        out
    });
    por_frase.get(key).map_or(&[], Vec::as_slice)
}

/// O modificador em que o `#` do site é um nome, e não um número: `When stealing #, instead gain a random Shrine buff for
/// 20 seconds` (o item escreve o modificador do monstro raro no lugar). O site não deixa escolher o nome: vale só ter o
/// modificador.
pub(super) fn with_name(key: &str) -> Option<Wording> {
    let (_, fim) = key.strip_prefix("when stealing ")?.split_once(", instead gain ")?;
    Some(Wording { site: format!("when stealing #, instead gain {fim}"), negated: false, implied: None })
}

/// As frases do jogo em português e em inglês, para traduzir o item copiado num cliente em português.
pub fn game_phrases() -> impl Iterator<Item = (String, String)> {
    rows().filter(|linha| !linha[4].is_empty()).map(|[_, _, en, _, pt]| (pt, en))
}

#[cfg(test)]
mod tests {
    use super::super::{build_plan, PriceData, RawStat, RawStatGroup};
    use super::*;
    use crate::item::parse_item;

    /// Um pedaço da lista de verdade do site (01/01/2027), na ordem dele: os textos repetidos e as frases que o jogo
    /// escreve de outro jeito.
    fn site() -> PriceData {
        let grupo = |id: &str, pares: &[(&str, &str)]| RawStatGroup {
            id: id.into(),
            entries: pares
                .iter()
                .map(|(stat, text)| RawStat { id: format!("{id}.{stat}"), text: (*text).into(), ..RawStat::default() })
                .collect(),
        };
        let stats = [
            grupo(
                "explicit",
                &[
                    ("stat_587431675", "#% increased Critical Hit Chance"),
                    ("stat_2375316951", "#% increased Critical Hit Chance"),
                    ("stat_2886964002", "#% more Spell Damage"),
                    ("stat_586295982", "#% more Spell Damage"),
                    ("stat_3217704906", "#% more Spell Damage"),
                    ("stat_3146310524", "Dazes on Hit"),
                    ("stat_2933846633", "Dazes on Hit"),
                    ("stat_57434274", "#% increased Experience gain"),
                    ("stat_3666934677", "#% increased Experience gain"),
                    ("stat_1379411836", "# to all Attributes"),
                    ("stat_2897413282", "# to all Attributes"),
                    ("stat_2582079000", "Has # Charm Slot"),
                    ("stat_1416292992", "Has # Charm Slot"),
                    ("stat_774059442", "# to maximum Runic Ward"),
                    ("stat_3336230913", "# to maximum Runic Ward"),
                    ("stat_2801937280", "Blood Magic"),
                    ("stat_3831171903|5", "Blood Magic"),
                    ("stat_1030153674", "Recover #% of maximum Mana on Kill"),
                    ("stat_3917489142", "#% increased Rarity of Items found"),
                    (
                        "stat_1602191394",
                        "#% increased Rarity of Items found\nYour other Modifiers to Rarity of Items found do not apply",
                    ),
                    (
                        "stat_2261942307",
                        "#% increased Rarity of Items found\nYour other Modifiers to Rarity of Items found do not apply",
                    ),
                    ("stat_2639966148", "Minions Revive #% faster"),
                    ("stat_795138349", "#% chance to Poison on Hit"),
                    ("stat_1509134228", "#% increased Physical Damage"),
                    ("stat_3571024603", "Critical Hits Impale"),
                    ("stat_4231559485", "-# second to base Energy Shield Recharge delay"),
                    ("stat_1633735772", "#% less maximum Life"),
                    ("stat_2557965901", "Leech #% of Physical Attack Damage as Life"),
                    ("stat_55876295", "Leeches #% of Physical Damage as Life"),
                ],
            ),
            grupo("desecrated", &[("stat_1604736568", "Recover #% of maximum Mana on Kill (Jewel)")]),
            grupo("rune", &[("stat_3981240776", "# to Spirit"), ("stat_2704225257", "# to Spirit")]),
            grupo("skill", &[("chaosbolt", "Grants Skill: Level # Chaos Bolt")]),
            grupo(
                "enchant",
                &[("stat_1263439668", "When stealing #, instead gain a random Shrine buff for 20 seconds")],
            ),
        ];
        PriceData::new(&stats, &[], &[])
    }

    fn achar(place: Place, grupos: &[&str], linha: &str) -> LineMatch {
        site().match_line(linha, grupos, place).unwrap_or_else(|| panic!("{linha:?} não achou nada em {place:?}"))
    }

    fn id(place: Place, linha: &str) -> String {
        achar(place, &["explicit"], linha).hit.id
    }

    #[test]
    fn o_texto_repetido_usa_o_id_do_item() {
        let na = |classe: &'static str, linha: &str| id(Place::of(classe), linha);
        assert_eq!(na("Spears", "35% increased Critical Hit Chance"), "explicit.stat_2375316951");
        assert_eq!(na("Gloves", "35% increased Critical Hit Chance"), "explicit.stat_587431675");
        // O sentido trocado escolhe do mesmo jeito.
        assert_eq!(na("Spears", "35% reduced Critical Hit Chance"), "explicit.stat_2375316951");
        assert_eq!(na("Staves", "20% more Spell Damage"), "explicit.stat_2886964002");
        assert_eq!(na("Wands", "20% more Spell Damage"), "explicit.stat_586295982");
        assert_eq!(na("Foci", "20% more Spell Damage"), "explicit.stat_3217704906");
        assert_eq!(na("Tablet", "5% increased Experience gain"), "explicit.stat_57434274");
        assert_eq!(na("Helmets", "5% increased Experience gain"), "explicit.stat_3666934677");
        assert_eq!(na("Body Armours", "+40 to maximum Runic Ward"), "explicit.stat_774059442");
        assert_eq!(na("Quivers", "+40 to maximum Runic Ward"), "explicit.stat_3336230913");
        assert_eq!(na("Belts", "+40 to maximum Runic Ward"), "explicit.stat_3336230913");
        // Medido no site: nas armas é o primeiro, ao contrário do que diz o Exiled Exchange 2.
        assert_eq!(na("Bows", "+12 to all Attributes"), "explicit.stat_1379411836");
        // O plural acha os dois textos iguais, e vale a mesma escolha.
        assert_eq!(na("Belts", "Has 2 Charm Slots"), "explicit.stat_2582079000");
    }

    #[test]
    fn no_unico_e_na_joia_a_versao_e_outra() {
        let bastao = Place { item_class: "Quarterstaves", unique: "Nazir's Judgement" };
        assert_eq!(id(bastao, "Dazes on Hit"), "explicit.stat_2933846633");
        assert_eq!(id(Place::of("Quarterstaves"), "Dazes on Hit"), "explicit.stat_3146310524");
        let luva = Place { item_class: "Gloves", unique: "X" };
        assert_eq!(id(luva, "Dazes on Hit"), "explicit.stat_3146310524");
        assert_eq!(id(Place { item_class: "Jewels", unique: "X" }, "Blood Magic"), "explicit.stat_3831171903|5");
        assert_eq!(id(Place { item_class: "Amulets", unique: "X" }, "Blood Magic"), "explicit.stat_2801937280");
    }

    #[test]
    fn a_runa_de_espirito_na_armadura_tem_id_proprio() {
        let runa = |classe: &'static str| achar(Place::of(classe), &["rune", "implicit"], "+10 to Spirit").hit.id;
        assert_eq!(runa("Body Armours"), "rune.stat_2704225257");
        assert_eq!(runa("Helmets"), "rune.stat_3981240776");
    }

    #[test]
    fn o_grupo_da_linha_vem_antes_do_texto_exato_em_outro_grupo() {
        // O site só tem a versão profanada com o `(Jewel)` no fim; sem isto, o anel caía no explícito, que não o acha.
        let anel = achar(Place::of("Rings"), &["desecrated", "explicit"], "Recover 2% of maximum Mana on Kill");
        assert_eq!(anel.hit.id, "desecrated.stat_1604736568");
    }

    #[test]
    fn a_frase_do_jogo_vira_a_do_site() {
        let lacaio = achar(Place::of("Helmets"), &["explicit"], "Minions Revive 10% slower");
        assert_eq!((lacaio.hit.id.as_str(), lacaio.values.as_slice()), ("explicit.stat_2639966148", &[10.0][..]));
        assert!(lacaio.negated && !lacaio.implied, "10% slower = -10% faster");
        // A frase sem número quer dizer 100%.
        let veneno = achar(Place::of("Gloves"), &["explicit"], "Always Poison on Hit");
        assert_eq!((veneno.hit.id.as_str(), veneno.values.as_slice()), ("explicit.stat_795138349", &[100.0][..]));
        assert!(veneno.implied && !veneno.negated);
        let sem_fisico = achar(Place::of("Bows"), &["explicit"], "No Physical Damage");
        assert_eq!((sem_fisico.values.as_slice(), sem_fisico.negated), (&[100.0][..], true), "-100%");
        // O site não tem número nesta: vale só ter o modificador.
        let impale = achar(Place::of("Bows"), &["explicit"], "Critical Hits Impale 2 times");
        assert_eq!((impale.hit.id.as_str(), impale.values.len()), ("explicit.stat_3571024603", 0));
    }

    /// Medido no site em 01/01/2027: o valor segue o texto dele. O `#% less` e o `-#` são positivos, e com número negativo
    /// a busca não acha nada.
    #[test]
    fn o_sinal_e_o_do_texto_do_site() {
        let atraso = achar(Place::of("Rings"), &["explicit"], "-0.5 seconds to base Energy Shield Recharge delay");
        assert_eq!((atraso.hit.id.as_str(), atraso.values.as_slice()), ("explicit.stat_4231559485", &[0.5][..]));
        assert!(!atraso.negated);
        let menos = achar(Place::of("Rings"), &["explicit"], "10% less maximum Life");
        assert_eq!((menos.values.as_slice(), menos.negated), (&[10.0][..], false));
        let mais = achar(Place::of("Rings"), &["explicit"], "10% more maximum Life");
        assert_eq!((mais.hit.id.as_str(), mais.negated), ("explicit.stat_1633735772", true));
    }

    #[test]
    fn a_frase_que_em_portugues_e_uma_so_segue_o_item() {
        // `#% do dano de ataques físicos é roubado como vida` é a da arma e a do personagem; a tradução só traz a segunda.
        let linha = "Leech 6% of Physical Attack Damage as Life";
        assert_eq!(id(Place::of("Bows"), linha), "explicit.stat_55876295");
        assert_eq!(id(Place::of("Gloves"), linha), "explicit.stat_2557965901");
        assert_eq!(id(Place::of("Bows"), "Leeches 6% of Physical Damage as Life"), "explicit.stat_55876295");
    }

    #[test]
    fn o_nome_no_lugar_do_numero() {
        let linha = "When stealing Hasted, instead gain a random Shrine buff for 20 seconds";
        let cinto = achar(Place::of("Belts"), &["enchant"], linha);
        assert_eq!((cinto.hit.id.as_str(), cinto.values.len()), ("enchant.stat_1263439668", 0));
    }

    #[test]
    fn a_tabela_de_frases_esta_inteira() {
        let linhas: Vec<[String; 5]> = rows().collect();
        assert!(linhas.len() > 500, "{}", linhas.len());
        for [sentido, valor, do_jogo, do_site, em_pt] in &linhas {
            assert!(sentido == "+" || sentido == "-", "{do_jogo}");
            assert!(valor.is_empty() || valor.parse::<f64>().is_ok(), "{do_jogo}: {valor}");
            assert!(valor.is_empty() || !do_jogo.contains('#'), "{do_jogo}: a frase com número não tem valor fixo");
            assert!(!do_jogo.is_empty() && !do_site.is_empty(), "{do_jogo} / {do_site}");
            assert!(em_pt.is_empty() || em_pt.matches('#').count() == do_jogo.matches('#').count(), "{do_jogo} / {em_pt}");
        }
        assert!(linhas.iter().filter(|linha| !linha[4].is_empty()).count() > 500, "as frases em português");
    }

    /// Item de verdade na forma, com linhas de texto do jogo: a habilidade concedida, a frase de duas linhas e a que vale
    /// 100%.
    #[test]
    fn o_plano_usa_a_habilidade_e_as_linhas_juntas() {
        let varinha = parse_item(
            "Item Class: Wands\nRarity: Rare\nX Song\nWithered Wand\n--------\nItem Level: 80\n--------\n\
             Grants Skill: Level 18 Chaos Bolt\n--------\n{ Prefix Modifier \"Y\" (Tier: 1) }\n20(18-22)% more Spell Damage\n",
        )
        .expect("é item");
        let plano = build_plan(&varinha, &site(), 10.0);
        assert!(plano.unmatched.is_empty(), "{:?}", plano.unmatched);
        let habilidade = plano.stats.iter().find(|stat| stat.trade_id == "skill.chaosbolt").expect("a habilidade");
        assert_eq!((habilidade.group, habilidade.value), (super::super::ModGroup::Skill, Some(18.0)));
        assert!(!habilidade.enabled);

        let peito = parse_item(
            "Item Class: Body Armours\nRarity: Unique\nX\nY\n--------\nItem Level: 80\n--------\n{ Unique Modifier }\n\
             50(40-60)% increased Rarity of Items found\nYour other Modifiers to Rarity of Items found do not apply\n\
             { Unique Modifier }\nAlways Poison on Hit\n",
        )
        .expect("é item");
        let plano = build_plan(&peito, &site(), 10.0);
        assert!(plano.unmatched.is_empty(), "{:?}", plano.unmatched);
        let ids: Vec<&str> = plano.stats.iter().map(|stat| stat.trade_id.as_str()).collect();
        assert_eq!(ids, ["explicit.stat_2261942307", "explicit.stat_795138349"]);
        assert_eq!((plano.stats[1].min, plano.stats[1].max), (Some(100.0), None), "o 100% não é rolagem: sem folga");
    }
}
