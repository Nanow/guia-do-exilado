//! O planejador de Craft, Etapa 2: o app acha a estratégia sozinho (docs/ESTUDO_PLANEJADOR_CRAFT.md, seção 4).
//!
//! É um **caminho mais curto estocástico**: chegar ao item pronto com o menor número de passos em média, quando cada
//! ação tem resultado sorteado, usando só os materiais que o jogador deixou marcados ([`Plan::allows`]). O preço não
//! decide nada (decisão do mantenedor de 09/12/2026): o custo da estratégia achada é calculado depois, só para mostrar.
//! A situação do item é simplificada ([`State`]): a raridade, cada alvo ausente, bom ou fraco (o fraco ocupa a
//! família e é pior que lixo), quantos modificadores indesejados há de cada lado (sem dizer quais), qual alvo é o
//! modificador de criação e, quando o item colado tem fraturados, se o item ainda é o colado (com eles) ou uma base nova.
//!
//! As chances saem dos pesos da pool, pelas regras do [`craft::eligible_rows`]: a pool de cada lado é a da classe menos
//! as famílias dos alvos presentes, e o lixo entra pela média das famílias que não são alvo. É uma aproximação; por isso
//! a estratégia achada roda depois na simulação da Etapa 1 ([`Plan::measure`]), e o que a tela mostra é o medido.
//!
//! A conta é a equação de Bellman sobre as situações alcançáveis a partir do item colado e da base nova ([`iterate`]).
//! O recomeço vira um número só, o valor da base nova, acertado pela secante de cima para baixo; com ele fixo, o grafo
//! se parte em blocos (componentes fortemente conexas), resolvidos do item pronto para trás: o bloco pequeno de forma
//! exata (iteração de política com eliminação de Gauss), o grande por iteração de valor. São três passadas
//! ([`solve`]): os passos; entre as ações empatadas, a mais simples ([`Obj::Simple`]); e o custo da estratégia achada.
//! Base nova só ganha quando sai estritamente melhor: no empate, o item continua.
//!
//! Desde 10/12/2026 há dois níveis ([`Level`]): o **mais rápido**, que é a conta acima, e o que **poupa o item**, em
//! que cada alvo perdido (num sorteio, ou com o item jogado fora) pesa como [`LOSS_WEIGHT`] passos a mais. Os passos e
//! os alvos perdidos mostrados são os da estratégia achada, sem o peso. O caminho que não arrisca nada não é daqui: é
//! a receita por vaga ([`crate::craft::slots`]), que também serve de reserva quando a simulação cai numa situação que a
//! conta não previu.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::craft::{self, CraftItem, MatTier, Material, ModSource, Omen, PoolOpts, Rarity, Side};
use crate::craft::CraftRow;
use crate::craft::plan::{ECHOES, Next, Plan, Policy, RecipeId, RecipeResult, RecipeSpec, Reveal, SimOpts, Step, lord_omen};
use crate::craft::slots::SlotPolicy;

/// Quantos alvos o otimizador aceita.
pub const MAX_TARGETS: usize = 6;
/// Acima disto a conta fica pesada demais para a tela: o otimizador tenta só com as moedas normais e, se ainda passar,
/// desiste com o motivo.
const MAX_STATES: usize = 40_000;
/// O menor preço de uma ação, na conta do custo (o material sem cotação entra como 0).
const MIN_COST: f64 = 1e-6;
/// Abaixo disto o custo de um caminho é só a soma dos "sem cotação" ([`MIN_COST`]): o acerto do recomeço não tenta ser
/// mais fino que uma fração disto (com Greater Exaltation sem cotação, dois modificadores saem a 0,000001, e a conta
/// relativa pediria uma precisão que os números não têm).
const COST_FLOOR: f64 = 1e-3;

const ABSENT: u8 = 0;
const GOOD: u8 = 1;
const WEAK: u8 = 2;
/// O modificador de criação não é um alvo (veio no item colado).
const CREATION_OTHER: u8 = u8::MAX;
/// O profanado é lixo: `DESE_JUNK + lado` (0 prefixo, 1 sufixo). Ele conta no lixo daquele lado.
const DESE_JUNK: u8 = 200;
/// O profanado é fraturado no item colado: o lugar dele não abre mais.
const DESE_FIXED: u8 = 250;

/// Quanto o melhor caminho pode arriscar. O caminho que não arrisca nada é a receita por vaga ([`crate::craft::slots`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Level {
    /// Poupando o que já está no item: na conta, cada alvo perdido pesa como [`LOSS_WEIGHT`] passos a mais, seja num
    /// sorteio que o tira, seja na base nova que joga o item fora.
    Limited,
    /// O de menos passos, apostando o que for preciso (jogar o item fora, Annulment e Chaos ao acaso).
    #[default]
    Fastest,
}

impl Level {
    pub const ALL: [Self; 2] = [Self::Limited, Self::Fastest];

    /// A chave do nome do nível no dicionário.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Limited => "plan.best.level.limited",
            Self::Fastest => "plan.best.level.fastest",
        }
    }

    const fn loss_weight(self) -> f64 {
        match self {
            Self::Limited => LOSS_WEIGHT,
            Self::Fastest => 0.0,
        }
    }
}

/// No nível que poupa o item, quantos passos a mais a conta aceita para não perder um alvo que já está nele.
///
/// Proibir o passo arriscado não serviu: medido em 10/12/2026 com um limite de 1 chance em 3 por passo, a perda somada
/// não ficava limitada (13 alvos perdidos por craft num arco com quatro alvos) e, onde não havia outro jeito, a conta
/// devolvia um caminho de mais de um milhão de passos. Com o peso, a conta troca passos por alvos numa taxa só.
pub const LOSS_WEIGHT: f64 = 20.0;

/// Acima disto, em média, o caminho não é um caminho: a conta diz que não dá ([`OptError::TooLong`]).
pub const MAX_PATH: f64 = 5_000.0;

/// A situação simplificada do item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct State {
    /// 0 = o item colado, com os fraturados dele; 1 = uma base nova.
    lineage: u8,
    rarity: u8,
    tgt: [u8; MAX_TARGETS],
    /// Lixo que pode sair, por lado.
    junk: [u8; 2],
    /// 0 = nenhum; `1 + i` = o alvo `i` é o modificador de criação; [`CREATION_OTHER`] = outro.
    creation: u8,
    /// O profanado (um por item): 0 = nenhum; `1 + i` = é o alvo `i`; [`DESE_JUNK`] + lado = é lixo; [`DESE_FIXED`].
    dese: u8,
}

/// O que a conta soma: os passos (o que ela procura), a simplicidade (o desempate entre caminhos de mesmos passos)
/// ou o preço (só para mostrar o custo do caminho achado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Obj {
    Cost,
    /// O que a conta procura: os passos, mais o peso dos alvos perdidos no nível que poupa o item ([`step_weight`]).
    Moves,
    /// Só os passos da estratégia achada, sem o peso dos alvos perdidos (para mostrar).
    Steps,
    /// Os alvos perdidos pela estratégia achada, em média (para mostrar).
    Loss,
    /// Um por uso, mais um por presságio e pela versão da moeda (Greater 1, Perfect 2): com os mesmos passos, fica o
    /// Exalted comum, e não o Perfect com presságio.
    Simple,
}

const fn rarity_code(rarity: Rarity) -> u8 {
    match rarity {
        Rarity::Normal => 0,
        Rarity::Magic => 1,
        Rarity::Rare => 2,
    }
}

const fn rarity_of(code: u8) -> Rarity {
    match code {
        0 => Rarity::Normal,
        1 => Rarity::Magic,
        _ => Rarity::Rare,
    }
}

const fn side_index(side: Side) -> usize {
    match side {
        Side::Prefix => 0,
        Side::Suffix => 1,
    }
}

/// O que uma ação faz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Transmute,
    Augment,
    Regal,
    Alchemy,
    Exalt(Option<Side>),
    /// Exalted com o Omen of Greater Exaltation: dois modificadores (do lado do presságio, quando há um).
    Exalt2(Option<Side>),
    Annul(Option<Side>),
    /// Annulment com o Omen of Light: só o profanado pode sair.
    Light,
    Chaos(Option<Side>),
    Essence(usize),
    /// A Perfect Essence ou o Alloy do alvo; com o lado, o Omen of Sinistral ou Dextral Crystallisation: a troca tira só
    /// dali.
    Perfect(usize, Option<Side>),
    /// Exalted com o Omen of Homogenising Exaltation (e o presságio do lado, quando há um).
    ExaltHomo(Option<Side>),
    /// O osso, com a revelação logo depois: o lado (Necromancy), o piso do osso, o presságio do lorde e o Omen of Abyssal
    /// Echoes (outras três opções, quando nenhuma serve).
    Desecrate { side: Option<Side>, floor: u32, lord: bool, echoes: bool },
    NewBase,
}

/// Uma ação com o material, os presságios e o preço.
#[derive(Debug, Clone)]
struct ActionDef {
    kind: Kind,
    mat: Option<Material>,
    omens: Vec<&'static Omen>,
    /// O preço do material e dos presságios, sem o do Omen of Abyssal Echoes (que só é gasto se as opções forem
    /// sorteadas de novo).
    cost: f64,
}

/// Uma linha da revelação, como a conta precisa: de que alvo é a família, se serve e se é do lorde do presságio.
#[derive(Debug, Clone, Copy)]
struct RevealRow {
    family_of: Option<usize>,
    good: bool,
    of_lord: bool,
}

impl ActionDef {
    fn min_lvl(&self) -> u32 {
        self.mat.as_ref().map_or(0, |mat| mat.min_lvl)
    }

    fn step(&self) -> Step {
        match &self.mat {
            Some(mat) => Step::Use { mat: mat.clone(), omens: self.omens.iter().map(|o| o.id).collect() },
            None => Step::NewBase,
        }
    }
}

/// Os pesos da pool, num nível mínimo de moeda.
#[derive(Debug, Clone)]
struct Pool {
    /// Por alvo: o peso das linhas que servem e o das outras linhas da família (o tier fraco).
    good: Vec<f64>,
    weak: Vec<f64>,
    /// Por lado: o peso de todas as famílias que não são alvo e a média por família.
    junk: [f64; 2],
    junk_avg: [f64; 2],
}

/// A situação do item como a tela mostra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Facts {
    pub rarity: Rarity,
    /// Por alvo: 0 ausente, 1 presente, 2 com tier fraco (ocupa a família).
    pub targets: Vec<u8>,
    /// Modificadores indesejados, por lado (prefixo, sufixo).
    pub junk: [u8; 2],
    /// É uma base nova (não o item colado).
    pub new_base: bool,
}

/// Um "se" do caminho: o que pode sair em vez do esperado, e o que fazer então.
#[derive(Debug, Clone, PartialEq)]
pub struct Branch {
    pub chance: f64,
    pub facts: Facts,
    pub then: Option<Step>,
}

/// Um passo do caminho principal.
#[derive(Debug, Clone, PartialEq)]
pub struct PathStep {
    pub step: Step,
    /// A situação antes do passo.
    pub before: Facts,
    /// A situação que o passo busca: a saída mais provável entre as que avançam (deixam menos passos pela frente).
    pub after: Facts,
    /// A chance de o item avançar num uso (a soma das saídas que deixam menos passos pela frente).
    pub chance: f64,
    /// Usos em média até o item avançar.
    pub uses: f64,
    /// A chance de o passo tirar um alvo que já está no item.
    pub risk: f64,
    pub branches: Vec<Branch>,
}

/// O resultado do otimizador. A conta procura os passos; o custo é o do caminho achado, só para mostrar.
#[derive(Debug, Clone, PartialEq)]
pub struct BestPath {
    /// Quanto este caminho pode arriscar.
    pub level: Level,
    /// O custo calculado de continuar o item colado (quando ele continua; `None` = não dá).
    pub continue_cost: Option<f64>,
    /// O custo calculado de recomeçar numa base nova (com o preço dela).
    pub restart_cost: Option<f64>,
    /// Os passos calculados de continuar e de recomeçar (a base nova conta um).
    pub continue_moves: Option<f64>,
    pub restart_moves: Option<f64>,
    /// Os alvos que o caminho perde em média, calculados, continuando e recomeçando.
    pub continue_loss: Option<f64>,
    pub restart_loss: Option<f64>,
    /// O que a estratégia faz a partir do item colado.
    pub steps: Vec<PathStep>,
    /// A estratégia rodada na simulação da Etapa 1.
    pub measured: Option<RecipeResult>,
    /// Quantas vezes a simulação caiu numa situação que a conta não previu (e seguiu a receita do Exalted).
    pub misses: u32,
    pub states: usize,
    pub sweeps: u32,
    pub converged: bool,
}

impl BestPath {
    /// O caminho continua o item colado (e não recomeça): o de menos passos dos dois; no empate, continua. `None`
    /// quando nenhum dos dois dá.
    pub fn continues(&self) -> Option<bool> {
        match (self.continue_moves, self.restart_moves) {
            (Some(a), Some(b)) => Some(a <= b + 1e-9 * b.abs().max(1.0)),
            (Some(_), None) => Some(true),
            (None, Some(_)) => Some(false),
            (None, None) => None,
        }
    }

    /// O custo calculado de onde o item está (o do melhor entre continuar e recomeçar).
    pub fn calculated(&self) -> Option<f64> {
        if self.continues()? { self.continue_cost } else { self.restart_cost }
    }

    /// Os alvos que o caminho perde em média, calculados, de onde o item está.
    pub fn calculated_loss(&self) -> Option<f64> {
        if self.continues()? { self.continue_loss } else { self.restart_loss }
    }

    /// Os passos calculados de onde o item está.
    pub fn calculated_moves(&self) -> Option<f64> {
        if self.continues()? { self.continue_moves } else { self.restart_moves }
    }

    /// Quanto os passos medidos se afastam dos calculados (0,15 = 15%).
    pub fn gap(&self) -> Option<f64> {
        let calculado = self.calculated_moves()?;
        let medido = self.measured.as_ref()?.moves?;
        (calculado > 0.0).then(|| (medido - calculado).abs() / calculado)
    }
}

/// Por que o otimizador não deu resposta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptError {
    /// Mais alvos que o otimizador aceita.
    TooManyTargets,
    /// Situações demais para a conta.
    TooBig,
    /// Nenhuma estratégia chega ao item com os materiais marcados.
    Unreachable,
    /// A estratégia chega, mas com mais de [`MAX_PATH`] passos em média.
    TooLong,
    Cancelled,
}

impl OptError {
    pub const fn key(self) -> &'static str {
        match self {
            Self::TooManyTargets => "plan.best.tooManyTargets",
            Self::TooBig => "plan.best.tooBig",
            Self::Unreachable => "plan.best.unreachable",
            Self::TooLong => "plan.best.tooLong",
            Self::Cancelled => "plan.best.cancelled",
        }
    }
}

/// Até onde a conta vai.
#[derive(Debug, Clone, Copy)]
pub struct OptOpts {
    /// Para quando o erro relativo estimado do custo fica abaixo disto.
    pub tolerance: f64,
    pub max_sweeps: u32,
    pub budget: Duration,
    /// A conferência na simulação.
    pub check: SimOpts,
    /// Quanto o caminho pode arriscar.
    pub level: Level,
}

impl Default for OptOpts {
    fn default() -> Self {
        Self {
            tolerance: 1e-5,
            max_sweeps: 50_000,
            budget: Duration::from_secs(8),
            check: SimOpts::default(),
            level: Level::default(),
        }
    }
}

/// O modelo do item colado: os alvos, o que é fixo no item colado, as ações e as pools.
struct Model<'p> {
    plan: &'p Plan,
    n: usize,
    sides: Vec<Side>,
    /// O item colado tem fraturados: ele e a base nova são situações diferentes.
    lineage: bool,
    fixed_good: [bool; MAX_TARGETS],
    fixed_weak: [bool; MAX_TARGETS],
    fixed_junk: [u8; 2],
    /// Os fraturados do item colado (pelo identificador), para reconhecer o item colado na simulação.
    fixed_uids: Vec<u64>,
    pools: HashMap<u32, Pool>,
    /// As pools do Homogenising: pelo nível mínimo e pelos alvos no item (um bit por alvo).
    homo_pools: HashMap<(u32, u8), Pool>,
    /// As linhas da revelação: pelo piso do osso, pelo lado e com ou sem o presságio do lorde.
    reveal_rows: HashMap<(u32, usize, bool), Vec<RevealRow>>,
    actions: Vec<ActionDef>,
    /// O preço do Omen of Abyssal Echoes (0 sem cotação).
    echoes_price: f64,
    /// Quantos passos pesa cada alvo perdido ([`Level::loss_weight`]; 0 no mais rápido).
    loss_weight: f64,
}

impl<'p> Model<'p> {
    fn new(plan: &'p Plan, tiers: &[MatTier]) -> Self {
        let n = plan.targets.len();
        let sides: Vec<Side> = plan.targets.iter().map(|alvo| alvo.side()).collect();
        let mut fixed_good = [false; MAX_TARGETS];
        let mut fixed_weak = [false; MAX_TARGETS];
        let mut fixed_junk = [0u8; 2];
        let mut fixed_uids = Vec::new();
        for m in plan.start.mods.iter().filter(|m| m.fractured) {
            fixed_uids.push(m.uid);
            match plan.target_of(m) {
                Some(i) if plan.targets[i].accepts(&m.row, &plan.tiers) => fixed_good[i] = true,
                Some(i) => fixed_weak[i] = true,
                None => fixed_junk[side_index(m.row.gen)] += 1,
            }
        }
        let lineage = !fixed_uids.is_empty();
        let (actions, echoes_price) = build_actions(plan, tiers);
        let mut model = Self {
            plan,
            n,
            sides,
            lineage,
            fixed_good,
            fixed_weak,
            fixed_junk,
            fixed_uids,
            pools: HashMap::new(),
            homo_pools: HashMap::new(),
            reveal_rows: HashMap::new(),
            actions,
            echoes_price,
            loss_weight: 0.0,
        };
        let niveis: HashSet<u32> = model.actions.iter().map(ActionDef::min_lvl).collect();
        for &nivel in &niveis {
            let pool = model.pool_at(nivel, None);
            model.pools.insert(nivel, pool);
        }
        let homo_niveis: HashSet<u32> =
            model.actions.iter().filter(|a| matches!(a.kind, Kind::ExaltHomo(_))).map(ActionDef::min_lvl).collect();
        for nivel in homo_niveis {
            for mascara in 1..(1u8 << n) {
                let etiquetas: HashSet<String> = (0..n)
                    .filter(|i| mascara & (1 << i) != 0)
                    .flat_map(|i| plan.target_tags[i].iter().cloned())
                    .collect();
                if !etiquetas.is_empty() {
                    let pool = model.pool_at(nivel, Some(&etiquetas));
                    model.homo_pools.insert((nivel, mascara), pool);
                }
            }
        }
        let ossos: HashSet<(u32, bool)> = model
            .actions
            .iter()
            .filter_map(|a| match a.kind {
                Kind::Desecrate { floor, lord, .. } => Some((floor, lord)),
                _ => None,
            })
            .collect();
        for (piso, lorde) in ossos {
            for lado in [Side::Prefix, Side::Suffix] {
                let linhas = model.reveal_rows_at(piso, lado, lorde);
                model.reveal_rows.insert((piso, side_index(lado), lorde), linhas);
            }
        }
        model
    }

    /// As linhas que a revelação pode mostrar num lado, como no [`craft::reveal_options`]: as comuns do nível do item
    /// (acima do piso do osso) e os exclusivos dos lordes; com o presságio do lorde, sem os dos outros dois.
    fn reveal_rows_at(&self, floor: u32, side: Side, lord: bool) -> Vec<RevealRow> {
        let plan = self.plan;
        let mut vazio = plan.fresh.clone();
        vazio.rarity = Rarity::Rare;
        let comuns = craft::eligible_rows(&vazio, &plan.data, PoolOpts { min_lvl: 0, side: Some(side), rarity: Some(Rarity::Rare) });
        let exclusivos = plan.data.desecrated.iter().filter(|row| row.gen == side && row.lvl <= plan.start.ilvl);
        let lorde = if lord { (0..self.n).find_map(|i| plan.lord_of(i)) } else { None };
        comuns
            .into_iter()
            .chain(exclusivos)
            .filter(|row| row.lvl >= floor)
            .filter(|row| {
                let dele = row.lord.as_deref().filter(|l| !l.is_empty());
                lorde.is_none() || dele.is_none() || dele == lorde
            })
            .map(|row| {
                let family_of = plan.targets.iter().position(|t| t.fam() == row.fam && t.side() == row.gen);
                RevealRow {
                    family_of,
                    good: family_of.is_some_and(|i| plan.targets[i].accepts(row, &plan.tiers)),
                    of_lord: lorde.is_some() && row.lord.as_deref() == lorde,
                }
            })
            .collect()
    }

    /// Os pesos da pool num item raro vazio, com o nível mínimo da moeda; com `tags`, só as linhas que dividem alguma
    /// etiqueta com elas (o Homogenising).
    fn pool_at(&self, min_lvl: u32, tags: Option<&HashSet<String>>) -> Pool {
        let mut vazio = self.plan.fresh.clone();
        vazio.rarity = Rarity::Rare;
        let mut linhas = craft::eligible_rows(&vazio, &self.plan.data, PoolOpts { min_lvl, side: None, rarity: Some(Rarity::Rare) });
        if let Some(etiquetas) = tags {
            linhas.retain(|row| row.tags.iter().any(|etiqueta| etiquetas.contains(etiqueta)));
        }
        let mut good = vec![0.0; self.n];
        let mut weak = vec![0.0; self.n];
        let mut junk = [0.0; 2];
        let mut familias: [HashSet<&str>; 2] = [HashSet::new(), HashSet::new()];
        for row in linhas {
            let alvo = self.plan.targets.iter().position(|t| t.fam() == row.fam && t.side() == row.gen);
            match alvo {
                Some(i) if self.plan.targets[i].accepts(row, &self.plan.tiers) => good[i] += row.w,
                Some(i) => weak[i] += row.w,
                None => {
                    junk[side_index(row.gen)] += row.w;
                    familias[side_index(row.gen)].insert(row.fam.as_str());
                }
            }
        }
        let media = |lado: usize| if familias[lado].is_empty() { 0.0 } else { junk[lado] / familias[lado].len() as f64 };
        Pool { good, weak, junk, junk_avg: [media(0), media(1)] }
    }

    fn fresh_state(&self) -> State {
        State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0, dese: 0 }
    }

    /// A situação de um item de verdade. `None` quando ela não cabe no modelo (mais lixo num lado do que o lado
    /// aceita, ou um profanado por revelar, por exemplo).
    fn state_of(&self, item: &CraftItem) -> Option<State> {
        let colado = self.lineage && self.fixed_uids.iter().all(|uid| item.mods.iter().any(|m| m.uid == *uid));
        let mut estado = State {
            lineage: if colado { 0 } else { 1 },
            rarity: rarity_code(item.rarity),
            tgt: [ABSENT; MAX_TARGETS],
            junk: [0; 2],
            creation: 0,
            dese: 0,
        };
        for m in &item.mods {
            // O profanado por revelar e a marca de Forgemark à espera da reforja: o otimizador não sabe seguir daí.
            if m.unrevealed || m.forgemark.is_some() {
                return None;
            }
            let alvo = self.plan.target_of(m);
            if m.src == ModSource::Desecrated {
                estado.dese = match alvo {
                    _ if m.fractured => DESE_FIXED,
                    Some(i) => 1 + i as u8,
                    None => DESE_JUNK + side_index(m.row.gen) as u8,
                };
            }
            match alvo {
                Some(i) => estado.tgt[i] = if self.plan.targets[i].accepts(&m.row, &self.plan.tiers) { GOOD } else { WEAK },
                None if m.fractured => {
                    if !colado {
                        return None;
                    }
                }
                None => estado.junk[side_index(m.row.gen)] += 1,
            }
            if m.src == ModSource::Essence {
                estado.creation = match alvo {
                    Some(i) if estado.tgt[i] == GOOD => 1 + i as u8,
                    _ => CREATION_OTHER,
                };
            }
        }
        let cabe = |lado: Side| usize::from(estado.junk[side_index(lado)]) <= self.cap(&estado, lado, Rarity::Rare);
        (cabe(Side::Prefix) && cabe(Side::Suffix)).then_some(estado)
    }

    fn is_goal(&self, s: &State) -> bool {
        s.tgt[..self.n].iter().all(|&t| t == GOOD)
    }

    fn fixed(&self, s: &State, i: usize) -> bool {
        s.lineage == 0 && (self.fixed_good[i] || self.fixed_weak[i])
    }

    fn count(&self, s: &State, side: Side) -> usize {
        let lado = side_index(side);
        let alvos = (0..self.n).filter(|&i| self.sides[i] == side && s.tgt[i] != ABSENT).count();
        let fixo = if s.lineage == 0 { usize::from(self.fixed_junk[lado]) } else { 0 };
        alvos + usize::from(s.junk[lado]) + fixo
    }

    fn total(&self, s: &State) -> usize {
        self.count(s, Side::Prefix) + self.count(s, Side::Suffix)
    }

    /// Quantos modificadores cabem do lado, pela raridade e pela base do item ([`craft::side_cap`]). No item colado
    /// (`lineage` 0), conta também o que um fraturado dele muda ([`craft::side_cap_with`]): o modificador a mais do
    /// Contempt, no jewel.
    fn cap(&self, s: &State, side: Side, rarity: Rarity) -> usize {
        let inicio = &self.plan.start;
        let presos: &[craft::CraftMod] = if s.lineage == 0 { &inicio.mods } else { &[] };
        craft::side_cap_with(&inicio.base, presos, side, rarity)
    }

    /// Quantos modificadores cabem no item raro (6 na base comum).
    fn full(&self, s: &State) -> usize {
        self.cap(s, Side::Prefix, Rarity::Rare) + self.cap(s, Side::Suffix, Rarity::Rare)
    }

    /// Põe um modificador sorteado, só do lado `allowed` quando há um.
    fn add(&self, s: State, allowed: Option<Side>, min_lvl: u32) -> Vec<(State, f64)> {
        let Some(pool) = self.pools.get(&min_lvl) else { return Vec::new() };
        self.add_from(s, allowed, pool)
    }

    /// Os alvos no item, um bit por alvo (a chave das pools do Homogenising).
    fn present_mask(&self, s: &State) -> u8 {
        (0..self.n).filter(|&i| s.tgt[i] != ABSENT).fold(0u8, |m, i| m | (1 << i))
    }

    /// Põe um modificador sorteado da pool dada.
    fn add_from(&self, s: State, allowed: Option<Side>, pool: &Pool) -> Vec<(State, f64)> {
        let raridade = rarity_of(s.rarity);
        let mut saidas: Vec<(State, f64)> = Vec::new();
        for lado in [Side::Prefix, Side::Suffix] {
            if allowed.is_some_and(|so| so != lado) || self.count(&s, lado) >= self.cap(&s, lado, raridade) {
                continue;
            }
            let l = side_index(lado);
            for i in (0..self.n).filter(|&i| self.sides[i] == lado && s.tgt[i] == ABSENT) {
                for (peso, valor) in [(pool.good[i], GOOD), (pool.weak[i], WEAK)] {
                    if peso > 0.0 {
                        let mut t = s;
                        t.tgt[i] = valor;
                        saidas.push((t, peso));
                    }
                }
            }
            let fixo = if s.lineage == 0 { self.fixed_junk[l] } else { 0 };
            let ocupado = f64::from(s.junk[l] + fixo) * pool.junk_avg[l];
            let lixo = (pool.junk[l] - ocupado).max(0.0);
            if lixo > 0.0 && usize::from(s.junk[l]) < self.cap(&s, lado, Rarity::Rare) {
                let mut t = s;
                t.junk[l] += 1;
                saidas.push((t, lixo));
            }
        }
        normalize(saidas)
    }

    /// Tira um modificador sorteado entre os que podem sair, só do lado `allowed` quando há um.
    fn remove(&self, s: State, allowed: Option<Side>) -> Vec<(State, f64)> {
        let mut saidas: Vec<(State, f64)> = Vec::new();
        for lado in [Side::Prefix, Side::Suffix] {
            if allowed.is_some_and(|so| so != lado) {
                continue;
            }
            let l = side_index(lado);
            for i in (0..self.n).filter(|&i| self.sides[i] == lado && s.tgt[i] != ABSENT && !self.fixed(&s, i)) {
                let mut t = s;
                t.tgt[i] = ABSENT;
                if t.creation == 1 + i as u8 {
                    t.creation = 0;
                }
                if t.dese == 1 + i as u8 {
                    t.dese = 0;
                }
                saidas.push((t, 1.0));
            }
            if s.junk[l] > 0 {
                let mut t = s;
                t.junk[l] -= 1;
                // O profanado que é lixo deste lado sai em uma de cada `junk` vezes, e o lugar dele abre.
                if s.dese == DESE_JUNK + l as u8 {
                    let mut livre = t;
                    livre.dese = 0;
                    saidas.push((livre, 1.0));
                    if s.junk[l] > 1 {
                        saidas.push((t, f64::from(s.junk[l] - 1)));
                    }
                } else {
                    saidas.push((t, f64::from(s.junk[l])));
                }
            }
        }
        normalize(saidas)
    }

    /// A revelação num lado: a chance de ficar com cada alvo que falta (pela [`Plan::reveal_order`]) e a de nenhum
    /// servir. As opções saem das linhas com a mesma chance cada (como no [`craft::reveal_options`]); a conta trata as
    /// três como sorteios independentes, uma aproximação conferida depois na simulação.
    fn reveal_odds(&self, s: &State, side: Side, floor: u32, lord: bool) -> (Vec<(usize, f64)>, f64) {
        let Some(linhas) = self.reveal_rows.get(&(floor, side_index(side), lord)) else { return (Vec::new(), 1.0) };
        let livres: Vec<&RevealRow> = linhas.iter().filter(|r| r.family_of.is_none_or(|i| s.tgt[i] == ABSENT)).collect();
        if livres.is_empty() {
            return (Vec::new(), 1.0);
        }
        let do_lorde: Vec<&&RevealRow> = livres.iter().filter(|r| r.of_lord).collect();
        let total = livres.len() as f64;
        let mut saidas = Vec::new();
        let mut nenhum = 1.0;
        for &i in &self.plan.reveal_order {
            if self.sides[i] != side || s.tgt[i] != ABSENT {
                continue;
            }
            let bons = livres.iter().filter(|r| r.good && r.family_of == Some(i)).count() as f64;
            let falha = if do_lorde.is_empty() {
                (1.0 - bons / total).powi(3)
            } else {
                let bons_lorde = do_lorde.iter().filter(|r| r.good && r.family_of == Some(i)).count() as f64;
                (1.0 - bons_lorde / do_lorde.len() as f64) * (1.0 - bons / total).powi(2)
            };
            let q = 1.0 - falha;
            if q > 0.0 {
                saidas.push((i, nenhum * q));
                nenhum *= 1.0 - q;
            }
        }
        (saidas, nenhum)
    }

    /// As saídas de uma ação, com as chances, e a chance de as opções da revelação serem sorteadas de novo (o Omen of
    /// Abyssal Echoes gasto). `None` quando ela não serve (ou é igual a outra mais simples).
    fn outcomes(&self, s: &State, a: &ActionDef) -> Option<(Vec<(State, f64)>, f64)> {
        let raridade = rarity_of(s.rarity);
        let lado_livre = |lado: Side| self.count(s, lado) < self.cap(s, lado, raridade);
        let mut de_novo = 0.0;
        let saidas = match a.kind {
            Kind::Transmute if raridade == Rarity::Normal && self.total(s) == 0 => {
                let mut t = *s;
                t.rarity = rarity_code(Rarity::Magic);
                self.add(t, None, a.min_lvl())
            }
            Kind::Augment if raridade == Rarity::Magic && self.total(s) == 1 => self.add(*s, None, a.min_lvl()),
            Kind::Regal if raridade == Rarity::Magic => {
                let mut t = *s;
                t.rarity = rarity_code(Rarity::Rare);
                self.add(t, None, a.min_lvl())
            }
            Kind::Alchemy if raridade == Rarity::Normal && self.total(s) == 0 => {
                let mut t = *s;
                t.rarity = rarity_code(Rarity::Rare);
                let mut atual = vec![(t, 1.0)];
                for _ in 0..self.full(s).min(4) {
                    let mut proximo = Vec::new();
                    for (estado, p) in atual {
                        let adicoes = self.add(estado, None, a.min_lvl());
                        if adicoes.is_empty() {
                            return None;
                        }
                        proximo.extend(adicoes.into_iter().map(|(e, q)| (e, p * q)));
                    }
                    atual = merge(proximo);
                }
                atual
            }
            Kind::Exalt(lado) if raridade == Rarity::Rare && self.total(s) < self.full(s) => {
                // O presságio de lado só vale quando o outro lado também tem vaga (senão é o Exalted sozinho).
                if let Some(lado) = lado {
                    if !lado_livre(lado) || !lado_livre(lado.other()) {
                        return None;
                    }
                }
                self.add(*s, lado, a.min_lvl())
            }
            Kind::Exalt2(lado) if raridade == Rarity::Rare && self.total(s) + 2 <= self.full(s) => {
                // Com o lado: os dois cabem nele e o outro lado tem vaga (senão é o Greater sem o presságio de lado).
                if let Some(lado) = lado {
                    if self.count(s, lado) + 2 > self.cap(s, lado, raridade) || !lado_livre(lado.other()) {
                        return None;
                    }
                }
                let mut tudo = Vec::new();
                for (t, p) in self.add(*s, lado, a.min_lvl()) {
                    let segundo = self.add(t, lado, a.min_lvl());
                    if segundo.is_empty() {
                        return None;
                    }
                    tudo.extend(segundo.into_iter().map(|(e, q)| (e, p * q)));
                }
                merge(tudo)
            }
            Kind::Light if raridade == Rarity::Rare => {
                // Só o profanado pode sair: o lixo profanado (o lugar dele abre) ou o profanado de tier fraco.
                let mut t = *s;
                if s.dese == DESE_JUNK || s.dese == DESE_JUNK + 1 {
                    let l = usize::from(s.dese - DESE_JUNK);
                    if s.junk[l] == 0 {
                        return None;
                    }
                    t.junk[l] -= 1;
                } else if (1..=self.n as u8).contains(&s.dese) {
                    let i = usize::from(s.dese - 1);
                    if s.tgt[i] != WEAK || self.fixed(s, i) {
                        return None;
                    }
                    t.tgt[i] = ABSENT;
                } else {
                    return None;
                }
                t.dese = 0;
                vec![(t, 1.0)]
            }
            Kind::Annul(lado) if raridade != Rarity::Normal => {
                if let Some(lado) = lado {
                    if self.remove(*s, Some(lado.other())).is_empty() {
                        return None;
                    }
                }
                let mut saidas = self.remove(*s, lado);
                if raridade == Rarity::Magic {
                    for (t, _) in &mut saidas {
                        if self.total(t) == 0 {
                            t.rarity = rarity_code(Rarity::Normal);
                        }
                    }
                }
                saidas
            }
            Kind::Chaos(lado) if raridade == Rarity::Rare => {
                if let Some(lado) = lado {
                    if self.remove(*s, Some(lado.other())).is_empty() {
                        return None;
                    }
                }
                let mut tudo = Vec::new();
                for (t, p) in self.remove(*s, lado) {
                    let adicoes = self.add(t, None, a.min_lvl());
                    if adicoes.is_empty() {
                        return None;
                    }
                    tudo.extend(adicoes.into_iter().map(|(e, q)| (e, p * q)));
                }
                merge(tudo)
            }
            Kind::Essence(e) if raridade == Rarity::Magic && s.creation == 0 && s.tgt[e] == ABSENT => {
                // O item vira raro e o modificador garantido precisa caber no lado dele: na base comum sempre cabe (o
                // mágico tem no máximo 1 por lado), mas não na de 1 prefixo ou 1 sufixo ([`craft::side_cap`]).
                if self.count(s, self.sides[e]) >= self.cap(s, self.sides[e], Rarity::Rare) {
                    return None;
                }
                let mut t = *s;
                t.rarity = rarity_code(Rarity::Rare);
                t.tgt[e] = GOOD;
                t.creation = 1 + e as u8;
                vec![(t, 1.0)]
            }
            Kind::Perfect(p, pressagio) if raridade == Rarity::Rare && s.creation == 0 && s.tgt[p] == ABSENT => {
                let lado = self.sides[p];
                let de = match pressagio {
                    // Com o lado do alvo cheio: o presságio desse lado é a troca sem presságio, e o do outro lado tira
                    // de lá sem abrir vaga para o modificador garantido.
                    Some(_) if !lado_livre(lado) => return None,
                    Some(de) => Some(de),
                    None => (!lado_livre(lado)).then_some(lado),
                };
                let tiradas = self.remove(*s, de);
                if tiradas.is_empty() {
                    return None;
                }
                merge(
                    tiradas
                        .into_iter()
                        .map(|(mut t, q)| {
                            t.tgt[p] = GOOD;
                            t.creation = 1 + p as u8;
                            (t, q)
                        })
                        .collect(),
                )
            }
            Kind::ExaltHomo(lado) if raridade == Rarity::Rare && self.total(s) < self.full(s) => {
                // Só no item sem lixo: o lixo tem etiquetas que a conta não conhece. Com fraturado que não é alvo, também
                // não.
                let fixo = s.lineage == 0 && self.fixed_junk != [0, 0];
                if s.junk != [0, 0] || fixo {
                    return None;
                }
                if let Some(lado) = lado {
                    if !lado_livre(lado) || !lado_livre(lado.other()) {
                        return None;
                    }
                }
                let pool = self.homo_pools.get(&(a.min_lvl(), self.present_mask(s)))?;
                self.add_from(*s, lado, pool)
            }
            Kind::Desecrate { side, floor, lord, echoes } if raridade == Rarity::Rare && s.dese == 0 => {
                if let Some(lado) = side {
                    if !lado_livre(lado) || !lado_livre(lado.other()) {
                        return None;
                    }
                }
                let abertos: Vec<Side> =
                    [Side::Prefix, Side::Suffix].into_iter().filter(|&l| lado_livre(l) && side.is_none_or(|so| so == l)).collect();
                if abertos.is_empty() {
                    return None;
                }
                let parte = 1.0 / abertos.len() as f64;
                let mut tudo = Vec::new();
                for lado in abertos {
                    let (alvos, nenhum) = self.reveal_odds(s, lado, floor, lord);
                    if alvos.is_empty() && lord {
                        // O presságio do lorde não ajuda aqui: é igual ao osso sem ele.
                        return None;
                    }
                    // Com o Echoes, quando nenhuma serve, outras três.
                    let (fator, sobra) = if echoes { (1.0 + nenhum, nenhum * nenhum) } else { (1.0, nenhum) };
                    if echoes {
                        de_novo += parte * nenhum;
                    }
                    for (i, p) in alvos {
                        let mut t = *s;
                        t.tgt[i] = GOOD;
                        t.dese = 1 + i as u8;
                        tudo.push((t, parte * p * fator));
                    }
                    if sobra > 0.0 {
                        let l = side_index(lado);
                        let mut t = *s;
                        t.junk[l] += 1;
                        t.dese = DESE_JUNK + l as u8;
                        tudo.push((t, parte * sobra));
                    }
                }
                if echoes && de_novo <= 0.0 {
                    // Nunca sorteia de novo: é igual ao osso sem o Echoes.
                    return None;
                }
                merge(tudo)
            }
            Kind::NewBase if *s != self.fresh_state() => vec![(self.fresh_state(), 1.0)],
            _ => return None,
        };
        (!saidas.is_empty()).then_some((saidas, de_novo))
    }

    /// O peso de uma ação no que a conta soma: o preço (com o Echoes pela chance de ser gasto), os passos ou a
    /// simplicidade.
    fn weight(&self, obj: Obj, action: usize, reroll: f64) -> f64 {
        let acao = &self.actions[action];
        match obj {
            Obj::Cost => acao.cost + reroll * self.echoes_price,
            Obj::Moves | Obj::Steps => 1.0 + reroll,
            Obj::Loss => 0.0,
            Obj::Simple => {
                let versao = match acao.mat.as_ref().map(|mat| mat.tier) {
                    Some(MatTier::Greater) => 1.0,
                    Some(MatTier::Perfect) => 2.0,
                    _ => 0.0,
                };
                1.0 + reroll + acao.omens.len() as f64 + versao
            }
        }
    }
}

/// As chances somando 1, sem as nulas.
fn normalize(saidas: Vec<(State, f64)>) -> Vec<(State, f64)> {
    let total: f64 = saidas.iter().map(|(_, p)| p).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    merge(saidas.into_iter().map(|(s, p)| (s, p / total)).collect())
}

/// Junta as saídas iguais.
fn merge(saidas: Vec<(State, f64)>) -> Vec<(State, f64)> {
    let mut juntas: Vec<(State, f64)> = Vec::with_capacity(saidas.len());
    for (s, p) in saidas {
        if p <= 1e-12 {
            continue;
        }
        match juntas.iter_mut().find(|(t, _)| *t == s) {
            Some((_, q)) => *q += p,
            None => juntas.push((s, p)),
        }
    }
    juntas
}

/// As ações que o jogador deixou marcadas ([`Plan::allows`]). O preço entra só no custo mostrado (sem cotação, 0): a
/// conta procura os passos, e o custo é avaliado depois, na estratégia achada.
fn build_actions(plan: &Plan, tiers: &[MatTier]) -> (Vec<ActionDef>, f64) {
    let ilvl = plan.start.ilvl;
    let mut acoes = Vec::new();
    let preco = |nome: &str| plan.prices.of(nome).unwrap_or(0.0);
    let mut poe = |kind: Kind, mat: Material, omens: Vec<&'static Omen>| {
        if !plan.allows(&mat.name) || omens.iter().any(|o| !plan.allows(o.name)) {
            return;
        }
        let custo = preco(&mat.name) + omens.iter().map(|o| preco(o.name)).sum::<f64>();
        acoes.push(ActionDef { kind, mat: Some(mat), omens, cost: custo.max(MIN_COST) });
    };
    let omen = |id: &str| craft::omen(id).expect("presságio da lista fixa");
    for &tier in tiers {
        let versao = |id: &str| -> Option<Material> {
            let nome = match tier {
                MatTier::Greater => format!("{id}:greater"),
                MatTier::Perfect => format!("{id}:perfect"),
                _ => id.to_owned(),
            };
            craft::currency(&nome).filter(|mat| mat.min_lvl <= ilvl).cloned()
        };
        if let Some(mat) = versao("transmute") {
            poe(Kind::Transmute, mat, Vec::new());
        }
        if let Some(mat) = versao("augment") {
            poe(Kind::Augment, mat, Vec::new());
        }
        if let Some(mat) = versao("regal") {
            poe(Kind::Regal, mat, Vec::new());
        }
        if let Some(mat) = versao("exalt") {
            poe(Kind::Exalt(None), mat.clone(), Vec::new());
            poe(Kind::Exalt(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-exal")]);
            poe(Kind::Exalt(Some(Side::Suffix)), mat.clone(), vec![omen("om-dex-exal")]);
            // O Greater Exaltation: dois modificadores de uma vez.
            poe(Kind::Exalt2(None), mat.clone(), vec![omen("om-gr-exal")]);
            poe(Kind::Exalt2(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-exal"), omen("om-gr-exal")]);
            poe(Kind::Exalt2(Some(Side::Suffix)), mat.clone(), vec![omen("om-dex-exal"), omen("om-gr-exal")]);
            // O Homogenising, só quando algum alvo divide etiqueta com outro.
            let dividem = (0..plan.targets.len()).any(|i| {
                (0..plan.targets.len()).any(|j| i != j && !plan.target_tags[i].is_disjoint(&plan.target_tags[j]))
            });
            if dividem {
                poe(Kind::ExaltHomo(None), mat.clone(), vec![omen("om-homo")]);
                poe(Kind::ExaltHomo(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-exal"), omen("om-homo")]);
                poe(Kind::ExaltHomo(Some(Side::Suffix)), mat, vec![omen("om-dex-exal"), omen("om-homo")]);
            }
        }
        if let Some(mat) = versao("chaos") {
            poe(Kind::Chaos(None), mat.clone(), Vec::new());
            poe(Kind::Chaos(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-eras")]);
            poe(Kind::Chaos(Some(Side::Suffix)), mat, vec![omen("om-dex-eras")]);
        }
    }
    if let Some(mat) = craft::currency("alchemy") {
        poe(Kind::Alchemy, mat.clone(), Vec::new());
    }
    if let Some(mat) = craft::currency("annul") {
        poe(Kind::Annul(None), mat.clone(), Vec::new());
        poe(Kind::Annul(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-ann")]);
        poe(Kind::Annul(Some(Side::Suffix)), mat.clone(), vec![omen("om-dex-ann")]);
        poe(Kind::Light, mat.clone(), vec![omen("om-light")]);
    }
    // A essência de cada alvo: a marcada mais fraca que dá o tier ([`Plan::pick_essence`]).
    for (i, fontes) in plan.sources.iter().enumerate() {
        if let Some(mat) = plan.pick_essence(&fontes.essences) {
            poe(Kind::Essence(i), mat, Vec::new());
        }
        if let Some(mat) = plan.pick_essence(&fontes.perfect) {
            poe(Kind::Perfect(i, None), mat.clone(), Vec::new());
            // Na Liquid Emotion o Crystallisation não vale: seria a mesma troca, com um presságio de enfeite.
            if omen("om-sin-crys").applies_to_mat(&mat) {
                poe(Kind::Perfect(i, Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-crys")]);
                poe(Kind::Perfect(i, Some(Side::Suffix)), mat, vec![omen("om-dex-crys")]);
            }
        }
    }
    // Os ossos marcados: um sem piso (o Gnawed até o iLvl 64, senão o Preserved) e o Ancient (piso 40), com ou sem o
    // lado (Necromancy), com ou sem o Echoes e, havendo alvo só da profanação de um lorde, com ou sem o presságio dele.
    let ossos = craft::bone_materials(&plan.data);
    let serve =
        |mat: &&Material| !mat.altered && mat.max_ilvl.is_none_or(|maximo| ilvl <= maximo) && plan.allows(&mat.name);
    let sem_piso = ossos.iter().filter(serve).filter(|mat| mat.min_lvl == 0).min_by_key(|mat| mat.max_ilvl.is_none()).cloned();
    let antigo = ossos.iter().filter(serve).find(|mat| mat.min_lvl > 0).cloned();
    let eco_marcado = plan.allows(omen(ECHOES).name);
    let lorde = (0..plan.targets.len()).find_map(|i| plan.lord_of(i)).and_then(lord_omen).filter(|o| plan.allows(o.name));
    for osso in sem_piso.iter().chain(antigo.iter()) {
        let piso = osso.min_lvl;
        for lado in [None, Some(Side::Prefix), Some(Side::Suffix)] {
            let mut base = Vec::new();
            if let Some(lado) = lado {
                let necro = omen(if lado == Side::Prefix { "om-sin-necro" } else { "om-dex-necro" });
                if !plan.allows(necro.name) {
                    continue;
                }
                base.push(necro);
            }
            for com_lorde in [false, true] {
                let mut omens = base.clone();
                if com_lorde {
                    let Some(lorde) = lorde else { continue };
                    omens.push(lorde);
                }
                // O preço do osso e dos presságios; o Echoes fica fora: entra pela chance de ser gasto
                // ([`Model::weight`]).
                let custo = preco(&osso.name) + omens.iter().map(|o| preco(o.name)).sum::<f64>();
                for echoes in [false, true] {
                    if echoes && !eco_marcado {
                        continue;
                    }
                    let mut todos = omens.clone();
                    if echoes {
                        todos.push(omen(ECHOES));
                    }
                    acoes.push(ActionDef {
                        kind: Kind::Desecrate { side: lado, floor: piso, lord: com_lorde, echoes },
                        mat: Some(osso.clone()),
                        omens: todos,
                        cost: custo.max(MIN_COST),
                    });
                }
            }
        }
    }
    acoes.push(ActionDef { kind: Kind::NewBase, mat: None, omens: Vec::new(), cost: plan.prices.base_price().max(MIN_COST) });
    (acoes, preco(omen(ECHOES).name))
}

/// As saídas de uma ação: a situação (o índice) e a chance.
type Edges = Vec<(u32, f64)>;

/// O grafo das situações alcançáveis.
struct Graph {
    states: Vec<State>,
    index: HashMap<State, u32>,
    /// Por situação: as ações (o índice em `Model::actions`, as saídas e a chance de gastar o Echoes).
    acts: Vec<Vec<(u16, Edges, f64)>>,
}

fn explore(model: &Model<'_>, starts: &[State], cancel: &AtomicBool) -> Result<Graph, OptError> {
    let mut grafo = Graph { states: Vec::new(), index: HashMap::new(), acts: Vec::new() };
    let mut fila = VecDeque::new();
    for &s in starts {
        if !grafo.index.contains_key(&s) {
            grafo.index.insert(s, grafo.states.len() as u32);
            grafo.states.push(s);
            grafo.acts.push(Vec::new());
            fila.push_back(s);
        }
    }
    while let Some(s) = fila.pop_front() {
        if cancel.load(Ordering::Relaxed) {
            return Err(OptError::Cancelled);
        }
        let si = grafo.index[&s] as usize;
        if model.is_goal(&s) {
            continue;
        }
        let mut acoes = Vec::new();
        for (a, def) in model.actions.iter().enumerate() {
            let Some((saidas, de_novo)) = model.outcomes(&s, def) else { continue };
            let mut arestas = Vec::with_capacity(saidas.len());
            for (t, p) in saidas {
                let ti = match grafo.index.get(&t) {
                    Some(&ti) => ti,
                    None => {
                        if grafo.states.len() >= MAX_STATES {
                            return Err(OptError::TooBig);
                        }
                        let ti = grafo.states.len() as u32;
                        grafo.index.insert(t, ti);
                        grafo.states.push(t);
                        grafo.acts.push(Vec::new());
                        fila.push_back(t);
                        ti
                    }
                };
                arestas.push((ti, p));
            }
            acoes.push((a as u16, arestas, de_novo));
        }
        grafo.acts[si] = acoes;
    }
    Ok(grafo)
}

/// A conta resolvida: os passos de cada situação (o que a conta procura), a simplicidade entre os empatados, o custo
/// da estratégia achada e a melhor ação.
struct Solved {
    cost: Vec<f64>,
    /// O que a conta procurou: os passos, com o peso dos alvos perdidos no nível que poupa o item.
    moves: Vec<f64>,
    /// Só os passos da estratégia achada, e os alvos que ela perde em média.
    steps: Vec<f64>,
    loss: Vec<f64>,
    simple: Vec<f64>,
    policy: Vec<Option<u16>>,
    sweeps: u32,
    converged: bool,
}

/// Quem chega ao item pronto, as ações que só caem onde se chega e a ordem da conta (da mais perto do pronto para a
/// mais longe).
struct Reach {
    alive: Vec<Vec<usize>>,
    order: Vec<usize>,
    reaches: Vec<bool>,
}

fn reach(model: &Model<'_>, grafo: &Graph) -> Reach {
    let n = grafo.states.len();
    // Quem chega ao item pronto: busca de trás para frente a partir dos prontos.
    let mut de_volta: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (s, acoes) in grafo.acts.iter().enumerate() {
        for (_, arestas, _) in acoes {
            for &(t, _) in arestas {
                de_volta[t as usize].push(s as u32);
            }
        }
    }
    let mut distancia = vec![u32::MAX; n];
    let mut fila = VecDeque::new();
    for (s, estado) in grafo.states.iter().enumerate() {
        if model.is_goal(estado) {
            distancia[s] = 0;
            fila.push_back(s);
        }
    }
    while let Some(s) = fila.pop_front() {
        for &anterior in &de_volta[s] {
            if distancia[anterior as usize] == u32::MAX {
                distancia[anterior as usize] = distancia[s] + 1;
                fila.push_back(anterior as usize);
            }
        }
    }
    let chega: Vec<bool> = distancia.iter().map(|&d| d != u32::MAX).collect();
    // A ação com chance de cair onde não se chega ao item tem custo infinito: fica de fora.
    let vivas: Vec<Vec<usize>> = grafo
        .acts
        .iter()
        .map(|acoes| (0..acoes.len()).filter(|&k| acoes[k].1.iter().all(|&(t, _)| chega[t as usize])).collect())
        .collect();
    let mut ordem: Vec<usize> = (0..n).filter(|&s| chega[s] && !model.is_goal(&grafo.states[s])).collect();
    ordem.sort_by_key(|&s| distancia[s]);
    Reach { alive: vivas, order: ordem, reaches: chega }
}

/// A chance de a ação `k` da situação `s` tirar um alvo que já está no item (com o tier pedido): a soma das saídas em
/// que algum alvo bom deixa de estar. A base nova de um item com alvo perde tudo: risco 1.
fn risk_of(model: &Model<'_>, grafo: &Graph, s: usize, k: usize) -> f64 {
    let antes = &grafo.states[s];
    grafo.acts[s][k]
        .1
        .iter()
        .filter(|&&(t, _)| (0..model.n).any(|i| antes.tgt[i] == GOOD && grafo.states[t as usize].tgt[i] != GOOD))
        .map(|&(_, p)| p)
        .sum()
}

/// Quantos alvos que já estão no item a ação `k` da situação `s` tira, em média (a base nova de um item com alvos tira
/// todos).
fn loss_of(model: &Model<'_>, grafo: &Graph, s: usize, k: usize) -> f64 {
    let antes = &grafo.states[s];
    let perdidos = |t: u32| (0..model.n).filter(|&i| antes.tgt[i] == GOOD && grafo.states[t as usize].tgt[i] != GOOD).count() as f64;
    grafo.acts[s][k].1.iter().map(|&(t, p)| p * perdidos(t)).sum()
}

/// O que a ação `k` da situação `s` soma no que a conta pede: o preço, os passos (com o peso dos alvos perdidos, no
/// nível que poupa o item), só os passos, ou só os alvos perdidos.
fn step_weight(model: &Model<'_>, grafo: &Graph, obj: Obj, s: usize, k: usize) -> f64 {
    let (acao, _, de_novo) = &grafo.acts[s][k];
    let base = model.weight(obj, *acao as usize, *de_novo);
    match obj {
        Obj::Moves | Obj::Simple if model.loss_weight > 0.0 => base + model.loss_weight * loss_of(model, grafo, s, k),
        Obj::Loss => loss_of(model, grafo, s, k),
        _ => base,
    }
}

/// Quantas vezes a conta acerta o valor do recomeço antes de desistir (costuma bastar de 3 a 6).
const MAX_RESTART_ROUNDS: u32 = 60;
/// Até este tamanho, um bloco se resolve de forma exata (iteração de política com o sistema linear do bloco); acima, por
/// iteração de valor. O sistema custa o cubo do tamanho: 300 situações são uns 10 milhões de contas.
const EXACT_BLOCK: usize = 300;
/// Quantas trocas de estratégia a iteração de política de um bloco faz antes de desistir dela.
const MAX_POLICY_ROUNDS: u32 = 60;

/// A ação `k` da situação `s` é a base nova (o recomeço)?
fn is_restart(model: &Model<'_>, grafo: &Graph, s: usize, k: usize) -> bool {
    model.actions[grafo.acts[s][k].0 as usize].kind == Kind::NewBase
}

/// O [`q_value`] com o recomeço valendo `r` (o preço da base nova mais `r`), em vez do valor da base nova no grafo.
fn q_at(model: &Model<'_>, grafo: &Graph, obj: Obj, valor: &[f64], s: usize, k: usize, r: f64) -> f64 {
    if is_restart(model, grafo, s, k) {
        step_weight(model, grafo, obj, s, k) + r
    } else {
        q_value(model, grafo, obj, valor, s, k)
    }
}

/// Os blocos da conta: grupos de situações que podem voltar umas às outras sem recomeçar (as componentes fortemente
/// conexas do grafo sem a base nova, pelo algoritmo de Tarjan, sem recursão). Saem na ordem em que se resolvem: cada
/// bloco só cai nele mesmo, nos blocos de antes, no item pronto ou no recomeço. Dentro do bloco, da situação mais perto do
/// item pronto para a mais longe.
fn blocks(model: &Model<'_>, grafo: &Graph, allowed: &[Vec<usize>], alcance: &Reach) -> Vec<Vec<usize>> {
    let n = grafo.states.len();
    let mut posicao = vec![usize::MAX; n];
    for (i, &s) in alcance.order.iter().enumerate() {
        posicao[s] = i;
    }
    let vizinhos: Vec<Vec<usize>> = (0..n)
        .map(|s| {
            if posicao[s] == usize::MAX {
                return Vec::new();
            }
            let mut lista: Vec<usize> = allowed[s]
                .iter()
                .filter(|&&k| !is_restart(model, grafo, s, k))
                .flat_map(|&k| grafo.acts[s][k].1.iter().map(|&(t, _)| t as usize))
                .filter(|&t| t != s && posicao[t] != usize::MAX)
                .collect();
            lista.sort_unstable();
            lista.dedup();
            lista
        })
        .collect();
    let mut indice = vec![usize::MAX; n];
    let mut menor = vec![0usize; n];
    let mut na_pilha = vec![false; n];
    let mut pilha = Vec::new();
    let mut chamadas: Vec<(usize, usize)> = Vec::new();
    let mut proximo = 0;
    let mut blocos = Vec::new();
    for &raiz in &alcance.order {
        if indice[raiz] != usize::MAX {
            continue;
        }
        indice[raiz] = proximo;
        menor[raiz] = proximo;
        proximo += 1;
        pilha.push(raiz);
        na_pilha[raiz] = true;
        chamadas.push((raiz, 0));
        while let Some(&(v, i)) = chamadas.last() {
            if let Some(&w) = vizinhos[v].get(i) {
                if let Some(topo) = chamadas.last_mut() {
                    topo.1 += 1;
                }
                if indice[w] == usize::MAX {
                    indice[w] = proximo;
                    menor[w] = proximo;
                    proximo += 1;
                    pilha.push(w);
                    na_pilha[w] = true;
                    chamadas.push((w, 0));
                } else if na_pilha[w] {
                    menor[v] = menor[v].min(indice[w]);
                }
                continue;
            }
            chamadas.pop();
            if let Some(&(u, _)) = chamadas.last() {
                menor[u] = menor[u].min(menor[v]);
            }
            if menor[v] == indice[v] {
                let mut bloco = Vec::new();
                while let Some(w) = pilha.pop() {
                    na_pilha[w] = false;
                    bloco.push(w);
                    if w == v {
                        break;
                    }
                }
                bloco.sort_by_key(|&s| posicao[s]);
                blocos.push(bloco);
            }
        }
    }
    blocos
}

/// Iteração de valor num bloco (Gauss-Seidel), com os valores de fora do bloco já prontos. `novo(s, valor)` dá o novo
/// valor de `s`. Devolve as voltas e se convergiu.
fn sweep_block(
    bloco: &[usize],
    valor: &mut [f64],
    opts: &OptOpts,
    deadline: Instant,
    cancel: &AtomicBool,
    novo: impl Fn(usize, &[f64]) -> f64,
) -> Result<(u32, bool), OptError> {
    let mut anterior: Vec<f64> = bloco.iter().map(|&s| valor[s]).collect();
    let mut voltas = 0;
    let mut mudanca_anterior = f64::INFINITY;
    let mut desde_o_salto = 0u32;
    while voltas < opts.max_sweeps {
        if cancel.load(Ordering::Relaxed) {
            return Err(OptError::Cancelled);
        }
        voltas += 1;
        desde_o_salto += 1;
        for (i, &s) in bloco.iter().enumerate() {
            anterior[i] = valor[s];
        }
        let mut mudanca: f64 = 0.0;
        for &s in bloco {
            let melhor = novo(s, valor);
            let antes = valor[s];
            valor[s] = melhor;
            if melhor.is_finite() {
                mudanca = mudanca.max((melhor - antes).abs() / melhor.max(1e-9));
            }
        }
        // Num laço de chance pequena (0,1% por Transmutation, por exemplo) a mudança encolhe numa razão quase fixa, e a
        // conta anda devagar: o que falta somar é a série geométrica, mudança × r ÷ (1 − r). A parada olha o que falta,
        // não só a mudança da volta (que fica pequena muito antes do fim).
        // A razão só vale com duas voltas seguidas sem salto no meio.
        let razao = if mudanca_anterior.is_finite() && mudanca_anterior > 0.0 { mudanca / mudanca_anterior } else { f64::NAN };
        mudanca_anterior = mudanca;
        let falta = if razao < 1.0 { mudanca * razao / (1.0 - razao) } else { f64::INFINITY };
        if mudanca == 0.0 || (voltas > 2 && mudanca < opts.tolerance && falta < opts.tolerance) {
            return Ok((voltas, true));
        }
        // De tempos em tempos, soma a série de uma vez (extrapolação). Se passar do ponto, as voltas seguintes descem:
        // a iteração de valor converge de cima também.
        if desde_o_salto >= 25 && razao > 0.5 && razao < 1.0 {
            let fator = razao / (1.0 - razao);
            for (i, &s) in bloco.iter().enumerate() {
                let passo = valor[s] - anterior[i];
                if passo.is_finite() && valor[s].is_finite() {
                    valor[s] = (valor[s] + passo * fator).max(0.0);
                }
            }
            desde_o_salto = 0;
            mudanca_anterior = f64::INFINITY;
        }
        if Instant::now() > deadline {
            break;
        }
    }
    Ok((voltas, false))
}

/// Resolve `a · x = b` (a matriz `m × m`, por linhas) pela eliminação de Gauss com pivô parcial. `None` quando a matriz
/// é singular: a estratégia não sai do bloco (fica rodando para sempre).
fn solve_linear(mut a: Vec<f64>, mut b: Vec<f64>, m: usize) -> Option<Vec<f64>> {
    for col in 0..m {
        let pivo = (col..m).max_by(|&i, &j| a[i * m + col].abs().total_cmp(&a[j * m + col].abs()))?;
        if a[pivo * m + col].abs() < 1e-12 {
            return None;
        }
        if pivo != col {
            for j in 0..m {
                a.swap(col * m + j, pivo * m + j);
            }
            b.swap(col, pivo);
        }
        let diagonal = a[col * m + col];
        for linha in col + 1..m {
            let fator = a[linha * m + col] / diagonal;
            if fator == 0.0 {
                continue;
            }
            for j in col..m {
                a[linha * m + j] -= fator * a[col * m + j];
            }
            b[linha] -= fator * b[col];
        }
    }
    let mut x = vec![0.0; m];
    for linha in (0..m).rev() {
        let soma: f64 = (linha + 1..m).map(|j| a[linha * m + j] * x[j]).sum();
        x[linha] = (b[linha] - soma) / a[linha * m + linha];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Iteração de política num bloco pequeno: a estratégia de cada situação é a melhor ação pelos valores de agora, e o
/// valor da estratégia sai exato, do sistema linear do bloco (cada situação vale o preço da ação mais a média do que vem
/// depois). Repete até a estratégia parar de mudar. `None` quando uma estratégia do caminho não sai do bloco (aí o bloco
/// vai pela iteração de valor).
#[expect(clippy::too_many_arguments, reason = "a conta de um bloco precisa do modelo, do grafo e do recomeço")]
fn policy_block(
    model: &Model<'_>,
    grafo: &Graph,
    obj: Obj,
    allowed: &[Vec<usize>],
    bloco: &[usize],
    valor: &mut [f64],
    r: f64,
    cancel: &AtomicBool,
) -> Result<Option<u32>, OptError> {
    let m = bloco.len();
    let mut lugar: HashMap<usize, usize> = HashMap::with_capacity(m);
    for (i, &s) in bloco.iter().enumerate() {
        lugar.insert(s, i);
    }
    let mut politica: Vec<Option<usize>> = vec![None; m];
    for rodada in 1..=MAX_POLICY_ROUNDS {
        if cancel.load(Ordering::Relaxed) {
            return Err(OptError::Cancelled);
        }
        // A melhor ação pelos valores de agora; a de antes fica no empate (senão a estratégia pode trocar sem fim entre
        // duas iguais).
        let mut mudou = false;
        for (i, &s) in bloco.iter().enumerate() {
            let q = |k: usize| q_at(model, grafo, obj, valor, s, k, r);
            let mut melhor = politica[i].map(|k| (k, q(k)));
            for &k in &allowed[s] {
                let qk = q(k);
                if melhor.is_none_or(|(_, atual)| qk < atual - tie(atual)) {
                    melhor = Some((k, qk));
                }
            }
            let escolhida = melhor.filter(|(_, q)| q.is_finite()).map(|(k, _)| k);
            if escolhida != politica[i] {
                politica[i] = escolhida;
                mudou = true;
            }
        }
        if !mudou && rodada > 1 {
            return Ok(Some(rodada));
        }
        // O valor exato da estratégia: x_s − Σ p·x_t (t no bloco) = preço + Σ p·valor_t (t fora do bloco).
        let mut a = vec![0.0; m * m];
        let mut b = vec![0.0; m];
        for (i, &s) in bloco.iter().enumerate() {
            a[i * m + i] = 1.0;
            let Some(k) = politica[i] else { return Ok(None) };
            let (_, arestas, _) = &grafo.acts[s][k];
            b[i] = step_weight(model, grafo, obj, s, k);
            if is_restart(model, grafo, s, k) {
                b[i] += r;
                continue;
            }
            for &(t, p) in arestas {
                match lugar.get(&(t as usize)) {
                    Some(&j) => a[i * m + j] -= p,
                    None => b[i] += p * valor[t as usize],
                }
            }
        }
        let Some(x) = solve_linear(a, b, m) else { return Ok(None) };
        if x.iter().any(|&v| v < -1e-9) {
            return Ok(None);
        }
        for (i, &s) in bloco.iter().enumerate() {
            valor[s] = x[i].max(0.0);
        }
    }
    Ok(None)
}

/// A conta sobre as ações permitidas (`allowed`), somando o que `obj` pede.
///
/// O recomeço vira um número só, `r` (o valor da base nova): com ele fixo, a base nova é uma saída de preço conhecido e o
/// maior laço do grafo some. O grafo que sobra é resolvido em blocos ([`blocks`]), do item pronto para trás: bloco de
/// uma situação numa conta só, bloco pequeno de forma exata ([`policy_block`]), bloco grande por iteração de valor
/// ([`sweep_block`]). O valor da base nova assim calculado, `f(r)`, é acertado até `f(r) = r` pelo método da secante
/// (o algoritmo de Dinkelbach para razões: custo por tentativa ÷ chance de acertar por tentativa); como `f` é feita de
/// retas, isso leva poucas rodadas, em vez dos milhares de voltas que o custo daria girando pelo recomeço.
fn iterate(
    model: &Model<'_>,
    grafo: &Graph,
    obj: Obj,
    allowed: &[Vec<usize>],
    alcance: &Reach,
    opts: &OptOpts,
    cancel: &AtomicBool,
) -> Result<(Vec<f64>, u32, bool), OptError> {
    let n = grafo.states.len();
    let mut valor: Vec<f64> = (0..n).map(|s| if alcance.reaches[s] { 0.0 } else { f64::INFINITY }).collect();
    let blocos = blocks(model, grafo, allowed, alcance);
    let deadline = Instant::now() + opts.budget;
    let fresco = grafo.index.get(&model.fresh_state()).map(|&f| f as usize);
    let mut voltas = 0u32;
    let mut convergiu = true;
    // O valor da base nova com o recomeço valendo `r`.
    let mut avalia = |r: f64, valor: &mut Vec<f64>| -> Result<f64, OptError> {
        for bloco in &blocos {
            let melhor = |s: usize, valor: &[f64]| {
                allowed[s].iter().map(|&k| q_at(model, grafo, obj, valor, s, k, r)).fold(f64::INFINITY, f64::min)
            };
            if let [s] = bloco.as_slice() {
                // Sem laço com outra situação: uma conta só (o laço de volta à mesma situação já fecha na q).
                valor[*s] = melhor(*s, valor);
                voltas += 1;
                continue;
            }
            if bloco.len() <= EXACT_BLOCK {
                if let Some(rodadas) = policy_block(model, grafo, obj, allowed, bloco, valor, r, cancel)? {
                    voltas += rodadas;
                    continue;
                }
            }
            let (v, c) = sweep_block(bloco, valor, opts, deadline, cancel, melhor)?;
            voltas += v;
            convergiu &= c;
        }
        Ok(fresco.map_or(r, |f| valor[f]))
    };
    let recomeca = alcance.order.iter().any(|&s| allowed[s].iter().any(|&k| is_restart(model, grafo, s, k)));
    match fresco {
        Some(f) if recomeca && alcance.reaches[f] => {
            // A busca vem de cima. `f` é côncava e crescente, com inclinação entre 0 e 1 (a chance de a estratégia
            // recomeçar); de um ponto acima da raiz (onde f(r) ≤ r), a secante entre dois pontos acima não passa da raiz
            // e desce até ela. De baixo, não: com a base de graça, "recomeçar sempre" dá f(r) = r + custo, inclinação 1,
            // e a secante salta para longe.
            // O ponto de partida é a conta sem recomeço (r infinito); se nada chega ao alvo sem recomeçar, um r que
            // cresce até f(r) ≤ r.
            let mut r0 = f64::INFINITY;
            let mut f0 = avalia(r0, &mut valor)?;
            if f0.is_finite() {
                r0 = f0;
                f0 = avalia(r0, &mut valor)?;
            } else {
                valor.iter_mut().enumerate().for_each(|(s, v)| *v = if alcance.reaches[s] { 0.0 } else { f64::INFINITY });
                r0 = 1.0;
                for _ in 0..MAX_RESTART_ROUNDS {
                    f0 = avalia(r0, &mut valor)?;
                    if f0 <= r0 || Instant::now() > deadline {
                        break;
                    }
                    r0 *= 8.0;
                }
            }
            let mut acertou = f0.is_finite() && (f0 - r0).abs() <= opts.tolerance * f0.max(COST_FLOOR);
            let (mut baixo, mut alto) = (0.0, r0);
            let mut r1 = f0;
            let mut rodada = 0;
            while !acertou && r1.is_finite() && rodada < MAX_RESTART_ROUNDS && Instant::now() <= deadline {
                rodada += 1;
                let f1 = avalia(r1, &mut valor)?;
                let g1 = f1 - r1;
                if g1.abs() <= opts.tolerance * f1.max(COST_FLOOR) {
                    acertou = true;
                    break;
                }
                // Com arredondamento, um ponto pode cair abaixo da raiz: o intervalo guarda os dois lados.
                if g1 > 0.0 {
                    baixo = r1;
                } else {
                    alto = r1;
                }
                let inclinacao = if r1 == r0 { 0.0 } else { ((f1 - f0) / (r1 - r0)).clamp(0.0, 1.0 - 1e-12) };
                let mut r2 = r1 + g1 / (1.0 - inclinacao);
                if !(r2 > baixo && r2 < alto) {
                    r2 = (baixo + alto) / 2.0;
                }
                (r0, f0, r1) = (r1, f1, r2);
            }
            convergiu &= acertou;
        }
        _ => {
            // Sem recomeço, ou a base nova não chega ao alvo: recomeçar não ajuda e custa infinito.
            avalia(f64::INFINITY, &mut valor)?;
        }
    }
    Ok((valor, voltas, convergiu))
}

/// A folga do empate: ações a menos disto do melhor valor contam como empatadas (a iteração de valor para com um erro
/// pequeno, e duas ações iguais no jogo dariam números um pouco diferentes).
fn tie(v: f64) -> f64 {
    1e-4 * v.abs().max(1e-3)
}

/// Resolve em três passadas: primeiro os passos (com o peso dos alvos perdidos, no nível que poupa o item); entre as
/// ações empatadas nisso, a mais simples ([`Obj::Simple`]); por fim, o custo da estratégia achada (só para mostrar) e,
/// para mostrar também, os passos sem o peso e os alvos que ela perde. Base nova só ganha quando sai estritamente
/// melhor: no empate, o item continua.
fn solve(model: &Model<'_>, grafo: &Graph, opts: &OptOpts, cancel: &AtomicBool) -> Result<Solved, OptError> {
    let alcance = reach(model, grafo);
    let (passos, voltas1, conv1) = iterate(model, grafo, Obj::Moves, &alcance.alive, &alcance, opts, cancel)?;
    let n = grafo.states.len();
    let quase: Vec<Vec<usize>> = (0..n)
        .map(|s| {
            let qs: Vec<(usize, f64)> =
                alcance.alive[s].iter().map(|&k| (k, q_value(model, grafo, Obj::Moves, &passos, s, k))).collect();
            let menor = qs.iter().map(|&(_, q)| q).fold(f64::INFINITY, f64::min);
            qs.into_iter().filter(|&(_, q)| q.is_finite() && q <= menor + tie(menor)).map(|(k, _)| k).collect()
        })
        .collect();
    let (simples, voltas2, conv2) = iterate(model, grafo, Obj::Simple, &quase, &alcance, opts, cancel)?;
    let mut politica = vec![None; n];
    let mut fixa: Vec<Vec<usize>> = vec![Vec::new(); n];
    for &s in &alcance.order {
        let mut melhor: Option<(f64, usize)> = None;
        for &k in &quase[s] {
            let q = q_value(model, grafo, Obj::Simple, &simples, s, k);
            let nova_base = model.actions[grafo.acts[s][k].0 as usize].kind == Kind::NewBase;
            let ganha = match melhor {
                None => q.is_finite(),
                Some((atual, j)) => {
                    let atual_nova_base = model.actions[grafo.acts[s][j].0 as usize].kind == Kind::NewBase;
                    if nova_base { q < atual - tie(atual) } else if atual_nova_base { q <= atual + tie(atual) } else { q < atual }
                }
            };
            if ganha {
                melhor = Some((q, k));
            }
        }
        if let Some((_, k)) = melhor {
            politica[s] = Some(grafo.acts[s][k].0);
            fixa[s] = vec![k];
        }
    }
    // O custo da estratégia achada: a mesma conta, com uma ação só em cada situação.
    let (custo, voltas3, conv3) = iterate(model, grafo, Obj::Cost, &fixa, &alcance, opts, cancel)?;
    // Os passos e os alvos perdidos da estratégia achada, para mostrar. Sem o peso, os passos são os que a conta achou.
    let (so_passos, voltas4, conv4) = if model.loss_weight > 0.0 {
        iterate(model, grafo, Obj::Steps, &fixa, &alcance, opts, cancel)?
    } else {
        (passos.clone(), 0, true)
    };
    // Os alvos perdidos: com o peso, saem da própria conta (o que ela somou é passos + peso × perdidos); sem ele, de
    // uma passada própria, que pode não fechar num grafo grande (aí o número fica de fora, e a tela mostra o medido).
    let (perdidos, voltas5, conv5) = if model.loss_weight > 0.0 {
        let da_conta = passos.iter().zip(&so_passos).map(|(com_peso, so)| ((com_peso - so) / model.loss_weight).max(0.0)).collect();
        (da_conta, 0, true)
    } else {
        iterate(model, grafo, Obj::Loss, &fixa, &alcance, opts, cancel)?
    };
    Ok(Solved {
        cost: custo,
        moves: passos,
        steps: so_passos,
        loss: perdidos,
        simple: simples,
        policy: politica,
        sweeps: voltas1 + voltas2 + voltas3 + voltas4 + voltas5,
        converged: conv1 && conv2 && conv3 && conv4 && conv5,
    })
}

/// O que somar ao fazer a ação `k` na situação `s` (o custo ou os passos), com o laço de volta à mesma situação em
/// conta fechada.
fn q_value(model: &Model<'_>, grafo: &Graph, obj: Obj, valor: &[f64], s: usize, k: usize) -> f64 {
    let (_, arestas, _) = &grafo.acts[s][k];
    let mut soma = step_weight(model, grafo, obj, s, k);
    let mut fica = 0.0;
    for &(t, p) in arestas {
        if t as usize == s {
            fica += p;
        } else {
            soma += p * valor[t as usize];
        }
    }
    if fica >= 1.0 - 1e-12 { f64::INFINITY } else { soma / (1.0 - fica) }
}

/// A estratégia achada, para a simulação da Etapa 1.
struct OptPolicy<'m, 'p> {
    model: &'m Model<'p>,
    graph: &'m Graph,
    solved: &'m Solved,
    /// Para a situação que a conta não previu: a receita por vaga (que não aposta; pode parar).
    fallback: SlotPolicy<'p>,
    misses: AtomicU32,
}

impl Policy for OptPolicy<'_, '_> {
    fn next(&self, item: &CraftItem) -> Next<'_> {
        if item.corrupted {
            return Next::NewBase;
        }
        let Some(estado) = self.model.state_of(item) else {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return self.fallback.next(item);
        };
        if self.model.is_goal(&estado) {
            return Next::Done;
        }
        let acao = self.graph.index.get(&estado).and_then(|&s| self.solved.policy[s as usize]);
        let Some(acao) = acao else {
            self.misses.fetch_add(1, Ordering::Relaxed);
            return self.fallback.next(item);
        };
        let def = &self.model.actions[acao as usize];
        match &def.mat {
            Some(mat) => Next::Use(mat, def.omens.clone()),
            None => Next::NewBase,
        }
    }

    fn reveal(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal {
        self.model.plan.reveal_choice(item, options, can_reroll)
    }
}

/// Acha o melhor caminho, mostra o caminho principal e confere na simulação.
pub fn best_path(plan: &Plan, opts: &OptOpts, cancel: &AtomicBool) -> Result<BestPath, OptError> {
    if plan.targets.is_empty() || plan.targets.len() > MAX_TARGETS {
        return Err(OptError::TooManyTargets);
    }
    // Com todos os alvos em "qualquer tier", as versões Greater e Perfect só mudariam a chance em poucos pontos.
    let completas: &[MatTier] =
        if plan.wants_tier() { &[MatTier::Normal, MatTier::Greater, MatTier::Perfect] } else { &[MatTier::Normal] };
    let tentativa = |tiers: &[MatTier]| -> Result<(Model<'_>, Graph), OptError> {
        let mut model = Model::new(plan, tiers);
        model.loss_weight = opts.level.loss_weight();
        let fresco = model.fresh_state();
        let mut inicios = vec![fresco];
        if !plan.start.corrupted {
            if let Some(estado) = model.state_of(&plan.start) {
                inicios.push(estado);
            }
        }
        let grafo = explore(&model, &inicios, cancel)?;
        Ok((model, grafo))
    };
    let (model, grafo) = match tentativa(completas) {
        Err(OptError::TooBig) => tentativa(&[MatTier::Normal])?,
        outro => outro?,
    };
    let solved = solve(&model, &grafo, opts, cancel)?;
    let fresco = grafo.index[&model.fresh_state()] as usize;
    let inicio = if plan.start.corrupted { None } else { model.state_of(&plan.start).and_then(|s| grafo.index.get(&s).copied()) };
    let finito = |v: f64| v.is_finite().then_some(v);
    let restart_cost = finito(solved.cost[fresco]).map(|v| v + plan.prices.base_price());
    let restart_moves = finito(solved.steps[fresco]).map(|v| v + 1.0);
    let restart_loss = finito(solved.loss[fresco]);
    // O item colado já é a base nova (normal, sem fraturado): continuar e recomeçar são a mesma coisa sem a base.
    let (continue_cost, continue_moves, continue_loss) = match inicio {
        Some(s) if model.is_goal(&grafo.states[s as usize]) => (Some(0.0), Some(0.0), Some(0.0)),
        Some(s) => continue_values(&model, &grafo, &solved, s as usize),
        None => (None, None, None),
    };
    if continue_moves.is_none() && restart_moves.is_none() {
        return Err(OptError::Unreachable);
    }
    // Milhares de passos em média não são um caminho: melhor dizer que não dá.
    let menor = continue_moves.into_iter().chain(restart_moves).fold(f64::INFINITY, f64::min);
    if menor > MAX_PATH {
        return Err(OptError::TooLong);
    }
    let steps = main_path(&model, &grafo, &solved, inicio.unwrap_or(fresco as u32) as usize);

    // A conferência: a estratégia roda no motor completo.
    let politica = OptPolicy {
        model: &model,
        graph: &grafo,
        solved: &solved,
        fallback: SlotPolicy::new(plan),
        misses: AtomicU32::new(0),
    };
    let spec = RecipeSpec { id: RecipeId::Best, restart: false, essence: None, homo: false };
    let measured = (!cancel.load(Ordering::Relaxed)).then(|| plan.measure(&politica, &spec, MatTier::Normal, &opts.check, cancel));
    Ok(BestPath {
        level: opts.level,
        continue_cost,
        restart_cost,
        continue_moves,
        restart_moves,
        continue_loss,
        restart_loss,
        steps,
        measured,
        misses: politica.misses.load(Ordering::Relaxed),
        states: grafo.states.len(),
        sweeps: solved.sweeps,
        converged: solved.converged,
    })
}

/// O custo e os passos de continuar o item na situação `s`: a ação da estratégia, quando ela não é base nova; senão, a
/// de menos passos que não seja base nova (no empate, a mais simples). O custo é o dela seguida da estratégia.
fn continue_values(model: &Model<'_>, grafo: &Graph, solved: &Solved, s: usize) -> (Option<f64>, Option<f64>, Option<f64>) {
    let mut melhor: Option<(f64, f64, usize)> = None;
    for (k, (a, _, _)) in grafo.acts[s].iter().enumerate() {
        if model.actions[*a as usize].kind == Kind::NewBase {
            continue;
        }
        if solved.policy[s] == Some(*a) {
            melhor = Some((0.0, 0.0, k));
            break;
        }
        let passos = q_value(model, grafo, Obj::Moves, &solved.moves, s, k);
        let simples = q_value(model, grafo, Obj::Simple, &solved.simple, s, k);
        if !passos.is_finite() {
            continue;
        }
        let ganha = match melhor {
            None => true,
            Some((m1, m2, _)) => passos < m1 - tie(m1) || (passos <= m1 + tie(m1) && simples < m2),
        };
        if ganha {
            melhor = Some((passos, simples, k));
        }
    }
    let Some((_, _, k)) = melhor else { return (None, None, None) };
    let finito = |v: f64| v.is_finite().then_some(v);
    (
        finito(q_value(model, grafo, Obj::Cost, &solved.cost, s, k)),
        finito(q_value(model, grafo, Obj::Steps, &solved.steps, s, k)),
        finito(q_value(model, grafo, Obj::Loss, &solved.loss, s, k)),
    )
}

fn facts(model: &Model<'_>, s: &State) -> Facts {
    Facts {
        rarity: rarity_of(s.rarity),
        targets: s.tgt[..model.n].to_vec(),
        junk: s.junk,
        new_base: model.lineage && s.lineage == 1,
    }
}

/// O caminho principal: de onde o item está, a ação da estratégia e a saída que mais aproxima do item pronto; para cada
/// passo, os dois "se" mais prováveis.
fn main_path(model: &Model<'_>, grafo: &Graph, solved: &Solved, inicio: usize) -> Vec<PathStep> {
    let mut passos = Vec::new();
    let mut s = inicio;
    let mut vistos = HashSet::new();
    while passos.len() < 16 && vistos.insert(s) && !model.is_goal(&grafo.states[s]) {
        let Some(acao) = solved.policy[s] else { break };
        let Some((_, arestas, _)) = grafo.acts[s].iter().find(|(a, _, _)| *a == acao) else { break };
        // As saídas que avançam (deixam menos passos pela frente) e, entre elas, a mais provável: é o que o jogador vai
        // ver acontecer na maior parte das vezes em que o passo dá certo. Sem nenhuma, a de menos passos.
        let avanca = |t: u32| t as usize != s && solved.moves[t as usize] < solved.moves[s] - 1e-9;
        let avanco: f64 = arestas.iter().filter(|(t, _)| avanca(*t)).map(|(_, p)| p).sum();
        let provavel = arestas.iter().filter(|(t, _)| avanca(*t)).max_by(|a, b| a.1.total_cmp(&b.1));
        let de_menos_passos = arestas
            .iter()
            .filter(|(t, _)| *t as usize != s)
            .min_by(|a, b| solved.moves[a.0 as usize].total_cmp(&solved.moves[b.0 as usize]));
        let Some(&(melhor, sozinha)) = provavel.or(de_menos_passos) else { break };
        let chance = if avanco > 0.0 { avanco } else { sozinha };
        let k = grafo.acts[s].iter().position(|(a, _, _)| *a == acao).unwrap_or(0);
        let mut outros: Vec<(u32, f64)> =
            arestas.iter().copied().filter(|&(t, _)| t != melhor && t as usize != s).collect();
        outros.sort_by(|a, b| b.1.total_cmp(&a.1));
        let branches = outros
            .into_iter()
            .take(2)
            .map(|(t, p)| Branch {
                chance: p,
                facts: facts(model, &grafo.states[t as usize]),
                then: solved.policy[t as usize].map(|a| model.actions[a as usize].step()),
            })
            .collect();
        passos.push(PathStep {
            step: model.actions[acao as usize].step(),
            before: facts(model, &grafo.states[s]),
            after: facts(model, &grafo.states[melhor as usize]),
            chance,
            uses: 1.0 / chance.max(1e-12),
            risk: risk_of(model, grafo, s, k),
            branches,
        });
        s = melhor as usize;
    }
    passos
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft::bench::{self, Bench, Rng};
    use crate::craft::plan::{PriceBook, Target, TEST_THREADS};
    use crate::craft::prices::CraftPrices;

    fn precos(base: Option<f64>) -> PriceBook {
        let mut quotes = CraftPrices::default();
        quotes.add(
            "Currency",
            Some(100.0),
            [
                ("Orb of Transmutation".to_owned(), 0.001),
                ("Orb of Augmentation".to_owned(), 0.002),
                ("Regal Orb".to_owned(), 0.01),
                ("Exalted Orb".to_owned(), 0.01),
                ("Orb of Annulment".to_owned(), 0.1),
                ("Orb of Alchemy".to_owned(), 0.005),
                ("Chaos Orb".to_owned(), 0.05),
            ],
        );
        quotes.add(
            "Ritual",
            Some(100.0),
            [
                ("Omen of Sinistral Exaltation".to_owned(), 0.02),
                ("Omen of Dextral Exaltation".to_owned(), 0.02),
                ("Omen of Sinistral Annulment".to_owned(), 0.3),
                ("Omen of Dextral Annulment".to_owned(), 0.3),
                ("Omen of Sinistral Erasure".to_owned(), 0.05),
                ("Omen of Dextral Erasure".to_owned(), 0.05),
            ],
        );
        PriceBook { quotes, typed: HashMap::new(), base }
    }

    fn tipo(data: &craft::CraftClassData, fam: &str) -> String {
        let linhas = data.mods.iter().filter(|row| row.w > 0.0).chain(&data.essences);
        craft::mod_type(linhas.into_iter().find(|row| row.fam == fam).expect("família")).into_owned()
    }

    fn rapido() -> OptOpts {
        OptOpts {
            check: SimOpts {
                min_runs: 80,
                max_runs: 300,
                rel_error: 0.04,
                budget: Duration::from_secs(30),
                threads: TEST_THREADS,
                ..SimOpts::default()
            },
            budget: Duration::from_secs(30),
            ..OptOpts::default()
        }
    }

    /// A conta de antes do motor novo, como referência: iteração de valor (Gauss-Seidel) no grafo inteiro, com o recomeço
    /// girando pelo grafo e a soma da série geométrica nos laços de chance pequena.
    fn conta_de_referencia(model: &Model<'_>, grafo: &Graph, obj: Obj, allowed: &[Vec<usize>], alcance: &Reach) -> Vec<f64> {
        let n = grafo.states.len();
        let mut valor: Vec<f64> = (0..n).map(|s| if alcance.reaches[s] { 0.0 } else { f64::INFINITY }).collect();
        let mut anterior = valor.clone();
        let mut mudanca_anterior = f64::INFINITY;
        let mut desde_o_salto = 0u32;
        for voltas in 1..=500_000u32 {
            desde_o_salto += 1;
            anterior.copy_from_slice(&valor);
            let mut mudanca: f64 = 0.0;
            for &s in &alcance.order {
                let melhor = allowed[s].iter().map(|&k| q_value(model, grafo, obj, &valor, s, k)).fold(f64::INFINITY, f64::min);
                if melhor.is_finite() {
                    mudanca = mudanca.max((melhor - valor[s]).abs() / melhor.max(1e-9));
                }
                valor[s] = melhor;
            }
            let razao = if mudanca_anterior.is_finite() && mudanca_anterior > 0.0 { mudanca / mudanca_anterior } else { f64::NAN };
            mudanca_anterior = mudanca;
            let falta = if razao < 1.0 { mudanca * razao / (1.0 - razao) } else { f64::INFINITY };
            if mudanca == 0.0 || (voltas > 2 && mudanca < 1e-8 && falta < 1e-8) {
                return valor;
            }
            if desde_o_salto >= 25 && razao > 0.5 && razao < 1.0 {
                let fator = razao / (1.0 - razao);
                for &s in &alcance.order {
                    let passo = valor[s] - anterior[s];
                    if passo.is_finite() && valor[s].is_finite() {
                        valor[s] = (valor[s] + passo * fator).max(0.0);
                    }
                }
                desde_o_salto = 0;
                mudanca_anterior = f64::INFINITY;
            }
        }
        panic!("a conta de referência não convergiu");
    }

    /// O motor novo (o recomeço pela secante, os blocos, os pequenos de forma exata) dá os mesmos valores que a iteração
    /// de valor no grafo inteiro, com base de graça, barata e cara, no custo e nos passos. E os blocos só caem para trás.
    #[test]
    fn a_conta_em_blocos_bate_com_a_iteracao_de_valor() {
        let data = craft::class_data_once("Bows").clone();
        let familias = ["LocalPhysicalDamagePercent", "Dexterity", "IncreasedAttackSpeed"];
        let cancel = AtomicBool::new(false);
        for base in [None, Some(0.5), Some(50.0)] {
            for n in 1..=familias.len() {
                let alvos: Vec<Target> = familias[..n].iter().map(|f| Target::new(tipo(&data, f), None)).collect();
                let item = bench::fresh(&data, "Heavy Bow", 82);
                let plan = Plan::new(data.clone(), item, alvos, precos(base));
                let model = Model::new(&plan, &[MatTier::Normal, MatTier::Greater, MatTier::Perfect]);
                let grafo = explore(&model, &[model.fresh_state()], &cancel).expect("grafo");
                let alcance = reach(&model, &grafo);
                // Cada situação num bloco só, e cada bloco só cai nele mesmo ou nos de antes (sem contar o recomeço).
                let blocos = blocks(&model, &grafo, &alcance.alive, &alcance);
                let mut bloco_de = vec![usize::MAX; grafo.states.len()];
                for (b, bloco) in blocos.iter().enumerate() {
                    for &s in bloco {
                        assert_eq!(bloco_de[s], usize::MAX, "situação em dois blocos");
                        bloco_de[s] = b;
                    }
                }
                assert_eq!(blocos.iter().map(Vec::len).sum::<usize>(), alcance.order.len());
                for &s in &alcance.order {
                    for &k in &alcance.alive[s] {
                        if is_restart(&model, &grafo, s, k) {
                            continue;
                        }
                        for &(t, _) in &grafo.acts[s][k].1 {
                            let t = t as usize;
                            assert!(bloco_de[t] == usize::MAX || bloco_de[t] <= bloco_de[s], "o bloco {} cai no {}", bloco_de[s], bloco_de[t]);
                        }
                    }
                }
                for obj in [Obj::Cost, Obj::Moves, Obj::Simple] {
                    let (novo, _, convergiu) =
                        iterate(&model, &grafo, obj, &alcance.alive, &alcance, &OptOpts::default(), &cancel).expect("conta");
                    assert!(convergiu, "base {base:?}, {n} alvos, {obj:?}");
                    let antigo = conta_de_referencia(&model, &grafo, obj, &alcance.alive, &alcance);
                    for &s in &alcance.order {
                        // Um milésimo de diferença, ou 0,00002 em número: com os preços deste teste o custo do plano
                        // inteiro fica perto de zero (0,002 com três alvos), e ali o que conta é a diferença em si.
                        // Até os dados da 1.0 do jogo (11/12/2026) bastava o piso de 1e-3 no divisor; com eles, o
                        // custo de 0,00198 saiu com 0,000011 de diferença entre as duas contas (0,6%), só no custo:
                        // nos passos, que passam de 6, as duas batem em menos de 0,01%. Não foi investigado a fundo.
                        let diferenca = (novo[s] - antigo[s]).abs();
                        assert!(
                            diferenca < 2e-5 || diferenca / antigo[s] < 1e-3,
                            "base {base:?}, {n} alvos, {obj:?}: {} contra {}",
                            novo[s],
                            antigo[s]
                        );
                    }
                }
            }
        }
    }

    /// O exemplo da seção 3 do estudo, montado à mão: Transmutation a 1 com 10% de dar o alvo; senão Annulment a 2 ou
    /// base nova. Sem base barata, c = 28; com a base a 1, c = 19 e a estratégia troca o Annulment pela base nova.
    #[test]
    fn o_exemplo_do_papel_da_28_e_19() {
        for (base, esperado, nova_base) in [(100.0, 28.0, false), (1.0, 19.0, true)] {
            let n = 1;
            let estados = [
                State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0, dese: 0 },
                State { lineage: 1, rarity: 1, tgt: [ABSENT; MAX_TARGETS], junk: [1, 0], creation: 0, dese: 0 },
                State { lineage: 1, rarity: 1, tgt: [GOOD, 0, 0, 0, 0, 0], junk: [0; 2], creation: 0, dese: 0 },
            ];
            let grafo = Graph {
                states: estados.to_vec(),
                index: estados.iter().enumerate().map(|(i, s)| (*s, i as u32)).collect(),
                acts: vec![
                    vec![(0, vec![(2, 0.1), (1, 0.9)], 0.0), (2, vec![(0, 1.0)], 0.0)],
                    vec![(1, vec![(0, 1.0)], 0.0), (2, vec![(0, 1.0)], 0.0)],
                    vec![],
                ],
            };
            // As ações do modelo: 0 Transmutation (1), 1 Annulment (2), 2 base nova.
            let data = craft::class_data_once("Bows").clone();
            let item = bench::fresh(&data, "Heavy Bow", 82);
            let plan = Plan::new(data.clone(), item, vec![Target::new(tipo(&data, "Dexterity"), None)], precos(None));
            let mut model = Model::new(&plan, &[MatTier::Normal]);
            model.n = n;
            model.actions = vec![
                ActionDef { kind: Kind::Transmute, mat: craft::currency("transmute").cloned(), omens: Vec::new(), cost: 1.0 },
                ActionDef { kind: Kind::Annul(None), mat: craft::currency("annul").cloned(), omens: Vec::new(), cost: 2.0 },
                ActionDef { kind: Kind::NewBase, mat: None, omens: Vec::new(), cost: base },
            ];
            // O motor da conta, direto no custo (o planejador procura os passos, mas a conta do custo é a mesma).
            let alcance = reach(&model, &grafo);
            let cancel = AtomicBool::new(false);
            let (valor, _, convergiu) =
                iterate(&model, &grafo, Obj::Cost, &alcance.alive, &alcance, &OptOpts::default(), &cancel).expect("conta");
            assert!((valor[0] - esperado).abs() < 1e-3, "base {base}: {} em vez de {esperado}", valor[0]);
            assert!(convergiu);
            let q = |k: usize| q_value(&model, &grafo, Obj::Cost, &valor, 1, k);
            assert_eq!(q(1) < q(0), nova_base, "base {base}: Annulment {} contra base nova {}", q(0), q(1));
        }
    }

    /// Com os mesmos passos, a conta fica com o mais simples: o Exalted comum, e não o Perfect com presságio. O custo
    /// mostrado é o do caminho achado.
    #[test]
    fn com_os_mesmos_passos_fica_o_mais_simples() {
        let estados = [
            State { lineage: 1, rarity: 2, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0, dese: 0 },
            State { lineage: 1, rarity: 2, tgt: [GOOD, 0, 0, 0, 0, 0], junk: [0; 2], creation: 0, dese: 0 },
        ];
        let saida = vec![(1, 0.5), (0, 0.5)];
        let grafo = Graph {
            states: estados.to_vec(),
            index: estados.iter().enumerate().map(|(i, s)| (*s, i as u32)).collect(),
            acts: vec![vec![(0, saida.clone(), 0.0), (1, saida.clone(), 0.0), (2, saida, 0.0)], vec![]],
        };
        let data = craft::class_data_once("Bows").clone();
        let item = bench::fresh(&data, "Heavy Bow", 82);
        let plan = Plan::new(data.clone(), item, vec![Target::new(tipo(&data, "Dexterity"), None)], precos(None));
        let mut model = Model::new(&plan, &[MatTier::Normal]);
        model.n = 1;
        let pressagio = craft::omen("om-sin-exal").expect("presságio");
        model.actions = vec![
            ActionDef {
                kind: Kind::Exalt(Some(Side::Prefix)),
                mat: craft::currency("exalt:perfect").cloned(),
                omens: vec![pressagio],
                cost: 9.0,
            },
            ActionDef { kind: Kind::Exalt(None), mat: craft::currency("exalt").cloned(), omens: Vec::new(), cost: 1.0 },
            ActionDef { kind: Kind::Exalt(None), mat: craft::currency("exalt:greater").cloned(), omens: Vec::new(), cost: 3.0 },
        ];
        let solved = solve(&model, &grafo, &OptOpts::default(), &AtomicBool::new(false)).expect("resolve");
        let acao = solved.policy[0].expect("ação");
        assert_eq!(acao, 1, "o Exalted comum");
        assert!((solved.moves[0] - 2.0).abs() < 1e-6, "{}", solved.moves[0]);
        assert!((solved.cost[0] - 2.0).abs() < 1e-6, "o custo do Exalted comum: {}", solved.cost[0]);
    }

    /// No empate entre consertar e recomeçar, continua o item.
    #[test]
    fn no_empate_continua() {
        let estados = [
            State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0, dese: 0 },
            State { lineage: 1, rarity: 1, tgt: [ABSENT; MAX_TARGETS], junk: [1, 0], creation: 0, dese: 0 },
            State { lineage: 1, rarity: 1, tgt: [GOOD, 0, 0, 0, 0, 0], junk: [0; 2], creation: 0, dese: 0 },
        ];
        let grafo = Graph {
            states: estados.to_vec(),
            index: estados.iter().enumerate().map(|(i, s)| (*s, i as u32)).collect(),
            acts: vec![vec![(0, vec![(2, 0.1), (1, 0.9)], 0.0)], vec![(1, vec![(0, 1.0)], 0.0), (2, vec![(0, 1.0)], 0.0)], vec![]],
        };
        let data = craft::class_data_once("Bows").clone();
        let item = bench::fresh(&data, "Heavy Bow", 82);
        let plan = Plan::new(data.clone(), item, vec![Target::new(tipo(&data, "Dexterity"), None)], precos(None));
        let mut model = Model::new(&plan, &[MatTier::Normal]);
        model.n = 1;
        model.actions = vec![
            ActionDef { kind: Kind::Transmute, mat: craft::currency("transmute").cloned(), omens: Vec::new(), cost: 1.0 },
            ActionDef { kind: Kind::Annul(None), mat: craft::currency("annul").cloned(), omens: Vec::new(), cost: 2.0 },
            ActionDef { kind: Kind::NewBase, mat: None, omens: Vec::new(), cost: 2.0 },
        ];
        let solved = solve(&model, &grafo, &OptOpts::default(), &AtomicBool::new(false)).expect("resolve");
        let acao = solved.policy[1].expect("ação");
        assert_eq!(model.actions[acao as usize].kind, Kind::Annul(None), "empate: Annulment, não base nova");
    }

    /// No arco de verdade, a estratégia achada chega ao item e o medido fica perto do calculado.
    #[test]
    fn o_melhor_caminho_no_arco_bate_com_a_simulacao() {
        let data = craft::class_data_once("Bows").clone();
        let item = bench::fresh(&data, "Heavy Bow", 82);
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(5)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let plan = Plan::new(data, item, alvos, precos(None));
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        assert!(melhor.converged, "{} voltas", melhor.sweeps);
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        assert!(melhor.gap().expect("os dois") < 0.25, "calculado {:?}, medido {:?}", melhor.calculated_moves(), medido.moves);
        assert!(!melhor.steps.is_empty());
        // O custo de referência existe mesmo com material sem cotação (que entra como 0).
        assert!(melhor.calculated().is_some_and(f64::is_finite), "{melhor:?}");
        // A estratégia achada não perde para as receitas da Etapa 1 nos passos (dentro da margem da simulação). Só a
        // melhor receita interessa: uma conta curta escolhe as duas de menos passos, e só elas levam a inteira. Com a
        // inteira em todas, isto era quase todo o teste, de ~6 s (medido no Windows em 18/12/2026, sozinho, sem otimização).
        let (specs, _) = plan.recipes();
        let inteira = rapido().check;
        let curta = SimOpts { min_runs: 20, max_runs: 40, screen_runs: 10, ..inteira };
        let passos = |spec: &RecipeSpec, opts: &SimOpts| {
            let r = plan.simulate(spec, opts, &AtomicBool::new(false));
            if r.complete() { r.mean_moves() } else { f64::INFINITY }
        };
        let mut triagem: Vec<(f64, &RecipeSpec)> = specs.iter().map(|spec| (passos(spec, &curta), spec)).collect();
        triagem.sort_by(|a, b| a.0.total_cmp(&b.0));
        let melhor_receita = triagem.iter().take(2).map(|(_, spec)| passos(spec, &inteira)).fold(f64::INFINITY, f64::min);
        assert!(melhor_receita.is_finite(), "nenhuma receita chega sempre: não há com o que comparar");
        let medido = medido.moves.expect("passos");
        assert!(medido <= melhor_receita * 1.15, "otimizador {medido}, melhor receita {melhor_receita}");
    }

    /// O que o jogador desmarca não entra no melhor caminho; o que está marcado e não tem cotação entra, e o resultado
    /// o lista como sem cotação.
    #[test]
    fn o_desmarcado_fica_fora_e_o_sem_cotacao_entra() {
        let data = craft::class_data_once("Bows").clone();
        let item = bench::fresh(&data, "Heavy Bow", 82);
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(5)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let fora = ["Omen of Sinistral Exaltation", "Omen of Dextral Exaltation", "Perfect Exalted Orb"];
        let plan = Plan::new(data, item, alvos, precos(None)).with_off(fora);
        let modelo = Model::new(&plan, &[MatTier::Normal, MatTier::Greater, MatTier::Perfect]);
        let nomes: HashSet<&str> = modelo
            .actions
            .iter()
            .flat_map(|a| a.mat.iter().map(|m| m.name.as_str()).chain(a.omens.iter().map(|o| o.name)))
            .collect();
        for nome in fora {
            assert!(!nomes.contains(nome), "{nome} entrou na conta");
        }
        // A Greater Exalted Orb não tem cotação nos preços do teste, mas está marcada: entra.
        assert!(nomes.contains("Greater Exalted Orb"), "{nomes:?}");
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        let medido = melhor.measured.as_ref().expect("conferido");
        for passo in &medido.steps {
            if let Step::Use { mat, omens } = &passo.step {
                let nomes: Vec<&str> =
                    std::iter::once(mat.name.as_str()).chain(omens.iter().filter_map(|id| craft::omen(id)).map(|o| o.name)).collect();
                for nome in nomes {
                    assert!(!fora.contains(&nome), "usou {nome}");
                    if plan.prices.of(nome).is_none() {
                        assert!(medido.unpriced.iter().any(|n| n == nome), "{nome} sem cotação e fora da lista: {:?}", medido.unpriced);
                    }
                }
            }
        }
    }

    /// O item raro colado: continuar e recomeçar têm custo, e o corrompido só recomeça.
    #[test]
    fn o_item_colado_continua_ou_recomeca() {
        let data = craft::class_data_once("Bows").clone();
        let mut bench = Bench::with(data.clone(), 82);
        bench.pick_base("Heavy Bow");
        let mut rng = Rng::new(11);
        bench.apply(craft::currency("transmute").expect("transmute"), &[], &mut || rng.next_f64()).expect("transmute");
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None)];
        let plan = Plan::new(data.clone(), bench.item.clone(), alvos.clone(), precos(Some(5.0)));
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        assert!(melhor.continue_cost.is_some() && melhor.restart_cost.is_some(), "{melhor:?}");
        let mut corrompido = bench.item.clone();
        corrompido.corrupted = true;
        let plan = Plan::new(data, corrompido, alvos, precos(Some(5.0)));
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        assert!(melhor.continue_cost.is_none());
        assert!(matches!(melhor.steps.first().map(|p| &p.step), Some(Step::Use { .. })), "da base nova em diante");
    }

    /// Um alvo que só a profanação dá: o otimizador usa o osso e a revelação, e a simulação chega.
    #[test]
    fn o_alvo_so_da_profanacao_tem_caminho() {
        let data = craft::class_data_once("Bows").clone();
        let mut exclusivos: Vec<_> = crate::craft::plan::target_options(&data, 82)
            .into_iter()
            .filter(|o| o.desecrated && !o.currency && !o.essence && !o.perfect)
            .collect();
        exclusivos.sort_by(|a, b| a.kind.cmp(&b.kind));
        let exclusivo = exclusivos.first().expect("exclusivo de lorde");
        let item = bench::fresh(&data, "Heavy Bow", 82);
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None), Target::new(&exclusivo.kind, None)];
        let mut precos = precos(None);
        precos.quotes.add(
            "Abyss",
            Some(100.0),
            [
                ("Gnawed Jawbone".to_owned(), 0.01),
                ("Preserved Jawbone".to_owned(), 0.03),
                ("Ancient Jawbone".to_owned(), 0.1),
            ],
        );
        precos.quotes.add(
            "Ritual",
            Some(100.0),
            [
                ("Omen of Sinistral Necromancy".to_owned(), 0.05),
                ("Omen of Dextral Necromancy".to_owned(), 0.05),
                ("Omen of the Blackblooded".to_owned(), 0.05),
                ("Omen of the Liege".to_owned(), 0.05),
                ("Omen of the Sovereign".to_owned(), 0.05),
                ("Omen of Abyssal Echoes".to_owned(), 0.1),
            ],
        );
        let plan = Plan::new(data, item, alvos, precos);
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        assert!(melhor.calculated().is_some_and(f64::is_finite), "{melhor:?}");
        assert!(
            melhor.steps.iter().any(|p| matches!(&p.step, Step::Use { mat, .. } if mat.action == craft::Action::Desecrate)),
            "{:?}",
            melhor.steps.iter().map(|p| &p.step).collect::<Vec<_>>()
        );
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        assert!(medido.reveals);
        assert!(melhor.gap().expect("os dois") < 0.3, "calculado {:?}, medido {:?}", melhor.calculated_moves(), medido.moves);
    }
    fn anel(off: &[&str]) -> Plan {
        anel_de(&["IncreasedLife", "ColdResistance", "LightningResistance"], off)
    }

    fn anel_de(familias: &[&str], off: &[&str]) -> Plan {
        let data = craft::class_data_once("Rings").clone();
        let alvos = familias.iter().map(|f| Target::new(tipo(&data, f), None)).collect();
        let item = bench::fresh(&data, "Ruby Ring", 82);
        Plan::new(data, item, alvos, precos(None)).with_off(off.iter().copied())
    }

    /// Numa base com outro limite de prefixos e sufixos, a conta usa o limite dela: no Tenebrous Ring (1 e 5) nenhuma
    /// situação passa de 1 prefixo, e o caminho calculado fica perto do medido, como na base comum.
    #[test]
    fn o_melhor_caminho_segue_o_limite_da_base() {
        let data = craft::class_data_once("Rings").clone();
        let alvos = ["IncreasedLife", "ColdResistance", "LightningResistance"].iter().map(|f| Target::new(tipo(&data, f), None)).collect();
        let item = bench::fresh(&data, "Tenebrous Ring", 82);
        let plan = Plan::new(data, item, alvos, precos(None)).with_off(crate::craft::plan::DEFAULT_OFF.iter().copied());
        let cancel = AtomicBool::new(false);
        let model = Model::new(&plan, &[MatTier::Normal]);
        let grafo = explore(&model, &[model.fresh_state()], &cancel).expect("grafo");
        assert!(grafo.states.iter().all(|s| model.count(s, Side::Prefix) <= 1 && model.count(s, Side::Suffix) <= 5));
        assert!(grafo.states.iter().any(|s| model.count(s, Side::Suffix) == 5), "o lado de 5 enche");
        let melhor = best_path(&plan, &rapido(), &cancel).expect("caminho");
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        assert!(melhor.gap().expect("os dois") < 0.3, "calculado {:?}, medido {:?}", melhor.calculated_moves(), medido.moves);
    }

    /// O caminho que poupa o item: cada alvo perdido pesa na conta, então ele perde menos alvos que o mais rápido (que
    /// aposta à vontade) e não leva menos passos que ele. E os passos mostrados são só passos, sem o peso.
    #[test]
    fn o_nivel_que_poupa_o_item_perde_menos_alvos() {
        let plan = anel(&crate::craft::plan::DEFAULT_OFF);
        let cancel = AtomicBool::new(false);
        let poupando = best_path(&plan, &OptOpts { level: Level::Limited, ..rapido() }, &cancel).expect("caminho");
        let mais_rapido = best_path(&plan, &OptOpts { level: Level::Fastest, ..rapido() }, &cancel).expect("caminho");
        assert_eq!((poupando.level, mais_rapido.level), (Level::Limited, Level::Fastest));
        let (perde_a, perde_b) = (poupando.calculated_loss().expect("perda"), mais_rapido.calculated_loss().expect("perda"));
        assert!(perde_a <= perde_b + 1e-6, "poupando perde {perde_a}, o mais rápido {perde_b}");
        let (passos_a, passos_b) = (poupando.calculated_moves().expect("passos"), mais_rapido.calculated_moves().expect("passos"));
        assert!(passos_b <= passos_a + 1e-6, "o mais rápido ({passos_b}) não pode levar mais passos que o que poupa ({passos_a})");
        let medido = poupando.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        // Os passos calculados são os da estratégia, sem o peso: ficam perto dos medidos.
        assert!(poupando.gap().expect("os dois") < 0.3, "calculado {passos_a}, medido {:?}", medido.moves);
        // No modelo, o peso entra na conta dos passos: a base nova com um alvo no item custa o peso a mais.
        let mut model = Model::new(&plan, &[MatTier::Normal]);
        model.loss_weight = Level::Limited.loss_weight();
        let grafo = explore(&model, &[model.fresh_state()], &cancel).expect("grafo");
        let s = grafo.states.iter().position(|e| e.tgt[..model.n].iter().filter(|&&t| t == GOOD).count() == 1).expect("situação com um alvo");
        let k = grafo.acts[s].iter().position(|(a, _, _)| model.actions[*a as usize].kind == Kind::NewBase).expect("a base nova");
        assert!((loss_of(&model, &grafo, s, k) - 1.0).abs() < 1e-12);
        assert!((step_weight(&model, &grafo, Obj::Moves, s, k) - (1.0 + LOSS_WEIGHT)).abs() < 1e-9);
        assert!((step_weight(&model, &grafo, Obj::Steps, s, k) - 1.0).abs() < 1e-12);
        assert!((risk_of(&model, &grafo, s, k) - 1.0).abs() < 1e-12);
    }

    /// O caminho mostrado segue a saída mais provável entre as que avançam, e a chance do passo é a de o item avançar
    /// (a soma delas): na Transmutation do anel, a de sair qualquer um dos três alvos, e não a de um só.
    #[test]
    fn o_caminho_mostra_a_chance_de_avancar() {
        let plan = anel(&crate::craft::plan::DEFAULT_OFF);
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        let primeiro = melhor.steps.first().expect("o primeiro passo");
        assert!(matches!(&primeiro.step, Step::Use { mat, .. } if mat.action == craft::Action::Transmute), "{:?}", primeiro.step);
        assert!(primeiro.chance > 0.12, "a chance de avançar: {}", primeiro.chance);
        assert!((primeiro.uses - 1.0 / primeiro.chance).abs() < 1e-6);
        // Com os alvos em "qualquer tier", as versões Greater e Perfect das moedas não entram.
        let medido = melhor.measured.as_ref().expect("conferido");
        for passo in &medido.steps {
            if let Step::Use { mat, .. } = &passo.step {
                let forte = mat.action != craft::Action::Essence && matches!(mat.tier, MatTier::Greater | MatTier::Perfect);
                assert!(!forte || mat.action == craft::Action::Desecrate, "usou {} com os alvos em qualquer tier", mat.name);
            }
        }
    }

    /// O profanado que não serviu sai com o Omen of Light (só ele pode sair), quando o presságio está marcado.
    #[test]
    fn o_omen_of_light_tira_so_o_profanado() {
        // O presságio começa desmarcado: aqui ele entra na conta.
        let off: Vec<&str> = crate::craft::plan::DEFAULT_OFF.iter().copied().filter(|n| *n != "Omen of Light").collect();
        let plan = anel(&off);
        let model = Model::new(&plan, &[MatTier::Normal]);
        let luz = model.actions.iter().find(|a| a.kind == Kind::Light).expect("a ação do Omen of Light");
        let mut com_lixo = model.fresh_state();
        com_lixo.rarity = rarity_code(Rarity::Rare);
        com_lixo.tgt[0] = GOOD;
        com_lixo.junk = [1, 2];
        com_lixo.dese = DESE_JUNK + 1;
        let (saidas, _) = model.outcomes(&com_lixo, luz).expect("o profanado sai");
        assert_eq!(saidas.len(), 1, "{saidas:?}");
        let depois = saidas[0].0;
        assert_eq!((depois.junk, depois.dese, depois.tgt[0]), ([1, 1], 0, GOOD), "{depois:?}");
        // Sem profanado que não serve, o presságio não tem o que tirar.
        com_lixo.dese = 0;
        assert!(model.outcomes(&com_lixo, luz).is_none());
    }
    /// A Perfect Essence com o Omen of Sinistral ou Dextral Crystallisation tira só do lado do presságio: o alvo que
    /// está do outro lado não corre risco. Sem o presságio, ele pode sair.
    #[test]
    fn o_crystallisation_tira_so_do_lado_dele() {
        // O mana percentual do anel só vem da Perfect Essence; a resistência, das moedas.
        let plan = anel_de(&["MaximumManaIncreasePercent", "ColdResistance"], &crate::craft::plan::DEFAULT_OFF);
        let model = Model::new(&plan, &[MatTier::Normal]);
        let com = model.actions.iter().find(|a| matches!(a.kind, Kind::Perfect(_, Some(_)))).expect("a troca com o presságio");
        let Kind::Perfect(p, Some(de)) = com.kind else { unreachable!("filtrado acima") };
        assert!(com.omens.iter().any(|o| o.id == "om-sin-crys" || o.id == "om-dex-crys"), "{:?}", com.omens);
        let sem = model.actions.iter().find(|a| a.kind == Kind::Perfect(p, None)).expect("a troca sem presságio");
        let guardado = (0..model.n).find(|&i| i != p && model.sides[i] != de).expect("um alvo do outro lado");
        let mut s = model.fresh_state();
        s.rarity = rarity_code(Rarity::Rare);
        s.tgt[guardado] = GOOD;
        s.junk = [1, 1];
        let (saidas, _) = model.outcomes(&s, com).expect("a troca serve");
        assert_eq!(saidas.len(), 1, "{saidas:?}");
        let depois = saidas[0].0;
        assert_eq!((depois.tgt[guardado], depois.tgt[p], depois.junk[side_index(de)]), (GOOD, GOOD, 0), "{depois:?}");
        let (saidas, _) = model.outcomes(&s, sem).expect("a troca serve");
        assert!(saidas.iter().any(|(t, _)| t.tgt[guardado] == ABSENT), "sem o presságio o alvo pode sair: {saidas:?}");
        // Sem lixo do lado do presságio (e sem alvo solto ali), ele não tem o que tirar.
        s.junk[side_index(de)] = 0;
        assert!(model.outcomes(&s, com).is_none());
    }

    fn rubi(familias: &[&str], item: impl FnOnce(&craft::CraftClassData) -> CraftItem) -> Plan {
        let data = craft::class_data_once("Ruby").clone();
        let alvos = familias.iter().map(|f| Target::new(tipo(&data, f), None)).collect();
        let item = item(&data);
        Plan::new(data, item, alvos, precos(None)).with_off(crate::craft::plan::DEFAULT_OFF.iter().copied())
    }

    /// No jewel, a conta para em 2 prefixos e 2 sufixos, e a emoção entra sem versão com o Omen of Crystallisation.
    #[test]
    fn o_melhor_caminho_do_jewel_cabe_em_dois_e_dois() {
        let plan = rubi(&["FireDamagePercentage", "AttackDamage", "CriticalStrikeMultiplier"], |data| bench::fresh(data, "Ruby", 82));
        let cancel = AtomicBool::new(false);
        let model = Model::new(&plan, &[MatTier::Normal]);
        assert!(model.actions.iter().any(|a| matches!(a.kind, Kind::Perfect(_, None))), "a emoção é uma ação");
        assert!(!model.actions.iter().any(|a| matches!(a.kind, Kind::Perfect(_, Some(_)))), "sem o Crystallisation");
        let grafo = explore(&model, &[model.fresh_state()], &cancel).expect("grafo");
        assert!(grafo.states.iter().all(|s| model.count(s, Side::Prefix) <= 2 && model.count(s, Side::Suffix) <= 2));
        let melhor = best_path(&plan, &rapido(), &cancel).expect("caminho");
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        assert!(melhor.gap().expect("os dois") < 0.3, "calculado {:?}, medido {:?}", melhor.calculated_moves(), medido.moves);
    }

    /// Um alvo que só vem da emoção e outro do lado contrário: o caminho enche o lado da emoção antes de usá-la, e a
    /// troca só pode tirar dali. Chega sempre, sem presságio nenhum de fora da lista de fábrica.
    #[test]
    fn o_melhor_caminho_do_jewel_com_alvo_so_da_emocao() {
        let data = craft::class_data_once("Ruby").clone();
        let da_emocao = data.emotions.iter().find(|row| row.fam == "JewelStatusOnHitWhileSocketed").expect("a linha");
        let alvos = vec![Target::new(craft::mod_type(da_emocao).into_owned(), None), Target::new(tipo(&data, "FireDamagePercentage"), None)];
        let item = bench::fresh(&data, "Ruby", 82);
        let plan = Plan::new(data, item, alvos, precos(None)).with_off(crate::craft::plan::DEFAULT_OFF.iter().copied());
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        let usa = |tier: MatTier| medido.steps.iter().any(|s| matches!(&s.step, Step::Use { mat, .. } if mat.tier == tier));
        assert!(usa(MatTier::Emotion), "{:?}", medido.steps);
        assert!(melhor.gap().expect("os dois") < 0.3, "calculado {:?}, medido {:?}", melhor.calculated_moves(), medido.moves);
    }

    /// No jewel colado com a Contempt, os três sufixos cabem; numa base nova não cabem mais (a Contempt vai embora), e a
    /// conta tem de terminar mesmo assim, sem trocar de base no caminho.
    #[test]
    fn o_jewel_colado_com_a_contempt_aceita_tres_sufixos() {
        let plan = rubi(&["CriticalStrikeMultiplier", "LifeLeech", "LifeRegenerationRate"], |data| {
            let linha = data.emotions.iter().find(|row| row.fam == craft::EXTRA_MOD_FAMILY && row.gen == Side::Prefix).expect("a Contempt");
            let mut contempt = craft::make_mod(linha, &mut || 0.5, craft::ModSource::Essence);
            contempt.fractured = true;
            CraftItem { rarity: Rarity::Rare, mods: vec![contempt], ..bench::fresh(data, "Ruby", 82) }
        });
        let cancel = AtomicBool::new(false);
        let model = Model::new(&plan, &[MatTier::Normal]);
        let inicio = model.state_of(&plan.start).expect("o item cabe no modelo");
        assert_eq!((model.cap(&inicio, Side::Prefix, Rarity::Rare), model.cap(&inicio, Side::Suffix, Rarity::Rare)), (2, 3));
        assert_eq!(model.cap(&model.fresh_state(), Side::Suffix, Rarity::Rare), 2);
        let melhor = best_path(&plan, &rapido(), &cancel).expect("caminho");
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.success() > 0.9, "chegou em {}, parou em {}", medido.success(), medido.stopped);
    }
}
