//! Lê o texto que o PoE 2 põe na área de transferência quando o jogador copia um item.
//!
//! Porte de `item-parser.ts`.
//!
//! - **Ctrl+C**: texto básico, sem tier nem faixa.
//! - **Ctrl+Alt+C**: texto avançado, com cabeçalho `{ Prefix Modifier "Nome" (Tier: 3) — Tags }` e
//!   faixas `45(40-49)`, que é o que permite mostrar a qualidade da rolagem.
//!
//! O texto copiado vem no idioma do cliente do jogo. Este módulo lê o formato **em inglês**; item
//! copiado de um cliente em português passa primeiro pelo [`crate::item::lang`].

pub mod card;
pub mod lang;

use std::sync::LazyLock;

use regex::Regex;

/// Linha que separa as seções do item.
static SEPARADOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-{8}$").expect("padrão fixo"));

/// Cabeçalho de modificador do Ctrl+Alt+C, em qualquer combinação:
/// `{ Prefix Modifier "Nome" (Tier: 1) — Tags }`, `{ Crafted Suffix Modifier "of X" }`,
/// `{ Desecrated Prefix Modifier … }`, `{ Implicit Modifier — Charm }`, `{ Unique Modifier }`…
///
/// A palavra `Modifier` é opcional porque a melhoria vem só como `{ Enhancement }` — o app em Electron
/// exige a palavra, então nesse caso o cabeçalho inteiro deixa de casar e a melhoria vira um
/// explícito sem nome.
///
/// O trecho entre parênteses é lido por inteiro e o tier sai dele depois. O jogo escreve cinco
/// formas — `(Tier: #)`, `(Rank: #)`, `(Lvl: #)`, `(Tier: #, Lvl: #)` e `(Rank: #, Lvl: #)` — e o app
/// atual só entende as duas primeiras: com as outras, o cabeçalho inteiro deixa de casar e o
/// modificador perde nome e tier.
static CABECALHO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)^\{\s*([A-Za-z ]*?)\s*(?:Modifier)?(?:\s+"([^"]+)")?(?:\s*\(([^)]*)\))?(?:\s*—\s*(.+?))?\s*\}$"#,
    )
    .expect("padrão fixo")
});

/// O tier dentro do trecho entre parênteses do cabeçalho.
static TIER_NO_CABECALHO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:Tier|Rank)\s*:\s*(\d+)").expect("padrão fixo"));

/// Valor com faixa: `45(40-49)`, `+12(8—15)`, `+20(-40-+40)` (o jogo repete o `+` do texto no máximo).
static FAIXA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([+-]?\d+(?:\.\d+)?)\(([+-]?\d+(?:\.\d+)?)[-–]([+-]?\d+(?:\.\d+)?)\)").expect("padrão fixo")
});

/// Marca no fim da linha no texto básico: `… (implicit)`.
static MARCA_NO_FIM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s\((implicit|rune|enchant|desecrated|crafted|fractured)\)$").expect("padrão fixo")
});

static E_ITEM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^Item Class: ").expect("padrão fixo"));
/// Estado do item, cada um numa seção só dele.
///
/// `Twice Corrupted` existe no jogo e o app em Electron não conhece: o item acaba marcado como **não**
/// corrompido, e a busca de preço então procura item sem corrupção — justo o contrário do que o
/// jogador tem na mão.
static ESTADO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Corrupted|Twice Corrupted|Unidentified|Mirrored)$").expect("padrão fixo")
});
static NOME_OU_RARIDADE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(Item Class|Rarity): ").expect("padrão fixo"));
/// Aviso que o jogo põe no cabeçalho quando o personagem não alcança as exigências do item. Fica
/// na mesma seção dos nomes, antes deles — o app em Electron o toma pelo nome do item.
static NAO_UTILIZAVEL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^You cannot use this item").expect("padrão fixo"));
static EXIGENCIA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Level|Str|Dex|Int|Strength|Dexterity|Intelligence): (\d+)").expect("padrão fixo")
});
static NIVEL_EXIGIDO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"Level (\d+)").expect("padrão fixo"));
static ATRIBUTO_EXIGIDO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)\s+(Str|Dex|Int)").expect("padrão fixo"));
static PROPRIEDADE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^:]+):\s*(.+)$").expect("padrão fixo"));
static ENTRE_PARENTESES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*\((augmented|unmet)\)").expect("padrão fixo"));
static SEM_ESCALA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+—\s+Unscalable Value$").expect("padrão fixo"));
static LINHA_DE_MOD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\d|\(implicit\)|\(rune\)|\(enchant\)").expect("padrão fixo"));

/// Classes cuja página de modificadores no poe2db é dividida pelo atributo da defesa. Os escudos saíram daqui com a
/// 1.0 do jogo: viraram três classes (Tower Shields, Crest Shields e Targes), cada uma com a página dela.
static CLASSES_DE_DEFESA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Body Armours|Helmets|Gloves|Boots)$").expect("padrão fixo")
});
static TEM_ARMADURA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^Armour").expect("padrão fixo"));
static TEM_EVASAO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^Evasion").expect("padrão fixo"));
static TEM_ESCUDO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^Energy Shield").expect("padrão fixo"));

/// Que tipo de modificador é.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModKind {
    Prefix,
    Suffix,
    Implicit,
    Unique,
    Rune,
    Enchant,
    Desecrated,
    /// Modificador sem cabeçalho (texto básico) ou de tipo desconhecido.
    #[default]
    Explicit,
}

/// De onde o modificador veio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModOrigin {
    Crafted,
    Desecrated,
    Fractured,
    Essence,
    Corrupted,
}

/// Um pedaço de linha de modificador: texto puro, ou um número com a faixa em que ele rolou.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModPart {
    /// Texto, quando o pedaço é texto.
    pub text: Option<String>,
    pub value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    /// O número exatamente como apareceu (`+12`), para mostrar na tela sem recalcular.
    pub shown: Option<String>,
}

impl ModPart {
    /// O que aparece na tela: o texto, ou o número como veio.
    pub fn display(&self) -> &str {
        self.text
            .as_deref()
            .or(self.shown.as_deref())
            .unwrap_or_default()
    }
}

/// Um modificador do item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemMod {
    pub kind: ModKind,
    pub origin: Option<ModOrigin>,
    /// Nome do afixo (`"of the Brute"`), só no texto avançado.
    pub name: Option<String>,
    pub tier: Option<u32>,
    pub tags: Option<String>,
    /// Cada linha do modificador, em pedaços.
    pub lines: Vec<Vec<ModPart>>,
    /// Média da qualidade da rolagem (0 a 1) nos valores com faixa.
    pub roll: Option<f64>,
}

impl ItemMod {
    /// As linhas do modificador remontadas em texto.
    pub fn text_lines(&self) -> Vec<String> {
        self.lines
            .iter()
            .map(|pedacos| pedacos.iter().map(ModPart::display).collect())
            .collect()
    }
}

/// Um rótulo com valor (`Armour: 120`, `Str: 30`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labeled {
    pub label: String,
    pub value: String,
}

/// O item inteiro, do jeito que o texto do jogo descreve.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedItem {
    pub item_class: String,
    /// Como vem no texto (`Rare`, `Unique`, `Currency`…).
    pub rarity: String,
    pub name: String,
    pub base: String,
    pub item_level: Option<u32>,
    pub quality: Option<u32>,
    pub level_req: Option<u32>,
    /// Atributos exigidos (`Str`, `Dex`, `Int`).
    pub attrs: Vec<Labeled>,
    /// Propriedades do item (defesa, dano, tier do waystone…).
    pub properties: Vec<Labeled>,
    pub sockets: Option<String>,
    pub mods: Vec<ItemMod>,
    pub corrupted: bool,
    pub unidentified: bool,
    pub mirrored: bool,
    /// Veio do Ctrl+Alt+C (com tier e faixa).
    pub advanced: bool,
    pub prefixes: usize,
    pub suffixes: usize,
    pub max_affixes: usize,
}

impl ParsedItem {
    /// Propriedade pelo rótulo.
    pub fn property(&self, label: &str) -> Option<&str> {
        self.properties
            .iter()
            .find(|propriedade| propriedade.label == label)
            .map(|propriedade| propriedade.value.as_str())
    }
}

/// Lê o texto copiado. `None` quando não é um item do PoE 2.
pub fn parse_item(raw: &str) -> Option<ParsedItem> {
    let text = raw.replace('\r', "");
    let text = text.trim();
    if !E_ITEM.is_match(text) {
        return None;
    }

    let mut sections: Vec<Vec<&str>> = vec![Vec::new()];
    for line in text.lines() {
        let line = line.trim();
        if SEPARADOR.is_match(line) {
            sections.push(Vec::new());
        } else if let Some(atual) = sections.last_mut() {
            atual.push(line);
        }
    }
    sections.retain(|secao| !secao.is_empty());

    let head: &[&str] = sections.first().map_or(&[], Vec::as_slice);
    let campo = |chave: &str| -> String {
        let prefixo = format!("{chave}: ");
        head.iter()
            .find(|linha| linha.starts_with(&prefixo))
            .map_or(String::new(), |linha| linha[prefixo.len()..].to_string())
    };
    let nomes: Vec<&&str> = head
        .iter()
        .filter(|linha| !NOME_OU_RARIDADE.is_match(linha) && !NAO_UTILIZAVEL.is_match(linha))
        .collect();

    // Quando o aviso de inutilizável é a única coisa no cabeçalho, o jogo põe o nome na seção
    // seguinte, sozinho. É o caso de uma aljava de nível 8 num personagem de nível 1.
    let nome_na_proxima_secao = nomes.is_empty().then(|| {
        sections
            .get(1)
            .filter(|secao| secao.len() == 1 && !secao[0].contains(':'))
            .map(|secao| secao[0].to_string())
    });

    let mut item = ParsedItem {
        item_class: campo("Item Class"),
        rarity: campo("Rarity"),
        name: nomes.first().map_or_else(
            || nome_na_proxima_secao.flatten().unwrap_or_default(),
            |l| (**l).to_string(),
        ),
        base: nomes.get(1).map_or(String::new(), |l| (**l).to_string()),
        ..ParsedItem::default()
    };

    // As propriedades vêm antes do `Item Level`; depois dele começam os modificadores.
    let mut depois_do_nivel = false;
    for secao in sections.iter().skip(1) {
        let primeira = secao[0];

        if secao.len() == 1 && ESTADO.is_match(primeira) {
            match primeira {
                "Corrupted" | "Twice Corrupted" => item.corrupted = true,
                "Unidentified" => item.unidentified = true,
                _ => item.mirrored = true,
            }
            continue;
        }
        if let Some(resto) = primeira.strip_prefix("Item Level: ") {
            item.item_level = int_prefix(resto);
            depois_do_nivel = true;
            continue;
        }
        if primeira == "Requirements:" || primeira.starts_with("Requires ") {
            for linha in &secao[1..] {
                let Some(achado) = EXIGENCIA.captures(linha) else {
                    continue;
                };
                let (rotulo, valor) = (&achado[1], &achado[2]);
                if rotulo == "Level" {
                    item.level_req = valor.parse().ok();
                } else {
                    item.attrs.push(Labeled {
                        // `Strength` e `Str` viram o mesmo rótulo curto.
                        label: rotulo.chars().take(3).collect(),
                        value: valor.to_string(),
                    });
                }
            }
            continue;
        }
        // Formato do PoE 2 numa linha só: `Requires: Level 55, 30 Str, 20 Int`.
        if let Some(resto) = primeira.strip_prefix("Requires: ") {
            for parte in resto.split(',') {
                if let Some(achado) = NIVEL_EXIGIDO.captures(parte) {
                    item.level_req = achado[1].parse().ok();
                } else if let Some(achado) = ATRIBUTO_EXIGIDO.captures(parte) {
                    item.attrs.push(Labeled {
                        label: achado[2].to_string(),
                        value: achado[1].to_string(),
                    });
                }
            }
            continue;
        }
        if let Some(resto) = primeira.strip_prefix("Sockets: ") {
            item.sockets = Some(resto.trim().to_string());
            continue;
        }
        if primeira.starts_with("Note: ") {
            continue;
        }

        // Seção de modificadores avançados (Ctrl+Alt+C).
        if secao.iter().any(|linha| linha.starts_with('{')) {
            item.advanced = true;
            let mut tem_mod_aberto = false;
            for linha in secao {
                if let Some(achado) = CABECALHO.captures(linha) {
                    let (kind, origin) = header_kind(achado.get(1).map_or("", |g| g.as_str()));
                    item.mods.push(ItemMod {
                        kind,
                        origin,
                        name: achado.get(2).map(|g| g.as_str().to_string()),
                        tier: achado
                            .get(3)
                            .and_then(|g| TIER_NO_CABECALHO.captures(g.as_str()))
                            .and_then(|tier| tier[1].parse().ok()),
                        tags: achado.get(4).map(|g| g.as_str().to_string()),
                        lines: Vec::new(),
                        roll: None,
                    });
                    tem_mod_aberto = true;
                    continue;
                }
                if linha.starts_with('{') && linha.ends_with('}') {
                    // Cabeçalho num formato que ainda não conhecemos: abre um modificador vazio para
                    // o texto não vazar para o anterior.
                    item.mods.push(ItemMod::default());
                    tem_mod_aberto = true;
                    continue;
                }
                // Texto explicativo do jogo.
                if linha.starts_with('(') && linha.ends_with(')') {
                    continue;
                }
                if !tem_mod_aberto {
                    // Linha de modificador antes de qualquer cabeçalho: não se descarta.
                    item.mods.push(ItemMod::default());
                    tem_mod_aberto = true;
                }
                let sem_escala = SEM_ESCALA.replace(linha, "");
                let (texto, _) = clean_suffix(&sem_escala);
                let (pedacos, rolagens) = parse_line(&texto);
                let Some(atual) = item.mods.last_mut() else {
                    continue;
                };
                atual.lines.push(pedacos);
                if !rolagens.is_empty() {
                    let quantas = atual.lines.len() as f64;
                    let media: f64 = rolagens.iter().sum::<f64>() / rolagens.len() as f64;
                    // Média corrida: cada linha pesa igual no total do modificador.
                    atual.roll =
                        Some((atual.roll.unwrap_or(0.0) * (quantas - 1.0) + media) / quantas);
                }
            }
            continue;
        }

        // Propriedades, antes do `Item Level`: `Armour: 120 (augmented)`.
        if !depois_do_nivel {
            for linha in secao {
                let Some(achado) = PROPRIEDADE.captures(linha) else {
                    continue;
                };
                let label = achado[1].to_string();
                let value = ENTRE_PARENTESES.replace_all(&achado[2], "").to_string();
                if label == "Quality" {
                    item.quality = int_prefix(&value.chars().filter(char::is_ascii_digit).collect::<String>());
                } else {
                    item.properties.push(Labeled { label, value });
                }
            }
            continue;
        }

        // Ctrl+C básico: linhas de modificador sem cabeçalho. No jewel mágico ou raro basta uma linha com número: há
        // modificador sem nenhum ("Upgrades Radius to Large"), e o rodapé dele não tem número. No resto a seção toda
        // precisa ter: o texto de ambientação dos únicos não é modificador, e os waystones avisam "não lido" por aí.
        let de_mod = |linha: &&str| LINHA_DE_MOD.is_match(linha);
        let jewel = item.item_class == "Jewels" && matches!(item.rarity.as_str(), "Magic" | "Rare");
        if secao.iter().all(de_mod) || (jewel && secao.iter().any(de_mod)) {
            for linha in secao {
                let (texto, kind) = clean_suffix(linha);
                let (pedacos, _) = parse_line(&texto);
                item.mods.push(ItemMod {
                    kind: kind.unwrap_or(if item.rarity == "Unique" {
                        ModKind::Unique
                    } else {
                        ModKind::Explicit
                    }),
                    lines: vec![pedacos],
                    ..ItemMod::default()
                });
            }
        }
    }

    item.prefixes = item
        .mods
        .iter()
        .filter(|modificador| modificador.kind == ModKind::Prefix)
        .count();
    item.suffixes = item
        .mods
        .iter()
        .filter(|modificador| modificador.kind == ModKind::Suffix)
        .count();
    item.max_affixes = match item.rarity.as_str() {
        "Rare" => 3,
        "Magic" => 1,
        _ => 0,
    };
    if item.rarity == "Magic" && item.base.is_empty() {
        item.base = magic_base(&item);
    }
    Some(item)
}

/// Que tipo e que origem o cabeçalho descreve.
fn header_kind(words: &str) -> (ModKind, Option<ModOrigin>) {
    let w = words.to_lowercase();
    // `corrupt` pega `Corrupted` e `Corruption` (o cabeçalho da melhoria de corrupção).
    let origin = if w.contains("crafted") || w.contains("master") {
        Some(ModOrigin::Crafted)
    } else if w.contains("desecrated") {
        Some(ModOrigin::Desecrated)
    } else if w.contains("fractured") {
        Some(ModOrigin::Fractured)
    } else if w.contains("essence") {
        Some(ModOrigin::Essence)
    } else if w.contains("corrupt") {
        Some(ModOrigin::Corrupted)
    } else {
        None
    };
    let kind = if w.contains("prefix") {
        ModKind::Prefix
    } else if w.contains("suffix") {
        ModKind::Suffix
    } else if w.contains("implicit") {
        ModKind::Implicit
    } else if w.contains("unique") {
        ModKind::Unique
    } else if w.contains("rune") {
        ModKind::Rune
    } else if w.contains("enchant") || w.contains("enhancement") {
        ModKind::Enchant
    } else if origin == Some(ModOrigin::Desecrated) {
        ModKind::Desecrated
    } else {
        ModKind::Explicit
    };
    (kind, origin)
}

/// Separa a linha em texto e números com faixa, e devolve a qualidade de cada rolagem (0 a 1).
fn parse_line(line: &str) -> (Vec<ModPart>, Vec<f64>) {
    let mut pedacos = Vec::new();
    let mut rolagens = Vec::new();
    let mut fim_anterior = 0;
    for achado in FAIXA.captures_iter(line) {
        let inteiro = achado.get(0).expect("grupo 0 existe sempre");
        if inteiro.start() > fim_anterior {
            pedacos.push(ModPart {
                text: Some(line[fim_anterior..inteiro.start()].to_string()),
                ..ModPart::default()
            });
        }
        let value: f64 = achado[1].parse().unwrap_or_default();
        let min: f64 = achado[2].parse().unwrap_or_default();
        let max: f64 = achado[3].parse().unwrap_or_default();
        pedacos.push(ModPart {
            value: Some(value),
            min: Some(min),
            max: Some(max),
            shown: Some(achado[1].to_string()),
            ..ModPart::default()
        });
        if max != min {
            let qualidade = if min * max < 0.0 {
                // A faixa passa pelo zero (`+20(-40-+40)`): em módulo, os dois extremos seriam iguais.
                (value - min) / (max - min)
            } else {
                // Em módulo, porque mod negativo (`-15(-20--10)`) rola para o mesmo lado.
                (value.abs() - min.abs()) / (max.abs() - min.abs())
            };
            rolagens.push(qualidade.clamp(0.0, 1.0));
        }
        fim_anterior = inteiro.end();
    }
    if fim_anterior < line.len() {
        pedacos.push(ModPart {
            text: Some(line[fim_anterior..].to_string()),
            ..ModPart::default()
        });
    }
    (pedacos, rolagens)
}

/// Tira a marca do fim da linha do texto básico e diz que tipo ela indicava.
fn clean_suffix(line: &str) -> (String, Option<ModKind>) {
    let Some(achado) = MARCA_NO_FIM.captures(line) else {
        return (line.to_string(), None);
    };
    let inteiro = achado.get(0).expect("grupo 0 existe sempre");
    let marca = achado[1].to_lowercase();
    let kind = match marca.as_str() {
        // `crafted` e `fractured` são origem, não tipo: a linha continua sendo um explícito.
        "crafted" | "fractured" => ModKind::Explicit,
        "implicit" => ModKind::Implicit,
        "rune" => ModKind::Rune,
        "enchant" => ModKind::Enchant,
        _ => ModKind::Desecrated,
    };
    (line[..inteiro.start()].to_string(), Some(kind))
}

/// Item mágico tem uma linha de nome só (`Prefixo Base of Sufixo`): tira os nomes dos afixos.
fn magic_base(item: &ParsedItem) -> String {
    let mut base = item.name.clone();
    for modificador in &item.mods {
        let Some(nome) = &modificador.name else {
            continue;
        };
        if modificador.kind == ModKind::Prefix {
            if let Some(resto) = base.strip_prefix(&format!("{nome} ")) {
                base = resto.to_string();
            }
        }
        if modificador.kind == ModKind::Suffix {
            if let Some(resto) = base.strip_suffix(&format!(" {nome}")) {
                base = resto.to_string();
            }
        }
    }
    base.trim().to_string()
}

/// Página de modificadores do poe2db para o item: `Body Armours_dex`, `Helmets_str_int`, `Bows`…
///
/// A defesa diz o atributo: armadura = força, evasão = destreza, escudo de energia = inteligência.
///
/// O espaço fica: quem monta o endereço troca espaço por `_` (é o que o app em Electron faz em
/// `item-info.component.ts`), então o nome sai daqui igual ao do app de hoje.
pub fn modifiers_page(item: &ParsedItem) -> String {
    let classe = item.item_class.trim();
    if classe.is_empty() {
        return String::new();
    }
    if !CLASSES_DE_DEFESA.is_match(classe) {
        return classe.to_string();
    }
    let tem = |padrao: &Regex| {
        item.properties
            .iter()
            .any(|propriedade| padrao.is_match(&propriedade.label))
    };
    let atributos: Vec<&str> = [
        (tem(&TEM_ARMADURA), "str"),
        (tem(&TEM_EVASAO), "dex"),
        (tem(&TEM_ESCUDO), "int"),
    ]
    .into_iter()
    .filter_map(|(tem, sigla)| tem.then_some(sigla))
    .collect();
    if atributos.is_empty() {
        classe.to_string()
    } else {
        format!("{classe}_{}", atributos.join("_"))
    }
}

/// Número no começo do texto, como o `parseInt` do JavaScript: para no primeiro não-dígito.
fn int_prefix(text: &str) -> Option<u32> {
    let digitos: String = text
        .trim_start()
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digitos.parse().ok()
}

// ─────────────────────────────── testes ───────────────────────────────
//
// Os itens daqui estão escritos no formato que o jogo usa e que o próprio app já escreve em
// `craft.component.ts` ao copiar um item: cabeçalho, `--------` entre as seções, `(rune)`/`(fractured)`
// no fim da linha no texto básico, e `{ … Modifier … }` no texto avançado.

#[cfg(test)]
mod testes {
    use super::*;

    /// Peça rara copiada com Ctrl+Alt+C: tem tier, faixa e nome de afixo.
    const RARO_AVANCADO: &str = "\
Item Class: Body Armours
Rarity: Rare
Dread Shelter
Advanced Studded Vest
--------
Evasion Rating: 240 (augmented)
--------
Requires: Level 45, 60 Dex
--------
Sockets: S S
--------
Item Level: 52
--------
{ Prefix Modifier \"Fencer's\" (Tier: 3) — Defences }
+45(40-49) to Evasion Rating
{ Suffix Modifier \"of the Brute\" (Tier: 5) — Attribute }
+8(5-8) to Strength
--------
Corrupted";

    /// A mesma peça copiada com Ctrl+C: sem tier, sem faixa, com marca no fim da linha.
    const RARO_BASICO: &str = "\
Item Class: Body Armours
Rarity: Rare
Dread Shelter
Advanced Studded Vest
--------
Evasion Rating: 240
--------
Item Level: 52
--------
+12 to Dexterity (rune)
--------
+45 to Evasion Rating
+8 to Strength";

    #[test]
    fn texto_que_nao_e_item_nao_vira_nada() {
        assert!(parse_item("").is_none());
        assert!(parse_item("oi").is_none());
        assert!(parse_item("Rarity: Rare\nUm nome").is_none());
    }

    #[test]
    fn le_o_cabecalho_do_item() {
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        assert_eq!(item.item_class, "Body Armours");
        assert_eq!(item.rarity, "Rare");
        assert_eq!(item.name, "Dread Shelter");
        assert_eq!(item.base, "Advanced Studded Vest");
        assert_eq!(item.item_level, Some(52));
        assert_eq!(item.sockets.as_deref(), Some("S S"));
        assert!(item.corrupted);
        assert!(!item.unidentified);
        assert!(!item.mirrored);
        assert!(item.advanced);
        assert_eq!(item.max_affixes, 3);
    }

    #[test]
    fn le_a_defesa_e_as_exigencias() {
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        assert_eq!(item.property("Evasion Rating"), Some("240"));
        assert_eq!(item.level_req, Some(45));
        assert_eq!(
            item.attrs,
            vec![Labeled {
                label: "Dex".into(),
                value: "60".into()
            }]
        );
    }

    #[test]
    fn as_exigencias_em_varias_linhas_tambem() {
        let texto = "\
Item Class: Bows
Rarity: Rare
Arco
Base
--------
Requirements:
Level: 45
Strength: 30
Int: 20
--------
Item Level: 50";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.level_req, Some(45));
        assert_eq!(item.attrs.len(), 2);
        // `Strength` vira `Str`, como no app em Electron.
        assert_eq!(item.attrs[0].label, "Str");
        assert_eq!(item.attrs[0].value, "30");
        assert_eq!(item.attrs[1].label, "Int");
    }

    #[test]
    fn le_os_modificadores_avancados_com_tier_e_nome() {
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        assert_eq!(item.mods.len(), 2);
        assert_eq!(item.prefixes, 1);
        assert_eq!(item.suffixes, 1);

        let prefixo = &item.mods[0];
        assert_eq!(prefixo.kind, ModKind::Prefix);
        assert_eq!(prefixo.name.as_deref(), Some("Fencer's"));
        assert_eq!(prefixo.tier, Some(3));
        assert_eq!(prefixo.tags.as_deref(), Some("Defences"));
        assert_eq!(prefixo.origin, None);
        assert_eq!(prefixo.text_lines(), vec!["+45 to Evasion Rating"]);

        let sufixo = &item.mods[1];
        assert_eq!(sufixo.kind, ModKind::Suffix);
        assert_eq!(sufixo.name.as_deref(), Some("of the Brute"));
        assert_eq!(sufixo.tier, Some(5));
    }

    #[test]
    fn a_faixa_vira_numero_minimo_e_maximo() {
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        let pedacos = &item.mods[0].lines[0];
        assert_eq!(pedacos.len(), 2);
        assert_eq!(pedacos[0].value, Some(45.0));
        assert_eq!(pedacos[0].min, Some(40.0));
        assert_eq!(pedacos[0].max, Some(49.0));
        assert_eq!(pedacos[0].shown.as_deref(), Some("+45"));
        assert_eq!(pedacos[1].text.as_deref(), Some(" to Evasion Rating"));
    }

    #[test]
    fn a_qualidade_da_rolagem_vai_de_zero_a_um() {
        // 45 numa faixa de 40 a 49: cinco nonos do caminho.
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        let rolagem = item.mods[0].roll.expect("o prefixo tem faixa");
        assert!((rolagem - 5.0 / 9.0).abs() < 1e-9, "deu {rolagem}");
        // O sufixo rolou no máximo.
        assert_eq!(item.mods[1].roll, Some(1.0));
    }

    #[test]
    fn mod_de_duas_linhas_tira_a_media_das_rolagens() {
        let texto = "\
Item Class: Bows
Rarity: Rare
Arco
Base
--------
Item Level: 50
--------
{ Prefix Modifier \"Teste\" (Tier: 1) }
+10(10-10) to Strength
+5(0-10) to Dexterity";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods.len(), 1);
        assert_eq!(item.mods[0].lines.len(), 2);
        // A primeira linha não tem faixa de verdade (10 a 10) e não entra na conta; a segunda rolou
        // na metade. A média corrida do app em Electron dá 0,25.
        assert_eq!(item.mods[0].roll, Some(0.25));
    }

    #[test]
    fn mod_negativo_rola_para_o_mesmo_lado() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
{ Suffix Modifier \"of Ruin\" (Tier: 1) }
-15(-20--10)% to Fire Resistance";
        let item = parse_item(texto).expect("é um item");
        let pedacos = &item.mods[0].lines[0];
        assert_eq!(pedacos[0].value, Some(-15.0));
        assert_eq!(pedacos[0].min, Some(-20.0));
        assert_eq!(pedacos[0].max, Some(-10.0));
        // Em módulo: 15 entre 10 e 20 é a metade.
        assert_eq!(item.mods[0].roll, Some(0.5));
    }

    /// O jogo repete o sinal do texto no máximo: `+#%` de -40 a 40 sai `(-40-+40)`, e `#%` de -25 a 25, `(-25-25)`. As
    /// duas passam pelo zero, e a rolagem é a distância do mínimo: em módulo, os dois extremos seriam iguais.
    #[test]
    fn a_faixa_que_passa_pelo_zero_e_lida_com_e_sem_o_mais() {
        let rolagem = |linha: &str| {
            let (pedacos, rolagens) = parse_line(linha);
            (pedacos[0].value, pedacos[0].min, pedacos[0].max, rolagens)
        };
        let lida = |valor, min, max, qualidade| (Some(valor), Some(min), Some(max), vec![qualidade]);
        assert_eq!(rolagem("+20(-40-+40)% to Fire Resistance"), lida(20.0, -40.0, 40.0, 0.75));
        assert_eq!(rolagem("-40(-40-+40)% to Fire Resistance"), lida(-40.0, -40.0, 40.0, 0.0));
        assert_eq!(rolagem("+40(-40-+40)% to Fire Resistance"), lida(40.0, -40.0, 40.0, 1.0));
        assert_eq!(rolagem("0(-25-25)% increased Rarity of Items found"), lida(0.0, -25.0, 25.0, 0.5));
        assert_eq!(rolagem("25(-25-25)% increased Rarity of Items found"), lida(25.0, -25.0, 25.0, 1.0));
    }

    #[test]
    fn no_texto_basico_a_marca_do_fim_diz_o_tipo() {
        let item = parse_item(RARO_BASICO).expect("é um item");
        assert!(!item.advanced);
        assert_eq!(item.mods.len(), 3);
        assert_eq!(item.mods[0].kind, ModKind::Rune);
        assert_eq!(item.mods[0].text_lines(), vec!["+12 to Dexterity"]);
        // Sem marca, é um explícito comum.
        assert_eq!(item.mods[1].kind, ModKind::Explicit);
        assert_eq!(item.mods[2].kind, ModKind::Explicit);
        // Sem cabeçalho não há prefixo nem sufixo contados.
        assert_eq!(item.prefixes, 0);
        assert_eq!(item.suffixes, 0);
    }

    /// `crafted` e `fractured` dizem de onde o mod veio, não que tipo ele é.
    #[test]
    fn marca_de_origem_nao_muda_o_tipo() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
+10 to Strength (fractured)
+5 to Dexterity (crafted)
+3 to Intelligence (implicit)";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods[0].kind, ModKind::Explicit);
        assert_eq!(item.mods[1].kind, ModKind::Explicit);
        assert_eq!(item.mods[2].kind, ModKind::Implicit);
    }

    #[test]
    fn a_origem_vem_do_cabecalho() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
{ Crafted Prefix Modifier \"Artesão\" }
+10(5-15) to Strength
{ Desecrated Suffix Modifier }
+1(1-2) to Level of all Skills
{ Fractured Prefix Modifier \"Preso\" }
+20(10-30) to Evasion Rating
{ Essence Prefix Modifier \"Essência\" }
+5(1-10) to Dexterity
{ Implicit Modifier — Charm }
+7(5-10)% increased Charm Effect
{ Unique Modifier }
Something unique
{ Rune Modifier }
+12(12-12) to Dexterity";
        let item = parse_item(texto).expect("é um item");
        let tipos: Vec<ModKind> = item.mods.iter().map(|m| m.kind).collect();
        assert_eq!(
            tipos,
            vec![
                ModKind::Prefix,
                ModKind::Suffix,
                ModKind::Prefix,
                ModKind::Prefix,
                ModKind::Implicit,
                ModKind::Unique,
                ModKind::Rune,
            ]
        );
        let origens: Vec<Option<ModOrigin>> = item.mods.iter().map(|m| m.origin).collect();
        assert_eq!(
            origens,
            vec![
                Some(ModOrigin::Crafted),
                Some(ModOrigin::Desecrated),
                Some(ModOrigin::Fractured),
                Some(ModOrigin::Essence),
                None,
                None,
                None,
            ]
        );
        assert_eq!(item.mods[4].tags.as_deref(), Some("Charm"));
    }

    /// `Rank` aparece no lugar de `Tier` em algumas peças; o app lê os dois.
    #[test]
    fn tier_e_rank_sao_a_mesma_coisa() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
{ Prefix Modifier \"X\" (Rank: 7) }
+10(5-15) to Strength";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods[0].tier, Some(7));
    }

    #[test]
    fn texto_explicativo_do_jogo_e_descartado() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
{ Prefix Modifier \"X\" (Tier: 1) }
+10(5-15) to Strength
(explicação do jogo que não é modificador)
{ Suffix Modifier \"Y\" (Tier: 1) — Unscalable Value }
+1(1-1) to Level of all Skills — Unscalable Value";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods.len(), 2);
        assert_eq!(item.mods[0].lines.len(), 1);
        // A marca `— Unscalable Value` sai da linha do modificador.
        assert_eq!(item.mods[1].text_lines(), vec!["+1 to Level of all Skills"]);
    }

    /// Cabeçalho num formato desconhecido não pode deixar o texto vazar para o modificador anterior.
    #[test]
    fn cabecalho_estranho_abre_um_mod_novo() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
{ Prefix Modifier \"X\" (Tier: 1) }
+10(5-15) to Strength
{ Algo Que Nao Conhecemos }
+5(1-9) to Dexterity";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods.len(), 2);
        assert_eq!(item.mods[0].lines.len(), 1);
        assert_eq!(item.mods[1].kind, ModKind::Explicit);
        assert_eq!(item.mods[1].text_lines(), vec!["+5 to Dexterity"]);
    }

    #[test]
    fn linha_antes_de_qualquer_cabecalho_nao_se_perde() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
+3(1-5) to Intelligence
{ Prefix Modifier \"X\" (Tier: 1) }
+10(5-15) to Strength";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods.len(), 2);
        assert_eq!(item.mods[0].kind, ModKind::Explicit);
        assert_eq!(item.mods[0].text_lines(), vec!["+3 to Intelligence"]);
    }

    #[test]
    fn item_magico_descobre_a_base_pelo_nome() {
        let texto = "\
Item Class: Rings
Rarity: Magic
Fencer's Golden Hoop of the Brute
--------
Requires: Level 12
--------
Item Level: 20
--------
{ Prefix Modifier \"Fencer's\" (Tier: 3) }
+5(4-6)% increased Evasion Rating
{ Suffix Modifier \"of the Brute\" (Tier: 5) }
+8(5-8) to Strength";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.name, "Fencer's Golden Hoop of the Brute");
        assert_eq!(item.base, "Golden Hoop");
        assert_eq!(item.max_affixes, 1);
    }

    #[test]
    fn item_unico_sem_cabecalho_marca_os_mods_como_unicos() {
        let texto = "\
Item Class: Amulets
Rarity: Unique
Astramentis
Stellar Amulet
--------
Requires: Level 20
--------
Item Level: 50
--------
+100 to all Attributes
+5 to Strength";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.mods.len(), 2);
        assert!(item.mods.iter().all(|m| m.kind == ModKind::Unique));
        assert_eq!(item.max_affixes, 0);
    }

    #[test]
    fn le_a_qualidade_e_as_propriedades_do_waystone() {
        let texto = "\
Item Class: Waystones
Rarity: Rare
Waystone of Dread
Waystone (Tier 10)
--------
Waystone Tier: 10
Item Quantity: +25% (augmented)
Item Rarity: +40% (augmented)
Monster Pack Size: +12% (augmented)
Quality: +20% (augmented)
--------
Item Level: 75
--------
{ Prefix Modifier \"X\" (Tier: 1) }
25(20-30)% increased Quantity of Items found in this Area";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.quality, Some(20));
        assert_eq!(item.property("Waystone Tier"), Some("10"));
        assert_eq!(item.property("Item Quantity"), Some("+25%"));
        assert_eq!(item.property("Monster Pack Size"), Some("+12%"));
        // `Quality` não entra na lista de propriedades: tem campo próprio.
        assert!(item.property("Quality").is_none());
    }

    #[test]
    fn os_estados_do_item() {
        for (marca, corrompido, nao_identificado, espelhado) in [
            ("Corrupted", true, false, false),
            ("Unidentified", false, true, false),
            ("Mirrored", false, false, true),
        ] {
            let texto = format!(
                "Item Class: Rings\nRarity: Rare\nAnel\nBase\n--------\nItem Level: 50\n--------\n{marca}"
            );
            let item = parse_item(&texto).expect("é um item");
            assert_eq!(item.corrupted, corrompido, "{marca}");
            assert_eq!(item.unidentified, nao_identificado, "{marca}");
            assert_eq!(item.mirrored, espelhado, "{marca}");
        }
    }

    #[test]
    fn a_nota_do_vendedor_e_ignorada() {
        let texto = "\
Item Class: Rings
Rarity: Rare
Anel
Base
--------
Item Level: 50
--------
Note: ~price 1 exalted";
        let item = parse_item(texto).expect("é um item");
        assert!(item.mods.is_empty());
    }

    #[test]
    fn linha_com_quebra_do_windows_nao_atrapalha() {
        let texto = "Item Class: Rings\r\nRarity: Rare\r\nAnel\r\nBase\r\n--------\r\nItem Level: 50";
        let item = parse_item(texto).expect("é um item");
        assert_eq!(item.item_class, "Rings");
        assert_eq!(item.item_level, Some(50));
    }

    #[test]
    fn a_pagina_de_mods_do_poe2db_vem_da_defesa() {
        let item = parse_item(RARO_AVANCADO).expect("é um item");
        // Peça com evasão: destreza. O espaço da classe fica; é quem monta o endereço do poe2db que
        // troca espaço por `_`, como no app em Electron.
        assert_eq!(modifiers_page(&item), "Body Armours_dex");

        let arco = parse_item(
            "Item Class: Bows\nRarity: Rare\nArco\nBase\n--------\nItem Level: 50",
        )
        .expect("é um item");
        // Arma não se divide por atributo.
        assert_eq!(modifiers_page(&arco), "Bows");

        let hibrido = parse_item(
            "Item Class: Gloves\nRarity: Rare\nLuva\nBase\n--------\nArmour: 100\nEnergy Shield: 50\n--------\nItem Level: 50",
        )
        .expect("é um item");
        assert_eq!(modifiers_page(&hibrido), "Gloves_str_int");

        // Os escudos da 1.0 do jogo são três classes, cada uma com a página dela, sem o atributo.
        let escudo = parse_item(
            "Item Class: Crest Shields\nRarity: Rare\nEscudo\nBase\n--------\nArmour: 100\nEnergy Shield: 50\n--------\nItem Level: 50",
        )
        .expect("é um item");
        assert_eq!(modifiers_page(&escudo), "Crest Shields");

        let sem_defesa = parse_item(
            "Item Class: Helmets\nRarity: Normal\nElmo\n--------\nItem Level: 50",
        )
        .expect("é um item");
        assert_eq!(modifiers_page(&sem_defesa), "Helmets");
    }
}
