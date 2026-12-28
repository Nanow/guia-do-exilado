//! Gerador das buscas que o jogador cola no campo de busca do jogo (Ctrl+F no vendedor ou no baú).
//!
//! Porte de `regex.ts` e `vendor-regex.ts`. A busca de waystone, que tem regra própria, está em
//! [`crate::maps`].
//!
//! Sintaxe da busca do PoE 2: termos entre aspas, separados por espaço, valem **E**; `a|b` é **OU**;
//! `^` e `$` são começo e fim da linha do modificador. O campo aceita expressão, e os padrões daqui
//! são trechos curtos do texto que o jogo mostra no item (cliente em inglês).
//!
//! As opções carregam o nome nos dois idiomas, como no app em Electron: são rótulo de tela, não texto
//! fixo em português.

pub mod library;
pub mod saved;
pub mod tablets;

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::data::GameNames;
use crate::i18n::Dictionary;
use crate::item::lang::strip_accents;

/// Quantos caracteres cabem no campo de busca do jogo.
pub const SEARCH_LIMIT: usize = 250;

/// O menor trecho que vale procurar: em português, com o `.` no lugar do acento, três letras acertam texto demais.
pub(crate) const fn min_token_len(names: GameNames) -> usize {
    match names {
        GameNames::Pt => 4,
        GameNames::En => 3,
    }
}

/// O texto como a busca do jogo o compara: minúsculas, um espaço só entre as palavras.
pub(crate) fn clean(line: &str) -> String {
    line.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// As moedas de uma nota de preço (`Note: ~b/o 10 divine`), como o site de trade as escreve.
const NOTE_CURRENCIES: &[&str] = &[
    "divine",
    "exalted",
    "chaos",
    "regal",
    "annul",
    "vaal",
    "alch",
    "chance",
    "aug",
    "transmute",
    "mirror",
    "gcp",
    "wisdom",
    "artificers",
    "whetstone",
    "scrap",
    "etcher",
    "bauble",
    "fracturing-orb",
    "hinekoras-lock",
    "greater-exalted-orb",
    "perfect-exalted-orb",
    "greater-chaos-orb",
    "perfect-chaos-orb",
    "greater-regal-orb",
    "perfect-regal-orb",
    "greater-orb-of-augmentation",
    "perfect-orb-of-augmentation",
    "greater-orb-of-transmutation",
    "perfect-orb-of-transmutation",
    "lesser-jewellers-orb",
    "greater-jewellers-orb",
    "perfect-jewellers-orb",
];

/// As notas de preço que um item à venda pode trazer, com `#` no lugar do número. A busca do jogo lê a nota como
/// qualquer outra linha: nenhum trecho de busca pode acertá-la.
pub fn price_notes(names: GameNames) -> Vec<String> {
    let label = if names == GameNames::Pt { "nota" } else { "note" };
    ["~b/o", "~price"]
        .iter()
        .flat_map(|kind| NOTE_CURRENCIES.iter().map(move |coin| format!("{label}: {kind} # {coin}")))
        .collect()
}

// ─────────────────────────── buscas por nome de gema ───────────────────────────

/// Escapa o nome e troca espaço por `.`, que casa com qualquer caractere.
fn escape_name(name: &str) -> String {
    let minusculo = name.to_lowercase();
    let mut escapado = String::with_capacity(minusculo.len());
    for c in minusculo.chars() {
        if matches!(
            c,
            '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\'
        ) {
            escapado.push('\\');
        }
        escapado.push(c);
    }
    // Espaço (um ou mais) vira um `.` só.
    let mut out = String::with_capacity(escapado.len());
    let mut no_espaco = false;
    for c in escapado.chars() {
        if c.is_whitespace() {
            if !no_espaco {
                out.push('.');
                no_espaco = true;
            }
        } else {
            out.push(c);
            no_espaco = false;
        }
    }
    out
}

/// Monta buscas por nome de gema e divide em partes que caibam no campo.
///
/// Com `exact`, a busca casa só a linha do nome (`^(um|dois)$`); sem ele, casa em qualquer lugar.
pub fn build_gem_searches(names: &[String], exact: bool) -> Vec<String> {
    let embrulhar = |corpo: &str| {
        if exact {
            format!("^({corpo})$")
        } else {
            corpo.to_string()
        }
    };
    let sobra = embrulhar("").len();
    let mut partes: Vec<String> = Vec::new();
    let mut atual: Vec<String> = Vec::new();
    let mut tamanho = 0usize;
    let mut vistos: HashSet<&str> = HashSet::new();

    for nome in names {
        if !vistos.insert(nome.as_str()) {
            continue;
        }
        let pedaco = escape_name(nome);
        // O `|` que separa do anterior conta no tamanho.
        let somar = usize::from(!atual.is_empty()) + pedaco.len();
        if !atual.is_empty() && sobra + tamanho + somar > SEARCH_LIMIT {
            partes.push(embrulhar(&atual.join("|")));
            atual.clear();
            tamanho = 0;
        }
        atual.push(pedaco.clone());
        tamanho += usize::from(atual.len() > 1) + pedaco.len();
    }
    if !atual.is_empty() {
        partes.push(embrulhar(&atual.join("|")));
    }
    partes
}

// ─────────────────────────── faixas de número ───────────────────────────

/// Expressão para inteiros maiores ou iguais a `n`, até 99: `15` → `(1[5-9]|[2-9]\d)`.
pub fn at_least(n: i64) -> String {
    let n = n.clamp(0, 99);
    if n <= 0 {
        return r"\d+".to_string();
    }
    let (dezena, unidade) = (n / 10, n % 10);
    let mut partes: Vec<String> = Vec::new();
    if dezena == 0 {
        partes.push(if unidade == 9 {
            "9".to_string()
        } else {
            format!("[{unidade}-9]")
        });
        partes.push(r"[1-9]\d".to_string());
    } else {
        partes.push(match unidade {
            0 => format!(r"{dezena}\d"),
            9 => format!("{dezena}9"),
            _ => format!("{dezena}[{unidade}-9]"),
        });
        if dezena < 9 {
            partes.push(if dezena + 1 == 9 {
                r"9\d".to_string()
            } else {
                format!(r"[{}-9]\d", dezena + 1)
            });
        }
    }
    join_alternatives(&partes)
}

/// Expressão para inteiros menores ou iguais a `n`, de 1 a 99: `33` → `([1-9]|[12]\d|3[0-3])`.
pub fn at_most(n: i64) -> String {
    let n = n.clamp(1, 99);
    let (dezena, unidade) = (n / 10, n % 10);
    let mut partes: Vec<String> = vec![if dezena == 0 {
        format!("[1-{unidade}]")
    } else {
        "[1-9]".to_string()
    }];
    if dezena >= 2 {
        partes.push(if dezena == 2 {
            r"1\d".to_string()
        } else {
            format!(r"[1-{}]\d", dezena - 1)
        });
    }
    if dezena >= 1 {
        partes.push(if unidade == 0 {
            format!("{dezena}0")
        } else {
            format!("{dezena}[0-{unidade}]")
        });
    }
    join_alternatives(&partes)
}

/// Uma alternativa fica solta; duas ou mais vão entre parênteses.
fn join_alternatives(partes: &[String]) -> String {
    if partes.len() == 1 {
        partes[0].clone()
    } else {
        format!("({})", partes.join("|"))
    }
}

// ─────────────────────────── os modificadores do jogo ───────────────────────────

/// Um modificador que nasce no item, como o jogo o escreve, com `#` no lugar dos números.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameMod {
    pub en: &'static str,
    pub pt: &'static str,
    /// Os equipamentos em que ele existe, pelo `id` de [`VENDOR_CLASSES`].
    pub gear: Vec<&'static str>,
    /// As opções do gerador que o acham, `grupo:opção`.
    pub options: Vec<&'static str>,
}

const GAME_MODS: &str = include_str!("../../../../assets/data/modificadores.tsv");

/// Todos os modificadores que nascem nos itens, nos dois idiomas, tirados do PoE2DB.
pub fn game_mods() -> &'static [GameMod] {
    static MODS: OnceLock<Vec<GameMod>> = OnceLock::new();
    MODS.get_or_init(|| {
        let list = |field: &'static str| field.split(',').filter(|item| !item.is_empty()).collect();
        GAME_MODS
            .lines()
            .filter_map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
                [en, pt, gear, options] => Some(GameMod { en, pt, gear: list(gear), options: list(options) }),
                // Linha sem tabulação é comentário.
                _ => None,
            })
            .collect()
    })
}

/// O texto oficial que cada opção acha, nos dois idiomas e sem acento, por grupo e opção. É onde a pesquisa também
/// procura: os nomes da tela são curtos, e quem copia uma palavra do item tem de achar a opção dela.
fn official_text(group: &str, id: &str) -> &'static str {
    type Texts = HashMap<&'static str, HashMap<&'static str, String>>;
    static TEXT: OnceLock<Texts> = OnceLock::new();
    let text = TEXT.get_or_init(|| {
        let mut text = Texts::new();
        for line in game_mods() {
            for (group, id) in line.options.iter().filter_map(|key| key.split_once(':')) {
                let entry = text.entry(group).or_default().entry(id).or_default();
                for official in [line.en, line.pt] {
                    entry.push_str(&strip_accents(official));
                    entry.push('\n');
                }
            }
        }
        text
    });
    text.get(group).and_then(|ids| ids.get(id)).map_or("", String::as_str)
}

// ─────────────────────────── as opções ───────────────────────────

/// Uma opção do gerador: o nome nos dois idiomas e o trecho que entra na busca.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VendorOption {
    pub id: &'static str,
    /// Nome em inglês, como no jogo.
    pub en: &'static str,
    pub pt: &'static str,
    pub pattern: &'static str,
    /// Os equipamentos em que o modificador existe, um bit para cada. Num equipamento, o bit dele mesmo.
    pub gear: u32,
}

impl VendorOption {
    /// Diz em que equipamentos o modificador existe.
    const fn on(self, gear: u32) -> Self {
        Self { gear, ..self }
    }

    /// O nome no idioma do jogo.
    pub const fn name(&self, names: GameNames) -> &'static str {
        match names {
            GameNames::Pt => self.pt,
            GameNames::En => self.en,
        }
    }
}

/// Um grupo de opções. Dentro do grupo vale OU; entre grupos, E.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VendorGroup {
    pub id: &'static str,
    pub en: &'static str,
    pub pt: &'static str,
    pub options: &'static [VendorOption],
}

impl VendorGroup {
    /// O nome no idioma do jogo.
    pub const fn name(&self, names: GameNames) -> &'static str {
        match names {
            GameNames::Pt => self.pt,
            GameNames::En => self.en,
        }
    }

    /// É propriedade do item (raridade, defesa da base, soquetes), e não modificador? As propriedades são sempre
    /// exigidas: o "basta um" só vale entre modificadores.
    pub fn is_property(&self) -> bool {
        PROPERTY_GROUPS.contains(&self.id)
    }

    /// As opções que casam com o que o jogador digitou: no nome da tela ou no texto que o jogo escreve, em qualquer
    /// idioma, com ou sem acento. Nada digitado = todas.
    pub fn matching(&self, query: &str) -> Vec<&'static VendorOption> {
        let folded = strip_accents(query.trim());
        self.options
            .iter()
            .filter(|option| {
                finds(option.en, query) || finds(option.pt, query) || official_text(self.id, option.id).contains(&folded)
            })
            .collect()
    }
}

/// O que o jogador digitou está neste texto? Maiúscula e acento não contam.
pub fn finds(text: &str, query: &str) -> bool {
    strip_accents(text).contains(&strip_accents(query.trim()))
}

const fn o(
    id: &'static str,
    en: &'static str,
    pt: &'static str,
    pattern: &'static str,
) -> VendorOption {
    VendorOption {
        id,
        en,
        pt,
        pattern,
        gear: 0,
    }
}

// Um bit por equipamento: é por eles que a tela sabe o que existe no que foi escolhido.
const HELMETS: u32 = 1;
const BODY: u32 = 1 << 1;
const GLOVES: u32 = 1 << 2;
const BOOTS: u32 = 1 << 3;
const TOWERS: u32 = 1 << 4;
const BUCKLERS: u32 = 1 << 5;
const FOCI: u32 = 1 << 6;
const QUIVERS: u32 = 1 << 7;
const WANDS: u32 = 1 << 8;
const SCEPTRES: u32 = 1 << 9;
const SWORDS1: u32 = 1 << 10;
const AXES1: u32 = 1 << 11;
const MACES1: u32 = 1 << 12;
const SPEARS: u32 = 1 << 13;
const CLAWS: u32 = 1 << 14;
const DAGGERS: u32 = 1 << 15;
const FLAILS: u32 = 1 << 16;
const BOWS: u32 = 1 << 17;
const CROSSBOWS: u32 = 1 << 18;
const STAVES: u32 = 1 << 19;
const QSTAVES: u32 = 1 << 20;
const SWORDS2: u32 = 1 << 21;
const AXES2: u32 = 1 << 22;
const MACES2: u32 = 1 << 23;
const TALISMANS: u32 = 1 << 24;
const TRAPS: u32 = 1 << 25;
const AMULETS: u32 = 1 << 26;
const RINGS: u32 = 1 << 27;
const BELTS: u32 = 1 << 28;
const CRESTS: u32 = 1 << 29;
const TARGES: u32 = 1 << 30;

/// Os três escudos. Até a 0.5 eram uma classe só (`Shields`); a 1.0 a dividiu em Tower Shields (armadura), Crest
/// Shields (armadura e escudo de energia) e Targes (armadura e evasão).
const SHIELDS: u32 = TOWERS | CRESTS | TARGES;

/// Armas de ataque corpo a corpo.
const MELEE: u32 = CLAWS
    | DAGGERS
    | SWORDS1
    | AXES1
    | MACES1
    | SPEARS
    | FLAILS
    | SWORDS2
    | AXES2
    | MACES2
    | QSTAVES
    | TALISMANS;
/// Todas as armas de ataque.
const MARTIAL: u32 = MELEE | BOWS | CROSSBOWS;
/// Onde vem o dano de feitiço por tipo.
const CASTER: u32 = WANDS | STAVES | TRAPS;
/// As quatro peças de armadura.
const WORN: u32 = HELMETS | BODY | GLOVES | BOOTS;
const JEWELLERY: u32 = AMULETS | RINGS | BELTS;
/// Onde vêm as resistências.
const RESIST: u32 = WORN | SHIELDS | BUCKLERS | FOCI | JEWELLERY;

/// Classes de item vendidas na campanha. O padrão `s: he` casa com `Item Class: Helmets`.
pub const VENDOR_CLASSES: &[VendorGroup] = &[
    VendorGroup {
        id: "armour",
        en: "Armour",
        pt: "Armaduras",
        options: &[
            o("helmets", "Helmets", "Elmos", "s: he").on(HELMETS),
            o("body", "Body Armours", "Peitorais", "s: bod").on(BODY),
            o("gloves", "Gloves", "Luvas", "s: gl").on(GLOVES),
            o("boots", "Boots", "Botas", "s: boo").on(BOOTS),
        ],
    },
    VendorGroup {
        id: "offhand",
        en: "Off-hand",
        pt: "Mão secundária",
        options: &[
            o("towers", "Tower Shields", "Escudos Torreões", "s: to").on(TOWERS),
            o("crests", "Crest Shields", "Escudos-brasão", "s: cre").on(CRESTS),
            o("targes", "Targes", "Tarjas", "s: tar").on(TARGES),
            o("bucklers", "Bucklers", "Broquéis", "s: bu").on(BUCKLERS),
            o("foci", "Foci", "Focos", "s: fo").on(FOCI),
            o("quivers", "Quivers", "Aljavas", "s: qui").on(QUIVERS),
        ],
    },
    VendorGroup {
        id: "weapon1h",
        en: "One-handed weapons",
        pt: "Armas de uma mão",
        options: &[
            o("wands", "Wands", "Varinhas", "s: wa").on(WANDS),
            o("sceptres", "Sceptres", "Cetros", "s: sc").on(SCEPTRES),
            o("swords1", "One Hand Swords", "Espadas de Uma Mão", "s: one hand sw").on(SWORDS1),
            o("axes1", "One Hand Axes", "Machados de Uma Mão", "s: one hand ax").on(AXES1),
            o("maces1", "One Hand Maces", "Maças de Uma Mão", "s: one hand m").on(MACES1),
            o("spears", "Spears", "Lanças", "s: spe").on(SPEARS),
            o("claws", "Claws", "Garras", "s: cl").on(CLAWS),
            o("daggers", "Daggers", "Adagas", "s: da").on(DAGGERS),
            o("flails", "Flails", "Manguais", "s: fl").on(FLAILS),
        ],
    },
    VendorGroup {
        id: "weapon2h",
        en: "Two-handed weapons",
        pt: "Armas de duas mãos",
        options: &[
            o("bows", "Bows", "Arcos", "s: bow").on(BOWS),
            o("crossbows", "Crossbows", "Bestas", "s: cro").on(CROSSBOWS),
            o("staves", "Staves", "Cajados", "s: st").on(STAVES),
            o("qstaves", "Quarterstaves", "Bastões", "s: qua").on(QSTAVES),
            o("swords2", "Two Hand Swords", "Espadas de Duas Mãos", "s: two hand sw").on(SWORDS2),
            o("axes2", "Two Hand Axes", "Machados de Duas Mãos", "s: two hand ax").on(AXES2),
            o("maces2", "Two Hand Maces", "Maças de Duas Mãos", "s: two hand m").on(MACES2),
            o("talismans", "Talismans", "Talismãs", "s: tal").on(TALISMANS),
            o("traps", "Traps", "Armadilhas", "s: tra").on(TRAPS),
        ],
    },
    VendorGroup {
        id: "jewellery",
        en: "Jewellery",
        pt: "Acessórios",
        options: &[
            o("amulets", "Amulets", "Amuletos", "s: am").on(AMULETS),
            o("rings", "Rings", "Anéis", "s: ri").on(RINGS),
            o("belts", "Belts", "Cintos", "s: be").on(BELTS),
        ],
    },
];

/// Grupos de propriedade e de modificador.
///
/// Os modificadores são **todos** os que nascem no item (prefixos e sufixos), conferidos um a um com a lista do
/// PoE2DB (`assets/data/modificadores.tsv`) em `tests/modificadores.rs`: toda linha do jogo tem uma opção que a acha,
/// e nenhuma opção acha a linha de outra. Os nomes da tela são o texto do jogo encurtado, e só usam palavras dele.
pub const VENDOR_GROUPS: &[VendorGroup] = &[
    VendorGroup {
        id: "rarity",
        en: "Rarity",
        pt: "Raridade",
        options: &[
            o("rare", "Rare", "Raro", "y: r"),
            o("magic", "Magic", "Mágico", "y: m"),
            o("normal", "Normal", "Normal", "y: n"),
        ],
    },
    VendorGroup {
        id: "defence",
        en: "Base defence",
        pt: "Defesa da base",
        options: &[
            o("ar", "Armour", "Armadura", "^armo").on(WORN | SHIELDS),
            o("ev", "Evasion Rating", "Evasão", "^eva").on(WORN | TARGES | BUCKLERS),
            o("es", "Energy Shield", "Escudo de energia", "^ene").on(WORN | CRESTS | FOCI),
            o("ward", "Runic Ward", "Salvaguarda Rúnica", "^runic"),
        ],
    },
    VendorGroup {
        id: "props",
        en: "Additional features",
        pt: "Características adicionais",
        options: &[
            o("sockets", "Sockets", "Encaixes", "ts: s"),
            o("quality", "Quality", "Qualidade", r"y: \+"),
        ],
    },
    VendorGroup {
        id: "res",
        en: "Resistances",
        pt: "Resistências",
        options: &[
            o("fire", "Fire Resistance", "Resist. a dano de fogo", "re res").on(RESIST),
            o("cold", "Cold Resistance", "Resist. a dano de frio", "ld res").on(RESIST),
            o("light", "Lightning Resistance", "Resist. a dano elétrico", "ng res").on(RESIST),
            o("chaos", "Chaos Resistance", "Resist. a dano de caos", "os res").on(RESIST),
            o("allres", "All Elemental Resistances", "Todas as resist. elementais", "l ele")
                .on(AMULETS | RINGS | CRESTS),
        ],
    },
    VendorGroup {
        id: "defmods",
        en: "Life, Mana & Spirit",
        pt: "Vida, Mana e Espírito",
        options: &[
            o("life", "Maximum Life", "Vida máxima", "m life").on(WORN | SHIELDS | BUCKLERS | JEWELLERY),
            o("mana", "Maximum Mana", "Mana máximo", "m mana")
                .on(HELMETS | GLOVES | BOOTS | FOCI | JEWELLERY | CASTER | SCEPTRES),
            o("esmod", "Maximum Energy Shield", "Escudo de energia máximo", "m ene")
                .on(WORN | CRESTS | FOCI | AMULETS),
            o("spirit", "+# to Spirit", "+# de espírito", "o spi").on(BODY | AMULETS),
            o("incspirit", "Increased Spirit", "Espírito aumentado", "d spi").on(SCEPTRES),
        ],
    },
    VendorGroup {
        id: "other",
        en: "Other",
        pt: "Outros",
        options: &[
            o("rarity", "Increased Rarity of Items", "Raridade de itens", "d rari")
                .on(HELMETS | GLOVES | BOOTS | AMULETS | RINGS),
            o("attrreq", "Reduced Attribute Requirements", "Requisitos de atributo reduzidos", "bute req")
                .on(MARTIAL | WANDS | STAVES | SCEPTRES | WORN | SHIELDS | BUCKLERS | FOCI),
            o("lightrad", "Light Radius", "Campo de visão", "t rad")
                .on(MARTIAL | WANDS | STAVES | SCEPTRES | HELMETS | RINGS),
        ],
    },
    VendorGroup {
        id: "damage",
        en: "Damage",
        pt: "Dano",
        options: &[
            o("flatphys", "Adds Physical Damage", "Adiciona dano físico", "adds.*phy")
                .on(MARTIAL | GLOVES | QUIVERS | RINGS),
            o("flatele", "Adds Fire, Cold or Lightning Damage", "Adiciona dano de fogo, frio ou elétrico", "adds.*(fi|co|li)")
                .on(MARTIAL | TRAPS | GLOVES | QUIVERS | RINGS),
            o("flatfire", "Adds Fire Damage", "Adiciona dano de fogo", "adds.*fire")
                .on(MARTIAL | TRAPS | GLOVES | QUIVERS | RINGS),
            o("flatcold", "Adds Cold Damage", "Adiciona dano de frio", "adds.*cold")
                .on(MARTIAL | TRAPS | GLOVES | QUIVERS | RINGS),
            o("flatlight", "Adds Lightning Damage", "Adiciona dano elétrico", "adds.*lig")
                .on(MARTIAL | TRAPS | GLOVES | QUIVERS | RINGS),
            o("incphys", "Increased Physical Damage", "Dano físico aumentado", "d phy").on(MARTIAL),
            o("eleatk", "Elemental Damage with Attacks", "Dano elemental com ataques", "d ele").on(MARTIAL),
            // "ell da" também achava o bônus de dano mágico crítico. Desde a 1.0 do jogo o da varinha, do cajado e do foco é
            // "more Spell Damage"; o "increased" ficou no amuleto.
            o("spelldmg", "Spell Damage", "Dano mágico", "(d|e) spell d").on(WANDS | STAVES | FOCI | AMULETS),
            o("incfire", "Increased Fire Damage", "Dano de fogo aumentado", "d fire").on(CASTER | FOCI | RINGS),
            o("inccold", "Increased Cold Damage", "Dano de frio aumentado", "d cold").on(CASTER | FOCI | RINGS),
            o("inclight", "Increased Lightning Damage", "Dano elétrico aumentado", "d lightn")
                .on(CASTER | FOCI | RINGS),
            o("incchaos", "Increased Chaos Damage", "Dano de caos aumentado", "d chaos").on(CASTER | FOCI | RINGS),
            o("spellphys", "Spell Physical Damage", "Dano físico mágico", "ell phy").on(CASTER | FOCI),
            o("exfire", "Damage as Extra Fire", "Dano como fogo adicional", "extra f").on(WANDS | STAVES),
            o("excold", "Damage as Extra Cold", "Dano como frio adicional", "extra c").on(WANDS | STAVES),
            o("exlight", "Damage as Extra Lightning", "Dano como elétrico adicional", "extra l").on(WANDS | STAVES),
            o("bowdmg", "Damage with Bow Skills", "Dano com habilidades de arco", "bow sk").on(QUIVERS),
            o("trapdmg", "Trap Damage", "Dano de armadilha", "trap d").on(TRAPS),
            o("accuracy", "Accuracy Rating", "Precisão", "accur")
                .on(MARTIAL | HELMETS | GLOVES | QUIVERS | AMULETS | RINGS),
        ],
    },
    VendorGroup {
        id: "speed",
        en: "Speed & critical",
        pt: "Velocidade e crítico",
        options: &[
            o("move", "Movement Speed", "Velocidade de movimento", "sed mov").on(BOOTS),
            o("aspd", "Attack Speed", "Velocidade de ataque", "ck sp").on(MARTIAL | GLOVES | QUIVERS),
            o("cspd", "Cast Speed", "Velocidade de conjuração", "st sp")
                .on(WANDS | STAVES | FOCI | AMULETS | RINGS),
            // Sem o "to"/"increased" na frente, acharia a linha "Critical Hit Chance: 5.00%", que toda arma tem.
            // Desde a 1.0 do jogo o crítico das armas é "increased" (era "+#% to"), e as luvas passaram a tê-lo.
            o("crit", "Critical Hit Chance", "Chance de golpe crítico", "(sed|o) critical h")
                .on(MARTIAL | CASTER | FOCI | QUIVERS | HELMETS | GLOVES | AMULETS),
            o("critdmg", "Critical Damage Bonus", "Bônus de dano crítico", "(sed|o) crit.*bon")
                .on(MARTIAL | CASTER | FOCI | QUIVERS | GLOVES | AMULETS),
            o("movepen", "Reduced Movement Speed Penalty", "Penalidade de velocidade de movimento reduzida", "eed pen")
                .on(BOWS | CROSSBOWS | SPEARS),
            o("trapcd", "Trap Cooldown Recovery Rate", "Velocidade de recarga de armadilhas", "throwing t").on(TRAPS),
        ],
    },
    VendorGroup {
        id: "skills",
        en: "+# to level of skills",
        pt: "+# nível de habilidades",
        options: &[
            o("anyskill", "Any skills", "Qualquer habilidade", r"^\+.*ills$")
                .on(MARTIAL | CASTER | SCEPTRES | FOCI | QUIVERS | HELMETS | GLOVES | AMULETS),
            o("spell", "All spell skills", "Habilidades de magia", r"^\+.*all sp.*ls$")
                .on(WANDS | STAVES | FOCI | AMULETS),
            o("fire", "Fire spell skills", "Habilidades de magia de fogo", r"^\+.*re sp.*ls$").on(WANDS | STAVES),
            o("cold", "Cold spell skills", "Habilidades de magia de frio", r"^\+.*ld sp.*ls$").on(WANDS | STAVES),
            o("light", "Lightning spell skills", "Habilidades de magia elétrica", r"^\+.*ng sp.*ls$")
                .on(WANDS | STAVES),
            o("chaos", "Chaos spell skills", "Habilidades de magia de caos", r"^\+.*os sp.*ls$").on(WANDS | STAVES),
            o("phys", "Physical spell skills", "Habilidades de magias físicas", r"^\+.*al sp.*ls$")
                .on(WANDS | STAVES),
            o("melee", "Melee skills", "Habilidades corpo a corpo", r"^\+.*ee sk.*ls$")
                .on(MELEE | GLOVES | AMULETS),
            o("proj", "Projectile skills", "Habilidades de projétil", r"^\+.*ile sk.*ls$")
                .on(SPEARS | BOWS | CROSSBOWS | QUIVERS | AMULETS),
            o("minion", "Minion skills", "Habilidades de lacaio", r"^\+.*ion sk.*ls$")
                .on(SCEPTRES | HELMETS | AMULETS),
            o("trap", "Trap Skill Gems", "Gemas de habilidade de armadilha", r"^\+.*trap sk").on(TRAPS | AMULETS),
        ],
    },
    VendorGroup {
        id: "attr",
        en: "Attributes",
        pt: "Atributos",
        options: &[
            o("str", "Strength", "Força", "o (all a|str)").on(WORN
                | SHIELDS
                | JEWELLERY
                | SCEPTRES
                | SWORDS1
                | AXES1
                | MACES1
                | SPEARS
                | FLAILS
                | SWORDS2
                | AXES2
                | MACES2
                | CROSSBOWS
                | TALISMANS),
            o("dex", "Dexterity", "Destreza", "o (all a|dex)").on(WORN
                | TARGES
                | BUCKLERS
                | QUIVERS
                | AMULETS
                | RINGS
                | CLAWS
                | DAGGERS
                | SWORDS1
                | SPEARS
                | BOWS
                | SWORDS2
                | QSTAVES
                | CROSSBOWS
                | TRAPS),
            o("int", "Intelligence", "Inteligência", "o (all a|int)").on(WORN
                | CRESTS
                | FOCI
                | AMULETS
                | RINGS
                | CASTER
                | SCEPTRES
                | DAGGERS
                | FLAILS
                | QSTAVES
                | TALISMANS),
            o("all", "All Attributes", "Todos os atributos", "all att").on(AMULETS | RINGS),
        ],
    },
    VendorGroup {
        id: "defs",
        en: "Defences",
        pt: "Defesas",
        options: &[
            o("incar", "Increased Armour", "Armadura aumentada", "d armo").on(WORN | SHIELDS | AMULETS),
            o("incev", "Increased Evasion", "Evasão aumentada", "[d,] eva").on(WORN | TARGES | BUCKLERS | AMULETS),
            o("inces", "Increased Energy Shield", "Escudo de energia aumentado", "d energy shield$")
                .on(WORN | CRESTS | FOCI),
            o("flatar", "+# to Armour", "+# de armadura", "o armo").on(WORN | SHIELDS | BELTS),
            o("flatev", "+# to Evasion Rating", "+# de evasão", "o eva").on(WORN | TARGES | BUCKLERS | RINGS),
            o("esrec", "Energy Shield Recharge Rate", "Recarga do escudo de energia", "ld rec")
                .on(WORN | CRESTS | FOCI),
            o("deflect", "Deflection Rating", "Deflexão", "deflec").on(WORN | TARGES | BUCKLERS),
            o("arele", "Armour applies to Elemental", "Armadura se aplica ao dano elemental", "o appl").on(WORN | SHIELDS),
            o("block", "Increased Block chance", "Chance de bloqueio", "d block").on(SHIELDS | BUCKLERS),
            o("physred", "Physical Damage Reduction", "Redução de dano físico", "ge red").on(TOWERS),
            o("critred", "Hits against you: reduced Critical Damage", "Ataques contra você: dano crítico reduzido", "hits ag").on(TARGES),
            o("stunthr", "Stun Threshold", "Resist.-limite a atordoamento", "n thr")
                .on(BODY | BOOTS | SHIELDS | BUCKLERS | BELTS),
            o("thorns", "Physical Thorns damage", "Dano de espinhos físico", "thorns").on(BODY | SHIELDS | BUCKLERS | BELTS),
        ],
    },
    VendorGroup {
        id: "recovery",
        en: "Life & Mana recovery",
        pt: "Recuperação de vida e mana",
        options: &[
            o("lifereg", "Life Regeneration", "Regeneração de vida", "life reg")
                .on(HELMETS | BODY | BOOTS | JEWELLERY),
            o("manareg", "Mana Regeneration Rate", "Regeneração de mana", "mana reg")
                .on(CASTER | SCEPTRES | FOCI | AMULETS | RINGS),
            o("lifehit", "Life per Enemy Hit", "Vida por inimigo atingido", "life per enemy h").on(MARTIAL | GLOVES),
            o("lifekill", "Life per enemy killed", "Vida por inimigo morto", "life per enemy k")
                .on(MARTIAL | CASTER | GLOVES | QUIVERS | RINGS),
            o("manakill", "Mana per enemy killed", "Mana por inimigo morto", "mana per enemy k")
                .on(MARTIAL | CASTER | GLOVES | QUIVERS | RINGS),
            o("lifeleech", "Leech Physical Damage as Life", "Dano roubado como vida", "leech.*life")
                .on(MARTIAL | GLOVES | RINGS),
            o("manaleech", "Leech Physical Damage as Mana", "Dano roubado como mana", "leech.*mana")
                .on(MARTIAL | GLOVES | RINGS),
            o("liferecoup", "Damage Recouped as Life", "Dano recuperado como vida", "ped as life").on(AMULETS),
            o("manarecoup", "Damage Recouped as Mana", "Dano recuperado como mana", "ped as mana").on(AMULETS),
        ],
    },
    VendorGroup {
        id: "proj",
        en: "Projectiles",
        pt: "Projéteis",
        options: &[
            o("arrow", "Additional Arrow", "Flecha adicional", "al arrow").on(BOWS | QUIVERS),
            o("bolt", "Additional bolt", "Seta adicional", "al bolt").on(CROSSBOWS),
            o("pspd", "Projectile Speed", "Velocidade de projétil", "le sp").on(QUIVERS),
            o("pierce", "Chance to Pierce", "Chance de perfurar", "pierce").on(QUIVERS),
            o("bow", "Bow: additional Projectile", "Arco: projétil adicional", "bow att").on(BOWS | QUIVERS),
            o("spell", "Spell Skills: additional Projectiles", "Magia: projéteis adicionais", "ls to fi").on(WANDS | STAVES),
        ],
    },
    VendorGroup {
        id: "inflict",
        en: "Stun & ailments",
        pt: "Atordoamento e afecções",
        options: &[
            o("stunbuild", "Stun Buildup", "Acúmulo de atordoamento", "n build").on(MELEE),
            o("stundur", "Stun Duration", "Duração do atordoamento", "un dur").on(MELEE),
            o("flamm", "Flammability Magnitude", "Intensidade de inflamabilidade", "flamm").on(CASTER),
            o("freeze", "Freeze Buildup", "Acúmulo de congelamento", "ze build").on(CASTER),
            o("shock", "Chance to Shock", "Chance de eletrificar", "to shock").on(CASTER),
            o("ailment", "Magnitude of Damaging Ailments", "Intensidade de afecções danosas", "ng ail")
                .on(DAGGERS | SWORDS1 | SWORDS2 | SPEARS | BOWS | CROSSBOWS),
            o("curse", "Curse Magnitudes", "Intensidade de maldições", "curse m").on(WANDS | STAVES),
            o("wither", "Withered Magnitude", "Intensidade de Atrofia", "withered").on(WANDS | STAVES),
            o("exposure", "Exposure Effect", "Efeito de Exposição", "exposu").on(WANDS | STAVES),
            o("decay", "Decay inflicted", "Podridão infligida", "d decay").on(WANDS | STAVES),
            o("break", "Break increased Armour", "Quebra de armadura aumentada", "break").on(SWORDS1 | SWORDS2 | MACES1 | MACES2),
        ],
    },
    // Os modificadores da 1.0 do jogo que mexem com cargas, recursos e habilidades de uma classe (16/12/2026).
    VendorGroup {
        id: "mechanics",
        en: "Charges & skill mechanics",
        pt: "Cargas e mecânicas de habilidade",
        options: &[
            o("power", "Additional Power Charge", "Carga de poder adicional", "nal pow").on(QSTAVES | WANDS | STAVES | TALISMANS),
            o("frenzy", "Additional Frenzy Charge", "Carga de frenesi adicional", "nal fren")
                .on(SWORDS1 | SWORDS2 | SPEARS | BOWS),
            o("endurance", "Additional Endurance Charge", "Carga de tolerância adicional", "nal endu")
                .on(MACES1 | MACES2 | TALISMANS),
            o("rage", "Maximum Rage", "Fúria máxima", "m rage").on(SWORDS1 | SWORDS2 | MACES1 | MACES2 | TALISMANS),
            o("glory", "Generate Glory", "Gera glória", "glory").on(SWORDS1 | SWORDS2 | MACES1 | MACES2 | TALISMANS),
            o("warcry", "Warcries Empower Attacks", "Clamores fortalecem ataques", "warcr").on(MACES1 | MACES2 | TALISMANS),
            o("aftershock", "Aftershock chance", "Chance de tremor secundário", "aftersh").on(MACES1 | MACES2),
            o("fissure", "Additional Fissure", "Fenda adicional", "fissure").on(MACES1 | MACES2),
            // O jogo em português ainda mostra esta linha em inglês (PoE2DB e site de trade, 16/12/2026).
            o("shape", "Bonuses from Shapeshifting", "Bonuses from Shapeshifting", "shapes").on(TALISMANS),
            o("grenade", "Grenade Cooldown Uses", "Usos de recarga de granada", "grenade").on(CROSSBOWS),
            o("infusion", "Maximum Elemental Infusions", "Quantidade máxima de Infusões Elementais", "infusi").on(WANDS | STAVES),
            o("darkness", "Maximum Darkness", "Máximo de Trevas", "m dark").on(DAGGERS),
            o("shade", "Shade Limit", "Limite de Penumbras", "shade").on(DAGGERS),
            o("traps", "Trap Limit", "Limite de armadilhas", "trap lim").on(TRAPS),
            // O sufixo que a 1.0.1 do jogo deu ao cetro (PoE2DB, 26/12/2026).
            o("puppet", "Puppet Master stack", "Instância de Mestre das Marionetes", "puppet").on(SCEPTRES),
        ],
    },
    VendorGroup {
        id: "onyou",
        en: "Ailments on you (reduced duration)",
        pt: "Afecções em você (duração reduzida)",
        options: &[
            o("ignite", "Ignite", "Incêndios", "nite dur").on(BODY),
            o("bleed", "Bleeding", "Sangramento", "ion of bleed").on(BODY),
            o("poison", "Poison", "Envenenamentos", "son dur").on(BODY),
            o("chill", "Chill", "Esfriamentos", "ill dur").on(BOOTS),
            o("freeze", "Freeze", "Congelamentos", "eeze dur").on(BOOTS),
            o("shock", "Shock", "Eletrificações", "ock dur").on(BOOTS),
        ],
    },
    VendorGroup {
        id: "maxres",
        en: "Maximum resistances",
        pt: "Resistências máximas",
        options: &[
            o("fire", "Maximum Fire Resistance", "Resist. máxima a fogo", "m fire").on(SHIELDS | BUCKLERS),
            o("cold", "Maximum Cold Resistance", "Resist. máxima a frio", "m cold").on(SHIELDS | BUCKLERS),
            o("light", "Maximum Lightning Resistance", "Resist. máxima a dano elétrico", "m light")
                .on(SHIELDS | BUCKLERS),
            o("chaos", "Maximum Chaos Resistance", "Resist. máxima a caos", "m chaos").on(SHIELDS | BUCKLERS),
            o("all", "All Maximum Elemental Resistances", "Todas as elementais máximas", "m ele")
                .on(SHIELDS | BUCKLERS),
        ],
    },
    VendorGroup {
        id: "flask",
        en: "Flasks & charms",
        pt: "Frascos e patuás",
        options: &[
            o("flife", "Flask Life Recovery rate", "Recuperação de vida de frasco", "k life").on(BELTS),
            o("fmana", "Flask Mana Recovery rate", "Recuperação de mana de frasco", "k mana").on(BELTS),
            o("fgain", "Flask Charges gained", "Ganho de cargas de frasco", "k charges g").on(BELTS),
            o("fused", "Reduced Flask Charges used", "Cargas de frascos usadas reduzidas", "k charges u").on(BELTS),
            o("cgain", "Charm Charges gained", "Cargas de patuá recebidas", "m charges g").on(BELTS),
            o("cused", "Reduced Charm Charges used", "Uso de cargas de patuá reduzido", "m charges u").on(BELTS),
            o("cdur", "Charm Effect Duration", "Duração do efeito de patuá", "m eff").on(BELTS),
            o("persec", "Flask charges per Second", "Cargas de frascos por segundo", "es per s").on(BELTS),
        ],
    },
    VendorGroup {
        id: "allies",
        en: "Allies in your Presence & minions",
        pt: "Aliados em sua presença e lacaios",
        options: &[
            o("dmg", "Allies: increased Damage", "Aliados: dano aumentado", "ce deal.*sed").on(SCEPTRES),
            o("phys", "Allies: added Physical Damage", "Aliados: dano físico adicionado", "ce deal.*phy").on(SCEPTRES),
            o("fire", "Allies: added Fire Damage", "Aliados: dano de fogo adicionado", "ce deal.*fire")
                .on(SCEPTRES),
            o("cold", "Allies: added Cold Damage", "Aliados: dano de frio adicionado", "ce deal.*cold")
                .on(SCEPTRES),
            o("light", "Allies: added Lightning Damage", "Aliados: dano elétrico adicionado", "ce deal.*lig")
                .on(SCEPTRES),
            o("aspd", "Allies: Attack Speed", "Aliados: velocidade de ataque", "allies.*ck sp").on(SCEPTRES),
            o("cspd", "Allies: Cast Speed", "Aliados: velocidade de conjuração", "allies.*st sp").on(SCEPTRES),
            o("crit", "Allies: Critical Hit Chance", "Aliados: chance de golpe crítico", "allies.*hit").on(SCEPTRES),
            o("critdmg", "Allies: Critical Damage Bonus", "Aliados: bônus de dano crítico", "allies.*bon")
                .on(SCEPTRES),
            o("res", "Allies: Elemental Resistances", "Aliados: resist. elementais", "allies.*l ele").on(SCEPTRES),
            o("lifereg", "Allies: Regenerate Life", "Aliados: regeneram vida", "allies.*reg").on(SCEPTRES),
            o("minlife", "Minions: maximum Life", "Lacaios: vida máxima", "minions.*m life").on(SCEPTRES),
            o("aoe", "Presence Area of Effect", "Área de efeito de presença", "nce area").on(SCEPTRES),
        ],
    },
];

/// Grupos cujas opções são modificadores: eles obedecem ao "basta um" / "todos".
const MOD_GROUPS: &[&str] = &[
    "res", "defmods", "damage", "speed", "skills", "attr", "defs", "recovery", "proj", "inflict", "onyou",
    "maxres", "flask", "allies", "other", "mechanics",
];

/// Como combinar os grupos de modificador.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModMode {
    /// Basta um deles (OU).
    #[default]
    Any,
    /// Todos (E).
    All,
}

/// O que o jogador escolheu no gerador.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VendorSelection {
    pub classes: HashSet<String>,
    /// `grupo:opção`.
    pub options: HashSet<String>,
    pub mod_mode: ModMode,
    /// Velocidade de movimento mínima. Acima de 0 já pede o modificador; 0 deixa por conta da opção dele.
    pub move_speed: i64,
    /// Nível de item mínimo; 0 desliga.
    pub min_item_level: i64,
    /// Nível exigido máximo; 0 desliga.
    pub max_req_level: i64,
}

/// A chave de uma opção na seleção.
fn option_key(group: &str, id: &str) -> String {
    format!("{group}:{id}")
}

/// Os grupos que são propriedade do item, e não modificador.
const PROPERTY_GROUPS: &[&str] = &["rarity", "defence", "props"];

/// A ordem em que a tela mostra os grupos: primeiro o que mais se procura no vendedor.
const GROUP_ORDER: &[&str] = &[
    "damage", "defmods", "res", "speed", "defs", "skills", "attr", "recovery", "other", "proj", "inflict",
    "mechanics", "onyou", "maxres", "flask", "allies", "rarity", "defence", "props",
];

/// A velocidade de movimento, a única opção que também aceita um mínimo.
const MOVE: (&str, &str) = ("speed", "move");

/// Os grupos de propriedade e de modificador, na ordem da tela.
pub fn groups_in_order() -> impl Iterator<Item = &'static VendorGroup> {
    GROUP_ORDER.iter().filter_map(|id| VENDOR_GROUPS.iter().find(|group| group.id == *id))
}

impl VendorSelection {
    pub fn has_class(&self, id: &str) -> bool {
        self.classes.contains(id)
    }

    pub fn has(&self, group: &str, id: &str) -> bool {
        self.options.contains(&option_key(group, id)) || ((group, id) == MOVE && self.move_speed > 0)
    }

    /// Procura velocidade de movimento, qualquer que seja?
    pub fn moves(&self) -> bool {
        self.has(MOVE.0, MOVE.1)
    }

    /// Escolhe o mínimo de velocidade de movimento, com 0 para qualquer valor. Escolher de novo o que já vale
    /// tira o modificador.
    pub fn pick_move(&mut self, speed: i64) {
        let off = self.moves() && self.move_speed == speed;
        self.set(MOVE.0, MOVE.1, !off);
        self.move_speed = if off { 0 } else { speed };
    }

    fn set(&mut self, group: &str, id: &str, on: bool) {
        let key = option_key(group, id);
        if on {
            self.options.insert(key);
            return;
        }
        self.options.remove(&key);
        if (group, id) == MOVE {
            self.move_speed = 0;
        }
    }

    pub fn toggle_class(&mut self, id: &str) {
        if !self.classes.remove(id) {
            self.classes.insert(id.to_owned());
        }
    }

    pub fn toggle_option(&mut self, group: &str, id: &str) {
        self.set(group, id, !self.has(group, id));
    }

    /// Todas as opções do grupo estão marcadas?
    pub fn has_all(&self, group: &VendorGroup) -> bool {
        !group.options.is_empty() && group.options.iter().all(|option| self.has(group.id, option.id))
    }

    /// Marca o grupo inteiro, ou o limpa se já estiver inteiro.
    pub fn toggle_group(&mut self, group: &VendorGroup) {
        let on = !self.has_all(group);
        for option in group.options {
            self.set(group.id, option.id, on);
        }
    }

    /// Volta ao começo. O "basta um / todos" é preferência, não escolha: fica.
    pub fn clear(&mut self) {
        *self = Self { mod_mode: self.mod_mode, ..Self::default() };
    }

    /// As classes escolhidas, na ordem da tela.
    pub fn picked_classes(&self) -> Vec<&'static VendorOption> {
        VENDOR_CLASSES
            .iter()
            .flat_map(|group| group.options)
            .filter(|option| self.has_class(option.id))
            .collect()
    }

    /// As propriedades escolhidas e depois os modificadores, com o grupo de cada um. A velocidade de movimento com
    /// mínimo fica de fora: quem mostra é o mínimo.
    pub fn picked_options(&self) -> Vec<(&'static VendorGroup, &'static VendorOption)> {
        let of = |property: bool| {
            VENDOR_GROUPS
                .iter()
                .filter(move |group| group.is_property() == property)
                .flat_map(|group| group.options.iter().map(move |option| (group, option)))
                .filter(|(group, option)| self.has(group.id, option.id))
                .filter(|(group, option)| self.move_speed == 0 || (group.id, option.id) != MOVE)
        };
        of(true).chain(of(false)).collect()
    }

    /// Com equipamento escolhido, ganha destaque o que pode vir nele. Nada é escondido nem muda de lugar.
    pub fn suggests(&self, option: &VendorOption) -> bool {
        let picked = self.picked_classes().iter().fold(0, |gear, class| gear | class.gear);
        option.gear & picked != 0
    }

    /// Nome sugerido para guardar: os equipamentos e os primeiros modificadores escolhidos.
    pub fn suggested_name(&self, names: GameNames, dict: &Dictionary) -> String {
        let classes: Vec<String> =
            self.picked_classes().into_iter().map(|option| option.name(names).to_owned()).collect();
        let mut mods: Vec<String> =
            self.picked_options().into_iter().map(|(_, option)| option.name(names).to_owned()).collect();
        if self.move_speed > 0 {
            mods.insert(0, dict.tp("regex.explain.move", &[("n", &self.move_speed.to_string())]));
        }
        let short = |list: &[String], glue: &str| match list {
            [a, b, rest @ ..] if !rest.is_empty() => format!("{a}{glue}{b} +{}", rest.len()),
            list => list.join(glue),
        };
        let parts: Vec<String> = [short(&classes, ", "), short(&mods, " + ")]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect();
        parts.join(" — ").chars().take(80).collect()
    }
}

/// A busca pronta.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VendorRegex {
    /// Cada termo, sem as aspas.
    pub terms: Vec<String>,
    /// O texto completo, pronto para colar no jogo.
    pub text: String,
    /// Passou do limite do campo de busca.
    pub over: bool,
}

/// Monta a busca do vendedor.
pub fn build_vendor_regex(sel: &VendorSelection) -> VendorRegex {
    let mut terms: Vec<String> = Vec::new();

    // Classes: um termo só, com OU entre elas.
    let classes: Vec<&str> = VENDOR_CLASSES
        .iter()
        .flat_map(|grupo| grupo.options.iter())
        .filter(|opcao| sel.classes.contains(opcao.id))
        .map(|opcao| opcao.pattern)
        .collect();
    if !classes.is_empty() {
        terms.push(classes.join("|"));
    }

    let mut modificadores: Vec<String> = Vec::new();
    for grupo in VENDOR_GROUPS {
        let escolhidos: Vec<&str> = grupo
            .options
            .iter()
            .filter(|opcao| sel.has(grupo.id, opcao.id))
            // Com um mínimo, o termo é o do mínimo, mais abaixo: ele já pede o modificador.
            .filter(|opcao| sel.move_speed <= 0 || (grupo.id, opcao.id) != MOVE)
            .map(|opcao| opcao.pattern)
            .collect();
        if escolhidos.is_empty() {
            continue;
        }
        if MOD_GROUPS.contains(&grupo.id) {
            if sel.mod_mode == ModMode::All {
                terms.extend(escolhidos.iter().map(|padrao| (*padrao).to_string()));
            } else {
                modificadores.extend(escolhidos.iter().map(|padrao| (*padrao).to_string()));
            }
        } else {
            // Raridade, defesa da base e características são propriedade, não modificador: sempre OU.
            terms.push(escolhidos.join("|"));
        }
    }

    if sel.move_speed > 0 {
        let termo = format!("{}% i.*mov", at_least(sel.move_speed));
        if sel.mod_mode == ModMode::All {
            terms.push(termo);
        } else {
            modificadores.push(termo);
        }
    }
    if !modificadores.is_empty() {
        terms.push(modificadores.join("|"));
    }
    if sel.min_item_level > 0 {
        terms.push(format!("m level: {}", at_least(sel.min_item_level)));
    }
    if sel.max_req_level > 0 {
        terms.push(format!(r"s: level {}\b", at_most(sel.max_req_level)));
    }

    let text = terms
        .iter()
        .map(|termo| format!("\"{termo}\""))
        .collect::<Vec<_>>()
        .join(" ");
    VendorRegex {
        over: text.len() > SEARCH_LIMIT,
        terms,
        text,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use crate::i18n::UiLang;

    // ── a seleção, do jeito que a tela mexe nela ──

    #[test]
    fn marcar_e_desmarcar() {
        let mut sel = VendorSelection::default();
        sel.toggle_class("boots");
        sel.toggle_option("res", "fire");
        assert!(sel.has_class("boots") && sel.has("res", "fire"));
        sel.toggle_class("boots");
        sel.toggle_option("res", "fire");
        assert_eq!(sel, VendorSelection::default());
    }

    #[test]
    fn o_grupo_inteiro_marca_e_limpa() {
        let res = VENDOR_GROUPS.iter().find(|g| g.id == "res").unwrap();
        let mut sel = VendorSelection::default();
        sel.toggle_option("res", "fire");
        sel.toggle_option("attr", "str");
        sel.toggle_group(res);
        assert!(sel.has_all(res), "faltava alguma: marca todas");
        sel.toggle_group(res);
        assert_eq!(sel.options.len(), 1, "limpa só o grupo");
        assert!(sel.has("attr", "str"));
    }

    #[test]
    fn limpar_mantem_o_basta_um_ou_todos() {
        let mut sel = VendorSelection { mod_mode: ModMode::All, move_speed: 20, min_item_level: 5, ..selecao(&["boots"], &["res:fire"]) };
        sel.clear();
        assert_eq!(sel, VendorSelection { mod_mode: ModMode::All, ..Default::default() });
    }

    /// Todo grupo é propriedade ou modificador, e os dois lados da regra concordam.
    #[test]
    fn todo_grupo_e_propriedade_ou_modificador() {
        for grupo in VENDOR_GROUPS {
            assert_ne!(grupo.is_property(), MOD_GROUPS.contains(&grupo.id), "{}", grupo.id);
        }
    }

    /// A tela mostra todo grupo, uma vez só.
    #[test]
    fn a_ordem_da_tela_tem_todos_os_grupos() {
        let mut ids: Vec<_> = groups_in_order().map(|g| g.id).collect();
        assert_eq!(ids.first(), Some(&"damage"));
        ids.sort_unstable();
        let mut todos: Vec<_> = VENDOR_GROUPS.iter().map(|g| g.id).collect();
        todos.sort_unstable();
        assert_eq!(ids, todos);
    }

    #[test]
    fn a_pesquisa_acha_nos_dois_idiomas() {
        let res = VENDOR_GROUPS.iter().find(|g| g.id == "res").unwrap();
        let acha = |q: &str| res.matching(q).into_iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(acha(" FOGO "), ["fire"]);
        assert_eq!(acha("chaos"), ["chaos"]);
        assert_eq!(acha("").len(), res.options.len());
        assert!(acha("nada disso").is_empty());
        let speed = VENDOR_GROUPS.iter().find(|g| g.id == "speed").unwrap();
        let acha = |q: &str| speed.matching(q).into_iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(acha("movement speed"), ["move", "movepen"]);
        assert_eq!(acha("movimento"), ["move", "movepen"]);
        assert_eq!(acha("critico"), ["crit", "critdmg"], "sem acento também");
        assert_eq!(acha("CRÍTICO"), ["crit", "critdmg"]);
        // Palavra do item que o nome da tela não tem.
        let rec = VENDOR_GROUPS.iter().find(|g| g.id == "recovery").unwrap();
        let acha = |q: &str| rec.matching(q).into_iter().map(|o| o.id).collect::<Vec<_>>();
        assert_eq!(acha("Leeches"), ["lifeleech", "manaleech"]);
        assert_eq!(acha("roubado como vida"), ["lifeleech"]);
        assert_eq!(acha("recouped as mana"), ["manarecoup"]);
    }

    #[test]
    fn o_destaque_segue_o_equipamento() {
        let destaca = |classes: &[&str], grupo: &str, id: &str| {
            let grupo = VENDOR_GROUPS.iter().find(|g| g.id == grupo).expect("o grupo");
            let opcao = grupo.options.iter().find(|o| o.id == id).expect("a opção");
            selecao(classes, &[]).suggests(opcao)
        };
        for (grupo, id) in [("speed", "move"), ("res", "fire"), ("defence", "ev"), ("defs", "incev"), ("attr", "str")] {
            assert!(destaca(&["boots"], grupo, id), "botas: {grupo}:{id}");
        }
        for (grupo, id) in [("speed", "aspd"), ("res", "allres"), ("onyou", "ignite"), ("flask", "fgain")] {
            assert!(!destaca(&["boots"], grupo, id), "botas: {grupo}:{id}");
        }
        assert!(destaca(&["bows"], "speed", "aspd") && destaca(&["bows"], "skills", "anyskill"));
        assert!(!destaca(&["bows"], "res", "fire") && !destaca(&["bows"], "defmods", "life"));
        assert!(destaca(&["wands"], "damage", "spelldmg") && !destaca(&["wands"], "defmods", "spirit"));
        assert!(destaca(&["rings"], "attr", "int") && !destaca(&["rings"], "defence", "ar"));
        // Dois equipamentos: o que existe em qualquer um deles.
        assert!(destaca(&["boots", "bows"], "speed", "move") && destaca(&["boots", "bows"], "speed", "aspd"));
        let nada = VendorSelection::default();
        assert!(VENDOR_GROUPS.iter().all(|g| g.options.iter().all(|o| !nada.suggests(o))));
    }

    /// Cada equipamento tem o bit dele, e só o dele.
    #[test]
    fn cada_equipamento_tem_um_bit_proprio() {
        let bits: Vec<u32> = VENDOR_CLASSES.iter().flat_map(|g| g.options).map(|o| o.gear).collect();
        assert!(bits.iter().all(|bit| bit.count_ones() == 1));
        assert_eq!(bits.iter().fold(0, |soma, bit| soma | bit).count_ones() as usize, bits.len());
    }

    // ── a velocidade de movimento, que é opção e tem mínimo ──

    #[test]
    fn a_velocidade_de_movimento_e_uma_opcao_como_as_outras() {
        let mut sel = selecao(&["boots"], &[]);
        sel.toggle_option("speed", "move");
        assert!(sel.moves() && sel.has("speed", "move"));
        assert_eq!(build_vendor_regex(&sel).text, "\"s: boo\" \"sed mov\"");
        // Com mínimo, o termo é um só.
        sel.pick_move(35);
        assert_eq!(build_vendor_regex(&sel).terms[1], r"(3[5-9]|[4-9]\d)% i.*mov");
        assert!(sel.picked_options().is_empty(), "quem mostra é o mínimo");
        // Desmarcar leva o mínimo junto.
        sel.toggle_option("speed", "move");
        assert_eq!(sel, selecao(&["boots"], &[]));
    }

    #[test]
    fn o_minimo_de_movimento_marca_e_desmarca() {
        let mut sel = VendorSelection::default();
        sel.pick_move(0);
        assert!(sel.moves() && sel.move_speed == 0, "qualquer valor");
        sel.pick_move(20);
        assert!(sel.moves() && sel.move_speed == 20);
        sel.pick_move(0);
        assert!(sel.moves() && sel.move_speed == 0, "volta a qualquer valor");
        sel.pick_move(0);
        assert_eq!(sel, VendorSelection::default(), "de novo, tira");
        sel.pick_move(30);
        sel.pick_move(30);
        assert_eq!(sel, VendorSelection::default());
        // Quem vem da biblioteca só traz o mínimo, e conta como marcado.
        let pronta = VendorSelection { move_speed: 10, ..Default::default() };
        assert!(pronta.moves());
        let mut pronta = pronta;
        pronta.toggle_option("speed", "move");
        assert_eq!(pronta, VendorSelection::default());
    }

    #[test]
    fn limpar_o_grupo_leva_o_minimo_de_movimento() {
        let grupo = VENDOR_GROUPS.iter().find(|g| g.id == "speed").unwrap();
        let mut sel = VendorSelection { move_speed: 20, ..Default::default() };
        sel.toggle_group(grupo);
        assert!(sel.has_all(grupo) && sel.move_speed == 20, "marcar não mexe no mínimo");
        sel.toggle_group(grupo);
        assert_eq!(sel, VendorSelection::default());
    }

    /// Propriedade antes de modificador, na ordem do app em Electron.
    #[test]
    fn o_resumo_lista_o_que_foi_escolhido() {
        let sel = selecao(&["rings", "boots"], &["res:fire", "rarity:rare", "other:rarity"]);
        let classes: Vec<_> = sel.picked_classes().into_iter().map(|o| o.id).collect();
        assert_eq!(classes, ["boots", "rings"]);
        let opcoes: Vec<_> = sel.picked_options().into_iter().map(|(g, o)| format!("{}:{}", g.id, o.id)).collect();
        assert_eq!(opcoes, ["rarity:rare", "res:fire", "other:rarity"]);
    }

    #[test]
    fn o_nome_sugerido_resume_a_selecao() {
        let pt = Dictionary::new(UiLang::PtBr);
        let nome = |sel: &VendorSelection| sel.suggested_name(GameNames::Pt, &pt);
        assert_eq!(nome(&VendorSelection::default()), "");
        assert_eq!(nome(&selecao(&["boots"], &[])), "Botas");
        let cheio = VendorSelection { move_speed: 20, ..selecao(&["boots", "gloves", "rings"], &["res:fire", "res:cold"]) };
        assert_eq!(nome(&cheio), "Luvas, Botas +1 — Velocidade de movimento ≥ 20% + Resist. a dano de fogo +1");
        let en = Dictionary::new(UiLang::En);
        assert_eq!(selecao(&[], &["res:fire"]).suggested_name(GameNames::En, &en), "Fire Resistance");
        let tudo = selecao(&["body", "swords1", "talismans"], &["damage:flatphys", "skills:melee", "attr:int"]);
        assert!(nome(&tudo).chars().count() <= 80);
    }

    fn selecao(classes: &[&str], opcoes: &[&str]) -> VendorSelection {
        VendorSelection {
            classes: classes.iter().map(|id| (*id).to_string()).collect(),
            options: opcoes.iter().map(|id| (*id).to_string()).collect(),
            ..VendorSelection::default()
        }
    }

    // ── nomes de gema ──

    #[test]
    fn o_nome_da_gema_vira_padrao() {
        let nomes = vec!["Fireball".to_string(), "Lightning Arrow".to_string()];
        let partes = build_gem_searches(&nomes, false);
        assert_eq!(partes, vec!["fireball|lightning.arrow"]);
        // Exato: casa só a linha do nome.
        let partes = build_gem_searches(&nomes, true);
        assert_eq!(partes, vec!["^(fireball|lightning.arrow)$"]);
    }

    #[test]
    fn nome_repetido_entra_uma_vez() {
        let nomes = vec![
            "Fireball".to_string(),
            "Fireball".to_string(),
            "Ice Shot".to_string(),
        ];
        assert_eq!(build_gem_searches(&nomes, false), vec!["fireball|ice.shot"]);
    }

    #[test]
    fn caractere_especial_do_nome_e_escapado() {
        let nomes = vec!["Volcanic Fissure (Attack)".to_string()];
        assert_eq!(
            build_gem_searches(&nomes, false),
            vec![r"volcanic.fissure.\(attack\)"]
        );
    }

    #[test]
    fn a_busca_e_dividida_para_caber_no_campo() {
        // Vinte nomes de vinte letras não cabem em 250 caracteres.
        let nomes: Vec<String> = (0..20).map(|i| format!("gema{i:016}")).collect();
        let partes = build_gem_searches(&nomes, true);
        assert!(partes.len() > 1, "tinha de dividir");
        for parte in &partes {
            assert!(parte.len() <= SEARCH_LIMIT, "{} letras: {parte}", parte.len());
            assert!(parte.starts_with("^(") && parte.ends_with(")$"));
        }
        // Nenhum nome se perde.
        let juntos = partes.join("|");
        for nome in &nomes {
            assert!(juntos.contains(&nome.to_lowercase()), "{nome} sumiu");
        }
    }

    #[test]
    fn sem_nome_nao_sai_busca() {
        assert!(build_gem_searches(&[], true).is_empty());
    }

    // ── faixas de número ──

    #[test]
    fn maior_ou_igual_a() {
        assert_eq!(at_least(0), r"\d+");
        assert_eq!(at_least(-5), r"\d+", "valor negativo não existe");
        assert_eq!(at_least(5), r"([5-9]|[1-9]\d)");
        assert_eq!(at_least(9), r"(9|[1-9]\d)");
        assert_eq!(at_least(15), r"(1[5-9]|[2-9]\d)");
        assert_eq!(at_least(20), r"(2\d|[3-9]\d)");
        assert_eq!(at_least(29), r"(29|[3-9]\d)");
        assert_eq!(at_least(85), r"(8[5-9]|9\d)");
        // A última dezena não tem "e acima": fica um padrão só, sem parênteses.
        assert_eq!(at_least(95), r"9[5-9]");
        // Passa de 99 e é limitado a 99, que vira um padrão exato.
        assert_eq!(at_least(150), "99");
    }

    #[test]
    fn menor_ou_igual_a() {
        assert_eq!(at_most(0), "[1-1]", "o mínimo é 1");
        assert_eq!(at_most(5), "[1-5]");
        assert_eq!(at_most(10), r"([1-9]|10)");
        assert_eq!(at_most(19), r"([1-9]|1[0-9])");
        assert_eq!(at_most(20), r"([1-9]|1\d|20)");
        assert_eq!(at_most(33), r"([1-9]|[1-2]\d|3[0-3])");
        assert_eq!(at_most(99), r"([1-9]|[1-8]\d|9[0-9])");
    }

    /// As faixas precisam casar com os números certos e com nada mais: o jogo usa isto para filtrar.
    #[test]
    fn as_faixas_casam_exatamente_o_que_deviam() {
        let conferir = |padrao: &str, esperado: &dyn Fn(i64) -> bool| {
            let expressao = regex::Regex::new(&format!("^(?:{padrao})$")).expect("padrão válido");
            for numero in 1..=250i64 {
                assert_eq!(
                    expressao.is_match(&numero.to_string()),
                    esperado(numero),
                    "{padrao} com {numero}"
                );
            }
        };
        conferir(&at_least(15), &|n| (15..=99).contains(&n));
        conferir(&at_least(85), &|n| (85..=99).contains(&n));
        conferir(&at_most(33), &|n| (1..=33).contains(&n));
        conferir(&at_most(10), &|n| (1..=10).contains(&n));
    }

    // ── a busca do vendedor ──

    #[test]
    fn so_classe_vira_um_termo_com_ou() {
        let busca = build_vendor_regex(&selecao(&["boots", "gloves"], &[]));
        assert_eq!(busca.terms, vec!["s: gl|s: boo"]);
        assert_eq!(busca.text, "\"s: gl|s: boo\"");
        assert!(!busca.over);
    }

    #[test]
    fn sem_escolha_a_busca_fica_vazia() {
        let busca = build_vendor_regex(&VendorSelection::default());
        assert!(busca.terms.is_empty());
        assert_eq!(busca.text, "");
        assert!(!busca.over);
    }

    #[test]
    fn modificadores_no_modo_basta_um_viram_um_termo_so() {
        let busca = build_vendor_regex(&selecao(
            &["boots"],
            &["res:fire", "res:cold", "defmods:life"],
        ));
        // Classe primeiro, depois um termo com todos os modificadores.
        assert_eq!(busca.terms.len(), 2);
        assert_eq!(busca.terms[0], "s: boo");
        assert_eq!(busca.terms[1], "re res|ld res|m life");
    }

    #[test]
    fn modificadores_no_modo_todos_viram_um_termo_cada() {
        let mut sel = selecao(&["boots"], &["res:fire", "res:cold"]);
        sel.mod_mode = ModMode::All;
        let busca = build_vendor_regex(&sel);
        assert_eq!(busca.terms, vec!["s: boo", "re res", "ld res"]);
        assert_eq!(busca.text, "\"s: boo\" \"re res\" \"ld res\"");
    }

    /// Raridade e defesa da base são propriedade, não modificador: sempre OU, mesmo no modo "todos".
    #[test]
    fn propriedade_nao_obedece_ao_modo_dos_modificadores() {
        let mut sel = selecao(&[], &["rarity:rare", "rarity:magic"]);
        sel.mod_mode = ModMode::All;
        let busca = build_vendor_regex(&sel);
        assert_eq!(busca.terms, vec!["y: r|y: m"]);
    }

    #[test]
    fn a_velocidade_de_movimento_entra_com_minimo() {
        let mut sel = selecao(&["boots"], &[]);
        sel.move_speed = 25;
        let busca = build_vendor_regex(&sel);
        assert_eq!(busca.terms[1], r"(2[5-9]|[3-9]\d)% i.*mov");
    }

    #[test]
    fn nivel_de_item_e_nivel_exigido() {
        let mut sel = selecao(&["boots"], &[]);
        sel.min_item_level = 65;
        sel.max_req_level = 33;
        let busca = build_vendor_regex(&sel);
        assert_eq!(busca.terms[1], r"m level: (6[5-9]|[7-9]\d)");
        assert_eq!(busca.terms[2], r"s: level ([1-9]|[1-2]\d|3[0-3])\b");
    }

    #[test]
    fn busca_grande_demais_avisa() {
        // Todas as classes e todos os modificadores no modo "todos".
        let todas: Vec<&str> = VENDOR_CLASSES
            .iter()
            .flat_map(|grupo| grupo.options.iter().map(|opcao| opcao.id))
            .collect();
        let todos: Vec<String> = VENDOR_GROUPS
            .iter()
            .flat_map(|grupo| {
                grupo
                    .options
                    .iter()
                    .map(move |opcao| format!("{}:{}", grupo.id, opcao.id))
            })
            .collect();
        let sel = VendorSelection {
            classes: todas.iter().map(|id| (*id).to_string()).collect(),
            options: todos.into_iter().collect(),
            mod_mode: ModMode::All,
            ..VendorSelection::default()
        };
        let busca = build_vendor_regex(&sel);
        assert!(busca.over, "{} letras", busca.text.len());
    }

    #[test]
    fn as_opcoes_tem_id_unico_e_nome_nos_dois_idiomas() {
        let mut vistos = HashSet::new();
        for grupo in VENDOR_CLASSES.iter().chain(VENDOR_GROUPS) {
            assert!(vistos.insert(grupo.id), "grupo repetido: {}", grupo.id);
            let mut dentro = HashSet::new();
            for opcao in grupo.options {
                assert!(
                    dentro.insert(opcao.id),
                    "opção repetida em {}: {}",
                    grupo.id,
                    opcao.id
                );
                assert!(!opcao.en.is_empty(), "{} sem inglês", opcao.id);
                assert!(!opcao.pt.is_empty(), "{} sem português", opcao.id);
                assert!(!opcao.pattern.is_empty(), "{} sem padrão", opcao.id);
            }
        }
    }

    /// Os padrões vão para o campo de busca do jogo, que aceita expressão: todos têm de ser válidos.
    #[test]
    fn todos_os_padroes_sao_expressoes_validas() {
        for grupo in VENDOR_CLASSES.iter().chain(VENDOR_GROUPS) {
            for opcao in grupo.options {
                assert!(
                    regex::Regex::new(opcao.pattern).is_ok(),
                    "{} tem padrão inválido: {}",
                    opcao.id,
                    opcao.pattern
                );
            }
        }
    }

    /// O padrão de uma classe acha a linha `Item Class:` dela e de nenhuma outra. Com as classes da 1.0, o `s: cr` das
    /// Bestas acharia os Crest Shields, e o `s: ta` dos Talismãs, os Targes.
    #[test]
    fn o_padrao_de_uma_classe_so_acha_a_classe_dela() {
        let opcoes: Vec<&VendorOption> = VENDOR_CLASSES.iter().flat_map(|grupo| grupo.options).collect();
        for opcao in &opcoes {
            let padrao = regex::RegexBuilder::new(opcao.pattern).case_insensitive(true).build().expect("padrão válido");
            for outra in &opcoes {
                let linha = format!("Item Class: {}", outra.en);
                assert_eq!(padrao.is_match(&linha), opcao.id == outra.id, "{} ({}) em {linha}", opcao.id, opcao.pattern);
            }
        }
    }
}
