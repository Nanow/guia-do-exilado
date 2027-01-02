//! Simulador de craft: as regras do PoE 2 sobre os dados do poe2db. As regras são as do patch 0.5.x com o que a 1.0
//! mudou e já se conhece (11/12/2026): o Fracturing Orb pede quatro modificadores que possam ser fraturados, e o Flux
//! troca uma resistência só. Desde 14/12/2026, também o Bloodvial da liga da 1.0, que troca um sufixo à escolha do
//! jogador por um Bloodmark ([`Action::Bloodmark`]). Desde 21/12/2026, os Forgemarks: a moeda marca o modificador
//! escolhido ([`Action::Forgemark`]) e a reforja resolve as marcas ([`reforge`]). Desde 02/01/2027, os jewels: cada um
//! dos oito é uma classe, com o limite de modificadores dele ([`side_cap`]) e as Liquid Emotions
//! ([`emotion_materials`]).
//!
//! Porte de `craft-types.ts`, `craft-engine.ts` e das consultas de `craft-data.service.ts`. Tudo
//! aqui é função pura: o sorteio entra como parâmetro (`rnd`), então o teste manda a sequência que
//! quiser e o resultado é sempre o mesmo.
//!
//! Os testes do fim deste arquivo são o porte de `scripts/test-craft-engine.mjs`, com o mesmo
//! gerador de números e as mesmas conferências.

pub mod bench;
pub mod odds;
pub mod optimizer;
pub mod paste;
pub mod plan;
pub mod prices;
pub mod slots;

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

// ─────────────────────────────── tipos ───────────────────────────────

/// Lado do modificador. No arquivo é `gen`: 1 prefixo, 2 sufixo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Side {
    #[default]
    Prefix,
    Suffix,
}

impl Side {
    /// O outro lado.
    pub const fn other(self) -> Self {
        match self {
            Self::Prefix => Self::Suffix,
            Self::Suffix => Self::Prefix,
        }
    }

    /// Como aparece no arquivo.
    const fn code(self) -> u8 {
        match self {
            Self::Prefix => 1,
            Self::Suffix => 2,
        }
    }
}

impl<'de> Deserialize<'de> for Side {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(if u8::deserialize(d).unwrap_or(1) == 2 {
            Self::Suffix
        } else {
            Self::Prefix
        })
    }
}

/// Nome em inglês e em português.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Bilingual {
    pub en: String,
    pub pt: String,
}

/// Uma base de item.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CraftBase {
    pub name: String,
    /// Nome em português.
    pub pt: String,
    pub img: String,
    pub props: Vec<String>,
    pub pt_props: Vec<String>,
    pub req: String,
    pub lvl: u32,
    pub implicit: Vec<String>,
    pub pt_implicit: Vec<String>,
    /// É um jewel: cabem menos modificadores nele ([`side_cap`]). Posto por [`class_data`]; não vem do arquivo.
    #[serde(skip)]
    pub jewel: bool,
}

/// Uma linha de modificador: um tier de uma família.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CraftRow {
    pub id: String,
    pub fam: String,
    pub gen: Side,
    /// Nível mínimo de item para rolar.
    pub lvl: u32,
    /// Peso de geração (0 = só por essência ou profanação).
    pub w: f64,
    pub tags: Vec<String>,
    pub en: String,
    pub pt: String,
    pub name: Option<Bilingual>,
    /// Profanados: lorde do Abismo (`amanamu`, `kurgal`, `ulaman`).
    pub lord: Option<String>,
    /// Essências: a essência que dá este modificador.
    pub essence: Option<Bilingual>,
    pub perfect: bool,
    pub alloy: bool,
    /// Tira um modificador ao ser usado.
    pub removes: bool,
    pub req: Option<u32>,
    pub items: Vec<String>,
    /// Bloodmarks: de qual Bloodvial a linha sai (`komaki`, `eldra`, `rithva`, `sevira`: [`BLOODVIALS`]). No amuleto,
    /// onde servem dois, algumas linhas saem dos dois.
    pub vials: Vec<String>,
    /// O tipo do modificador ([`mod_type`]), calculado uma vez por [`class_data`]. Não vem do arquivo.
    #[serde(skip)]
    pub kind: String,
    /// O texto do tipo ([`generic_text`]), calculado uma vez por [`class_data`]. Não vem do arquivo.
    #[serde(skip)]
    pub generic: Bilingual,
}

/// O que cabe num soquete (runa, núcleo d'alma, ídolo).
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CraftSocket {
    pub name: Bilingual,
    pub fam: String,
    pub en: String,
    pub pt: String,
}

/// Outra fonte de modificador (influência, Árvore Gênese, Otherworldly, implícitos).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct CraftSource {
    pub id: String,
    pub title: Bilingual,
    pub rows: Vec<CraftRow>,
}

/// Os dados de uma classe de item (`assets/data/craft/Bows.json`).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CraftClassData {
    pub slug: String,
    pub group: String,
    pub kind: String,
    pub attr: String,
    pub code: String,
    pub title: Bilingual,
    pub bases: Vec<CraftBase>,
    pub mods: Vec<CraftRow>,
    pub essences: Vec<CraftRow>,
    pub desecrated: Vec<CraftRow>,
    /// Alloys (Temple): guardam o modificador garantido da classe.
    pub alloys: Vec<CraftRow>,
    /// Liquid Emotions: o modificador que cada uma garante no jewel. Vazio nas outras classes.
    pub emotions: Vec<CraftRow>,
    pub sockets: Vec<CraftSocket>,
    pub sources: Vec<CraftSource>,
}

/// Uma classe na lista do índice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CraftClassInfo {
    pub slug: String,
    pub group: String,
    pub kind: String,
    pub attr: String,
    pub title: Bilingual,
    pub bases: u32,
}

/// `craft/index.json`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct CraftIndex {
    pub source: String,
    pub generated: String,
    pub classes: Vec<CraftClassInfo>,
    /// O nome de cada etiqueta dos modificadores ([`CraftRow::tags`]) como as páginas do PoE2DB mostram: `lightning` =
    /// Lightning / Eletricidade.
    pub tags: BTreeMap<String, Bilingual>,
}

/// Raridade do item em construção.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Rarity {
    #[default]
    Normal,
    Magic,
    Rare,
}

/// Quantos modificadores explícitos cabem por lado numa base comum. O item de verdade pode ter outro limite, pelo
/// implícito da base: ver [`side_cap`].
pub const fn max_per_side(rarity: Rarity) -> usize {
    match rarity {
        Rarity::Normal => 0,
        Rarity::Magic => 1,
        Rarity::Rare => 3,
    }
}

/// O grupo das oito classes de jewel nos dados.
pub const JEWEL_GROUP: &str = "jewel";

/// Quantos modificadores cabem por lado num jewel **raro**: 2 prefixos e 2 sufixos (o mágico fica com 1 e 1, como todo
/// item). O PoE2DB não escreve esse limite em lugar nenhum. A joia rara copiada do jogo que está nos testes
/// (`tests/itens/joia-rara-soul-bliss.txt`) tem exatamente 2 e 2; **na 1.0 não foi conferido**.
const JEWEL_RARE_PER_SIDE: usize = 2;

/// Quanto um texto muda o limite de um lado: "+1 Prefix Modifier allowed", "-2 Suffix Modifiers allowed". 0 para todo
/// outro texto.
fn allowance(texto: &str, side: Side) -> isize {
    let palavra = match side {
        Side::Prefix => "Prefix",
        Side::Suffix => "Suffix",
    };
    let Some(resto) = texto.strip_suffix(" Modifiers allowed").or_else(|| texto.strip_suffix(" Modifier allowed")) else {
        return 0;
    };
    match resto.split_once(' ') {
        Some((numero, lado)) if lado == palavra => numero.replace('\u{2212}', "-").parse().unwrap_or(0),
        _ => 0,
    }
}

/// Quanto o implícito da base muda o limite de um lado ([`allowance`]). São os anéis e amuletos Dusk, Gloam, Penumbra e
/// Tenebrous e os amuletos Lament, Portent, Absent, Twisted e Distorted (PoE2DB, a página de cada base).
fn side_shift(base: &CraftBase, side: Side) -> isize {
    base.implicit.iter().map(|texto| allowance(texto, side)).sum()
}

/// Quantos modificadores explícitos cabem deste lado num item desta base, na raridade dada: o limite da raridade
/// ([`max_per_side`]) mais o que o implícito da base muda (o Dusk Ring raro tem 4 prefixos e 2 sufixos; o Absent
/// Amulet, 2 e 2). No jewel raro o limite é outro, 2 e 2 ([`JEWEL_RARE_PER_SIDE`]).
///
/// O implícito só vale no item **raro**: o mágico fica com 1 e 1 em toda base, como no Craft of Exile. O PoE2DB só
/// traz o texto do implícito, e o mágico dessas bases não foi conferido no jogo.
pub fn side_cap(base: &CraftBase, side: Side, rarity: Rarity) -> usize {
    let padrao = max_per_side(rarity);
    if rarity != Rarity::Rare {
        return padrao;
    }
    let padrao = if base.jewel { JEWEL_RARE_PER_SIDE } else { padrao };
    padrao.saturating_add_signed(side_shift(base, side))
}

/// O limite dos dois lados ([`side_cap`]): prefixos e sufixos.
pub fn side_caps(base: &CraftBase, rarity: Rarity) -> [usize; 2] {
    [side_cap(base, Side::Prefix, rarity), side_cap(base, Side::Suffix, rarity)]
}

/// Quantos modificadores explícitos cabem no item ao todo: 6 no raro de base comum, 5 no Lament Amulet, 4 no Absent.
pub fn mods_cap(base: &CraftBase, rarity: Rarity) -> usize {
    side_caps(base, rarity).iter().sum()
}

/// Como [`side_cap`], contando o que os modificadores do item mudam: o "+1 Suffix Modifier allowed" da Potent Liquid
/// Contempt, um prefixo, deixa o jewel raro com 2 prefixos (ele conta como um) e 3 sufixos. Só jewel tem modificador
/// assim entre os explícitos.
pub fn side_cap_with(base: &CraftBase, mods: &[CraftMod], side: Side, rarity: Rarity) -> usize {
    let da_base = side_cap(base, side, rarity);
    if !base.jewel || rarity != Rarity::Rare {
        return da_base;
    }
    da_base.saturating_add_signed(mods.iter().map(|modificador| allowance(&modificador.row.en, side)).sum())
}

/// O limite dos dois lados do item como ele está ([`side_cap_with`]), na raridade dada: prefixos e sufixos.
pub fn item_caps(item: &CraftItem, rarity: Rarity) -> [usize; 2] {
    [Side::Prefix, Side::Suffix].map(|lado| side_cap_with(&item.base, &item.mods, lado, rarity))
}

/// A família do "+1 Prefix Modifier allowed" e do "+1 Suffix Modifier allowed", que só a Potent Liquid Contempt e a
/// Ancient Potent Liquid Contempt dão.
pub const EXTRA_MOD_FAMILY: &str = "MaxPrefixMaxSuffix";

/// O modificador conta como fraturado desde que entra no item: o de modificador a mais do Contempt, que as notas da 1.0
/// dizem que passou a ser um modificador fraturado. Por isso ele não sai, e o item não aceita outro fraturado.
pub(crate) fn enters_fractured(row: &CraftRow) -> bool {
    row.fam == EXTRA_MOD_FAMILY
}

/// De onde o modificador veio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ModSource {
    #[default]
    Explicit,
    Essence,
    Desecrated,
    /// O que um Bloodmark vira quando o item é reforjado ("Bloodforged"): entra fraturado.
    Bloodforged,
}

/// Um modificador no item, com os valores já rolados.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftMod {
    pub uid: u64,
    pub row: CraftRow,
    /// Valores rolados, na ordem das faixas `(a—b)` do texto.
    pub vals: Vec<f64>,
    pub src: ModSource,
    pub fractured: bool,
    /// Profanado ainda não revelado: ocupa a vaga, e `row.gen` diz o lado.
    pub unrevealed: bool,
    /// Profanado com Altered Collarbone: a revelação pode trazer Otherworldly.
    pub altered: bool,
    /// Presságio do Abismo usado: uma das opções será deste lorde.
    pub lord: Option<String>,
    /// Profanado por revelar: nível mínimo das opções, o do osso usado (Ancient = 40; os outros, 0).
    pub min_lvl: u32,
    /// Forgemark à espera da reforja ([`reforge`]). A normal, a Greater e a Perfect ocupam a vaga do modificador que
    /// tiraram ([`is_mark_slot`]: a linha é o texto da marca); a de subir tier fica no próprio modificador.
    pub forgemark: Option<Forgemark>,
}

/// A marca que uma moeda de Forgemark põe no item, e que a reforja na Forgemaster's Bench resolve (a liga da 1.0 do
/// jogo; PoE2DB, página Forgemarks, 21/12/2026).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Forgemark {
    /// Crimson Iron, Scarlet Hide, Vermilion Gold: a reforja põe no lugar um modificador fraturado da pool do item.
    Normal,
    /// Sanguine Iron, Incurable Hide, Auric Gold: o fraturado é de nível 35 ou mais.
    Greater,
    /// Sovereign Iron, Undying Hide, Eternal Gold: de nível 50 ou mais.
    Perfect,
    /// Sanguar Resin, Thread e Oil: o modificador fica, e a reforja sobe o tier dele em 1. Só em item de nível até 35.
    Upgrading,
}

impl Forgemark {
    /// O nível mínimo do modificador que a reforja põe ("Greater Forgemarks transform into Fractured Modifiers with a
    /// Minimum Modifier Level of 35").
    pub const fn min_lvl(self) -> u32 {
        match self {
            Self::Greater => 35,
            Self::Perfect => 50,
            Self::Normal | Self::Upgrading => 0,
        }
    }
}

/// O item em construção.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftItem {
    pub slug: String,
    pub base: CraftBase,
    pub ilvl: u32,
    pub rarity: Rarity,
    pub mods: Vec<CraftMod>,
    pub corrupted: bool,
    pub sockets: u32,
    pub socketed: Vec<CraftSocket>,
}

/// O que o material faz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Transmute,
    Augment,
    Regal,
    Alchemy,
    Chaos,
    Exalt,
    Annul,
    Divine,
    Fracture,
    Essence,
    Desecrate,
    Flux,
    Socket,
    /// Bloodvial: troca um sufixo, à escolha do jogador, por um Bloodmark da classe.
    Bloodmark,
    /// Moeda de Forgemark: marca o modificador que o jogador escolhe, e a reforja ([`reforge`]) resolve a marca.
    Forgemark,
}

/// Nível do material: Greater e Perfect só rolam modificadores a partir de certo nível.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatTier {
    Lesser,
    Normal,
    Greater,
    Perfect,
    Corrupted,
    Alloy,
    /// Liquid Emotion, num jewel.
    Emotion,
}

/// Fluxo: famílias convertidas e a família de destino.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flux {
    pub from: Vec<String>,
    pub to: String,
}

/// Um material (moeda, essência, osso, fluxo, soquetável).
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    /// Identificador estável (`exalt:greater`, `essence:Lesser Essence of Abrasion`).
    pub id: String,
    pub action: Action,
    /// Nome em inglês do item do jogo.
    pub name: String,
    /// Greater/Perfect: só rola modificadores a partir deste nível.
    pub min_lvl: u32,
    pub tier: MatTier,
    /// Essências, alloys e emoções: a linha garantida.
    pub row: Option<CraftRow>,
    /// A emoção que dá um prefixo **ou** um sufixo (Ferocity e Contempt): a outra linha. Qual das duas entra é sorteado
    /// ([`guaranteed_rows`]).
    pub alt: Option<CraftRow>,
    /// Ossos: nível máximo do item (Gnawed).
    pub max_ilvl: Option<u32>,
    /// Altered Collarbone: a revelação também oferece Otherworldly.
    pub altered: bool,
    pub flux: Option<Flux>,
    pub socket: Option<CraftSocket>,
    /// Bloodvial: o dono (`komaki`, `eldra`, `rithva`, `sevira`), que diz de quais Bloodmarks ele sorteia.
    pub vial: Option<&'static str>,
    /// Moeda de Forgemark: a marca que ela põe.
    pub mark: Option<Forgemark>,
}

impl Material {
    fn simple(id: &str, action: Action, name: &str, min_lvl: u32, tier: MatTier) -> Self {
        Self {
            id: id.to_string(),
            action,
            name: name.to_string(),
            min_lvl,
            tier,
            row: None,
            alt: None,
            max_ilvl: None,
            altered: false,
            flux: None,
            socket: None,
            vial: None,
            mark: None,
        }
    }

    /// As linhas que o material pode garantir: uma, ou as duas da emoção de lado sorteado. Vazio para os que não
    /// garantem nada.
    pub fn rows(&self) -> impl Iterator<Item = &CraftRow> {
        self.row.iter().chain(&self.alt)
    }
}

/// O que o presságio muda.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Sinistral,
    Dextral,
    Whittling,
    Greater,
    Light,
    Homogenising,
    Putrefaction,
    Echoes,
    Kurgal,
    Amanamu,
    Ulaman,
}

impl Effect {
    /// Lordes do Abismo.
    const fn is_lord(self) -> bool {
        matches!(self, Self::Kurgal | Self::Amanamu | Self::Ulaman)
    }

    /// Nome do lorde, como vem nos dados.
    const fn lord_name(self) -> Option<&'static str> {
        match self {
            Self::Kurgal => Some("kurgal"),
            Self::Amanamu => Some("amanamu"),
            Self::Ulaman => Some("ulaman"),
            _ => None,
        }
    }
}

/// Em que ação o presságio pode ser usado. `Reveal` é ao revelar profanados; `Swap`, na essência que troca um
/// modificador (Perfect, corrompida ou Alloy), e não na essência comum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OmenAction {
    On(Action),
    Reveal,
    Swap,
}

/// Um presságio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Omen {
    pub id: &'static str,
    pub name: &'static str,
    pub effect: Effect,
    pub actions: &'static [OmenAction],
}

impl Omen {
    /// O presságio age quando se usa um material desta ação.
    pub fn applies_to(&self, action: Action) -> bool {
        self.actions.contains(&OmenAction::On(action))
    }

    /// O presságio age quando se usa este material: os da ação dele e, na essência que troca um modificador (Perfect,
    /// corrompida ou Alloy), os de Crystallisation. Na essência comum eles continuam na mão, sem ser gastos, e na
    /// Liquid Emotion também: o texto deles só fala em "Perfect or Corrupted Essence", e as notas da 1.0 só acrescentam
    /// os Alloys (não conferido no jogo).
    pub fn applies_to_mat(&self, mat: &Material) -> bool {
        self.actions.iter().any(|acao| match acao {
            OmenAction::On(action) => *action == mat.action,
            OmenAction::Swap => {
                mat.action == Action::Essence
                    && mat.tier != MatTier::Emotion
                    && mat.row.as_ref().is_some_and(|row| swaps(mat, row))
            }
            OmenAction::Reveal => false,
        })
    }

    /// Os dois, ativos para a mesma moeda, formam uma combinação inválida: o jogo não deixa usar a moeda.
    ///
    /// Como no jogo, vários presságios ficam ativos ao mesmo tempo. Na hora de usar uma moeda, valem só os dela
    /// (os outros continuam na mão), e os efeitos se somam (Greater + Dextral Exaltation = dois sufixos; Greater +
    /// Sinistral Annulment = tira dois prefixos). O poe2wiki (Omen) diz que os efeitos se empilham e que uma
    /// combinação inválida impede o craft; o simulador do Craft of Exile faz igual ("This combination of Omens is not
    /// valid"). Combinações inválidas:
    ///
    /// - **Sinistral e Dextral** da mesma moeda (Craft of Exile, em todas as moedas);
    /// - **dois lordes** (Blackblooded, Liege, Sovereign) na mesma profanação (Craft of Exile; no poe2wiki, cada um
    ///   impede os modificadores dos outros dois lordes);
    /// - **Putrefaction** com Necromancy ou com um lorde — **não conferido**: o Craft of Exile não simula o
    ///   Putrefaction, e o poe2wiki diz que ele nunca sorteia modificador exclusivo de lorde. O conservador é recusar.
    ///
    /// Alguns guias dizem que ativar o segundo de um par inválido desativa o primeiro; o poe2wiki e o Craft of Exile
    /// dizem que os dois ficam e a moeda é recusada, e é o que vale aqui.
    pub fn conflicts_with(&self, other: &Omen) -> bool {
        if self.id == other.id || !self.actions.iter().any(|acao| other.actions.contains(acao)) {
            return false;
        }
        let (um, outro) = (self.effect, other.effect);
        let necromancia_ou_lorde = |efeito: Effect| matches!(efeito, Effect::Sinistral | Effect::Dextral) || efeito.is_lord();
        matches!((um, outro), (Effect::Sinistral, Effect::Dextral) | (Effect::Dextral, Effect::Sinistral))
            || (um.is_lord() && outro.is_lord())
            || (um == Effect::Putrefaction && necromancia_ou_lorde(outro))
            || (outro == Effect::Putrefaction && necromancia_ou_lorde(um))
    }
}

/// Liga ou desliga um presságio na lista dos ativos, como no jogo: clicar num ativo tira só ele, e o mesmo presságio
/// não entra duas vezes. Nada sai por conflito — a combinação inválida é recusada na hora de usar a moeda.
pub fn toggle_omen(active: &mut Vec<&'static str>, id: &str) {
    let Some(novo) = omen(id) else { return };
    match active.iter().position(|ativo| *ativo == novo.id) {
        Some(posicao) => {
            active.remove(posicao);
        }
        None => active.push(novo.id),
    }
}

/// Os presságios ativos que valem para esta ação: só eles agem e são gastos; os outros continuam na mão.
pub fn omens_for_action<'o>(omens: &[&'o Omen], action: Action) -> Vec<&'o Omen> {
    omens.iter().copied().filter(|pressagio| pressagio.applies_to(action)).collect()
}

/// Os presságios ativos que valem para este material ([`Omen::applies_to_mat`]): é o que [`apply`] usa e o que a
/// bancada gasta.
pub fn omens_for<'o>(omens: &[&'o Omen], mat: &Material) -> Vec<&'o Omen> {
    omens.iter().copied().filter(|pressagio| pressagio.applies_to_mat(mat)).collect()
}

/// Os presságios ativos, pelos ids (os que não existem ficam de fora).
pub fn omens_of(ids: &[&str]) -> Vec<&'static Omen> {
    ids.iter().filter_map(|id| omen(id)).collect()
}

/// Por que o material não serve agora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApplyError {
    /// Chave do dicionário com a mensagem.
    pub key: &'static str,
    /// Valor que entra no lugar de `{n}` na mensagem, quando ela tem um.
    pub n: Option<u32>,
}

/// O que aconteceu ao usar o material.
///
/// A variante de sucesso é muito maior que a de erro, de propósito: quem usa o material quer o item
/// resultante, e pôr o item atrás de um `Box` só trocaria o tamanho por uma indireção em todo
/// acesso.
#[expect(clippy::large_enum_variant, reason = "o item de volta vale mais que o tamanho; ver acima")]
#[derive(Debug, Clone, PartialEq)]
pub enum ApplyResult {
    Ok {
        item: CraftItem,
        added: Vec<CraftMod>,
        removed: Vec<CraftMod>,
        /// Divine: os valores foram rolados de novo.
        rerolled: bool,
    },
    Err(ApplyError),
}

impl ApplyResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, Self::Ok { .. })
    }

    /// O item resultante, quando deu certo.
    pub fn item(&self) -> Option<&CraftItem> {
        match self {
            Self::Ok { item, .. } => Some(item),
            Self::Err(_) => None,
        }
    }

    /// A chave da mensagem de erro, quando não deu.
    pub fn key(&self) -> Option<&'static str> {
        match self {
            Self::Ok { .. } => None,
            Self::Err(erro) => Some(erro.key),
        }
    }
}

fn fail(key: &'static str) -> ApplyResult {
    ApplyResult::Err(ApplyError { key, n: None })
}

fn fail_n(key: &'static str, n: u32) -> ApplyResult {
    ApplyResult::Err(ApplyError { key, n: Some(n) })
}

// ─────────────────────────────── materiais ───────────────────────────────

/// Uma moeda e, quando existem, as versões Greater e Perfect.
fn orb(id: &str, action: Action, name: &str, greater: u32, perfect: u32) -> Vec<Material> {
    let mut lista = vec![Material::simple(id, action, name, 0, MatTier::Normal)];
    if greater != 0 || perfect != 0 {
        lista.push(Material::simple(
            &format!("{id}:greater"),
            action,
            &format!("Greater {name}"),
            greater,
            MatTier::Greater,
        ));
        lista.push(Material::simple(
            &format!("{id}:perfect"),
            action,
            &format!("Perfect {name}"),
            perfect,
            MatTier::Perfect,
        ));
    }
    lista
}

/// As moedas, com as versões Greater e Perfect. Os níveis mínimos são os do poe2db.
pub static CURRENCIES: LazyLock<Vec<Material>> = LazyLock::new(|| {
    [
        orb("transmute", Action::Transmute, "Orb of Transmutation", 44, 70),
        orb("augment", Action::Augment, "Orb of Augmentation", 44, 70),
        orb("regal", Action::Regal, "Regal Orb", 35, 50),
        orb("alchemy", Action::Alchemy, "Orb of Alchemy", 0, 0),
        orb("chaos", Action::Chaos, "Chaos Orb", 35, 50),
        orb("exalt", Action::Exalt, "Exalted Orb", 35, 50),
        orb("annul", Action::Annul, "Orb of Annulment", 0, 0),
        orb("divine", Action::Divine, "Divine Orb", 0, 0),
        orb("fracture", Action::Fracture, "Fracturing Orb", 0, 0),
    ]
    .into_iter()
    .flatten()
    .collect()
});

/// Moeda pelo id (`exalt`, `transmute:perfect`).
pub fn currency(id: &str) -> Option<&'static Material> {
    CURRENCIES.iter().find(|moeda| moeda.id == id)
}

/// Os presságios que o simulador entende.
pub const OMENS: &[Omen] = &[
    Omen { id: "om-sin-alch", name: "Omen of Sinistral Alchemy", effect: Effect::Sinistral, actions: &[OmenAction::On(Action::Alchemy)] },
    Omen { id: "om-dex-alch", name: "Omen of Dextral Alchemy", effect: Effect::Dextral, actions: &[OmenAction::On(Action::Alchemy)] },
    Omen { id: "om-sin-eras", name: "Omen of Sinistral Erasure", effect: Effect::Sinistral, actions: &[OmenAction::On(Action::Chaos)] },
    Omen { id: "om-dex-eras", name: "Omen of Dextral Erasure", effect: Effect::Dextral, actions: &[OmenAction::On(Action::Chaos)] },
    Omen { id: "om-whit", name: "Omen of Whittling", effect: Effect::Whittling, actions: &[OmenAction::On(Action::Chaos)] },
    Omen { id: "om-sin-exal", name: "Omen of Sinistral Exaltation", effect: Effect::Sinistral, actions: &[OmenAction::On(Action::Exalt)] },
    Omen { id: "om-dex-exal", name: "Omen of Dextral Exaltation", effect: Effect::Dextral, actions: &[OmenAction::On(Action::Exalt)] },
    Omen { id: "om-gr-exal", name: "Omen of Greater Exaltation", effect: Effect::Greater, actions: &[OmenAction::On(Action::Exalt)] },
    Omen { id: "om-sin-ann", name: "Omen of Sinistral Annulment", effect: Effect::Sinistral, actions: &[OmenAction::On(Action::Annul)] },
    Omen { id: "om-dex-ann", name: "Omen of Dextral Annulment", effect: Effect::Dextral, actions: &[OmenAction::On(Action::Annul)] },
    Omen { id: "om-gr-ann", name: "Omen of Greater Annulment", effect: Effect::Greater, actions: &[OmenAction::On(Action::Annul)] },
    Omen { id: "om-light", name: "Omen of Light", effect: Effect::Light, actions: &[OmenAction::On(Action::Annul)] },
    Omen { id: "om-homo", name: "Omen of Homogenising Exaltation", effect: Effect::Homogenising, actions: &[OmenAction::On(Action::Exalt)] },
    Omen { id: "om-sin-crys", name: "Omen of Sinistral Crystallisation", effect: Effect::Sinistral, actions: &[OmenAction::Swap] },
    Omen { id: "om-dex-crys", name: "Omen of Dextral Crystallisation", effect: Effect::Dextral, actions: &[OmenAction::Swap] },
    Omen { id: "om-sin-necro", name: "Omen of Sinistral Necromancy", effect: Effect::Sinistral, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-dex-necro", name: "Omen of Dextral Necromancy", effect: Effect::Dextral, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-putre", name: "Omen of Putrefaction", effect: Effect::Putrefaction, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-black", name: "Omen of the Blackblooded", effect: Effect::Kurgal, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-liege", name: "Omen of the Liege", effect: Effect::Amanamu, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-sover", name: "Omen of the Sovereign", effect: Effect::Ulaman, actions: &[OmenAction::On(Action::Desecrate)] },
    Omen { id: "om-echoes", name: "Omen of Abyssal Echoes", effect: Effect::Echoes, actions: &[OmenAction::Reveal] },
];

/// Presságio pelo id.
pub fn omen(id: &str) -> Option<&'static Omen> {
    OMENS.iter().find(|pressagio| pressagio.id == id)
}

/// Os ossos da profanação. O tipo depende da classe, pelo texto de cada osso no PoE2DB: o Collarbone "Desecrates a
/// Rare Amulet, Ring or Belt"; o Jawbone, "a Rare Weapon or Quiver"; o Rib, "a Rare Armour" (o escudo, o broquel e o
/// foco entram aqui). Até 22/12/2026 a aljava usava o Rib. O jewel só tem um, o Preserved Cranium ("Desecrates a Rare
/// Jewel"), sem versão Gnawed nem Ancient.
pub fn bone_materials(data: &CraftClassData) -> Vec<Material> {
    if data.group == JEWEL_GROUP {
        return vec![Material::simple(
            "desecrate:Preserved Cranium",
            Action::Desecrate,
            "Preserved Cranium",
            0,
            MatTier::Normal,
        )];
    }
    let parte = match (data.group.as_str(), data.kind.as_str()) {
        ("jewellery", _) => "Collarbone",
        ("weapon", _) | (_, "quiver") => "Jawbone",
        _ => "Rib",
    };
    let mut out = vec![
        Material {
            max_ilvl: Some(64),
            ..Material::simple(
                &format!("desecrate:Gnawed {parte}"),
                Action::Desecrate,
                &format!("Gnawed {parte}"),
                0,
                MatTier::Lesser,
            )
        },
        Material::simple(
            &format!("desecrate:Preserved {parte}"),
            Action::Desecrate,
            &format!("Preserved {parte}"),
            0,
            MatTier::Normal,
        ),
        Material::simple(
            &format!("desecrate:Ancient {parte}"),
            Action::Desecrate,
            &format!("Ancient {parte}"),
            40,
            MatTier::Greater,
        ),
    ];
    // Só bijuteria com fonte Otherworldly tem o Altered Collarbone.
    if data.group == "jewellery"
        && data
            .sources
            .iter()
            .any(|fonte| fonte.id == "otherworldly")
    {
        out.push(Material {
            altered: true,
            ..Material::simple(
                "desecrate:Altered Collarbone",
                Action::Desecrate,
                "Altered Collarbone",
                0,
                MatTier::Corrupted,
            )
        });
    }
    out
}

/// As essências da classe, uma por linha garantida. Alloys ficam de fora.
pub fn essence_materials(data: &CraftClassData) -> Vec<Material> {
    let mut out = Vec::new();
    let mut vistas = HashSet::new();
    for linha in &data.essences {
        let nome = linha
            .essence
            .as_ref()
            .map_or(String::new(), |essencia| essencia.en.clone());
        let chave = format!("{nome}|{}", linha.gen.code());
        if nome.is_empty() || linha.alloy || vistas.contains(&chave) {
            continue;
        }
        vistas.insert(chave);
        // Essências corrompidas (Hysteria, Delirium, Abyss…) agem como as Perfect: tiram um
        // modificador e garantem o novo.
        let tier = if nome.starts_with("Lesser ") {
            MatTier::Lesser
        } else if nome.starts_with("Greater ") {
            MatTier::Greater
        } else if nome.starts_with("Perfect ") || linha.perfect {
            MatTier::Perfect
        } else if linha.removes {
            MatTier::Corrupted
        } else {
            MatTier::Normal
        };
        let sufixo = if linha.gen == Side::Suffix { ":s" } else { "" };
        out.push(Material {
            row: Some(linha.clone()),
            ..Material::simple(
                &format!("essence:{nome}{sufixo}"),
                Action::Essence,
                &nome,
                0,
                tier,
            )
        });
    }
    out
}

/// Os alloys (Temple): tiram um modificador e garantem o da classe.
pub fn alloy_materials(data: &CraftClassData) -> Vec<Material> {
    let mut out = Vec::new();
    let mut vistos = HashSet::new();
    for linha in &data.alloys {
        let nome = linha
            .essence
            .as_ref()
            .map_or(String::new(), |essencia| essencia.en.clone());
        let id = format!("alloy:{nome}:{}", linha.gen.code());
        if nome.is_empty() || vistos.contains(&id) {
            continue;
        }
        vistos.insert(id.clone());
        out.push(Material {
            row: Some(linha.clone()),
            ..Material::simple(&id, Action::Essence, &nome, 0, MatTier::Alloy)
        });
    }
    out
}

/// As Liquid Emotions, que só servem em jewel: cada uma tira um modificador e garante o dela ("Removes a random modifier
/// and Augments a Rare Basic Jewel with a new guaranteed Crafted modifier"; as Ancient, num Rare Time-Lost Jewel). É a
/// mesma conta da Perfect Essence e do Alloy, e a mesma vaga de modificador de criação.
///
/// Uma por nome. A Ferocity e a Contempt têm duas linhas, um prefixo e um sufixo: a segunda fica em [`Material::alt`].
pub fn emotion_materials(data: &CraftClassData) -> Vec<Material> {
    let mut out: Vec<Material> = Vec::new();
    for linha in &data.emotions {
        let Some(nome) = linha.essence.as_ref().map(|emocao| emocao.en.as_str()).filter(|nome| !nome.is_empty()) else {
            continue;
        };
        match out.iter_mut().find(|material| material.name == nome) {
            None => out.push(Material {
                row: Some(linha.clone()),
                ..Material::simple(&format!("emotion:{nome}"), Action::Essence, nome, 0, MatTier::Emotion)
            }),
            Some(ja) => {
                if ja.alt.is_none() && ja.row.as_ref().is_some_and(|primeira| primeira.gen != linha.gen) {
                    ja.alt = Some(linha.clone());
                }
            }
        }
    }
    out
}

/// Os fluxos, que trocam o tipo das resistências elementais.
pub static FLUXES: LazyLock<Vec<Material>> = LazyLock::new(|| {
    let montar = |id: &str, nome: &str, de: &[&str], para: &str| Material {
        flux: Some(Flux {
            from: de.iter().map(|fam| (*fam).to_string()).collect(),
            to: para.to_string(),
        }),
        ..Material::simple(id, Action::Flux, nome, 0, MatTier::Normal)
    };
    vec![
        montar("flux:fire", "Blazing Flux", &["ColdResistance", "LightningResistance"], "FireResistance"),
        montar("flux:cold", "Chilling Flux", &["FireResistance", "LightningResistance"], "ColdResistance"),
        montar("flux:lightning", "Crackling Flux", &["FireResistance", "ColdResistance"], "LightningResistance"),
        montar("flux:chaos", "Void Flux", &["FireResistance", "ColdResistance", "LightningResistance"], "ChaosResistance"),
    ]
});

/// Fluxo pelo id.
pub fn flux(id: &str) -> Option<&'static Material> {
    FLUXES.iter().find(|material| material.id == id)
}

/// Os Bloodvials da liga da 1.0 do jogo e o dono de cada um, na ordem do site de trade. O texto de cada um no PoE2DB
/// diz onde ele serve: o de Komaki em arma, o de Eldra em armadura, o de Rithva em amuleto ou anel e o de Sevira em
/// amuleto ou cinto. A 1.0.1 do jogo (23/12/2026) deu Bloodmarks do de Eldra a escudo, broquel e foco.
pub const BLOODVIALS: [(&str, &str); 4] = [
    ("komaki", "Bloodvial of Komaki"),
    ("eldra", "Bloodvial of Eldra"),
    ("rithva", "Bloodvial of Rithva"),
    ("sevira", "Bloodvial of Sevira"),
];

/// As linhas de Bloodmark da classe que o Bloodvial deste dono dá (a fonte `bloodmark` dos dados, pelo
/// [`CraftRow::vials`]).
pub fn bloodmark_rows<'d>(data: &'d CraftClassData, vial: &str) -> Vec<&'d CraftRow> {
    data.sources
        .iter()
        .filter(|fonte| fonte.id == "bloodmark")
        .flat_map(|fonte| &fonte.rows)
        .filter(|linha| linha.vials.iter().any(|dono| dono == vial))
        .collect()
}

/// Os Bloodvials que servem na classe: os que têm algum Bloodmark nela. O amuleto tem dois (Rithva e Sevira), e a
/// aljava não tem nenhum (escudo, broquel, foco e cetro também não tinham até a 1.0.1 do jogo). O nível mínimo é o das
/// linhas (65 em todas, em 26/12/2026).
pub fn bloodvial_materials(data: &CraftClassData) -> Vec<Material> {
    BLOODVIALS
        .iter()
        .filter_map(|&(dono, nome)| {
            let nivel = bloodmark_rows(data, dono).iter().map(|linha| linha.lvl).min()?;
            Some(Material {
                vial: Some(dono),
                ..Material::simple(&format!("bloodvial:{dono}"), Action::Bloodmark, nome, nivel, MatTier::Normal)
            })
        })
        .collect()
}

/// Onde servem as moedas de Forgemark, pelo texto de cada uma no PoE2DB: "on a Weapon or Quiver" (os Irons e a
/// Sanguar Resin), "on an Armour or Belt" (as Hides e a Sanguar Thread) e "on an Amulet or Ring" (os Golds e o
/// Sanguar Oil). O jewel tem uma moeda só dele, o Raw Bloodstone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkFit {
    Weapon,
    Armour,
    Jewellery,
    Jewel,
}

/// Onde a classe entra nas moedas de Forgemark. Escudo, broquel e foco contam como armadura, como no site de trade (que
/// os põe entre as armaduras); a aljava, como arma, porque a moeda diz "Weapon or Quiver". Não conferido no jogo.
pub fn mark_fit(data: &CraftClassData) -> Option<MarkFit> {
    match (data.group.as_str(), data.kind.as_str()) {
        ("weapon", _) | (_, "quiver") => Some(MarkFit::Weapon),
        ("armour", _) | (_, "shield" | "buckler" | "focus" | "belt") => Some(MarkFit::Armour),
        (_, "ring" | "amulet") => Some(MarkFit::Jewellery),
        (JEWEL_GROUP, _) => Some(MarkFit::Jewel),
        _ => None,
    }
}

/// As moedas de Forgemark de cada lugar: a normal, a Greater, a Perfect e a de subir tier (PoE2DB, 21/12/2026). O jewel
/// só tem a normal.
const FORGEMARKS: [(MarkFit, &[&str]); 4] = [
    (MarkFit::Weapon, &["Crimson Iron", "Sanguine Iron", "Sovereign Iron", "Sanguar Resin"]),
    (MarkFit::Armour, &["Scarlet Hide", "Incurable Hide", "Undying Hide", "Sanguar Thread"]),
    (MarkFit::Jewellery, &["Vermilion Gold", "Auric Gold", "Eternal Gold", "Sanguar Oil"]),
    (MarkFit::Jewel, &["Raw Bloodstone"]),
];

/// O nível máximo do item para a marca de subir tier ("cannot be used on items higher than item level 35").
pub const UPGRADE_MAX_ILVL: u32 = 35;

/// As moedas de Forgemark que servem na classe ([`mark_fit`]), da normal à Perfect e depois a de subir tier.
pub fn forgemark_materials(data: &CraftClassData) -> Vec<Material> {
    let Some(nomes) = mark_fit(data).and_then(|lugar| FORGEMARKS.iter().find(|(outro, _)| *outro == lugar)) else {
        return Vec::new();
    };
    let marcas = [
        (Forgemark::Normal, MatTier::Normal),
        (Forgemark::Greater, MatTier::Greater),
        (Forgemark::Perfect, MatTier::Perfect),
        (Forgemark::Upgrading, MatTier::Normal),
    ];
    marcas
        .iter()
        .zip(nomes.1)
        .map(|(&(marca, nivel), nome)| Material {
            mark: Some(marca),
            max_ilvl: (marca == Forgemark::Upgrading).then_some(UPGRADE_MAX_ILVL),
            ..Material::simple(
                &format!("forgemark:{}", nome.to_lowercase().replace(' ', "-")),
                Action::Forgemark,
                nome,
                marca.min_lvl(),
                nivel,
            )
        })
        .collect()
}

/// O texto da marca no item, como o site de trade escreve nas duas línguas (`api/trade2/data/stats`, os
/// `explicit.forgemarked`, 21/12/2026; o do jewel, 02/01/2027): "Greater Forgemark (Weapons)", "Marca da Forja Maior
/// (Armas)", "Forgemark (Jewel)". É texto do jogo, como o dos modificadores.
pub fn mark_text(mark: Forgemark, fit: MarkFit) -> Bilingual {
    let (en, pt) = match mark {
        Forgemark::Normal => ("Forgemark", "Marca da Forja"),
        Forgemark::Greater => ("Greater Forgemark", "Marca da Forja Maior"),
        Forgemark::Perfect => ("Perfect Forgemark", "Marca da Forja Perfeita"),
        Forgemark::Upgrading => ("Upgrading Forgemark", "Atualização de Marca da Forja"),
    };
    let (onde_en, onde_pt) = match fit {
        MarkFit::Weapon => ("Weapons", "Armas"),
        MarkFit::Armour => ("Armour", "Armaduras"),
        MarkFit::Jewellery => ("Jewellery", "Pedrarias"),
        MarkFit::Jewel => ("Jewel", "Joias"),
    };
    Bilingual { en: format!("{en} ({onde_en})"), pt: format!("{pt} ({onde_pt})") }
}

/// A bijuteria que conta o soquetável como outra peça ("This item gains bonuses from Socketed Items as though it was a
/// Helmet": Corona Amulet, Grasping Ring, Stalking Belt): a classe de onde vêm os efeitos das runas nela. Nos dados, os
/// soquetáveis são os mesmos nas seis combinações de atributo da peça (126 nos elmos, 114 nas botas, 116 nas luvas).
fn socketed_as(base: &CraftBase) -> Option<&'static str> {
    const PECAS: &[(&str, &str)] = &[("a Helmet", "Helmets_str"), ("Boots", "Boots_str"), ("Gloves", "Gloves_str")];
    base.implicit.iter().find_map(|linha| {
        let (_, peca) = linha.split_once("Socketed Items as though it was ")?;
        PECAS
            .iter()
            .find(|(nome, _)| peca.trim() == *nome)
            .map(|(_, slug)| *slug)
    })
}

/// Os soquetes que o implícito da base dá ("Has 3 Sockets": a Runemastered Spiritbone Crown e as Kalguuran
/// Forgehammer).
fn implicit_sockets(base: &CraftBase) -> Option<u32> {
    base.implicit.iter().find_map(|linha| {
        let resto = linha.trim().strip_prefix("Has ")?;
        let numero = resto
            .strip_suffix(" Sockets")
            .or_else(|| resto.strip_suffix(" Socket"))?;
        numero.trim().parse().ok()
    })
}

/// Quantos soquetes a base pode ter.
///
/// Manda o implícito da base ("Has 3 Sockets"). A bijuteria que conta o soquetável como outra peça tem **um** (o PoE2DB
/// não diz quantos; **não conferido no jogo**). O resto segue a classe, pela regra do jogo — armadura de corpo e arma de
/// duas mãos com até dois, as outras armaduras e armas de uma mão com um —, e só têm soquete as classes em que o PoE2DB
/// lista algum soquetável (bijuterias e aljavas não têm). **Não conferido dentro do jogo** para cada classe de
/// 02/12/2026. A corrupção, que pode dar um soquete a mais, não existe na bancada. Até 08/12/2026 o número era só o da
/// classe, e as bases do implícito ficavam com um (ou nenhum).
pub fn max_sockets(data: &CraftClassData, base: &CraftBase) -> u32 {
    if let Some(soquetes) = implicit_sockets(base) {
        return soquetes;
    }
    if socketed_as(base).is_some() {
        return 1;
    }
    let por_tipo = match data.kind.as_str() {
        // As armas de duas mãos têm dois; a armadilha (a `trap`, da 1.0 do jogo) é de duas mãos nos dados do jogo.
        "body" | "bow" | "crossbow" | "quarterstaff" | "twomace" | "twosword" | "trap" | "staff" | "talisman" => 2,
        "shield" | "helmet" | "gloves" | "boots" | "buckler" | "focus" | "onemace" | "onesword" | "dagger" | "spear"
        | "wand" | "sceptre" => 1,
        _ => 0,
    };
    // As três classes do app em Electron mantêm o número de lá mesmo sem a lista (o arquivo delas é anterior).
    if data.sockets.is_empty() && !matches!(data.kind.as_str(), "body" | "bow" | "shield") {
        return 0;
    }
    por_tipo
}

/// O arquivo é o de um jewel (`Ruby`, `Time-Lost_Diamond`).
pub fn is_jewel(slug: &str) -> bool {
    matches!(slug.strip_prefix("Time-Lost_").unwrap_or(slug), "Ruby" | "Emerald" | "Sapphire" | "Diamond")
}

/// O nome oficial da classe em inglês, como no `Item Class:` do jogo (`Body_Armours_str` → `Body Armours`). Os oito
/// jewels são uma classe só no jogo, `Jewels`.
pub fn class_name_en(slug: &str) -> String {
    if is_jewel(slug) {
        return "Jewels".to_owned();
    }
    let sem_atributo = ["_str_dex", "_str_int", "_dex_int", "_str", "_dex", "_int"]
        .iter()
        .find_map(|fim| slug.strip_suffix(fim))
        .unwrap_or(slug);
    sem_atributo.replace('_', " ")
}

/// O rótulo da classe no seletor do craft, no idioma do **jogo** (é nome do jogo): `Gloves (STR/DEX)` ou
/// `Luvas (FOR/DES)`. `pt` traduz o nome oficial em inglês (`names-pt.json`, pelo `GameView`); sem tradução, fica o
/// inglês. Os atributos são encurtados das palavras oficiais (Strength/Força, Dexterity/Destreza,
/// Intelligence/Inteligência). Os oito jewels saem com o mesmo rótulo (`Jewels`, `Joias`): a tela os mostra como uma
/// classe só e escolhe qual deles na lista de bases.
pub fn class_label(info: &CraftClassInfo, game_pt: bool, pt: impl Fn(&str) -> Option<String>) -> String {
    let en = class_name_en(&info.slug);
    let nome = if game_pt { pt(&en).unwrap_or_else(|| en.clone()) } else { en };
    if info.attr.is_empty() {
        return nome;
    }
    let atributos: Vec<&str> = info
        .attr
        .split('_')
        .map(|atributo| match (atributo, game_pt) {
            ("str", false) => "STR",
            ("dex", false) => "DEX",
            ("int", false) => "INT",
            ("str", true) => "FOR",
            ("dex", true) => "DES",
            ("int", true) => "INT",
            _ => "",
        })
        .collect();
    format!("{nome} ({})", atributos.join("/"))
}

/// Os soquetáveis que servem na base, um material por efeito: os da classe, ou, na bijuteria que conta o soquetável
/// como outra peça, os dessa peça, com os efeitos dela.
pub fn socket_materials(data: &CraftClassData, base: &CraftBase) -> Vec<Material> {
    let emprestada = socketed_as(base).and_then(class_data);
    emprestada
        .as_ref()
        .unwrap_or(data)
        .sockets
        .iter()
        .enumerate()
        .map(|(posicao, soquete)| {
            let nome = soquete.name.en.as_str();
            let tier = if nome.starts_with("Lesser ") {
                MatTier::Lesser
            } else if nome.starts_with("Greater ") {
                MatTier::Greater
            } else if nome.starts_with("Perfect ") {
                MatTier::Perfect
            } else {
                MatTier::Normal
            };
            Material {
                socket: Some(soquete.clone()),
                ..Material::simple(
                    &format!("socket:{posicao}"),
                    Action::Socket,
                    nome,
                    0,
                    tier,
                )
            }
        })
        .collect()
}

/// Tipo da essência sem o nível (`Greater Essence of Abrasion` → `Essence of Abrasion`).
pub fn essence_type(name: &str) -> String {
    for nivel in ["Lesser ", "Greater ", "Perfect "] {
        if let Some(resto) = name.strip_prefix(nivel) {
            return resto.to_string();
        }
    }
    name.to_string()
}

// ─────────────────────────── valores e textos ───────────────────────────

static FAIXA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\((-?\d+(?:\.\d+)?)[—–-](-?\d+(?:\.\d+)?)\)").expect("padrão fixo")
});

/// As faixas `(a—b)` do texto, na ordem.
pub fn ranges_of(text: &str) -> Vec<(f64, f64)> {
    FAIXA
        .captures_iter(text)
        .map(|achado| {
            (
                achado[1].parse().unwrap_or_default(),
                achado[2].parse().unwrap_or_default(),
            )
        })
        .collect()
}

/// Arredonda como o `Math.round` do JavaScript: meio para cima, inclusive no negativo.
fn js_round(valor: f64) -> f64 {
    (valor + 0.5).floor()
}

/// Quantas casas decimais o número tem escrito.
fn decimals(valor: f64) -> u32 {
    format!("{valor}")
        .split_once('.')
        .map_or(0, |(_, casas)| casas.len() as u32)
}

/// Sorteia um valor dentro da faixa. Faixa inteira sorteia inteiro; com decimal, mantém as casas.
fn roll(min: f64, max: f64, rnd: &mut dyn FnMut() -> f64) -> f64 {
    let casas = decimals(min).max(decimals(max));
    if casas > 0 {
        let escala = 10f64.powi(casas as i32);
        js_round((min + rnd() * (max - min)) * escala) / escala
    } else {
        (min + rnd() * (max - min + 1.0)).floor()
    }
}

/// Sorteia todos os valores de uma linha.
pub fn roll_values(row: &CraftRow, rnd: &mut dyn FnMut() -> f64) -> Vec<f64> {
    ranges_of(&row.en)
        .into_iter()
        .map(|(min, max)| roll(min, max, rnd))
        .collect()
}

/// Idioma do texto do modificador.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModLang {
    En,
    Pt,
}

/// Troca cada faixa do texto pelo valor correspondente.
fn fill(text: &str, valores: &[Option<String>]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fim_anterior = 0;
    for (posicao, lugar) in FAIXA.find_iter(text).enumerate() {
        out.push_str(&text[fim_anterior..lugar.start()]);
        if let Some(Some(valor)) = valores.get(posicao) {
            out.push_str(valor);
        }
        fim_anterior = lugar.end();
    }
    out.push_str(&text[fim_anterior..]);
    out
}

/// O texto na língua pedida; cai no inglês quando não há português.
fn text_of(row: &CraftRow, lang: ModLang) -> &str {
    if lang == ModLang::Pt && !row.pt.is_empty() {
        &row.pt
    } else {
        &row.en
    }
}

/// Número como o JavaScript escreve.
fn number_text(valor: f64) -> String {
    if valor.fract() == 0.0 && valor.is_finite() {
        format!("{}", valor as i64)
    } else {
        format!("{valor}")
    }
}

/// Texto do modificador com os valores rolados no lugar das faixas.
pub fn mod_text(modificador: &CraftMod, lang: ModLang) -> String {
    let valores: Vec<Option<String>> = modificador
        .vals
        .iter()
        .map(|valor| Some(number_text(*valor)))
        .collect();
    fill(text_of(&modificador.row, lang), &valores)
}

/// Texto do tipo ([`mod_type`]), o que a pool, a busca e as chances mostram antes de se escolher o tier: as faixas e os
/// números que mudam de um tier para outro viram `#`, e o número igual em todos os tiers fica.
///
/// Tier de número fixo não tem faixa (`+4 to Level of all Spell Skills`, `25% increased Movement Speed`): até
/// 09/12/2026 só as faixas viravam `#`, e o tipo saía com o número do primeiro tier. Por isso o texto do tipo é
/// calculado comparando os tiers, uma vez, em [`class_data`]. Linha que não veio de lá (a de um item colado que não
/// bateu com os dados) só troca as faixas.
pub fn generic_text(row: &CraftRow, lang: ModLang) -> String {
    let pronto = if lang == ModLang::Pt { &row.generic.pt } else { &row.generic.en };
    if !pronto.is_empty() {
        return pronto.clone();
    }
    let texto = text_of(row, lang);
    let quantas = FAIXA.find_iter(texto).count();
    fill(texto, &vec![Some("#".to_string()); quantas])
}

/// Uma faixa `(a—b)` ou um número solto.
static VALOR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\(-?\d+(?:\.\d+)?[—–-]-?\d+(?:\.\d+)?\)|\d+(?:\.\d+)?").expect("padrão fixo")
});

/// Os valores do texto, na ordem: o número solto, ou `None` para uma faixa.
fn values_of(text: &str) -> Vec<Option<&str>> {
    VALOR
        .find_iter(text)
        .map(|achado| (!achado.as_str().starts_with('(')).then_some(achado.as_str()))
        .collect()
}

/// O que fica de cada valor nos textos dos tiers de um tipo: o número igual em todos, ou `None` (vira `#`). `None`
/// inteiro quando os tiers não têm a mesma quantidade de valores (`Loads an additional bolt` e
/// `Loads 2 additional bolts`): aí todo número vira `#`.
fn kept_values<'t>(texts: &[&'t str]) -> Option<Vec<Option<&'t str>>> {
    let mut fica: Option<Vec<Option<&str>>> = None;
    for texto in texts {
        let valores = values_of(texto);
        match fica.as_mut() {
            None => fica = Some(valores),
            Some(comum) if comum.len() != valores.len() => return None,
            Some(comum) => {
                for (lugar, valor) in comum.iter_mut().zip(valores) {
                    if *lugar != valor {
                        *lugar = None;
                    }
                }
            }
        }
    }
    fica
}

/// O texto com cada valor no lugar: o número que fica, ou `#`.
fn write_generic(text: &str, kept: Option<&[Option<&str>]>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fim_anterior = 0;
    for (posicao, achado) in VALOR.find_iter(text).enumerate() {
        out.push_str(&text[fim_anterior..achado.start()]);
        out.push_str(kept.and_then(|fica| fica.get(posicao).copied().flatten()).unwrap_or("#"));
        fim_anterior = achado.end();
    }
    out.push_str(&text[fim_anterior..]);
    out
}

/// O texto do tipo de cada linha da classe, na ordem de [`rows`]. Os tiers de um tipo são todas as linhas dele na
/// classe (moeda, essência, profanação, Alloy e as outras fontes), comparadas em cada idioma.
///
/// O tipo tem um texto só, escrito a partir do tier com mais números e, entre esses, o de nível mais alto: o texto
/// pode mudar de um tier para outro (`1 second` e `(3—5) seconds`, `an additional bolt` e `2 additional bolts`).
fn generic_texts(data: &CraftClassData) -> Vec<Bilingual> {
    struct Tipo<'d> {
        modelo: &'d CraftRow,
        en: Vec<&'d str>,
        pt: Vec<&'d str>,
    }
    let peso = |linha: &CraftRow| (values_of(&linha.en).len(), linha.lvl);
    let mut por_tipo: HashMap<&str, Tipo> = HashMap::new();
    for linha in rows(data) {
        let tipo = por_tipo.entry(linha.kind.as_str()).or_insert_with(|| Tipo { modelo: linha, en: Vec::new(), pt: Vec::new() });
        if peso(linha) > peso(tipo.modelo) {
            tipo.modelo = linha;
        }
        tipo.en.push(text_of(linha, ModLang::En));
        tipo.pt.push(text_of(linha, ModLang::Pt));
    }
    let textos: HashMap<&str, Bilingual> = por_tipo
        .iter()
        .map(|(chave, tipo)| {
            let texto = Bilingual {
                en: write_generic(text_of(tipo.modelo, ModLang::En), kept_values(&tipo.en).as_deref()),
                pt: write_generic(text_of(tipo.modelo, ModLang::Pt), kept_values(&tipo.pt).as_deref()),
            };
            (*chave, texto)
        })
        .collect();
    rows(data).map(|linha| textos.get(linha.kind.as_str()).cloned().unwrap_or_default()).collect()
}

// ─────────────────────────── etiquetas ───────────────────────────

/// Os nomes das etiquetas, do `index.json`.
static TAG_NAMES: LazyLock<BTreeMap<String, Bilingual>> = LazyLock::new(|| index().tags);

/// O nome de uma etiqueta no idioma do jogo, como o PoE2DB mostra (`energy_shield` = Energy Shield / Escudo de
/// Energia). Etiqueta sem nome no índice sai como está.
pub fn tag_name(tag: &str, lang: ModLang) -> String {
    match TAG_NAMES.get(tag) {
        Some(nome) if lang == ModLang::Pt && !nome.pt.is_empty() => nome.pt.clone(),
        Some(nome) if !nome.en.is_empty() => nome.en.clone(),
        _ => tag.to_owned(),
    }
}

/// As etiquetas da linha pelo nome, na ordem do PoE2DB: "Dano · Elemental · Fogo · Ataque". Vazio = linha sem etiqueta
/// (o Omen of Homogenising Exaltation nunca a traz).
pub fn tags_text(row: &CraftRow, lang: ModLang) -> String {
    row.tags.iter().map(|tag| tag_name(tag, lang)).collect::<Vec<_>>().join(" · ")
}

/// A busca (já em minúsculas) acha a linha pelo nome de alguma etiqueta, em inglês ou em português.
pub fn tag_matches(row: &CraftRow, query: &str) -> bool {
    !query.is_empty()
        && row.tags.iter().any(|tag| {
            [ModLang::En, ModLang::Pt].iter().any(|&lang| tag_name(tag, lang).to_lowercase().contains(query))
        })
}

// ─────────────────────────── tipo de modificador ───────────────────────────

static NUMERO_OU_FAIXA: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\([^)]*—[^)]*\)|\d+(?:\.\d+)?").expect("padrão fixo"));
static ARTIGO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(?:an|a)\b").expect("padrão fixo"));
static PLURAL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b([a-z]{3,})s\b").expect("padrão fixo"));

/// O texto em inglês sem o que muda de um tier para outro: os números e as faixas viram `#`, e "an"/"a" e o
/// plural também, para `Loads an additional bolt` e `Loads 2 additional bolts` darem o mesmo formato.
fn shape(text: &str) -> String {
    let texto = text.to_lowercase();
    let texto = NUMERO_OU_FAIXA.replace_all(&texto, "#").replace("+#", "#");
    let texto = ARTIGO.replace_all(&texto, "#");
    PLURAL.replace_all(&texto, "$1").into_owned()
}

/// O texto sem o que muda de um tier para outro, o mesmo que o tipo do modificador usa ([`mod_type`]). Serve para ligar
/// a linha de um item copiado do jogo (`+19 to Dexterity`) à linha dos dados (`+(17—20) to Dexterity`), em inglês ou
/// em português: os dois lados passam pela mesma conta.
///
/// Espaço na ponta das linhas não conta: o "Increases and Reductions to" dos jewels Time-Lost continua na linha de baixo
/// com um espaço na frente, e quem lê o item copiado tira esse espaço.
pub fn text_shape(text: &str) -> String {
    if text.contains('\n') {
        return shape(&text.lines().map(str::trim).collect::<Vec<_>>().join("\n"));
    }
    shape(text)
}

fn type_of(row: &CraftRow) -> String {
    format!("{}|{}|{}", row.fam, row.gen.code(), shape(&row.en))
}

/// O tipo de um modificador: a família, o lado e o texto sem os números.
///
/// A família decide o que o jogo deixa ficar junto no item (um modificador por família), mas uma família pode ter
/// vários tipos: `WeaponDamageTypePrefix` tem o Fire, o Cold, o Lightning, o Chaos e o Spell Physical Damage;
/// `IncreaseSocketedGemLevel` tem o Level of all Spell, Minion, Melee e Projectile Skills. A pool, a busca, o
/// tier e os alvos das chances são por tipo; a exclusão continua por família. O PoE2DB não manda um campo de tipo, e
/// o id de algumas linhas é só o endereço da página, então o tipo sai do texto.
pub fn mod_type(row: &CraftRow) -> Cow<'_, str> {
    if row.kind.is_empty() {
        Cow::Owned(type_of(row))
    } else {
        Cow::Borrowed(&row.kind)
    }
}

// ─────────────────────────────── tiers ───────────────────────────────

/// Os níveis de cada tipo de modificador ([`mod_type`]), do mais alto para o mais baixo. T1 é o nível mais alto do
/// tipo, como no jogo e no PoE2DB.
pub type TierMap = HashMap<String, Vec<u32>>;

/// Monta o mapa de tiers da classe, tipo por tipo.
///
/// Os tiers são os das linhas que rolam com moeda. A linha que só vem por essência ou profanação não entra na conta
/// de um tipo que rola com moeda: ela é encaixada entre os tiers dele (ver [`tier_of`]) sem empurrá-los. Até
/// 02/12/2026 a conta era por família e com as essências dentro: no cinto, o Mana de nível 63 saía T3 porque o Life
/// vai até 75; no cajado, o +5 Spell da essência (nível 72) empurrava o +2 de T4 para T5.
pub fn tier_map(data: &CraftClassData) -> TierMap {
    let mut por_tipo = TierMap::new();
    let junta = |mapa: &mut TierMap, linha: &CraftRow| {
        let niveis = mapa.entry(mod_type(linha).into_owned()).or_default();
        if !niveis.contains(&linha.lvl) {
            niveis.push(linha.lvl);
        }
    };
    for linha in data.mods.iter().filter(|linha| linha.w > 0.0) {
        junta(&mut por_tipo, linha);
    }
    // Tipo que só sai por essência ou profanação: os níveis são os dele mesmo.
    let mut so_por_fora = TierMap::new();
    for linha in data.essences.iter().chain(&data.desecrated) {
        if !por_tipo.contains_key(mod_type(linha).as_ref()) {
            junta(&mut so_por_fora, linha);
        }
    }
    por_tipo.extend(so_por_fora);
    for niveis in por_tipo.values_mut() {
        niveis.sort_unstable_by(|a, b| b.cmp(a));
    }
    por_tipo
}

/// Tier de uma linha (1 é o melhor): 1 mais quantos níveis do tipo ficam acima do dela. Linha de tipo desconhecido
/// é T1.
pub fn tier_of(tiers: &TierMap, row: &CraftRow) -> u32 {
    tiers.get(mod_type(row).as_ref()).map_or(1, |niveis| {
        1 + niveis.iter().filter(|&&nivel| nivel > row.lvl).count() as u32
    })
}

// ─────────────────────────────── pool ───────────────────────────────

static UID: AtomicU64 = AtomicU64::new(1);

/// Próximo identificador de modificador.
pub fn new_uid() -> u64 {
    UID.fetch_add(1, Ordering::Relaxed)
}

fn count(item: &CraftItem, gen: Side) -> usize {
    item.mods
        .iter()
        .filter(|modificador| modificador.row.gen == gen)
        .count()
}

/// Cabe mais um modificador deste lado, no limite da raridade dada, da base e do que o item já tem ([`side_cap_with`])?
pub fn slot_open(item: &CraftItem, gen: Side, rarity: Rarity) -> bool {
    count(item, gen) < side_cap_with(&item.base, &item.mods, gen, rarity)
}

/// O que restringe o sorteio agora.
#[derive(Debug, Clone, Copy, Default)]
pub struct PoolOpts {
    /// Nível mínimo da moeda (Greater/Perfect).
    pub min_lvl: u32,
    /// Só prefixo ou só sufixo.
    pub side: Option<Side>,
    /// Raridade a considerar; `None` usa a do item.
    pub rarity: Option<Rarity>,
}

/// Linhas que podem ser sorteadas agora: nível do item, nível da moeda, família fora do item e lado
/// com vaga.
///
/// O nível mínimo da moeda (Greater/Perfect) corta os tiers baixos, mas nunca tira um tipo de modificador
/// ([`mod_type`]) da pool: o tipo sem nenhum tier que chegue ao mínimo fica com o tier mais alto que o item pode ter.
/// É o que diz o PoE2DB (Minimum Modifier Level: "except if a specific Modifier type would be excluded entirely"), e
/// jogadores relataram no fórum oficial casos assim (uma Perfect Transmutation num Foco de nível 75 deu um tier de
/// nível 66, porque o T1 é de nível 81). Até 08/12/2026 o tipo saía da pool inteira: na Perfect Exalted, o arco
/// perdia 3 de 21 famílias e o anel, 7 de 31.
pub fn eligible_rows<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    opts: PoolOpts,
) -> Vec<&'d CraftRow> {
    let familias: HashSet<&str> = item
        .mods
        .iter()
        .map(|modificador| modificador.row.fam.as_str())
        .collect();
    let rarity = opts.rarity.unwrap_or(item.rarity);
    // A vaga de cada lado, vista uma vez só: a conta lê o implícito da base.
    let prefixo_aberto = slot_open(item, Side::Prefix, rarity);
    let sufixo_aberto = slot_open(item, Side::Suffix, rarity);
    let linhas: Vec<&CraftRow> = data
        .mods
        .iter()
        .filter(|linha| {
            linha.w > 0.0
                && linha.lvl <= item.ilvl
                && !familias.contains(linha.fam.as_str())
                && opts.side.is_none_or(|lado| linha.gen == lado)
                && match linha.gen {
                    Side::Prefix => prefixo_aberto,
                    Side::Suffix => sufixo_aberto,
                }
        })
        .collect();
    if opts.min_lvl == 0 {
        return linhas;
    }
    let mut mais_alto: HashMap<Cow<'d, str>, u32> = HashMap::new();
    for &linha in &linhas {
        let nivel = mais_alto.entry(mod_type(linha)).or_default();
        *nivel = (*nivel).max(linha.lvl);
    }
    linhas
        .into_iter()
        .filter(|linha| {
            let topo = mais_alto.get(mod_type(linha).as_ref()).copied().unwrap_or(linha.lvl);
            linha.lvl >= opts.min_lvl || (topo < opts.min_lvl && linha.lvl == topo)
        })
        .collect()
}

/// Sorteia uma linha pelo peso.
pub fn pick_weighted<'r>(rows: &[&'r CraftRow], rnd: &mut dyn FnMut() -> f64) -> Option<&'r CraftRow> {
    let total: f64 = rows.iter().map(|linha| linha.w).sum();
    if total == 0.0 {
        return None;
    }
    let mut x = rnd() * total;
    for linha in rows {
        x -= linha.w;
        if x < 0.0 {
            return Some(linha);
        }
    }
    rows.last().copied()
}

// ─────────────────────────────── aplicar ───────────────────────────────

fn make_mod(row: &CraftRow, rnd: &mut dyn FnMut() -> f64, src: ModSource) -> CraftMod {
    CraftMod {
        uid: new_uid(),
        row: row.clone(),
        vals: roll_values(row, rnd),
        src,
        fractured: false,
        unrevealed: false,
        altered: false,
        lord: None,
        min_lvl: 0,
        forgemark: None,
    }
}

/// Põe no item um modificador escolhido na pool, sem moeda, como no Craft of Exile (a ideia veio do `upstream`). A
/// raridade sobe só o que o modificador novo pede: o normal vira mágico; o mágico vira raro quando o lado dele já está
/// cheio. Recusa o item corrompido, a família que já está no item, o nível de item abaixo do da linha e o lado sem vaga
/// nem no raro.
pub fn add_manual(item: &CraftItem, row: &CraftRow, rnd: &mut dyn FnMut() -> f64) -> ApplyResult {
    if item.corrupted {
        return fail("craft.err.corrupted");
    }
    if has_forgemarks(item) {
        return fail("craft.err.forgemarkPending");
    }
    if item.mods.iter().any(|modificador| modificador.row.fam == row.fam) {
        return fail("craft.err.sameFamily");
    }
    if row.lvl > item.ilvl {
        return fail_n("craft.err.ilvlLow", row.lvl);
    }
    let cabe = |rarity: Rarity| {
        [Side::Prefix, Side::Suffix]
            .into_iter()
            .all(|lado| count(item, lado) + usize::from(row.gen == lado) <= side_cap_with(&item.base, &item.mods, lado, rarity))
    };
    let degraus: &[Rarity] = if item.rarity == Rarity::Rare { &[Rarity::Rare] } else { &[Rarity::Magic, Rarity::Rare] };
    let Some(rarity) = degraus.iter().copied().find(|rarity| cabe(*rarity)) else {
        return fail(match row.gen {
            Side::Prefix => "craft.err.noPrefix",
            Side::Suffix => "craft.err.noSuffix",
        });
    };
    let mut novo = item.clone();
    novo.rarity = rarity;
    let modificador = make_mod(row, rnd, ModSource::Explicit);
    novo.mods.push(modificador.clone());
    ApplyResult::Ok { item: novo, added: vec![modificador], removed: Vec::new(), rerolled: false }
}

/// Sorteia e põe um modificador no item. `None` quando a pool está vazia.
fn add_random(
    item: &mut CraftItem,
    data: &CraftClassData,
    rnd: &mut dyn FnMut() -> f64,
    min_lvl: u32,
    side: Option<Side>,
    same_tag: Option<&HashSet<String>>,
) -> Option<CraftMod> {
    let mut rows = eligible_rows(
        item,
        data,
        PoolOpts {
            min_lvl,
            side,
            rarity: None,
        },
    );
    // Homogenising: só modificadores que dividem alguma etiqueta com estas (as do item antes da moeda). Sem etiqueta
    // nenhuma no item, o presságio é gasto e o modificador sai da pool inteira (poe2wiki, Omen of Homogenising
    // Exaltation).
    if let Some(etiquetas) = same_tag.filter(|etiquetas| !etiquetas.is_empty()) {
        rows.retain(|linha| {
            linha
                .tags
                .iter()
                .any(|etiqueta| etiquetas.contains(etiqueta))
        });
    }
    let row = pick_weighted(&rows, rnd)?.clone();
    let modificador = make_mod(&row, rnd, ModSource::Explicit);
    item.mods.push(modificador.clone());
    Some(modificador)
}

/// Os modificadores (as posições em `item.mods`) que podem sair agora, cada um com a mesma chance: os não fraturados,
/// só do lado `side` quando há um, só os profanados com `only_desecrated` (Omen of Light) e, com `lowest` (Omen of
/// Whittling), só os de nível mais baixo entre eles. É a regra do sorteio de [`apply`]; o planejador e as chances a
/// usam para saber o que um passo põe em risco.
///
/// Whittling: com o Erasure, o mais baixo daquele lado. Empate é sorteado entre eles, como no Craft of Exile; o
/// poe2wiki não fala de empate.
pub fn removable(item: &CraftItem, side: Option<Side>, lowest: bool, only_desecrated: bool) -> Vec<usize> {
    let candidatos: Vec<usize> = item
        .mods
        .iter()
        .enumerate()
        .filter(|(_, modificador)| {
            !modificador.fractured
                && side.is_none_or(|lado| modificador.row.gen == lado)
                && (!only_desecrated || modificador.src == ModSource::Desecrated)
        })
        .map(|(posicao, _)| posicao)
        .collect();
    if !lowest {
        return candidatos;
    }
    match candidatos.iter().map(|&posicao| item.mods[posicao].row.lvl).min() {
        Some(menor) => candidatos.into_iter().filter(|&posicao| item.mods[posicao].row.lvl == menor).collect(),
        None => candidatos,
    }
}

/// O que `mat` pode tirar do item com os presságios ativos (as posições em `item.mods`), cada um com a mesma chance:
/// o Chaos (com o lado do Erasure e o Whittling), o Annulment (com o lado e o Omen of Light), a essência que troca
/// (Perfect, corrompida ou Alloy: do lado do Crystallisation ativo; sem ele, do lado do modificador garantido quando
/// ele está cheio) e o osso no item sem vaga ou com a marca do lorde ([`desecrate_slot`]). Vazio para o material que
/// não tira nada. Não diz se o material serve agora: isso é do [`why_not`].
pub fn removal_candidates(item: &CraftItem, mat: &Material, omens: &[&Omen]) -> Vec<usize> {
    let omens = omens_for(omens, mat);
    let side = side_of(&omens);
    match mat.action {
        Action::Chaos => removable(item, side, has_effect(&omens, Effect::Whittling), false),
        Action::Annul => removable(item, side, false, has_effect(&omens, Effect::Light)),
        Action::Essence => {
            // Na emoção de lado sorteado, o que qualquer um dos dois lados pode tirar: a chance de cada um não é mais a
            // mesma quando só um dos lados está cheio.
            let mut saem: Vec<usize> = guaranteed_rows(item, mat)
                .into_iter()
                .filter(|row| swaps(mat, row))
                .flat_map(|row| {
                    let de = side.or_else(|| (!slot_open(item, row.gen, item.rarity)).then_some(row.gen));
                    removable(item, de, false, false)
                })
                .collect();
            saem.sort_unstable();
            saem.dedup();
            saem
        }
        // Com o Omen of Putrefaction sai tudo, não um ao acaso.
        Action::Desecrate if !has_effect(&omens, Effect::Putrefaction) => match desecrate_slot(item, side) {
            DesecrateSlot::Replace(candidatos) => candidatos,
            DesecrateSlot::Open(_) | DesecrateSlot::None(_) => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// A família da "Mark of the Abyssal Lord", o modificador que a Essence of the Abyss garante (prefixo ou sufixo).
const ABYSS_MARK_FAMILY: &str = "EssenceAbyss";

/// Onde entra o modificador profanado ([`desecrate_slot`]).
enum DesecrateSlot {
    /// Há vaga: num destes lados, cada um com a mesma chance.
    Open(Vec<Side>),
    /// No lugar de um destes modificadores (as posições em `item.mods`), cada um com a mesma chance: ele sai e o
    /// profanado entra do lado dele.
    Replace(Vec<usize>),
    /// O osso não serve agora: a chave do motivo.
    None(&'static str),
}

/// Onde o osso põe o profanado num item raro, com o lado do Necromancy ativo (`side`). Pela página dos modificadores
/// profanados no PoE2DB (lida em 22/12/2026):
///
/// - com a "Mark of the Abyssal Lord" no item, a marca sai sempre e o profanado entra no lugar dela (o texto fala num
///   profanado "of a higher tier"; esse tier a bancada não modela). Como o texto diz "always", o Necromancy do outro
///   lado não muda isso: não conferido no jogo;
/// - com vaga, entra num lado com vaga (o do Necromancy, quando há um);
/// - com o item cheio, um modificador ao acaso também sai ("If modifiers are full then a random modifier is also
///   removed"), e o profanado entra do lado dele. Com o Necromancy, sai um do lado do presságio. Até 22/12/2026 a
///   bancada recusava o osso no item cheio.
///
/// O que continua recusado: o Necromancy de um lado cheio num item que ainda tem vaga do outro lado. O texto só fala
/// do item cheio, e o Craft of Exile tira um modificador daquele lado; não conferido no jogo.
fn desecrate_slot(item: &CraftItem, side: Option<Side>) -> DesecrateSlot {
    let marca = item.mods.iter().position(|m| m.row.fam == ABYSS_MARK_FAMILY && !m.fractured);
    if let Some(marca) = marca {
        return DesecrateSlot::Replace(vec![marca]);
    }
    let abertos: Vec<Side> = [Side::Prefix, Side::Suffix]
        .into_iter()
        .filter(|lado| slot_open(item, *lado, item.rarity) && side.is_none_or(|so| *lado == so))
        .collect();
    if !abertos.is_empty() {
        return DesecrateSlot::Open(abertos);
    }
    let sem_vaga = match side {
        Some(Side::Prefix) => "craft.err.noPrefix",
        Some(Side::Suffix) => "craft.err.noSuffix",
        None => "craft.err.full",
    };
    if item.mods.len() < item_caps(item, item.rarity).iter().sum() {
        return DesecrateSlot::None(sem_vaga);
    }
    let candidatos = removable(item, side, false, false);
    if candidatos.is_empty() {
        // Só fraturados (ou a marca de um Forgemark) onde o profanado entraria: nada pode sair.
        return DesecrateSlot::None(sem_vaga);
    }
    DesecrateSlot::Replace(candidatos)
}

/// A essência tira um modificador em vez de subir a raridade: Perfect, corrompida, Alloy ou Liquid Emotion.
pub fn swaps(mat: &Material, row: &CraftRow) -> bool {
    matches!(mat.tier, MatTier::Perfect | MatTier::Corrupted | MatTier::Alloy | MatTier::Emotion) || row.removes
}

/// As linhas entre as quais o material sorteia a que garante, cada uma com a mesma chance. Quase sempre é uma só; a
/// Ferocity e a Contempt têm um prefixo e um sufixo, e entra a que couber: o lado com vaga, ou cheio com um modificador
/// que possa sair. Sem nenhuma que caiba, ficam todas, e quem aplica diz o motivo.
///
/// O jogo não diz como o lado é escolhido: a metade para cada um vem de um guia de jogadores, **não conferido no jogo**.
pub fn guaranteed_rows<'m>(item: &CraftItem, mat: &'m Material) -> Vec<&'m CraftRow> {
    let linhas: Vec<&CraftRow> = mat.rows().collect();
    if linhas.len() < 2 {
        return linhas;
    }
    let cabem: Vec<&CraftRow> = linhas
        .iter()
        .copied()
        .filter(|linha| {
            slot_open(item, linha.gen, item.rarity) || !removable(item, Some(linha.gen), false, false).is_empty()
        })
        .collect();
    if cabem.is_empty() { linhas } else { cabem }
}

/// Tira um modificador removível (não fraturado). `None` quando não há nenhum.
fn remove_one(
    item: &mut CraftItem,
    rnd: &mut dyn FnMut() -> f64,
    side: Option<Side>,
    lowest: bool,
    only_desecrated: bool,
) -> Option<CraftMod> {
    let candidatos = removable(item, side, lowest, only_desecrated);
    if candidatos.is_empty() {
        return None;
    }
    let escolhido = candidatos[(rnd() * candidatos.len() as f64).floor() as usize];
    Some(item.mods.remove(escolhido))
}

/// Os modificadores (as posições em `item.mods`) que o Fracturing Orb pode travar, cada um com a mesma chance: todos
/// menos os profanados, revelados ou não. É a regra do patch 1.0 (as notas da 1.0.0 no PoE2DB): o item precisa de
/// quatro modificadores que possam ser fraturados (antes, quatro modificadores quaisquer), e o profanado passa a dizer
/// que não pode ser fraturado. As notas não citam outra exceção.
pub fn fracturable(item: &CraftItem) -> Vec<usize> {
    item.mods
        .iter()
        .enumerate()
        .filter(|(_, modificador)| modificador.src != ModSource::Desecrated)
        .map(|(posicao, _)| posicao)
        .collect()
}

/// Os sufixos (as posições em `item.mods`) que um Bloodvial pode trocar: os revelados e não fraturados. No jogo é o
/// jogador quem escolhe qual ("Applies a Bloodmark in place of a suffix modifier of your choice").
pub fn bloodmark_targets(item: &CraftItem) -> Vec<usize> {
    item.mods
        .iter()
        .enumerate()
        .filter(|(_, modificador)| {
            modificador.row.gen == Side::Suffix && !modificador.unrevealed && !modificador.fractured
        })
        .map(|(posicao, _)| posicao)
        .collect()
}

/// A vaga de um Forgemark à espera da reforja: o lugar do modificador que a moeda tirou (a normal, a Greater e a
/// Perfect). A linha é o texto da marca ([`mark_text`]), de família só dela.
pub fn is_mark_slot(m: &CraftMod) -> bool {
    m.forgemark.is_some_and(|marca| marca != Forgemark::Upgrading)
}

/// O item tem alguma marca de Forgemark à espera da reforja.
pub fn has_forgemarks(item: &CraftItem) -> bool {
    item.mods.iter().any(|m| m.forgemark.is_some())
}

/// O tier logo acima de `row` na classe, para a marca de subir tier: a linha do mesmo tipo ([`mod_type`]) que rola com
/// moeda e tem o nível mais baixo entre as de nível maior que o dela. `None` quando ela já é o T1, ou quando o tipo não
/// rola com moeda (o que só vem por essência ou profanação). O nível do item não conta: o PoE2DB só diz que a moeda
/// não serve em item acima do nível 35.
pub fn upgraded_row<'d>(data: &'d CraftClassData, row: &CraftRow) -> Option<&'d CraftRow> {
    let tipo = mod_type(row);
    data.mods
        .iter()
        .filter(|linha| linha.w > 0.0 && linha.lvl > row.lvl && linha.gen == row.gen && mod_type(linha) == tipo)
        .min_by_key(|linha| linha.lvl)
}

/// Os modificadores (as posições em `item.mods`) que a moeda de Forgemark pode marcar: os revelados, não fraturados e
/// ainda sem marca, dos dois lados ("in place of a modifier of your choice"). A de subir tier pede também um tier
/// acima ([`upgraded_row`]).
pub fn forgemark_targets(item: &CraftItem, data: &CraftClassData, mark: Forgemark) -> Vec<usize> {
    item.mods
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            !m.unrevealed
                && !m.fractured
                && m.forgemark.is_none()
                && (mark != Forgemark::Upgrading || upgraded_row(data, &m.row).is_some())
        })
        .map(|(posicao, _)| posicao)
        .collect()
}

/// A vaga que a marca ocupa no lugar de um modificador do lado `gen`.
fn mark_slot(gen: Side, mark: Forgemark, fit: MarkFit) -> CraftMod {
    let uid = new_uid();
    let texto = mark_text(mark, fit);
    CraftMod {
        uid,
        row: CraftRow {
            id: format!("forgemark-{uid}"),
            fam: format!("__forgemark_{uid}"),
            gen,
            en: texto.en,
            pt: texto.pt,
            ..CraftRow::default()
        },
        vals: Vec::new(),
        src: ModSource::Explicit,
        fractured: false,
        unrevealed: false,
        altered: false,
        lord: None,
        min_lvl: 0,
        forgemark: Some(mark),
    }
}

/// A reforja na Forgemaster's Bench (a Reforging Bench do PoE2DB): cada marca à espera, na ordem do item, vira o que
/// promete. A normal, a Greater e a Perfect viram um modificador fraturado do mesmo lado, sorteado pelo peso entre os
/// que poderiam aparecer no item: pelo nível do item, de família que o item ainda não tem (nem a que outra marca
/// acabou de trazer), com o nível mínimo da marca e a mesma exceção das moedas Greater e Perfect ([`eligible_rows`]).
/// A de subir tier troca o modificador pelo tier de cima ([`upgraded_row`]), com valores novos.
///
/// O lado do modificador novo, a de subir tier não fraturar e a reforja não custar nada aqui são suposições: o PoE2DB
/// não diz. Recusa o item sem marca.
pub fn reforge(src: &CraftItem, data: &CraftClassData, rnd: &mut dyn FnMut() -> f64) -> ApplyResult {
    if !has_forgemarks(src) {
        return fail("craft.err.noForgemark");
    }
    let mut item = src.clone();
    let mut added: Vec<CraftMod> = Vec::new();
    let mut removed: Vec<CraftMod> = Vec::new();
    for posicao in 0..item.mods.len() {
        let Some(marca) = item.mods[posicao].forgemark else { continue };
        let antigo = item.mods.remove(posicao);
        let linha = if marca == Forgemark::Upgrading {
            upgraded_row(data, &antigo.row)
        } else {
            let opts = PoolOpts { min_lvl: marca.min_lvl(), side: Some(antigo.row.gen), rarity: None };
            pick_weighted(&eligible_rows(&item, data, opts), rnd)
        };
        let Some(linha) = linha else {
            return fail("craft.err.noPool");
        };
        let mut novo = make_mod(linha, rnd, if marca == Forgemark::Upgrading { antigo.src } else { ModSource::Explicit });
        novo.fractured = marca != Forgemark::Upgrading;
        item.mods.insert(posicao, novo.clone());
        // A vaga da marca não era um modificador: só o que subiu de tier sai de verdade.
        if marca == Forgemark::Upgrading {
            removed.push(antigo);
        }
        added.push(novo);
    }
    ApplyResult::Ok { item, added, removed, rerolled: false }
}

/// Os Bloodmarks que podem entrar em `item` (já sem o sufixo que sai) com o Bloodvial de `vial`: os da classe para esse
/// dono, pelo nível do item e de família que o item ainda não tem. A linha sem família (a que concede uma habilidade)
/// não disputa com nenhuma.
pub fn bloodforged_pool<'d>(item: &CraftItem, data: &'d CraftClassData, vial: &str) -> Vec<&'d CraftRow> {
    let familias: HashSet<&str> = item
        .mods
        .iter()
        .map(|modificador| modificador.row.fam.as_str())
        .filter(|familia| !familia.is_empty())
        .collect();
    bloodmark_rows(data, vial)
        .into_iter()
        .filter(|linha| linha.w > 0.0 && linha.lvl <= item.ilvl && !familias.contains(linha.fam.as_str()))
        .collect()
}

/// O lado que os presságios pedem (Sinistral = prefixo, Dextral = sufixo), se algum pede.
pub fn side_of(omens: &[&Omen]) -> Option<Side> {
    omens.iter().find_map(|pressagio| match pressagio.effect {
        Effect::Sinistral => Some(Side::Prefix),
        Effect::Dextral => Some(Side::Suffix),
        _ => None,
    })
}

/// Algum dos presságios tem este efeito.
pub fn has_effect(omens: &[&Omen], effect: Effect) -> bool {
    omens.iter().any(|pressagio| pressagio.effect == effect)
}

/// Modificador profanado ainda sem revelar: só ocupa a vaga do lado.
/// `min_lvl` é o piso do osso (Ancient = 40), cobrado na hora de revelar.
fn unrevealed(item: &mut CraftItem, gen: Side, min_lvl: u32) -> CraftMod {
    let uid = new_uid();
    let modificador = CraftMod {
        uid,
        row: CraftRow {
            id: format!("unrevealed-{uid}"),
            fam: format!("__unrevealed_{uid}"),
            gen,
            ..CraftRow::default()
        },
        vals: Vec::new(),
        src: ModSource::Desecrated,
        fractured: false,
        unrevealed: true,
        altered: false,
        lord: None,
        min_lvl,
        forgemark: None,
    };
    item.mods.push(modificador.clone());
    modificador
}

/// Por que o material não serve agora (`None` = serve). Não altera o item.
pub fn why_not(
    item: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
) -> Option<ApplyError> {
    match apply(item, data, mat, omens, &mut || 0.5) {
        ApplyResult::Ok { .. } => None,
        ApplyResult::Err(erro) => Some(erro),
    }
}

/// Usa o material no item, com os presságios ativos. Devolve uma cópia nova; o original não muda.
///
/// Valem só os presságios deste material ([`omens_for`]); os de outra moeda são ignorados (no jogo, ficam
/// ativos esperando a moeda deles). Os efeitos se somam (Greater + Dextral Exaltation = dois sufixos), e uma
/// combinação inválida ([`Omen::conflicts_with`]) recusa o uso.
pub fn apply(
    src: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    rnd: &mut dyn FnMut() -> f64,
) -> ApplyResult {
    apply_on(src, data, mat, omens, None, rnd)
}

/// Como [`apply`], com o modificador que o jogador escolheu (`target`, o identificador dele) para o material que pede
/// a escolha: o Bloodvial e as moedas de Forgemark. Sem alvo, eles sorteiam entre os modificadores que podem trocar ou
/// marcar, cada um com a mesma chance: é o que as chances e o [`why_not`] usam. Os outros materiais ignoram o alvo.
///
/// Com marca de Forgemark à espera da reforja, só servem mais moedas de Forgemark e as runas: não se sabe o que as
/// outras moedas fazem com o item marcado.
pub fn apply_on(
    src: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    target: Option<u64>,
    rnd: &mut dyn FnMut() -> f64,
) -> ApplyResult {
    let omens = omens_for(omens, mat);
    let omens = omens.as_slice();
    let invalida = omens
        .iter()
        .enumerate()
        .any(|(posicao, um)| omens[posicao + 1..].iter().any(|outro| um.conflicts_with(outro)));
    if invalida {
        return fail("craft.err.omenCombo");
    }
    if src.corrupted {
        return fail("craft.err.corrupted");
    }
    if has_forgemarks(src) && !matches!(mat.action, Action::Forgemark | Action::Socket) {
        return fail("craft.err.forgemarkPending");
    }
    // Moeda com nível mínimo (Greater/Perfect) não serve em item de nível abaixo dele (PoE2DB, Minimum Modifier
    // Level). O osso Ancient fica de fora: o piso dele vale para as opções da revelação, e o PoE2DB não diz se ele
    // também recusa item de nível baixo.
    if mat.action != Action::Desecrate && mat.min_lvl > src.ilvl {
        return fail_n("craft.err.ilvlLow", mat.min_lvl);
    }
    let mut item = src.clone();
    let mut added: Vec<CraftMod> = Vec::new();
    let mut removed: Vec<CraftMod> = Vec::new();
    let min = mat.min_lvl;
    let side = side_of(omens);
    let tem = |efeito: Effect| has_effect(omens, efeito);
    let lorde = omens.iter().find_map(|pressagio| pressagio.effect.lord_name());

    match mat.action {
        Action::Transmute => {
            if src.rarity != Rarity::Normal {
                return fail("craft.err.needNormal");
            }
            item.rarity = Rarity::Magic;
            let Some(modificador) = add_random(&mut item, data, rnd, min, None, None) else {
                return fail("craft.err.noPool");
            };
            added.push(modificador);
        }
        Action::Augment => {
            if src.rarity != Rarity::Magic {
                return fail("craft.err.needMagic");
            }
            if item.mods.len() >= 2 {
                return fail("craft.err.full");
            }
            let Some(modificador) = add_random(&mut item, data, rnd, min, None, None) else {
                return fail("craft.err.noPool");
            };
            added.push(modificador);
        }
        Action::Regal => {
            if src.rarity != Rarity::Magic {
                return fail("craft.err.needMagic");
            }
            item.rarity = Rarity::Rare;
            let Some(modificador) = add_random(&mut item, data, rnd, min, None, None) else {
                return fail("craft.err.noPool");
            };
            added.push(modificador);
        }
        Action::Alchemy => {
            // "Upgrades a Normal or Magic item to a Rare item with 4 random modifiers [...] Current modifiers are not
            // retained" (PoE2DB, Orb of Alchemy, lido em 22/12/2026). Até esse dia a bancada só aceitava o item
            // normal. O fraturado do mágico (o que a reforja de um Forgemark deixa) fica e conta entre os quatro: não
            // conferido no jogo.
            if src.rarity == Rarity::Rare {
                return fail("craft.err.needNormalOrMagic");
            }
            let (ficam, saem): (Vec<CraftMod>, Vec<CraftMod>) =
                std::mem::take(&mut item.mods).into_iter().partition(|modificador| modificador.fractured);
            item.mods = ficam;
            removed.extend(saem);
            item.rarity = Rarity::Rare;
            // Com presságio de lado: 3 do lado escolhido (ou quantos a base deixar: [`side_cap`]) e o resto do outro.
            let teto = side.map(|lado| (lado, side_cap(&item.base, lado, Rarity::Rare).min(3)));
            let quantos = mods_cap(&item.base, Rarity::Rare).min(4);
            while item.mods.len() < quantos {
                let so = teto.map(|(lado, teto)| if count(&item, lado) < teto { lado } else { lado.other() });
                let Some(modificador) = add_random(&mut item, data, rnd, min, so, None) else {
                    return fail("craft.err.noPool");
                };
                added.push(modificador);
            }
        }
        Action::Exalt => {
            if src.rarity != Rarity::Rare {
                return fail("craft.err.needRare");
            }
            // Greater: dois modificadores; o lado (Sinistral/Dextral) e o Homogenising valem para os dois.
            let quantos = if tem(Effect::Greater) { 2 } else { 1 };
            // As etiquetas do item antes da moeda: com o Greater, cada um dos dois divide etiqueta com o que já estava
            // lá, independente do outro, e a moeda falha se não couberem os dois (poe2wiki, Omen of Homogenising
            // Exaltation; o Craft of Exile também tira as etiquetas antes de sortear).
            let etiquetas: Option<HashSet<String>> = tem(Effect::Homogenising)
                .then(|| src.mods.iter().flat_map(|modificador| modificador.row.tags.iter().cloned()).collect());
            if item.mods.len() + quantos > item_caps(&item, Rarity::Rare).iter().sum() {
                return fail("craft.err.full");
            }
            for _ in 0..quantos {
                if let Some(lado) = side {
                    if !slot_open(&item, lado, item.rarity) {
                        return fail(if lado == Side::Prefix {
                            "craft.err.noPrefix"
                        } else {
                            "craft.err.noSuffix"
                        });
                    }
                }
                let Some(modificador) = add_random(
                    &mut item,
                    data,
                    rnd,
                    min,
                    side,
                    etiquetas.as_ref(),
                ) else {
                    return fail("craft.err.noPool");
                };
                added.push(modificador);
            }
        }
        Action::Chaos => {
            if src.rarity != Rarity::Rare {
                return fail("craft.err.needRare");
            }
            // Whittling com Sinistral/Dextral Erasure: o de nível mais baixo daquele lado.
            let Some(saiu) = remove_one(&mut item, rnd, side, tem(Effect::Whittling), false) else {
                return fail(if side.is_some() {
                    "craft.err.noSideMods"
                } else {
                    "craft.err.noRemovable"
                });
            };
            removed.push(saiu);
            let Some(modificador) = add_random(&mut item, data, rnd, min, None, None) else {
                return fail("craft.err.noPool");
            };
            added.push(modificador);
        }
        Action::Annul => {
            if src.rarity == Rarity::Normal {
                return fail("craft.err.needMagicOrRare");
            }
            // Greater: dois; Sinistral/Dextral: só daquele lado; Light: só profanados. Somados, valem juntos
            // (Greater + Sinistral = dois prefixos, como no poe2wiki; com o Light, não conferido).
            let quantos = if tem(Effect::Greater) { 2 } else { 1 };
            let luz = tem(Effect::Light);
            for _ in 0..quantos {
                let Some(saiu) = remove_one(&mut item, rnd, side, false, luz) else {
                    return fail(if luz {
                        "craft.err.noDesecrated"
                    } else if side.is_some() {
                        "craft.err.noSideMods"
                    } else {
                        "craft.err.noRemovable"
                    });
                };
                removed.push(saiu);
            }
            if item.rarity == Rarity::Magic && item.mods.is_empty() {
                item.rarity = Rarity::Normal;
            }
        }
        Action::Divine => {
            if item.mods.is_empty() {
                return fail("craft.err.noMods");
            }
            for modificador in &mut item.mods {
                modificador.vals = roll_values(&modificador.row, rnd);
            }
            return ApplyResult::Ok {
                item,
                added,
                removed,
                rerolled: true,
            };
        }
        Action::Fracture => {
            let candidatos = fracturable(src);
            if src.rarity != Rarity::Rare || candidatos.len() < 4 {
                return fail("craft.err.fractureNeed4");
            }
            if src.mods.iter().any(|modificador| modificador.fractured) {
                return fail("craft.err.alreadyFractured");
            }
            let escolhido = candidatos[(rnd() * candidatos.len() as f64).floor() as usize];
            item.mods[escolhido].fractured = true;
            return ApplyResult::Ok {
                item,
                added,
                removed,
                rerolled: false,
            };
        }
        Action::Desecrate => {
            if src.rarity != Rarity::Rare {
                return fail("craft.err.needRare");
            }
            if let Some(maximo) = mat.max_ilvl {
                if src.ilvl > maximo {
                    return fail_n("craft.err.maxIlvl", maximo);
                }
            }
            if lorde.is_some() && !["weapon", "jewellery"].contains(&data.group.as_str())
            {
                return fail("craft.err.omenLord");
            }
            if tem(Effect::Putrefaction) {
                // Troca tudo por não revelados, até o limite de cada lado (6 na base comum), e corrompe o item.
                item.mods.clear();
                let limites = side_caps(&item.base, Rarity::Rare);
                for volta in 0..limites[0].max(limites[1]) {
                    for (lado, gen) in [Side::Prefix, Side::Suffix].into_iter().enumerate() {
                        if volta < limites[lado] {
                            added.push(unrevealed(&mut item, gen, min));
                        }
                    }
                }
                item.corrupted = true;
                return ApplyResult::Ok {
                    item,
                    added,
                    removed,
                    rerolled: false,
                };
            }
            if src
                .mods
                .iter()
                .any(|modificador| modificador.src == ModSource::Desecrated)
            {
                return fail("craft.err.hasDesecrated");
            }
            let gen = match desecrate_slot(src, side) {
                DesecrateSlot::Open(abertos) => abertos[(rnd() * abertos.len() as f64).floor() as usize],
                // O profanado toma o lugar de um modificador: a marca do lorde, ou um ao acaso no item cheio.
                DesecrateSlot::Replace(candidatos) => {
                    let escolhido = candidatos[(rnd() * candidatos.len() as f64).floor() as usize];
                    let saiu = item.mods.remove(escolhido);
                    let lado = saiu.row.gen;
                    removed.push(saiu);
                    lado
                }
                DesecrateSlot::None(motivo) => return fail(motivo),
            };
            let mut novo = unrevealed(&mut item, gen, min);
            // Necromancy com presságio de lorde: o lado de um e o lorde do outro.
            if let Some(lorde) = lorde {
                novo.lord = Some(lorde.to_string());
            }
            if mat.altered {
                novo.altered = true;
            }
            if let Some(ultimo) = item.mods.last_mut() {
                ultimo.lord = novo.lord.clone();
                ultimo.altered = novo.altered;
            }
            added.push(novo);
        }
        Action::Flux => {
            if src.rarity == Rarity::Normal {
                return fail("craft.err.needMagicOrRare");
            }
            let Some(fluxo) = &mat.flux else {
                return fail("craft.err.noPool");
            };
            let destinos = rows_of_family(data, &fluxo.to);
            let alvos: Vec<usize> = item
                .mods
                .iter()
                .enumerate()
                .filter(|(_, modificador)| {
                    fluxo.from.contains(&modificador.row.fam) && !modificador.fractured
                })
                .map(|(posicao, _)| posicao)
                .collect();
            if alvos.is_empty() || destinos.is_empty() {
                return fail("craft.err.noResist");
            }
            // Desde a 1.0 do jogo troca **uma**, ao acaso (PoE2DB: "Transforms a random Cold or Lightning Resistance
            // modifier on an item to an equivalent Fire Resistance modifier"), e as notas da 1.0.0 dizem que o flux não
            // cria mais dois modificadores do mesmo tipo: com a resistência de destino já no item, ele não serve. Até
            // a 0.5 trocava todas, e o item podia sair com duas iguais. Não conferido dentro do jogo.
            if item.mods.iter().any(|modificador| modificador.row.fam == fluxo.to) {
                return fail("craft.err.fluxHasTarget");
            }
            let posicao = alvos[((rnd() * alvos.len() as f64).floor() as usize).min(alvos.len() - 1)];
            let antigo = item.mods[posicao].clone();
            // Mesmo tier da família de origem; o valor mantém a posição dentro da faixa.
            let origem = rows_of_family(data, &antigo.row.fam);
            let indice = origem
                .iter()
                .position(|linha| linha.id == antigo.row.id)
                .unwrap_or(0);
            let destino = destinos[indice.min(destinos.len() - 1)];
            let fracao = match ranges_of(&antigo.row.en).first() {
                Some((baixo, alto)) if *alto > *baixo => {
                    (antigo.vals.first().copied().unwrap_or(*baixo) - baixo) / (alto - baixo)
                }
                _ => 0.5,
            };
            let vals = match ranges_of(&destino.en).first() {
                Some((baixo, alto)) => vec![js_round(baixo + fracao * (alto - baixo))],
                None => Vec::new(),
            };
            let novo = CraftMod {
                uid: new_uid(),
                row: destino.clone(),
                vals,
                src: antigo.src,
                fractured: false,
                unrevealed: false,
                altered: false,
                lord: None,
                min_lvl: 0,
                forgemark: None,
            };
            item.mods[posicao] = novo.clone();
            removed.push(antigo);
            added.push(novo);
        }
        Action::Socket => {
            if src.sockets == 0 {
                return fail("craft.err.noSockets");
            }
            if src.socketed.len() >= src.sockets as usize {
                return fail("craft.err.socketsFull");
            }
            let Some(soquete) = &mat.socket else {
                return fail("craft.err.noPool");
            };
            item.socketed.push(soquete.clone());
            return ApplyResult::Ok {
                item,
                added,
                removed,
                rerolled: false,
            };
        }
        Action::Essence => {
            let linhas = guaranteed_rows(src, mat);
            let sorteada = if linhas.len() > 1 { (rnd() * linhas.len() as f64).floor() as usize } else { 0 };
            let Some(row) = linhas.get(sorteada.min(linhas.len().saturating_sub(1))).copied() else {
                return fail("craft.err.noPool");
            };
            // Perfect, corrompida, alloy e emoção tiram um modificador em vez de subir a raridade.
            let perfect = swaps(mat, row);
            if perfect {
                if src.rarity != Rarity::Rare {
                    return fail("craft.err.needRare");
                }
            } else if src.rarity != Rarity::Magic {
                return fail("craft.err.needMagic");
            }
            // Desde o patch 0.5, um modificador de criação por item, e essência, Perfect e alloy disputam a mesma vaga
            // (as notas do patch, citadas no fórum oficial); a emoção também põe um "Crafted modifier". Não conferido no
            // jogo se ele recusa a moeda ou troca o modificador de criação antigo: a bancada recusa.
            if src
                .mods
                .iter()
                .any(|modificador| modificador.src == ModSource::Essence)
            {
                return fail("craft.err.hasCrafted");
            }
            if item
                .mods
                .iter()
                .any(|modificador| modificador.row.fam == row.fam)
            {
                return fail("craft.err.sameFamily");
            }
            if row.lvl > item.ilvl {
                return fail_n("craft.err.ilvlLow", row.lvl);
            }
            if perfect {
                // Com o Omen of Sinistral ou Dextral Crystallisation, a remoção sai só do lado dele (o texto do jogo no
                // PoE2DB; as notas da 1.0 dizem que vale também com Alloys). Sem presságio, se o lado do modificador
                // garantido está cheio, a remoção sai desse lado. Com o presságio do outro lado e o lado do garantido
                // cheio, a essência não cabe: a bancada recusa (não conferido no jogo).
                let de = side.or_else(|| (!slot_open(&item, row.gen, item.rarity)).then_some(row.gen));
                let Some(saiu) = remove_one(&mut item, rnd, de, false, false) else {
                    return fail(if side.is_some() { "craft.err.noSideMods" } else { "craft.err.noRemovable" });
                };
                removed.push(saiu);
            } else {
                item.rarity = Rarity::Rare;
            }
            if !slot_open(&item, row.gen, item.rarity) {
                return fail(if row.gen == Side::Prefix {
                    "craft.err.noPrefix"
                } else {
                    "craft.err.noSuffix"
                });
            }
            let mut modificador = make_mod(row, rnd, ModSource::Essence);
            modificador.fractured = enters_fractured(row);
            item.mods.push(modificador.clone());
            added.push(modificador);
        }
        Action::Bloodmark => {
            let Some(dono) = mat.vial else {
                return fail("craft.err.noPool");
            };
            // No jogo são dois passos: o Bloodvial põe o Bloodmark no lugar de um sufixo que o jogador escolhe, e a
            // reforja do item troca o Bloodmark por um modificador exclusivo ("Bloodforged"). A bancada faz os dois de
            // uma vez, porque não se sabe o que as outras moedas fazem com o Bloodmark antes da reforja.
            //
            // O PoE2DB diz que os Bloodmarks se comportam como os Forgemarks, que viram modificadores fraturados e não
            // entram em item que já tem um fraturado, e que o item só pode ter um Bloodmark. O site de trade lista os
            // modificadores de Bloodmark entre os fraturados. Por isso o modificador novo entra fraturado, e o item
            // com um fraturado recusa o Bloodvial. Não conferido dentro do jogo.
            if src.mods.iter().any(|modificador| modificador.fractured) {
                return fail("craft.err.alreadyFractured");
            }
            let alvos = bloodmark_targets(src);
            if alvos.is_empty() {
                return fail("craft.err.bloodmarkNoSuffix");
            }
            let posicao = match target {
                Some(uid) => {
                    let Some(posicao) = alvos.iter().copied().find(|&posicao| src.mods[posicao].uid == uid) else {
                        return fail("craft.err.bloodmarkPick");
                    };
                    posicao
                }
                None => alvos[((rnd() * alvos.len() as f64).floor() as usize).min(alvos.len() - 1)],
            };
            let antigo = item.mods.remove(posicao);
            // Cada Bloodmark que cabe sai com a mesma chance: o PoE2DB não traz o peso deles.
            let pool = bloodforged_pool(&item, data, dono);
            let Some(linha) = pick_weighted(&pool, rnd) else {
                return fail("craft.err.noPool");
            };
            let mut novo = make_mod(linha, rnd, ModSource::Bloodforged);
            novo.fractured = true;
            item.mods.insert(posicao, novo.clone());
            removed.push(antigo);
            added.push(novo);
        }
        Action::Forgemark => {
            let (Some(marca), Some(lugar)) = (mat.mark, mark_fit(data)) else {
                return fail("craft.err.noPool");
            };
            // "You cannot Forgemark an item that already has a Fractured Modifier" (PoE2DB). A de subir tier é um tipo
            // de Forgemark, e a regra vale para ela também.
            if src.mods.iter().any(|modificador| modificador.fractured) {
                return fail("craft.err.alreadyFractured");
            }
            if let Some(max) = mat.max_ilvl.filter(|&max| src.ilvl > max) {
                return fail_n("craft.err.maxIlvl", max);
            }
            let alvos = forgemark_targets(src, data, marca);
            if alvos.is_empty() {
                return fail(match marca {
                    Forgemark::Upgrading => "craft.err.forgemarkNoUpgrade",
                    _ if src.mods.is_empty() => "craft.err.noMods",
                    _ => "craft.err.forgemarkNoTarget",
                });
            }
            let posicao = match target {
                Some(uid) => {
                    let Some(posicao) = alvos.iter().copied().find(|&posicao| src.mods[posicao].uid == uid) else {
                        return fail(if marca == Forgemark::Upgrading { "craft.err.forgemarkUpgradePick" } else { "craft.err.forgemarkPick" });
                    };
                    posicao
                }
                None => alvos[((rnd() * alvos.len() as f64).floor() as usize).min(alvos.len() - 1)],
            };
            if marca == Forgemark::Upgrading {
                // A marca de subir tier fica no próprio modificador ("Apply an Upgrading Forgemark to a modifier").
                item.mods[posicao].forgemark = Some(marca);
            } else {
                // As outras tomam o lugar dele ("Applies a Forgemark in place of a modifier of your choice").
                let antigo = item.mods.remove(posicao);
                let vaga = mark_slot(antigo.row.gen, marca, lugar);
                item.mods.insert(posicao, vaga.clone());
                removed.push(antigo);
                added.push(vaga);
            }
        }
    }
    ApplyResult::Ok {
        item,
        added,
        removed,
        rerolled: false,
    }
}

/// As linhas de sufixo de uma família, do nível mais alto para o mais baixo.
fn rows_of_family<'d>(data: &'d CraftClassData, fam: &str) -> Vec<&'d CraftRow> {
    let mut linhas: Vec<&CraftRow> = data
        .mods
        .iter()
        .filter(|linha| linha.fam == fam && linha.gen == Side::Suffix)
        .collect();
    linhas.sort_by_key(|linha| std::cmp::Reverse(linha.lvl));
    linhas
}

/// O primeiro profanado por revelar.
pub fn first_unrevealed(item: &CraftItem) -> Option<&CraftMod> {
    item.mods.iter().find(|modificador| modificador.unrevealed)
}

/// As linhas que a revelação de um profanado do lado `side` pode oferecer neste item (sem o não revelado): as comuns
/// da classe, pelo nível do item e acima do piso do osso (`min_lvl`), e os exclusivos da profanação, de famílias que o
/// item ainda não tem. Com presságio de lorde (`lord`), os exclusivos dos outros dois ficam de fora; com `altered` (o
/// Altered Collarbone), entram os Otherworldly. É a pool de [`reveal_options`]; o planejador a usa para a chance.
///
/// O piso do osso (Ancient = 40) corta a linha abaixo dele, sem a exceção do nível mínimo das moedas
/// ([`eligible_rows`]): o PoE2DB não diz se ela vale para a revelação.
pub fn reveal_pool<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    side: Side,
    min_lvl: u32,
    lord: Option<&str>,
    altered: bool,
) -> Vec<&'d CraftRow> {
    let mut comuns = eligible_rows(item, data, PoolOpts { min_lvl: 0, side: Some(side), rarity: None });
    comuns.retain(|linha| linha.lvl >= min_lvl);
    let familias: HashSet<&str> = item.mods.iter().map(|modificador| modificador.row.fam.as_str()).collect();
    let outros: Vec<&CraftRow> = if altered {
        data.sources.iter().filter(|fonte| fonte.id == "otherworldly").flat_map(|fonte| fonte.rows.iter()).collect()
    } else {
        Vec::new()
    };
    let exclusivos = data.desecrated.iter().chain(outros).filter(|linha| {
        linha.gen == side && linha.lvl <= item.ilvl && linha.lvl >= min_lvl && !familias.contains(linha.fam.as_str())
    });
    // Com presságio de lorde, os exclusivos dos outros dois lordes ficam de fora.
    comuns
        .into_iter()
        .chain(exclusivos)
        .filter(|linha| {
            let dele = linha.lord.as_deref().filter(|dele| !dele.is_empty());
            lord.is_none() || dele.is_none() || dele == lord
        })
        .collect()
}

/// A chance de a revelação oferecer, entre as três opções, pelo menos uma linha que `accepts` aceita; com `again`, a
/// de isso acontecer em duas rodadas (a segunda é a do Omen of Abyssal Echoes). **Aproximação**, como a própria
/// revelação da bancada: cada opção sai com a mesma chance entre as linhas da `pool` ([`reveal_pool`]), e as três são
/// contadas como sorteios independentes.
pub fn reveal_chance(pool: &[&CraftRow], accepts: &dyn Fn(&CraftRow) -> bool, again: bool) -> f64 {
    if pool.is_empty() {
        return 0.0;
    }
    let boas = pool.iter().filter(|linha| accepts(linha)).count() as f64;
    let uma = 1.0 - (1.0 - boas / pool.len() as f64).powi(3);
    if again { 1.0 - (1.0 - uma).powi(2) } else { uma }
}

/// As até 3 opções da revelação, do lado do não revelado e de famílias que o item ainda não tem.
///
/// Como no jogo, saem dos modificadores **comuns** da classe (os mesmos de um Exalted, pelo nível do item
/// e acima do piso do osso) e dos **exclusivos** da profanação (Amanamu, Kurgal, Ulaman; só em item de
/// nível 65 ou mais). Com o Altered Collarbone entram também os Otherworldly. Sem os comuns, item abaixo do
/// 65 e prefixo de armadura (que não tem exclusivo de prefixo) abriam a revelação vazia.
///
/// Com presságio de lorde (Blackblooded, Liege, Sovereign), pelo menos uma opção é desse lorde quando ele tem
/// modificador possível, e os modificadores **dos outros dois lordes não saem** (poe2wiki, Omen of the Liege e os
/// outros dois: "will also block Ulaman and Kurgal modifiers from rolling"). As outras opções vêm do resto da pool,
/// o que inclui mais modificadores do mesmo lorde (o wiki diz que pode haver mais de um exclusivo; o Craft of Exile
/// também garante só a primeira). Sem modificador do lorde possível, só saem os comuns.
pub fn reveal_options<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    rnd: &mut dyn FnMut() -> f64,
) -> Vec<&'d CraftRow> {
    let Some(posicao) = item.mods.iter().position(|modificador| modificador.unrevealed) else {
        return Vec::new();
    };
    // Sem o não revelado, a vaga dele fica livre para as opções comuns.
    let mut resto = item.clone();
    let nao_revelado = resto.mods.remove(posicao);
    let lorde = nao_revelado.lord.as_deref().filter(|lorde| !lorde.is_empty());
    let pool = reveal_pool(&resto, data, nao_revelado.row.gen, nao_revelado.min_lvl, lorde, nao_revelado.altered);

    let mut out: Vec<&CraftRow> = Vec::new();
    let mut pegar = |de: &[&'d CraftRow], out: &mut Vec<&'d CraftRow>| {
        let sobrando: Vec<&CraftRow> = de
            .iter()
            .filter(|linha| !out.iter().any(|escolhida| escolhida.fam == linha.fam))
            .copied()
            .collect();
        if !sobrando.is_empty() {
            let posicao = (rnd() * sobrando.len() as f64).floor() as usize;
            out.push(sobrando[posicao.min(sobrando.len() - 1)]);
        }
    };

    if let Some(lorde) = lorde {
        let do_lorde: Vec<&CraftRow> = pool
            .iter()
            .filter(|linha| linha.lord.as_deref() == Some(lorde))
            .copied()
            .collect();
        pegar(&do_lorde, &mut out);
    }
    let quantas_familias = pool
        .iter()
        .map(|linha| linha.fam.as_str())
        .collect::<HashSet<_>>()
        .len();
    while out.len() < 3 && out.len() < quantas_familias {
        let antes = out.len();
        pegar(&pool, &mut out);
        if out.len() == antes {
            break;
        }
    }
    out
}

/// Revela: troca o não revelado pela opção escolhida, com valores rolados na hora.
///
/// `None` quando a opção não cabe mais: outro lado, ou uma família que o item já tem. A opção pode ter ficado velha
/// (até 08/12/2026, um material usado com a revelação aberta podia trazer a família de uma das opções, e o item
/// ficava com dois modificadores da mesma família).
pub fn reveal(
    src: &CraftItem,
    row: &CraftRow,
    rnd: &mut dyn FnMut() -> f64,
) -> Option<(CraftItem, CraftMod)> {
    let mut item = src.clone();
    let posicao = item
        .mods
        .iter()
        .position(|modificador| modificador.unrevealed)?;
    let repetida = item
        .mods
        .iter()
        .enumerate()
        .any(|(outra, modificador)| outra != posicao && modificador.row.fam == row.fam);
    if item.mods[posicao].row.gen != row.gen || repetida {
        return None;
    }
    let modificador = CraftMod {
        uid: new_uid(),
        row: row.clone(),
        vals: roll_values(row, rnd),
        src: ModSource::Desecrated,
        fractured: false,
        unrevealed: false,
        altered: false,
        lord: None,
        min_lvl: 0,
        forgemark: None,
    };
    item.mods[posicao] = modificador.clone();
    Some((item, modificador))
}

/// Famílias que também podem vir por essência ou profanação (para as etiquetas da pool).
pub fn origin_families(data: &CraftClassData) -> (HashSet<String>, HashSet<String>) {
    let chave = |linha: &CraftRow| format!("{}|{}", linha.fam, linha.gen.code());
    let essencia = data
        .essences
        .iter()
        .filter(|linha| !linha.alloy)
        .map(chave)
        .collect();
    let profanado = data.desecrated.iter().map(chave).collect();
    (essencia, profanado)
}

// ─────────────────────── chances (painel da pool) ───────────────────────

/// Uma família na lista de chances.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolGroup {
    /// O tipo do modificador ([`mod_type`]): é por ele que a pool agrupa, a busca procura e a estrela marca.
    pub key: String,
    /// A família, que decide o que fica junto no item.
    pub fam: String,
    pub gen: Side,
    /// As linhas do tipo, do nível mais alto para o mais baixo, com a chance de cada uma.
    pub rows: Vec<(CraftRow, f64)>,
    /// Chance do tipo (soma dos tiers elegíveis), de 0 a 1.
    pub chance: f64,
    /// Este tipo já está no item. Os outros tipos da mesma família ficam com chance 0.
    pub on_item: bool,
    /// Peso total do tipo, elegível ou não.
    pub total: f64,
}

/// Chances de cada tipo de modificador ([`mod_type`]) para a próxima adição. Sem vaga, a chance é 0 e a lista só
/// mostra o que existe na pool.
pub fn pool_groups(
    item: &CraftItem,
    data: &CraftClassData,
    opts: PoolOpts,
) -> (Vec<PoolGroup>, f64) {
    let elegiveis = eligible_rows(item, data, opts);
    let total: f64 = elegiveis.iter().map(|linha| linha.w).sum();
    let chances: HashMap<&str, f64> = if total > 0.0 {
        elegiveis.iter().map(|linha| (linha.id.as_str(), linha.w / total)).collect()
    } else {
        HashMap::new()
    };
    pool_groups_with(item, data, &chances)
}

/// Como [`pool_groups`], com a chance de cada linha já contada (pelo id; o id é único nas linhas da classe). Serve
/// quando a chance não é só o peso sobre o peso da pool: o Chaos tira um antes de pôr ([`crate::craft::odds`]). O total
/// devolvido é o peso das linhas que podem sair.
pub fn pool_groups_with(
    item: &CraftItem,
    data: &CraftClassData,
    chances: &HashMap<&str, f64>,
) -> (Vec<PoolGroup>, f64) {
    let total: f64 = data
        .mods
        .iter()
        .filter(|linha| linha.w > 0.0 && chances.get(linha.id.as_str()).is_some_and(|chance| *chance > 0.0))
        .map(|linha| linha.w)
        .sum();
    let no_item: HashSet<Cow<'_, str>> = item
        .mods
        .iter()
        .map(|modificador| mod_type(&modificador.row))
        .collect();

    // Mantém a ordem de aparecimento, como o `Map` do app em Electron.
    let mut ordem: Vec<String> = Vec::new();
    let mut por_chave: HashMap<String, PoolGroup> = HashMap::new();
    for linha in &data.mods {
        if linha.w <= 0.0 {
            continue;
        }
        let chave = mod_type(linha).into_owned();
        let grupo = por_chave.entry(chave.clone()).or_insert_with(|| {
            ordem.push(chave.clone());
            PoolGroup {
                on_item: no_item.contains(chave.as_str()),
                key: chave,
                fam: linha.fam.clone(),
                gen: linha.gen,
                rows: Vec::new(),
                chance: 0.0,
                total: 0.0,
            }
        });
        let chance = chances.get(linha.id.as_str()).copied().unwrap_or(0.0);
        grupo.rows.push((linha.clone(), chance));
        grupo.chance += chance;
        grupo.total += linha.w;
    }

    let mut grupos: Vec<PoolGroup> = ordem
        .into_iter()
        .filter_map(|chave| por_chave.remove(&chave))
        .collect();
    for grupo in &mut grupos {
        grupo.rows.sort_by_key(|(linha, _)| std::cmp::Reverse(linha.lvl));
    }
    grupos.sort_by(|a, b| {
        a.gen
            .code()
            .cmp(&b.gen.code())
            .then(
                b.chance
                    .partial_cmp(&a.chance)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(
                b.total
                    .partial_cmp(&a.total)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
    });
    (grupos, total)
}

// ─────────────────────────── dados embutidos ───────────────────────────

const INDEX: &str = include_str!("../../../../assets/data/craft/index.json");

/// Os arquivos de classe, um por página do poe2db.
const CLASSES: &[(&str, &str)] = &[
    ("Amulets", include_str!("../../../../assets/data/craft/Amulets.json")),
    ("Belts", include_str!("../../../../assets/data/craft/Belts.json")),
    ("Body_Armours_dex", include_str!("../../../../assets/data/craft/Body_Armours_dex.json")),
    ("Body_Armours_dex_int", include_str!("../../../../assets/data/craft/Body_Armours_dex_int.json")),
    ("Body_Armours_int", include_str!("../../../../assets/data/craft/Body_Armours_int.json")),
    ("Body_Armours_str", include_str!("../../../../assets/data/craft/Body_Armours_str.json")),
    ("Body_Armours_str_dex", include_str!("../../../../assets/data/craft/Body_Armours_str_dex.json")),
    ("Body_Armours_str_int", include_str!("../../../../assets/data/craft/Body_Armours_str_int.json")),
    ("Boots_dex", include_str!("../../../../assets/data/craft/Boots_dex.json")),
    ("Boots_dex_int", include_str!("../../../../assets/data/craft/Boots_dex_int.json")),
    ("Boots_int", include_str!("../../../../assets/data/craft/Boots_int.json")),
    ("Boots_str", include_str!("../../../../assets/data/craft/Boots_str.json")),
    ("Boots_str_dex", include_str!("../../../../assets/data/craft/Boots_str_dex.json")),
    ("Boots_str_int", include_str!("../../../../assets/data/craft/Boots_str_int.json")),
    ("Bows", include_str!("../../../../assets/data/craft/Bows.json")),
    ("Bucklers", include_str!("../../../../assets/data/craft/Bucklers.json")),
    ("Crest_Shields", include_str!("../../../../assets/data/craft/Crest_Shields.json")),
    ("Crossbows", include_str!("../../../../assets/data/craft/Crossbows.json")),
    ("Daggers", include_str!("../../../../assets/data/craft/Daggers.json")),
    ("Diamond", include_str!("../../../../assets/data/craft/Diamond.json")),
    ("Emerald", include_str!("../../../../assets/data/craft/Emerald.json")),
    ("Foci", include_str!("../../../../assets/data/craft/Foci.json")),
    ("Gloves_dex", include_str!("../../../../assets/data/craft/Gloves_dex.json")),
    ("Gloves_dex_int", include_str!("../../../../assets/data/craft/Gloves_dex_int.json")),
    ("Gloves_int", include_str!("../../../../assets/data/craft/Gloves_int.json")),
    ("Gloves_str", include_str!("../../../../assets/data/craft/Gloves_str.json")),
    ("Gloves_str_dex", include_str!("../../../../assets/data/craft/Gloves_str_dex.json")),
    ("Gloves_str_int", include_str!("../../../../assets/data/craft/Gloves_str_int.json")),
    ("Helmets_dex", include_str!("../../../../assets/data/craft/Helmets_dex.json")),
    ("Helmets_dex_int", include_str!("../../../../assets/data/craft/Helmets_dex_int.json")),
    ("Helmets_int", include_str!("../../../../assets/data/craft/Helmets_int.json")),
    ("Helmets_str", include_str!("../../../../assets/data/craft/Helmets_str.json")),
    ("Helmets_str_dex", include_str!("../../../../assets/data/craft/Helmets_str_dex.json")),
    ("Helmets_str_int", include_str!("../../../../assets/data/craft/Helmets_str_int.json")),
    ("One_Hand_Maces", include_str!("../../../../assets/data/craft/One_Hand_Maces.json")),
    ("One_Hand_Swords", include_str!("../../../../assets/data/craft/One_Hand_Swords.json")),
    ("Quarterstaves", include_str!("../../../../assets/data/craft/Quarterstaves.json")),
    ("Quivers", include_str!("../../../../assets/data/craft/Quivers.json")),
    ("Rings", include_str!("../../../../assets/data/craft/Rings.json")),
    ("Ruby", include_str!("../../../../assets/data/craft/Ruby.json")),
    ("Sapphire", include_str!("../../../../assets/data/craft/Sapphire.json")),
    ("Sceptres", include_str!("../../../../assets/data/craft/Sceptres.json")),
    ("Spears", include_str!("../../../../assets/data/craft/Spears.json")),
    ("Staves", include_str!("../../../../assets/data/craft/Staves.json")),
    ("Talismans", include_str!("../../../../assets/data/craft/Talismans.json")),
    ("Targes", include_str!("../../../../assets/data/craft/Targes.json")),
    ("Time-Lost_Diamond", include_str!("../../../../assets/data/craft/Time-Lost_Diamond.json")),
    ("Time-Lost_Emerald", include_str!("../../../../assets/data/craft/Time-Lost_Emerald.json")),
    ("Time-Lost_Ruby", include_str!("../../../../assets/data/craft/Time-Lost_Ruby.json")),
    ("Time-Lost_Sapphire", include_str!("../../../../assets/data/craft/Time-Lost_Sapphire.json")),
    ("Tower_Shields", include_str!("../../../../assets/data/craft/Tower_Shields.json")),
    ("Traps", include_str!("../../../../assets/data/craft/Traps.json")),
    ("Two_Hand_Maces", include_str!("../../../../assets/data/craft/Two_Hand_Maces.json")),
    ("Two_Hand_Swords", include_str!("../../../../assets/data/craft/Two_Hand_Swords.json")),
    ("Wands", include_str!("../../../../assets/data/craft/Wands.json")),
];

/// O índice das classes de craft.
pub fn index() -> CraftIndex {
    serde_json::from_str(INDEX).unwrap_or_default()
}

/// Os dados de uma classe. `None` quando a classe não existe (ou o arquivo está quebrado).
///
/// O JSON é lido na hora: são 5,6 MB no total (55 classes: 43 desde a expansão de 02/12/2026, as 4 da 1.0 do jogo e os 8
/// jewels), e a tela de craft usa uma classe por vez. Quem chama guarda o resultado.
pub fn class_data(slug: &str) -> Option<CraftClassData> {
    let texto = class_text(slug)?;
    let mut data: CraftClassData = serde_json::from_str(&texto).ok()?;
    // O tipo de cada linha é calculado uma vez aqui: a pool, o tier e as chances (4.000 sorteios) o pedem muito.
    for linha in rows_mut(&mut data) {
        linha.kind = type_of(linha);
    }
    for base in &mut data.bases {
        base.jewel = data.group == JEWEL_GROUP;
    }
    // E o texto do tipo, que compara os tiers.
    let genericos = generic_texts(&data);
    for (linha, generico) in rows_mut(&mut data).zip(genericos) {
        linha.generic = generico;
    }
    Some(data)
}

/// Só nos testes: o [`class_data`] de cada classe, lido uma vez por bateria. Quase todo teste do Craft abre o arco ou o
/// anel, e vários passam pelas 55 classes. Quem precisa mexer nos dados, ou ficar com eles, faz o `clone`.
#[cfg(test)]
pub(crate) fn class_data_once(slug: &str) -> &'static CraftClassData {
    use std::sync::OnceLock;
    static LIDAS: LazyLock<HashMap<&'static str, OnceLock<CraftClassData>>> =
        LazyLock::new(|| class_slugs().into_iter().map(|slug| (slug, OnceLock::new())).collect());
    LIDAS
        .get(slug)
        .unwrap_or_else(|| panic!("{slug} não está na lista das classes"))
        .get_or_init(|| class_data(slug).unwrap_or_else(|| panic!("{slug}.json tem de abrir")))
}

/// O `ㅤ` (U+3164, o "preenchimento" invisível do coreano) que o poe2db põe em alguns textos em português (no começo de
/// uma linha de runa, depois de uma quebra de linha), fora. Na tela ele não aparece, mas o desenho do texto ia buscar uma
/// fonte coreana do sistema só para ele (a Malgun Gothic, no Windows: medido em 10/12/2026).
fn without_filler(texto: &str) -> std::borrow::Cow<'_, str> {
    const FILLER: char = '\u{3164}';
    if texto.contains(FILLER) {
        std::borrow::Cow::Owned(texto.replace(FILLER, ""))
    } else {
        std::borrow::Cow::Borrowed(texto)
    }
}

/// O JSON de uma classe, já sem o preenchimento invisível ([`without_filler`]): para quem só precisa de um pedaço dele (a
/// lista de modificadores da busca de upgrades, [`crate::pob::wanted`]).
pub(crate) fn class_text(slug: &str) -> Option<std::borrow::Cow<'static, str>> {
    let (_, texto) = CLASSES.iter().find(|(nome, _)| *nome == slug)?;
    Some(without_filler(texto))
}

/// A classe de um item pelo nome em inglês: a base (`Attuned Wand`) ou o nome do item mágico, que traz a base no meio (a
/// maior que couber nele). `None` quando nenhuma classe tem a base.
///
/// Os jewels ficam de fora: só a busca das armas usa isto, e `Ruby` ou `Diamond` aparecem no meio do nome de item de
/// outra classe (`Ruby Charm`).
pub(crate) fn slug_of_item(nome: &str) -> Option<&'static str> {
    static BASES: LazyLock<HashMap<&'static str, &'static str>> = LazyLock::new(|| {
        let base = Regex::new(r#"\{"name":"([^"]+)","img":"#).expect("padrão fixo");
        CLASSES
            .iter()
            .filter(|(slug, _)| !is_jewel(slug))
            .flat_map(|(slug, texto)| base.captures_iter(texto).filter_map(|c| c.get(1)).map(|nome| (nome.as_str(), *slug)))
            .collect()
    });
    BASES.get(nome).copied().or_else(|| {
        BASES.iter().filter(|(base, _)| nome.contains(**base)).max_by_key(|(base, _)| base.len()).map(|(_, slug)| *slug)
    })
}

/// Todas as linhas da classe: moeda, essência, profanação, Alloy, emoção e as outras fontes, nesta ordem.
fn rows(data: &CraftClassData) -> impl Iterator<Item = &CraftRow> {
    data.mods
        .iter()
        .chain(&data.essences)
        .chain(&data.desecrated)
        .chain(&data.alloys)
        .chain(&data.emotions)
        .chain(data.sources.iter().flat_map(|fonte| &fonte.rows))
}

/// As mesmas linhas de [`rows`], na mesma ordem, para mudar.
fn rows_mut(data: &mut CraftClassData) -> impl Iterator<Item = &mut CraftRow> {
    data.mods
        .iter_mut()
        .chain(data.essences.iter_mut())
        .chain(data.desecrated.iter_mut())
        .chain(data.alloys.iter_mut())
        .chain(data.emotions.iter_mut())
        .chain(data.sources.iter_mut().flat_map(|fonte| fonte.rows.iter_mut()))
}

/// Os slugs das classes que entram no binário.
pub fn class_slugs() -> Vec<&'static str> {
    CLASSES.iter().map(|(slug, _)| *slug).collect()
}

// ─────────────────────────────── testes ───────────────────────────────
//
// Porte de `scripts/test-craft-engine.mjs`: o mesmo gerador de números (congruência linear com
// semente 12345), os mesmos dados (`Bows.json` e `Rings.json`) e as mesmas conferências. Cada teste
// começa com a semente do zero, então o resultado não depende da ordem em que rodam.

#[cfg(test)]
mod testes {
    use super::*;

    /// O gerador do teste do app em Electron: `seed = (seed * 1664525 + 1013904223) % 2^32`.
    ///
    /// Em JavaScript a conta cabe no `Number` sem perder precisão (o maior produto é 2^52), então o
    /// `u64` daqui dá exatamente a mesma sequência.
    fn lcg() -> impl FnMut() -> f64 {
        let mut semente: u64 = 12345;
        move || {
            semente = (semente * 1_664_525 + 1_013_904_223) % 4_294_967_296;
            semente as f64 / 4_294_967_296.0
        }
    }

    fn arco() -> CraftClassData {
        class_data_once("Bows").clone()
    }

    fn anel() -> CraftClassData {
        class_data_once("Rings").clone()
    }

    /// O arco tem o `ㅤ` do poe2db no texto em português de uma runa; aberto, nenhum texto o traz, e o resto fica igual.
    #[test]
    fn o_preenchimento_invisivel_do_poe2db_sai_dos_textos() {
        let (_, bruto) = CLASSES.iter().find(|(nome, _)| *nome == "Bows").expect("Bows.json");
        assert!(bruto.contains('\u{3164}'), "o arquivo de hoje tem o caractere; se o poe2db parou, o teste perde o sentido");
        let tem = |texto: &str| texto.contains('\u{3164}');
        let data = arco();
        assert!(rows(&data).all(|linha| !tem(&linha.pt) && !tem(&linha.en)));
        assert!(data.sockets.iter().all(|runa| !tem(&runa.pt) && !tem(&runa.name.pt)));
        let runa = data.sockets.iter().find(|runa| runa.pt.starts_with("Velocidade de ataque aumentada em 50%"));
        assert_eq!(runa.map(|r| r.pt.contains("\n")), Some(true), "a quebra de linha continua");
        assert!(matches!(without_filler("sem nada"), std::borrow::Cow::Borrowed(_)));
    }

    /// Um arco novo, nível 82, como o `fresh()` do teste original.
    fn novo_item(data: &CraftClassData) -> CraftItem {
        let base = data
            .bases
            .iter()
            .find(|base| base.name == "Fanatic Bow")
            .or_else(|| data.bases.last())
            .expect("a classe tem base")
            .clone();
        CraftItem {
            slug: data.slug.clone(),
            base,
            ilvl: 82,
            rarity: Rarity::Normal,
            mods: Vec::new(),
            corrupted: false,
            sockets: 2,
            socketed: Vec::new(),
        }
    }

    fn moeda(id: &str) -> &'static Material {
        currency(id).expect("a moeda existe")
    }

    /// Usa o material e devolve o item, exigindo que tenha dado certo.
    fn usar(
        item: &CraftItem,
        data: &CraftClassData,
        mat: &Material,
        pressagios: &[&Omen],
        rnd: &mut dyn FnMut() -> f64,
    ) -> CraftItem {
        match apply(item, data, mat, pressagios, rnd) {
            ApplyResult::Ok { item, .. } => item,
            ApplyResult::Err(erro) => panic!("não devia falhar: {}", erro.key),
        }
    }

    fn do_lado(item: &CraftItem, gen: Side) -> usize {
        item.mods
            .iter()
            .filter(|modificador| modificador.row.gen == gen)
            .count()
    }

    #[test]
    fn os_arquivos_de_craft_abrem() {
        let indice = index();
        // 13 do app em Electron, 30 da expansão de 02/12/2026 (luvas, botas, elmos, broquéis, focos, aljavas e armas), 4
        // da 1.0 do jogo e os 8 jewels de 02/01/2027.
        assert_eq!(indice.classes.len(), 55);
        assert_eq!(class_slugs().len(), 55);
        for classe in &indice.classes {
            let dados = class_data(&classe.slug)
                .unwrap_or_else(|| panic!("{} tem de abrir", classe.slug));
            assert_eq!(dados.slug, classe.slug);
            assert_eq!(dados.bases.len(), classe.bases as usize);
            assert!(!dados.mods.is_empty());
        }
    }

    /// Toda etiqueta dos dados tem nome nos dois idiomas no `index.json` (o importador grava os nomes das páginas).
    #[test]
    fn toda_etiqueta_tem_nome() {
        for classe in index().classes {
            let dados = class_data_once(&classe.slug);
            for row in dados.mods.iter().chain(&dados.essences).chain(&dados.desecrated).chain(&dados.alloys) {
                for tag in &row.tags {
                    let nome = TAG_NAMES.get(tag).unwrap_or_else(|| panic!("{}: a etiqueta {tag} não tem nome", classe.slug));
                    assert!(!nome.en.is_empty() && !nome.pt.is_empty(), "{tag}");
                }
            }
        }
        assert_eq!(tag_name("lightning", ModLang::Pt), "Eletricidade");
        assert_eq!(tag_name("energy_shield", ModLang::En), "Energy Shield");
        assert_eq!(tag_name("nada", ModLang::Pt), "nada");
        let mut linha = CraftRow { tags: vec!["damage".into(), "fire".into(), "attack".into()], ..CraftRow::default() };
        assert_eq!(tags_text(&linha, ModLang::Pt), "Dano · Fogo · Ataque");
        assert_eq!(tags_text(&linha, ModLang::En), "Damage · Fire · Attack");
        assert!(tag_matches(&linha, "fogo") && tag_matches(&linha, "attack"));
        assert!(!tag_matches(&linha, "vida") && !tag_matches(&linha, ""));
        linha.tags.clear();
        assert_eq!(tags_text(&linha, ModLang::Pt), "");
    }

    #[test]
    fn transmutacao_augmentacao_regal_e_exalted() {
        let data = arco();
        let mut rnd = lcg();

        // Transmutação: normal → mágico com 1 mod.
        let magico = usar(&novo_item(&data), &data, moeda("transmute"), &[], &mut rnd);
        assert_eq!(magico.rarity, Rarity::Magic);
        assert_eq!(magico.mods.len(), 1);
        // Não repete em mágico.
        assert_eq!(
            apply(&magico, &data, moeda("transmute"), &[], &mut rnd).key(),
            Some("craft.err.needNormal")
        );

        // Augmentação: o segundo mod é do outro lado.
        let dois = usar(&magico, &data, moeda("augment"), &[], &mut rnd);
        assert_eq!(dois.mods.len(), 2);
        assert_eq!(do_lado(&dois, Side::Prefix), 1);
        assert_eq!(do_lado(&dois, Side::Suffix), 1);

        // Regal: mágico → raro.
        let raro = usar(&dois, &data, moeda("regal"), &[], &mut rnd);
        assert_eq!(raro.rarity, Rarity::Rare);
        assert_eq!(raro.mods.len(), 3);

        // Exalted até 6; depois acusa cheio.
        let mut item = raro;
        for passo in 0..3 {
            let resultado = apply(&item, &data, moeda("exalt"), &[], &mut rnd);
            assert!(resultado.is_ok(), "exalted {passo}");
            item = resultado.item().expect("deu certo").clone();
        }
        assert_eq!(item.mods.len(), 6);
        assert_eq!(
            apply(&item, &data, moeda("exalt"), &[], &mut rnd).key(),
            Some("craft.err.full")
        );
        assert_eq!(do_lado(&item, Side::Prefix), 3);
        assert_eq!(do_lado(&item, Side::Suffix), 3);
        // Uma família por modificador.
        let familias: HashSet<&str> = item
            .mods
            .iter()
            .map(|modificador| modificador.row.fam.as_str())
            .collect();
        assert_eq!(familias.len(), 6);
    }

    #[test]
    fn chaos_annul_divine_e_fratura() {
        let data = arco();
        let mut rnd = lcg();
        let cheio = {
            let mut item = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
            for _ in 0..2 {
                item = usar(&item, &data, moeda("exalt"), &[], &mut rnd);
            }
            item
        };
        assert_eq!(cheio.mods.len(), 6);

        // Chaos troca um por um.
        match apply(&cheio, &data, moeda("chaos"), &[], &mut rnd) {
            ApplyResult::Ok {
                item,
                added,
                removed,
                ..
            } => {
                assert_eq!(item.mods.len(), 6);
                assert_eq!(added.len(), 1);
                assert_eq!(removed.len(), 1);
            }
            ApplyResult::Err(erro) => panic!("chaos falhou: {}", erro.key),
        }

        // Annulment tira um.
        let menos_um = usar(&cheio, &data, moeda("annul"), &[], &mut rnd);
        assert_eq!(menos_um.mods.len(), 5);

        // Divine rerrola os valores.
        match apply(&cheio, &data, moeda("divine"), &[], &mut rnd) {
            ApplyResult::Ok { rerolled, item, .. } => {
                assert!(rerolled);
                assert_eq!(item.mods.len(), 6);
            }
            ApplyResult::Err(erro) => panic!("divine falhou: {}", erro.key),
        }

        // Fratura trava um, e um item já fraturado não aceita outra.
        let fraturado = usar(&cheio, &data, moeda("fracture"), &[], &mut rnd);
        assert_eq!(
            fraturado
                .mods
                .iter()
                .filter(|modificador| modificador.fractured)
                .count(),
            1
        );
        assert_eq!(
            apply(&fraturado, &data, moeda("fracture"), &[], &mut rnd).key(),
            Some("craft.err.alreadyFractured")
        );
        // E o fraturado não sai mais.
        let travado = fraturado
            .mods
            .iter()
            .find(|modificador| modificador.fractured)
            .expect("tem um fraturado")
            .uid;
        for _ in 0..20 {
            let depois = usar(&fraturado, &data, moeda("annul"), &[], &mut rnd);
            assert!(depois.mods.iter().any(|modificador| modificador.uid == travado));
        }
    }

    #[test]
    fn pressagio_de_lado_no_exalted() {
        let data = arco();
        let mut rnd = lcg();
        let sinistral = omen("om-sin-exal").expect("o presságio existe");
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        assert_eq!(raro.mods.len(), 4);
        if do_lado(&raro, Side::Prefix) < 3 {
            match apply(&raro, &data, moeda("exalt"), &[sinistral], &mut rnd) {
                ApplyResult::Ok { added, .. } => {
                    assert_eq!(added[0].row.gen, Side::Prefix);
                }
                ApplyResult::Err(erro) => panic!("sinistral falhou: {}", erro.key),
            }
        }
        // Presságio de outra moeda não faz nada (no jogo, fica esperando o Exalted).
        assert!(apply(&raro, &data, moeda("chaos"), &[sinistral], &mut rnd).is_ok());
    }

    fn ids(lista: &[&Omen]) -> Vec<&'static str> {
        lista.iter().map(|pressagio| pressagio.id).collect()
    }

    #[test]
    fn varios_pressagios_ficam_ativos() {
        let mut ativos: Vec<&'static str> = Vec::new();
        toggle_omen(&mut ativos, "om-gr-exal");
        toggle_omen(&mut ativos, "om-dex-exal");
        // Sinistral com Dextral e um presságio de outra moeda: todos ficam (a combinação é cobrada no uso).
        toggle_omen(&mut ativos, "om-sin-exal");
        toggle_omen(&mut ativos, "om-whit");
        assert_eq!(ativos, ["om-gr-exal", "om-dex-exal", "om-sin-exal", "om-whit"]);
        // Clicar num ativo tira só ele; o mesmo não entra duas vezes.
        toggle_omen(&mut ativos, "om-dex-exal");
        assert_eq!(ativos, ["om-gr-exal", "om-sin-exal", "om-whit"]);
        toggle_omen(&mut ativos, "om-whit");
        toggle_omen(&mut ativos, "om-whit");
        assert_eq!(ativos.iter().filter(|id| **id == "om-whit").count(), 1);
        // Presságio que não existe não muda nada.
        toggle_omen(&mut ativos, "om-nada");
        assert_eq!(ativos.len(), 3);
        assert_eq!(omens_of(&["om-whit", "om-nada"]).len(), 1);
        // Na moeda, valem só os dela.
        let todos = omens_of(&ativos);
        assert_eq!(ids(&omens_for_action(&todos, Action::Exalt)), ["om-gr-exal", "om-sin-exal"]);
        assert_eq!(ids(&omens_for_action(&todos, Action::Chaos)), ["om-whit"]);
    }

    #[test]
    fn as_combinacoes_invalidas() {
        let invalida = |a: &str, b: &str| omen(a).expect("existe").conflicts_with(omen(b).expect("existe"));
        assert!(invalida("om-sin-exal", "om-dex-exal"));
        assert!(invalida("om-sin-eras", "om-dex-eras"));
        assert!(invalida("om-sin-ann", "om-dex-ann"));
        assert!(invalida("om-sin-necro", "om-dex-necro"));
        assert!(invalida("om-liege", "om-sover"), "dois lordes");
        assert!(invalida("om-putre", "om-black"));
        assert!(invalida("om-sin-necro", "om-putre"));
        // Valem juntos.
        assert!(!invalida("om-gr-exal", "om-dex-exal"));
        assert!(!invalida("om-gr-exal", "om-homo"));
        assert!(!invalida("om-whit", "om-sin-eras"));
        assert!(!invalida("om-gr-ann", "om-light"));
        assert!(!invalida("om-sin-necro", "om-liege"));
        // Moedas diferentes nunca são inválidas: cada um espera a sua.
        assert!(!invalida("om-sin-exal", "om-dex-eras"));
        assert!(!invalida("om-echoes", "om-putre"));
        assert!(!invalida("om-gr-exal", "om-gr-exal"));
    }

    #[test]
    fn greater_com_lado_poe_dois_do_mesmo_lado() {
        let data = arco();
        let mut rnd = lcg();
        let greater = omen("om-gr-exal").expect("o presságio existe");
        let dextral = omen("om-dex-exal").expect("o presságio existe");
        let sinistral = omen("om-sin-exal").expect("o presságio existe");
        for _ in 0..20 {
            let vazio = raro_vazio(&data, 82);
            match apply(&vazio, &data, moeda("exalt"), &[greater, dextral], &mut rnd) {
                ApplyResult::Ok { added, .. } => {
                    assert_eq!(added.len(), 2);
                    assert!(added.iter().all(|modificador| modificador.row.gen == Side::Suffix), "dois sufixos");
                }
                ApplyResult::Err(erro) => panic!("Greater + Dextral falhou: {}", erro.key),
            }
            // A ordem em que foram ativados não importa.
            match apply(&vazio, &data, moeda("exalt"), &[sinistral, greater], &mut rnd) {
                ApplyResult::Ok { added, .. } => {
                    assert_eq!(added.len(), 2);
                    assert!(added.iter().all(|modificador| modificador.row.gen == Side::Prefix), "dois prefixos");
                }
                ApplyResult::Err(erro) => panic!("Greater + Sinistral falhou: {}", erro.key),
            }
        }
        // Com uma vaga de sufixo só, os dois não cabem.
        let dois = usar(&raro_vazio(&data, 82), &data, moeda("exalt"), &[dextral], &mut rnd);
        let dois = usar(&dois, &data, moeda("exalt"), &[dextral], &mut rnd);
        assert_eq!(
            apply(&dois, &data, moeda("exalt"), &[greater, dextral], &mut rnd).key(),
            Some("craft.err.noSuffix")
        );
    }

    #[test]
    fn greater_com_homogenising_poe_dois_da_mesma_etiqueta() {
        let data = arco();
        let mut rnd = lcg();
        let greater = omen("om-gr-exal").expect("o presságio existe");
        let homogenising = omen("om-homo").expect("o presságio existe");
        for _ in 0..20 {
            let um = usar(&raro_vazio(&data, 82), &data, moeda("exalt"), &[], &mut rnd);
            let etiquetas: HashSet<&str> = um.mods[0].row.tags.iter().map(String::as_str).collect();
            if etiquetas.is_empty() {
                continue;
            }
            let ApplyResult::Ok { added, .. } = apply(&um, &data, moeda("exalt"), &[greater, homogenising], &mut rnd)
            else {
                continue;
            };
            assert_eq!(added.len(), 2);
            for modificador in &added {
                assert!(
                    modificador.row.tags.iter().any(|etiqueta| etiquetas.contains(etiqueta.as_str())),
                    "{} divide etiqueta com o que já estava no item",
                    modificador.row.fam
                );
            }
        }
    }

    #[test]
    fn whittling_com_erasure_tira_o_mais_baixo_do_lado() {
        let data = arco();
        let mut rnd = lcg();
        let whittling = omen("om-whit").expect("o presságio existe");
        let erasure = omen("om-sin-eras").expect("o presságio existe");
        for _ in 0..20 {
            let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
            let mais_baixo = raro
                .mods
                .iter()
                .filter(|modificador| modificador.row.gen == Side::Prefix)
                .map(|modificador| modificador.row.lvl)
                .min()
                .expect("a Alquimia põe pelo menos um prefixo");
            match apply(&raro, &data, moeda("chaos"), &[whittling, erasure], &mut rnd) {
                ApplyResult::Ok { removed, .. } => {
                    assert_eq!(removed[0].row.gen, Side::Prefix);
                    assert_eq!(removed[0].row.lvl, mais_baixo);
                }
                ApplyResult::Err(erro) => panic!("Whittling + Sinistral Erasure falhou: {}", erro.key),
            }
        }
    }

    #[test]
    fn greater_annulment_com_lado_tira_dois_do_lado() {
        let data = arco();
        let mut rnd = lcg();
        let sinistral_alchemy = omen("om-sin-alch").expect("o presságio existe");
        let greater = omen("om-gr-ann").expect("o presságio existe");
        let sinistral = omen("om-sin-ann").expect("o presságio existe");
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[sinistral_alchemy], &mut rnd);
        match apply(&raro, &data, moeda("annul"), &[greater, sinistral], &mut rnd) {
            ApplyResult::Ok { item, removed, .. } => {
                assert_eq!(removed.len(), 2);
                assert!(removed.iter().all(|modificador| modificador.row.gen == Side::Prefix));
                assert_eq!(do_lado(&item, Side::Prefix), 1);
                assert_eq!(do_lado(&item, Side::Suffix), 1);
            }
            ApplyResult::Err(erro) => panic!("Greater + Sinistral Annulment falhou: {}", erro.key),
        }
    }

    #[test]
    fn necromancy_com_lorde_profana_do_lado_e_do_lorde() {
        let data = arco();
        let mut rnd = lcg();
        let preserved = bone_materials(&data)
            .into_iter()
            .find(|osso| osso.name.starts_with("Preserved"))
            .expect("todo grupo tem o Preserved");
        let sinistral = omen("om-sin-necro").expect("o presságio existe");
        let blackblooded = omen("om-black").expect("o presságio existe");
        match apply(&raro_vazio(&data, 82), &data, &preserved, &[sinistral, blackblooded], &mut rnd) {
            ApplyResult::Ok { added, .. } => {
                assert_eq!(added[0].row.gen, Side::Prefix);
                assert_eq!(added[0].lord.as_deref(), Some("kurgal"));
            }
            ApplyResult::Err(erro) => panic!("Necromancy + Blackblooded falhou: {}", erro.key),
        }
    }

    #[test]
    fn pressagio_de_outra_moeda_espera_e_combinacao_invalida_recusa() {
        let data = arco();
        let mut rnd = lcg();
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        let raro = usar(&raro, &data, moeda("annul"), &[], &mut rnd);
        let greater = omen("om-gr-exal").expect("o presságio existe");
        let whittling = omen("om-whit").expect("o presságio existe");
        let sinistral = omen("om-sin-exal").expect("o presságio existe");
        let dextral = omen("om-dex-exal").expect("o presságio existe");
        // O Whittling é do Chaos: no Exalted não faz nada, e o Greater age.
        match apply(&raro, &data, moeda("exalt"), &[greater, whittling], &mut rnd) {
            ApplyResult::Ok { added, .. } => assert_eq!(added.len(), 2),
            ApplyResult::Err(erro) => panic!("o Whittling não devia atrapalhar o Exalted: {}", erro.key),
        }
        // Sinistral com Dextral da mesma moeda: a moeda é recusada.
        assert_eq!(
            apply(&raro, &data, moeda("exalt"), &[sinistral, dextral], &mut rnd).key(),
            Some("craft.err.omenCombo")
        );
        assert_eq!(
            why_not(&raro, &data, moeda("exalt"), &[greater, sinistral, dextral]).map(|erro| erro.key),
            Some("craft.err.omenCombo")
        );
        // A mesma dupla não atrapalha outra moeda.
        assert!(why_not(&raro, &data, moeda("chaos"), &[sinistral, dextral]).is_none());
    }

    #[test]
    fn dois_lordes_ou_putrefaction_com_necromancy_recusam() {
        let data = arco();
        let mut rnd = lcg();
        let preserved = bone_materials(&data)
            .into_iter()
            .find(|osso| osso.name.starts_with("Preserved"))
            .expect("todo grupo tem o Preserved");
        let vazio = raro_vazio(&data, 82);
        let lordes = [omen("om-liege").expect("existe"), omen("om-sover").expect("existe")];
        assert_eq!(apply(&vazio, &data, &preserved, &lordes, &mut rnd).key(), Some("craft.err.omenCombo"));
        let putrefacao = [omen("om-putre").expect("existe"), omen("om-dex-necro").expect("existe")];
        assert_eq!(apply(&vazio, &data, &preserved, &putrefacao, &mut rnd).key(), Some("craft.err.omenCombo"));
        // O Abyssal Echoes é da revelação: fica esperando, e a profanação acontece.
        let com_ecos = [omen("om-sin-necro").expect("existe"), omen("om-echoes").expect("existe")];
        assert!(apply(&vazio, &data, &preserved, &com_ecos, &mut rnd).is_ok());
    }

    #[test]
    fn homogenising_sem_etiqueta_sorteia_da_pool_toda() {
        let data = arco();
        let mut rnd = lcg();
        let homogenising = omen("om-homo").expect("o presságio existe");
        // Raro sem modificador nenhum: sem etiqueta para dividir, o modificador sai da pool inteira.
        assert!(apply(&raro_vazio(&data, 82), &data, moeda("exalt"), &[homogenising], &mut rnd).is_ok());
    }

    /// O tier mais alto de cada tipo que o item de nível `ilvl` pode ter.
    fn topo_por_tipo(data: &CraftClassData, ilvl: u32) -> HashMap<String, u32> {
        let mut topo: HashMap<String, u32> = HashMap::new();
        for linha in data.mods.iter().filter(|linha| linha.w > 0.0 && linha.lvl <= ilvl) {
            let nivel = topo.entry(mod_type(linha).into_owned()).or_default();
            *nivel = (*nivel).max(linha.lvl);
        }
        topo
    }

    #[test]
    fn greater_e_perfect_respeitam_o_nivel_minimo() {
        let data = arco();
        let topo = topo_por_tipo(&data, 82);
        let mut rnd = lcg();
        for _ in 0..200 {
            let resultado = apply(
                &novo_item(&data),
                &data,
                moeda("transmute:perfect"),
                &[],
                &mut rnd,
            );
            let ApplyResult::Ok { item, .. } = resultado else {
                panic!("a Perfect serve num arco normal de nível 82");
            };
            let linha = &item.mods[0].row;
            let do_tipo = topo[mod_type(linha).as_ref()];
            assert!(
                linha.lvl >= 70 || (do_tipo < 70 && linha.lvl == do_tipo),
                "a Perfect só rola nível 70 para cima, ou o tier mais alto do tipo que não chega lá: {} (nível {})",
                linha.en,
                linha.lvl
            );
        }
    }

    #[test]
    fn o_nivel_minimo_nao_tira_o_tipo_da_pool() {
        for (data, ilvl) in [(arco(), 82), (anel(), 82), (anel(), 60)] {
            let topo = topo_por_tipo(&data, ilvl);
            let item = raro_vazio(&data, ilvl);
            let sem_minimo = eligible_rows(&item, &data, PoolOpts::default());
            for minimo in [35, 44, 50, 70] {
                let com_minimo = eligible_rows(&item, &data, PoolOpts { min_lvl: minimo, ..PoolOpts::default() });
                // Os mesmos tipos, com e sem o mínimo.
                let tipos = |linhas: &[&CraftRow]| -> HashSet<String> {
                    linhas.iter().map(|linha| mod_type(linha).into_owned()).collect()
                };
                assert_eq!(tipos(&sem_minimo), tipos(&com_minimo), "{} iLvl {ilvl}, mínimo {minimo}", data.slug);
                for linha in &com_minimo {
                    let do_tipo = topo[mod_type(linha).as_ref()];
                    assert!(
                        linha.lvl >= minimo || (do_tipo < minimo && linha.lvl == do_tipo),
                        "{}: {} (nível {}) com mínimo {minimo}",
                        data.slug,
                        linha.en,
                        linha.lvl
                    );
                }
            }
        }
        // O caso que mudou: no arco, o Attack Speed vai só até o nível 37. Na Perfect Exalted (mínimo 50), antes ele
        // sumia da pool; agora fica, só com o tier de nível 37.
        let data = arco();
        let item = raro_vazio(&data, 82);
        let com_minimo = eligible_rows(&item, &data, PoolOpts { min_lvl: moeda("exalt:perfect").min_lvl, ..PoolOpts::default() });
        let velocidade: Vec<u32> = com_minimo
            .iter()
            .filter(|linha| linha.en.contains("increased Attack Speed"))
            .map(|linha| linha.lvl)
            .collect();
        assert_eq!(velocidade, vec![37], "o Attack Speed do arco fica na Perfect Exalted, no tier mais alto");
    }

    #[test]
    fn moeda_com_nivel_minimo_recusa_item_de_nivel_baixo() {
        let data = arco();
        let mut rnd = lcg();
        let normal = |ilvl: u32| CraftItem { ilvl, ..novo_item(&data) };
        let perfeita = moeda("transmute:perfect");
        let resultado = apply(&normal(69), &data, perfeita, &[], &mut rnd);
        assert_eq!(
            resultado,
            ApplyResult::Err(ApplyError { key: "craft.err.ilvlLow", n: Some(70) }),
            "a Perfect Transmutation pede item de nível 70"
        );
        assert!(apply(&normal(70), &data, perfeita, &[], &mut rnd).is_ok());
        // A Greater Exalted (mínimo 35) num raro de nível 34 também recusa; a comum serve.
        let raro = raro_vazio(&data, 34);
        assert_eq!(why_not(&raro, &data, moeda("exalt:greater"), &[]).map(|erro| erro.n), Some(Some(35)));
        assert!(why_not(&raro, &data, moeda("exalt"), &[]).is_none());
        // O osso Ancient (piso 40, das opções da revelação) continua servindo abaixo do 40.
        let ancient = bone_materials(&data)
            .into_iter()
            .find(|osso| osso.name.starts_with("Ancient"))
            .expect("tem o Ancient");
        assert_ne!(why_not(&raro, &data, &ancient, &[]).map(|erro| erro.key), Some("craft.err.ilvlLow"));
    }

    #[test]
    fn essencia_em_magico_vira_raro_com_o_mod_garantido() {
        let data = arco();
        let mut rnd = lcg();
        let essencias = essence_materials(&data);
        assert!(essencias.len() > 5, "o arco tem essências");
        let escolhida = essencias
            .iter()
            .find(|material| {
                material.tier == MatTier::Normal
                    && material.row.as_ref().is_some_and(|linha| linha.lvl <= 82)
            })
            .expect("tem essência comum que cabe no nível 82")
            .clone();
        let garantida = escolhida.row.clone().expect("a essência tem linha");

        let mut magico = usar(&novo_item(&data), &data, moeda("transmute"), &[], &mut rnd);
        // Se o mod sorteado for da mesma família, o item fica sem mods (como no teste original).
        if magico
            .mods
            .iter()
            .any(|modificador| modificador.row.fam == garantida.fam)
        {
            magico.mods.clear();
        }
        let raro = usar(&magico, &data, &escolhida, &[], &mut rnd);
        assert_eq!(raro.rarity, Rarity::Rare);
        assert!(raro
            .mods
            .iter()
            .any(|modificador| modificador.row.fam == garantida.fam));
        assert!(raro
            .mods
            .iter()
            .any(|modificador| modificador.src == ModSource::Essence));
        // Em item normal, a essência comum não serve.
        assert_eq!(
            apply(&novo_item(&data), &data, &escolhida, &[], &mut rnd).key(),
            Some("craft.err.needMagic")
        );
    }

    #[test]
    fn as_chances_da_proxima_adicao_somam_um() {
        let data = arco();
        let mut rnd = lcg();
        let magico = usar(&novo_item(&data), &data, moeda("transmute"), &[], &mut rnd);
        let (grupos, total) = pool_groups(&magico, &data, PoolOpts::default());
        let soma: f64 = grupos.iter().map(|grupo| grupo.chance).sum();
        assert!((soma - 1.0).abs() < 1e-9, "a soma deu {soma}");
        assert!(total > 0.0);
        // As famílias vêm agrupadas por lado: primeiro os prefixos.
        let primeiro_sufixo = grupos
            .iter()
            .position(|grupo| grupo.gen == Side::Suffix)
            .expect("tem sufixos");
        assert!(grupos[..primeiro_sufixo]
            .iter()
            .all(|grupo| grupo.gen == Side::Prefix));
    }

    #[test]
    fn profanar_e_revelar() {
        let data = arco();
        let mut rnd = lcg();
        let ossos = bone_materials(&data);
        assert_eq!(
            ossos
                .iter()
                .map(|osso| osso.name.as_str())
                .collect::<Vec<_>>(),
            vec!["Gnawed Jawbone", "Preserved Jawbone", "Ancient Jawbone"]
        );

        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        // O Gnawed só vale até o nível 64.
        assert_eq!(
            apply(&raro, &data, &ossos[0], &[], &mut rnd).key(),
            Some("craft.err.maxIlvl")
        );

        let profanado = usar(&raro, &data, &ossos[1], &[], &mut rnd);
        assert_eq!(profanado.mods.len(), 5);
        assert_eq!(
            profanado
                .mods
                .iter()
                .filter(|modificador| modificador.unrevealed)
                .count(),
            1
        );
        // Um profanado por vez.
        assert_eq!(
            apply(&profanado, &data, &ossos[1], &[], &mut rnd).key(),
            Some("craft.err.hasDesecrated")
        );

        let opcoes = reveal_options(&profanado, &data, &mut rnd);
        assert!(!opcoes.is_empty() && opcoes.len() <= 3);
        let familias: HashSet<&str> = opcoes.iter().map(|linha| linha.fam.as_str()).collect();
        assert_eq!(familias.len(), opcoes.len(), "uma família por opção");

        let escolhida = opcoes[0].clone();
        let (revelado, posto) = reveal(&profanado, &escolhida, &mut rnd).expect("tem o que revelar");
        assert!(!revelado
            .mods
            .iter()
            .any(|modificador| modificador.unrevealed));
        assert_eq!(revelado.mods.len(), 5);
        assert_eq!(posto.src, ModSource::Desecrated);
        assert_eq!(posto.row.fam, escolhida.fam);
    }

    #[test]
    fn pressagio_do_lorde_garante_uma_opcao_dele_e_bloqueia_os_outros() {
        let mut rnd = lcg();
        for slug in ["Bows", "Rings", "Amulets"] {
            let data = class_data_once(slug);
            let preserved = bone_materials(data)
                .into_iter()
                .find(|osso| osso.name.starts_with("Preserved"))
                .expect("todo grupo tem o Preserved");
            for (id, lorde) in [("om-black", "kurgal"), ("om-liege", "amanamu"), ("om-sover", "ulaman")] {
                for lado in ["om-sin-necro", "om-dex-necro"] {
                    let pressagios = [omen(lado).expect("existe"), omen(id).expect("existe")];
                    let profanado = usar(&raro_vazio(data, 82), data, &preserved, &pressagios, &mut rnd);
                    let gen = first_unrevealed(&profanado).expect("profanou").row.gen;
                    let tem_do_lorde = data
                        .desecrated
                        .iter()
                        .any(|linha| linha.gen == gen && linha.lvl <= 82 && linha.lord.as_deref() == Some(lorde));
                    for _ in 0..10 {
                        let opcoes = reveal_options(&profanado, data, &mut rnd);
                        assert!(!opcoes.is_empty(), "{slug} {lorde} {gen:?}");
                        assert!(
                            opcoes.iter().all(|linha| linha
                                .lord
                                .as_deref()
                                .is_none_or(|dele| dele.is_empty() || dele == lorde)),
                            "{slug} {lorde} {gen:?}: só o lorde do presságio"
                        );
                        if tem_do_lorde {
                            assert!(
                                opcoes.iter().any(|linha| linha.lord.as_deref() == Some(lorde)),
                                "{slug} {lorde} {gen:?}: pelo menos uma do lorde"
                            );
                        }
                    }
                }
            }
        }
    }

    /// Um raro vazio da classe, no nível dado: o profanado cai na vaga que o presságio mandar.
    fn raro_vazio(data: &CraftClassData, ilvl: u32) -> CraftItem {
        CraftItem {
            ilvl,
            rarity: Rarity::Rare,
            ..novo_item(data)
        }
    }

    /// Profana do lado pedido (com Sinistral/Dextral Necromancy) e devolve o item.
    fn profanar(
        data: &CraftClassData,
        item: &CraftItem,
        osso: &Material,
        lado: Side,
        rnd: &mut dyn FnMut() -> f64,
    ) -> CraftItem {
        let pressagio = omen(if lado == Side::Prefix { "om-sin-necro" } else { "om-dex-necro" });
        usar(item, data, osso, pressagio.as_slice(), rnd)
    }

    #[test]
    fn toda_classe_revela_prefixo_e_sufixo() {
        // O defeito: as opções só vinham dos exclusivos dos lordes. Armadura não tem exclusivo de prefixo
        // (e o Sceptre não tem nenhum), então a revelação abria vazia e o profanado nunca saía.
        let mut rnd = lcg();
        for slug in class_slugs() {
            let data = class_data_once(slug);
            let preserved = bone_materials(data)
                .into_iter()
                .find(|osso| osso.name.starts_with("Preserved"))
                .expect("todo grupo tem o Preserved");
            for lado in [Side::Prefix, Side::Suffix] {
                let profanado = profanar(data, &raro_vazio(data, 82), &preserved, lado, &mut rnd);
                let opcoes = reveal_options(&profanado, data, &mut rnd);
                assert_eq!(opcoes.len(), 3, "{slug} {lado:?}: três opções");
                assert!(opcoes.iter().all(|linha| linha.gen == lado), "{slug}: do lado da vaga");
                let familias: HashSet<&str> = opcoes.iter().map(|linha| linha.fam.as_str()).collect();
                assert_eq!(familias.len(), 3, "{slug}: uma família por opção");
                let (revelado, posto) = reveal(&profanado, opcoes[0], &mut rnd).expect("revela");
                assert!(!revelado.mods.iter().any(|modificador| modificador.unrevealed), "{slug}");
                assert_eq!(posto.src, ModSource::Desecrated, "{slug}: continua profanado");
            }
        }
    }

    /// A opção que ficou velha não entra: o defeito de 08/12/2026 punha no item uma família que ele já tinha (um
    /// Exalted usado com a revelação aberta trazia a família de uma das opções).
    #[test]
    fn a_revelacao_recusa_familia_que_o_item_ja_tem() {
        let data = arco();
        let mut rnd = lcg();
        let preserved = &bone_materials(&data)[1];
        let profanado = profanar(&data, &raro_vazio(&data, 82), preserved, Side::Suffix, &mut rnd);
        let opcao = reveal_options(&profanado, &data, &mut rnd)[0].clone();
        let mut com_a_familia = profanado.clone();
        com_a_familia.mods.push(make_mod(&opcao, &mut rnd, ModSource::Explicit));
        assert!(reveal(&com_a_familia, &opcao, &mut rnd).is_none(), "a família já está no item");
        assert!(reveal(&profanado, &opcao, &mut rnd).is_some(), "sem ela, a opção serve");
    }

    #[test]
    fn gnawed_revela_em_item_de_campanha_sem_exclusivo_de_lorde() {
        // Os exclusivos pedem item 65+; o Gnawed só vai até o 64. Antes a lista ficava vazia.
        let data = arco();
        let mut rnd = lcg();
        let gnawed = &bone_materials(&data)[0];
        for _ in 0..20 {
            let profanado = profanar(&data, &raro_vazio(&data, 50), gnawed, Side::Suffix, &mut rnd);
            let opcoes = reveal_options(&profanado, &data, &mut rnd);
            assert_eq!(opcoes.len(), 3);
            assert!(opcoes.iter().all(|linha| linha.lord.is_none() && linha.lvl <= 50));
        }
    }

    #[test]
    fn ancient_so_traz_opcao_de_nivel_40_para_cima() {
        let mut rnd = lcg();
        for data in [arco(), anel(), class_data("Body_Armours_str").expect("abre")] {
            let ancient = bone_materials(&data)
                .into_iter()
                .find(|osso| osso.name.starts_with("Ancient"))
                .expect("tem o Ancient");
            for lado in [Side::Prefix, Side::Suffix] {
                for _ in 0..10 {
                    let profanado = profanar(&data, &raro_vazio(&data, 82), &ancient, lado, &mut rnd);
                    let opcoes = reveal_options(&profanado, &data, &mut rnd);
                    assert!(!opcoes.is_empty(), "{}", data.slug);
                    assert!(opcoes.iter().all(|linha| linha.lvl >= 40), "{}", data.slug);
                }
            }
        }
    }

    #[test]
    fn a_revelacao_mistura_comuns_e_exclusivos() {
        let data = arco();
        let mut rnd = lcg();
        let preserved = &bone_materials(&data)[1];
        let (mut de_lorde, mut comuns) = (0, 0);
        for _ in 0..60 {
            let profanado = profanar(&data, &raro_vazio(&data, 82), preserved, Side::Prefix, &mut rnd);
            for linha in reveal_options(&profanado, &data, &mut rnd) {
                if linha.lord.is_some() {
                    de_lorde += 1;
                } else {
                    comuns += 1;
                }
            }
        }
        assert!(de_lorde > 0 && comuns > 0, "lorde {de_lorde}, comuns {comuns}");
    }

    #[test]
    fn a_opcao_nao_repete_familia_do_item() {
        let data = arco();
        let mut rnd = lcg();
        let preserved = &bone_materials(&data)[1];
        for _ in 0..20 {
            // Raro com 4 modificadores; o profanado ocupa a quinta vaga.
            let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
            let profanado = usar(&raro, &data, preserved, &[], &mut rnd);
            let do_item: HashSet<&str> = raro.mods.iter().map(|modificador| modificador.row.fam.as_str()).collect();
            for linha in reveal_options(&profanado, &data, &mut rnd) {
                assert!(!do_item.contains(linha.fam.as_str()), "{} já está no item", linha.fam);
            }
        }
    }

    #[test]
    fn o_presssagio_da_luz_so_tira_profanado() {
        let data = arco();
        let mut rnd = lcg();
        let ossos = bone_materials(&data);
        let luz = omen("om-light").expect("o presságio existe");
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        // Sem profanado, não há o que tirar.
        assert_eq!(
            apply(&raro, &data, moeda("annul"), &[luz], &mut rnd).key(),
            Some("craft.err.noDesecrated")
        );
        // Com um profanado revelado, é ele que sai.
        let profanado = usar(&raro, &data, &ossos[1], &[], &mut rnd);
        let opcoes = reveal_options(&profanado, &data, &mut rnd);
        let escolhida = opcoes[0].clone();
        let (revelado, _) = reveal(&profanado, &escolhida, &mut rnd).expect("revela");
        match apply(&revelado, &data, moeda("annul"), &[luz], &mut rnd) {
            ApplyResult::Ok { removed, .. } => {
                assert_eq!(removed.len(), 1);
                assert_eq!(removed[0].src, ModSource::Desecrated);
            }
            ApplyResult::Err(erro) => panic!("a luz falhou: {}", erro.key),
        }
    }

    #[test]
    fn putrefaction_corrompe_e_enche_de_nao_revelados() {
        let data = arco();
        let mut rnd = lcg();
        let ossos = bone_materials(&data);
        let putrefacao = omen("om-putre").expect("o presságio existe");
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        let corrompido = usar(&raro, &data, &ossos[1], &[putrefacao], &mut rnd);
        assert!(corrompido.corrupted);
        assert_eq!(corrompido.mods.len(), 6);
        assert!(corrompido
            .mods
            .iter()
            .all(|modificador| modificador.unrevealed));
        // Item corrompido não aceita mais moeda.
        assert_eq!(
            apply(&corrompido, &data, moeda("exalt"), &[], &mut rnd).key(),
            Some("craft.err.corrupted")
        );
    }

    #[test]
    fn alloys_agem_como_as_essencias_perfect() {
        let data = arco();
        let mut rnd = lcg();
        let alloys = alloy_materials(&data);
        assert!(alloys.len() >= 3, "o arco tem alloys");

        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        let escolhido = alloys
            .iter()
            .find(|material| {
                material.row.as_ref().is_some_and(|linha| {
                    linha.lvl <= 82
                        && !raro
                            .mods
                            .iter()
                            .any(|modificador| modificador.row.fam == linha.fam)
                })
            })
            .expect("tem alloy que serve")
            .clone();
        let linha = escolhido.row.clone().expect("o alloy tem linha");

        match apply(&raro, &data, &escolhido, &[], &mut rnd) {
            ApplyResult::Ok { item, removed, .. } => {
                assert_eq!(removed.len(), 1, "o alloy tira um modificador");
                assert!(item
                    .mods
                    .iter()
                    .any(|modificador| modificador.row.fam == linha.fam));
            }
            ApplyResult::Err(erro) => panic!("alloy falhou: {}", erro.key),
        }
        // Em item normal, não serve.
        assert_eq!(
            apply(&novo_item(&data), &data, &escolhido, &[], &mut rnd).key(),
            Some("craft.err.needRare")
        );
    }

    #[test]
    fn um_modificador_de_criacao_por_item() {
        let data = arco();
        let mut rnd = lcg();
        // Material com o modificador garantido de uma família que o item ainda não tem.
        let livre = |item: &CraftItem, material: &Material| {
            material.row.as_ref().is_some_and(|linha| {
                linha.lvl <= item.ilvl
                    && !item
                        .mods
                        .iter()
                        .any(|modificador| modificador.row.fam == linha.fam)
            })
        };
        let perfect_que_serve = |item: &CraftItem| {
            essence_materials(&data)
                .into_iter()
                .find(|material| material.tier == MatTier::Perfect && livre(item, material))
                .expect("o arco tem Perfect que serve")
        };

        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        let com_essencia = usar(&raro, &data, &perfect_que_serve(&raro), &[], &mut rnd);
        assert!(com_essencia
            .mods
            .iter()
            .any(|modificador| modificador.src == ModSource::Essence));

        // Outra Perfect e um alloy, de famílias que o item não tem: a vaga de criação já está ocupada.
        let outra = perfect_que_serve(&com_essencia);
        let alloy = alloy_materials(&data)
            .into_iter()
            .find(|material| livre(&com_essencia, material))
            .expect("o arco tem alloy que serve");
        for material in [&outra, &alloy] {
            assert_eq!(
                apply(&com_essencia, &data, material, &[], &mut rnd).key(),
                Some("craft.err.hasCrafted"),
                "{}",
                material.name
            );
        }

        // Sem o modificador de essência, os dois voltam a servir.
        let mut sem = com_essencia.clone();
        sem.mods
            .retain(|modificador| modificador.src != ModSource::Essence);
        for material in [&outra, &alloy] {
            assert!(
                apply(&sem, &data, material, &[], &mut rnd).is_ok(),
                "{}",
                material.name
            );
        }
    }

    #[test]
    fn soquetes_enchem_e_depois_recusam() {
        let data = arco();
        let mut rnd = lcg();
        let base = novo_item(&data).base;
        let soquetaveis = socket_materials(&data, &base);
        assert!(soquetaveis.len() > 20);
        assert_eq!(max_sockets(&data, &base), 2);

        let mut item = novo_item(&data);
        for _ in 0..2 {
            item = usar(&item, &data, &soquetaveis[0], &[], &mut rnd);
        }
        assert_eq!(item.socketed.len(), 2);
        assert_eq!(
            apply(&item, &data, &soquetaveis[0], &[], &mut rnd).key(),
            Some("craft.err.socketsFull")
        );

        let sem_soquete = CraftItem {
            sockets: 0,
            ..novo_item(&data)
        };
        assert_eq!(
            apply(&sem_soquete, &data, &soquetaveis[0], &[], &mut rnd).key(),
            Some("craft.err.noSockets")
        );
    }

    #[test]
    fn os_soquetes_seguem_a_base() {
        let base = |slug: &str, nome: &str| {
            let data = class_data(slug).unwrap_or_else(|| panic!("{slug} abre"));
            let base = data
                .bases
                .iter()
                .find(|base| base.name == nome)
                .unwrap_or_else(|| panic!("{slug} tem a base {nome}"))
                .clone();
            (data, base)
        };
        // O implícito "Has 3 Sockets" passa por cima da classe (elmo e maça de uma mão têm um).
        for (slug, nome) in [
            ("Helmets_str_int", "Runemastered Spiritbone Crown"),
            ("One_Hand_Maces", "Kalguuran Forgehammer"),
            ("One_Hand_Maces", "Runeforged Kalguuran Forgehammer"),
        ] {
            let (data, base) = base(slug, nome);
            assert_eq!(max_sockets(&data, &base), 3, "{nome}");
        }
        let (data, comum) = base("Helmets_str_int", "Runemastered Spiritbone Crown");
        let outra = data
            .bases
            .iter()
            .find(|base| base.implicit.iter().all(|linha| !linha.contains("Socket")))
            .expect("o elmo tem base sem o implícito");
        assert_eq!(max_sockets(&data, outra), 1, "as outras bases seguem a classe");
        assert!(!socket_materials(&data, &comum).is_empty());

        // A bijuteria que conta a runa como outra peça: um soquete, com os soquetáveis (e os efeitos) dessa peça.
        let elmo = class_data("Helmets_str").expect("Helmets_str abre");
        for (slug, nome, peca) in [
            ("Amulets", "Corona Amulet", "Helmets_str"),
            ("Rings", "Grasping Ring", "Gloves_str"),
            ("Belts", "Stalking Belt", "Boots_str"),
        ] {
            let (data, base) = base(slug, nome);
            assert_eq!(max_sockets(&data, &base), 1, "{nome}");
            let peca = class_data(peca).expect("a peça abre");
            assert_eq!(socket_materials(&data, &base).len(), peca.sockets.len(), "{nome}");
            let comum = data
                .bases
                .iter()
                .find(|base| base.implicit.iter().all(|linha| !linha.contains("Socket")))
                .expect("a classe tem base comum");
            assert_eq!(max_sockets(&data, comum), 0, "{slug}: a base comum continua sem soquete");
            assert!(socket_materials(&data, comum).is_empty(), "{slug}");
        }
        let (amuletos, corona) = base("Amulets", "Corona Amulet");
        let runas = socket_materials(&amuletos, &corona);
        assert_eq!(runas[0].socket.as_ref(), elmo.sockets.first(), "o efeito é o do elmo");
    }

    /// Anel com duas resistências: desde a 1.0 do jogo o fluxo converte uma só, ao acaso, e não cria uma repetida.
    #[test]
    fn o_fluxo_converte_uma_resistencia_ao_acaso() {
        let data = anel();
        let mut rnd = lcg();

        let linha_de = |fam: &str, posicao: usize| -> CraftRow {
            let mut linhas: Vec<&CraftRow> = data
                .mods
                .iter()
                .filter(|linha| linha.fam == fam && linha.gen == Side::Suffix)
                .collect();
            linhas.sort_by_key(|linha| std::cmp::Reverse(linha.lvl));
            linhas[posicao].clone()
        };
        let montar = |linha: CraftRow, valor: f64| CraftMod {
            uid: new_uid(),
            row: linha,
            vals: vec![valor],
            src: ModSource::Explicit,
            fractured: false,
            unrevealed: false,
            altered: false,
            lord: None,
            min_lvl: 0,
            forgemark: None,
        };
        let item = CraftItem {
            slug: "Rings".into(),
            base: data.bases[0].clone(),
            ilvl: 82,
            rarity: Rarity::Rare,
            mods: vec![
                montar(linha_de("ColdResistance", 0), 40.0),
                montar(linha_de("LightningResistance", 0), 38.0),
            ],
            corrupted: false,
            sockets: 0,
            socketed: Vec::new(),
        };

        let fogo = flux("flux:fire").expect("o fluxo existe");
        let de_fogo = |item: &CraftItem| item.mods.iter().filter(|modificador| modificador.row.fam == "FireResistance").count();
        let da_familia = |item: &CraftItem, fam: &str| item.mods.iter().filter(|modificador| modificador.row.fam == fam).count();
        let (mut virou_frio, mut virou_eletrico) = (0, 0);
        for _ in 0..40 {
            let convertido = usar(&item, &data, fogo, &[], &mut rnd);
            assert_eq!(convertido.mods.len(), 2);
            assert_eq!(de_fogo(&convertido), 1, "só uma vira fogo");
            // No mesmo tier: a linha era a de nível mais alto da família, e continua sendo.
            let nova = convertido.mods.iter().find(|modificador| modificador.row.fam == "FireResistance").expect("a de fogo");
            assert_eq!(nova.row.id, linha_de("FireResistance", 0).id);
            virou_frio += 1 - da_familia(&convertido, "ColdResistance");
            virou_eletrico += 1 - da_familia(&convertido, "LightningResistance");
            // De novo no mesmo item não serve: a de fogo já está lá.
            assert_eq!(apply(&convertido, &data, fogo, &[], &mut rnd).key(), Some("craft.err.fluxHasTarget"));
        }
        assert!(virou_frio > 0 && virou_eletrico > 0, "qualquer uma das duas pode sair: {virou_frio} e {virou_eletrico}");

        // Já ter a resistência de destino impede: o item sairia com duas de fogo.
        let com_fogo = CraftItem {
            mods: vec![
                montar(linha_de("FireResistance", 1), 30.0),
                montar(linha_de("ColdResistance", 0), 40.0),
            ],
            ..item.clone()
        };
        assert_eq!(apply(&com_fogo, &data, fogo, &[], &mut rnd).key(), Some("craft.err.fluxHasTarget"));

        // A fraturada fica como está.
        let fraturada = CraftItem {
            mods: vec![CraftMod { fractured: true, ..montar(linha_de("ColdResistance", 0), 40.0) }],
            ..item.clone()
        };
        assert_eq!(apply(&fraturada, &data, fogo, &[], &mut rnd).key(), Some("craft.err.noResist"));

        // Sem resistência para converter, não faz nada.
        let so_fogo = CraftItem {
            mods: vec![montar(linha_de("FireResistance", 0), 40.0)],
            ..item.clone()
        };
        assert_eq!(
            apply(&so_fogo, &data, fogo, &[], &mut rnd).key(),
            Some("craft.err.noResist")
        );
    }

    #[test]
    fn altered_collarbone_abre_a_revelacao_otherworldly() {
        let data = anel();
        let mut rnd = lcg();
        let ossos = bone_materials(&data);
        let alterado = ossos
            .iter()
            .find(|osso| osso.altered)
            .expect("o anel tem Altered Collarbone");

        let raro = CraftItem {
            slug: "Rings".into(),
            base: data.bases[0].clone(),
            ilvl: 82,
            rarity: Rarity::Rare,
            mods: Vec::new(),
            corrupted: false,
            sockets: 0,
            socketed: Vec::new(),
        };
        let profanado = usar(&raro, &data, alterado, &[], &mut rnd);
        assert!(profanado.mods[0].altered);
        assert!(!reveal_options(&profanado, &data, &mut rnd).is_empty());
    }

    #[test]
    fn pressagio_de_lado_no_alchemy() {
        let data = arco();
        let mut rnd = lcg();
        let sinistral = omen("om-sin-alch").expect("o presságio existe");
        let dextral = omen("om-dex-alch").expect("o presságio existe");

        let pela_esquerda = usar(
            &novo_item(&data),
            &data,
            moeda("alchemy"),
            &[sinistral],
            &mut rnd,
        );
        assert_eq!(pela_esquerda.mods.len(), 4);
        assert_eq!(do_lado(&pela_esquerda, Side::Prefix), 3);
        assert_eq!(do_lado(&pela_esquerda, Side::Suffix), 1);

        let pela_direita = usar(
            &novo_item(&data),
            &data,
            moeda("alchemy"),
            &[dextral],
            &mut rnd,
        );
        assert_eq!(do_lado(&pela_direita, Side::Suffix), 3);
        assert_eq!(do_lado(&pela_direita, Side::Prefix), 1);
    }

    #[test]
    fn annul_tira_o_ultimo_mod_do_magico_e_volta_a_normal() {
        let data = arco();
        let mut rnd = lcg();
        let magico = usar(&novo_item(&data), &data, moeda("transmute"), &[], &mut rnd);
        let voltou = usar(&magico, &data, moeda("annul"), &[], &mut rnd);
        assert_eq!(voltou.rarity, Rarity::Normal);
        assert!(voltou.mods.is_empty());
        // E em item normal não há o que tirar.
        assert_eq!(
            apply(&voltou, &data, moeda("annul"), &[], &mut rnd).key(),
            Some("craft.err.needMagicOrRare")
        );
    }

    #[test]
    fn a_fratura_nunca_cai_no_nao_revelado() {
        let data = arco();
        let mut rnd = lcg();
        let ossos = bone_materials(&data);
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        let com_profanado = usar(&raro, &data, &ossos[1], &[], &mut rnd);
        assert_eq!(com_profanado.mods.len(), 5);

        for _ in 0..20 {
            if let ApplyResult::Ok { item, .. } =
                apply(&com_profanado, &data, moeda("fracture"), &[], &mut rnd)
            {
                let travado = item
                    .mods
                    .iter()
                    .find(|modificador| modificador.fractured)
                    .expect("fraturou algo");
                assert!(!travado.unrevealed, "não dá para fraturar o que não foi revelado");
            }
        }
    }

    /// A regra da 1.0: o Fracturing Orb pede quatro modificadores que possam ser fraturados, e o profanado não pode.
    #[test]
    fn a_fratura_pede_quatro_que_possam_ser_fraturados() {
        let data = arco();
        let mut rnd = lcg();
        let raro = usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd);
        assert_eq!(raro.mods.len(), 4);
        // Um dos quatro é profanado: sobram três que podem ser fraturados, e a moeda não serve.
        let mut com_profanado = raro.clone();
        com_profanado.mods[0].src = ModSource::Desecrated;
        assert_eq!(fracturable(&com_profanado), [1, 2, 3]);
        assert_eq!(apply(&com_profanado, &data, moeda("fracture"), &[], &mut rnd).key(), Some("craft.err.fractureNeed4"));
        // Com mais um modificador comum são quatro, e a fratura nunca cai no profanado.
        let cinco = usar(&com_profanado, &data, moeda("exalt"), &[], &mut rnd);
        let profanado = cinco.mods[0].uid;
        for _ in 0..30 {
            let item = usar(&cinco, &data, moeda("fracture"), &[], &mut rnd);
            let travado = item.mods.iter().find(|modificador| modificador.fractured).expect("fraturou algo");
            assert_ne!(travado.uid, profanado, "o profanado não pode ser fraturado");
        }
    }

    /// O Omen of Sinistral ou Dextral Crystallisation: a Perfect Essence e o Alloy tiram só do lado dele. Os dois juntos
    /// são combinação inválida, sem modificador daquele lado a bancada recusa, e na essência comum o presságio não age
    /// (continua na mão).
    #[test]
    fn o_crystallisation_escolhe_o_lado_da_troca() {
        let data = arco();
        let mut rnd = lcg();
        let (sinistral, dextral) = (omen("om-sin-crys").expect("o presságio existe"), omen("om-dex-crys").expect("o presságio existe"));
        assert!(sinistral.conflicts_with(dextral));
        // Um raro com dois de cada lado: qualquer essência cabe, de onde quer que saia o modificador.
        let raro = (0..200)
            .map(|_| usar(&novo_item(&data), &data, moeda("alchemy"), &[], &mut rnd))
            .find(|item| do_lado(item, Side::Prefix) == 2)
            .expect("um raro com dois prefixos e dois sufixos");
        let livre = |item: &CraftItem, material: &Material| {
            material.row.as_ref().is_some_and(|linha| linha.lvl <= item.ilvl && !item.mods.iter().any(|m| m.row.fam == linha.fam))
        };
        let perfeita = essence_materials(&data)
            .into_iter()
            .find(|material| material.tier == MatTier::Perfect && livre(&raro, material))
            .expect("o arco tem Perfect que serve");
        let alloy = alloy_materials(&data).into_iter().find(|material| livre(&raro, material)).expect("o arco tem alloy que serve");
        for material in [&perfeita, &alloy] {
            for (pressagio, lado) in [(sinistral, Side::Prefix), (dextral, Side::Suffix)] {
                assert!(pressagio.applies_to_mat(material), "{}", material.name);
                let saem = removal_candidates(&raro, material, &[pressagio]);
                assert_eq!(saem.len(), 2, "{}", material.name);
                assert!(saem.iter().all(|&k| raro.mods[k].row.gen == lado), "{}", material.name);
                for _ in 0..10 {
                    match apply(&raro, &data, material, &[pressagio], &mut rnd) {
                        ApplyResult::Ok { removed, .. } => assert_eq!(removed.iter().map(|m| m.row.gen).collect::<Vec<_>>(), [lado]),
                        ApplyResult::Err(erro) => panic!("{} falhou: {}", material.name, erro.key),
                    }
                }
            }
            assert_eq!(apply(&raro, &data, material, &[sinistral, dextral], &mut rnd).key(), Some("craft.err.omenCombo"));
            // Sem sufixo no item, o Dextral não tem o que tirar.
            let mut so_prefixos = raro.clone();
            so_prefixos.mods.retain(|m| m.row.gen == Side::Prefix);
            assert_eq!(apply(&so_prefixos, &data, material, &[dextral], &mut rnd).key(), Some("craft.err.noSideMods"));
        }
        // Com o lado do modificador garantido cheio e o presságio do outro lado, a essência não cabe.
        let cheio = usar(&novo_item(&data), &data, moeda("alchemy"), &[omen("om-sin-alch").expect("existe")], &mut rnd);
        assert_eq!(do_lado(&cheio, Side::Prefix), 3);
        let de_prefixo = essence_materials(&data)
            .into_iter()
            .find(|m| m.tier == MatTier::Perfect && livre(&cheio, m) && m.row.as_ref().is_some_and(|linha| linha.gen == Side::Prefix))
            .expect("uma Perfect de prefixo");
        assert_eq!(apply(&cheio, &data, &de_prefixo, &[dextral], &mut rnd).key(), Some("craft.err.noPrefix"));
        match apply(&cheio, &data, &de_prefixo, &[], &mut rnd) {
            ApplyResult::Ok { removed, .. } => assert_eq!(removed[0].row.gen, Side::Prefix, "sem presságio, sai do lado cheio"),
            ApplyResult::Err(erro) => panic!("sem presságio falhou: {}", erro.key),
        }
        // A essência comum sobe a raridade e não tira nada: o presságio fica na mão.
        let comum = essence_materials(&data)
            .into_iter()
            .find(|m| !matches!(m.tier, MatTier::Perfect | MatTier::Corrupted) && m.row.as_ref().is_some_and(|linha| !linha.removes))
            .expect("uma essência comum");
        assert!(!sinistral.applies_to_mat(&comum));
        assert!(omens_for(&[sinistral, dextral], &comum).is_empty());
        assert_eq!(ids(&omens_for(&[sinistral, omen("om-whit").expect("existe")], &perfeita)), ["om-sin-crys"]);
    }

    // ── contas e textos ──

    #[test]
    fn as_faixas_do_texto_sao_lidas_em_ordem() {
        assert_eq!(
            ranges_of("Adds (4—6) to (7—11) Physical Damage"),
            vec![(4.0, 6.0), (7.0, 11.0)]
        );
        // Com hífen comum e com meia-risca também.
        assert_eq!(ranges_of("(10-15)% increased"), vec![(10.0, 15.0)]);
        assert_eq!(ranges_of("(10–15)% increased"), vec![(10.0, 15.0)]);
        assert_eq!(ranges_of("sem faixa"), Vec::new());
    }

    #[test]
    fn o_sorteio_fica_dentro_da_faixa() {
        let mut rnd = lcg();
        for _ in 0..200 {
            let valor = roll(4.0, 6.0, &mut rnd);
            assert!((4.0..=6.0).contains(&valor), "deu {valor}");
            assert_eq!(valor.fract(), 0.0, "faixa inteira sorteia inteiro");
        }
        // Faixa com decimal mantém a casa.
        let mut rnd = lcg();
        for _ in 0..200 {
            let valor = roll(1.2, 1.8, &mut rnd);
            assert!((1.2..=1.8).contains(&valor), "deu {valor}");
            assert_eq!((valor * 10.0).round(), valor * 10.0, "uma casa decimal");
        }
    }

    #[test]
    fn o_texto_do_mod_recebe_os_valores_rolados() {
        let linha = CraftRow {
            en: "Adds (4—6) to (7—11) Physical Damage".into(),
            pt: "Adiciona de (4—6) a (7—11) de dano físico".into(),
            ..CraftRow::default()
        };
        let modificador = CraftMod {
            uid: 1,
            row: linha.clone(),
            vals: vec![5.0, 9.0],
            src: ModSource::Explicit,
            fractured: false,
            unrevealed: false,
            altered: false,
            lord: None,
            min_lvl: 0,
            forgemark: None,
        };
        assert_eq!(
            mod_text(&modificador, ModLang::En),
            "Adds 5 to 9 Physical Damage"
        );
        assert_eq!(
            mod_text(&modificador, ModLang::Pt),
            "Adiciona de 5 a 9 de dano físico"
        );
        assert_eq!(
            generic_text(&linha, ModLang::En),
            "Adds # to # Physical Damage"
        );
        // Sem português, cai no inglês.
        let so_ingles = CraftRow {
            pt: String::new(),
            ..linha
        };
        assert_eq!(
            generic_text(&so_ingles, ModLang::Pt),
            "Adds # to # Physical Damage"
        );
    }

    #[test]
    fn o_tier_1_e_o_nivel_mais_alto_da_familia() {
        let data = arco();
        let tiers = tier_map(&data);
        let mut por_familia: Vec<&CraftRow> = data
            .mods
            .iter()
            .filter(|linha| linha.fam == data.mods[0].fam && linha.gen == data.mods[0].gen)
            .collect();
        assert!(por_familia.len() > 1, "a família tem vários tiers");
        por_familia.sort_by_key(|linha| std::cmp::Reverse(linha.lvl));
        assert_eq!(tier_of(&tiers, por_familia[0]), 1);
        assert_eq!(tier_of(&tiers, por_familia[1]), 2);
        // Linha que não está no mapa vale T1, como no app em Electron.
        assert_eq!(tier_of(&tiers, &CraftRow::default()), 1);
    }

    #[test]
    fn o_nome_da_essencia_perde_o_nivel() {
        assert_eq!(
            essence_type("Greater Essence of Abrasion"),
            "Essence of Abrasion"
        );
        assert_eq!(
            essence_type("Lesser Essence of Abrasion"),
            "Essence of Abrasion"
        );
        assert_eq!(essence_type("Essence of Abrasion"), "Essence of Abrasion");
    }

    #[test]
    fn as_familias_que_vem_de_essencia_ou_profanacao() {
        let data = arco();
        let (essencia, profanado) = origin_families(&data);
        assert!(!essencia.is_empty());
        assert!(!profanado.is_empty());
        // Alloy não conta como essência.
        let alloys = alloy_materials(&data);
        let do_alloy = alloys[0].row.clone().expect("o alloy tem linha");
        let chave = format!("{}|{}", do_alloy.fam, do_alloy.gen.code());
        assert!(!essencia.contains(&chave) || data.essences.iter().any(|linha| !linha.alloy && linha.fam == do_alloy.fam));
    }

    #[test]
    fn por_que_o_material_nao_serve() {
        let data = arco();
        let novo = novo_item(&data);
        // Exalted precisa de raro.
        let erro = why_not(&novo, &data, moeda("exalt"), &[]).expect("não serve");
        assert_eq!(erro.key, "craft.err.needRare");
        // Transmutação serve.
        assert!(why_not(&novo, &data, moeda("transmute"), &[]).is_none());
        // E conferir não muda o item.
        assert!(novo.mods.is_empty());
    }

    /// Expansão de 02/12/2026: toda classe do índice abre, tem base e modificador, e o índice é a lista embutida.
    #[test]
    fn todas_as_classes_abrem() {
        let indice = index();
        let embutidas = class_slugs();
        let do_indice: Vec<&str> = indice.classes.iter().map(|classe| classe.slug.as_str()).collect();
        let mut a = do_indice.clone();
        let mut b = embutidas.clone();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b, "index.json e a lista embutida têm de ter as mesmas classes");
        for info in &indice.classes {
            let data = class_data_once(&info.slug);
            assert!(!data.bases.is_empty(), "{} sem base", info.slug);
            assert!(data.mods.iter().any(|linha| linha.w > 0.0), "{} sem modificador sorteável", info.slug);
            assert!(data.mods.iter().any(|linha| linha.gen == Side::Prefix), "{} sem prefixo", info.slug);
            assert!(data.mods.iter().any(|linha| linha.gen == Side::Suffix), "{} sem sufixo", info.slug);
            assert_eq!(info.bases as usize, data.bases.len(), "{}", info.slug);
            // Uma transmutação num item novo de nível 82 sempre dá certo.
            let item = CraftItem {
                slug: data.slug.clone(),
                base: data.bases[0].clone(),
                ilvl: 82,
                rarity: Rarity::Normal,
                mods: Vec::new(),
                corrupted: false,
                sockets: max_sockets(data, &data.bases[0]),
                socketed: Vec::new(),
            };
            let mut rnd = lcg();
            assert!(apply(&item, data, moeda("transmute"), &[], &mut rnd).is_ok(), "{}", info.slug);
        }
        assert!(indice.classes.len() >= 13);
    }

    /// O rótulo da classe usa o nome oficial (`names-pt.json`), no idioma do jogo, com os atributos encurtados.
    #[test]
    fn rotulo_da_classe_e_o_nome_do_jogo() {
        let bruto: serde_json::Value =
            serde_json::from_str(include_str!("../../../../assets/data/names-pt.json")).expect("names-pt.json");
        let classes = &bruto["classes"];
        let pt = |en: &str| classes[en].as_str().map(str::to_owned);
        for info in index().classes {
            let en = class_name_en(&info.slug);
            assert!(pt(&en).is_some(), "{en} ({}) sem nome oficial em português", info.slug);
            let rotulo_pt = class_label(&info, true, pt);
            let rotulo_en = class_label(&info, false, pt);
            assert!(rotulo_pt.starts_with(&pt(&en).unwrap_or_default()), "{rotulo_pt}");
            assert!(rotulo_en.starts_with(&en), "{rotulo_en}");
        }
        let info = |slug: &str, attr: &str| CraftClassInfo { slug: slug.into(), attr: attr.into(), ..Default::default() };
        assert_eq!(class_label(&info("Body_Armours_str_dex", "str_dex"), true, pt), "Peitorais (FOR/DES)");
        assert_eq!(class_label(&info("Body_Armours_str_dex", "str_dex"), false, pt), "Body Armours (STR/DEX)");
        assert_eq!(class_label(&info("One_Hand_Maces", ""), true, pt), "Maças de Uma Mão");
        assert_eq!(class_name_en("Gloves_dex_int"), "Gloves");
    }

    // ─────────────────── tipos de modificador dentro da mesma família ───────────────────

    fn classe(slug: &str) -> CraftClassData {
        class_data_once(slug).clone()
    }

    /// A linha pelo texto em inglês. Até a importação de 11/12/2026 os testes a achavam pelo id do jogo
    /// (`FireDamagePrefixOnWeapon3`), que o PoE2DB deixou de mostrar: o id de agora é montado pelo importador.
    fn linha<'d>(data: &'d CraftClassData, en: &str) -> &'d CraftRow {
        data.mods.iter().find(|linha| linha.en == en).unwrap_or_else(|| panic!("{en} em {}", data.slug))
    }

    /// Os tipos da pool com aquela família, pelo texto do tier mais alto.
    fn tipos_da_familia(grupos: &[PoolGroup], fam: &str) -> Vec<String> {
        let mut textos: Vec<String> = grupos
            .iter()
            .filter(|grupo| grupo.fam == fam)
            .map(|grupo| generic_text(&grupo.rows[0].0, ModLang::En))
            .collect();
        textos.sort();
        textos
    }

    /// Na varinha, o nível de todos os feitiços e o dos feitiços de Fogo, Frio, Raio, Caos e Físico dividem a família
    /// `IncreaseSocketedGemLevel` (prefixos desde a 1.0 do jogo). Até 02/12/2026 a pool juntava os tipos de uma família
    /// numa linha só, com o texto de um deles. (Até a 0.5 o exemplo era a `WeaponDamageTypePrefix`, o dano por tipo da
    /// varinha, que a 1.0 tirou.)
    #[test]
    fn cada_tipo_da_familia_tem_a_propria_linha_na_pool() {
        const FAMILIA: &str = "IncreaseSocketedGemLevel";
        let data = classe("Wands");
        let item = CraftItem { mods: Vec::new(), ..novo_item(&data) };
        let (grupos, total) = pool_groups(&item, &data, PoolOpts { rarity: Some(Rarity::Magic), ..PoolOpts::default() });
        assert_eq!(
            tipos_da_familia(&grupos, FAMILIA),
            [
                "+# to Level of all Chaos Spell Skills",
                "+# to Level of all Cold Spell Skills",
                "+# to Level of all Fire Spell Skills",
                "+# to Level of all Lightning Spell Skills",
                "+# to Level of all Physical Spell Skills",
                "+# to Level of all Spell Skills",
            ]
        );
        for grupo in grupos.iter().filter(|grupo| grupo.fam == FAMILIA) {
            let texto = generic_text(&grupo.rows[0].0, ModLang::En);
            let tiers = if texto == "+# to Level of all Spell Skills" { 3 } else { 4 };
            assert_eq!(grupo.rows.len(), tiers, "os tiers de {}", grupo.key);
            assert!(grupo.rows.iter().all(|(linha, _)| generic_text(linha, ModLang::En) == texto), "um texto por linha");
        }
        // A soma dos tipos é a chance que a família inteira tinha.
        let da_familia: f64 = data.mods.iter().filter(|l| l.fam == FAMILIA && l.lvl <= 82).map(|l| l.w).sum::<f64>() / total;
        let somada: f64 = grupos.iter().filter(|g| g.fam == FAMILIA).map(|g| g.chance).sum();
        assert!((somada - da_familia).abs() < 1e-12, "{somada} ≠ {da_familia}");

        // As outras famílias com mais de um tipo, uma classe de cada.
        let tipos = |slug: &str, fam: &str| {
            let data = classe(slug);
            let item = CraftItem { mods: Vec::new(), ..novo_item(&data) };
            tipos_da_familia(&pool_groups(&item, &data, PoolOpts::default()).0, fam).len()
        };
        assert_eq!(tipos("Amulets", "IncreaseSocketedGemLevel"), 5, "Spell, Minion, Melee, Projectile e, desde a 1.0, Trap");
        assert_eq!(tipos("Belts", "BeltFlaskRecoveryRate"), 2, "Life e Mana");
        assert_eq!(tipos("Body_Armours_str", "ReducedAilmentDuration"), 3, "Bleeding, Poison e Ignite");
        assert_eq!(tipos("Staves", "IncreaseSocketedGemLevel"), 6);
        // Mesmo tipo com texto que muda de tier para tier continua um só.
        assert_eq!(tipos("Crossbows", "AdditionalAmmo"), 1, "Loads an additional bolt / Loads 2 additional bolts");
    }

    /// O jogo não deixa dois modificadores da mesma família: com o nível dos feitiços de Fogo no item, os outros tipos
    /// da família ficam com chance 0, e só o de Fogo diz "no item".
    #[test]
    fn o_tipo_no_item_bloqueia_os_irmaos_da_familia() {
        let data = classe("Wands");
        let fogo = linha(&data, "+1 to Level of all Fire Spell Skills").clone();
        let mut item = novo_item(&data);
        // Raro: ainda há vaga de prefixo, então o que zera os irmãos é a família, não a falta de vaga.
        item.rarity = Rarity::Rare;
        item.mods.push(CraftMod {
            uid: new_uid(),
            vals: Vec::new(),
            row: fogo.clone(),
            src: ModSource::Explicit,
            fractured: false,
            unrevealed: false,
            altered: false,
            lord: None,
            min_lvl: 0,
            forgemark: None,
        });
        let (grupos, _) = pool_groups(&item, &data, PoolOpts::default());
        let da_familia: Vec<&PoolGroup> = grupos.iter().filter(|grupo| grupo.fam == "IncreaseSocketedGemLevel").collect();
        assert_eq!(da_familia.len(), 6);
        for grupo in da_familia {
            assert_eq!(grupo.chance, 0.0, "{} não pode sair", grupo.key);
            assert_eq!(grupo.on_item, grupo.key == mod_type(&fogo), "{}", grupo.key);
        }
        assert!(
            grupos.iter().any(|grupo| grupo.gen == Side::Prefix && grupo.chance > 0.0),
            "os prefixos de outras famílias continuam na pool"
        );
    }

    /// O tier é contado dentro do tipo, como no PoE2DB.
    #[test]
    fn o_tier_e_contado_por_tipo() {
        let tier = |slug: &str, en: &str| {
            let data = classe(slug);
            tier_of(&tier_map(&data), linha(&data, en))
        };
        // Cinto: o Mana vai até o nível 63 e o Life até o 75. Pela família, o Mana T1 saía T3.
        assert_eq!(tier("Belts", "(35—40)% increased Flask Mana Recovery rate"), 1);
        assert_eq!(tier("Belts", "(5—10)% increased Flask Mana Recovery rate"), 6);
        assert_eq!(tier("Belts", "(35—40)% increased Flask Life Recovery rate"), 1);
        // Amuleto: o +1 Minion (nível 5) é T3, como o +1 Spell (nível 10). Pela família, saía T4.
        assert_eq!(tier("Amulets", "+1 to Level of all Minion Skills"), 3);
        assert_eq!(tier("Amulets", "+1 to Level of all Spell Skills"), 3);
        assert_eq!(tier("Amulets", "+3 to Level of all Spell Skills"), 1);
        // Cajado (os números da 1.0 do jogo): Spell tem 4 tiers e Fire Spell, 5.
        assert_eq!(tier("Staves", "+4 to Level of all Spell Skills"), 1);
        assert_eq!(tier("Staves", "+1 to Level of all Spell Skills"), 4);
        assert_eq!(tier("Staves", "+5 to Level of all Fire Spell Skills"), 1);
        assert_eq!(tier("Staves", "+1 to Level of all Fire Spell Skills"), 5);
        // A essência (+3 Spell, nível 72) fica entre o T1 (78) e o T2 (55) sem empurrar os tiers da moeda.
        let cajado = classe("Staves");
        let essencia = cajado
            .essences
            .iter()
            .find(|linha| linha.en == "+3 to Level of all Spell Skills")
            .expect("a essência do cajado está nos dados");
        assert_eq!(essencia.lvl, 72);
        assert_eq!(tier_of(&tier_map(&cajado), essencia), 2);
        // Besta: "Loads 2 additional bolts" é o T1 de "Loads an additional bolt".
        assert_eq!(tier("Crossbows", "Loads 2 additional bolts"), 1);
        assert_eq!(tier("Crossbows", "Loads an additional bolt"), 2);
    }

    /// O tipo calculado na abertura é o mesmo que sai de uma linha montada à mão.
    #[test]
    fn o_tipo_vem_pronto_e_e_o_mesmo_da_conta() {
        let data = classe("Wands");
        let fogo = linha(&data, "+2 to Level of all Fire Spell Skills");
        assert!(!fogo.kind.is_empty(), "class_data preenche o tipo");
        let sem = CraftRow { kind: String::new(), ..fogo.clone() };
        assert_eq!(mod_type(&sem), mod_type(fogo));
        assert_eq!(mod_type(fogo), mod_type(linha(&data, "+4 to Level of all Fire Spell Skills")), "outro tier, mesmo tipo");
        let frio = linha(&data, "+2 to Level of all Cold Spell Skills");
        assert_eq!(fogo.fam, frio.fam);
        assert_ne!(mod_type(fogo), mod_type(frio), "mesma família, outro tipo");
        let todas_preenchidas = data
            .essences
            .iter()
            .chain(&data.desecrated)
            .chain(&data.alloys)
            .chain(data.sources.iter().flat_map(|fonte| &fonte.rows))
            .all(|linha| !linha.kind.is_empty());
        assert!(todas_preenchidas, "essências, profanados, ligas e outras fontes também");
    }

    /// Tier de número fixo não tem faixa: até 09/12/2026 o tipo saía com o número do primeiro tier na pool da bancada,
    /// na busca do Planejador e nas chances (`+4 to Level of all Spell Skills` na varinha).
    #[test]
    fn o_numero_que_muda_de_um_tier_para_outro_vira_cerquilha() {
        let data = classe("Wands");
        let item = CraftItem { mods: Vec::new(), ..novo_item(&data) };
        let (grupos, _) = pool_groups(&item, &data, PoolOpts::default());
        let magia = grupos
            .iter()
            .find(|grupo| grupo.rows[0].0.en.ends_with("to Level of all Spell Skills"))
            .expect("a varinha tem +# to Level of all Spell Skills");
        assert!(magia.rows.len() > 1, "vários tiers");
        for (linha, _) in &magia.rows {
            assert_eq!(generic_text(linha, ModLang::En), "+# to Level of all Spell Skills");
            assert_eq!(generic_text(linha, ModLang::Pt), "+# ao nível de todas as habilidades de magia");
        }
        // A essência do mesmo tipo também (na 1.0 do jogo, +2 na varinha).
        let essencia = data.essences.iter().find(|linha| linha.en == "+2 to Level of all Spell Skills").expect("essência");
        assert_eq!(generic_text(essencia, ModLang::En), "+# to Level of all Spell Skills");
        // E a busca do Planejador, que mostra o texto do melhor tier do tipo.
        let opcoes = plan::target_options(&data, 82);
        let opcao = opcoes
            .iter()
            .find(|o| !o.best.en.contains('\n') && o.best.en.ends_with("to Level of all Spell Skills"))
            .expect("no Planejador");
        assert_eq!(generic_text(&opcao.best, ModLang::En), "+# to Level of all Spell Skills");
        // Número que é o único do tipo fica: o Alloy tem um tier só.
        let alloy = data.alloys.iter().find(|linha| linha.en.contains("to Level of all Spell Skills")).expect("alloy");
        assert_eq!(generic_text(alloy, ModLang::En), "+# to maximum Mana\n+1 to Level of all Spell Skills");
        // Na aljava, +1 é o único tier.
        let aljava = classe("Quivers");
        let projetil = aljava.mods.iter().find(|linha| linha.en.ends_with("Projectile Skills")).expect("aljava");
        assert_eq!(generic_text(projetil, ModLang::En), "+1 to Level of all Projectile Skills");
        // Número solto e faixa juntos: "Adds 1 to (4—6)" e "Adds (1—2) to (20—30)".
        let arco = classe("Bows");
        let um_a = arco.mods.iter().find(|linha| linha.en == "Adds 1 to (4—6) Lightning Damage").expect("arco");
        assert_eq!(generic_text(um_a, ModLang::En), "Adds # to # Lightning Damage");
        assert_eq!(generic_text(um_a, ModLang::Pt), "Adiciona de # a # de dano elétrico");
        // Tiers com quantidades diferentes de números: todo número vira `#`, no texto do tier com mais números.
        let besta = classe("Crossbows");
        for texto in ["Loads an additional bolt", "Loads 2 additional bolts"] {
            let linha = besta.mods.iter().find(|linha| linha.en == texto).expect("besta");
            assert_eq!(generic_text(linha, ModLang::En), "Loads # additional bolts");
            assert_eq!(generic_text(linha, ModLang::Pt), "Carrega # setas adicionais");
        }
        // Singular num tier e plural no outro: o texto do tier de nível mais alto.
        let elmo = classe("Helmets_dex");
        let raiva = rows(&elmo).find(|linha| linha.en == "Inherent Rage loss starts 1 second later").expect("elmo");
        assert_eq!(generic_text(raiva, ModLang::En), "Inherent Rage loss starts # seconds later");
    }

    /// Em toda classe, todos os tiers de um tipo mostram o mesmo texto, nos dois idiomas.
    #[test]
    fn um_texto_por_tipo_em_toda_classe() {
        for slug in class_slugs() {
            let data = class_data_once(slug);
            let mut por_tipo: HashMap<&str, (String, String)> = HashMap::new();
            for linha in rows(data) {
                let textos = (generic_text(linha, ModLang::En), generic_text(linha, ModLang::Pt));
                let primeiro = por_tipo.entry(linha.kind.as_str()).or_insert_with(|| textos.clone());
                assert_eq!(*primeiro, textos, "{slug}: {}", linha.en);
            }
        }
    }

    // ───────────────────────────── o Bloodvial ─────────────────────────────

    fn posto(linha: &CraftRow) -> CraftMod {
        CraftMod {
            uid: new_uid(),
            row: linha.clone(),
            vals: Vec::new(),
            src: ModSource::Explicit,
            fractured: false,
            unrevealed: false,
            altered: false,
            lord: None,
            min_lvl: 0,
            forgemark: None,
        }
    }

    /// Um item raro de nível 82 com os primeiros prefixos e sufixos da pool da classe, um por família.
    fn raro_de(data: &CraftClassData, prefixos: usize, sufixos: usize) -> CraftItem {
        let mut familias: HashSet<&str> = HashSet::new();
        let mut mods = Vec::new();
        for (lado, quantos) in [(Side::Prefix, prefixos), (Side::Suffix, sufixos)] {
            let antes = mods.len();
            for linha in data.mods.iter().filter(|linha| linha.gen == lado && linha.w > 0.0 && linha.lvl <= 82) {
                if mods.len() - antes < quantos && !linha.fam.is_empty() && familias.insert(linha.fam.as_str()) {
                    mods.push(posto(linha));
                }
            }
            assert_eq!(mods.len() - antes, quantos, "{}: a pool tem esse tanto de famílias", data.slug);
        }
        CraftItem {
            slug: data.slug.clone(),
            base: data.bases[0].clone(),
            ilvl: 82,
            rarity: Rarity::Rare,
            mods,
            corrupted: false,
            sockets: 0,
            socketed: Vec::new(),
        }
    }

    fn bloodvial(data: &CraftClassData, dono: &str) -> Material {
        bloodvial_materials(data).into_iter().find(|material| material.vial == Some(dono)).expect("o Bloodvial serve na classe")
    }

    /// Cada classe tem os Bloodvials do tipo dela, como o texto de cada um diz no jogo: o de Komaki em arma, o de Eldra
    /// em armadura, o de Rithva em amuleto ou anel e o de Sevira em amuleto ou cinto. Desde a 1.0.1 do jogo (PoE2DB,
    /// 26/12/2026), o de Eldra também tem Bloodmarks em escudo, broquel e foco, e o cetro tem os do de Komaki: só a
    /// aljava e os jewels ficam sem. E toda linha de Bloodmark tem dono conhecido: sem dono, nenhum Bloodvial a daria.
    #[test]
    fn cada_classe_tem_os_bloodvials_do_tipo_dela() {
        let sem = ["Quivers"];
        let de_armadura =
            ["Body_Armours", "Boots", "Gloves", "Helmets", "Bucklers", "Foci", "Tower_Shields", "Targes", "Crest_Shields"];
        for slug in class_slugs() {
            let data = class_data_once(slug);
            let esperado: &[&str] = match slug {
                "Rings" => &["rithva"],
                "Amulets" => &["rithva", "sevira"],
                "Belts" => &["sevira"],
                _ if sem.contains(&slug) || is_jewel(slug) => &[],
                _ if de_armadura.iter().any(|tipo| slug.starts_with(tipo)) => &["eldra"],
                _ => &["komaki"],
            };
            let materiais = bloodvial_materials(data);
            let donos: Vec<&str> = materiais.iter().filter_map(|material| material.vial).collect();
            assert_eq!(donos, esperado, "{slug}");
            for material in &materiais {
                let dono = material.vial.expect("tem dono");
                assert_eq!(material.id, format!("bloodvial:{dono}"));
                assert_eq!(material.action, Action::Bloodmark);
                assert_eq!(material.min_lvl, 65, "{slug}: os Bloodmarks são todos de nível 65");
                assert!(BLOODVIALS.iter().any(|(de, nome)| *de == dono && *nome == material.name));
                assert!(!bloodmark_rows(data, dono).is_empty());
            }
            for fonte in data.sources.iter().filter(|fonte| fonte.id == "bloodmark") {
                for linha in &fonte.rows {
                    assert_eq!(linha.gen, Side::Suffix, "{slug}: {}", linha.en);
                    assert!(
                        !linha.vials.is_empty() && linha.vials.iter().all(|dono| BLOODVIALS.iter().any(|(de, _)| de == dono)),
                        "{slug}: {} com dono {:?}",
                        linha.en,
                        linha.vials
                    );
                }
            }
        }
    }

    /// No amuleto servem dois Bloodvials, e cada um dá os Bloodmarks dele: duas habilidades saem dos dois, o resto é
    /// de um só.
    #[test]
    fn no_amuleto_cada_bloodvial_da_os_bloodmarks_dele() {
        let data = classe("Amulets");
        let textos = |dono: &str| -> Vec<&str> { bloodmark_rows(&data, dono).into_iter().map(|linha| linha.en.as_str()).collect() };
        let (rithva, sevira) = (textos("rithva"), textos("sevira"));
        assert_eq!((rithva.len(), sevira.len()), (6, 5));
        let dos_dois: Vec<&&str> = rithva.iter().filter(|texto| sevira.contains(texto)).collect();
        assert_eq!(dos_dois, [&"Grants Skill: Unleash", &"Grants Skill: Impurity"]);
        assert!(rithva.contains(&"Grants Skill: Spellslinger") && !sevira.contains(&"Grants Skill: Spellslinger"));
        assert!(sevira.contains(&"Gain 1 Darkness on Hit with Chaos Skills") && !rithva.contains(&"Gain 1 Darkness on Hit with Chaos Skills"));
        // O que sai de cada um é sempre da lista dele.
        let item = raro_de(&data, 1, 2);
        let mut rnd = lcg();
        for dono in ["rithva", "sevira"] {
            let material = bloodvial(&data, dono);
            for _ in 0..40 {
                let ApplyResult::Ok { added, .. } = apply(&item, &data, &material, &[], &mut rnd) else { panic!("{dono} serve") };
                assert!(textos(dono).contains(&added[0].row.en.as_str()), "{dono}: {}", added[0].row.en);
            }
        }
    }

    /// O Bloodvial troca o sufixo que o jogador escolheu por um Bloodmark, no mesmo lugar e já fraturado; o resto do item
    /// fica como estava. Depois disso o item tem um fraturado e não aceita outro Bloodvial.
    #[test]
    fn o_bloodvial_troca_o_sufixo_escolhido_por_um_bloodmark_fraturado() {
        let data = anel();
        let item = raro_de(&data, 2, 3);
        let material = bloodvial(&data, "rithva");
        let mut rnd = lcg();
        assert_eq!(bloodmark_targets(&item), [2, 3, 4], "os três sufixos");

        for &posicao in &[2_usize, 3, 4] {
            let alvo = item.mods[posicao].uid;
            let ApplyResult::Ok { item: depois, added, removed, rerolled } = apply_on(&item, &data, &material, &[], Some(alvo), &mut rnd) else {
                panic!("o Bloodvial serve num raro com sufixo");
            };
            assert!(!rerolled);
            assert_eq!(removed.iter().map(|m| m.uid).collect::<Vec<_>>(), [alvo]);
            assert_eq!(added.len(), 1);
            assert_eq!(depois.mods.len(), item.mods.len());
            assert_eq!(depois.rarity, Rarity::Rare);
            let novo = &depois.mods[posicao];
            assert_eq!(novo.uid, added[0].uid, "entra no lugar do que saiu");
            assert!(novo.fractured && novo.src == ModSource::Bloodforged && !novo.unrevealed);
            assert!(novo.row.id.starts_with("bloodmark:") && novo.row.vials.iter().any(|dono| dono == "rithva"));
            assert_eq!(novo.row.gen, Side::Suffix);
            for (k, antigo) in item.mods.iter().enumerate().filter(|(k, _)| *k != posicao) {
                assert_eq!(&depois.mods[k], antigo, "o resto não muda");
            }
            // Um Bloodmark só por item, e nada de marcar item que já tem fraturado.
            assert_eq!(apply(&depois, &data, &material, &[], &mut rnd).key(), Some("craft.err.alreadyFractured"));
            assert!(bloodmark_targets(&depois).len() == 2, "o Bloodmark não é sufixo que se troque");
        }

        // O prefixo não é alvo: a escolha tem de ser um sufixo.
        let prefixo = item.mods[0].uid;
        assert_eq!(apply_on(&item, &data, &material, &[], Some(prefixo), &mut rnd).key(), Some("craft.err.bloodmarkPick"));
        assert_eq!(apply_on(&item, &data, &material, &[], Some(u64::MAX), &mut rnd).key(), Some("craft.err.bloodmarkPick"));

        // Sem escolha (as chances e o "serve agora?"), qualquer um dos sufixos pode sair.
        let mut saiu: HashSet<u64> = HashSet::new();
        for _ in 0..60 {
            let ApplyResult::Ok { removed, .. } = apply(&item, &data, &material, &[], &mut rnd) else { panic!("serve") };
            saiu.insert(removed[0].uid);
        }
        assert_eq!(saiu.len(), 3);
        assert!(why_not(&item, &data, &material, &[]).is_none());
    }

    /// O que o Bloodvial recusa: item sem sufixo que possa sair, item com modificador fraturado, item de nível abaixo
    /// do dos Bloodmarks e item corrompido.
    #[test]
    fn o_bloodvial_recusa_o_que_nao_pode_marcar() {
        let data = anel();
        let material = bloodvial(&data, "rithva");
        let mut rnd = lcg();
        let erro = |item: &CraftItem| apply(item, &data, &material, &[], &mut lcg());

        let so_prefixos = raro_de(&data, 2, 0);
        assert_eq!(erro(&so_prefixos).key(), Some("craft.err.bloodmarkNoSuffix"));
        let normal = CraftItem { rarity: Rarity::Normal, mods: Vec::new(), ..so_prefixos.clone() };
        assert_eq!(erro(&normal).key(), Some("craft.err.bloodmarkNoSuffix"));

        let item = raro_de(&data, 2, 2);
        let mut com_fraturado = item.clone();
        com_fraturado.mods[0].fractured = true;
        assert_eq!(erro(&com_fraturado).key(), Some("craft.err.alreadyFractured"));

        // O sufixo fraturado e o profanado por revelar não são alvo.
        let mut por_revelar = raro_de(&data, 2, 1);
        por_revelar.mods[2].unrevealed = true;
        assert_eq!(erro(&por_revelar).key(), Some("craft.err.bloodmarkNoSuffix"));

        let baixo = CraftItem { ilvl: 64, ..item.clone() };
        assert_eq!(erro(&baixo), ApplyResult::Err(ApplyError { key: "craft.err.ilvlLow", n: Some(65) }));
        assert!(apply(&CraftItem { ilvl: 65, ..item.clone() }, &data, &material, &[], &mut rnd).is_ok());

        let corrompido = CraftItem { corrupted: true, ..item.clone() };
        assert_eq!(erro(&corrompido).key(), Some("craft.err.corrupted"));

        // O material sem dono (não devia existir) não derruba nada.
        let sem_dono = Material { vial: None, ..material.clone() };
        assert_eq!(apply(&item, &data, &sem_dono, &[], &mut rnd).key(), Some("craft.err.noPool"));
    }

    /// O Bloodmark respeita a família, como todo modificador: o "+ nível das gemas de Warcry" do amuleto divide a
    /// família com o "+ nível das habilidades" comum, então não entra enquanto o item tiver um desses — a não ser que
    /// seja ele o sufixo que sai.
    #[test]
    fn o_bloodmark_nao_repete_familia_do_item() {
        let data = classe("Amulets");
        let material = bloodvial(&data, "rithva");
        let da_familia = data
            .mods
            .iter()
            .find(|linha| linha.fam == "IncreaseSocketedGemLevel" && linha.gen == Side::Suffix && linha.w > 0.0 && linha.lvl <= 82)
            .expect("o amuleto tem o sufixo de nível de habilidades");
        let outro = data
            .mods
            .iter()
            .find(|linha| linha.gen == Side::Suffix && linha.w > 0.0 && linha.lvl <= 82 && linha.fam != "IncreaseSocketedGemLevel" && !linha.fam.is_empty())
            .expect("outro sufixo");
        let item = CraftItem { mods: vec![posto(da_familia), posto(outro)], ..raro_de(&data, 0, 0) };
        let warcry = |pool: &[&CraftRow]| pool.iter().any(|linha| linha.fam == "IncreaseSocketedGemLevel");

        assert_eq!(bloodforged_pool(&raro_de(&data, 0, 0), &data, "rithva").len(), 6, "item vazio: os seis do Rithva");
        assert!(!warcry(&bloodforged_pool(&item, &data, "rithva")));
        let mut rnd = lcg();
        // Trocando o outro sufixo, o de Warcry nunca sai; trocando o da família, pode sair.
        let (mut saiu_no_outro, mut saiu_no_da_familia) = (false, false);
        for _ in 0..80 {
            let ApplyResult::Ok { added, .. } = apply_on(&item, &data, &material, &[], Some(item.mods[1].uid), &mut rnd) else { panic!("serve") };
            saiu_no_outro |= added[0].row.fam == "IncreaseSocketedGemLevel";
            let ApplyResult::Ok { added, .. } = apply_on(&item, &data, &material, &[], Some(item.mods[0].uid), &mut rnd) else { panic!("serve") };
            saiu_no_da_familia |= added[0].row.fam == "IncreaseSocketedGemLevel";
        }
        assert!(!saiu_no_outro && saiu_no_da_familia);
        // Abaixo do nível dos Bloodmarks a pool é vazia.
        assert!(bloodforged_pool(&CraftItem { ilvl: 64, ..item }, &data, "rithva").is_empty());
    }

    /// Em toda classe com Bloodmark, todo Bloodvial dela serve num raro com sufixo e põe um Bloodmark dele.
    #[test]
    fn todo_bloodvial_serve_na_classe_dele() {
        let mut usados = 0;
        for slug in class_slugs() {
            let data = class_data_once(slug);
            let mut rnd = lcg();
            for material in bloodvial_materials(data) {
                let item = raro_de(data, 1, 2);
                let ApplyResult::Ok { item: depois, added, .. } = apply(&item, data, &material, &[], &mut rnd) else {
                    panic!("{slug}: {} tem de servir", material.name);
                };
                assert!(added[0].fractured && depois.mods.iter().filter(|m| m.fractured).count() == 1, "{slug}");
                assert!(!mod_text(&added[0], ModLang::Pt).is_empty(), "{slug}: sem português, o texto sai em inglês");
                usados += 1;
            }
        }
        // 46 classes com Bloodmark (as 40 de antes e, desde a 1.0.1 do jogo, os três escudos, o broquel, o foco e o
        // cetro), e o amuleto tem dois Bloodvials.
        assert_eq!(usados, 47);
    }

    // ───────────────────────────── os Forgemarks ─────────────────────────────

    fn forgemark(data: &CraftClassData, marca: Forgemark) -> Material {
        forgemark_materials(data).into_iter().find(|material| material.mark == Some(marca)).expect("a moeda serve na classe")
    }

    /// Toda classe tem as quatro moedas de Forgemark do lugar dela, como o texto de cada uma diz: os Irons e a Sanguar
    /// Resin em arma ou aljava, as Hides e a Sanguar Thread em armadura ou cinto (escudo, broquel e foco contam como
    /// armadura), os Golds e o Sanguar Oil em amuleto ou anel. O jewel tem outra conta: só o Raw
    /// Bloodstone ([`o_jewel_tem_so_os_materiais_dele`]).
    #[test]
    fn cada_classe_tem_os_forgemarks_do_lugar_dela() {
        let armadura = ["Body_Armours", "Boots", "Gloves", "Helmets"];
        for slug in class_slugs().into_iter().filter(|slug| !is_jewel(slug)) {
            let data = class_data_once(slug);
            let esperado = match slug {
                "Rings" | "Amulets" => ["Vermilion Gold", "Auric Gold", "Eternal Gold", "Sanguar Oil"],
                "Belts" | "Tower_Shields" | "Targes" | "Crest_Shields" | "Bucklers" | "Foci" => {
                    ["Scarlet Hide", "Incurable Hide", "Undying Hide", "Sanguar Thread"]
                }
                _ if armadura.iter().any(|tipo| slug.starts_with(tipo)) => {
                    ["Scarlet Hide", "Incurable Hide", "Undying Hide", "Sanguar Thread"]
                }
                _ => ["Crimson Iron", "Sanguine Iron", "Sovereign Iron", "Sanguar Resin"],
            };
            let materiais = forgemark_materials(data);
            let nomes: Vec<&str> = materiais.iter().map(|material| material.name.as_str()).collect();
            assert_eq!(nomes, esperado, "{slug}");
            let marcas: Vec<_> = materiais.iter().map(|material| (material.mark, material.min_lvl, material.max_ilvl)).collect();
            assert_eq!(
                marcas,
                [
                    (Some(Forgemark::Normal), 0, None),
                    (Some(Forgemark::Greater), 35, None),
                    (Some(Forgemark::Perfect), 50, None),
                    (Some(Forgemark::Upgrading), 0, Some(35)),
                ],
                "{slug}"
            );
            assert!(materiais.iter().all(|material| material.action == Action::Forgemark && material.id.starts_with("forgemark:")));
        }
        assert_eq!(forgemark_materials(&anel())[0].id, "forgemark:vermilion-gold");
    }

    /// A moeda de Forgemark tira o modificador escolhido, de qualquer lado, e põe a marca na vaga dele, com o texto que o
    /// jogo escreve nas duas línguas. Não há limite de marcas, mas a marca não se marca de novo.
    #[test]
    fn a_forgemark_toma_o_lugar_do_modificador_escolhido() {
        let data = anel();
        let item = raro_de(&data, 2, 2);
        let material = forgemark(&data, Forgemark::Greater);
        let mut rnd = lcg();
        assert_eq!(forgemark_targets(&item, &data, Forgemark::Greater), [0, 1, 2, 3], "os dois lados");

        let alvo = item.mods[0].uid;
        let ApplyResult::Ok { item: marcado, added, removed, rerolled } = apply_on(&item, &data, &material, &[], Some(alvo), &mut rnd) else {
            panic!("a moeda serve num raro");
        };
        assert!(!rerolled);
        assert_eq!(removed.iter().map(|m| m.uid).collect::<Vec<_>>(), [alvo]);
        let vaga = &marcado.mods[0];
        assert_eq!(vaga.uid, added[0].uid, "entra no lugar do que saiu");
        assert!(is_mark_slot(vaga) && vaga.forgemark == Some(Forgemark::Greater) && !vaga.fractured);
        assert_eq!(vaga.row.gen, Side::Prefix, "fica do lado do que saiu");
        assert_eq!(mod_text(vaga, ModLang::En), "Greater Forgemark (Jewellery)");
        assert_eq!(mod_text(vaga, ModLang::Pt), "Marca da Forja Maior (Pedrarias)");
        assert_eq!(&marcado.mods[1..], &item.mods[1..], "o resto não muda");
        assert!(has_forgemarks(&marcado));

        // Outra marca, no sufixo: a primeira já não é alvo.
        assert_eq!(forgemark_targets(&marcado, &data, Forgemark::Normal), [1, 2, 3]);
        let normal = forgemark(&data, Forgemark::Normal);
        let ApplyResult::Ok { item: duas, .. } = apply_on(&marcado, &data, &normal, &[], Some(item.mods[3].uid), &mut rnd) else {
            panic!("não há limite de marcas");
        };
        assert_eq!(duas.mods.iter().filter(|m| is_mark_slot(m)).count(), 2);
        assert_eq!(mod_text(&duas.mods[3], ModLang::En), "Forgemark (Jewellery)");
        assert_eq!(apply_on(&marcado, &data, &normal, &[], Some(vaga.uid), &mut rnd).key(), Some("craft.err.forgemarkPick"));

        // Sem escolha (as chances e o "serve agora?"), qualquer um pode ser marcado.
        let mut saiu: HashSet<u64> = HashSet::new();
        for _ in 0..80 {
            let ApplyResult::Ok { removed, .. } = apply(&item, &data, &normal, &[], &mut rnd) else { panic!("serve") };
            saiu.insert(removed[0].uid);
        }
        assert_eq!(saiu.len(), 4);
    }

    /// Com marca à espera da reforja, só servem mais moedas de Forgemark e as runas: as outras moedas, o Bloodvial e o
    /// "pôr no item" da Pool recusam, porque não se sabe o que fazem com o item marcado.
    #[test]
    fn com_marca_a_espera_so_servem_forgemarks() {
        let data = anel();
        let item = raro_de(&data, 2, 2);
        let mut rnd = lcg();
        let ApplyResult::Ok { item: marcado, .. } = apply(&item, &data, &forgemark(&data, Forgemark::Normal), &[], &mut rnd) else {
            panic!("serve");
        };
        for id in ["chaos", "exalt", "annul", "divine", "fracture"] {
            assert_eq!(apply(&marcado, &data, moeda(id), &[], &mut rnd).key(), Some("craft.err.forgemarkPending"), "{id}");
        }
        assert_eq!(apply(&marcado, &data, &bloodvial(&data, "rithva"), &[], &mut rnd).key(), Some("craft.err.forgemarkPending"));
        let livre = data.mods.iter().find(|linha| linha.w > 0.0 && linha.lvl <= 82 && !marcado.mods.iter().any(|m| m.row.fam == linha.fam));
        assert_eq!(add_manual(&marcado, livre.expect("uma linha livre"), &mut rnd).key(), Some("craft.err.forgemarkPending"));
        assert!(apply(&marcado, &data, &forgemark(&data, Forgemark::Perfect), &[], &mut rnd).is_ok());
    }

    /// A reforja troca cada marca por um modificador fraturado do mesmo lado, de família que o item não tem, com o nível
    /// mínimo da marca (ou o tier mais alto do tipo, quando nenhum chega lá). Depois o item tem fraturados e não aceita
    /// marca nova.
    #[test]
    fn a_reforja_troca_as_marcas_por_fraturados() {
        let data = anel();
        let item = raro_de(&data, 2, 2);
        let perfeita = forgemark(&data, Forgemark::Perfect);
        let mut rnd = lcg();
        assert_eq!(reforge(&item, &data, &mut rnd).key(), Some("craft.err.noForgemark"));
        for _ in 0..40 {
            let ApplyResult::Ok { item: um, .. } = apply_on(&item, &data, &perfeita, &[], Some(item.mods[1].uid), &mut rnd) else { panic!() };
            let ApplyResult::Ok { item: marcado, .. } = apply_on(&um, &data, &perfeita, &[], Some(item.mods[2].uid), &mut rnd) else { panic!() };
            let ApplyResult::Ok { item: depois, added, removed, rerolled } = reforge(&marcado, &data, &mut rnd) else {
                panic!("a reforja serve no item marcado");
            };
            assert!(!rerolled && removed.is_empty(), "a vaga da marca não era um modificador");
            assert_eq!(added.len(), 2);
            assert!(!has_forgemarks(&depois));
            assert_eq!(depois.mods.len(), 4);
            for (posicao, lado) in [(1, Side::Prefix), (2, Side::Suffix)] {
                let novo = &depois.mods[posicao];
                assert!(novo.fractured && novo.forgemark.is_none() && novo.src == ModSource::Explicit);
                assert_eq!(novo.row.gen, lado, "do lado da marca");
                assert!(novo.row.w > 0.0 && novo.row.lvl <= item.ilvl);
                let topo = data
                    .mods
                    .iter()
                    .filter(|linha| linha.w > 0.0 && linha.lvl <= item.ilvl && mod_type(linha) == mod_type(&novo.row))
                    .map(|linha| linha.lvl)
                    .max()
                    .unwrap_or_default();
                assert!(novo.row.lvl >= 50 || (topo < 50 && novo.row.lvl == topo), "{} é de nível {}", novo.row.en, novo.row.lvl);
            }
            assert_eq!((depois.mods[0].uid, depois.mods[3].uid), (item.mods[0].uid, item.mods[3].uid), "o resto fica");
            let familias: HashSet<&str> = depois.mods.iter().map(|m| m.row.fam.as_str()).collect();
            assert_eq!(familias.len(), 4, "uma família por modificador");
            assert_eq!(apply(&depois, &data, &perfeita, &[], &mut rnd).key(), Some("craft.err.alreadyFractured"));
        }
    }

    /// A marca de subir tier fica no próprio modificador, e a reforja o troca pelo tier de cima, sem fraturar. Só em
    /// item de nível até 35, e só no modificador que tem tier acima.
    #[test]
    fn a_marca_de_subir_tier_sobe_um_tier_na_reforja() {
        let data = anel();
        let tiers = tier_map(&data);
        let subir = forgemark(&data, Forgemark::Upgrading);
        let baixo = data
            .mods
            .iter()
            .find(|linha| linha.w > 0.0 && linha.lvl <= 20 && upgraded_row(&data, linha).is_some())
            .expect("o anel tem modificador de nível baixo com tier acima");
        let item = CraftItem { ilvl: 30, rarity: Rarity::Magic, mods: vec![posto(baixo)], ..raro_de(&data, 0, 0) };
        let mut rnd = lcg();
        let ApplyResult::Ok { item: marcado, added, removed, .. } = apply(&item, &data, &subir, &[], &mut rnd) else {
            panic!("serve num item de nível 30");
        };
        assert!(added.is_empty() && removed.is_empty());
        assert_eq!(marcado.mods[0].uid, item.mods[0].uid, "o modificador fica");
        assert_eq!(marcado.mods[0].forgemark, Some(Forgemark::Upgrading));
        assert!(!is_mark_slot(&marcado.mods[0]) && has_forgemarks(&marcado));
        assert!(why_not(&item, &data, &subir, &[]).is_none());
        assert_eq!(odds_of_upgrade(&item, &data, &subir), None, "subir tier não tem chance a mostrar");

        let ApplyResult::Ok { item: depois, added, removed, .. } = reforge(&marcado, &data, &mut rnd) else { panic!("reforja") };
        let novo = &depois.mods[0];
        assert_eq!(removed.iter().map(|m| m.uid).collect::<Vec<_>>(), [item.mods[0].uid]);
        assert_eq!(added[0].uid, novo.uid);
        assert_eq!(mod_type(&novo.row), mod_type(baixo));
        assert_eq!(tier_of(&tiers, &novo.row) + 1, tier_of(&tiers, baixo), "um tier acima");
        assert!(!novo.fractured && novo.forgemark.is_none());

        // O T1 não sobe, e acima do nível 35 a moeda não serve.
        let t1 = data
            .mods
            .iter()
            .find(|linha| linha.w > 0.0 && upgraded_row(&data, linha).is_none() && linha.fam != baixo.fam)
            .expect("um T1");
        let so_t1 = CraftItem { mods: vec![posto(t1)], ..item.clone() };
        assert_eq!(apply(&so_t1, &data, &subir, &[], &mut rnd).key(), Some("craft.err.forgemarkNoUpgrade"));
        assert_eq!(apply_on(&item, &data, &subir, &[], Some(u64::MAX), &mut rnd).key(), Some("craft.err.forgemarkUpgradePick"));
        let alto = CraftItem { ilvl: 36, ..item.clone() };
        assert_eq!(apply(&alto, &data, &subir, &[], &mut rnd), ApplyResult::Err(ApplyError { key: "craft.err.maxIlvl", n: Some(35) }));
        assert!(apply(&CraftItem { ilvl: 35, ..item }, &data, &subir, &[], &mut rnd).is_ok());
    }

    fn odds_of_upgrade(item: &CraftItem, data: &CraftClassData, mat: &Material) -> Option<f64> {
        odds::odds_for_targets(item, data, mat, &[], &HashSet::new()).map(|(_, chance)| chance)
    }

    /// O que a moeda de Forgemark recusa: item sem modificador, item com fraturado, Greater e Perfect em item de nível
    /// abaixo do mínimo, item corrompido.
    #[test]
    fn a_forgemark_recusa_o_que_nao_pode_marcar() {
        let data = anel();
        let normal = forgemark(&data, Forgemark::Normal);
        let erro = |item: &CraftItem, material: &Material| apply(item, &data, material, &[], &mut lcg());
        let item = raro_de(&data, 2, 2);
        let vazio = CraftItem { rarity: Rarity::Normal, mods: Vec::new(), ..item.clone() };
        assert_eq!(erro(&vazio, &normal).key(), Some("craft.err.noMods"));
        let mut com_fraturado = item.clone();
        com_fraturado.mods[0].fractured = true;
        assert_eq!(erro(&com_fraturado, &normal).key(), Some("craft.err.alreadyFractured"));
        let mut por_revelar = raro_de(&data, 1, 0);
        por_revelar.mods[0].unrevealed = true;
        assert_eq!(erro(&por_revelar, &normal).key(), Some("craft.err.forgemarkNoTarget"), "o profanado por revelar não é alvo");
        let baixo = CraftItem { ilvl: 34, ..item.clone() };
        assert_eq!(erro(&baixo, &forgemark(&data, Forgemark::Greater)), ApplyResult::Err(ApplyError { key: "craft.err.ilvlLow", n: Some(35) }));
        assert!(erro(&baixo, &normal).is_ok());
        assert_eq!(erro(&CraftItem { corrupted: true, ..item.clone() }, &normal).key(), Some("craft.err.corrupted"));
        assert_eq!(erro(&item, &Material { mark: None, ..normal }).key(), Some("craft.err.noPool"));
    }

    /// Em toda classe, as três marcas servem num raro, e a reforja põe um fraturado com texto nas duas línguas.
    #[test]
    fn todo_forgemark_serve_na_classe_dele() {
        let mut usados = 0;
        for slug in class_slugs() {
            let data = class_data_once(slug);
            let mut rnd = lcg();
            for material in forgemark_materials(data).into_iter().filter(|m| m.mark != Some(Forgemark::Upgrading)) {
                let item = raro_de(data, 1, 1);
                let ApplyResult::Ok { item: marcado, added, .. } = apply(&item, data, &material, &[], &mut rnd) else {
                    panic!("{slug}: {} tem de servir", material.name);
                };
                assert!(!mod_text(&added[0], ModLang::Pt).is_empty() && mod_text(&added[0], ModLang::Pt) != mod_text(&added[0], ModLang::En));
                let ApplyResult::Ok { item: depois, .. } = reforge(&marcado, data, &mut rnd) else { panic!("{slug}: a reforja serve") };
                assert_eq!(depois.mods.iter().filter(|m| m.fractured).count(), 1, "{slug}");
                usados += 1;
            }
        }
        // As três em cada classe, e a única de cada jewel.
        let jewels = class_slugs().into_iter().filter(|slug| is_jewel(slug)).count();
        assert_eq!((jewels, usados), (8, 3 * (class_slugs().len() - jewels) + jewels));
    }

    // ───────────────────── as regras conferidas no PoE2DB em 22/12/2026 ─────────────────────

    /// O raro de nível 82 da base pedida, com os primeiros prefixos e sufixos da pool ([`raro_de`]).
    fn raro_na_base(data: &CraftClassData, base: &str, prefixos: usize, sufixos: usize) -> CraftItem {
        let base = data.bases.iter().find(|b| b.name == base).unwrap_or_else(|| panic!("{}: a base {base}", data.slug)).clone();
        CraftItem { base, ..raro_de(data, prefixos, sufixos) }
    }

    fn lados(item: &CraftItem) -> [usize; 2] {
        [do_lado(item, Side::Prefix), do_lado(item, Side::Suffix)]
    }

    fn preserved(data: &CraftClassData) -> Material {
        bone_materials(data).into_iter().find(|osso| osso.name.starts_with("Preserved")).expect("todo grupo tem o Preserved")
    }

    /// O implícito da base muda quantos prefixos e sufixos cabem no raro; no mágico, 1 e 1 em toda base.
    #[test]
    fn o_limite_de_cada_lado_vem_do_implicito_da_base() {
        let aneis = anel();
        let amuletos = classe("Amulets");
        let esperado: [(&CraftClassData, &str, [usize; 2]); 13] = [
            (&aneis, "Dusk Ring", [4, 2]),
            (&aneis, "Gloam Ring", [2, 4]),
            (&aneis, "Penumbra Ring", [5, 1]),
            (&aneis, "Tenebrous Ring", [1, 5]),
            (&amuletos, "Dusk Amulet", [4, 2]),
            (&amuletos, "Gloam Amulet", [2, 4]),
            (&amuletos, "Penumbra Amulet", [5, 1]),
            (&amuletos, "Tenebrous Amulet", [1, 5]),
            (&amuletos, "Lament Amulet", [2, 3]),
            (&amuletos, "Portent Amulet", [3, 2]),
            (&amuletos, "Absent Amulet", [2, 2]),
            (&amuletos, "Twisted Amulet", [2, 3]),
            (&amuletos, "Distorted Amulet", [3, 2]),
        ];
        for (data, nome, raro) in esperado {
            let base = data.bases.iter().find(|b| b.name == nome).unwrap_or_else(|| panic!("a base {nome}"));
            assert_eq!(side_caps(base, Rarity::Rare), raro, "{nome}");
            assert_eq!(side_caps(base, Rarity::Magic), [1, 1], "{nome}: o mágico não muda");
            assert_eq!(side_caps(base, Rarity::Normal), [0, 0], "{nome}");
            assert_eq!(mods_cap(base, Rarity::Rare), raro[0] + raro[1], "{nome}");
        }
        // Nas outras bases, 3 e 3 (2 e 2 no jewel). E todo implícito de limite dos dados foi entendido: se o PoE2DB trouxer um texto novo
        // ("Modifier allowed" escrito de outro jeito), este teste acusa em vez de a base ficar com o limite errado.
        let mut com_limite = 0;
        for slug in class_slugs() {
            for base in &class_data_once(slug).bases {
                let textos = base.implicit.iter().filter(|texto| texto.contains("allowed")).count();
                let mudam = [Side::Prefix, Side::Suffix].into_iter().filter(|lado| side_shift(base, *lado) != 0).count();
                assert_eq!(textos, mudam, "{slug}: {} ({:?})", base.name, base.implicit);
                if textos == 0 {
                    let comum = if is_jewel(slug) { [2, 2] } else { [3, 3] };
                    assert_eq!(side_caps(base, Rarity::Rare), comum, "{slug}: {}", base.name);
                } else {
                    com_limite += 1;
                }
            }
        }
        assert_eq!(com_limite, esperado.len(), "uma base nova com limite: acrescentar na lista acima");
        // O sinal de menos tipográfico também vale.
        let base = CraftBase { implicit: vec!["\u{2212}2 Suffix Modifiers allowed".into()], ..CraftBase::default() };
        assert_eq!(side_caps(&base, Rarity::Rare), [3, 1]);
    }

    /// As moedas respeitam o limite da base: o mágico fica com 1 e 1, o Regal e o Exalted só põem onde cabe, o item
    /// "cheio" é o do total da base e o Omen of Putrefaction enche até o limite de cada lado.
    #[test]
    fn as_moedas_enchem_ate_o_limite_da_base() {
        let mut rnd = lcg();
        let putrefacao = omen("om-putre").expect("o presságio existe");
        for (slug, nome, limite) in [
            ("Rings", "Penumbra Ring", [5, 1]),
            ("Rings", "Tenebrous Ring", [1, 5]),
            ("Amulets", "Absent Amulet", [2, 2]),
            ("Amulets", "Lament Amulet", [2, 3]),
        ] {
            let data = classe(slug);
            let normal = CraftItem { rarity: Rarity::Normal, ..raro_na_base(&data, nome, 0, 0) };
            let magico = usar(&usar(&normal, &data, moeda("transmute"), &[], &mut rnd), &data, moeda("augment"), &[], &mut rnd);
            assert_eq!(lados(&magico), [1, 1], "{nome}: o mágico");
            let mut item = usar(&magico, &data, moeda("regal"), &[], &mut rnd);
            loop {
                assert!(lados(&item).iter().zip(limite).all(|(tem, cabe)| *tem <= cabe), "{nome}: {:?}", lados(&item));
                match apply(&item, &data, moeda("exalt"), &[], &mut rnd) {
                    ApplyResult::Ok { item: maior, .. } => item = maior,
                    ApplyResult::Err(erro) => {
                        assert_eq!(erro.key, "craft.err.full", "{nome}");
                        break;
                    }
                }
            }
            assert_eq!(lados(&item), limite, "{nome}: cheio");
            // O modificador posto à mão também para no limite do lado: o mágico vira raro só quando ele cabe no raro.
            for (lado, erro) in [(Side::Prefix, "craft.err.noPrefix"), (Side::Suffix, "craft.err.noSuffix")] {
                let outra = data
                    .mods
                    .iter()
                    .find(|linha| linha.gen == lado && linha.w > 0.0 && linha.lvl <= 82 && item.mods.iter().all(|m| m.row.fam != linha.fam))
                    .expect("outra família do lado");
                assert_eq!(add_manual(&item, outra, &mut rnd).key(), Some(erro), "{nome}");
                let no_magico = magico.mods.iter().all(|m| m.row.fam != outra.fam).then(|| add_manual(&magico, outra, &mut rnd));
                if let Some(resultado) = no_magico {
                    assert_eq!(resultado.is_ok(), limite[usize::from(lado == Side::Suffix)] >= 2, "{nome}: o segundo de {lado:?} no mágico");
                }
            }
            let corrompido = usar(&raro_na_base(&data, nome, 1, 1), &data, &preserved(&data), &[putrefacao], &mut rnd);
            assert_eq!(lados(&corrompido), limite, "{nome}: o Putrefaction");
            assert!(corrompido.corrupted && corrompido.mods.iter().all(|m| m.unrevealed));
        }
    }

    /// O Orb of Alchemy serve no item normal e no mágico ("Upgrades a Normal or Magic item to a Rare item with 4 random
    /// modifiers"), e os modificadores do mágico não ficam.
    #[test]
    fn o_alchemy_serve_no_magico_e_troca_os_modificadores() {
        let data = arco();
        let mut rnd = lcg();
        let um = usar(&novo_item(&data), &data, moeda("transmute"), &[], &mut rnd);
        let magico = usar(&um, &data, moeda("augment"), &[], &mut rnd);
        let antes: Vec<u64> = magico.mods.iter().map(|m| m.uid).collect();
        let ApplyResult::Ok { item: raro, added, removed, .. } = apply(&magico, &data, moeda("alchemy"), &[], &mut rnd) else {
            panic!("o Alchemy serve no mágico");
        };
        assert_eq!((raro.rarity, raro.mods.len(), added.len(), removed.len()), (Rarity::Rare, 4, 4, 2));
        assert!(raro.mods.iter().all(|m| !antes.contains(&m.uid)), "os do mágico não ficam");
        assert_eq!(removed.iter().map(|m| m.uid).collect::<Vec<_>>(), antes);
        // No raro, não.
        assert_eq!(apply(&raro, &data, moeda("alchemy"), &[], &mut rnd).key(), Some("craft.err.needNormalOrMagic"));
        // Com o presságio de lado, também no mágico: 3 do lado e 1 do outro.
        let sinistral = omen("om-sin-alch").expect("o presságio existe");
        assert_eq!(lados(&usar(&magico, &data, moeda("alchemy"), &[sinistral], &mut rnd)), [3, 1]);
        // Numa base de 1 prefixo, o presságio dos prefixos põe o único que cabe e o resto vai para os sufixos.
        let aneis = anel();
        let estreito = CraftItem { rarity: Rarity::Normal, ..raro_na_base(&aneis, "Tenebrous Ring", 0, 0) };
        assert_eq!(lados(&usar(&estreito, &aneis, moeda("alchemy"), &[sinistral], &mut rnd)), [1, 3]);
        // O fraturado do mágico (o que a reforja de um Forgemark deixa) fica e conta entre os quatro.
        let mut preso = magico.clone();
        preso.mods[0].fractured = true;
        let fica = preso.mods[0].uid;
        let ApplyResult::Ok { item: raro, removed, .. } = apply(&preso, &data, moeda("alchemy"), &[], &mut rnd) else {
            panic!("o Alchemy serve no mágico com fraturado");
        };
        assert_eq!((raro.mods.len(), removed.len()), (4, 1));
        assert!(raro.mods.iter().any(|m| m.uid == fica && m.fractured));
    }

    /// O osso de cada classe, pelo texto de cada um no PoE2DB: o Jawbone profana arma **ou aljava**; o Collarbone,
    /// amuleto, anel ou cinto; o Rib, armadura (com o escudo, o broquel e o foco).
    #[test]
    fn o_osso_de_cada_classe() {
        let osso = |slug: &str| preserved(class_data_once(slug)).name;
        for slug in ["Quivers", "Bows", "Sceptres", "Wands"] {
            assert_eq!(osso(slug), "Preserved Jawbone", "{slug}");
        }
        for slug in ["Rings", "Amulets", "Belts"] {
            assert_eq!(osso(slug), "Preserved Collarbone", "{slug}");
        }
        for slug in ["Foci", "Bucklers", "Helmets_dex", "Tower_Shields"] {
            assert_eq!(osso(slug), "Preserved Rib", "{slug}");
        }
        let nomes: Vec<String> = bone_materials(class_data_once("Quivers")).into_iter().map(|m| m.name).collect();
        assert_eq!(nomes, ["Gnawed Jawbone", "Preserved Jawbone", "Ancient Jawbone"]);
        // O presságio do lorde continua só em arma e bijuteria ("Weapon or Jewellery Desecration"): na aljava, não.
        let aljava = classe("Quivers");
        let lorde = omen("om-liege").expect("o presságio existe");
        let mut rnd = lcg();
        assert_eq!(apply(&raro_vazio(&aljava, 82), &aljava, &preserved(&aljava), &[lorde], &mut rnd).key(), Some("craft.err.omenLord"));
        assert!(apply(&raro_vazio(&aljava, 82), &aljava, &preserved(&aljava), &[], &mut rnd).is_ok());
    }

    /// No item cheio, o osso tira um modificador ao acaso e o profanado entra do lado dele ("If modifiers are full then
    /// a random modifier is also removed"). Com o Necromancy, sai do lado do presságio. O fraturado não sai.
    #[test]
    fn profanar_o_item_cheio_tira_um_modificador() {
        let data = arco();
        let osso = preserved(&data);
        let mut rnd = lcg();
        let cheio = raro_de(&data, 3, 3);
        assert_eq!(removal_candidates(&cheio, &osso, &[]).len(), 6, "qualquer um pode sair");
        let mut saiu = [0usize; 2];
        for _ in 0..60 {
            let ApplyResult::Ok { item, added, removed, .. } = apply(&cheio, &data, &osso, &[], &mut rnd) else {
                panic!("o osso serve no item cheio");
            };
            assert_eq!((item.mods.len(), added.len(), removed.len()), (6, 1, 1));
            assert_eq!(lados(&item), [3, 3]);
            let novo = first_unrevealed(&item).expect("profanou");
            assert_eq!(novo.row.gen, removed[0].row.gen, "entra do lado de quem saiu");
            saiu[usize::from(removed[0].row.gen == Side::Suffix)] += 1;
        }
        assert!(saiu[0] > 0 && saiu[1] > 0, "sai dos dois lados: {saiu:?}");

        // Com o Necromancy, sai um do lado dele.
        for (id, lado) in [("om-sin-necro", Side::Prefix), ("om-dex-necro", Side::Suffix)] {
            let necromancy = omen(id).expect("o presságio existe");
            let podem = removal_candidates(&cheio, &osso, &[necromancy]);
            assert_eq!(podem.len(), 3, "{id}");
            assert!(podem.iter().all(|&k| cheio.mods[k].row.gen == lado), "{id}");
            let ApplyResult::Ok { item, removed, .. } = apply(&cheio, &data, &osso, &[necromancy], &mut rnd) else {
                panic!("o osso serve no item cheio com o {id}");
            };
            assert_eq!((removed[0].row.gen, first_unrevealed(&item).expect("profanou").row.gen), (lado, lado));
        }

        // O fraturado não sai: com os sufixos presos, só prefixo; com o Necromancy dos sufixos, o osso não serve.
        let mut preso = cheio.clone();
        for m in preso.mods.iter_mut().filter(|m| m.row.gen == Side::Suffix) {
            m.fractured = true;
        }
        let podem = removal_candidates(&preso, &osso, &[]);
        assert!(podem.len() == 3 && podem.iter().all(|&k| preso.mods[k].row.gen == Side::Prefix));
        let dextral = omen("om-dex-necro").expect("o presságio existe");
        assert_eq!(apply(&preso, &data, &osso, &[dextral], &mut rnd).key(), Some("craft.err.noSuffix"));

        // Com vaga, nada sai. E o Necromancy do lado cheio, com vaga do outro, continua recusado.
        let com_vaga = raro_de(&data, 3, 2);
        assert!(removal_candidates(&com_vaga, &osso, &[]).is_empty());
        let ApplyResult::Ok { item, removed, .. } = apply(&com_vaga, &data, &osso, &[], &mut rnd) else { panic!("há vaga") };
        assert!(removed.is_empty() && lados(&item) == [3, 3]);
        let sinistral = omen("om-sin-necro").expect("o presságio existe");
        assert_eq!(apply(&com_vaga, &data, &osso, &[sinistral], &mut rnd).key(), Some("craft.err.noPrefix"));
        assert!(removal_candidates(&com_vaga, &osso, &[sinistral]).is_empty());

        // Cheio é o total da base: o Absent Amulet enche com 2 e 2.
        let amuletos = classe("Amulets");
        let pequeno = raro_na_base(&amuletos, "Absent Amulet", 2, 2);
        assert_eq!(removal_candidates(&pequeno, &preserved(&amuletos), &[]).len(), 4);
        // Um profanado por item continua valendo, cheio ou não.
        let ApplyResult::Ok { item: profanado, .. } = apply(&cheio, &data, &osso, &[], &mut rnd) else { panic!("serve") };
        assert_eq!(apply(&profanado, &data, &osso, &[], &mut rnd).key(), Some("craft.err.hasDesecrated"));
        // Com o Omen of Putrefaction sai tudo: nenhum fica marcado como "pode sair".
        assert!(removal_candidates(&cheio, &osso, &[omen("om-putre").expect("o presságio existe")]).is_empty());
    }

    /// O osso sempre tira a "Mark of the Abyssal Lord" (da Essence of the Abyss) e põe o profanado no lugar dela, com
    /// ou sem vaga no item.
    #[test]
    fn profanar_tira_a_marca_do_lorde_abissal() {
        let data = arco();
        let osso = preserved(&data);
        let mut rnd = lcg();
        for lado in [Side::Prefix, Side::Suffix] {
            let essencia = essence_materials(&data)
                .into_iter()
                .find(|m| m.name == "Essence of the Abyss" && m.row.as_ref().is_some_and(|linha| linha.gen == lado))
                .expect("a Essence of the Abyss dos dois lados");
            for (prefixos, sufixos) in [(2, 2), (3, 3)] {
                let marcado = usar(&raro_de(&data, prefixos, sufixos), &data, &essencia, &[], &mut rnd);
                let marca = marcado.mods.iter().position(|m| m.row.fam == ABYSS_MARK_FAMILY).expect("a marca");
                assert_eq!(marcado.mods[marca].row.gen, lado);
                assert_eq!(removal_candidates(&marcado, &osso, &[]), vec![marca], "só a marca sai");
                let ApplyResult::Ok { item, removed, .. } = apply(&marcado, &data, &osso, &[], &mut rnd) else {
                    panic!("o osso serve no item com a marca");
                };
                assert_eq!(removed.iter().map(|m| m.row.fam.as_str()).collect::<Vec<_>>(), [ABYSS_MARK_FAMILY]);
                assert_eq!(first_unrevealed(&item).expect("profanou").row.gen, lado, "no lugar da marca");
                assert_eq!(lados(&item), lados(&marcado));
            }
        }
    }

    // ─────────────────────────────── os jewels (02/01/2027) ───────────────────────────────

    fn jewels() -> Vec<&'static str> {
        class_slugs().into_iter().filter(|slug| is_jewel(slug)).collect()
    }

    fn emocao(data: &CraftClassData, nome: &str) -> Material {
        emotion_materials(data).into_iter().find(|m| m.name == nome).unwrap_or_else(|| panic!("{}: {nome}", data.slug))
    }

    /// Cada jewel é uma classe daqui com a base dele, e o jogo os chama todos de `Jewels`. Nenhum peso é publicado: todos
    /// contam igual. E nada do texto interno do jogo, que o PoE2DB mostra nessas páginas, sobra nos dados.
    #[test]
    fn os_oito_jewels_abrem_com_a_base_e_os_pesos_iguais() {
        assert_eq!(
            jewels(),
            ["Diamond", "Emerald", "Ruby", "Sapphire", "Time-Lost_Diamond", "Time-Lost_Emerald", "Time-Lost_Ruby", "Time-Lost_Sapphire"]
        );
        for slug in jewels() {
            let data = class_data_once(slug);
            assert_eq!((data.group.as_str(), class_name_en(slug).as_str()), (JEWEL_GROUP, "Jewels"));
            assert_eq!(data.bases.len(), 1, "{slug}");
            let base = &data.bases[0];
            assert_eq!(base.name, slug.replace('_', " "));
            assert!(base.jewel && !base.pt.is_empty() && base.pt != base.name && !base.img.is_empty(), "{slug}: {base:?}");
            assert!(data.mods.iter().all(|linha| linha.w == 1.0 && linha.lvl == 1), "{slug}");
            assert!(data.essences.is_empty() && data.alloys.is_empty() && data.sockets.is_empty(), "{slug}");
            assert!(!data.desecrated.is_empty() && !data.emotions.is_empty(), "{slug}");
            for linha in rows(data) {
                let cru = |texto: &str| texto.contains("local jewel") || texto.contains("+%") || texto.contains('[');
                assert!(!cru(&linha.en) && !cru(&linha.pt), "{slug}: {} / {}", linha.en, linha.pt);
                assert!(!linha.pt.is_empty(), "{slug}: sem português: {}", linha.en);
            }
        }
        assert!(class_data_once("Rings").bases.iter().all(|base| !base.jewel));
    }

    /// O jewel usa as moedas comuns, o Preserved Cranium, as emoções e o Raw Bloodstone.
    #[test]
    fn o_jewel_tem_so_os_materiais_dele() {
        for slug in jewels() {
            let data = class_data_once(slug);
            let nomes = |lista: Vec<Material>| lista.into_iter().map(|m| m.name).collect::<Vec<_>>();
            assert_eq!(nomes(bone_materials(data)), ["Preserved Cranium"], "{slug}");
            assert_eq!(nomes(forgemark_materials(data)), ["Raw Bloodstone"], "{slug}");
            assert!(essence_materials(data).is_empty() && alloy_materials(data).is_empty(), "{slug}");
            let emocoes = emotion_materials(data);
            let antigas = slug.starts_with("Time-Lost");
            assert!(emocoes.iter().all(|m| m.name.starts_with("Ancient ") == antigas), "{slug}: {:?}", nomes(emocoes.clone()));
            assert!(emocoes.iter().all(|m| m.action == Action::Essence && m.tier == MatTier::Emotion && m.row.is_some()));
            // As de dois lados: a Contempt em todos; a Ferocity, só nos comuns.
            let dois: Vec<&str> = emocoes.iter().filter(|m| m.alt.is_some()).map(|m| m.name.as_str()).collect();
            let esperado: &[&str] =
                if antigas { &["Ancient Potent Liquid Contempt"] } else { &["Potent Liquid Ferocity", "Potent Liquid Contempt"] };
            assert_eq!(dois, esperado, "{slug}");
            assert_eq!(max_sockets(data, &data.bases[0]), 0);
        }
        assert!(emotion_materials(class_data_once("Rings")).is_empty());
        let rubi = class_data_once("Ruby");
        assert_eq!(mark_text(Forgemark::Normal, mark_fit(rubi).expect("tem marca")).pt, "Marca da Forja (Joias)");
    }

    /// O jewel raro enche com 2 prefixos e 2 sufixos: o Alchemy para aí, o Exalted não cabe mais, e o Fracturing Orb,
    /// que pede quatro, serve.
    #[test]
    fn o_jewel_raro_enche_com_dois_e_dois() {
        let mut rnd = lcg();
        for slug in jewels() {
            let data = class_data_once(slug);
            let normal = CraftItem { rarity: Rarity::Normal, ..raro_de(data, 0, 0) };
            let magico = usar(&usar(&normal, data, moeda("transmute"), &[], &mut rnd), data, moeda("augment"), &[], &mut rnd);
            assert_eq!(lados(&magico), [1, 1], "{slug}");
            let cheio = usar(&normal, data, moeda("alchemy"), &[], &mut rnd);
            assert_eq!(lados(&cheio), [2, 2], "{slug}");
            assert_eq!(apply(&cheio, data, moeda("exalt"), &[], &mut rnd).key(), Some("craft.err.full"));
            assert!(apply(&cheio, data, moeda("fracture"), &[], &mut rnd).is_ok());
            // Nível 1 em toda linha: a Perfect não tira nenhum tipo da pool.
            let vazio = raro_de(data, 0, 0);
            let pool = |min_lvl| eligible_rows(&vazio, data, PoolOpts { min_lvl, side: None, rarity: None }).len();
            assert_eq!(pool(0), pool(50), "{slug}");
        }
    }

    /// A emoção tira um modificador e garante o dela, no raro, uma por item; o Crystallisation não vale para ela.
    #[test]
    fn a_emocao_troca_um_modificador_pelo_dela() {
        let data = class_data_once("Ruby");
        let mut rnd = lcg();
        let ira = emocao(data, "Diluted Liquid Ire");
        let linha = ira.row.clone().expect("a linha");
        let sem_a_familia = |prefixos: usize, sufixos: usize| {
            let mut item = raro_de(data, 0, 0);
            for (lado, quantos) in [(Side::Prefix, prefixos), (Side::Suffix, sufixos)] {
                let fora: HashSet<&str> = data.emotions.iter().map(|l| l.fam.as_str()).collect();
                let linhas = data.mods.iter().filter(|l| l.gen == lado && !fora.contains(l.fam.as_str()));
                let mut familias = HashSet::new();
                let escolhidas = linhas.filter(|l| familias.insert(l.fam.as_str())).take(quantos);
                item.mods.extend(escolhidas.map(|l| make_mod(l, &mut || 0.5, ModSource::Explicit)).collect::<Vec<_>>());
            }
            item
        };
        let cheio = sem_a_familia(2, 2);
        // Prefixos cheios: sai um deles.
        let podem = removal_candidates(&cheio, &ira, &[]);
        assert!(podem.len() == 2 && podem.iter().all(|&k| cheio.mods[k].row.gen == Side::Prefix));
        let ApplyResult::Ok { item, added, removed, .. } = apply(&cheio, data, &ira, &[], &mut rnd) else { panic!("serve") };
        assert_eq!((added[0].row.fam.as_str(), added[0].src, added[0].fractured), (linha.fam.as_str(), ModSource::Essence, false));
        assert_eq!((removed.len(), removed[0].row.gen, lados(&item)), (1, Side::Prefix, [2, 2]));
        // Uma por item, e só no raro com o que tirar.
        let outra = emocao(data, "Liquid Despair");
        assert_eq!(apply(&item, data, &outra, &[], &mut rnd).key(), Some("craft.err.hasCrafted"));
        assert_eq!(apply(&raro_de(data, 0, 0), data, &ira, &[], &mut rnd).key(), Some("craft.err.noRemovable"));
        assert_eq!(apply(&CraftItem { rarity: Rarity::Magic, ..sem_a_familia(1, 1) }, data, &ira, &[], &mut rnd).key(), Some("craft.err.needRare"));
        // O presságio de Crystallisation fica na mão: a troca é a mesma, e ele não é gasto.
        let sinistral = omen("om-sin-crys").expect("o presságio existe");
        assert!(!sinistral.applies_to_mat(&ira) && omens_for(&[sinistral], &ira).is_empty());
        let meio = sem_a_familia(1, 2);
        assert_eq!(removal_candidates(&meio, &ira, &[sinistral]).len(), 3);
    }

    /// A Contempt põe um prefixo **ou** um sufixo, sorteado: abre uma vaga a mais do outro lado, entra fraturada e fica.
    #[test]
    fn a_contempt_abre_a_quinta_vaga_e_entra_fraturada() {
        let mut rnd = lcg();
        for slug in ["Diamond", "Time-Lost_Sapphire"] {
            let data = class_data_once(slug);
            let nome = if slug.starts_with("Time") { "Ancient Potent Liquid Contempt" } else { "Potent Liquid Contempt" };
            let contempt = emocao(data, nome);
            let cheio = raro_de(data, 2, 2);
            assert_eq!(removal_candidates(&cheio, &contempt, &[]).len(), 4, "qualquer um dos dois lados");
            let mut vezes = [0; 2];
            for _ in 0..400 {
                let ApplyResult::Ok { item, added, removed, .. } = apply(&cheio, data, &contempt, &[], &mut rnd) else { panic!("serve") };
                let lado = added[0].row.gen;
                assert!(added[0].fractured && removed[0].row.gen == lado);
                let esperado = if lado == Side::Prefix { [2, 3] } else { [3, 2] };
                assert_eq!((item_caps(&item, Rarity::Rare), lados(&item)), (esperado, [2, 2]));
                assert_eq!(side_caps(&item.base, Rarity::Rare), [2, 2], "o da base não muda");
                vezes[usize::from(lado == Side::Suffix)] += 1;
                // O Exalted entra na vaga nova, e aí o item está cheio, com cinco.
                let cinco = usar(&item, data, moeda("exalt"), &[], &mut rnd);
                assert_eq!(lados(&cinco), esperado);
                assert_eq!(apply(&cinco, data, moeda("exalt"), &[], &mut rnd).key(), Some("craft.err.full"));
                // Fraturada: o Annulment não a tira, e o item não aceita outro fraturado.
                assert!(removable(&cinco, None, false, false).iter().all(|&k| cinco.mods[k].row.fam != EXTRA_MOD_FAMILY));
                let marca = &forgemark_materials(data)[0];
                assert_eq!(apply(&cinco, data, moeda("fracture"), &[], &mut rnd).key(), Some("craft.err.alreadyFractured"));
                assert_eq!(apply(&cinco, data, marca, &[], &mut rnd).key(), Some("craft.err.alreadyFractured"));
            }
            assert!(vezes.iter().all(|&n| n > 150), "{slug}: os dois lados saem: {vezes:?}");

            // Com os prefixos presos, só cabe do outro lado.
            let mut preso = cheio.clone();
            for m in preso.mods.iter_mut().filter(|m| m.row.gen == Side::Prefix) {
                m.fractured = true;
            }
            for _ in 0..30 {
                let ApplyResult::Ok { added, .. } = apply(&preso, data, &contempt, &[], &mut rnd) else { panic!("cabe no sufixo") };
                assert_eq!(added[0].row.gen, Side::Suffix);
            }
            assert!(why_not(&preso, data, &contempt, &[]).is_none());
        }
    }

    /// O Preserved Cranium profana o jewel, e a revelação oferece até três, com os exclusivos dele entre elas. O presságio
    /// de lorde não serve: os exclusivos do jewel não são de lorde nenhum.
    #[test]
    fn o_cranium_profana_e_revela_no_jewel() {
        let mut rnd = lcg();
        for slug in jewels() {
            let data = class_data_once(slug);
            let osso = &bone_materials(data)[0];
            let item = usar(&raro_de(data, 1, 1), data, osso, &[], &mut rnd);
            assert_eq!(item.mods.len(), 3, "{slug}");
            let mut exclusivos = 0;
            for _ in 0..200 {
                let opcoes = reveal_options(&item, data, &mut rnd);
                assert_eq!(opcoes.len(), 3, "{slug}");
                exclusivos += opcoes.iter().filter(|linha| linha.fam.starts_with("Abyss")).count();
                let (revelado, _) = reveal(&item, opcoes[0], &mut rnd).expect("a opção cabe");
                assert!(first_unrevealed(&revelado).is_none());
            }
            assert!(exclusivos > 0, "{slug}: os exclusivos aparecem");
            let lorde = omen("om-liege").expect("o presságio existe");
            assert_eq!(apply(&raro_de(data, 1, 1), data, osso, &[lorde], &mut rnd).key(), Some("craft.err.omenLord"));
            let dextral = omen("om-dex-necro").expect("o presságio existe");
            let sufixo = usar(&raro_de(data, 1, 1), data, osso, &[dextral], &mut rnd);
            assert_eq!(first_unrevealed(&sufixo).expect("profanou").row.gen, Side::Suffix);
        }
    }

    /// Os oito jewels são uma classe só no seletor, no idioma do jogo.
    #[test]
    fn o_rotulo_do_jewel_e_o_da_classe() {
        let info = |slug: &str| index().classes.into_iter().find(|c| c.slug == slug).expect("no índice");
        let pt = |en: &str| (en == "Jewels").then(|| "Joias".to_owned());
        for slug in jewels() {
            assert_eq!(class_label(&info(slug), false, pt), "Jewels");
            assert_eq!(class_label(&info(slug), true, pt), "Joias");
        }
    }

    /// A busca das armas acha a classe pelo nome do item, e o nome de um jewel no meio do nome de outra coisa não conta.
    #[test]
    fn o_jewel_nao_atrapalha_a_classe_pelo_nome() {
        assert_eq!(slug_of_item("Ruby Ring"), Some("Rings"));
        assert_eq!(slug_of_item("Ruby Charm"), None);
        assert_eq!(slug_of_item("Ruby"), None);
    }
}
