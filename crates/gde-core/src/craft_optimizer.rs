//! O planejador de Craft, Etapa 2: o app acha a estratégia sozinho (docs/ESTUDO_PLANEJADOR_CRAFT.md, seção 4).
//!
//! É um **caminho mais curto estocástico**: chegar ao item pronto com o menor custo médio, quando cada ação tem resultado
//! sorteado. A situação do item é simplificada ([`State`]): a raridade, cada alvo ausente, bom ou fraco (o fraco ocupa a
//! família e é pior que lixo), quantos modificadores indesejados há de cada lado (sem dizer quais), qual alvo é o
//! modificador de criação e, quando o item colado tem fraturados, se o item ainda é o colado (com eles) ou uma base nova.
//!
//! As chances saem dos pesos da pool, pelas regras do [`craft::eligible_rows`]: a pool de cada lado é a da classe menos
//! as famílias dos alvos presentes, e o lixo entra pela média das famílias que não são alvo. É uma aproximação; por isso
//! a estratégia achada roda depois na simulação da Etapa 1 ([`Plan::measure`]), e o custo mostrado é o medido.
//!
//! A conta é a equação de Bellman, resolvida por iteração de valor (Gauss-Seidel, da situação mais perto do item pronto
//! para a mais longe), sobre as situações alcançáveis a partir do item colado e da base nova. Base nova só ganha quando
//! sai estritamente mais barata: no empate, o item continua.

use std::cell::Cell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::craft::{self, CraftItem, MatTier, Material, ModSource, Omen, PoolOpts, Rarity, Side};
use crate::craft_plan::{Next, Plan, Policy, RecipeId, RecipePolicy, RecipeResult, RecipeSpec, SimOpts, Step};

/// Quantos alvos o otimizador aceita.
pub const MAX_TARGETS: usize = 6;
/// Acima disto a conta fica pesada demais para a tela: o otimizador tenta só com as moedas normais e, se ainda passar,
/// desiste com o motivo.
const MAX_STATES: usize = 40_000;
/// O menor preço de uma ação: um ciclo de ações de graça deixaria a conta sem fim.
const MIN_COST: f64 = 1e-6;

const ABSENT: u8 = 0;
const GOOD: u8 = 1;
const WEAK: u8 = 2;
/// O modificador de criação não é um alvo (veio no item colado).
const CREATION_OTHER: u8 = u8::MAX;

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
    Annul(Option<Side>),
    Chaos(Option<Side>),
    Essence(usize),
    Perfect(usize),
    NewBase,
}

/// Uma ação com o material, os presságios e o preço.
#[derive(Debug, Clone)]
struct ActionDef {
    kind: Kind,
    mat: Option<Material>,
    omens: Vec<&'static Omen>,
    cost: f64,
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
    /// A situação que o passo busca (a melhor saída).
    pub after: Facts,
    /// A chance de chegar nela num uso.
    pub chance: f64,
    /// Usos em média até sair da situação de agora (o passo que pode dar em nada se repete).
    pub uses: f64,
    pub branches: Vec<Branch>,
}

/// O resultado do otimizador.
#[derive(Debug, Clone, PartialEq)]
pub struct BestPath {
    /// O custo calculado de continuar o item colado (quando ele continua; `None` = não dá).
    pub continue_cost: Option<f64>,
    /// O custo calculado de recomeçar numa base nova (com o preço dela).
    pub restart_cost: Option<f64>,
    /// O que a estratégia faz a partir do item colado.
    pub steps: Vec<PathStep>,
    /// O que ficou fora da conta por não ter cotação, pelo nome em inglês.
    pub excluded: Vec<String>,
    /// A estratégia rodada na simulação da Etapa 1.
    pub measured: Option<RecipeResult>,
    /// Quantas vezes a simulação caiu numa situação que a conta não previu (e seguiu a receita do Exalted).
    pub misses: u32,
    pub states: usize,
    pub sweeps: u32,
    pub converged: bool,
}

impl BestPath {
    /// O custo calculado de onde o item está (o menor de continuar e recomeçar).
    pub fn calculated(&self) -> Option<f64> {
        match (self.continue_cost, self.restart_cost) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Quanto o medido se afasta do calculado (0,15 = 15%).
    pub fn gap(&self) -> Option<f64> {
        let calculado = self.calculated()?;
        let medido = self.measured.as_ref()?.mean?;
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
    /// Nenhuma estratégia chega ao item com o que tem cotação.
    Unreachable,
    Cancelled,
}

impl OptError {
    pub const fn key(self) -> &'static str {
        match self {
            Self::TooManyTargets => "plan.best.tooManyTargets",
            Self::TooBig => "plan.best.tooBig",
            Self::Unreachable => "plan.best.unreachable",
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
}

impl Default for OptOpts {
    fn default() -> Self {
        Self { tolerance: 1e-5, max_sweeps: 50_000, budget: Duration::from_secs(8), check: SimOpts::default() }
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
    actions: Vec<ActionDef>,
}

impl<'p> Model<'p> {
    fn new(plan: &'p Plan, tiers: &[MatTier]) -> (Self, Vec<String>) {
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
        let (actions, excluded) = build_actions(plan, tiers);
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
            actions,
        };
        let niveis: HashSet<u32> = model.actions.iter().map(ActionDef::min_lvl).collect();
        for nivel in niveis {
            let pool = model.pool_at(nivel);
            model.pools.insert(nivel, pool);
        }
        (model, excluded)
    }

    /// Os pesos da pool num item raro vazio, com o nível mínimo da moeda.
    fn pool_at(&self, min_lvl: u32) -> Pool {
        let mut vazio = self.plan.fresh.clone();
        vazio.rarity = Rarity::Rare;
        let linhas = craft::eligible_rows(&vazio, &self.plan.data, PoolOpts { min_lvl, side: None, rarity: Some(Rarity::Rare) });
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
        State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0 }
    }

    /// A situação de um item de verdade. `None` quando ela não cabe no modelo (mais de 3 de lixo num lado, por exemplo).
    fn state_of(&self, item: &CraftItem) -> Option<State> {
        let colado = self.lineage && self.fixed_uids.iter().all(|uid| item.mods.iter().any(|m| m.uid == *uid));
        let mut estado = State {
            lineage: if colado { 0 } else { 1 },
            rarity: rarity_code(item.rarity),
            tgt: [ABSENT; MAX_TARGETS],
            junk: [0; 2],
            creation: 0,
        };
        for m in &item.mods {
            let alvo = self.plan.target_of(m);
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
        (estado.junk[0] <= 3 && estado.junk[1] <= 3).then_some(estado)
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

    /// Põe um modificador sorteado, só do lado `allowed` quando há um.
    fn add(&self, s: State, allowed: Option<Side>, min_lvl: u32) -> Vec<(State, f64)> {
        let Some(pool) = self.pools.get(&min_lvl) else { return Vec::new() };
        let maximo = craft::max_per_side(rarity_of(s.rarity));
        let mut saidas: Vec<(State, f64)> = Vec::new();
        for lado in [Side::Prefix, Side::Suffix] {
            if allowed.is_some_and(|so| so != lado) || self.count(&s, lado) >= maximo {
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
            if lixo > 0.0 && s.junk[l] < 3 {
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
                saidas.push((t, 1.0));
            }
            if s.junk[l] > 0 {
                let mut t = s;
                t.junk[l] -= 1;
                saidas.push((t, f64::from(s.junk[l])));
            }
        }
        normalize(saidas)
    }

    /// As saídas de uma ação, com as chances. `None` quando ela não serve (ou é igual a outra mais simples).
    fn outcomes(&self, s: &State, a: &ActionDef) -> Option<Vec<(State, f64)>> {
        let raridade = rarity_of(s.rarity);
        let lado_livre = |lado: Side| self.count(s, lado) < craft::max_per_side(raridade);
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
                for _ in 0..4 {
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
            Kind::Exalt(lado) if raridade == Rarity::Rare && self.total(s) < 6 => {
                // O presságio de lado só vale quando o outro lado também tem vaga (senão é o Exalted sozinho).
                if let Some(lado) = lado {
                    if !lado_livre(lado) || !lado_livre(lado.other()) {
                        return None;
                    }
                }
                self.add(*s, lado, a.min_lvl())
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
                let mut t = *s;
                t.rarity = rarity_code(Rarity::Rare);
                t.tgt[e] = GOOD;
                t.creation = 1 + e as u8;
                vec![(t, 1.0)]
            }
            Kind::Perfect(p) if raridade == Rarity::Rare && s.creation == 0 && s.tgt[p] == ABSENT => {
                let lado = self.sides[p];
                let de = (!lado_livre(lado)).then_some(lado);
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
            Kind::NewBase if *s != self.fresh_state() => vec![(self.fresh_state(), 1.0)],
            _ => return None,
        };
        (!saidas.is_empty()).then_some(saidas)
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

/// As ações com preço. O que não tem cotação fica de fora (e é listado): o otimizador acharia "de graça" e o
/// recomendaria sempre.
fn build_actions(plan: &Plan, tiers: &[MatTier]) -> (Vec<ActionDef>, Vec<String>) {
    let ilvl = plan.start.ilvl;
    let mut acoes = Vec::new();
    let mut fora: HashSet<String> = HashSet::new();
    let mut poe = |kind: Kind, mat: Material, omens: Vec<&'static Omen>, fora: &mut HashSet<String>| {
        let mut custo = plan.prices.of(&mat.name);
        if custo.is_none() {
            fora.insert(mat.name.clone());
        }
        for omen in &omens {
            let preco = plan.prices.of(omen.name);
            if preco.is_none() {
                fora.insert(omen.name.to_owned());
            }
            custo = custo.zip(preco).map(|(a, b)| a + b);
        }
        if let Some(custo) = custo {
            acoes.push(ActionDef { kind, mat: Some(mat), omens, cost: custo.max(MIN_COST) });
        }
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
            poe(Kind::Transmute, mat, Vec::new(), &mut fora);
        }
        if let Some(mat) = versao("augment") {
            poe(Kind::Augment, mat, Vec::new(), &mut fora);
        }
        if let Some(mat) = versao("regal") {
            poe(Kind::Regal, mat, Vec::new(), &mut fora);
        }
        if let Some(mat) = versao("exalt") {
            poe(Kind::Exalt(None), mat.clone(), Vec::new(), &mut fora);
            poe(Kind::Exalt(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-exal")], &mut fora);
            poe(Kind::Exalt(Some(Side::Suffix)), mat, vec![omen("om-dex-exal")], &mut fora);
        }
        if let Some(mat) = versao("chaos") {
            poe(Kind::Chaos(None), mat.clone(), Vec::new(), &mut fora);
            poe(Kind::Chaos(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-eras")], &mut fora);
            poe(Kind::Chaos(Some(Side::Suffix)), mat, vec![omen("om-dex-eras")], &mut fora);
        }
    }
    if let Some(mat) = craft::currency("alchemy") {
        poe(Kind::Alchemy, mat.clone(), Vec::new(), &mut fora);
    }
    if let Some(mat) = craft::currency("annul") {
        poe(Kind::Annul(None), mat.clone(), Vec::new(), &mut fora);
        poe(Kind::Annul(Some(Side::Prefix)), mat.clone(), vec![omen("om-sin-ann")], &mut fora);
        poe(Kind::Annul(Some(Side::Suffix)), mat.clone(), vec![omen("om-dex-ann")], &mut fora);
    }
    // A essência mais barata com cotação de cada alvo (a sem cotação fica de fora).
    let mais_barata = |lista: &[Material]| -> Option<Material> {
        lista
            .iter()
            .filter_map(|mat| plan.prices.of(&mat.name).map(|preco| (preco, mat)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, mat)| mat.clone())
    };
    for (i, fontes) in plan.sources.iter().enumerate() {
        match mais_barata(&fontes.essences) {
            Some(mat) => poe(Kind::Essence(i), mat, Vec::new(), &mut fora),
            None => fora.extend(fontes.essences.iter().map(|mat| mat.name.clone())),
        }
        match mais_barata(&fontes.perfect) {
            Some(mat) => poe(Kind::Perfect(i), mat, Vec::new(), &mut fora),
            None => fora.extend(fontes.perfect.iter().map(|mat| mat.name.clone())),
        }
    }
    acoes.push(ActionDef { kind: Kind::NewBase, mat: None, omens: Vec::new(), cost: plan.prices.base_price().max(MIN_COST) });
    // Fora da conta só o que não entrou por nenhuma versão.
    let dentro: HashSet<String> = acoes.iter().filter_map(|a| a.mat.as_ref().map(|m| m.name.clone())).collect();
    let mut fora: Vec<String> = fora.into_iter().filter(|nome| !dentro.contains(nome)).collect();
    fora.sort();
    (acoes, fora)
}

/// As saídas de uma ação: a situação (o índice) e a chance.
type Edges = Vec<(u32, f64)>;

/// O grafo das situações alcançáveis.
struct Graph {
    states: Vec<State>,
    index: HashMap<State, u32>,
    /// Por situação: as ações (o índice em `Model::actions` e as saídas).
    acts: Vec<Vec<(u16, Edges)>>,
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
            let Some(saidas) = model.outcomes(&s, def) else { continue };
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
            acoes.push((a as u16, arestas));
        }
        grafo.acts[si] = acoes;
    }
    Ok(grafo)
}

/// A conta resolvida: o custo de cada situação e a melhor ação.
struct Solved {
    value: Vec<f64>,
    policy: Vec<Option<u16>>,
    sweeps: u32,
    converged: bool,
}

fn solve(model: &Model<'_>, grafo: &Graph, opts: &OptOpts, cancel: &AtomicBool) -> Result<Solved, OptError> {
    let n = grafo.states.len();
    // Quem chega ao item pronto: busca de trás para frente a partir dos prontos.
    let mut de_volta: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (s, acoes) in grafo.acts.iter().enumerate() {
        for (_, arestas) in acoes {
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
    let chega = |s: u32| distancia[s as usize] != u32::MAX;
    // A ação com chance de cair onde não se chega ao item tem custo infinito: fica de fora.
    let vivas: Vec<Vec<usize>> = grafo
        .acts
        .iter()
        .map(|acoes| {
            (0..acoes.len()).filter(|&k| acoes[k].1.iter().all(|&(t, _)| chega(t))).collect()
        })
        .collect();
    let mut ordem: Vec<usize> = (0..n).filter(|&s| chega(s as u32) && !model.is_goal(&grafo.states[s])).collect();
    ordem.sort_by_key(|&s| distancia[s]);

    let mut valor: Vec<f64> = (0..n).map(|s| if chega(s as u32) { 0.0 } else { f64::INFINITY }).collect();
    let inicio = Instant::now();
    let mut voltas = 0;
    let mut convergiu = false;
    let mut anterior = valor.clone();
    let mut mudanca_anterior = f64::INFINITY;
    let mut desde_o_salto = 0u32;
    while voltas < opts.max_sweeps {
        if cancel.load(Ordering::Relaxed) {
            return Err(OptError::Cancelled);
        }
        voltas += 1;
        desde_o_salto += 1;
        anterior.copy_from_slice(&valor);
        let mut mudanca: f64 = 0.0;
        for &s in &ordem {
            let melhor = vivas[s]
                .iter()
                .map(|&k| q_value(model, grafo, &valor, s, k))
                .fold(f64::INFINITY, f64::min);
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
            convergiu = true;
            break;
        }
        // De tempos em tempos, soma a série de uma vez (extrapolação). Se passar do ponto, as voltas seguintes descem:
        // a iteração de valor converge de cima também.
        if desde_o_salto >= 25 && razao > 0.5 && razao < 1.0 {
            let fator = razao / (1.0 - razao);
            for &s in &ordem {
                let passo = valor[s] - anterior[s];
                if passo.is_finite() && valor[s].is_finite() {
                    valor[s] = (valor[s] + passo * fator).max(0.0);
                }
            }
            desde_o_salto = 0;
            mudanca_anterior = f64::INFINITY;
        }
        if inicio.elapsed() > opts.budget {
            break;
        }
    }
    // A política: a ação de menor custo; base nova só quando sai estritamente mais barata.
    let mut politica = vec![None; n];
    for &s in &ordem {
        let mut melhor: Option<(f64, u16)> = None;
        for &k in &vivas[s] {
            let q = q_value(model, grafo, &valor, s, k);
            let acao = grafo.acts[s][k].0;
            let nova_base = model.actions[acao as usize].kind == Kind::NewBase;
            let ganha = match melhor {
                None => q.is_finite(),
                Some((atual, a)) => {
                    let atual_nova_base = model.actions[a as usize].kind == Kind::NewBase;
                    let folga = 1e-9 * atual.abs().max(1.0);
                    if nova_base { q < atual - folga } else if atual_nova_base { q <= atual + folga } else { q < atual }
                }
            };
            if ganha {
                melhor = Some((q, acao));
            }
        }
        politica[s] = melhor.map(|(_, a)| a);
    }
    Ok(Solved { value: valor, policy: politica, sweeps: voltas, converged: convergiu })
}

/// O custo de fazer a ação `k` na situação `s`, com o laço de volta à mesma situação em conta fechada.
fn q_value(model: &Model<'_>, grafo: &Graph, valor: &[f64], s: usize, k: usize) -> f64 {
    let (acao, arestas) = &grafo.acts[s][k];
    let mut soma = model.actions[*acao as usize].cost;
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
    fallback: RecipePolicy<'p>,
    misses: Cell<u32>,
}

impl Policy for OptPolicy<'_, '_> {
    fn next(&self, item: &CraftItem) -> Next<'_> {
        if item.corrupted {
            return Next::NewBase;
        }
        let Some(estado) = self.model.state_of(item) else {
            self.misses.set(self.misses.get() + 1);
            return self.fallback.next(item);
        };
        if self.model.is_goal(&estado) {
            return Next::Done;
        }
        let acao = self.graph.index.get(&estado).and_then(|&s| self.solved.policy[s as usize]);
        let Some(acao) = acao else {
            self.misses.set(self.misses.get() + 1);
            return self.fallback.next(item);
        };
        let def = &self.model.actions[acao as usize];
        match &def.mat {
            Some(mat) => Next::Use(mat, def.omens.clone()),
            None => Next::NewBase,
        }
    }
}

/// Acha o melhor caminho, mostra o caminho principal e confere na simulação.
pub fn best_path(plan: &Plan, opts: &OptOpts, cancel: &AtomicBool) -> Result<BestPath, OptError> {
    if plan.targets.is_empty() || plan.targets.len() > MAX_TARGETS {
        return Err(OptError::TooManyTargets);
    }
    let completas = [MatTier::Normal, MatTier::Greater, MatTier::Perfect];
    let tentativa = |tiers: &[MatTier]| -> Result<(Model<'_>, Vec<String>, Graph), OptError> {
        let (model, fora) = Model::new(plan, tiers);
        let fresco = model.fresh_state();
        let mut inicios = vec![fresco];
        if !plan.start.corrupted {
            if let Some(estado) = model.state_of(&plan.start) {
                inicios.push(estado);
            }
        }
        let grafo = explore(&model, &inicios, cancel)?;
        Ok((model, fora, grafo))
    };
    let (model, excluded, grafo) = match tentativa(&completas) {
        Err(OptError::TooBig) => tentativa(&[MatTier::Normal])?,
        outro => outro?,
    };
    let solved = solve(&model, &grafo, opts, cancel)?;
    let fresco = grafo.index[&model.fresh_state()] as usize;
    let inicio = if plan.start.corrupted { None } else { model.state_of(&plan.start).and_then(|s| grafo.index.get(&s).copied()) };
    let finito = |v: f64| v.is_finite().then_some(v);
    let restart_cost = finito(solved.value[fresco]).map(|v| v + plan.prices.base_price());
    // O item colado já é a base nova (normal, sem fraturado): continuar e recomeçar são a mesma coisa sem a base.
    let continue_cost = match inicio {
        Some(s) if model.is_goal(&grafo.states[s as usize]) => Some(0.0),
        Some(s) => {
            // O valor de continuar é o da melhor ação que não seja base nova.
            let s = s as usize;
            grafo.acts[s]
                .iter()
                .enumerate()
                .filter(|(_, (a, _))| model.actions[*a as usize].kind != Kind::NewBase)
                .map(|(k, _)| q_value(&model, &grafo, &solved.value, s, k))
                .fold(None, |melhor: Option<f64>, q| if q.is_finite() { Some(melhor.map_or(q, |m| m.min(q))) } else { melhor })
        }
        None => None,
    };
    if continue_cost.is_none() && restart_cost.is_none() {
        return Err(OptError::Unreachable);
    }
    let steps = main_path(&model, &grafo, &solved, inicio.unwrap_or(fresco as u32) as usize);

    // A conferência: a estratégia roda no motor completo.
    let fallback = RecipePolicy::new(plan, RecipeId::Exalt, None, MatTier::Normal);
    let politica = OptPolicy { model: &model, graph: &grafo, solved: &solved, fallback, misses: Cell::new(0) };
    let spec = RecipeSpec { id: RecipeId::Best, restart: false, essence: None };
    let measured = (!cancel.load(Ordering::Relaxed)).then(|| plan.measure(&politica, &spec, MatTier::Normal, &opts.check, cancel));
    Ok(BestPath {
        continue_cost,
        restart_cost,
        steps,
        excluded,
        measured,
        misses: politica.misses.get(),
        states: grafo.states.len(),
        sweeps: solved.sweeps,
        converged: solved.converged,
    })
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
        let Some((_, arestas)) = grafo.acts[s].iter().find(|(a, _)| *a == acao) else { break };
        let fica: f64 = arestas.iter().filter(|(t, _)| *t as usize == s).map(|(_, p)| p).sum();
        let Some(&(melhor, chance)) = arestas
            .iter()
            .filter(|(t, _)| *t as usize != s)
            .min_by(|a, b| solved.value[a.0 as usize].total_cmp(&solved.value[b.0 as usize]))
        else {
            break;
        };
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
            chance: chance / (1.0 - fica).max(1e-12),
            uses: 1.0 / (1.0 - fica).max(1e-12),
            branches,
        });
        s = melhor as usize;
    }
    passos
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft_bench::{self, Bench, Rng};
    use crate::craft_plan::{PriceBook, Target};
    use crate::craft_prices::CraftPrices;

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
        craft::mod_type(data.mods.iter().find(|row| row.fam == fam && row.w > 0.0).expect("família")).into_owned()
    }

    fn rapido() -> OptOpts {
        OptOpts {
            check: SimOpts { min_runs: 80, max_runs: 300, rel_error: 0.04, budget: Duration::from_secs(30), ..SimOpts::default() },
            budget: Duration::from_secs(30),
            ..OptOpts::default()
        }
    }

    /// O exemplo da seção 3 do estudo, montado à mão: Transmutation a 1 com 10% de dar o alvo; senão Annulment a 2 ou
    /// base nova. Sem base barata, c = 28; com a base a 1, c = 19 e a estratégia troca o Annulment pela base nova.
    #[test]
    fn o_exemplo_do_papel_da_28_e_19() {
        for (base, esperado, nova_base) in [(100.0, 28.0, false), (1.0, 19.0, true)] {
            let n = 1;
            let estados = [
                State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0 },
                State { lineage: 1, rarity: 1, tgt: [ABSENT; MAX_TARGETS], junk: [1, 0], creation: 0 },
                State { lineage: 1, rarity: 1, tgt: [GOOD, 0, 0, 0, 0, 0], junk: [0; 2], creation: 0 },
            ];
            let grafo = Graph {
                states: estados.to_vec(),
                index: estados.iter().enumerate().map(|(i, s)| (*s, i as u32)).collect(),
                acts: vec![
                    vec![(0, vec![(2, 0.1), (1, 0.9)]), (2, vec![(0, 1.0)])],
                    vec![(1, vec![(0, 1.0)]), (2, vec![(0, 1.0)])],
                    vec![],
                ],
            };
            // As ações do modelo: 0 Transmutation (1), 1 Annulment (2), 2 base nova.
            let data = craft::class_data("Bows").expect("arco");
            let item = craft_bench::fresh(&data, "Heavy Bow", 82);
            let plan = Plan::new(data.clone(), item, vec![Target::new(tipo(&data, "Dexterity"), None)], precos(None));
            let (mut model, _) = Model::new(&plan, &[MatTier::Normal]);
            model.n = n;
            model.actions = vec![
                ActionDef { kind: Kind::Transmute, mat: craft::currency("transmute").cloned(), omens: Vec::new(), cost: 1.0 },
                ActionDef { kind: Kind::Annul(None), mat: craft::currency("annul").cloned(), omens: Vec::new(), cost: 2.0 },
                ActionDef { kind: Kind::NewBase, mat: None, omens: Vec::new(), cost: base },
            ];
            let solved = solve(&model, &grafo, &OptOpts::default(), &AtomicBool::new(false)).expect("resolve");
            assert!((solved.value[0] - esperado).abs() < 1e-3, "base {base}: {} em vez de {esperado}", solved.value[0]);
            assert!(solved.converged);
            let no_magico = solved.policy[1].expect("ação");
            assert_eq!(model.actions[no_magico as usize].kind == Kind::NewBase, nova_base, "base {base}");
        }
    }

    /// No empate entre consertar e recomeçar, continua o item.
    #[test]
    fn no_empate_continua() {
        let estados = [
            State { lineage: 1, rarity: 0, tgt: [ABSENT; MAX_TARGETS], junk: [0; 2], creation: 0 },
            State { lineage: 1, rarity: 1, tgt: [ABSENT; MAX_TARGETS], junk: [1, 0], creation: 0 },
            State { lineage: 1, rarity: 1, tgt: [GOOD, 0, 0, 0, 0, 0], junk: [0; 2], creation: 0 },
        ];
        let grafo = Graph {
            states: estados.to_vec(),
            index: estados.iter().enumerate().map(|(i, s)| (*s, i as u32)).collect(),
            acts: vec![vec![(0, vec![(2, 0.1), (1, 0.9)])], vec![(1, vec![(0, 1.0)]), (2, vec![(0, 1.0)])], vec![]],
        };
        let data = craft::class_data("Bows").expect("arco");
        let item = craft_bench::fresh(&data, "Heavy Bow", 82);
        let plan = Plan::new(data.clone(), item, vec![Target::new(tipo(&data, "Dexterity"), None)], precos(None));
        let (mut model, _) = Model::new(&plan, &[MatTier::Normal]);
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
        let data = craft::class_data("Bows").expect("arco");
        let item = craft_bench::fresh(&data, "Heavy Bow", 82);
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(5)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let plan = Plan::new(data, item, alvos, precos(None));
        let melhor = best_path(&plan, &rapido(), &AtomicBool::new(false)).expect("caminho");
        assert!(melhor.converged, "{} voltas", melhor.sweeps);
        let medido = melhor.measured.as_ref().expect("conferido");
        assert!(medido.complete(), "chegou em {}", medido.success());
        assert!(melhor.gap().expect("os dois") < 0.25, "calculado {:?}, medido {:?}", melhor.calculated(), medido.mean);
        assert!(!melhor.steps.is_empty());
        // Com as moedas Greater e Perfect sem cotação, elas ficam fora da conta, com o nome.
        assert!(melhor.excluded.iter().any(|nome| nome == "Perfect Exalted Orb"), "{:?}", melhor.excluded);
        // A estratégia achada não perde para as receitas da Etapa 1 (dentro da margem da simulação).
        let (specs, _) = plan.recipes();
        let receitas: Vec<f64> = specs
            .iter()
            .map(|spec| plan.simulate(spec, &rapido().check, &AtomicBool::new(false)))
            .filter(|r| r.unpriced.is_empty())
            .filter_map(|r| r.mean)
            .collect();
        let melhor_receita = receitas.iter().copied().fold(f64::INFINITY, f64::min);
        let medido = medido.mean.expect("custo");
        assert!(medido <= melhor_receita * 1.15, "otimizador {medido}, melhor receita {melhor_receita}");
    }

    /// O item raro colado: continuar e recomeçar têm custo, e o corrompido só recomeça.
    #[test]
    fn o_item_colado_continua_ou_recomeca() {
        let data = craft::class_data("Bows").expect("arco");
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
}
