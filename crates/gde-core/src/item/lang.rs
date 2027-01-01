//! Traduz o texto de item copiado num cliente **em português** para o formato em inglês, que é o
//! que o [`crate::item`], o mapa e a checagem de preço entendem.
//!
//! Porte de `item-lang.ts`.
//!
//! - Rótulos e valores fixos (Classe do Item, Raridade, Corrompido…): tabela dos textos do cliente.
//! - Modificadores: o texto em português é ligado ao **id do site de trade** e depois ao texto em
//!   inglês do MESMO id. Os ids são iguais nos dois idiomas.
//! - Classe, base e nome de único: os nomes do poe2db ao contrário.
//!
//! Linha que não dá para traduzir fica como veio — nunca quebra a leitura.
//!
//! As listas de modificadores e de nomes do trade vêm da rede (`gde-net`). Aqui elas são só entrada:
//! este módulo não busca nada.

use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use regex::Regex;
use serde::Deserialize;

use crate::data::ReverseNames;

/// Caractere invisível que o cliente do jogo põe no meio de alguns textos (preenchedor hangul).
const INVISIVEL: char = '\u{3164}';

/// É texto de item copiado de um cliente em português?
pub fn is_pt_item_text(text: &str) -> bool {
    static E_PT: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^Classe do Item: ").expect("padrão fixo"));
    E_PT.is_match(text)
}

/// A faixa de um valor: `(40-49)`, e `(-40-+40)`, em que o jogo repete o `+` do texto no máximo.
static FAIXA_EM_PARENTESES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(([+-]?\d+(?:\.\d+)?)[-–]([+-]?\d+(?:\.\d+)?)\)").expect("padrão fixo")
});
static QUALQUER_NUMERO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").expect("padrão fixo"));
static ESPACOS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("padrão fixo"));

/// Chave de comparação de um modificador: número vira `#`, espaço vira espaço simples, tudo
/// minúsculo. É igual para o texto do item e para o texto do site, e é o que liga os dois.
pub fn stat_key(text: &str) -> String {
    let sem_invisivel: String = text.chars().filter(|c| *c != INVISIVEL).collect();
    let sem_faixa = FAIXA_EM_PARENTESES.replace_all(&sem_invisivel, "");
    // O `#` que já vem no texto do site vira `0` para depois virar `#` junto com os outros números.
    let com_zero = sem_faixa.replace('#', "0");
    let com_cerquilha = QUALQUER_NUMERO.replace_all(&com_zero, "#");
    ESPACOS
        .replace_all(&com_cerquilha, " ")
        .trim()
        .to_lowercase()
}

// ─────────────────────────── modificadores: pt → en ───────────────────────────

/// Uma entrada da lista de modificadores do site de trade.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatEntry {
    pub id: String,
    pub text: String,
}

/// Um grupo da lista de modificadores (explícitos, implícitos…).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct StatGroup {
    pub entries: Vec<StatEntry>,
}

/// Um par "texto em português / texto em inglês" do mesmo id.
#[derive(Debug)]
pub struct StatCand {
    pub pt: String,
    pub en: String,
    /// Montada só quando precisa: compilar expressão é caro e a maioria nunca é usada.
    regex: OnceLock<Regex>,
}

impl StatCand {
    fn new(pt: String, en: String) -> Self {
        Self {
            pt,
            en,
            regex: OnceLock::new(),
        }
    }

    /// Expressão que reconhece o texto em português com números no lugar dos `#`.
    fn regex(&self) -> &Regex {
        self.regex.get_or_init(|| cand_regex(&self.pt))
    }
}

/// Texto em português (normalizado) → candidatos.
pub type StatMap = HashMap<String, Vec<StatCand>>;

/// Cruza as duas listas de modificadores pelo id e monta o mapa de tradução.
pub fn build_stat_map(pt_stats: &[StatGroup], en_stats: &[StatGroup]) -> StatMap {
    let mut en_by_id: HashMap<&str, &str> = HashMap::new();
    for grupo in en_stats {
        for entrada in &grupo.entries {
            en_by_id.insert(&entrada.id, &entrada.text);
        }
    }

    let mut out: StatMap = HashMap::new();
    let mut add = |pt: &str, en: &str| {
        let chave = stat_key(pt);
        let lista = out.entry(chave).or_default();
        if !lista
            .iter()
            .any(|cand| cand.pt == pt && cand.en == en)
        {
            lista.push(StatCand::new(pt.to_string(), en.to_string()));
        }
    };

    for grupo in pt_stats {
        for entrada in &grupo.entries {
            let Some(en) = en_by_id.get(entrada.id.as_str()) else {
                continue;
            };
            add(&entrada.text, en);
            // Modificador de várias linhas: o item traz uma linha por vez, então cada linha também
            // entra sozinha no mapa.
            let linhas_pt: Vec<&str> = entrada.text.split('\n').collect();
            let linhas_en: Vec<&str> = en.split('\n').collect();
            if linhas_pt.len() > 1 && linhas_pt.len() == linhas_en.len() {
                for (linha_pt, linha_en) in linhas_pt.iter().zip(&linhas_en) {
                    add(linha_pt, linha_en);
                }
            }
        }
    }
    out
}

/// Um número do item, com a faixa opcional `45(40-49)`.
const NUMERO: &str = r"([+-]?\d+(?:\.\d+)?(?:\([^)]*\))?)";

/// Escapa o que é especial em expressão, com a **mesma lista do app em Electron**.
///
/// O `regex::escape` do Rust escapa mais coisas (o `-`, entre outras), e isso estragaria o passo
/// seguinte, que procura justamente um `-` solto no fim do pedaço.
fn escape_like_js(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '.' | '*' | '+' | '?' | '^' | '$' | '{' | '}' | '(' | ')' | '|' | '[' | ']' | '\\'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// Monta a expressão que reconhece o texto em português do modificador.
fn cand_regex(pt: &str) -> Regex {
    let sem_invisivel: String = pt.chars().filter(|c| *c != INVISIVEL).collect();
    let limpo = ESPACOS.replace_all(&sem_invisivel, " ");
    let limpo = limpo.trim();

    let pedacos: Vec<&str> = limpo.split('#').collect();
    let ultimo = pedacos.len() - 1;
    let montado: Vec<String> = pedacos
        .iter()
        .enumerate()
        .map(|(posicao, pedaco)| {
            let escapado = escape_like_js(pedaco);
            // Sinal colado no `#` (o item traz o sinal junto do número): sai do texto. O `-` entre
            // dois números (`#-#`, uma faixa) fica.
            if posicao < ultimo && (posicao == 0 || escapado.chars().count() > 1) {
                if let Some(resto) = escapado.strip_suffix("\\+") {
                    return resto.to_string();
                }
                if let Some(resto) = escapado.strip_suffix('-') {
                    return resto.to_string();
                }
            }
            escapado
        })
        .collect();

    let corpo = montado.join(NUMERO).replace(' ', r"\s+");
    Regex::new(&format!("(?i)^{corpo}$")).unwrap_or_else(|_| never_match())
}

/// Expressão que não casa com nada: é onde cai um texto do site que não dá uma expressão válida.
fn never_match() -> Regex {
    Regex::new(r"[^\s\S]").expect("classe vazia é sempre válida")
}

// ─────────────────────────── nomes do trade: pt → en ───────────────────────────

/// Uma entrada das listas de itens do trade.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NameEntry {
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub text: Option<String>,
}

impl NameEntry {
    /// O que representa a entrada, para comparar com a outra lista.
    fn label(&self) -> &str {
        self.name
            .as_deref()
            .or(self.kind.as_deref())
            .or(self.text.as_deref())
            .unwrap_or_default()
    }
}

/// Um grupo das listas de itens do trade.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct NameGroup {
    pub id: Option<String>,
    pub entries: Vec<NameEntry>,
}

/// Quantas posições de desalinhamento o alinhamento aceita.
const BAND: usize = 12;
/// Preço de pular uma entrada.
const GAP: f64 = -0.4;
/// Preço de casar duas entradas (desconto fixo, para o alinhamento preferir pular a casar mal).
const MATCH_COST: f64 = 0.1;
const NEG: f64 = -1e9;

/// Nomes em português → inglês a partir das listas do trade (itens, gemas, únicos, moedas).
///
/// O site devolve as duas línguas na mesma ordem, mas o português pode ter entradas a mais ou a
/// menos. As duas listas são alinhadas por semelhança de letras (muitos nomes são parecidos:
/// Zenith/Zênite) com Needleman-Wunsch em faixa estreita. Conferido contra os nomes do poe2db no
/// app em Electron: 99,7% de acerto.
pub fn build_name_map(
    en_items: &[NameGroup],
    pt_items: &[NameGroup],
    en_static: &[NameGroup],
    pt_static: &[NameGroup],
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    pair_groups(&mut out, en_items, pt_items);
    pair_groups(&mut out, en_static, pt_static);
    out
}

/// Grupos de mesmo id, na mesma posição, são alinhados entre si.
fn pair_groups(
    out: &mut HashMap<String, String>,
    en: &[NameGroup],
    pt: &[NameGroup],
) {
    for (posicao, grupo) in en.iter().enumerate() {
        let Some(par) = pt.get(posicao) else { continue };
        if par.id != grupo.id {
            continue;
        }
        align(out, &grupo.entries, &par.entries);
    }
}

/// Guarda os três campos da entrada em português apontando para os da entrada em inglês.
fn add_entry(out: &mut HashMap<String, String>, en: &NameEntry, pt: &NameEntry) {
    let campos = [
        (&en.name, &pt.name),
        (&en.kind, &pt.kind),
        (&en.text, &pt.text),
    ];
    for (ingles, portugues) in campos {
        let (Some(ingles), Some(portugues)) = (ingles, portugues) else {
            continue;
        };
        if ingles.is_empty() || portugues.is_empty() {
            continue;
        }
        out.entry(portugues.clone()).or_insert_with(|| ingles.clone());
    }
}

/// Trigramas do nome, sem acento e sem pontuação, com borda nas pontas.
fn trigrams(text: &str) -> Vec<[char; 3]> {
    let limpo: String = strip_accents(text)
        .chars()
        .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == ' ')
        .collect();
    let letras: Vec<char> = format!("  {limpo} ").chars().collect();
    let mut saida: Vec<[char; 3]> = letras
        .windows(3)
        .map(|janela| [janela[0], janela[1], janela[2]])
        .collect();
    saida.sort_unstable();
    saida.dedup();
    saida
}

/// Quanto dois conjuntos de trigramas se parecem (0 a 1).
fn similarity(a: &[[char; 3]], b: &[[char; 3]]) -> f64 {
    let comuns = a.iter().filter(|tri| b.binary_search(tri).is_ok()).count();
    let uniao = a.len() + b.len() - comuns;
    if uniao == 0 {
        return 0.0;
    }
    comuns as f64 / uniao as f64
}

/// Minúsculas sem acento.
///
/// O app em Electron usa `normalize('NFD')` e joga fora as marcas de acento. Aqui a troca é por tabela: os
/// nomes do jogo em pt-BR e em inglês só usam acentos do latim, e o que não está na tabela cai fora
/// no filtro de letras, igual ao app em Electron.
pub(crate) fn strip_accents(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' | 'ā' => 'a',
            'é' | 'è' | 'ê' | 'ë' | 'ē' => 'e',
            'í' | 'ì' | 'î' | 'ï' | 'ī' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' | 'ō' => 'o',
            'ú' | 'ù' | 'û' | 'ü' | 'ū' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            outro => outro,
        })
        .collect()
}

/// Alinha as duas listas e guarda cada par que casou.
fn align(out: &mut HashMap<String, String>, en: &[NameEntry], pt: &[NameEntry]) {
    let (n, m) = (en.len(), pt.len());
    let tri_en: Vec<Vec<[char; 3]>> = en.iter().map(|e| trigrams(e.label())).collect();
    let tri_pt: Vec<Vec<[char; 3]>> = pt.iter().map(|e| trigrams(e.label())).collect();

    let mut score: Vec<HashMap<usize, f64>> = vec![HashMap::new(); n + 1];
    let mut move_: Vec<HashMap<usize, u8>> = vec![HashMap::new(); n + 1];
    score[0].insert(0, 0.0);

    for i in 0..=n {
        let de = i.saturating_sub(BAND);
        let ate = m.min(i + BAND);
        for j in de..=ate {
            if i == 0 && j == 0 {
                continue;
            }
            let mut melhor = NEG;
            let mut movimento = 0u8;
            if i > 0 && j > 0 {
                let anterior = *score[i - 1].get(&(j - 1)).unwrap_or(&NEG);
                let valor = anterior + similarity(&tri_en[i - 1], &tri_pt[j - 1]) - MATCH_COST;
                if valor > melhor {
                    melhor = valor;
                    movimento = b'd';
                }
            }
            if i > 0 {
                let acima = *score[i - 1].get(&j).unwrap_or(&NEG) + GAP;
                if acima > melhor {
                    melhor = acima;
                    movimento = b'u';
                }
            }
            if j > 0 {
                let esquerda = *score[i].get(&(j - 1)).unwrap_or(&NEG) + GAP;
                if esquerda > melhor {
                    melhor = esquerda;
                    movimento = b'l';
                }
            }
            score[i].insert(j, melhor);
            move_[i].insert(j, movimento);
        }
    }

    let (mut i, mut j) = (n, m);
    while i > 0 || j > 0 {
        match move_[i].get(&j).copied().unwrap_or(0) {
            b'd' => {
                add_entry(out, &en[i - 1], &pt[j - 1]);
                i -= 1;
                j -= 1;
            }
            b'u' => i -= 1,
            b'l' => j -= 1,
            _ => break,
        }
    }
}

// ─────────────────────────── tabelas do cliente ───────────────────────────

/// Rótulo `Chave: valor` em português → inglês.
const LABELS: &[(&str, &str)] = &[
    ("Classe do Item", "Item Class"),
    ("Raridade", "Rarity"),
    ("Nível do Item", "Item Level"),
    ("Nível da Pedra-guia", "Waystone Tier"),
    ("Tamanho da Pilha", "Stack Size"),
    ("Encaixes", "Sockets"),
    ("Qualidade", "Quality"),
    ("Dano Físico", "Physical Damage"),
    ("Dano Elemental", "Elemental Damage"),
    ("Dano Elétrico", "Lightning Damage"),
    ("Dano de Frio", "Cold Damage"),
    ("Dano de Fogo", "Fire Damage"),
    ("Chance de Golpe Crítico", "Critical Hit Chance"),
    ("Ataques por Segundo", "Attacks per Second"),
    ("Armadura", "Armour"),
    ("Evasão", "Evasion"),
    ("Escudo de Energia", "Energy Shield"),
    // Conferidos contra a tabela de textos do cliente em pt-BR: faltavam no app em Electron, então a
    // propriedade chegava ao parser em português e era ignorada.
    ("Salvaguarda Rúnica", "Runic Ward"),
    ("Dano de Caos", "Chaos Damage"),
    ("Chance de Bloqueio", "Block chance"),
    ("Espaços de Patuás", "Charm Slots"),
    ("Espírito", "Spirit"),
    ("Tempo de Recarregamento", "Reload Time"),
    ("Concede Habilidade", "Grants Skill"),
    ("Nota", "Note"),
    ("Nível", "Level"),
    ("Renascimentos Disponíveis", "Revives Available"),
    ("Tamanho de Grupos de Monstros", "Monster Pack Size"),
    ("Monstros Mágicos", "Magic Monsters"),
    ("Monstros Raros", "Rare Monsters"),
    ("Chance de obtenção de Pedra-guia", "Waystone Drop Chance"),
    ("Raridade de Itens", "Item Rarity"),
    ("Raridade de Monstros", "Monster Rarity"),
    ("Efetividade do Monstro", "Monster Effectiveness"),
];

const RARITY: &[(&str, &str)] = &[
    ("Normal", "Normal"),
    ("Mágico", "Magic"),
    ("Raro", "Rare"),
    ("Único", "Unique"),
    ("Gema", "Gem"),
    ("Moeda", "Currency"),
];

/// Estados do item. `Sem Identificação` é o que o cliente em pt-BR escreve de verdade — o app em Electron
/// procura por `Não identificado`, que não existe, e por isso não reconhece item sem identificação
/// copiado em português. As duas grafias ficam aqui: a certa e a antiga.
const FLAGS: &[(&str, &str)] = &[
    ("Corrompido", "Corrupted"),
    ("Corrompido Duas Vezes", "Twice Corrupted"),
    ("Espelhado", "Mirrored"),
    ("Sem Identificação", "Unidentified"),
    ("Não identificado", "Unidentified"),
    ("Não Identificado", "Unidentified"),
    ("Santificado", "Sanctified"),
    // Do `upstream`, tirado do cliente em português; não conferido no PoE2DB. O "rompido" do cabeçalho já é o
    // Fractured (`translate_header`).
    ("Item Rompido", "Fractured Item"),
];

const ATTR: &[(&str, &str)] = &[
    ("For", "Str"),
    ("Des", "Dex"),
    ("Int", "Int"),
    ("Força", "Strength"),
    ("Destreza", "Dexterity"),
    ("Inteligência", "Intelligence"),
];

const SUFFIX_KIND: &[(&str, &str)] = &[
    ("implícito", "implicit"),
    ("runa", "rune"),
    ("melhoria", "enchant"),
    ("profanado", "desecrated"),
    ("criado", "crafted"),
    ("rompido", "fractured"),
];

fn lookup<'t>(tabela: &'t [(&'t str, &'t str)], chave: &str) -> Option<&'t str> {
    tabela
        .iter()
        .find(|(portugues, _)| *portugues == chave)
        .map(|(_, ingles)| *ingles)
}

// ─────────────────────────── os dicionários ───────────────────────────

/// Tudo o que a tradução precisa.
#[derive(Debug, Default)]
pub struct PtDicts {
    /// Texto do modificador em português (normalizado) → candidatos.
    pub stat_pt_to_en: StatMap,
    pub classes: HashMap<String, String>,
    pub bases: HashMap<String, String>,
    pub uniques: HashMap<String, String>,
    pub items: HashMap<String, String>,
    /// Itens, gemas, únicos e moedas das listas do trade.
    pub names: HashMap<String, String>,
    /// O caminho de volta, para mostrar: o molde de cada id em inglês e em português ([`build_stat_texts`]).
    pub stat_texts: StatTexts,
}

impl PtDicts {
    /// Junta os nomes do poe2db (já ao contrário) com o que veio do site de trade.
    pub fn new(names: &ReverseNames, stat_pt_to_en: StatMap, trade_names: HashMap<String, String>) -> Self {
        Self {
            stat_pt_to_en,
            classes: names.classes.clone(),
            bases: names.bases.clone(),
            uniques: names.uniques.clone(),
            items: names.items.clone(),
            names: trade_names,
            stat_texts: StatTexts::new(),
        }
    }

    /// Os mesmos dicionários, com os moldes por id para traduzir de volta o que a janela de preço mostra.
    #[must_use]
    pub fn with_stat_texts(mut self, stat_texts: StatTexts) -> Self {
        self.stat_texts = stat_texts;
        self
    }
}

// ─────────────────────────── a volta, para mostrar ───────────────────────────

/// Id do modificador no site de trade → o molde em inglês e o em português (`# to maximum Life`, `# de vida máxima`).
pub type StatTexts = HashMap<String, (String, String)>;

/// Cruza as duas listas de modificadores pelo id, no sentido contrário do [`build_stat_map`]: para mostrar em
/// português o filtro que o plano guarda em inglês.
pub fn build_stat_texts(pt_stats: &[StatGroup], en_stats: &[StatGroup]) -> StatTexts {
    let pt_by_id: HashMap<&str, &str> =
        pt_stats.iter().flat_map(|grupo| &grupo.entries).map(|e| (e.id.as_str(), e.text.as_str())).collect();
    en_stats
        .iter()
        .flat_map(|grupo| &grupo.entries)
        .filter_map(|e| pt_by_id.get(e.id.as_str()).map(|pt| (e.id.clone(), (e.text.clone(), (*pt).to_owned()))))
        .collect()
}

/// O molde do site sem o que a linha do item não tem: o sinal da frente (o site escreve `# to maximum Life`, o item
/// `+46 to maximum Life`) e o ` (Local)` do fim.
fn bare_mold(mold: &str) -> &str {
    mold.strip_suffix(" (Local)").unwrap_or(mold).trim_start_matches(['+', '-'])
}

/// Uma linha de filtro da checagem de preço (em inglês, com os números do item) no português do jogo.
///
/// Primeiro a frase oficial do PoE2DB (`modificadores.tsv`), a mesma dos guias. O que a tabela não tem (implícitos,
/// runas, modificadores de únicos, os totais "pseudo" do site) vem da lista do site de trade em português, pelo id do
/// filtro: só quando o molde em inglês do site é o da linha, e os números voltam na mesma ordem. `None` quando
/// nenhuma das duas acha: a linha fica em inglês.
pub fn stat_line_pt(en: &str, trade_id: &str, texts: &StatTexts) -> Option<String> {
    if crate::guides::has_mold(en) {
        return Some(crate::guides::mod_line(en, crate::config::GameNames::Pt));
    }
    let (en_mold, pt_mold) = texts.get(trade_id)?;
    let (mold, numbers) = crate::guides::mold_of(en);
    let sign_len = mold.len() - mold.trim_start_matches(['+', '-']).len();
    let (sign, mold) = mold.split_at(sign_len);
    let pt = bare_mold(pt_mold);
    (bare_mold(en_mold) == mold && !pt.contains('\n') && pt.matches('#').count() == numbers.len())
        .then(|| format!("{sign}{}", crate::guides::fill(pt, &numbers)))
}

/// O rótulo de uma propriedade do item (`Energy Shield`) como o cliente em português escreve (`Escudo de Energia`).
pub fn pt_label(en: &str) -> Option<&'static str> {
    LABELS.iter().find(|(_, ingles)| *ingles == en).map(|(pt, _)| *pt)
}

// ─────────────────────────── a tradução ───────────────────────────

/// Cabeçalho do mod em português. O cliente escreve `(Ranque: #)` onde o inglês escreve `(Rank: #)`,
/// e pode juntar o nível (`(Categoria: #, Nv.: #)`) — o app em Electron não entende nenhuma das duas.
static CABECALHO_PT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)^\{\s*(.*?)\s*(?:"([^"]+)")?\s*(?:\((?:Nível|Nivel|Ranque|Categoria|Tier|Rank)\s*:\s*(\d+)[^)]*\))?\s*(?:—\s*(.+?))?\s*\}$"#,
    )
    .expect("padrão fixo")
});

/// Cabeçalho de modificador do Ctrl+Alt+C em português → formato em inglês.
fn translate_header(line: &str) -> String {
    let Some(achado) = CABECALHO_PT.captures(line) else {
        return line.to_string();
    };
    let palavras = achado
        .get(1)
        .map_or(String::new(), |g| g.as_str().to_lowercase());
    let tem = |pedaco: &str| palavras.contains(pedaco);

    let origem = if tem("profan") {
        "Desecrated "
    } else if tem("rompid") || tem("fratur") {
        "Fractured "
    } else if tem("criou") || tem("criado") || tem("mestre") {
        "Crafted "
    } else if tem("essência") || tem("essencia") {
        "Essence "
    } else if tem("corromp") {
        "Corrupted "
    } else {
        ""
    };
    let tipo = if tem("prefixo") {
        "Prefix Modifier"
    } else if tem("sufixo") {
        "Suffix Modifier"
    } else if tem("implícito") || tem("implicito") {
        "Implicit Modifier"
    } else if tem("único") || tem("unico") {
        "Unique Modifier"
    } else if tem("runa") {
        "Rune Modifier"
    } else if tem("melhoria") {
        "Enchant Modifier"
    } else {
        "Modifier"
    };
    let nome = achado
        .get(2)
        .map_or(String::new(), |g| format!(" \"{}\"", g.as_str()));
    let tier = achado
        .get(3)
        .map_or(String::new(), |g| format!(" (Tier: {})", g.as_str()));
    let tags = achado
        .get(4)
        .map_or(String::new(), |g| format!(" — {}", g.as_str()));
    format!("{{ {origem}{tipo}{nome}{tier}{tags} }}")
}

/// A marca no fim da linha. O cliente em português às vezes a escreve em inglês (`(rune)`), como viu o `upstream`:
/// a palavra em inglês passa como está.
static MARCA_PT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)\s\((implícito|runa|melhoria|profanado|criado|rompido|implicit|rune|enchant|desecrated|crafted|fractured)\)$",
    )
    .expect("padrão fixo")
});
/// As cargas que restam (as tábuas): `Restam 10 utilizações` é o `10 uses remaining` do cliente em inglês. Do
/// `upstream`; não conferido no PoE2DB.
static UTILIZACOES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^Restam? (\d+) utiliza[çc](?:ão|ões)$").expect("padrão fixo"));
static SEM_ESCALA_PT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s+—\s+Valor não escalável$").expect("padrão fixo"));
static CERQUILHA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\+?#").expect("padrão fixo"));

/// Linha de modificador: acha o texto em inglês do mesmo id e põe os números do item nele.
fn translate_mod_line(line: &str, dicts: &PtDicts) -> String {
    let limpo: String = line
        .chars()
        .filter(|c| *c != INVISIVEL)
        .collect::<String>()
        .trim()
        .to_string();

    let mut corpo = limpo.as_str();
    let mut marca = String::new();
    if let Some(achado) = MARCA_PT.captures(&limpo) {
        let inteiro = achado.get(0).expect("grupo 0 existe sempre");
        corpo = &limpo[..inteiro.start()];
        let tipo = achado[1].to_lowercase();
        marca = format!(" ({})", lookup(SUFFIX_KIND, &tipo).unwrap_or(&tipo));
    }
    let mut sem_escala = "";
    if let Some(achado) = SEM_ESCALA_PT.find(corpo) {
        sem_escala = " — Unscalable Value";
        corpo = &corpo[..achado.start()];
    }

    let do_site = dicts.stat_pt_to_en.get(&stat_key(corpo)).into_iter().flatten();
    // O que a lista do site não tem vem da frase oficial do PoE2DB: o site só escreve `aumentado` (com valor negativo),
    // e o jogo escreve `Requisitos de atributo reduzidos em 15%`.
    let do_jogo = game_mod_cands().get(&stat_key(corpo)).into_iter().flatten();
    // E a frase que o site guarda de outro jeito (`Lacaios revivem #% mais devagar`) vem dos textos do próprio jogo.
    let de_outro_jeito = game_phrase_cands().get(&stat_key(corpo)).into_iter().flatten();
    for candidato in do_site.chain(do_jogo).chain(de_outro_jeito) {
        if let Some(pronto) = fill_en(candidato, corpo) {
            return format!("{pronto}{sem_escala}{marca}");
        }
    }
    line.to_string()
}

static SENTIDO_CONTRARIO: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)-#|\b(?:less|reduced|fewer|slower|shorter|lose)\b").expect("padrão fixo")
});

/// De quantas linhas é a maior frase que o jogo quebra.
const MAX_LINHAS_JUNTAS: usize = 4;

/// Um modificador de várias linhas, quando as linhas juntas são uma frase conhecida: o texto em inglês e quantas linhas
/// ele ocupa. Os dois idiomas quebram a frase em lugares diferentes (o número de `Effect of Jewel Socket Passive Skills`
/// fica na primeira linha em inglês e na segunda em português), e linha por linha o número se perderia.
fn translate_joined(linhas: &[&str], dicts: &PtDicts) -> Option<(String, usize)> {
    let seguidas = linhas.iter().take(MAX_LINHAS_JUNTAS).take_while(|linha| {
        let linha = linha.trim();
        !linha.is_empty() && !linha.starts_with('{') && !SEPARADOR.is_match(linha)
    });
    (2..=seguidas.count()).rev().find_map(|quantas| {
        let junto = linhas[..quantas].iter().map(|linha| linha.trim()).collect::<Vec<_>>().join("\n");
        let junto: String = junto.chars().filter(|c| *c != INVISIVEL).collect();
        let chave = stat_key(&junto);
        let do_site = dicts.stat_pt_to_en.get(&chave).into_iter().flatten();
        let do_jogo = game_phrase_cands().get(&chave).into_iter().flatten();
        do_site.chain(do_jogo).find_map(|candidato| fill_en(candidato, &junto)).map(|texto| (texto, quantas))
    })
}

/// O texto em inglês do candidato com os números da linha em português; `None` quando a linha não é dele.
fn fill_en(candidato: &StatCand, corpo: &str) -> Option<String> {
    let achado = candidato.regex().captures(corpo.trim())?;
    // Texto em português com `-#` (sentido invertido: "-7% de dano" = "7% less Damage"): o
    // número entra sem o sinal.
    //
    // Só quando o inglês diz o contrário com palavra: num modificador o site escreve `-#%` no português e `increased` no
    // inglês (`Spirit Reservation Efficiency`), e ali o sinal do item tem de ficar.
    let invertido = candidato.pt.contains("-#") && SENTIDO_CONTRARIO.is_match(&candidato.en);
    let mut pronto = String::new();
    let mut fim_anterior = 0;
    // Cada `#` do texto em inglês recebe o grupo correspondente da expressão em português.
    for (posicao, lugar) in CERQUILHA.find_iter(&candidato.en).enumerate() {
        pronto.push_str(&candidato.en[fim_anterior..lugar.start()]);
        let numero = achado.get(posicao + 1).map(|g| g.as_str());
        match numero {
            None => pronto.push('#'),
            // `+12% de vida máxima` não é o `12% less maximum Life` deste candidato: é o contrário dele.
            Some(numero) if invertido && numero.starts_with('+') => return None,
            Some(numero) if invertido => pronto.push_str(numero.strip_prefix('-').unwrap_or(numero)),
            Some(numero) => pronto.push_str(numero),
        }
        fim_anterior = lugar.end();
    }
    pronto.push_str(&candidato.en[fim_anterior..]);
    (!pronto.is_empty()).then_some(pronto)
}

/// Os prefixos e sufixos do jogo nos dois idiomas (`assets/data/modificadores.tsv`), pelo texto em português.
fn game_mod_cands() -> &'static StatMap {
    static CANDS: OnceLock<StatMap> = OnceLock::new();
    CANDS.get_or_init(|| {
        let mut out = StatMap::new();
        for linha in crate::regex_tools::game_mods() {
            out.entry(stat_key(linha.pt)).or_default().push(StatCand::new(linha.pt.to_string(), linha.en.to_string()));
        }
        out
    })
}

/// As frases do jogo que a lista do site escreve de outro jeito (`assets/data/textos-do-trade.tsv`), pelo texto em
/// português. A de várias linhas entra também linha por linha, como no [`build_stat_map`]: o item traz uma de cada vez.
fn game_phrase_cands() -> &'static StatMap {
    static CANDS: OnceLock<StatMap> = OnceLock::new();
    CANDS.get_or_init(|| {
        let mut out = StatMap::new();
        let mut add = |pt: &str, en: &str| {
            out.entry(stat_key(pt)).or_default().push(StatCand::new(pt.to_string(), en.to_string()));
        };
        for (pt, en) in crate::price::wording::game_phrases() {
            let (linhas_pt, linhas_en): (Vec<&str>, Vec<&str>) = (pt.split('\n').collect(), en.split('\n').collect());
            add(&pt, &en);
            if linhas_pt.len() > 1 && linhas_pt.len() == linhas_en.len() {
                linhas_pt.iter().zip(&linhas_en).for_each(|(pt, en)| add(pt, en));
            }
        }
        out
    })
}

static PROPRIEDADE_PT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^:{]+?):\s*(.*)$").expect("padrão fixo"));
static AUMENTADO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\(aumentado\)").expect("padrão fixo"));
static NAO_ATENDIDO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\(n[ãa]o atendido\)").expect("padrão fixo"));

/// Linha `Chave: valor` em português → inglês. `None` quando o rótulo não está na tabela.
fn translate_property(line: &str, dicts: &PtDicts) -> Option<String> {
    let achado = PROPRIEDADE_PT.captures(line)?;
    let label = lookup(LABELS, achado[1].trim())?;
    let valor = AUMENTADO.replace_all(&achado[2], "(augmented)");
    let valor = NAO_ATENDIDO.replace_all(&valor, "(unmet)").to_string();
    let valor = match label {
        "Rarity" => lookup(RARITY, valor.trim())
            .map_or(valor.clone(), str::to_string),
        "Item Class" => dicts
            .classes
            .get(valor.trim())
            .cloned()
            .unwrap_or_else(|| valor.clone()),
        _ => valor,
    };
    Some(format!("{label}: {valor}"))
}

/// A base em inglês dentro do nome de um item mágico em português (`Anel de Ouro do Bruto` → `Golden Hoop`): a mais
/// longa que aparece com palavras inteiras (`Anel` não vale dentro de `Anelado`). Sem ela, o nome ia em português, a
/// base também, e a busca pela base não achava nada. A regra vem do `upstream`.
fn magic_base_pt(line: &str, dicts: &PtDicts) -> Option<String> {
    let inteira = |pt: &str| {
        line.match_indices(pt).any(|(onde, _)| {
            let antes = line[..onde].chars().next_back().is_none_or(|c| c == ' ');
            let depois = line[onde + pt.len()..].chars().next().is_none_or(|c| c == ' ');
            antes && depois
        })
    };
    let mut melhor: Option<(&String, &String)> = None;
    for (pt, en) in &dicts.bases {
        // A mais longa ganha; no empate, a primeira em ordem alfabética, para não depender da ordem do mapa.
        let ganha = melhor
            .is_none_or(|(atual, _)| pt.len() > atual.len() || (pt.len() == atual.len() && pt < atual));
        if ganha && inteira(pt) {
            melhor = Some((pt, en));
        }
    }
    melhor.map(|(_, en)| en.clone())
}

static SEPARADOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^-{8}$").expect("padrão fixo"));
static EXIGENCIA_PT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Nível|For|Des|Int|Força|Destreza|Inteligência):\s*(\d+)(.*)$").expect("padrão fixo")
});
static EXIGENCIA_EN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(Level|Str|Dex|Int|Strength|Dexterity|Intelligence): ").expect("padrão fixo")
});
static ATRIBUTO_SOLTO: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\b(For|Des|Int)\b").expect("padrão fixo"));

/// Traduz o texto de um item em português para o formato em inglês.
///
/// Texto que não é português volta como veio.
pub fn translate_item_text(raw: &str, dicts: &PtDicts) -> String {
    if !is_pt_item_text(raw) {
        return raw.to_string();
    }
    let sem_cr = raw.replace('\r', "");
    let mut out: Vec<String> = Vec::new();
    // Seção 0 é o cabeçalho do item (classe, raridade e os nomes).
    let mut secao = 0u32;
    let mut magico = false;

    let linhas: Vec<&str> = sem_cr.split('\n').collect();
    // Linhas que já saíram junto com a de antes.
    let mut ja_foram = 0;
    for (n, linha_bruta) in linhas.iter().copied().enumerate() {
        if ja_foram > 0 {
            ja_foram -= 1;
            continue;
        }
        let linha = linha_bruta.trim();
        if SEPARADOR.is_match(linha) {
            secao += 1;
            out.push(linha.to_string());
            continue;
        }
        if linha.is_empty() {
            out.push(linha_bruta.to_string());
            continue;
        }
        if secao == 0 {
            if let Some(propriedade) = translate_property(linha, dicts) {
                magico |= propriedade == "Rarity: Magic";
                out.push(propriedade);
                continue;
            }
            // O aviso de item inutilizável não é nome: vai traduzido, para o parser descartá-lo.
            if linha.starts_with("Você não pode usar este item") {
                out.push("You cannot use this item. Its stats will be ignored".to_string());
                continue;
            }
            // Nome: único, base ou item conhecido. Nome aleatório de raro não está em lista nenhuma
            // e fica como veio; o de mágico vira a base em inglês que está dentro dele.
            let conhecido = dicts
                .uniques
                .get(linha)
                .or_else(|| dicts.bases.get(linha))
                .or_else(|| dicts.items.get(linha))
                .or_else(|| dicts.names.get(linha))
                .cloned()
                .or_else(|| magico.then(|| magic_base_pt(linha, dicts)).flatten());
            out.push(conhecido.unwrap_or_else(|| linha.to_string()));
            continue;
        }
        if let Some(estado) = lookup(FLAGS, linha) {
            out.push(estado.to_string());
            continue;
        }
        if linha.starts_with('{') {
            out.push(translate_header(linha));
            continue;
        }
        if linha == "Requisitos:" {
            out.push("Requirements:".to_string());
            continue;
        }
        // `Requer: Nível 55, 30 For, 20 Int` (PoE 2, numa linha só).
        if let Some(resto) = linha.strip_prefix("Requer: ") {
            let com_nivel = resto.replace("Nível", "Level");
            let traduzido = ATRIBUTO_SOLTO.replace_all(&com_nivel, |achado: &regex::Captures<'_>| {
                lookup(ATTR, &achado[1]).unwrap_or(&achado[1]).to_string()
            });
            out.push(format!("Requires: {traduzido}"));
            continue;
        }
        // Dentro do bloco de requisitos: `Nível: 55`, `For: 30`…
        if let Some(achado) = EXIGENCIA_PT.captures(linha) {
            let anterior = out.last().map(String::as_str).unwrap_or_default();
            if anterior == "Requirements:" || EXIGENCIA_EN.is_match(anterior) {
                let rotulo = if &achado[1] == "Nível" {
                    "Level"
                } else {
                    lookup(ATTR, &achado[1]).unwrap_or(&achado[1])
                };
                out.push(format!("{rotulo}: {}{}", &achado[2], &achado[3]));
                continue;
            }
        }
        if let Some(propriedade) = translate_property(linha, dicts) {
            out.push(propriedade);
            continue;
        }
        if let Some(resto) = linha.strip_prefix("Encaixes: ") {
            out.push(format!("Sockets: {resto}"));
            continue;
        }
        // Não é modificador do site (lá é só um pseudo), então não está nas listas.
        if let Some(achado) = UTILIZACOES.captures(linha) {
            let quantas = &achado[1];
            out.push(format!("{quantas} {} remaining", if quantas == "1" { "use" } else { "uses" }));
            continue;
        }
        if let Some((texto, quantas)) = translate_joined(&linhas[n..], dicts) {
            out.push(texto);
            ja_foram = quantas - 1;
            continue;
        }
        out.push(translate_mod_line(linha, dicts));
    }
    out.join("\n")
}

// ─────────────────────────────── testes ───────────────────────────────

#[cfg(test)]
mod testes {
    use super::*;
    use crate::item::parse_item;

    /// Um item raro copiado de um cliente em português, com Ctrl+Alt+C.
    const ITEM_PT: &str = "\
Classe do Item: Anéis
Raridade: Raro
Presságio Fatal
Anel de Ouro
--------
Requer: Nível 12
--------
Nível do Item: 20
--------
{ Modificador de Prefixo \"Esgrimista\" (Nível: 3) — Defesas }
+45(40-49) ao Rating de Evasão
{ Modificador de Sufixo \"do Bruto\" (Nível: 5) }
+8(5-8) de Força
--------
Corrompido";

    /// Monta à mão o que o `gde-net` busca na rede.
    fn dicts() -> PtDicts {
        let pt = vec![StatGroup {
            entries: vec![
                StatEntry {
                    id: "explicit.stat_1".into(),
                    text: "+# ao Rating de Evasão".into(),
                },
                StatEntry {
                    id: "explicit.stat_2".into(),
                    text: "+# de Força".into(),
                },
                StatEntry {
                    id: "explicit.stat_3".into(),
                    text: "-#% de Dano com Ataques".into(),
                },
                StatEntry {
                    id: "explicit.stat_4".into(),
                    text: "Concede # de Espírito\n+# de Vida Máxima".into(),
                },
            ],
        }];
        let en = vec![StatGroup {
            entries: vec![
                StatEntry {
                    id: "explicit.stat_1".into(),
                    text: "+# to Evasion Rating".into(),
                },
                StatEntry {
                    id: "explicit.stat_2".into(),
                    text: "+# to Strength".into(),
                },
                StatEntry {
                    id: "explicit.stat_3".into(),
                    text: "#% less Damage with Attacks".into(),
                },
                StatEntry {
                    id: "explicit.stat_4".into(),
                    text: "Grants # Spirit\n+# to maximum Life".into(),
                },
                // Id que só existe em inglês: fica de fora do mapa.
                StatEntry {
                    id: "explicit.stat_9".into(),
                    text: "+# to Dexterity".into(),
                },
            ],
        }];
        let mut nomes = ReverseNames::default();
        nomes.classes.insert("Anéis".into(), "Rings".into());
        nomes.bases.insert("Anel de Ouro".into(), "Golden Hoop".into());
        nomes
            .uniques
            .insert("Espelho de Kalandra".into(), "Mirror of Kalandra".into());
        PtDicts::new(&nomes, build_stat_map(&pt, &en), HashMap::new())
    }

    /// Os moldes de verdade dos dois sites (lidos em 02/12/2026): o site tira o sinal da frente e marca o local.
    fn moldes() -> StatTexts {
        let grupo = |pares: &[(&str, &str)]| {
            vec![StatGroup {
                entries: pares.iter().map(|(id, text)| StatEntry { id: (*id).into(), text: (*text).into() }).collect(),
            }]
        };
        let en = grupo(&[
            ("explicit.stat_3299347043", "# to maximum Life"),
            ("explicit.stat_53045048", "# to Evasion Rating (Local)"),
            ("rune.stat_bonded", "Bonded: # to maximum Mana"),
            ("pseudo.pseudo_total_life", "+# total maximum Life"),
            ("explicit.so_em_ingles", "# to Frobnication"),
        ]);
        let pt = grupo(&[
            ("explicit.stat_3299347043", "# de vida máxima"),
            ("explicit.stat_53045048", "# de evasão (Local)"),
            ("rune.stat_bonded", "Vinculado: # de mana máximo"),
            ("pseudo.pseudo_total_life", "+# total de Vida máxima"),
        ]);
        build_stat_texts(&pt, &en)
    }

    #[test]
    fn a_linha_do_filtro_volta_para_o_portugues_do_jogo() {
        let moldes = moldes();
        assert_eq!(moldes.len(), 4, "id que só existe em inglês fica de fora");
        // A frase do PoE2DB vem primeiro, mesmo com o molde do site à mão.
        assert_eq!(
            stat_line_pt("+46 to maximum Life", "explicit.stat_3299347043", &moldes).as_deref(),
            Some("+46 de vida máxima")
        );
        // O que a tabela do PoE2DB não tem vem do site: com o sinal do item e sem o "(Local)".
        assert_eq!(
            stat_line_pt("Bonded: 30 to maximum Mana", "rune.stat_bonded", &moldes).as_deref(),
            Some("Vinculado: 30 de mana máximo")
        );
        assert_eq!(
            stat_line_pt("+46 total maximum Life", "pseudo.pseudo_total_life", &moldes).as_deref(),
            Some("+46 total de Vida máxima")
        );
        // Molde do site diferente da linha (outro texto no mesmo id), id desconhecido ou sem par: fica em inglês.
        assert_eq!(stat_line_pt("Bonded: 30 to maximum Life", "rune.stat_bonded", &moldes), None);
        assert_eq!(stat_line_pt("+5 to Frobnication", "explicit.so_em_ingles", &moldes), None);
        assert_eq!(stat_line_pt("Algo sem molde 3", "", &StatTexts::new()), None);
    }

    #[test]
    fn rotulo_da_propriedade_no_portugues_do_cliente() {
        assert_eq!(pt_label("Energy Shield"), Some("Escudo de Energia"));
        assert_eq!(pt_label("Item Rarity"), Some("Raridade de Itens"));
        assert_eq!(pt_label("Physical DPS"), None);
    }

    #[test]
    fn item_magico_em_portugues_vira_a_base_em_ingles() {
        let mut dicts = dicts();
        // A base mais curta dentro do nome não ganha da mais longa.
        dicts.bases.insert("Anel".into(), "Ring".into());
        let texto = "\
Classe do Item: Anéis
Raridade: Mágico
Anel de Ouro do Bruto
--------
Nível do Item: 20
--------
+8 de Força";
        let em_ingles = translate_item_text(texto, &dicts);
        assert!(em_ingles.contains("\nGolden Hoop\n"), "{em_ingles}");
        let item = parse_item(&em_ingles).expect("é um item");
        assert_eq!(item.base, "Golden Hoop");

        // Palavra inteira: "Anel" não vale dentro de "Anelado", e o nome fica como veio.
        let sem_base = texto.replace("Anel de Ouro do Bruto", "Anelado do Bruto");
        assert!(translate_item_text(&sem_base, &dicts).contains("\nAnelado do Bruto\n"));
        // Raro não troca o nome: o nome aleatório fica, e a base vem na linha de baixo.
        let raro = texto.replace("Raridade: Mágico", "Raridade: Raro");
        assert!(translate_item_text(&raro, &dicts).contains("\nAnel de Ouro do Bruto\n"));
    }

    #[test]
    fn rompido_marca_em_ingles_e_utilizacoes_do_cliente_em_portugues() {
        let texto = "\
Classe do Item: Anéis
Raridade: Raro
Presságio Fatal
Anel de Ouro
--------
Nível do Item: 20
--------
+8 de Força (rune)
+45 ao Rating de Evasão (runa)
--------
Restam 10 utilizações
--------
Resta 1 utilização
--------
Item Rompido";
        let em_ingles = translate_item_text(texto, &dicts());
        let linhas: Vec<&str> = em_ingles.lines().collect();
        assert!(linhas.contains(&"+8 to Strength (rune)"), "{em_ingles}");
        assert!(linhas.contains(&"+45 to Evasion Rating (rune)"), "{em_ingles}");
        assert!(linhas.contains(&"10 uses remaining"), "{em_ingles}");
        assert!(linhas.contains(&"1 use remaining"), "{em_ingles}");
        assert_eq!(linhas.last(), Some(&"Fractured Item"));
    }

    #[test]
    fn reconhece_texto_de_cliente_em_portugues() {
        assert!(is_pt_item_text(ITEM_PT));
        assert!(is_pt_item_text("linha\nClasse do Item: Anéis"));
        assert!(!is_pt_item_text("Item Class: Rings"));
        assert!(!is_pt_item_text(""));
    }

    #[test]
    fn a_chave_de_comparacao_apaga_os_numeros() {
        assert_eq!(stat_key("+45 ao Rating de Evasão"), "# ao rating de evasão");
        // O `#` do site vira número e depois `#` de novo: a chave é a mesma.
        assert_eq!(stat_key("+# ao Rating de Evasão"), "# ao rating de evasão");
        // A faixa entre parênteses sai antes.
        assert_eq!(
            stat_key("+45(40-49) ao Rating de Evasão"),
            "# ao rating de evasão"
        );
        // Espaço repetido e caractere invisível do cliente.
        assert_eq!(stat_key("  +5\u{3164}  de   Força  "), "# de força");
        assert_eq!(stat_key("-7.5% de Dano"), "#% de dano");
    }

    #[test]
    fn o_mapa_cruza_as_duas_listas_pelo_id() {
        let mapa = build_stat_map(
            &[StatGroup {
                entries: vec![StatEntry {
                    id: "a".into(),
                    text: "+# de Força".into(),
                }],
            }],
            &[StatGroup {
                entries: vec![StatEntry {
                    id: "a".into(),
                    text: "+# to Strength".into(),
                }],
            }],
        );
        let candidatos = mapa.get("# de força").expect("tem de achar");
        assert_eq!(candidatos.len(), 1);
        assert_eq!(candidatos[0].en, "+# to Strength");
    }

    #[test]
    fn id_que_so_existe_num_idioma_fica_de_fora() {
        let dicts = dicts();
        assert!(!dicts.stat_pt_to_en.contains_key("# to dexterity"));
        assert!(!dicts.stat_pt_to_en.contains_key("# de destreza"));
    }

    #[test]
    fn modificador_de_varias_linhas_entra_linha_por_linha() {
        let dicts = dicts();
        // O item traz uma linha por vez.
        assert_eq!(
            translate_mod_line("Concede 30 de Espírito", &dicts),
            "Grants 30 Spirit"
        );
        assert_eq!(
            translate_mod_line("+50 de Vida Máxima", &dicts),
            "+50 to maximum Life"
        );
        // E o modificador inteiro também está no mapa.
        assert!(dicts
            .stat_pt_to_en
            .contains_key(&stat_key("Concede # de Espírito\n+# de Vida Máxima")));
    }

    #[test]
    fn o_numero_do_item_entra_no_texto_em_ingles() {
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("+45 ao Rating de Evasão", &dicts),
            "+45 to Evasion Rating"
        );
        // Com faixa, a faixa vai junto: é dela que sai a qualidade da rolagem.
        assert_eq!(
            translate_mod_line("+45(40-49) ao Rating de Evasão", &dicts),
            "+45(40-49) to Evasion Rating"
        );
    }

    /// A faixa de negativo a positivo traz o `+` no máximo (`(-40-+40)`), e passa inteira para o inglês.
    #[test]
    fn a_faixa_com_o_mais_no_maximo_tambem_e_traduzida() {
        assert_eq!(stat_key("+20(-40-+40) ao Rating de Evasão"), "# ao rating de evasão");
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("+20(-40-+40) ao Rating de Evasão", &dicts),
            "+20(-40-+40) to Evasion Rating"
        );
        assert_eq!(translate_mod_line("-7(-40-+40) de Força", &dicts), "-7(-40-+40) to Strength");
    }

    /// Texto em português com `-#` e em inglês com `less`: o número entra sem o sinal, senão viraria
    /// "menos menos".
    /// Um anel com uma linha de modificador, no português do jogo, e as linhas dela em inglês.
    fn linhas_em_ingles(linhas: &str, pares: &[(&str, &str)]) -> String {
        let lado = |pega: fn(&(&str, &str)) -> String| {
            let entries = pares.iter().enumerate().map(|(n, par)| StatEntry { id: format!("explicit.stat_{n}"), text: pega(par) });
            vec![StatGroup { entries: entries.collect() }]
        };
        let mapa = build_stat_map(&lado(|par| par.0.into()), &lado(|par| par.1.into()));
        let dicts = PtDicts { stat_pt_to_en: mapa, ..PtDicts::default() };
        let item = format!("Classe do Item: Anéis\nRaridade: Raro\nA\nB\n--------\nNível do Item: 80\n--------\n{linhas}");
        let traduzido = translate_item_text(&item, &dicts);
        traduzido.rsplit_once("--------\n").expect("tem a seção dos modificadores").1.to_string()
    }

    #[test]
    fn o_sinal_do_item_decide_o_sentido() {
        // O site só tem o `less`; com `+` o item diz o contrário dele, e a frase vem dos textos do jogo.
        let vida = [("-#% de vida máxima", "#% less maximum Life")];
        assert_eq!(linhas_em_ingles("-12% de vida máxima", &vida), "12% less maximum Life");
        assert_eq!(linhas_em_ingles("\u{3164}+12% de vida máxima", &vida), "+12% more maximum Life");
        // Aqui o `-#` é só do português: o inglês do site é `increased`, e o valor fica negativo.
        let reserva = [(
            "-#% de eficiência na reserva de espírito das habilidades",
            "#% increased Spirit Reservation Efficiency of Skills",
        )];
        assert_eq!(
            linhas_em_ingles("-12% de eficiência na reserva de espírito das habilidades", &reserva),
            "-12% increased Spirit Reservation Efficiency of Skills"
        );
    }

    #[test]
    fn a_frase_que_o_site_nao_tem_vem_dos_textos_do_jogo() {
        assert_eq!(linhas_em_ingles("Lacaios revivem 10% mais devagar", &[]), "Minions Revive 10% slower");
        // O site só a tem com o `(Frasco)` ou o `(Talismã)` no fim.
        assert_eq!(linhas_em_ingles("Duração aumentada em 21%", &[]), "21% increased Duration");
    }

    #[test]
    fn a_frase_de_varias_linhas_vai_inteira() {
        // O número está em linhas diferentes nos dois idiomas.
        let joia = [(
            "Efeito das habilidades passivas dos encaixes de joia\ncontendo joias raras corrompidas aumentado em #%",
            "#% increased Effect of Jewel Socket Passive Skills\ncontaining Corrupted Rare Jewels",
        ), ("# de Força", "# to Strength")];
        assert_eq!(
            linhas_em_ingles(
                "Efeito das habilidades passivas dos encaixes de joia\ncontendo joias raras corrompidas aumentado em 30%\n+5 de Força",
                &joia
            ),
            "30% increased Effect of Jewel Socket Passive Skills\ncontaining Corrupted Rare Jewels\n+5 to Strength"
        );
    }

    #[test]
    fn sentido_invertido_perde_o_sinal() {
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("-7% de Dano com Ataques", &dicts),
            "7% less Damage with Attacks"
        );
    }

    /// O site em português só tem `aumentado`; o jogo escreve `reduzidos`. A frase oficial do PoE2DB
    /// (`modificadores.tsv`) traduz, e a checagem de preço troca o sentido depois, no texto em inglês.
    #[test]
    fn o_reduzido_que_o_site_nao_tem_vem_da_frase_oficial() {
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("Requisitos de atributo reduzidos em 15%", &dicts),
            "15% reduced Attribute Requirements"
        );
        assert_eq!(
            translate_mod_line("Requisitos de atributo reduzidos em 15(11-15)% (rompido)", &dicts),
            "15(11-15)% reduced Attribute Requirements (fractured)"
        );
        // O site vem primeiro: a frase oficial só entra no que ele não acha.
        assert_eq!(translate_mod_line("+45 ao Rating de Evasão", &dicts), "+45 to Evasion Rating");
    }

    #[test]
    fn linha_que_nao_esta_no_mapa_fica_como_veio() {
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("Algo que o site não conhece", &dicts),
            "Algo que o site não conhece"
        );
    }

    #[test]
    fn a_marca_do_fim_da_linha_e_traduzida() {
        let dicts = dicts();
        assert_eq!(
            translate_mod_line("+8 de Força (runa)", &dicts),
            "+8 to Strength (rune)"
        );
        assert_eq!(
            translate_mod_line("+8 de Força (implícito)", &dicts),
            "+8 to Strength (implicit)"
        );
        assert_eq!(
            translate_mod_line("+8 de Força (rompido)", &dicts),
            "+8 to Strength (fractured)"
        );
        assert_eq!(
            translate_mod_line("+8 de Força — Valor não escalável", &dicts),
            "+8 to Strength — Unscalable Value"
        );
    }

    #[test]
    fn o_cabecalho_do_mod_vira_o_formato_em_ingles() {
        assert_eq!(
            translate_header("{ Modificador de Prefixo \"Esgrimista\" (Nível: 3) — Defesas }"),
            "{ Prefix Modifier \"Esgrimista\" (Tier: 3) — Defesas }"
        );
        assert_eq!(
            translate_header("{ Modificador de Sufixo \"do Bruto\" }"),
            "{ Suffix Modifier \"do Bruto\" }"
        );
        assert_eq!(
            translate_header("{ Modificador Implícito }"),
            "{ Implicit Modifier }"
        );
        assert_eq!(
            translate_header("{ Modificador de Prefixo Profanado (Nível: 2) }"),
            "{ Desecrated Prefix Modifier (Tier: 2) }"
        );
        assert_eq!(
            translate_header("{ Modificador de Runa }"),
            "{ Rune Modifier }"
        );
        // Cabeçalho que não casa com o padrão volta como veio.
        assert_eq!(translate_header("{ sem fechar"), "{ sem fechar");
    }

    #[test]
    fn os_rotulos_de_propriedade_sao_traduzidos() {
        let dicts = dicts();
        assert_eq!(
            translate_property("Classe do Item: Anéis", &dicts).as_deref(),
            Some("Item Class: Rings")
        );
        assert_eq!(
            translate_property("Raridade: Raro", &dicts).as_deref(),
            Some("Rarity: Rare")
        );
        assert_eq!(
            translate_property("Evasão: 240 (aumentado)", &dicts).as_deref(),
            Some("Evasion: 240 (augmented)")
        );
        assert_eq!(
            translate_property("Nível: 45 (não atendido)", &dicts).as_deref(),
            Some("Level: 45 (unmet)")
        );
        // Rótulo que não está na tabela não é propriedade.
        assert_eq!(translate_property("Qualquer coisa: 3", &dicts), None);
    }

    /// O teste que importa: um item em português passa pela tradução e sai legível pelo
    /// [`crate::item::parse_item`], que só entende inglês.
    #[test]
    fn item_em_portugues_vira_item_lido_pelo_parser() {
        let dicts = dicts();
        let em_ingles = translate_item_text(ITEM_PT, &dicts);
        let item = parse_item(&em_ingles).expect("depois da tradução tem de virar item");

        assert_eq!(item.item_class, "Rings");
        assert_eq!(item.rarity, "Rare");
        // Nome aleatório de raro não está em lista nenhuma: fica como o jogo deu.
        assert_eq!(item.name, "Presságio Fatal");
        assert_eq!(item.base, "Golden Hoop");
        assert_eq!(item.level_req, Some(12));
        assert_eq!(item.item_level, Some(20));
        assert!(item.corrupted);
        assert!(item.advanced);

        assert_eq!(item.mods.len(), 2);
        assert_eq!(item.mods[0].kind, crate::item::ModKind::Prefix);
        assert_eq!(item.mods[0].tier, Some(3));
        assert_eq!(item.mods[0].text_lines(), vec!["+45 to Evasion Rating"]);
        assert_eq!(item.mods[0].roll, Some(5.0 / 9.0));
        assert_eq!(item.mods[1].kind, crate::item::ModKind::Suffix);
        assert_eq!(item.mods[1].text_lines(), vec!["+8 to Strength"]);
    }

    #[test]
    fn texto_que_ja_esta_em_ingles_passa_batido() {
        let dicts = dicts();
        let em_ingles = "Item Class: Rings\nRarity: Rare\nAnel\nBase";
        assert_eq!(translate_item_text(em_ingles, &dicts), em_ingles);
    }

    #[test]
    fn o_bloco_de_requisitos_em_varias_linhas() {
        let dicts = dicts();
        let texto = "\
Classe do Item: Anéis
Raridade: Raro
Nome
Anel de Ouro
--------
Requisitos:
Nível: 45
Força: 30
For: 20
--------
Nível do Item: 50";
        let saida = translate_item_text(texto, &dicts);
        assert!(saida.contains("Requirements:\nLevel: 45\nStrength: 30\nStr: 20"), "{saida}");
        let item = parse_item(&saida).expect("é um item");
        assert_eq!(item.level_req, Some(45));
        assert_eq!(item.attrs.len(), 2);
    }

    #[test]
    fn requer_numa_linha_so() {
        let dicts = dicts();
        let texto = "Classe do Item: Anéis\nRaridade: Raro\nNome\nAnel de Ouro\n--------\nRequer: Nível 55, 30 For, 20 Int\n--------\nNível do Item: 60";
        let saida = translate_item_text(texto, &dicts);
        assert!(saida.contains("Requires: Level 55, 30 Str, 20 Int"), "{saida}");
    }

    #[test]
    fn os_estados_do_item_em_portugues() {
        let dicts = dicts();
        for (portugues, ingles) in [
            ("Corrompido", "Corrupted"),
            ("Espelhado", "Mirrored"),
            ("Não identificado", "Unidentified"),
            ("Não Identificado", "Unidentified"),
            ("Santificado", "Sanctified"),
        ] {
            let texto = format!(
                "Classe do Item: Anéis\nRaridade: Raro\nNome\nAnel de Ouro\n--------\nNível do Item: 50\n--------\n{portugues}"
            );
            let saida = translate_item_text(&texto, &dicts);
            assert!(saida.ends_with(ingles), "{portugues} deu {saida}");
        }
    }

    #[test]
    fn o_nome_de_unico_e_traduzido() {
        let dicts = dicts();
        let texto = "Classe do Item: Anéis\nRaridade: Único\nEspelho de Kalandra\nAnel de Ouro\n--------\nNível do Item: 50";
        let saida = translate_item_text(texto, &dicts);
        let item = parse_item(&saida).expect("é um item");
        assert_eq!(item.rarity, "Unique");
        assert_eq!(item.name, "Mirror of Kalandra");
        assert_eq!(item.base, "Golden Hoop");
    }

    // ── alinhamento das listas do trade ──

    fn entrada(nome: &str) -> NameEntry {
        NameEntry {
            name: Some(nome.to_string()),
            ..NameEntry::default()
        }
    }

    fn grupo(id: &str, nomes: &[&str]) -> NameGroup {
        NameGroup {
            id: Some(id.to_string()),
            entries: nomes.iter().map(|nome| entrada(nome)).collect(),
        }
    }

    #[test]
    fn listas_do_mesmo_tamanho_casam_uma_a_uma() {
        let en = [grupo("currency", &["Chaos Orb", "Divine Orb"])];
        let pt = [grupo("currency", &["Orbe do Caos", "Orbe Divino"])];
        let mapa = build_name_map(&en, &pt, &[], &[]);
        assert_eq!(mapa.get("Orbe do Caos").map(String::as_str), Some("Chaos Orb"));
        assert_eq!(mapa.get("Orbe Divino").map(String::as_str), Some("Divine Orb"));
    }

    /// O português pode ter entradas que o inglês não tem: o alinhamento pula a entrada sobrando em
    /// vez de embaralhar tudo depois dela.
    #[test]
    fn entrada_sobrando_no_portugues_e_pulada() {
        let en = [grupo("currency", &["Chaos Orb", "Divine Orb", "Exalted Orb"])];
        let pt = [grupo(
            "currency",
            &["Chaos Orb", "Entrada Que Nao Existe", "Divine Orb", "Exalted Orb"],
        )];
        let mapa = build_name_map(&en, &pt, &[], &[]);
        assert_eq!(mapa.get("Chaos Orb").map(String::as_str), Some("Chaos Orb"));
        assert_eq!(mapa.get("Divine Orb").map(String::as_str), Some("Divine Orb"));
        assert_eq!(mapa.get("Exalted Orb").map(String::as_str), Some("Exalted Orb"));
        assert_eq!(mapa.get("Entrada Que Nao Existe"), None);
    }

    #[test]
    fn grupo_com_id_diferente_nao_e_alinhado() {
        let en = [grupo("currency", &["Chaos Orb"])];
        let pt = [grupo("fragments", &["Orbe do Caos"])];
        assert!(build_name_map(&en, &pt, &[], &[]).is_empty());
    }

    #[test]
    fn os_tres_campos_da_entrada_entram_no_mapa() {
        let en = [NameGroup {
            id: Some("x".into()),
            entries: vec![NameEntry {
                name: Some("Astramentis".into()),
                kind: Some("Stellar Amulet".into()),
                text: Some("Astramentis Stellar Amulet".into()),
            }],
        }];
        let pt = [NameGroup {
            id: Some("x".into()),
            entries: vec![NameEntry {
                name: Some("Astramentis".into()),
                kind: Some("Amuleto Estelar".into()),
                text: Some("Astramentis Amuleto Estelar".into()),
            }],
        }];
        let mapa = build_name_map(&en, &pt, &[], &[]);
        assert_eq!(
            mapa.get("Amuleto Estelar").map(String::as_str),
            Some("Stellar Amulet")
        );
        assert_eq!(
            mapa.get("Astramentis Amuleto Estelar").map(String::as_str),
            Some("Astramentis Stellar Amulet")
        );
    }

    #[test]
    fn nome_sem_acento_e_igual_ao_com_acento_na_comparacao() {
        assert_eq!(strip_accents("Zênite Ação Força"), "zenite acao forca");
        // Trigramas iguais para os dois.
        assert_eq!(trigrams("Zênite"), trigrams("Zenite"));
    }

    /// Quando duas entradas em inglês têm a mesma tradução, só uma entra — e é a de baixo, porque o
    /// caminho é percorrido do fim para o começo e quem chega primeiro ao mapa fica (é o
    /// `!out.has(b)` do app em Electron).
    #[test]
    fn traducao_repetida_entra_uma_vez_so() {
        let en = [grupo("x", &["Primeiro", "Segundo"])];
        let pt = [grupo("x", &["Mesmo Nome", "Mesmo Nome"])];
        let mapa = build_name_map(&en, &pt, &[], &[]);
        assert_eq!(mapa.len(), 1);
        assert_eq!(mapa.get("Mesmo Nome").map(String::as_str), Some("Segundo"));
    }
}
