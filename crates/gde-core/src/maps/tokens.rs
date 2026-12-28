//! O trecho de busca de cada modificador de mapa: o menor pedaço do texto que só ele tem.
//!
//! A busca do jogo testa **cada linha** do item, uma por vez: os modificadores, as propriedades, o nome e até a nota de
//! preço de quem está vendendo. Por isso um trecho só serve se não aparecer no texto de outro modificador, nas linhas
//! que toda pedra-guia tem, no nome de uma pedra-guia (rara ou mágica) nem numa nota de preço.
//!
//! Porte do `map-regex.ts` (`buildMapTokens`) do Guia do Exilado de origem, no commit `305b480` (26/12/2026, MIT).

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::data::{GameNames, MapModDef};

/// Texto que aparece em (quase) toda pedra-guia e que um trecho de busca não pode acertar por engano.
const COMMON: &[&str] = &[
    "waystone (tier #)",
    "waystone drop chance",
    "item quantity",
    "item rarity",
    "monster pack size",
    "pack size",
    "monster rarity",
    "monster effectiveness",
    "monster level",
    "magic monsters",
    "rare monsters",
    "experience gained",
    "revives available",
    "item level",
    "corrupted",
    "unidentified",
    "unmodifiable",
    "sanctified",
    "waystone",
    "can be used in a map device, allowing you to enter a map. waystones can only be used once.",
    // Linhas extras que os mods atuais trazem (poe2db, Waystones).
    "# more waystones found in area",
    "# more rarity of items found in this area",
    "# more pack size",
    "# more magic and rare monsters",
    "rare monsters have # more chance of monster modifiers",
    "monsters have # more effectiveness",
    "# increased rare monsters",
    "# increased waystones found in area",
];

/// O mesmo, no jogo em português.
const COMMON_PT: &[&str] = &[
    "nível da pedra-guia",
    "pedra-guia (nível #)",
    "nível dos monstros",
    "chance de obtenção de pedra-guia",
    "quantidade de itens",
    "raridade de itens",
    "tamanho de grupos de monstros",
    "raridade de monstros",
    "efetividade do monstro",
    "efetividade dos monstros",
    "sem identificação",
    "pode ser usada em um dispositivo de mapas para acessar um mapa. pedras-guia só podem ser usadas uma vez.",
    "renascimentos disponíveis",
    "nível do item",
    "corrompido",
    "não identificado",
    "pedra-guia",
    "pedras-guia encontradas na área",
    "raridade de itens encontrados nesta área",
    "tamanho de grupos",
    "monstros mágicos e raros",
    "modificadores de monstros",
    "efetividade",
    "monstros raros",
];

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
/// qualquer outra linha.
pub fn price_notes(names: GameNames) -> Vec<String> {
    let label = if names == GameNames::Pt { "nota" } else { "note" };
    ["~b/o", "~price"]
        .iter()
        .flat_map(|kind| NOTE_CURRENCIES.iter().map(move |coin| format!("{label}: {kind} # {coin}")))
        .collect()
}

const NAMES: &str = include_str!("../../../../assets/data/waystone-nomes.tsv");

/// Os nomes que uma pedra-guia pode ter (`assets/data/waystone-nomes.tsv`), em minúsculas.
pub struct WaystoneNames {
    /// Primeira e segunda palavra do nome de uma rara em inglês (`Profane Gambit`).
    pub first: Vec<String>,
    pub second: Vec<String>,
    /// As palavras do nome de uma rara em português, que junta duas em qualquer ordem, com ou sem espaço.
    pub pt: Vec<Vec<char>>,
    /// O nome de uma mágica em inglês: `<prefixo> waystone` e `waystone <sufixo>`.
    pub magic_en: Vec<String>,
    /// E em português: `pedra-guia <afixo>` e `<afixo> pedra-guia`.
    pub magic_pt: Vec<String>,
}

/// Lidos uma vez só.
pub fn waystone_names() -> &'static WaystoneNames {
    static LIDOS: OnceLock<WaystoneNames> = OnceLock::new();
    LIDOS.get_or_init(|| {
        let lista = |chave: &str, separador: char| -> Vec<String> {
            NAMES
                .lines()
                .filter_map(|linha| linha.split_once('\t'))
                .filter(|(nome, _)| *nome == chave)
                .flat_map(|(_, valores)| valores.split(separador))
                .map(|valor| valor.trim().to_lowercase())
                .filter(|valor| !valor.is_empty())
                .collect()
        };
        let afixos_pt = lista("affix-pt", '|');
        WaystoneNames {
            first: lista("first", ' '),
            second: lista("second", ' '),
            pt: lista("pt", ' ').iter().map(|palavra| palavra.chars().collect()).collect(),
            magic_en: lista("prefix", '|')
                .iter()
                .map(|prefixo| format!("{prefixo} waystone"))
                .chain(lista("suffix", '|').iter().map(|sufixo| format!("waystone {sufixo}")))
                .collect(),
            magic_pt: afixos_pt
                .iter()
                .flat_map(|afixo| [format!("pedra-guia {afixo}"), format!("{afixo} pedra-guia")])
                .collect(),
        }
    })
}

/// O texto do padrão em minúsculas, com espaço simples.
fn plain(pattern: &str) -> String {
    pattern.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Os pedaços sem número: o trecho de busca não pode atravessar o `#`.
fn segments(line: &str) -> Vec<Vec<char>> {
    line.split('#').map(str::trim).filter(|parte| !parte.is_empty()).map(|parte| parte.chars().collect()).collect()
}

/// O texto de um modificador num idioma: as variantes (cada uma com as suas linhas) e todas as linhas juntas.
struct Texts<'d> {
    id: &'d str,
    variants: Vec<Vec<String>>,
    lines: Vec<String>,
}

fn texts<'d>(defs: &'d [MapModDef], names: GameNames) -> Vec<Texts<'d>> {
    defs.iter()
        .map(|def| {
            let padroes = if names == GameNames::Pt { &def.pt_patterns } else { &def.patterns };
            let variants: Vec<Vec<String>> =
                padroes.iter().map(|padrao| padrao.iter().map(|linha| plain(linha)).collect()).collect();
            let lines = variants.iter().flatten().cloned().collect();
            Texts { id: &def.id, variants, lines }
        })
        .collect()
}

/// O que o trecho de um modificador não pode acertar: o texto dos outros, as linhas comuns, as notas de preço e os
/// nomes de pedra-guia mágica.
///
/// Um modificador cujas linhas aparecem **todas** dentro de outro maior pode acender o maior também: o item tem a
/// linha de verdade. Por isso o maior não entra nos proibidos dele.
fn banned(all: &[Texts<'_>], own: &Texts<'_>, names: GameNames) -> Vec<Vec<char>> {
    let nomes = waystone_names();
    let (comuns, magicos) =
        if names == GameNames::Pt { (COMMON_PT, &nomes.magic_pt) } else { (COMMON, &nomes.magic_en) };
    all.iter()
        .filter(|outro| outro.id != own.id && !own.lines.iter().all(|linha| outro.lines.contains(linha)))
        .flat_map(|outro| outro.lines.iter().cloned())
        .chain(comuns.iter().map(|texto| (*texto).to_owned()))
        .chain(price_notes(names))
        .chain(magicos.iter().cloned())
        .map(|texto| texto.replace('#', " ").chars().collect())
        .collect()
}

/// `needle` está em `hay` a partir de `at`? O `.` do trecho vale por qualquer letra, como na busca do jogo.
fn fits_at(hay: &[char], at: usize, needle: &[char]) -> bool {
    hay.len() >= at + needle.len() && needle.iter().zip(&hay[at..]).all(|(n, h)| *n == '.' || n == h)
}

fn fits(hay: &[char], needle: &[char]) -> bool {
    hay.len() >= needle.len() && (0..=hay.len() - needle.len()).any(|at| fits_at(hay, at, needle))
}

/// O trecho acerta o nome de uma pedra-guia rara em inglês? O nome é `<primeira> <segunda>`, numa linha só dele.
fn hits_name_en(trecho: &str) -> bool {
    let nomes = waystone_names();
    match trecho.split_once(' ') {
        None => nomes.first.iter().chain(&nomes.second).any(|palavra| palavra.contains(trecho)),
        Some((_, direita)) if direita.contains(' ') => false,
        Some((esquerda, direita)) => {
            nomes.first.iter().any(|palavra| palavra.ends_with(esquerda))
                && nomes.second.iter().any(|palavra| palavra.starts_with(direita))
        }
    }
}

/// O mesmo em português, em que o nome junta duas palavras em qualquer ordem, com espaço ou coladas
/// (`EmblemaCósmico`): o trecho não pode caber dentro de uma palavra nem atravessar a emenda.
fn hits_name_pt(trecho: &[char]) -> bool {
    let palavras = &waystone_names().pt;
    let tem_espaco = |parte: &[char]| parte.contains(&' ');
    if !tem_espaco(trecho) && palavras.iter().any(|palavra| fits(palavra, trecho)) {
        return true;
    }
    let termina = |parte: &[char]| {
        palavras.iter().any(|palavra| palavra.len() >= parte.len() && fits_at(palavra, palavra.len() - parte.len(), parte))
    };
    let comeca = |parte: &[char]| palavras.iter().any(|palavra| fits_at(palavra, 0, parte));
    for corte in 1..trecho.len() {
        let (esquerda, direita) = trecho.split_at(corte);
        // Emenda colada: "...fim" + "começo...".
        if !tem_espaco(esquerda) && !tem_espaco(direita) && termina(esquerda) && comeca(direita) {
            return true;
        }
        // Emenda com espaço: o próprio espaço, ou um "." no lugar dele.
        if (trecho[corte] == ' ' || trecho[corte] == '.') && corte + 1 < trecho.len() {
            let direita = &trecho[corte + 1..];
            if !tem_espaco(esquerda) && !tem_espaco(direita) && termina(esquerda) && comeca(direita) {
                return true;
            }
        }
    }
    false
}

/// Só o número separa o "Rare Monsters have 1 additional Modifier" das outras linhas de monstro raro.
const EN_FIXED: &[(&str, &str)] = &[("013", r"re monsters have \d a")];

/// As regras de um idioma: o tamanho mínimo do trecho, o que o trecho pode ter e o nome que ele não pode acertar.
struct Rules {
    names: GameNames,
    min_len: usize,
}

impl Rules {
    /// Em português, tudo que não é letra sem acento vira `.`: o campo do jogo aceita regex, e assim o trecho não
    /// depende de como o teclado escreve o acento.
    fn shown(&self, segmento: &[char]) -> Vec<char> {
        if self.names == GameNames::En {
            return segmento.to_vec();
        }
        segmento.iter().map(|c| if matches!(c, 'a'..='z' | '\'' | ' ' | '-') { *c } else { '.' }).collect()
    }

    /// O trecho tem a forma que a busca aceita?
    fn well_formed(&self, trecho: &[char]) -> bool {
        let letra = |c: &char| c.is_ascii_lowercase();
        let (Some(primeira), Some(ultima)) = (trecho.first(), trecho.last()) else {
            return false;
        };
        if !letra(primeira) || !letra(ultima) {
            return false;
        }
        if self.names == GameNames::En {
            return trecho.iter().all(|c| letra(c) || matches!(c, '\'' | ' '));
        }
        trecho.iter().all(|c| letra(c) || matches!(c, '.' | '\'' | ' ' | '-'))
            && trecho.iter().filter(|c| **c == '.').count() <= 2
            // Trecho que atravessa espaço: cada pedaço com pelo menos 2 letras ("da d" acerta texto demais).
            && !trecho.split(|c| *c == ' ').any(|pedaco| pedaco.len() == 1)
    }

    fn hits_name(&self, trecho: &[char]) -> bool {
        if self.names == GameNames::En {
            hits_name_en(&trecho.iter().collect::<String>())
        } else {
            hits_name_pt(trecho)
        }
    }
}

/// O trecho curto que identifica cada modificador na busca do jogo, no idioma em que o jogo está.
///
/// Para cada modificador escolhe o menor trecho do texto que **não** aparece em nenhum outro modificador, nas linhas
/// que toda pedra-guia tem, num nome de pedra-guia nem numa nota de preço. Prefere um pedaço de palavra (`enf`); se
/// não houver, aceita atravessar um espaço (`re ch`). Modificador sem trecho único fica de fora da busca, e a tela
/// avisa.
pub fn build_map_tokens(defs: &[MapModDef], names: GameNames) -> HashMap<String, String> {
    let regras = Rules { names, min_len: if names == GameNames::Pt { 4 } else { 3 } };
    let todos = texts(defs, names);
    let mut out = HashMap::new();
    for proprio in &todos {
        if proprio.lines.is_empty() {
            continue;
        }
        if names == GameNames::En {
            if let Some((_, fixo)) = EN_FIXED.iter().find(|(id, _)| *id == proprio.id) {
                out.insert(proprio.id.to_owned(), (*fixo).to_owned());
                continue;
            }
        }
        let proibidos = banned(&todos, proprio, names);
        let por_variante: Vec<Vec<Vec<Vec<char>>>> = proprio
            .variants
            .iter()
            .map(|variante| variante.iter().map(|linha| segments(linha)).collect())
            .collect();
        let na_linha = |segmentos: &[Vec<char>], trecho: &[char]| segmentos.iter().any(|seg| fits(seg, trecho));
        // Tem de aparecer em TODAS as linhas de todas as variantes ("increased" e "additional")...
        let em_todas = |trecho: &[char]| por_variante.iter().flatten().all(|linha| na_linha(linha, trecho));
        // ...ou, num modificador de várias linhas sem nada em comum, em uma linha de cada variante: a busca vê o
        // item inteiro.
        let em_cada_variante = |trecho: &[char]| {
            por_variante.iter().all(|variante| variante.iter().any(|linha| na_linha(linha, trecho)))
        };
        let escolher = |segmentos: &[Vec<char>], aparece: &dyn Fn(&[char]) -> bool, com_espaco: bool| {
            for tamanho in regras.min_len..=24 {
                for segmento in segmentos {
                    let visto = regras.shown(segmento);
                    if visto.len() < tamanho {
                        continue;
                    }
                    for inicio in 0..=visto.len() - tamanho {
                        let trecho = &visto[inicio..inicio + tamanho];
                        if !com_espaco && trecho.contains(&' ') {
                            continue;
                        }
                        // O nome vem por último: é de longe a conferência mais lenta.
                        if regras.well_formed(trecho)
                            && aparece(trecho)
                            && !proibidos.iter().any(|proibido| fits(proibido, trecho))
                            && !regras.hits_name(trecho)
                        {
                            return Some(trecho.iter().collect::<String>());
                        }
                    }
                }
            }
            None
        };
        let Some(primeira) = por_variante.first() else {
            continue;
        };
        let da_primeira_linha = primeira.first().cloned().unwrap_or_default();
        let mut melhor = escolher(&da_primeira_linha, &em_todas, false)
            .or_else(|| escolher(&da_primeira_linha, &em_todas, true));
        if melhor.is_none() && proprio.variants.iter().any(|variante| variante.len() > 1) {
            let da_primeira_variante: Vec<Vec<char>> = primeira.iter().flatten().cloned().collect();
            melhor = escolher(&da_primeira_variante, &em_cada_variante, false)
                .or_else(|| escolher(&da_primeira_variante, &em_cada_variante, true));
        }
        if let Some(trecho) = melhor {
            out.insert(proprio.id.to_owned(), trecho);
        }
    }
    out
}

/// O trecho acerta esta linha do jogo? Como o campo de busca: sem diferenciar maiúscula, `.` por qualquer letra e
/// `\d` por um algarismo. Serve aos testes e a quem quiser conferir uma busca contra um item copiado.
pub fn token_hits(token: &str, line: &str) -> bool {
    let linha: Vec<char> = line.to_lowercase().chars().collect();
    let mut partes: Vec<char> = Vec::new();
    let mut letras = token.chars();
    while let Some(c) = letras.next() {
        if c == '\\' {
            // Só o `\d` aparece num trecho de modificador; marcado com um caractere que texto nenhum tem.
            if letras.next() == Some('d') {
                partes.push('\u{1}');
            }
        } else {
            partes.push(c);
        }
    }
    let casa = |n: char, h: char| match n {
        '.' => true,
        '\u{1}' => h.is_ascii_digit(),
        _ => n == h,
    };
    linha.len() >= partes.len()
        && (0..=linha.len() - partes.len())
            .any(|inicio| partes.iter().zip(&linha[inicio..]).all(|(n, h)| casa(*n, *h)))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::data::GameData;

    fn dados() -> GameData {
        GameData::load().expect("dados embutidos")
    }

    const IDIOMAS: [GameNames; 2] = [GameNames::En, GameNames::Pt];

    /// Todo modificador que rola hoje ganha um trecho, nos dois idiomas. Até 28/12/2026 o `031` (crítico dos
    /// monstros) ficava de fora: as duas linhas dele não têm nada em comum que só ele tenha, e agora basta uma.
    #[test]
    fn todo_mod_atual_ganha_um_trecho_nos_dois_idiomas() {
        let dados = dados();
        for names in IDIOMAS {
            let tokens = dados.map_tokens(names);
            let sem: Vec<&str> = dados
                .map_mods
                .iter()
                .filter(|def| def.id != "000" && !def.legacy && def.prop.is_none() && !tokens.contains_key(&def.id))
                .map(|def| def.id.as_str())
                .collect();
            assert!(sem.is_empty(), "{names:?}: sem trecho {sem:?}");
        }
        assert_eq!(dados.map_tokens(GameNames::En).get("031").map(String::as_str), Some("bon"));
    }

    /// O trecho de um modificador não acerta o texto de outro. A exceção é o modificador que cabe inteiro dentro de
    /// um maior: aí o item tem a linha de verdade.
    #[test]
    fn o_trecho_nao_acerta_outro_modificador() {
        let dados = dados();
        for names in IDIOMAS {
            let todos = texts(&dados.map_mods, names);
            for (id, trecho) in dados.map_tokens(names) {
                let proprio = todos.iter().find(|textos| textos.id == id).expect("o modificador existe");
                for outro in todos.iter().filter(|outro| outro.id != *id) {
                    if proprio.lines.iter().all(|linha| outro.lines.contains(linha)) {
                        continue;
                    }
                    for linha in &outro.lines {
                        assert!(
                            !token_hits(trecho, &linha.replace('#', " ")),
                            "{names:?}: o trecho {trecho:?} do {id} acerta o {}: {linha}",
                            outro.id
                        );
                    }
                }
            }
        }
    }

    /// E acerta todas as formas do próprio modificador: ou todas as linhas, ou uma linha de cada variante.
    #[test]
    fn o_trecho_acerta_todas_as_variantes_do_proprio_modificador() {
        let dados = dados();
        for names in IDIOMAS {
            let todos = texts(&dados.map_mods, names);
            for (id, trecho) in dados.map_tokens(names) {
                let proprio = todos.iter().find(|textos| textos.id == id).expect("o modificador existe");
                for variante in &proprio.variants {
                    // Com o número do item no lugar do `#`, como o jogo mostra.
                    assert!(
                        variante.iter().any(|linha| token_hits(trecho, &linha.replace('#', "1"))),
                        "{names:?}: o trecho {trecho:?} do {id} não acerta {variante:?}"
                    );
                }
            }
        }
    }

    /// Nenhum trecho acerta uma linha que toda pedra-guia tem, o nome de uma mágica nem a nota de preço de quem
    /// vende.
    #[test]
    fn o_trecho_nao_acerta_o_que_todo_item_tem() {
        let dados = dados();
        let nomes = waystone_names();
        for names in IDIOMAS {
            let (comuns, magicos) =
                if names == GameNames::Pt { (COMMON_PT, &nomes.magic_pt) } else { (COMMON, &nomes.magic_en) };
            let linhas: Vec<String> = comuns
                .iter()
                .map(|linha| (*linha).to_owned())
                .chain(magicos.iter().cloned())
                .chain(price_notes(names))
                .map(|linha| linha.replace('#', "15"))
                .collect();
            assert!(linhas.len() > 150, "{}", linhas.len());
            for (id, trecho) in dados.map_tokens(names) {
                for linha in &linhas {
                    assert!(!token_hits(trecho, linha), "{names:?}: o trecho {trecho:?} do {id} acerta \"{linha}\"");
                }
            }
        }
    }

    /// Nenhum trecho em inglês acerta o nome de uma pedra-guia rara: são as 1.904 combinações de primeira e segunda
    /// palavra. Antes de 28/12/2026 o app não olhava os nomes, e trechos como `col` (de "Cold") acendiam a
    /// "Colossal Expedition".
    #[test]
    fn o_trecho_em_ingles_nao_acerta_nome_de_pedra_guia_rara() {
        let dados = dados();
        let nomes = waystone_names();
        assert_eq!(nomes.first.len() * nomes.second.len(), 1904);
        let todos: Vec<String> = nomes
            .first
            .iter()
            .flat_map(|primeira| nomes.second.iter().map(move |segunda| format!("{primeira} {segunda}")))
            .collect();
        for (id, trecho) in dados.map_tokens(GameNames::En) {
            if let Some(nome) = todos.iter().find(|nome| token_hits(trecho, nome)) {
                panic!("o trecho {trecho:?} do {id} acerta o nome \"{nome}\"");
            }
        }
    }

    /// Em português o nome junta duas palavras em qualquer ordem, com espaço ou coladas: nenhum trecho cabe numa
    /// palavra nem atravessa a emenda.
    #[test]
    fn o_trecho_em_portugues_nao_acerta_nome_de_pedra_guia_rara() {
        let dados = dados();
        let palavras: Vec<String> = waystone_names().pt.iter().map(|palavra| palavra.iter().collect()).collect();
        assert!(palavras.len() > 200);
        // As palavras em que o trecho poderia começar ou acabar: só essas precisam formar par.
        for (id, trecho) in dados.map_tokens(GameNames::Pt) {
            for palavra in &palavras {
                assert!(!token_hits(trecho, palavra), "o trecho {trecho:?} do {id} cabe em \"{palavra}\"");
            }
            let letras: Vec<char> = trecho.chars().collect();
            let pode_acabar: Vec<&String> = palavras
                .iter()
                .filter(|palavra| {
                    let fim: Vec<char> = palavra.chars().rev().take(letras.len()).collect::<Vec<_>>().into_iter().rev().collect();
                    (1..letras.len()).any(|corte| fim.len() >= corte && fits_at(&fim, fim.len() - corte, &letras[..corte]))
                })
                .collect();
            for primeira in pode_acabar {
                for segunda in &palavras {
                    for nome in [format!("{primeira} {segunda}"), format!("{primeira}{segunda}")] {
                        assert!(!token_hits(trecho, &nome), "o trecho {trecho:?} do {id} acerta o nome \"{nome}\"");
                    }
                }
            }
        }
    }

    /// Os nomes vêm do arquivo de dados, todos em minúsculas e sem repetir.
    #[test]
    fn os_nomes_de_pedra_guia_sao_lidos_do_arquivo() {
        let nomes = waystone_names();
        assert_eq!((nomes.first.len(), nomes.second.len(), nomes.pt.len()), (68, 28, 211));
        assert_eq!((nomes.magic_en.len(), nomes.magic_pt.len()), (38 + 51, 134 * 2));
        assert!(nomes.first.contains(&"profane".to_owned()) && nomes.second.contains(&"gambit".to_owned()));
        assert!(nomes.magic_en.contains(&"painful waystone".to_owned()));
        assert!(nomes.magic_en.contains(&"waystone of sleet".to_owned()));
        assert!(nomes.magic_pt.contains(&"pedra-guia destrutiva".to_owned()));
        for lista in [&nomes.first, &nomes.second, &nomes.magic_en, &nomes.magic_pt] {
            assert!(lista.iter().all(|nome| *nome == nome.to_lowercase() && !nome.trim().is_empty()));
        }
        assert_eq!(price_notes(GameNames::En).len(), 66);
        assert!(price_notes(GameNames::Pt).contains(&"nota: ~b/o # divine".to_owned()));
    }

    /// O `.` vale por qualquer letra e o `\d` por um algarismo, sem diferenciar maiúscula.
    #[test]
    fn o_trecho_e_testado_como_no_campo_do_jogo() {
        assert!(token_hits("l.tric", "Monstros causam 15% do dano como dano elétrico adicional"));
        assert!(!token_hits("l.tric", "Monstros causam 15% do dano como dano de frio adicional"));
        assert!(token_hits(r"re monsters have \d a", "Rare Monsters have 1 additional Modifier"));
        assert!(!token_hits(r"re monsters have \d a", "Rare Monsters have a 20% chance to have an additional Modifier"));
        assert!(!token_hits("abcdef", "abc"));
    }
}
