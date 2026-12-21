//! Chances do craft — a primeira expansão do Craft BETA (02/12/2026).
//!
//! Com o item de agora e um material na mão, **qual a chance de cada modificador sair**, sem sortear nada. O app em
//! Electron só simulava (um clique, um resultado); aqui a tela também mostra a conta, para o jogador saber se vale
//! gastar a moeda antes de gastar.
//!
//! As contas usam as **mesmas regras** de [`craft::apply`] — a mesma pool ([`craft::eligible_rows`]), os mesmos
//! pesos do PoE2DB, os mesmos presságios —, então o simulador e as chances nunca discordam:
//!
//! - **Conta fechada** quando o material põe um modificador só: Transmutation, Augmentation, Regal, Exalted (um
//!   presságio de lado e o Homogenising mudam a pool, sozinhos ou juntos, e a conta acompanha) e Chaos (cada
//!   modificador que pode sair é uma parcela, com a pool que sobra depois dele; o lado do Erasure e o Whittling
//!   valem juntos). O Bloodvial também: um Bloodmark da classe, cada um com a mesma chance. E a moeda de Forgemark:
//!   o que a reforja pode pôr no lugar da marca (a de subir tier não tem chance a mostrar).
//! - **Sorteio repetido** quando ele põe mais de um (Alchemy põe quatro; o Omen of Greater Exaltation, dois, com os
//!   outros presságios ativos valendo para os dois): a ordem importa e a conta fechada não compensa. O próprio
//!   [`craft::apply`] roda [`TRIALS`] vezes com um gerador fixo — o resultado é sempre o mesmo para o mesmo item, e o
//!   erro fica em torno de 1 ponto percentual.
//!
//! A aba Pool usa a mesma conta fechada ([`row_chances`]), linha por linha, para as duas abas não discordarem.
//!
//! Tudo é função pura (sem iced, sem disco): a tela só pede e desenha.

use std::collections::{HashMap, HashSet};

use crate::craft::{
    self, eligible_rows, tier_map, tier_of, Action, ApplyResult, CraftClassData, CraftItem, CraftRow, Effect,
    Material, Omen, PoolOpts, Rarity, Side,
};

/// Quantas vezes o sorteio repetido roda. 4.000 dá erro padrão de ~0,8 ponto numa chance de 50%.
pub const TRIALS: u32 = 4_000;

/// A chance de um tipo de modificador ([`craft::mod_type`]) aparecer entre os modificadores novos.
#[derive(Debug, Clone, PartialEq)]
pub struct FamilyOdds {
    /// O tipo do modificador, que é o que o jogador marca como alvo. Por família, marcar o Fire Damage de uma varinha
    /// marcava também o Cold, o Lightning, o Chaos e o Spell Physical, e a chance saía somada.
    pub key: String,
    /// A família (`IncreasedLife`).
    pub fam: String,
    pub gen: Side,
    /// Chance de o tipo sair (0 a 1).
    pub chance: f64,
    /// Chance de sair no melhor tier que a pool permite (T1 se o nível do item deixa).
    pub top: f64,
    /// O melhor tier que pode sair.
    pub best_tier: u32,
    /// A linha do melhor tier, para a tela escrever o texto do modificador.
    pub best: CraftRow,
}

/// As chances de um material no item de agora.
#[derive(Debug, Clone, PartialEq)]
pub struct Odds {
    /// Da mais provável para a menos.
    pub families: Vec<FamilyOdds>,
    /// `true` = conta fechada; `false` = sorteio repetido ([`TRIALS`] vezes).
    pub exact: bool,
    /// Quantos modificadores o material põe.
    pub adds: u32,
}

impl Odds {
    /// Chance de **pelo menos um** dos tipos marcados sair. Na conta fechada (um modificador só) é a soma; no
    /// sorteio, quem soma é o próprio sorteio, então a tela pede por [`odds_for_targets`].
    pub fn any_of(&self, targets: &HashSet<String>) -> f64 {
        if !self.exact {
            // Sem a amostra não dá para somar sem contar duas vezes: o limite de cima é o que dá para dizer.
            return self
                .families
                .iter()
                .filter(|familia| targets.contains(&familia.key))
                .map(|familia| familia.chance)
                .fold(0.0, f64::max);
        }
        self.families
            .iter()
            .filter(|familia| targets.contains(&familia.key))
            .map(|familia| familia.chance)
            .sum::<f64>()
            .min(1.0)
    }
}

/// Quantas tentativas, em média, até acertar com chance `p` em cada uma (repetindo do mesmo ponto).
pub fn expected_tries(p: f64) -> Option<f64> {
    (p > 0.0).then(|| 1.0 / p)
}

/// Chance de acertar pelo menos uma vez em `n` tentativas independentes, cada uma com chance `p`.
pub fn chance_in(p: f64, n: u32) -> f64 {
    if p <= 0.0 {
        return 0.0;
    }
    if p >= 1.0 {
        return 1.0;
    }
    1.0 - (1.0 - p).powf(f64::from(n))
}

/// As chances de usar `mat` (com os presságios ativos `omens`) no item. `None` quando o material não serve agora (o
/// motivo é o de [`craft::why_not`]) ou quando ele não sorteia modificador (Divine, Annulment, essência, profanação…).
pub fn odds(item: &CraftItem, data: &CraftClassData, mat: &Material, omens: &[&Omen]) -> Option<Odds> {
    odds_for_targets(item, data, mat, omens, &HashSet::new()).map(|(odds, _)| odds)
}

/// Como [`odds`], e também a chance de pelo menos um dos tipos de `targets` ([`craft::mod_type`]) sair — no sorteio
/// repetido ela é contada tentativa por tentativa, sem contar duas vezes.
pub fn odds_for_targets(
    item: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    targets: &HashSet<String>,
) -> Option<(Odds, f64)> {
    if craft::why_not(item, data, mat, omens).is_some() {
        return None;
    }
    // Só os presságios desta moeda contam; os outros ficam na mão, sem efeito aqui.
    let omens = craft::omens_for(omens, mat);
    let omens = omens.as_slice();
    let tiers = tier_map(data);
    if is_sampled(mat, omens) {
        let sample = draw(item, data, mat, omens, &tiers);
        let hit = sample.hit(targets);
        return Some((sample.odds, hit));
    }
    let mut tally = Tally::default();
    for (linha, chance) in exact_rows(item, data, mat, omens)? {
        tally.add(linha, chance, &tiers);
    }
    let odds = tally.finish(true, 1);
    let hit = odds.any_of(targets);
    Some((odds, hit))
}

/// Só a chance de pelo menos um dos tipos de `targets` sair, a mesma de [`odds_for_targets`], sem montar a tabela dos
/// tipos e dos tiers: é o que a estratégia das receitas pergunta, várias vezes a cada passo da simulação.
pub fn target_chance(
    item: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    targets: &HashSet<String>,
) -> Option<f64> {
    let validos = craft::omens_for(omens, mat);
    if is_sampled(mat, &validos) {
        return odds_for_targets(item, data, mat, omens, targets).map(|(_, hit)| hit);
    }
    if craft::why_not(item, data, mat, omens).is_some() {
        return None;
    }
    let soma: f64 = exact_rows(item, data, mat, &validos)?
        .into_iter()
        .filter(|(linha, _)| targets.contains(craft::mod_type(linha).as_ref()))
        .map(|(_, chance)| chance)
        .sum();
    Some(soma.min(1.0))
}

/// A chance de o modificador que `mat` põe ser uma linha que `accepts` aceita, pela conta fechada: é a
/// [`target_chance`] com o alvo dito linha a linha, para quem quer o **tier mínimo** (o planejador) e não só o tipo.
/// `None` quando o material não põe um modificador só da pool (Alchemy, essência, profanação, Exalted com o Omen of
/// Greater Exaltation). Não confere se o material serve agora: sem vaga ou sem pool, a chance sai 0.
pub fn chance_of(
    item: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    accepts: &dyn Fn(&CraftRow) -> bool,
) -> Option<f64> {
    let validos = craft::omens_for(omens, mat);
    if is_sampled(mat, &validos) {
        return None;
    }
    let soma: f64 =
        exact_rows(item, data, mat, &validos)?.into_iter().filter(|(linha, _)| accepts(linha)).map(|(_, chance)| chance).sum();
    Some(soma.min(1.0))
}

/// A chance de o modificador que `mat` põe **travar** um alvo: ser da família de um alvo que ainda falta sem servir a
/// ele (um tier abaixo do pedido, ou outro tipo da mesma família). Ele ocupa a família, e o alvo não entra mais
/// enquanto estiver lá. `families` são as famílias dos alvos que faltam e `accepts` diz se a linha serve a algum
/// deles. `None` nos mesmos casos da [`chance_of`].
pub fn lock_chance(
    item: &CraftItem,
    data: &CraftClassData,
    mat: &Material,
    omens: &[&Omen],
    families: &[&str],
    accepts: &dyn Fn(&CraftRow) -> bool,
) -> Option<f64> {
    chance_of(item, data, mat, omens, &|linha| families.contains(&linha.fam.as_str()) && !accepts(linha))
}

/// A chance de cada linha da pool (pelo id) entrar na próxima adição com `mat` e os presságios ativos, pela mesma
/// conta fechada das Chances: é o que a aba Pool mostra. O Chaos conta a pool que sobra depois de tirar um (e o lado
/// do Erasure diz o que sai, não o que entra); o lado do Exalted e o Homogenising valem. Com o Omen of Greater
/// Exaltation, é a chance do primeiro dos dois. `None` quando o material não serve agora ou não põe um modificador só
/// da pool (Alchemy, essência, profanação...).
pub fn row_chances<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    mat: &Material,
    omens: &[&Omen],
) -> Option<HashMap<&'d str, f64>> {
    // Os Bloodmarks não são linhas da pool da classe: a aba Pool continua mostrando a pool das moedas.
    if mat.action == Action::Bloodmark || craft::why_not(item, data, mat, omens).is_some() {
        return None;
    }
    let omens = craft::omens_for(omens, mat);
    let mut chances: HashMap<&'d str, f64> = HashMap::new();
    for (linha, chance) in exact_rows(item, data, mat, &omens)? {
        *chances.entry(linha.id.as_str()).or_default() += chance;
    }
    Some(chances)
}

/// As linhas que podem entrar e a chance de cada uma, quando o material põe **um** modificador da pool:
/// Transmutation, Augmentation, Regal, Exalted (com o lado e o Homogenising; com o Greater, o primeiro dos dois) e
/// Chaos. `omens` já são só os desta moeda. `None` para os outros materiais. A mesma linha pode vir mais de uma vez
/// (no Chaos, uma por modificador que pode sair): as chances se somam.
fn exact_rows<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    mat: &Material,
    omens: &[&Omen],
) -> Option<Vec<(&'d CraftRow, f64)>> {
    let tem = |efeito: Effect| craft::has_effect(omens, efeito);
    let opts = |side: Option<Side>| PoolOpts { min_lvl: mat.min_lvl, side, rarity: None };
    let linhas = match mat.action {
        Action::Transmute => {
            let mut magico = item.clone();
            magico.rarity = Rarity::Magic;
            single_add(&pool(&magico, data, opts(None), false))
        }
        Action::Augment => single_add(&pool(item, data, opts(None), false)),
        Action::Regal => {
            let mut raro = item.clone();
            raro.rarity = Rarity::Rare;
            single_add(&pool(&raro, data, opts(None), false))
        }
        Action::Exalt => single_add(&pool(item, data, opts(craft::side_of(omens)), tem(Effect::Homogenising))),
        Action::Chaos => chaos(item, data, mat, craft::side_of(omens), tem(Effect::Whittling)),
        Action::Bloodmark => bloodmark(item, data, mat),
        // A marca de subir tier não sorteia nada: a reforja põe o tier de cima.
        Action::Forgemark if mat.mark == Some(craft::Forgemark::Upgrading) => return None,
        Action::Forgemark => forgemark(item, data, mat),
        _ => return None,
    };
    Some(linhas)
}

/// A pool de um sorteio, com o filtro do Homogenising (só quem divide etiqueta com o que o item já tem; sem
/// etiqueta nenhuma no item, a pool inteira, como em `craft::apply`).
fn pool<'d>(item: &CraftItem, data: &'d CraftClassData, opts: PoolOpts, same_tag: bool) -> Vec<&'d CraftRow> {
    let mut rows = eligible_rows(item, data, opts);
    let etiquetas: HashSet<&str> =
        item.mods.iter().flat_map(|modificador| modificador.row.tags.iter().map(String::as_str)).collect();
    if same_tag && !etiquetas.is_empty() {
        rows.retain(|linha| linha.tags.iter().any(|etiqueta| etiquetas.contains(etiqueta.as_str())));
    }
    rows
}

/// Acumula, tipo por tipo, a chance e o melhor tier.
#[derive(Default)]
struct Tally {
    by_type: HashMap<String, FamilyOdds>,
}

impl Tally {
    fn add(&mut self, row: &CraftRow, chance: f64, tiers: &craft::TierMap) {
        let tier = tier_of(tiers, row);
        let key = craft::mod_type(row);
        let entry = self.by_type.entry(key.to_string()).or_insert_with(|| FamilyOdds {
            key: key.into_owned(),
            fam: row.fam.clone(),
            gen: row.gen,
            chance: 0.0,
            top: 0.0,
            best_tier: tier,
            best: row.clone(),
        });
        entry.chance += chance;
        match tier.cmp(&entry.best_tier) {
            std::cmp::Ordering::Less => {
                entry.best_tier = tier;
                entry.best = row.clone();
                entry.top = chance;
            }
            std::cmp::Ordering::Equal => entry.top += chance,
            std::cmp::Ordering::Greater => {}
        }
    }

    fn finish(self, exact: bool, adds: u32) -> Odds {
        let mut families: Vec<FamilyOdds> = self.by_type.into_values().collect();
        families.sort_by(|a, b| b.chance.total_cmp(&a.chance).then_with(|| a.key.cmp(&b.key)));
        Odds { families, exact, adds }
    }
}

/// Um modificador só: a chance de cada linha é o peso dela sobre o peso da pool.
fn single_add<'d>(pool: &[&'d CraftRow]) -> Vec<(&'d CraftRow, f64)> {
    let total: f64 = pool.iter().map(|linha| linha.w).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    pool.iter().map(|linha| (*linha, linha.w / total)).collect()
}

/// Chaos: tira um (sorteado entre os removíveis do lado do presságio, ou o de nível mais baixo com o Whittling) e põe
/// um da pool que sobra. Cada saída possível é uma parcela.
fn chaos<'d>(
    item: &CraftItem,
    data: &'d CraftClassData,
    mat: &Material,
    lado: Option<Side>,
    whittling: bool,
) -> Vec<(&'d CraftRow, f64)> {
    // O Whittling tira sempre o de nível mais baixo (empate: sorteado entre eles), como em `craft::apply`.
    let candidatos = craft::removable(item, lado, whittling, false);
    let cada = 1.0 / candidatos.len().max(1) as f64;
    let mut linhas = Vec::new();
    for posicao in candidatos {
        let mut sem = item.clone();
        sem.mods.remove(posicao);
        let pool = pool(&sem, data, PoolOpts { min_lvl: mat.min_lvl, side: None, rarity: None }, false);
        linhas.extend(single_add(&pool).into_iter().map(|(linha, chance)| (linha, cada * chance)));
    }
    linhas
}

/// Bloodvial: troca um sufixo por um Bloodmark da classe, cada um com a mesma chance. Quem escolhe o sufixo é o jogador;
/// a conta trata cada sufixo que pode sair como uma parcela igual (o que sai só muda a conta quando é da mesma família
/// de um Bloodmark).
fn bloodmark<'d>(item: &CraftItem, data: &'d CraftClassData, mat: &Material) -> Vec<(&'d CraftRow, f64)> {
    let Some(dono) = mat.vial else { return Vec::new() };
    let alvos = craft::bloodmark_targets(item);
    let cada = 1.0 / alvos.len().max(1) as f64;
    let mut linhas = Vec::new();
    for posicao in alvos {
        let mut sem = item.clone();
        sem.mods.remove(posicao);
        let pool = craft::bloodforged_pool(&sem, data, dono);
        linhas.extend(single_add(&pool).into_iter().map(|(linha, chance)| (linha, cada * chance)));
    }
    linhas
}

/// Moeda de Forgemark: o que a reforja põe no lugar da marca, um modificador do mesmo lado sorteado pelo peso, com o
/// nível mínimo da marca ([`craft::reforge`]). Quem escolhe o modificador marcado é o jogador; a conta trata cada um
/// que pode ser marcado como uma parcela igual, como a do Bloodvial. As marcas que já estão no item não entram na conta.
fn forgemark<'d>(item: &CraftItem, data: &'d CraftClassData, mat: &Material) -> Vec<(&'d CraftRow, f64)> {
    let Some(marca) = mat.mark else { return Vec::new() };
    let alvos = craft::forgemark_targets(item, data, marca);
    let cada = 1.0 / alvos.len().max(1) as f64;
    let mut linhas = Vec::new();
    for posicao in alvos {
        let mut sem = item.clone();
        let lado = sem.mods.remove(posicao).row.gen;
        let pool = pool(&sem, data, PoolOpts { min_lvl: marca.min_lvl(), side: Some(lado), rarity: None }, false);
        linhas.extend(single_add(&pool).into_iter().map(|(linha, chance)| (linha, cada * chance)));
    }
    linhas
}

/// Gerador fixo do sorteio repetido (xorshift64*): o mesmo item dá sempre o mesmo resultado, e o teste confere.
fn generator(seed: u64) -> impl FnMut() -> f64 {
    let mut estado = seed.max(1);
    move || {
        estado ^= estado >> 12;
        estado ^= estado << 25;
        estado ^= estado >> 27;
        let x = estado.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (x >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Se as chances de `mat` com os presságios ativos saem do sorteio repetido, e não da conta fechada: a Alchemy e o
/// Exalted com o Omen of Greater Exaltation. A tela usa para mandar o sorteio para fora da interface ([`sample`]).
pub fn is_sampled(mat: &Material, omens: &[&Omen]) -> bool {
    mat.action == Action::Alchemy
        || (mat.action == Action::Exalt && craft::has_effect(&craft::omens_for(omens, mat), Effect::Greater))
}

/// Um sorteio repetido guardado: as chances e, de cada tentativa que deu certo, os tipos que saíram. Marcar outro alvo
/// só reconta ([`Sample::hit`]), sem sortear de novo: as [`TRIALS`] tentativas da Alchemy levam ~100 ms (medido no
/// Windows em 10/12/2026, `docs/OTIMIZACAO.md`), e a chance dos alvos ~0,1 ms.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    pub odds: Odds,
    /// Os tipos que apareceram ([`craft::mod_type`]), cada um uma vez.
    types: Vec<String>,
    /// De cada tentativa válida, as posições (em `types`) dos tipos que saíram, uma tentativa atrás da outra.
    picks: Vec<u32>,
    /// Onde cada tentativa válida termina em `picks`.
    ends: Vec<u32>,
}

impl Sample {
    /// A chance de pelo menos um dos tipos de `targets` sair, contada tentativa por tentativa, sem contar duas vezes.
    pub fn hit(&self, targets: &HashSet<String>) -> f64 {
        let validas = self.ends.len() as u32;
        if validas == 0 {
            return 0.0;
        }
        let wanted: Vec<bool> = self.types.iter().map(|tipo| targets.contains(tipo)).collect();
        let mut start = 0;
        let mut acertos = 0u32;
        for &end in &self.ends {
            let end = end as usize;
            if self.picks[start..end].iter().any(|&tipo| wanted[tipo as usize]) {
                acertos += 1;
            }
            start = end;
        }
        f64::from(acertos) / f64::from(validas)
    }
}

/// O sorteio repetido de `mat` no item, para guardar e recontar os alvos com [`Sample::hit`]. `None` quando o material
/// não serve agora ou não é dos sorteados ([`is_sampled`]). As chances são as mesmas de [`odds_for_targets`].
pub fn sample(item: &CraftItem, data: &CraftClassData, mat: &Material, omens: &[&Omen]) -> Option<Sample> {
    if craft::why_not(item, data, mat, omens).is_some() || !is_sampled(mat, omens) {
        return None;
    }
    let omens = craft::omens_for(omens, mat);
    Some(draw(item, data, mat, &omens, &tier_map(data)))
}

/// Vários modificadores de uma vez: o próprio `craft::apply` roda [`TRIALS`] vezes e conta. `omens` já são só os
/// desta moeda.
fn draw(item: &CraftItem, data: &CraftClassData, mat: &Material, omens: &[&Omen], tiers: &craft::TierMap) -> Sample {
    let mut rnd = generator(0x9E37_79B9_7F4A_7C15);
    let mut tally = Tally::default();
    let mut types: Vec<String> = Vec::new();
    let mut index: HashMap<String, u32> = HashMap::new();
    let mut picks: Vec<u32> = Vec::new();
    let mut ends: Vec<u32> = Vec::new();
    let mut adds = 0u32;
    let peso = 1.0 / f64::from(TRIALS);
    for _ in 0..TRIALS {
        let ApplyResult::Ok { added, .. } = craft::apply(item, data, mat, omens, &mut rnd) else { continue };
        adds = adds.max(added.len() as u32);
        let mut vistos: HashSet<std::borrow::Cow<'_, str>> = HashSet::new();
        for modificador in &added {
            let tipo = craft::mod_type(&modificador.row);
            // A mesma família (e então o mesmo tipo) não sai duas vezes no mesmo item, mas a conta não depende disso.
            if !vistos.insert(tipo.clone()) {
                continue;
            }
            tally.add(&modificador.row, peso, tiers);
            let posicao = match index.get(tipo.as_ref()) {
                Some(&posicao) => posicao,
                None => {
                    let posicao = types.len() as u32;
                    index.insert(tipo.to_string(), posicao);
                    types.push(tipo.into_owned());
                    posicao
                }
            };
            picks.push(posicao);
        }
        ends.push(picks.len() as u32);
    }
    let validas = ends.len() as u32;
    let mut odds = tally.finish(false, adds);
    // Tentativa que falhou (pool vazia no meio) não conta: as chances são sobre as que deram certo.
    if validas > 0 && validas < TRIALS {
        let ajuste = f64::from(TRIALS) / f64::from(validas);
        for familia in &mut odds.families {
            familia.chance *= ajuste;
            familia.top *= ajuste;
        }
    }
    Sample { odds, types, picks, ends }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft::{class_data_once, currency, omen as pressagio, CraftItem, ModSource};

    fn arco() -> CraftClassData {
        class_data_once("Bows").clone()
    }

    fn novo(data: &CraftClassData, ilvl: u32) -> CraftItem {
        CraftItem {
            slug: data.slug.clone(),
            base: data.bases.last().expect("a classe tem base").clone(),
            ilvl,
            rarity: Rarity::Normal,
            mods: Vec::new(),
            corrupted: false,
            sockets: 0,
            socketed: Vec::new(),
        }
    }

    fn moeda(id: &str) -> &'static Material {
        currency(id).expect("a moeda existe")
    }

    /// Põe no item a linha de menor nível da família, como se tivesse saído do sorteio.
    fn com(mut item: CraftItem, data: &CraftClassData, fam: &str) -> CraftItem {
        let linha = data
            .mods
            .iter()
            .filter(|linha| linha.fam == fam && linha.w > 0.0)
            .min_by_key(|linha| linha.lvl)
            .expect("a família existe")
            .clone();
        item.mods.push(craft::CraftMod {
            uid: craft::new_uid(),
            vals: Vec::new(),
            row: linha,
            src: ModSource::Explicit,
            fractured: false,
            unrevealed: false,
            altered: false,
            lord: None,
            min_lvl: 0,
            forgemark: None,
        });
        item
    }

    fn soma(odds: &Odds) -> f64 {
        odds.families.iter().map(|familia| familia.chance).sum()
    }

    /// Um modificador só: as chances somam 1 e batem com a conta à mão (peso sobre peso).
    #[test]
    fn transmutation_e_a_conta_dos_pesos() {
        let data = arco();
        let item = novo(&data, 82);
        let odds = odds(&item, &data, moeda("transmute"), &[]).expect("serve num item normal");
        assert!(odds.exact);
        assert!((soma(&odds) - 1.0).abs() < 1e-9, "soma {}", soma(&odds));
        // À mão: a família mais provável é o peso dela sobre o total da pool de um item mágico.
        let mut magico = item.clone();
        magico.rarity = Rarity::Magic;
        let pool = eligible_rows(&magico, &data, PoolOpts::default());
        let total: f64 = pool.iter().map(|linha| linha.w).sum();
        let primeira = &odds.families[0];
        let dela: f64 = pool.iter().filter(|linha| linha.fam == primeira.fam).map(|linha| linha.w).sum();
        assert!((primeira.chance - dela / total).abs() < 1e-12);
        // Ordenado da mais provável para a menos.
        assert!(odds.families.windows(2).all(|par| par[0].chance >= par[1].chance));
    }

    /// A moeda Perfect só rola linha de nível alto: a pool encolhe e o melhor tier fica mais provável. Nenhum tipo
    /// sai: o que não chega ao mínimo fica só com o tier mais alto.
    #[test]
    fn perfect_corta_os_tiers_baixos() {
        let data = arco();
        let item = novo(&data, 82);
        let minimo = moeda("transmute:perfect").min_lvl;
        let comum = odds(&item, &data, moeda("transmute"), &[]).expect("serve");
        let perfeita = odds(&item, &data, moeda("transmute:perfect"), &[]).expect("serve");
        assert_eq!(perfeita.families.len(), comum.families.len(), "o nível mínimo não tira tipo da pool");
        let mut abaixo = 0;
        for familia in &perfeita.families {
            // O melhor tier ao alcance do item é o mesmo com e sem o mínimo.
            let na_comum = comum.families.iter().find(|outra| outra.key == familia.key).expect("o mesmo tipo");
            assert_eq!(familia.best.lvl, na_comum.best.lvl, "{}", familia.key);
            if familia.best.lvl < minimo {
                // Abaixo do mínimo, só o tier mais alto: toda a chance do tipo é a dele.
                abaixo += 1;
                assert!((familia.chance - familia.top).abs() < 1e-12, "{}", familia.key);
            }
        }
        assert!(abaixo > 0, "no arco de nível 82, algum tipo não chega ao nível 70");
        assert!((soma(&perfeita) - 1.0).abs() < 1e-9);
    }

    /// Presságio de lado: o Exalted com o Sinistral só põe prefixo.
    #[test]
    fn sinistral_so_da_prefixo() {
        let data = arco();
        let mut item = novo(&data, 82);
        item.rarity = Rarity::Rare;
        let item = com(item, &data, data.mods.iter().find(|linha| linha.gen == Side::Suffix && linha.w > 0.0).expect("há sufixo").fam.as_str());
        let odds = odds(&item, &data, moeda("exalt"), &[pressagio("om-sin-exal").expect("existe")]).expect("serve");
        assert!(odds.families.iter().all(|familia| familia.gen == Side::Prefix));
        assert!((soma(&odds) - 1.0).abs() < 1e-9);
    }

    /// Dois presságios: Greater + Dextral Exaltation é estimativa de dois modificadores, os dois sufixos; Sinistral +
    /// Homogenising continua conta fechada, só com prefixos que dividem etiqueta com o item.
    #[test]
    fn dois_pressagios_juntos() {
        let data = arco();
        let mut item = novo(&data, 82);
        item.rarity = Rarity::Rare;
        let sufixo = data.mods.iter().find(|linha| linha.gen == Side::Suffix && linha.w > 0.0 && !linha.tags.is_empty());
        let item = com(item, &data, sufixo.expect("há sufixo com etiqueta").fam.as_str());
        let greater = pressagio("om-gr-exal").expect("existe");
        let dextral = pressagio("om-dex-exal").expect("existe");
        let dois = odds(&item, &data, moeda("exalt"), &[greater, dextral]).expect("serve");
        assert!(!dois.exact, "dois modificadores: estimativa");
        assert_eq!(dois.adds, 2);
        assert!(dois.families.iter().all(|familia| familia.gen == Side::Suffix));
        assert!((soma(&dois) - 2.0).abs() < 1e-6, "soma {}", soma(&dois));

        let sinistral = pressagio("om-sin-exal").expect("existe");
        let homogenising = pressagio("om-homo").expect("existe");
        if let Some(juntos) = odds(&item, &data, moeda("exalt"), &[sinistral, homogenising]) {
            let etiquetas: HashSet<&str> = item.mods[0].row.tags.iter().map(String::as_str).collect();
            assert!(juntos.exact);
            for familia in &juntos.families {
                assert_eq!(familia.gen, Side::Prefix);
                assert!(familia.best.tags.iter().any(|etiqueta| etiquetas.contains(etiqueta.as_str())), "{}", familia.fam);
            }
        }

        // Chaos com Whittling + Sinistral Erasure: conta fechada (sai o prefixo de nível mais baixo).
        let prefixo = data.mods.iter().find(|linha| linha.gen == Side::Prefix && linha.w > 0.0).expect("há prefixo");
        let item = com(item, &data, prefixo.fam.as_str());
        let whittling = pressagio("om-whit").expect("existe");
        let erasure = pressagio("om-sin-eras").expect("existe");
        let chaos = odds(&item, &data, moeda("chaos"), &[whittling, erasure]).expect("serve");
        assert!(chaos.exact);
        assert!((soma(&chaos) - 1.0).abs() < 1e-9);
        // Presságio de outra moeda junto não muda a conta; combinação inválida não tem conta (como no simulador).
        assert_eq!(odds(&item, &data, moeda("chaos"), &[whittling, erasure, greater, dextral]), Some(chaos));
        let dextral_erasure = pressagio("om-dex-eras").expect("existe");
        assert!(odds(&item, &data, moeda("chaos"), &[erasure, dextral_erasure]).is_none());
    }

    /// Família que o item já tem não sai de novo (a pool é a mesma do simulador).
    #[test]
    fn familia_presente_nao_sai() {
        let data = arco();
        let mut item = novo(&data, 82);
        item.rarity = Rarity::Magic;
        let fam = data.mods.iter().find(|linha| linha.w > 0.0).expect("há linha").fam.clone();
        let item = com(item, &data, &fam);
        let odds = odds(&item, &data, moeda("augment"), &[]).expect("serve num mágico com um");
        assert!(odds.families.iter().all(|familia| familia.fam != fam));
    }

    /// Chaos: quem sai volta para a pool, então a família que estava no item pode voltar.
    #[test]
    fn chaos_soma_um_e_pode_trazer_de_volta() {
        let data = arco();
        let mut item = novo(&data, 82);
        item.rarity = Rarity::Rare;
        let prefixos: Vec<String> = data
            .mods
            .iter()
            .filter(|linha| linha.gen == Side::Prefix && linha.w > 0.0)
            .map(|linha| linha.fam.clone())
            .collect::<HashSet<_>>()
            .into_iter()
            .take(2)
            .collect();
        for fam in &prefixos {
            item = com(item, &data, fam);
        }
        let odds = odds(&item, &data, moeda("chaos"), &[]).expect("serve num raro");
        assert!(odds.exact);
        assert!((soma(&odds) - 1.0).abs() < 1e-9);
        assert!(odds.families.iter().any(|familia| prefixos.contains(&familia.fam)), "a que saiu pode voltar");
    }

    /// O sorteio repetido bate com a conta fechada onde as duas valem, e dá sempre o mesmo resultado.
    #[test]
    fn alchemy_e_sorteio_fixo() {
        let data = arco();
        let item = novo(&data, 82);
        let uma = odds(&item, &data, moeda("alchemy"), &[]).expect("serve");
        let outra = odds(&item, &data, moeda("alchemy"), &[]).expect("serve");
        assert!(!uma.exact);
        assert_eq!(uma.adds, 4);
        assert_eq!(uma, outra, "o gerador é fixo");
        // Quatro modificadores: a soma das chances por tipo é 4 (cada tentativa põe quatro famílias diferentes).
        assert!((soma(&uma) - 4.0).abs() < 1e-6, "soma {}", soma(&uma));
        // Alvo: pelo menos um de dois tipos. A chance conjunta fica entre a maior e a soma das duas.
        let alvos: HashSet<String> = uma.families.iter().take(2).map(|familia| familia.key.clone()).collect();
        let (_, junta) = odds_for_targets(&item, &data, moeda("alchemy"), &[], &alvos).expect("serve");
        let maior = uma.families[0].chance;
        let somadas = uma.families[0].chance + uma.families[1].chance;
        assert!(junta >= maior - 0.02 && junta <= somadas + 0.02, "{maior} ≤ {junta} ≤ {somadas}");
    }

    /// Marcar o nível dos feitiços de Fogo da varinha conta só o de Fogo, não os outros cinco tipos da família (o nível
    /// de todos os feitiços e o de cada outro elemento).
    #[test]
    fn o_alvo_e_o_tipo_e_nao_a_familia() {
        let data = class_data_once("Wands").clone();
        let item = novo(&data, 82);
        let todas = odds(&item, &data, moeda("transmute"), &[]).expect("serve");
        let da_familia: Vec<&FamilyOdds> =
            todas.families.iter().filter(|tipo| tipo.fam == "IncreaseSocketedGemLevel").collect();
        assert_eq!(da_familia.len(), 6, "uma linha por tipo");
        let fogo = da_familia
            .iter()
            .find(|tipo| craft::generic_text(&tipo.best, craft::ModLang::En).contains("Fire"))
            .expect("o nível dos feitiços de Fogo está nas chances");
        let alvo: HashSet<String> = [fogo.key.clone()].into();
        let (_, so_fogo) = odds_for_targets(&item, &data, moeda("transmute"), &[], &alvo).expect("serve");
        assert!((so_fogo - fogo.chance).abs() < 1e-12);
        let familia: f64 = da_familia.iter().map(|tipo| tipo.chance).sum();
        assert!(so_fogo < familia / 4.0, "{so_fogo} é só o Fire, de {familia}");
        // No sorteio repetido (Alchemy), o alvo também é só o tipo.
        let (_, sorteio) = odds_for_targets(&item, &data, moeda("alchemy"), &[], &alvo).expect("serve");
        assert!(sorteio > 0.0 && sorteio < 1.0);
    }

    /// Com o alvo marcado, a conta fechada soma os tipos marcados.
    #[test]
    fn alvos_na_conta_fechada() {
        let data = arco();
        let item = novo(&data, 82);
        let todas = odds(&item, &data, moeda("transmute"), &[]).expect("serve");
        let alvos: HashSet<String> = todas.families.iter().take(3).map(|familia| familia.key.clone()).collect();
        let (_, hit) = odds_for_targets(&item, &data, moeda("transmute"), &[], &alvos).expect("serve");
        let esperado: f64 = todas.families.iter().take(3).map(|familia| familia.chance).sum();
        assert!((hit - esperado).abs() < 1e-12);
    }

    /// A conta curta da chance dos alvos dá o mesmo número da conta inteira, com e sem presságios.
    #[test]
    fn a_chance_dos_alvos_bate_com_a_conta_inteira() {
        let data = arco();
        let mut raro = novo(&data, 82);
        raro.rarity = Rarity::Rare;
        let prefixo = data.mods.iter().find(|linha| linha.gen == Side::Prefix && linha.w > 0.0 && !linha.tags.is_empty());
        let sufixo = data.mods.iter().find(|linha| linha.gen == Side::Suffix && linha.w > 0.0 && !linha.tags.is_empty());
        let raro = com(raro, &data, prefixo.expect("há prefixo com etiqueta").fam.as_str());
        let raro = com(raro, &data, sufixo.expect("há sufixo com etiqueta").fam.as_str());
        let normal = novo(&data, 82);
        let todas = odds(&normal, &data, moeda("transmute"), &[]).expect("serve");
        let alvos: HashSet<String> = todas.families.iter().step_by(3).map(|familia| familia.key.clone()).collect();
        let p = |id: &str| pressagio(id).expect("existe");
        let casos: Vec<(&CraftItem, &Material, Vec<&Omen>)> = vec![
            (&normal, moeda("transmute"), vec![]),
            (&normal, moeda("regal"), vec![]),
            (&normal, moeda("augment"), vec![]),
            (&normal, moeda("alchemy"), vec![]),
            (&raro, moeda("exalt"), vec![]),
            (&raro, moeda("exalt"), vec![p("om-homo")]),
            (&raro, moeda("exalt"), vec![p("om-sin-exal"), p("om-homo")]),
            (&raro, moeda("exalt"), vec![p("om-gr-exal")]),
            (&raro, moeda("chaos"), vec![p("om-whit")]),
            (&raro, moeda("chaos"), vec![p("om-dex-eras")]),
        ];
        for (item, mat, omens) in casos {
            let inteira = odds_for_targets(item, &data, mat, &omens, &alvos).map(|(_, hit)| hit);
            let curta = target_chance(item, &data, mat, &omens, &alvos);
            match (inteira, curta) {
                (Some(a), Some(b)) => assert!((a - b).abs() < 1e-12, "{} {omens:?}: {a} e {b}", mat.id),
                (a, b) => assert_eq!(a, b, "{} {omens:?}", mat.id),
            }
        }
    }

    /// O sorteio guardado reconta qualquer alvo com o mesmo número de sortear de novo (a conta de antes de 10/12/2026,
    /// tentativa por tentativa), e só os materiais sorteados têm um. A conta de antes sorteia uma vez só para os quatro
    /// grupos de alvos: com a mesma semente, as tentativas são as mesmas. Sorteando de novo para cada grupo, o teste
    /// levava 4,6 s (medido no Windows em 10/12/2026, sozinho).
    #[test]
    fn o_sorteio_guardado_reconta_os_alvos() {
        let data = arco();
        let mut raro = novo(&data, 82);
        raro.rarity = Rarity::Rare;
        let normal = novo(&data, 82);
        let p = |id: &str| pressagio(id).expect("existe");
        let maior = [p("om-gr-exal")];
        for (item, mat, omens) in [(&normal, moeda("alchemy"), &[][..]), (&raro, moeda("exalt"), &maior[..])] {
            assert!(is_sampled(mat, omens));
            let guardado = sample(item, &data, mat, omens).expect("serve");
            assert_eq!(Some(guardado.odds.clone()), odds(item, &data, mat, omens));
            let familias = &guardado.odds.families;
            let conjuntos: Vec<HashSet<String>> = vec![
                HashSet::new(),
                familias.iter().take(1).map(|familia| familia.key.clone()).collect(),
                familias.iter().step_by(3).map(|familia| familia.key.clone()).collect(),
                ["nenhum tipo".to_owned()].into(),
            ];
            let validos = craft::omens_for(omens, mat);
            // Os tipos novos de cada tentativa que serviu.
            let mut rnd = generator(0x9E37_79B9_7F4A_7C15);
            let tentativas: Vec<Vec<String>> = (0..TRIALS)
                .filter_map(|_| match craft::apply(item, &data, mat, &validos, &mut rnd) {
                    ApplyResult::Ok { added, .. } => Some(added.iter().map(|m| craft::mod_type(&m.row).into_owned()).collect()),
                    _ => None,
                })
                .collect();
            let validas = u32::try_from(tentativas.len()).expect("cabe");
            for alvos in conjuntos {
                let acertos = tentativas.iter().filter(|tipos| tipos.iter().any(|tipo| alvos.contains(tipo))).count();
                let esperado = f64::from(u32::try_from(acertos).expect("cabe")) / f64::from(validas);
                assert_eq!(guardado.hit(&alvos), esperado, "{} {alvos:?}", mat.id);
            }
        }
        assert!(!is_sampled(moeda("exalt"), &[]));
        assert!(!is_sampled(moeda("transmute"), &[]));
        assert!(sample(&normal, &data, moeda("transmute"), &[]).is_none(), "a conta fechada não sorteia");
        assert!(sample(&raro, &data, moeda("alchemy"), &[]).is_none(), "alchemy num raro não serve");
    }

    /// Material que não serve agora, ou que não sorteia, não tem chance para mostrar.
    #[test]
    fn sem_conta_quando_nao_serve() {
        let data = arco();
        let item = novo(&data, 82);
        assert!(odds(&item, &data, moeda("augment"), &[]).is_none(), "augment num item normal");
        assert!(odds(&item, &data, moeda("divine"), &[]).is_none(), "divine não sorteia modificador");
    }

    #[test]
    fn tentativas_e_chance_em_n() {
        assert_eq!(expected_tries(0.0), None);
        assert!((expected_tries(0.25).expect("p > 0") - 4.0).abs() < 1e-12);
        assert!((chance_in(0.5, 2) - 0.75).abs() < 1e-12);
        assert_eq!(chance_in(0.0, 10), 0.0);
        assert_eq!(chance_in(1.0, 1), 1.0);
    }

    /// O Bloodvial tem conta fechada: um Bloodmark da classe, cada um com a mesma chance. A aba Pool não muda (os
    /// Bloodmarks não são linhas da pool da classe).
    #[test]
    fn o_bloodvial_da_a_mesma_chance_a_cada_bloodmark() {
        let data = class_data_once("Rings").clone();
        let material = craft::bloodvial_materials(&data).into_iter().next().expect("o anel tem o Bloodvial of Rithva");
        let mut item = novo(&data, 82);
        assert!(odds(&item, &data, &material, &[]).is_none(), "sem sufixo, não serve");
        item.rarity = Rarity::Rare;
        let item = com(com(item, &data, "FireResistance"), &data, "ColdResistance");

        let odds = odds(&item, &data, &material, &[]).expect("serve num raro com sufixo");
        assert!(odds.exact);
        assert_eq!(odds.adds, 1);
        assert_eq!(odds.families.len(), 5, "os cinco Bloodmarks do anel");
        assert!((soma(&odds) - 1.0).abs() < 1e-9, "soma {}", soma(&odds));
        for familia in &odds.families {
            assert!((familia.chance - 0.2).abs() < 1e-9, "{}: {}", familia.best.en, familia.chance);
            assert_eq!(familia.gen, Side::Suffix);
        }
        // O alvo marcado: a chance dele, como nas moedas.
        let alvo: HashSet<String> = HashSet::from([odds.families[0].key.clone()]);
        let (_, acerto) = odds_for_targets(&item, &data, &material, &[], &alvo).expect("serve");
        assert!((acerto - 0.2).abs() < 1e-9);
        assert!(row_chances(&item, &data, &material, &[]).is_none());
    }

    /// A moeda de Forgemark tem conta fechada: o que a reforja pode pôr no lugar da marca, do lado do modificador
    /// marcado e com o nível mínimo da marca. A de subir tier não tem chance a mostrar.
    #[test]
    fn a_forgemark_mostra_o_que_a_reforja_pode_por() {
        let data = class_data_once("Rings").clone();
        let materiais = craft::forgemark_materials(&data);
        let mut item = novo(&data, 82);
        item.rarity = Rarity::Rare;
        let item = com(item, &data, "FireResistance");
        let perfeita = materiais.iter().find(|m| m.mark == Some(craft::Forgemark::Perfect)).expect("Eternal Gold");
        let odds = odds(&item, &data, perfeita, &[]).expect("serve num raro com modificador");
        assert!(odds.exact);
        assert!((soma(&odds) - 1.0).abs() < 1e-9, "soma {}", soma(&odds));
        assert!(odds.families.iter().all(|familia| familia.gen == Side::Suffix), "a resistência é sufixo");
        assert!(odds.families.iter().any(|familia| familia.fam == "FireResistance"), "a família que sai pode voltar");
        assert!(row_chances(&item, &data, perfeita, &[]).is_some(), "a aba Pool mostra a conta da reforja");
        let subir = materiais.iter().find(|m| m.mark == Some(craft::Forgemark::Upgrading)).expect("Sanguar Oil");
        let baixo = CraftItem { ilvl: 30, ..item };
        assert!(super::odds(&baixo, &data, subir, &[]).is_none());
    }
}
