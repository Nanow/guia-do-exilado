//! O item colado no Craft, na Bancada e no Planejador.
//!
//! O jogador copia o item no jogo (Ctrl+C, ou Ctrl+Alt+C com os tiers) e cola numa das duas subabas. Aqui o texto vira o
//! item da bancada ([`CraftItem`]): a classe e a base saem do nome da base, e cada modificador é ligado a uma linha dos
//! dados do Craft pelo texto sem os números ([`craft::text_shape`]) e pelos valores (a linha em cujas faixas cabem os
//! números do item; com o Ctrl+Alt+C, a linha com as mesmas faixas).
//!
//! Tudo sem rede: o texto copiado num cliente em português passa pela tradução dos rótulos e dos nomes que o app já tem
//! ([`item_lang`], com os nomes do `names-pt.json`), e a linha de modificador que continuar em português é comparada com
//! o texto em português dos dados.
//!
//! O Ctrl+C básico tem um limite que vem do leitor de itens ([`item::parse_item`]): uma linha de modificador sem número
//! derruba o bloco dela. O Ctrl+Alt+C não tem esse limite, e a tela recomenda ele.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use regex::Regex;

use crate::craft::{self, CraftBase, CraftClassData, CraftItem, CraftMod, CraftRow, ModSource, Rarity, Side};
use crate::data::ReverseNames;
use crate::item::{self, ItemMod, ModKind, ModOrigin};
use crate::item::lang::{self as item_lang, PtDicts};

/// Por que o texto colado não vira ponto de partida.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PasteError {
    /// Não é texto de item do PoE 2.
    NotItem,
    /// Item único não se crafta.
    Unique,
    /// Sem identificação: os modificadores não aparecem no texto.
    Unidentified,
    /// Não é equipamento (moeda, gema, pedra-guia...).
    NotGear,
    /// A classe (ou a base) não tem dados de craft no app. Vem a classe como o jogo escreve, em inglês.
    NoCraftData(String),
}

impl PasteError {
    /// A chave do dicionário com a mensagem.
    pub const fn key(&self) -> &'static str {
        match self {
            Self::NotItem => "plan.paste.notItem",
            Self::Unique => "plan.paste.unique",
            Self::Unidentified => "plan.paste.unidentified",
            Self::NotGear => "plan.paste.notGear",
            Self::NoCraftData(_) => "plan.paste.noData",
        }
    }
}

/// O item colado, pronto para a bancada e para o planejador.
#[derive(Debug, Clone)]
pub struct Pasted {
    pub data: CraftClassData,
    pub item: CraftItem,
    /// As linhas de modificador que não bateram com os dados. Ficam no item como um modificador sem tipo, que ocupa a
    /// vaga (o planejador o trata como indesejado).
    pub unknown: Vec<String>,
    /// Veio do Ctrl+Alt+C (com os tiers).
    pub advanced: bool,
    /// Espelhado: o jogo não deixa mexer, como no corrompido (o `item.corrupted` também fica ligado).
    pub mirrored: bool,
}

/// A família dos modificadores que não bateram com os dados. Começa com `__`, que nenhuma família dos dados usa.
pub const UNKNOWN_FAMILY: &str = "__desconhecido_";

/// O modificador não veio dos dados (uma linha que o leitor não reconheceu).
pub fn is_unknown(row: &CraftRow) -> bool {
    row.fam.starts_with(UNKNOWN_FAMILY)
}

/// Número no texto do item (sem o sinal: `+19` e `19` são o mesmo valor).
static NUMERO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(?:\.\d+)?").expect("padrão fixo"));
/// Faixa `(a—b)` ou número solto no texto dos dados.
static VAGA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\((-?\d+(?:\.\d+)?)—(-?\d+(?:\.\d+)?)\)|(\d+(?:\.\d+)?)").expect("padrão fixo"));
/// A marca do fraturado no texto básico (o leitor do item a troca por "explícito").
static FRATURADO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s\(fractured\)$").expect("padrão fixo"));

/// De que lista dos dados a linha veio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pool {
    /// Rola com moeda.
    Mods,
    /// Essência, Perfect Essence, Alloy ou Liquid Emotion: o modificador de criação.
    Creation,
    Desecrated,
}

/// Uma linha candidata, com o texto que bateu (inglês ou português).
struct Candidate<'d> {
    row: &'d CraftRow,
    pool: Pool,
    text: &'d str,
}

/// As linhas da classe pelo formato do texto, em inglês e em português.
struct RowIndex<'d> {
    by_shape: HashMap<String, Vec<Candidate<'d>>>,
}

impl<'d> RowIndex<'d> {
    fn of(data: &'d CraftClassData) -> Self {
        let mut by_shape: HashMap<String, Vec<Candidate<'d>>> = HashMap::new();
        let listas: [(Vec<&'d CraftRow>, Pool); 3] = [
            (data.mods.iter().filter(|row| row.w > 0.0).collect(), Pool::Mods),
            (data.essences.iter().chain(&data.alloys).chain(&data.emotions).collect(), Pool::Creation),
            (data.desecrated.iter().collect(), Pool::Desecrated),
        ];
        for (rows, pool) in listas {
            for row in rows {
                by_shape.entry(craft::text_shape(&row.en)).or_default().push(Candidate { row, pool, text: &row.en });
                if !row.pt.is_empty() && row.pt != row.en {
                    by_shape.entry(craft::text_shape(&row.pt)).or_default().push(Candidate { row, pool, text: &row.pt });
                }
            }
        }
        Self { by_shape }
    }

    fn get(&self, text: &str) -> &[Candidate<'d>] {
        self.by_shape.get(&craft::text_shape(text)).map_or(&[], Vec::as_slice)
    }
}

/// Uma vaga de número no texto dos dados: a faixa em módulo (`lo..=hi`; o número fixo tem `lo == hi`) e se ela é
/// negativa (`(-20—-10)`), para o valor voltar com o sinal.
#[derive(Debug, Clone, Copy)]
struct Slot {
    lo: f64,
    hi: f64,
    negative: bool,
}

fn slots(text: &str) -> Vec<Slot> {
    VAGA.captures_iter(text)
        .map(|achado| {
            if let Some(fixo) = achado.get(3) {
                let v: f64 = fixo.as_str().parse().unwrap_or_default();
                Slot { lo: v, hi: v, negative: false }
            } else {
                let a: f64 = achado[1].parse().unwrap_or_default();
                let b: f64 = achado[2].parse().unwrap_or_default();
                Slot { lo: a.abs().min(b.abs()), hi: a.abs().max(b.abs()), negative: a < 0.0 && b < 0.0 }
            }
        })
        .collect()
}

/// Os números de uma linha do item, na ordem e em módulo.
fn numbers(text: &str) -> Vec<f64> {
    NUMERO.find_iter(text).filter_map(|n| n.as_str().parse().ok()).collect()
}

/// As faixas que o Ctrl+Alt+C escreve (`45(40-49)`), em módulo e na ordem. A faixa de um número só (`5(5-5)`) fica de
/// fora, como o número fixo dos dados.
fn copied_ranges(m: &ItemMod) -> Vec<(f64, f64)> {
    m.lines
        .iter()
        .flatten()
        .filter_map(|part| {
            let (a, b) = (part.min?.abs(), part.max?.abs());
            (a != b).then(|| (a.min(b), a.max(b)))
        })
        .collect()
}

/// O que se sabe do modificador copiado.
#[derive(Clone)]
struct Copied {
    text: String,
    side: Option<Side>,
    pool: Option<Pool>,
    fractured: bool,
    ranges: Vec<(f64, f64)>,
}

impl Copied {
    fn of(lista: &[&ItemMod]) -> Self {
        let primeiro = lista[0];
        Self {
            text: lista.iter().flat_map(|m| m.text_lines()).collect::<Vec<_>>().join("\n"),
            side: match primeiro.kind {
                ModKind::Prefix => Some(Side::Prefix),
                ModKind::Suffix => Some(Side::Suffix),
                _ => None,
            },
            pool: match (primeiro.origin, primeiro.kind) {
                (Some(ModOrigin::Desecrated), _) | (_, ModKind::Desecrated) => Some(Pool::Desecrated),
                (Some(ModOrigin::Essence | ModOrigin::Crafted), _) => Some(Pool::Creation),
                _ => None,
            },
            fractured: primeiro.origin == Some(ModOrigin::Fractured),
            ranges: lista.iter().flat_map(|m| copied_ranges(m)).collect(),
        }
    }
}

/// A melhor linha para o modificador copiado. Vale, nesta ordem: as mesmas faixas (Ctrl+Alt+C), os números dentro das
/// faixas, a linha que o nível do item alcança, o lado com vaga, a origem que o cabeçalho diz (sem ela, a moeda antes da
/// essência e da profanação), o lado com mais vagas e a chance de o tier ter rolado estes números.
///
/// O lado conta no Ctrl+C básico, que não diz se a linha é prefixo ou sufixo: `#% increased Rarity of Items found` existe
/// dos dois lados, com o mesmo peso. Fica no lado com mais vagas, o palpite que não estoura o item; o Ctrl+Alt+C tira a
/// dúvida.
fn best<'d, 'i>(index: &'i RowIndex<'d>, copied: &Copied, ilvl: u32, room: [usize; 2]) -> Option<&'i Candidate<'d>> {
    let valores = numbers(&copied.text);
    index
        .get(&copied.text)
        .iter()
        .filter(|c| copied.side.is_none_or(|lado| c.row.gen == lado))
        .map(|c| {
            let vagas = slots(c.text);
            let cabem = vagas.len() == valores.len()
                && vagas.iter().zip(&valores).all(|(vaga, v)| *v >= vaga.lo - 1e-9 && *v <= vaga.hi + 1e-9);
            let faixas: Vec<&Slot> = vagas.iter().filter(|vaga| vaga.hi > vaga.lo).collect();
            let mesmas_faixas = !copied.ranges.is_empty()
                && faixas.len() == copied.ranges.len()
                && faixas.iter().zip(&copied.ranges).all(|(a, b)| (a.lo - b.0).abs() < 1e-9 && (a.hi - b.1).abs() < 1e-9);
            let origem = match copied.pool {
                Some(pool) => u8::from(c.pool == pool) * 2,
                None => match c.pool {
                    Pool::Mods => 2,
                    Pool::Creation => 1,
                    Pool::Desecrated => 0,
                },
            };
            let vagas_do_lado = room[usize::from(c.row.gen == Side::Suffix)];
            let nota = (
                u8::from(mesmas_faixas),
                u8::from(cabem),
                u8::from(c.row.lvl <= ilvl),
                u8::from(vagas_do_lado > 0),
                origem,
                vagas_do_lado,
            );
            // Faixas que se sobrepõem (`Adds 10 to 14` cabe em dois tiers): vale o tier com mais chance de ter rolado
            // estes números, o peso dividido pelo tamanho das faixas.
            let chance = c.row.w.max(1.0) / faixas.iter().map(|vaga| vaga.hi - vaga.lo + 1.0).product::<f64>();
            (nota, chance, c)
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)))
        .map(|(_, _, c)| c)
}

/// A classe e a base pelo nome da base. `class_en` é a classe como o jogo escreve (`Body Armours`): ela diz em que
/// arquivos procurar, e a base diz qual deles (as seis combinações de atributo das armaduras). O item mágico copiado sem
/// os nomes dos afixos traz a base no meio do nome: vale a base mais longa que aparece inteira nele.
fn find_base(class_en: &str, base_text: &str, names: &ReverseNames) -> Option<(CraftClassData, CraftBase)> {
    let mut loaded: Vec<CraftClassData> = craft::class_slugs()
        .into_iter()
        .filter(|slug| craft::class_name_en(slug) == class_en)
        .filter_map(craft::class_data)
        .collect();
    let base_en = names.bases.get(base_text).map_or(base_text, String::as_str);
    let exata = loaded.iter().enumerate().find_map(|(posicao, data)| {
        data.bases.iter().find(|base| base.name == base_en).map(|base| (posicao, base.clone()))
    });
    if let Some((posicao, base)) = exata {
        return Some((loaded.swap_remove(posicao), base));
    }
    // Os nomes em português de cada base em inglês, para o item mágico copiado num cliente em português.
    let mut em_pt: HashMap<&str, Vec<&str>> = HashMap::new();
    for (pt, en) in &names.bases {
        em_pt.entry(en.as_str()).or_default().push(pt.as_str());
    }
    let nome = format!(" {base_text} ");
    let mut melhor: Option<(usize, usize, usize)> = None;
    for (d, data) in loaded.iter().enumerate() {
        for (b, base) in data.bases.iter().enumerate() {
            let textos =
                std::iter::once(base.name.as_str()).chain(em_pt.get(base.name.as_str()).into_iter().flatten().copied());
            for texto in textos {
                let cabe = !texto.is_empty() && nome.contains(&format!(" {texto} "));
                if cabe && melhor.is_none_or(|(tamanho, _, _)| texto.len() > tamanho) {
                    melhor = Some((texto.len(), d, b));
                }
            }
        }
    }
    let (_, d, b) = melhor?;
    let data = loaded.swap_remove(d);
    let base = data.bases[b].clone();
    Some((data, base))
}

/// O modificador do item a partir da linha dos dados, com os valores do texto copiado.
fn from_row(candidate: &Candidate<'_>, copied: &Copied) -> CraftMod {
    let valores = numbers(&copied.text);
    // Os valores das faixas, na ordem (a mesma no inglês e no português): os números fixos do texto ficam de fora.
    let vals: Vec<f64> = slots(candidate.text)
        .iter()
        .zip(&valores)
        .filter(|(vaga, _)| vaga.hi > vaga.lo)
        .map(|(vaga, v)| if vaga.negative { -v } else { *v })
        .collect();
    CraftMod {
        uid: craft::new_uid(),
        row: candidate.row.clone(),
        vals,
        src: match candidate.pool {
            Pool::Mods => ModSource::Explicit,
            Pool::Creation => ModSource::Essence,
            Pool::Desecrated => ModSource::Desecrated,
        },
        // O modificador a mais do Contempt é fraturado mesmo sem a marca no texto (o de antes da 1.0 pode não ter).
        fractured: copied.fractured || craft::enters_fractured(candidate.row),
        unrevealed: false,
        altered: false,
        lord: None,
        min_lvl: 0,
        forgemark: None,
    }
}

/// O modificador que não bateu com os dados: ocupa a vaga do lado que o texto diz ou, sem lado, do que tiver vaga.
fn unknown_mod(copied: &Copied, n: usize, mods: &[CraftMod], base: &CraftBase, rarity: Rarity) -> CraftMod {
    let lado = copied.side.unwrap_or_else(|| {
        let prefixos = mods.iter().filter(|m| m.row.gen == Side::Prefix).count();
        if prefixos < craft::side_cap_with(base, mods, Side::Prefix, rarity) { Side::Prefix } else { Side::Suffix }
    });
    CraftMod {
        uid: craft::new_uid(),
        row: CraftRow {
            id: format!("desconhecido-{n}"),
            fam: format!("{UNKNOWN_FAMILY}{n}"),
            gen: lado,
            en: copied.text.clone(),
            pt: copied.text.clone(),
            ..CraftRow::default()
        },
        vals: Vec::new(),
        src: ModSource::Explicit,
        fractured: copied.fractured,
        unrevealed: false,
        altered: false,
        lord: None,
        min_lvl: 0,
        forgemark: None,
    }
}

/// Lê o texto colado. `names` são os nomes do jogo em português ao contrário (`GameData::names_reverse`), para o item
/// copiado num cliente em português.
pub fn read(raw: &str, names: &ReverseNames) -> Result<Pasted, PasteError> {
    let text = if item_lang::is_pt_item_text(raw) {
        let dicts = PtDicts {
            classes: names.classes.clone(),
            bases: names.bases.clone(),
            uniques: names.uniques.clone(),
            items: names.items.clone(),
            ..PtDicts::default()
        };
        item_lang::translate_item_text(raw, &dicts)
    } else {
        raw.replace('\r', "")
    };
    let parsed = item::parse_item(&text).ok_or(PasteError::NotItem)?;
    let rarity = match parsed.rarity.as_str() {
        "Normal" => Rarity::Normal,
        "Magic" => Rarity::Magic,
        "Rare" => Rarity::Rare,
        "Unique" => return Err(PasteError::Unique),
        _ => return Err(PasteError::NotGear),
    };
    if parsed.unidentified {
        return Err(PasteError::Unidentified);
    }
    let base_text = if parsed.base.is_empty() { parsed.name.as_str() } else { parsed.base.as_str() };
    let (data, base) =
        find_base(&parsed.item_class, base_text, names).ok_or_else(|| PasteError::NoCraftData(parsed.item_class.clone()))?;
    let ilvl = parsed.item_level.unwrap_or(base.lvl).clamp(1, 100);

    // O texto básico não diz quem é fraturado: o leitor troca a marca por "explícito". As linhas marcadas, pelo formato.
    let fraturadas: HashSet<String> = text
        .lines()
        .map(str::trim)
        .filter(|linha| FRATURADO.is_match(linha))
        .map(|linha| craft::text_shape(&FRATURADO.replace(linha, "")))
        .collect();

    let index = RowIndex::of(&data);
    let explicitos: Vec<&ItemMod> = parsed
        .mods
        .iter()
        .filter(|m| matches!(m.kind, ModKind::Prefix | ModKind::Suffix | ModKind::Explicit | ModKind::Desecrated))
        .filter(|m| !m.lines.is_empty())
        .collect();
    let mut mods: Vec<CraftMod> = Vec::new();
    let mut unknown = Vec::new();
    let mut i = 0;
    while i < explicitos.len() {
        // No texto básico, o modificador de várias linhas (`+# to Armour`, `+# to maximum Energy Shield` e
        // `#% increased Armour and Energy Shield`) vem em linhas soltas: primeiro tenta três juntas, depois duas.
        let maximo = if parsed.advanced { 1 } else { 3.min(explicitos.len() - i) };
        let vagas = [Side::Prefix, Side::Suffix].map(|lado| {
            craft::side_cap_with(&base, &mods, lado, rarity).saturating_sub(mods.iter().filter(|m| m.row.gen == lado).count())
        });
        let (mut copied, achado, usadas) = (1..=maximo)
            .rev()
            .find_map(|quantas| {
                let junto = Copied::of(&explicitos[i..i + quantas]);
                // As linhas do texto juntado, e não quantas linhas soltas se juntou: no Ctrl+Alt+C o modificador de duas
                // linhas já vem inteiro.
                let linhas = junto.text.matches('\n').count();
                let achado = best(&index, &junto, ilvl, vagas).filter(|c| c.row.en.matches('\n').count() == linhas);
                achado.map(|achado| (junto, Some(achado), quantas))
            })
            .unwrap_or_else(|| (Copied::of(&explicitos[i..=i]), None, 1));
        copied.fractured |= fraturadas.contains(&craft::text_shape(&copied.text));
        match achado {
            Some(candidate) => mods.push(from_row(candidate, &copied)),
            None => {
                mods.push(unknown_mod(&copied, unknown.len(), &mods, &base, rarity));
                unknown.push(copied.text.clone());
            }
        }
        i += usadas;
    }

    let sockets = parsed.sockets.as_deref().map_or(0, |s| s.split_whitespace().count() as u32);
    let item = CraftItem {
        slug: data.slug.clone(),
        base,
        ilvl,
        rarity,
        mods,
        corrupted: parsed.corrupted || parsed.mirrored,
        sockets,
        socketed: Vec::new(),
    };
    Ok(Pasted { data, item, unknown, advanced: parsed.advanced, mirrored: parsed.mirrored })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft::{apply, currency};
    use crate::craft::bench::{Bench, Rng};

    fn sem_nomes() -> ReverseNames {
        ReverseNames::default()
    }

    fn moeda(id: &str) -> &'static craft::Material {
        currency(id).expect("moeda conhecida")
    }

    /// Um arco raro montado na bancada, copiado no formato do jogo, volta igual: a mesma base, o mesmo nível e as
    /// mesmas linhas, com o mesmo tier.
    #[test]
    fn o_item_da_bancada_copiado_volta_igual() {
        let mut bench = Bench::open("Bows", 82).expect("arco");
        bench.pick_base("Heavy Bow");
        let mut rng = Rng::new(7);
        bench.apply(moeda("alchemy"), &[], &mut || rng.next_f64()).expect("alchemy no item normal");
        let colado = read(&bench.copy_text(), &sem_nomes()).expect("o texto da bancada é um item");
        assert_eq!(colado.item.base.name, "Heavy Bow");
        assert_eq!(colado.item.ilvl, 82);
        assert_eq!(colado.item.rarity, Rarity::Rare);
        assert!(colado.unknown.is_empty(), "nada fica sem linha: {:?}", colado.unknown);
        assert_eq!(colado.item.mods.len(), bench.item.mods.len());
        for m in &bench.item.mods {
            let achado = colado.item.mods.iter().find(|c| c.row.fam == m.row.fam).expect("mesma família");
            assert_eq!(achado.row.lvl, m.row.lvl, "{}", m.row.en);
            assert_eq!(achado.vals, m.vals, "{}", m.row.en);
        }
    }

    /// Várias classes, mágicas e raras: o que a bancada faz, o leitor reconhece, inclusive a base no meio do nome do
    /// item mágico e os modificadores de duas linhas das armaduras.
    ///
    /// Cada leitura abre de novo os dados de todas as variantes da classe (as 7 de armadura de corpo, por exemplo), e
    /// sem otimização isso leva ~0,1 s por item: com 20 por classe, o teste levava 11 s (medido em 10/12/2026). Com
    /// `ITENS` por classe, o fim confere que algum passou por um modificador de duas linhas, em vez de contar com a
    /// sorte dos sorteios.
    #[test]
    fn varias_classes_voltam_iguais() {
        const ITENS: usize = 6;
        let mut rng = Rng::new(99);
        let mut duas_linhas = 0;
        for slug in ["Rings", "Body_Armours_str_int", "Gloves_dex", "Wands", "Helmets_str_dex"] {
            let dados = craft::class_data(slug).expect("classe");
            for _ in 0..ITENS {
                let mut bench = Bench::with(dados.clone(), 80);
                bench.apply(moeda("transmute"), &[], &mut || rng.next_f64()).expect("transmute");
                let _ = bench.apply(moeda("augment"), &[], &mut || rng.next_f64());
                let magico = read(&bench.copy_text(), &sem_nomes()).expect("mágico");
                assert_eq!(magico.item.rarity, Rarity::Magic, "{slug}");
                assert_eq!(magico.item.base.name, bench.item.base.name, "{slug}: a base no meio do nome do mágico");
                assert_eq!(magico.item.mods.len(), bench.item.mods.len(), "{slug}: {}", bench.copy_text());
                bench.apply(moeda("regal"), &[], &mut || rng.next_f64()).expect("regal");
                let raro = read(&bench.copy_text(), &sem_nomes()).expect("raro");
                assert_eq!(raro.item.mods.len(), bench.item.mods.len(), "{slug}: {}", bench.copy_text());
                assert!(raro.unknown.is_empty(), "{slug}: {:?}", raro.unknown);
                // O Ctrl+C básico não diz o lado nem o tier: a mesma linha pode ter vindo do prefixo ou do sufixo (a
                // raridade de itens existe dos dois lados), e `Adds 10 to 14` cabe em dois tiers. Vale o texto, e os
                // valores dentro das faixas da linha escolhida.
                let forma = |mods: &[CraftMod]| {
                    let mut lista: Vec<String> = mods.iter().map(|m| craft::text_shape(&m.row.en)).collect();
                    lista.sort();
                    lista
                };
                assert_eq!(forma(&raro.item.mods), forma(&bench.item.mods), "{slug}: {}", bench.copy_text());
                for m in &raro.item.mods {
                    let faixas = craft::ranges_of(&m.row.en);
                    assert_eq!(faixas.len(), m.vals.len(), "{slug}: {}", m.row.en);
                    for ((lo, hi), v) in faixas.iter().zip(&m.vals) {
                        assert!(*v >= lo.min(*hi) && *v <= lo.max(*hi), "{slug}: {v} fora de {}", m.row.en);
                    }
                }
                for lado in [Side::Prefix, Side::Suffix] {
                    let n = raro.item.mods.iter().filter(|m| m.row.gen == lado).count();
                    assert!(n <= 3, "{slug}: lado estourado: {}", bench.copy_text());
                }
                duas_linhas += raro.item.mods.iter().filter(|m| m.row.en.contains('\n')).count();
            }
        }
        assert!(duas_linhas > 0, "nenhum item passou por um modificador de duas linhas: sorteie mais itens");
    }

    #[test]
    fn o_texto_avancado_traz_lado_fraturado_e_faixa() {
        let texto = "\
Item Class: Bows
Rarity: Rare
Doom Song
Heavy Bow
--------
Item Level: 82
--------
{ Prefix Modifier \"Merciless\" (Tier: 1) — Damage, Physical, Attack }
172(170-179)% increased Physical Damage
{ Fractured Suffix Modifier \"of the Mongoose\" (Tier: 8) — Attribute }
+7(5-8) to Dexterity";
        let colado = read(texto, &sem_nomes()).expect("item");
        assert!(colado.advanced);
        let fisico = colado.item.mods.iter().find(|m| m.row.gen == Side::Prefix).expect("prefixo");
        assert_eq!(fisico.row.en, "(170—179)% increased Physical Damage");
        assert_eq!(fisico.vals, vec![172.0]);
        let destreza = colado.item.mods.iter().find(|m| m.row.gen == Side::Suffix).expect("sufixo");
        assert!(destreza.fractured);
        assert_eq!(destreza.row.fam, "Dexterity");
        assert_eq!(destreza.row.lvl, 1);
    }

    #[test]
    fn a_marca_de_fraturado_do_texto_basico_vale() {
        let texto = "Item Class: Bows\nRarity: Magic\nHeavy Bow of the Mongoose\n--------\nItem Level: 82\n--------\n\
                     +7 to Dexterity (fractured)";
        let colado = read(texto, &sem_nomes()).expect("item");
        assert_eq!(colado.item.mods.len(), 1);
        assert!(colado.item.mods[0].fractured);
        assert_eq!(colado.item.mods[0].row.fam, "Dexterity");
    }

    #[test]
    fn o_texto_em_portugues_le_sem_rede() {
        let mut names = ReverseNames::default();
        names.classes.insert("Arcos".into(), "Bows".into());
        names.bases.insert("Arco Pesado".into(), "Heavy Bow".into());
        let texto = "\
Classe do Item: Arcos
Raridade: Raro
Canção Fatal
Arco Pesado
--------
Nível do Item: 82
--------
+7 à Destreza
--------
Corrompido";
        let colado = read(texto, &names).expect("item em português");
        assert_eq!(colado.item.base.name, "Heavy Bow");
        assert_eq!(colado.item.ilvl, 82);
        assert!(colado.item.corrupted);
        assert_eq!(colado.item.mods.len(), 1, "{:?}", colado.unknown);
        assert_eq!(colado.item.mods[0].row.fam, "Dexterity", "{:?}", colado.unknown);
    }

    #[test]
    fn o_que_nao_serve_diz_por_que() {
        assert_eq!(read("qualquer coisa", &sem_nomes()).err(), Some(PasteError::NotItem));
        let unico = "Item Class: Bows\nRarity: Unique\nDeath's Harp\nHeavy Bow\n--------\nItem Level: 82";
        assert_eq!(read(unico, &sem_nomes()).err(), Some(PasteError::Unique));
        let garra = "Item Class: Claws\nRarity: Rare\nX\nY Claw\n--------\nItem Level: 82";
        assert_eq!(read(garra, &sem_nomes()).err(), Some(PasteError::NoCraftData("Claws".into())));
        let moeda = "Item Class: Stackable Currency\nRarity: Currency\nChaos Orb\n--------\nStack Size: 1/20";
        assert_eq!(read(moeda, &sem_nomes()).err(), Some(PasteError::NotGear));
        let sem_id = "Item Class: Bows\nRarity: Rare\nHeavy Bow\n--------\nItem Level: 82\n--------\nUnidentified";
        assert_eq!(read(sem_id, &sem_nomes()).err(), Some(PasteError::Unidentified));
    }

    #[test]
    fn a_linha_que_nao_bate_vira_desconhecida_e_ocupa_a_vaga() {
        let texto = "Item Class: Bows\nRarity: Magic\nHeavy Bow of Nothing\n--------\nItem Level: 82\n--------\n\
                     +3 to Something Strange";
        let colado = read(texto, &sem_nomes()).expect("item");
        assert_eq!(colado.unknown, vec!["+3 to Something Strange".to_string()]);
        assert_eq!(colado.item.mods.len(), 1);
        assert!(is_unknown(&colado.item.mods[0].row));
        // Uma moeda de verdade funciona em cima dele.
        assert!(apply(&colado.item, &colado.data, moeda("annul"), &[], &mut || 0.0).is_ok());
    }

    /// A joia rara de verdade (copiada do jogo antes da 1.0): a classe do texto é `Jewels`, a base diz qual das oito
    /// daqui, e a linha do rodapé ("Place into an allocated Jewel Socket...") não vira modificador.
    #[test]
    fn a_joia_de_verdade_entra_na_bancada() {
        let texto = include_str!("../../tests/itens/joia-rara-soul-bliss.txt");
        let colado = read(texto, &sem_nomes()).expect("joia");
        assert_eq!((colado.data.slug.as_str(), colado.item.base.name.as_str(), colado.item.ilvl), ("Emerald", "Emerald", 26));
        assert!(colado.unknown.is_empty(), "{:?}", colado.unknown);
        let lado = |lado: Side| colado.item.mods.iter().filter(|m| m.row.gen == lado).count();
        assert_eq!((lado(Side::Prefix), lado(Side::Suffix)), (2, 2));
    }

    /// O jewel montado na bancada, com a emoção e a vaga a mais da Contempt, copiado e colado volta igual: a Contempt
    /// continua fraturada, e o jewel Time-Lost não vira o comum.
    #[test]
    fn o_jewel_da_bancada_copiado_volta_igual() {
        let mut rng = Rng::new(5);
        for (slug, emocao) in
            [("Ruby", "Potent Liquid Contempt"), ("Time-Lost_Ruby", "Ancient Potent Liquid Contempt"), ("Sapphire", "Diluted Liquid Guilt")]
        {
            let dados = craft::class_data(slug).expect("classe");
            for _ in 0..8 {
                let mut bench = Bench::with(dados.clone(), 80);
                bench.apply(moeda("transmute"), &[], &mut || rng.next_f64()).expect("transmute");
                let magico = read(&bench.copy_text(), &sem_nomes()).expect("mágico");
                assert_eq!((magico.data.slug.as_str(), magico.item.mods.len()), (slug, 1), "{}", bench.copy_text());
                bench.reset();
                bench.apply(moeda("alchemy"), &[], &mut || rng.next_f64()).expect("alchemy");
                let material = bench.materials.emotions.iter().find(|m| m.name == emocao).cloned().expect("emoção");
                if bench.apply(&material, &[], &mut || rng.next_f64()).is_err() {
                    continue; // A família da emoção já estava no item.
                }
                let _ = bench.apply(moeda("exalt"), &[], &mut || rng.next_f64());
                let texto = bench.copy_text();
                let colado = read(&texto, &sem_nomes()).expect("raro");
                assert_eq!(colado.data.slug, slug);
                assert_eq!(colado.item.mods.len(), bench.item.mods.len(), "{texto}");
                let presos = |item: &CraftItem| item.mods.iter().filter(|m| m.fractured).count();
                assert_eq!(presos(&colado.item), presos(&bench.item), "{texto}");
                assert_eq!(craft::item_caps(&colado.item, Rarity::Rare), craft::item_caps(&bench.item, Rarity::Rare), "{texto}");
            }
        }
    }

    /// No Ctrl+Alt+C, o modificador de duas linhas vem inteiro, debaixo de um cabeçalho só: a armadura com escudo de
    /// energia, por exemplo. Até 02/01/2027 ele virava um modificador desconhecido.
    #[test]
    fn o_modificador_de_duas_linhas_bate_no_texto_avancado() {
        let mut vistos = 0;
        for slug in ["Body_Armours_str_int", "Gloves_dex_int", "Two_Hand_Maces"] {
            let data = craft::class_data(slug).expect("classe");
            let base = data.bases.last().expect("base").name.clone();
            let classe = craft::class_name_en(slug);
            for linha in data.mods.iter().filter(|linha| linha.w > 0.0 && linha.en.contains('\n')) {
                // Cada faixa no menor valor dela.
                let texto = VAGA.replace_all(&linha.en, |c: &regex::Captures<'_>| {
                    c.get(1).or_else(|| c.get(3)).map_or(String::new(), |n| n.as_str().to_owned())
                });
                let lado = if linha.gen == Side::Prefix { "Prefix" } else { "Suffix" };
                let item = format!(
                    "Item Class: {classe}\nRarity: Rare\nX\n{base}\n--------\nItem Level: 82\n--------\n{{ {lado} Modifier \"X\" }}\n{texto}"
                );
                let colado = read(&item, &sem_nomes()).expect("item");
                assert!(colado.unknown.is_empty(), "{slug}: {:?}", colado.unknown);
                assert_eq!(colado.item.mods[0].row.fam, linha.fam, "{slug}: {texto}");
                vistos += 1;
            }
        }
        assert!(vistos > 10, "{vistos}");
    }

    /// O modificador que troca o dano no raio vem em duas linhas, e a de baixo começa com um espaço nos dados.
    #[test]
    fn o_jewel_com_a_linha_quebrada_bate() {
        let texto = "Item Class: Jewels\nRarity: Rare\nX\nTime-Lost Ruby\n--------\nRadius: Medium\n--------\nItem Level: 80\n--------\n\
            { Crafted Prefix Modifier \"X\" }\nIncreases and Reductions to\n Cold and Lightning Damage in Radius are transformed to apply to Fire Damage\n\
            { Prefix Modifier \"Y\" }\nUpgrades Radius to Medium\n--------\n\
            Place into an allocated Jewel Socket on the Passive Skill Tree. Right click to remove from the Socket.";
        let colado = read(texto, &sem_nomes()).expect("joia");
        assert_eq!((colado.data.slug.as_str(), colado.item.mods.len()), ("Time-Lost_Ruby", 2));
        assert!(colado.unknown.is_empty(), "{:?}", colado.unknown);
        assert_eq!(colado.item.mods[0].src, ModSource::Essence);
    }
}
