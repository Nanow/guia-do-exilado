//! O planejador de Craft, Etapa 1: os alvos, a checagem do impossível, o catálogo de receitas e a simulação de cada uma
//! (docs/ESTUDO_PLANEJADOR_CRAFT.md, seção 4).
//!
//! O ponto de partida é sempre o item colado ([`crate::craft_paste`]). Cada receita é uma estratégia escrita aqui: olha o
//! item de agora e diz o próximo passo (uma moeda com os presságios, base nova, pronto ou "não dá"). A simulação roda a
//! receita do item colado até o item pronto muitas vezes, com as regras da bancada ([`craft::apply`]) e o gerador de
//! semente fixa ([`Rng`]), e soma o preço de cada passo com as cotações que a bancada já tem ([`CraftPrices`]): nenhuma
//! consulta nova.
//!
//! - O preço da base é opcional: vazio, a base não tem valor (entra como 0 e não vira "sem cotação"), e o resultado diz
//!   quantas bases cada receita gasta. Entre consertar e recomeçar empatados, a receita conserta.
//! - Material sem cotação entra como 0 **e** marca o resultado: a ordem das receitas põe as incompletas depois, e a tela
//!   deixa o jogador digitar o preço que falta ([`PriceBook::typed`]).
//! - As moedas que põem modificador (Transmutation, Augmentation, Regal, Exalted e Chaos) entram em três versões, a
//!   normal, a Greater e a Perfect, quando o nível do item deixa: fica a mais barata.
//!
//! Tudo puro, sem iced e sem disco: a tela roda cada receita fora da interface e só desenha.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::craft::{self, CraftClassData, CraftItem, CraftMod, CraftRow, MatTier, Material, ModSource, Omen, Rarity, Side, TierMap};
use crate::craft_bench::{self, Bench, Rng};
use crate::craft_odds;
use crate::craft_prices::CraftPrices;

// ─────────────────────────────── alvos ───────────────────────────────

/// Um modificador que o jogador quer: um tipo ([`craft::mod_type`]) com um tier mínimo.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    /// O tipo do modificador (`família|lado|texto sem números`).
    pub kind: String,
    /// O pior tier aceito (1 = o melhor). `None` = qualquer tier.
    pub min_tier: Option<u32>,
}

impl Target {
    pub fn new(kind: impl Into<String>, min_tier: Option<u32>) -> Self {
        Self { kind: kind.into(), min_tier }
    }

    /// O alvo de um modificador que o item já tem, no tier dele ou melhor.
    pub fn of_row(row: &CraftRow, tiers: &TierMap) -> Self {
        Self::new(craft::mod_type(row), Some(craft::tier_of(tiers, row)))
    }

    /// A família, que decide o que fica junto no item (um modificador por família).
    pub fn fam(&self) -> &str {
        self.kind.split('|').next().unwrap_or_default()
    }

    /// O lado, que vem dos dados.
    pub fn side(&self) -> Side {
        if self.kind.split('|').nth(1) == Some("2") { Side::Suffix } else { Side::Prefix }
    }

    /// A linha serve para este alvo: o mesmo tipo, no tier mínimo ou melhor.
    pub fn accepts(&self, row: &CraftRow, tiers: &TierMap) -> bool {
        craft::mod_type(row) == self.kind && self.min_tier.is_none_or(|tier| craft::tier_of(tiers, row) <= tier)
    }
}

/// De onde um alvo pode vir, no nível do item.
#[derive(Debug, Clone, Default)]
pub struct Sources {
    /// Sai das moedas (a pool comum).
    pub currency: bool,
    /// Essências (Lesser, normal e Greater) que garantem o alvo: levam o item mágico a raro.
    pub essences: Vec<Material>,
    /// Perfect Essences, essências corrompidas e Alloys que garantem o alvo: trocam um modificador do item raro.
    pub perfect: Vec<Material>,
    /// Só a profanação dá este tipo (um exclusivo de lorde). Os das moedas também saem da revelação.
    pub desecrated: bool,
}

impl Sources {
    pub fn of(target: &Target, data: &CraftClassData, ilvl: u32, tiers: &TierMap) -> Self {
        let serve = |row: &CraftRow| row.lvl <= ilvl && target.accepts(row, tiers);
        let currency = data.mods.iter().any(|row| row.w > 0.0 && serve(row));
        let (perfect, essences): (Vec<Material>, Vec<Material>) = craft::essence_materials(data)
            .into_iter()
            .chain(craft::alloy_materials(data))
            .filter(|mat| mat.row.as_ref().is_some_and(serve))
            .partition(removes);
        let desecrated = !currency && essences.is_empty() && perfect.is_empty() && data.desecrated.iter().any(serve);
        Self { currency, essences, perfect, desecrated }
    }

    /// Só vem de um modificador de criação (essência, Perfect Essence ou Alloy).
    pub fn creation_only(&self) -> bool {
        !self.currency && (!self.essences.is_empty() || !self.perfect.is_empty())
    }

    pub fn any(&self) -> bool {
        self.currency || !self.essences.is_empty() || !self.perfect.is_empty() || self.desecrated
    }
}

/// A essência tira um modificador em vez de subir a raridade (Perfect, corrompida, Alloy), como no [`craft::apply`].
fn removes(mat: &Material) -> bool {
    matches!(mat.tier, MatTier::Perfect | MatTier::Corrupted | MatTier::Alloy) || mat.row.as_ref().is_some_and(|row| row.removes)
}

/// Um tipo de modificador para a busca "Adicionar modificador".
#[derive(Debug, Clone, PartialEq)]
pub struct TargetOption {
    pub kind: String,
    pub side: Side,
    pub fam: String,
    /// A linha do melhor tier que o item alcança, para o texto.
    pub best: CraftRow,
    /// Os tiers que o item alcança, do melhor para o pior.
    pub tiers: Vec<u32>,
    pub currency: bool,
    pub essence: bool,
    pub perfect: bool,
    /// Sai dos exclusivos da profanação (os lordes).
    pub desecrated: bool,
}

/// Os tipos que o item pode ter no nível dele: os das moedas, os das essências e Alloys e os exclusivos da profanação.
pub fn target_options(data: &CraftClassData, ilvl: u32) -> Vec<TargetOption> {
    let tiers = craft::tier_map(data);
    let mut por_tipo: HashMap<String, TargetOption> = HashMap::new();
    let essencias = craft::essence_materials(data).into_iter().chain(craft::alloy_materials(data));
    let linhas = data
        .mods
        .iter()
        .filter(|row| row.w > 0.0)
        .map(|row| (row.clone(), 0u8))
        .chain(essencias.filter_map(|mat| {
            let tipo = if removes(&mat) { 2 } else { 1 };
            mat.row.map(|row| (row, tipo))
        }))
        .chain(data.desecrated.iter().map(|row| (row.clone(), 3u8)));
    for (row, fonte) in linhas {
        if row.lvl > ilvl {
            continue;
        }
        let tier = craft::tier_of(&tiers, &row);
        let kind = craft::mod_type(&row).into_owned();
        let opcao = por_tipo.entry(kind.clone()).or_insert_with(|| TargetOption {
            kind,
            side: row.gen,
            fam: row.fam.clone(),
            best: row.clone(),
            tiers: Vec::new(),
            currency: false,
            essence: false,
            perfect: false,
            desecrated: false,
        });
        match fonte {
            0 => opcao.currency = true,
            1 => opcao.essence = true,
            2 => opcao.perfect = true,
            _ => opcao.desecrated = true,
        }
        if !opcao.tiers.contains(&tier) {
            opcao.tiers.push(tier);
        }
        if tier < craft::tier_of(&tiers, &opcao.best) || (fonte == 0 && opcao.best.w == 0.0 && tier == craft::tier_of(&tiers, &opcao.best)) {
            opcao.best = row;
        }
    }
    let mut lista: Vec<TargetOption> = por_tipo.into_values().collect();
    for opcao in &mut lista {
        opcao.tiers.sort_unstable();
    }
    lista.sort_by(|a, b| (a.side == Side::Suffix, &a.best.en).cmp(&(b.side == Side::Suffix, &b.best.en)));
    lista
}

/// Um motivo de os alvos não darem um item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// A chave do dicionário com a mensagem.
    pub key: &'static str,
    /// O alvo com o problema (o índice na lista).
    pub target: usize,
    /// O outro alvo, quando o problema é entre dois.
    pub other: Option<usize>,
    /// O número da mensagem (`{n}`), quando ela tem um.
    pub n: Option<u32>,
}

/// A checagem do impossível, antes de simular (seção 4 do estudo). Vazio = dá para tentar.
pub fn check(data: &CraftClassData, ilvl: u32, targets: &[Target]) -> Vec<Problem> {
    let tiers = craft::tier_map(data);
    let mut problemas = Vec::new();
    let fontes: Vec<Sources> = targets.iter().map(|alvo| Sources::of(alvo, data, ilvl, &tiers)).collect();
    for (i, alvo) in targets.iter().enumerate() {
        if let Some(j) = targets[..i].iter().position(|outro| outro.fam() == alvo.fam() && outro.side() == alvo.side()) {
            problemas.push(Problem { key: "plan.check.sameFamily", target: i, other: Some(j), n: None });
            continue;
        }
        if fontes[i].any() {
            continue;
        }
        // Não sai neste nível: ou o tipo não existe até ele, ou o tier mínimo pede um nível maior.
        let todas = data.mods.iter().chain(&data.essences).chain(&data.alloys).chain(&data.desecrated);
        let mesmo_tipo: Vec<&CraftRow> = todas.filter(|row| craft::mod_type(row) == alvo.kind).collect();
        let no_tier = mesmo_tipo.iter().filter(|row| alvo.accepts(row, &tiers)).map(|row| row.lvl).min();
        match no_tier {
            Some(nivel) if mesmo_tipo.iter().any(|row| row.lvl <= ilvl) => {
                problemas.push(Problem { key: "plan.check.tierIlvl", target: i, other: None, n: Some(nivel) });
            }
            _ => problemas.push(Problem { key: "plan.check.notAtIlvl", target: i, other: None, n: None }),
        }
    }
    for lado in [Side::Prefix, Side::Suffix] {
        let do_lado: Vec<usize> = (0..targets.len()).filter(|&i| targets[i].side() == lado).collect();
        if do_lado.len() > 3 {
            problemas.push(Problem { key: "plan.check.sideFull", target: do_lado[3], other: None, n: Some(do_lado.len() as u32) });
        }
    }
    let criacao: Vec<usize> = (0..targets.len()).filter(|&i| fontes[i].creation_only()).collect();
    if let [primeiro, segundo, ..] = criacao[..] {
        problemas.push(Problem { key: "plan.check.twoCreation", target: segundo, other: Some(primeiro), n: None });
    }
    // Um profanado por item: dois alvos que só a profanação dá não cabem juntos.
    let profanacao: Vec<usize> = (0..targets.len()).filter(|&i| fontes[i].desecrated).collect();
    if let [primeiro, segundo, ..] = profanacao[..] {
        problemas.push(Problem { key: "plan.check.twoDesecrated", target: segundo, other: Some(primeiro), n: None });
    }
    problemas
}

// ─────────────────────────────── preços ───────────────────────────────

/// Os preços da conta: as cotações da bancada, o que o jogador digitou para o que não tem cotação e o preço da base.
#[derive(Debug, Clone, Default)]
pub struct PriceBook {
    pub quotes: CraftPrices,
    /// Pelo nome em inglês, em minúsculas, em Exalted.
    pub typed: HashMap<String, f64>,
    /// O preço de uma base nova, em Exalted. `None` = base sem valor (conta 0 e não vira "sem cotação").
    pub base: Option<f64>,
}

impl PriceBook {
    /// O preço em Exalted pelo nome em inglês: o digitado vale mais que a cotação.
    pub fn of(&self, name: &str) -> Option<f64> {
        self.typed.get(&name.to_lowercase()).copied().or_else(|| self.quotes.ex_of(name))
    }

    pub fn base_price(&self) -> f64 {
        self.base.unwrap_or(0.0).max(0.0)
    }
}

/// O que a conta procura: o caminho mais barato em média ou o de menos passos. Um passo é um uso de material (moeda,
/// essência, osso), uma base nova ou uma nova sorteada das opções da revelação. Em empate, decide o outro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Priority {
    #[default]
    Cost,
    Steps,
}

impl Priority {
    pub const ALL: [Self; 2] = [Self::Cost, Self::Steps];

    /// A chave do nome no dicionário.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Cost => "plan.priority.cost",
            Self::Steps => "plan.priority.steps",
        }
    }
}

/// Os limites de passos da chance de terminar ("em até 10, 20 e 50 passos").
pub const WITHIN: [u32; 3] = [10, 20, 50];

// ─────────────────────────────── receitas ───────────────────────────────

/// As receitas do catálogo. As três últimas ainda ficam fora da conta, com o motivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RecipeId {
    /// Exaltar o que falta: o item raro com parte dos alvos.
    Exalt,
    /// Mágico e Regal.
    Regal,
    /// Essência primeiro.
    Essence,
    /// Perfect Essence ou Alloy no fim.
    Perfect,
    /// Alchemy e Chaos.
    Chaos,
    Desecration,
    Fracture,
    Homogenising,
    /// O melhor caminho do otimizador (Etapa 2), medido como as receitas.
    Best,
}

impl RecipeId {
    /// A chave do nome da receita no dicionário.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Exalt => "plan.recipe.exalt",
            Self::Regal => "plan.recipe.regal",
            Self::Essence => "plan.recipe.essence",
            Self::Perfect => "plan.recipe.perfect",
            Self::Chaos => "plan.recipe.chaos",
            Self::Desecration => "plan.recipe.desecration",
            Self::Fracture => "plan.recipe.fracture",
            Self::Homogenising => "plan.recipe.homogenising",
            Self::Best => "plan.recipe.best",
        }
    }
}

/// Uma receita a simular.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeSpec {
    pub id: RecipeId,
    /// Começa de uma base nova (o item colado fica de lado).
    pub restart: bool,
    /// Essência primeiro e Perfect: o material e o alvo (índice) que ele garante.
    pub essence: Option<(Material, usize)>,
    /// O Exalted leva o Omen of Homogenising Exaltation quando ele aumenta a chance de sair um alvo que falta. Sempre na
    /// receita do Homogenising; nas de Essência, Perfect e Profanação, uma segunda versão da receita.
    pub homo: bool,
}

/// Uma receita fora da conta, com o motivo.
#[derive(Debug, Clone, PartialEq)]
pub struct OutOfScope {
    pub id: RecipeId,
    pub restart: bool,
    /// A chave do motivo no dicionário.
    pub reason: &'static str,
}

/// Quantas receitas de essência entram no máximo (uma por alvo com essência).
const MAX_ESSENCES: usize = 3;

// ─────────────────────────────── a conta ───────────────────────────────

/// Até onde a simulação vai.
#[derive(Debug, Clone, Copy)]
pub struct SimOpts {
    /// Rodadas mínimas antes de olhar o erro.
    pub min_runs: u32,
    pub max_runs: u32,
    /// Para quando o erro do custo médio fica abaixo disto (0,02 = 2%).
    pub rel_error: f64,
    /// Tempo máximo de uma receita (a tela roda uma por vez, fora da interface).
    pub budget: Duration,
    /// Rodadas de cada versão (normal, Greater, Perfect) na escolha da versão.
    pub screen_runs: u32,
    /// Passos de um craft antes de desistir (conta como não chegou). Com base sem valor, a estratégia boa pode gastar
    /// milhares de bases (cada uma é um passo).
    pub max_moves: u32,
    pub seed: u64,
    /// Linhas da medição (0 = os núcleos do processador menos um, até [`MAX_THREADS`]). O resultado não depende delas:
    /// cada craft tem a sua semente, e os crafts entram na conta em ordem.
    pub threads: usize,
}

/// O máximo de linhas da medição: mais que isso não encurta a conta o bastante para tomar o computador do jogador.
pub const MAX_THREADS: usize = 8;

/// Crafts de cada linha por lote da medição. Um lote roda inteiro antes de a conta olhar o erro: lote grande desperdiça
/// crafts depois da parada, lote pequeno deixa linhas paradas esperando a mais lenta.
const RUNS_PER_THREAD: u32 = 16;

impl SimOpts {
    /// Quantas linhas a medição usa.
    pub fn workers(&self) -> usize {
        if self.threads > 0 {
            return self.threads.min(MAX_THREADS);
        }
        // Um núcleo fica com a interface (e com o jogo).
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1)).clamp(1, MAX_THREADS)
    }
}

/// A semente do craft `i` da medição: a da medição misturada com o número dele (splitmix64). Assim cada craft sai
/// igual, seja qual for a linha que o pegou.
fn run_seed(seed: u64, i: u32) -> u64 {
    let mut z = seed.wrapping_add((u64::from(i) + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

impl Default for SimOpts {
    fn default() -> Self {
        Self {
            min_runs: 200,
            max_runs: 4_000,
            rel_error: 0.02,
            budget: Duration::from_secs(4),
            screen_runs: 120,
            max_moves: 50_000,
            seed: 0x5EED_C0FF_EE15_2026,
            threads: 0,
        }
    }
}

/// Um passo da receita, como a tela mostra.
#[expect(clippy::large_enum_variant, reason = "a tela mostra uns poucos passos; pôr o material atrás de um Box não ganha nada")]
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Use { mat: Material, omens: Vec<&'static str> },
    NewBase,
    /// Sortear de novo as opções da revelação, com o Omen of Abyssal Echoes (o id do presságio).
    Reroll(&'static str),
}

/// O id do presságio que sorteia de novo as opções da revelação.
pub const ECHOES: &str = "om-echoes";

/// A escolha na revelação do profanado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reveal {
    /// Fica com a opção (o índice).
    Pick(usize),
    /// Sorteia outras três, com o Omen of Abyssal Echoes (uma vez).
    Reroll,
}

/// Quanto um passo é usado por craft, em média.
#[derive(Debug, Clone, PartialEq)]
pub struct StepStat {
    pub step: Step,
    /// Usos por craft que chegou, em média.
    pub per_run: f64,
    /// Em que passo ele aparece pela primeira vez, em média (para a ordem na tela).
    pub first: f64,
    /// Preço de um uso, em Exalted (material e presságios). `None` se algo dele não tem cotação.
    pub price: Option<f64>,
}

/// O resultado de uma receita.
#[derive(Debug, Clone, PartialEq)]
pub struct RecipeResult {
    pub spec: RecipeSpec,
    /// A versão das moedas que ficou (normal, Greater ou Perfect).
    pub tier: MatTier,
    pub runs: u32,
    /// Quantos crafts chegaram ao item.
    pub finished: u32,
    /// Em Exalted, dos crafts que chegaram.
    pub mean: Option<f64>,
    pub median: Option<f64>,
    /// O "pior caso razoável": 9 em 10 crafts gastam até isto.
    pub p90: Option<f64>,
    /// Bases novas por craft, em média (a base sem valor também conta aqui).
    pub bases: f64,
    /// O erro do custo médio (0,02 = 2%).
    pub rel_error: f64,
    /// Os materiais sem cotação, pelo nome em inglês: o custo deles não entrou.
    pub unpriced: Vec<String>,
    pub steps: Vec<StepStat>,
    /// Passos por craft que chegou: a média, a mediana e o "9 em 10 terminam em até".
    pub moves: Option<f64>,
    pub moves_median: Option<f64>,
    pub moves_p90: Option<f64>,
    /// A chance de terminar em até [`WITHIN`] passos (de todos os crafts simulados).
    pub within: [f64; 3],
    /// Algum passo usa a profanação, cuja revelação é aproximada (os pesos dela não estão nos dados).
    pub reveals: bool,
}

impl RecipeResult {
    /// A parte dos crafts que chegou ao item.
    pub fn success(&self) -> f64 {
        if self.runs == 0 { 0.0 } else { f64::from(self.finished) / f64::from(self.runs) }
    }

    /// Chega sempre (no limite de passos da simulação).
    pub fn complete(&self) -> bool {
        self.success() >= 0.99
    }

    /// O número que a prioridade olha primeiro, e o do empate.
    pub fn score(&self, priority: Priority) -> (f64, f64) {
        let custo = self.mean.unwrap_or(f64::INFINITY);
        let passos = self.moves.unwrap_or(f64::INFINITY);
        match priority {
            Priority::Cost => (custo, passos),
            Priority::Steps => (passos, custo),
        }
    }
}

/// Põe as receitas na ordem da tela: as que chegam sempre, da melhor para a pior pela prioridade (a mais barata, ou a de
/// menos passos; no empate, decide o outro e depois a que gasta menos bases); no "Mais barato", as com material sem
/// cotação (o custo é um "pelo menos") vêm depois das cotadas; por fim as que nem sempre chegam.
pub fn rank(results: &mut [RecipeResult], priority: Priority) {
    results.sort_by(|a, b| {
        // Por passos, a falta de cotação não rebaixa: o número de passos não depende do preço (o Omen of Homogenising
        // Exaltation, por exemplo, não tinha cotação no poe.ninja em 08/12/2026, e as receitas com ele podem ser as de
        // menos passos).
        let chave = |r: &RecipeResult| (!r.complete(), priority == Priority::Cost && !r.unpriced.is_empty());
        let (a1, a2) = a.score(priority);
        let (b1, b2) = b.score(priority);
        chave(a).cmp(&chave(b)).then(a1.total_cmp(&b1)).then(a2.total_cmp(&b2)).then(a.bases.total_cmp(&b.bases))
    });
}

/// O que a receita manda fazer agora.
#[derive(Debug, Clone)]
pub enum Next<'p> {
    Use(&'p Material, Vec<&'static Omen>),
    NewBase,
    Done,
    Stuck,
}

/// Uma estratégia: o próximo passo para o item de agora. A medição a usa de várias linhas ao mesmo tempo.
pub trait Policy: Sync {
    fn next(&self, item: &CraftItem) -> Next<'_>;

    /// A revelação do profanado: a opção que fica, ou outras três (com o Omen of Abyssal Echoes, quando `can_reroll`).
    fn reveal(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal;
}

/// O planejador de um item colado com alvos e preços.
#[derive(Debug, Clone)]
pub struct Plan {
    pub data: CraftClassData,
    pub tiers: TierMap,
    pub targets: Vec<Target>,
    pub sources: Vec<Sources>,
    /// O item colado.
    pub start: CraftItem,
    /// A base nova: o mesmo item, normal e sem modificadores.
    pub fresh: CraftItem,
    pub prices: PriceBook,
    pub priority: Priority,
    /// A ordem dos alvos na revelação: o mais difícil pelas moedas primeiro (o só da profanação, de peso 0, antes de
    /// todos). As receitas e o otimizador escolhem a opção por ela.
    pub reveal_order: Vec<usize>,
    /// As etiquetas de cada alvo (as das linhas que servem), para o Omen of Homogenising Exaltation.
    pub target_tags: Vec<HashSet<String>>,
}

impl Plan {
    pub fn new(data: CraftClassData, start: CraftItem, targets: Vec<Target>, prices: PriceBook) -> Self {
        let tiers = craft::tier_map(&data);
        let sources = targets.iter().map(|alvo| Sources::of(alvo, &data, start.ilvl, &tiers)).collect();
        let fresh = craft_bench::fresh(&data, &start.base.name, start.ilvl);
        let peso = |alvo: &Target| -> f64 {
            data.mods.iter().filter(|row| row.lvl <= start.ilvl && alvo.accepts(row, &tiers)).map(|row| row.w).sum()
        };
        let mut reveal_order: Vec<usize> = (0..targets.len()).collect();
        reveal_order.sort_by(|&a, &b| peso(&targets[a]).total_cmp(&peso(&targets[b])).then(a.cmp(&b)));
        let target_tags = targets
            .iter()
            .map(|alvo| {
                data.mods
                    .iter()
                    .chain(&data.desecrated)
                    .filter(|row| alvo.accepts(row, &tiers))
                    .flat_map(|row| row.tags.iter().cloned())
                    .collect()
            })
            .collect();
        Self { data, tiers, targets, sources, start, fresh, prices, priority: Priority::Cost, reveal_order, target_tags }
    }

    /// O mesmo plano, com outra prioridade.
    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    /// A opção da revelação que serve a um alvo que falta no item, pela [`Plan::reveal_order`]. `None` = nenhuma serve.
    pub fn pick_reveal(&self, item: &CraftItem, options: &[&CraftRow]) -> Option<usize> {
        let feitos = self.look(item).done;
        self.reveal_order.iter().filter(|&&i| !feitos[i]).find_map(|&i| {
            options.iter().position(|row| {
                self.targets[i].fam() == row.fam && self.targets[i].side() == row.gen && self.targets[i].accepts(row, &self.tiers)
            })
        })
    }

    /// A escolha da revelação das receitas e do otimizador: o alvo que falta; sem ele, outras três quando dá; senão, a
    /// opção que não ocupa a família de um alvo (o tier fraco de um alvo é pior que lixo).
    pub fn reveal_choice(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal {
        if let Some(k) = self.pick_reveal(item, options) {
            return Reveal::Pick(k);
        }
        if can_reroll {
            return Reveal::Reroll;
        }
        let de_alvo = |row: &CraftRow| self.targets.iter().any(|alvo| alvo.fam() == row.fam && alvo.side() == row.gen);
        Reveal::Pick(options.iter().position(|row| !de_alvo(row)).unwrap_or(0))
    }

    /// O lorde do alvo só da profanação, quando todas as linhas que servem são dele e a classe aceita o presságio do
    /// lorde (arma e bijuteria, como no [`craft::apply`]).
    pub fn lord_of(&self, target: usize) -> Option<&str> {
        if !self.sources[target].desecrated || !["weapon", "jewellery"].contains(&self.data.group.as_str()) {
            return None;
        }
        let mut lordes = self
            .data
            .desecrated
            .iter()
            .filter(|row| row.lvl <= self.start.ilvl && self.targets[target].accepts(row, &self.tiers))
            .map(|row| row.lord.as_deref().unwrap_or(""));
        let primeiro = lordes.next().filter(|lorde| !lorde.is_empty())?;
        lordes.all(|lorde| lorde == primeiro).then_some(primeiro)
    }

    /// O alvo divide alguma etiqueta com o item (o Omen of Homogenising Exaltation pode trazê-lo).
    pub fn shares_tag(&self, item: &CraftItem, target: usize) -> bool {
        item.mods.iter().any(|m| m.row.tags.iter().any(|etiqueta| self.target_tags[target].contains(etiqueta)))
    }

    /// Cada alvo: já está no item colado (com o tier pedido)?
    pub fn done_on_start(&self) -> Vec<bool> {
        self.look(&self.start).done
    }

    /// O item colado já tem todos os alvos.
    pub fn already_done(&self) -> bool {
        self.done_on_start().iter().all(|&feito| feito)
    }

    /// As receitas a simular e as que ficam fora da conta, com o motivo.
    pub fn recipes(&self) -> (Vec<RecipeSpec>, Vec<OutOfScope>) {
        let mut dentro = Vec::new();
        let mut fora = Vec::new();
        let raridade = self.start.rarity;
        let corrompido = self.start.corrupted;
        let feitos = self.done_on_start();
        let variantes: &[bool] = if raridade == Rarity::Normal && !corrompido { &[false] } else { &[false, true] };
        let mut sai = |id, restart, reason| fora.push(OutOfScope { id, restart, reason });

        // As essências de cada alvo que falta, a mais barata primeiro (sem cotação no fim).
        let mais_barata = |lista: &[Material]| -> Option<Material> {
            lista
                .iter()
                .min_by(|a, b| {
                    let preco = |m: &Material| self.prices.of(&m.name).unwrap_or(f64::INFINITY);
                    preco(a).total_cmp(&preco(b))
                })
                .cloned()
        };
        let essencias: Vec<(Material, usize)> = (0..self.targets.len())
            .filter_map(|i| mais_barata(&self.sources[i].essences).map(|mat| (mat, i)))
            .take(MAX_ESSENCES)
            .collect();
        let perfeitas: Vec<(Material, usize)> = (0..self.targets.len())
            .filter_map(|i| mais_barata(&self.sources[i].perfect).map(|mat| (mat, i)))
            .take(MAX_ESSENCES)
            .collect();
        // O alvo do osso: o que só sai da profanação; senão, o que falta e é o mais difícil pelas moedas.
        let osso: Option<(Material, usize)> = self
            .reveal_order
            .iter()
            .copied()
            .find(|&i| self.sources[i].desecrated || (self.sources[i].currency && !feitos[i]))
            .and_then(|i| bone_for(self, i).map(|mat| (mat, i)));
        // O Homogenising só ajuda quando algum alvo divide etiqueta com outro.
        let dividem = (0..self.targets.len())
            .any(|i| (0..self.targets.len()).any(|j| i != j && !self.target_tags[i].is_disjoint(&self.target_tags[j])));
        // A versão com o Omen of Homogenising Exaltation das receitas de Essência, Perfect e Profanação: entra quando um
        // alvo que sai do Exalted divide etiqueta com o que pode estar no item antes dele (outro alvo, a essência posta
        // primeiro ou, continuando o item, o que já está nele). Na conta, o presságio só vai quando aumenta a chance.
        let homo_ajuda = |id: RecipeId, material: Option<&(Material, usize)>, restart: bool| -> bool {
            let garantido = material.map(|(_, i)| *i);
            let plantada = material.filter(|_| id == RecipeId::Essence).and_then(|(mat, _)| mat.row.as_ref());
            (0..self.targets.len())
                .filter(|&i| Some(i) != garantido && self.sources[i].currency && (restart || !feitos[i]))
                .any(|i| {
                    (0..self.targets.len()).any(|j| j != i && !self.target_tags[i].is_disjoint(&self.target_tags[j]))
                        || plantada.is_some_and(|row| row.tags.iter().any(|etiqueta| self.target_tags[i].contains(etiqueta)))
                        || (!restart && self.shares_tag(&self.start, i))
                })
        };

        for id in [
            RecipeId::Exalt,
            RecipeId::Regal,
            RecipeId::Essence,
            RecipeId::Perfect,
            RecipeId::Chaos,
            RecipeId::Desecration,
            RecipeId::Homogenising,
        ] {
            let materiais: Vec<Option<(Material, usize)>> = match id {
                RecipeId::Essence => essencias.iter().cloned().map(Some).collect(),
                RecipeId::Perfect => perfeitas.iter().cloned().map(Some).collect(),
                RecipeId::Desecration => osso.iter().cloned().map(Some).collect(),
                RecipeId::Homogenising if !dividem => Vec::new(),
                _ => vec![None],
            };
            if materiais.is_empty() {
                let motivo = match id {
                    RecipeId::Essence => "plan.out.noEssence",
                    RecipeId::Perfect => "plan.out.noPerfect",
                    RecipeId::Desecration => "plan.out.noBone",
                    _ => "plan.out.noSharedTag",
                };
                sai(id, false, motivo);
                continue;
            }
            for &restart in variantes {
                // Exaltar o que falta só continua um item raro: recomeçar é o Mágico e Regal.
                if id == RecipeId::Exalt && restart {
                    continue;
                }
                if !restart && corrompido {
                    sai(id, restart, "plan.out.corrupted");
                    continue;
                }
                if !restart {
                    let profanado = self.start.mods.iter().any(|m| m.src == ModSource::Desecrated && m.fractured);
                    let motivo = match id {
                        RecipeId::Exalt if raridade != Rarity::Rare => Some("plan.out.needRare"),
                        RecipeId::Regal | RecipeId::Essence if raridade == Rarity::Rare => Some("plan.out.notRare"),
                        RecipeId::Desecration if profanado => Some("plan.out.hasDesecrated"),
                        _ => None,
                    };
                    if let Some(motivo) = motivo {
                        sai(id, restart, motivo);
                        continue;
                    }
                }
                for material in &materiais {
                    let alvo_do_material = material.as_ref().map(|(_, i)| *i);
                    if id == RecipeId::Perfect && !restart {
                        let tem_criacao = self.start.mods.iter().any(|m| m.src == ModSource::Essence);
                        if tem_criacao && alvo_do_material.is_some_and(|i| !feitos[i]) {
                            sai(id, restart, "plan.out.hasCrafted");
                            continue;
                        }
                    }
                    // Todo alvo precisa de um jeito de sair nesta receita (ou já estar no item que ela continua).
                    let alcanca = (0..self.targets.len()).all(|i| {
                        self.sources[i].currency || alvo_do_material == Some(i) || (!restart && feitos[i])
                    });
                    if !alcanca {
                        sai(id, restart, "plan.out.cantReach");
                        continue;
                    }
                    dentro.push(RecipeSpec { id, restart, essence: material.clone(), homo: id == RecipeId::Homogenising });
                    let com_versao = matches!(id, RecipeId::Essence | RecipeId::Perfect | RecipeId::Desecration);
                    if com_versao && homo_ajuda(id, material.as_ref(), restart) {
                        dentro.push(RecipeSpec { id, restart, essence: material.clone(), homo: true });
                    }
                }
            }
        }
        // O Fracturing muda no patch 1.0: entra depois dele.
        sai(RecipeId::Fracture, false, "plan.out.fracture");
        (dentro, fora)
    }

    /// As versões das moedas que valem a pena testar neste nível de item.
    fn tiers_to_try(&self) -> Vec<MatTier> {
        let mut lista = vec![MatTier::Normal];
        for (tier, sufixo) in [(MatTier::Greater, "greater"), (MatTier::Perfect, "perfect")] {
            let alguma = ["transmute", "augment", "regal", "exalt", "chaos"]
                .iter()
                .filter_map(|id| craft::currency(&format!("{id}:{sufixo}")))
                .any(|mat| mat.min_lvl <= self.start.ilvl);
            if alguma {
                lista.push(tier);
            }
        }
        lista
    }

    /// Simula uma receita: escolhe a versão das moedas (normal, Greater, Perfect) com poucas rodadas e mede a melhor até
    /// o erro ficar abaixo do pedido, até o máximo de rodadas ou até o tempo acabar. `cancel` para no meio (devolve o
    /// que tiver).
    pub fn simulate(&self, spec: &RecipeSpec, opts: &SimOpts, cancel: &AtomicBool) -> RecipeResult {
        let inicio = Instant::now();
        let versoes = self.tiers_to_try();
        let mut melhor = MatTier::Normal;
        if versoes.len() > 1 {
            // A versão com material sem cotação perde para qualquer uma toda cotada: sem isso, a que não tem preço
            // sairia "de graça" e ganharia sempre.
            let chave = |r: &RecipeResult| (!r.unpriced.is_empty(), !r.complete(), r.score(self.priority).0);
            let mut melhor_chave = (true, true, f64::INFINITY);
            let corte = SimOpts { min_runs: opts.screen_runs, max_runs: opts.screen_runs, budget: opts.budget / 4, ..*opts };
            for &tier in &versoes {
                let policy = RecipePolicy::of_spec(self, spec, tier);
                let teste = self.measure(&policy, spec, tier, &corte, cancel);
                let nova = chave(&teste);
                let ganha = nova.0.cmp(&melhor_chave.0).then(nova.1.cmp(&melhor_chave.1)).then(nova.2.total_cmp(&melhor_chave.2));
                if ganha.is_lt() {
                    melhor = tier;
                    melhor_chave = nova;
                }
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
            }
        }
        let resto = opts.budget.saturating_sub(inicio.elapsed());
        let policy = RecipePolicy::of_spec(self, spec, melhor);
        self.measure(&policy, spec, melhor, &SimOpts { budget: resto, ..*opts }, cancel)
    }

    /// Roda uma estratégia qualquer e mede (a simulação da [`Plan::simulate`], sem a escolha da versão).
    ///
    /// Os crafts rodam em lotes, divididos entre as linhas ([`SimOpts::workers`]); cada craft tem a sua semente
    /// ([`run_seed`]) e entra na conta em ordem, com a parada olhando o erro depois de cada um, como numa linha só. Por
    /// isso o resultado é o mesmo com qualquer número de linhas (fora o tempo e o `cancel`, que cortam onde estiverem).
    pub fn measure(&self, policy: &dyn Policy, spec: &RecipeSpec, tier: MatTier, opts: &SimOpts, cancel: &AtomicBool) -> RecipeResult {
        let inicio = Instant::now();
        let linhas = opts.workers();
        // Cada linha anota os passos na sua lista; a conta junta pela chave, na ordem dos crafts.
        let mut locais: Vec<Tally> = (0..linhas).map(|_| Tally::default()).collect();
        // Roda os crafts `faixa` e devolve (craft, linha, resultado), em ordem. Para de pegar crafts novos com `cancel`
        // ou passado o tempo (o primeiro de todos roda sempre, fora o `cancel`).
        let lote = |faixa: std::ops::Range<u32>, locais: &mut [Tally]| -> Vec<(u32, usize, Run)> {
            let proximo = AtomicU32::new(faixa.start);
            let trabalho = |linha: usize, tally: &mut Tally| {
                let mut feitos = Vec::new();
                loop {
                    let i = proximo.fetch_add(1, Ordering::Relaxed);
                    if i >= faixa.end || cancel.load(Ordering::Relaxed) || (i > 0 && inicio.elapsed() > opts.budget) {
                        return feitos;
                    }
                    let mut rng = Rng::new(run_seed(opts.seed, i));
                    feitos.push((i, linha, self.run_once(policy, spec.restart, &mut rng, opts.max_moves, tally)));
                }
            };
            let mut feitos = match locais {
                [tally] => trabalho(0, tally),
                _ => std::thread::scope(|escopo| {
                    let trabalho = &trabalho;
                    let filas: Vec<_> =
                        locais.iter_mut().enumerate().map(|(linha, tally)| escopo.spawn(move || trabalho(linha, tally))).collect();
                    filas.into_iter().flat_map(|fila| fila.join().unwrap_or_else(|erro| std::panic::resume_unwind(erro))).collect()
                }),
            };
            feitos.sort_unstable_by_key(|&(i, ..)| i);
            feitos
        };
        let mut custos: Vec<f64> = Vec::new();
        let mut passos_todos: Vec<f64> = Vec::new();
        let mut dentro = [0u32; 3];
        let mut bases_total = 0u64;
        let mut rodadas = 0u32;
        let mut tally = Tally::default();
        let mut sem_cotacao: HashSet<String> = HashSet::new();
        let mut revelou = false;
        let (mut soma, mut soma2) = (0.0, 0.0);
        let mut erro = f64::INFINITY;
        // O erro olha o número que a prioridade escolhe.
        let por_passos = self.priority == Priority::Steps;
        'medida: while rodadas < opts.max_runs {
            if cancel.load(Ordering::Relaxed) || (rodadas >= 1 && inicio.elapsed() > opts.budget) {
                break;
            }
            let fim = rodadas.saturating_add(linhas as u32 * RUNS_PER_THREAD).min(opts.max_runs);
            let feitos = lote(rodadas..fim, &mut locais);
            if feitos.is_empty() {
                break;
            }
            for (i, linha, craft) in feitos {
                // Um buraco: o tempo ou o `cancel` cortaram o lote, e o que veio depois dele não entra.
                if i != rodadas {
                    break 'medida;
                }
                rodadas += 1;
                revelou |= craft.reveals;
                sem_cotacao.extend(craft.unpriced);
                if craft.finished {
                    custos.push(craft.cost);
                    passos_todos.push(f64::from(craft.moves));
                    for (k, limite) in WITHIN.iter().enumerate() {
                        if craft.moves <= *limite {
                            dentro[k] += 1;
                        }
                    }
                    bases_total += u64::from(craft.bases);
                    let medida = if por_passos { f64::from(craft.moves) } else { craft.cost };
                    soma += medida;
                    soma2 += medida * medida;
                    for (indice, usos, primeiro) in craft.uses {
                        let local = &locais[linha].steps[indice];
                        let global = match tally.by_key.get(&local.key) {
                            Some(&g) => g,
                            None => {
                                tally.steps.push(StepAgg { total: 0, first_sum: 0.0, seen: 0, ..local.clone() });
                                tally.by_key.insert(local.key.clone(), tally.steps.len() - 1);
                                tally.steps.len() - 1
                            }
                        };
                        let passo = &mut tally.steps[global];
                        passo.total += u64::from(usos);
                        passo.first_sum += f64::from(primeiro);
                        passo.seen += 1;
                    }
                }
                let n = custos.len() as f64;
                if n >= 2.0 {
                    let media = soma / n;
                    let variancia = ((soma2 - n * media * media) / (n - 1.0)).max(0.0);
                    erro = if media > 0.0 { (variancia / n).sqrt() / media } else { 0.0 };
                }
                if rodadas >= opts.min_runs && erro <= opts.rel_error {
                    break 'medida;
                }
            }
        }
        let chegaram = custos.len() as u32;
        let media = |lista: &[f64]| (!lista.is_empty()).then(|| lista.iter().sum::<f64>() / lista.len() as f64);
        let (custo_medio, passos_medio) = (media(&custos), media(&passos_todos));
        custos.sort_by(f64::total_cmp);
        passos_todos.sort_by(f64::total_cmp);
        let quantil_de = |lista: &[f64], q: f64| -> Option<f64> {
            (!lista.is_empty()).then(|| lista[((lista.len() as f64 - 1.0) * q).round() as usize])
        };
        let quantil = |q: f64| quantil_de(&custos, q);
        let mut steps: Vec<StepStat> = tally
            .steps
            .into_iter()
            .filter(|agg| agg.seen > 0)
            .map(|agg| StepStat {
                per_run: agg.total as f64 / f64::from(chegaram.max(1)),
                first: agg.first_sum / f64::from(agg.seen),
                price: agg.price,
                step: agg.step,
            })
            .collect();
        steps.sort_by(|a, b| a.first.total_cmp(&b.first));
        let mut unpriced: Vec<String> = sem_cotacao.into_iter().collect();
        unpriced.sort();
        let parte = |n: u32| if rodadas == 0 { 0.0 } else { f64::from(n) / f64::from(rodadas) };
        RecipeResult {
            spec: spec.clone(),
            tier,
            runs: rodadas,
            finished: chegaram,
            mean: custo_medio,
            median: quantil(0.5),
            p90: quantil(0.9),
            bases: if chegaram > 0 { bases_total as f64 / f64::from(chegaram) } else { 0.0 },
            rel_error: if erro.is_finite() { erro } else { 0.0 },
            unpriced,
            reveals: revelou,
            steps,
            moves: passos_medio,
            moves_median: quantil_de(&passos_todos, 0.5),
            moves_p90: quantil_de(&passos_todos, 0.9),
            within: [parte(dentro[0]), parte(dentro[1]), parte(dentro[2])],
        }
    }

    /// Um craft, do item colado (ou de uma base nova) até o fim.
    fn run_once(&self, policy: &dyn Policy, restart: bool, rng: &mut Rng, max_moves: u32, tally: &mut Tally) -> Run {
        let mut item = if restart { self.fresh.clone() } else { self.start.clone() };
        let mut run =
            Run { cost: 0.0, bases: 0, finished: false, uses: Vec::new(), moves: 0, reveals: false, unpriced: Vec::new() };
        if restart {
            run.cost += self.prices.base_price();
            run.bases += 1;
        }
        let Tally { steps: passos, by_key: por_chave } = tally;
        let mut anota = |chave: String, step: &dyn Fn() -> (Step, Option<f64>), ordem: u32, uses: &mut Vec<(usize, u32, u32)>| {
            let indice = *por_chave.entry(chave).or_insert_with_key(|chave| {
                let (step, price) = step();
                passos.push(StepAgg { key: chave.clone(), step, price, total: 0, first_sum: 0.0, seen: 0 });
                passos.len() - 1
            });
            match uses.iter_mut().find(|(i, _, _)| *i == indice) {
                Some((_, n, _)) => *n += 1,
                None => uses.push((indice, 1, ordem)),
            }
            passos[indice].price
        };
        let preco_eco = self.prices.of(omen(ECHOES).name);
        // O Omen of Abyssal Echoes nas mãos para a próxima revelação.
        let mut eco = false;
        for ordem in 0..max_moves {
            // A revelação vem logo depois do osso (ou antes de tudo, no item colado com um profanado por revelar).
            if craft::first_unrevealed(&item).is_some() {
                run.reveals = true;
                let mut opcoes = craft::reveal_options(&item, &self.data, &mut || rng.next_f64());
                loop {
                    match policy.reveal(&item, &opcoes, eco) {
                        Reveal::Reroll if eco => {
                            eco = false;
                            run.moves += 1;
                            anota(ECHOES.to_owned(), &|| (Step::Reroll(ECHOES), preco_eco), ordem, &mut run.uses);
                            match preco_eco {
                                Some(p) => run.cost += p,
                                None => run.missing_price(omen(ECHOES).name),
                            }
                            opcoes = craft::reveal_options(&item, &self.data, &mut || rng.next_f64());
                        }
                        escolha => {
                            let k = match escolha {
                                Reveal::Pick(k) => k,
                                Reveal::Reroll => 0,
                            };
                            match opcoes.get(k).and_then(|row| craft::reveal(&item, row, &mut || rng.next_f64())) {
                                Some((novo, _)) => item = novo,
                                // Sem opção que caiba: o craft não chega.
                                None => return run,
                            }
                            break;
                        }
                    }
                }
                eco = false;
            }
            match policy.next(&item) {
                Next::Done => {
                    run.finished = true;
                    break;
                }
                Next::Stuck => break,
                Next::NewBase => {
                    item = self.fresh.clone();
                    run.cost += self.prices.base_price();
                    run.bases += 1;
                    run.moves += 1;
                    anota("base".to_owned(), &|| (Step::NewBase, Some(self.prices.base_price())), ordem, &mut run.uses);
                }
                Next::Use(mat, omens) => {
                    let novo = match craft::apply(&item, &self.data, mat, &omens, &mut || rng.next_f64()) {
                        craft::ApplyResult::Ok { item, .. } => item,
                        // A receita pediu o que a bancada recusa: é defeito da receita, e o craft conta como não chegou.
                        craft::ApplyResult::Err(_) => break,
                    };
                    item = novo;
                    run.moves += 1;
                    eco = mat.action == craft::Action::Desecrate && omens.iter().any(|o| o.id == ECHOES);
                    let validos = craft::omens_for_action(&omens, mat.action);
                    let chave = std::iter::once(mat.id.as_str()).chain(validos.iter().map(|o| o.id)).collect::<Vec<_>>().join("+");
                    let preco = anota(
                        chave,
                        &|| {
                            let mut total = self.prices.of(&mat.name);
                            for omen in &validos {
                                total = total.zip(self.prices.of(omen.name)).map(|(a, b)| a + b);
                            }
                            (Step::Use { mat: mat.clone(), omens: validos.iter().map(|o| o.id).collect() }, total)
                        },
                        ordem,
                        &mut run.uses,
                    );
                    match preco {
                        Some(preco) => run.cost += preco,
                        None => {
                            // O que tem cotação entra; o que não tem fica marcado.
                            match self.prices.of(&mat.name) {
                                Some(p) => run.cost += p,
                                None => run.missing_price(&mat.name),
                            }
                            for omen in &validos {
                                match self.prices.of(omen.name) {
                                    Some(p) => run.cost += p,
                                    None => run.missing_price(omen.name),
                                }
                            }
                        }
                    }
                }
            }
        }
        run
    }

    /// Um craft de exemplo na bancada, seguindo a receita, para o jogador ver passo a passo ("Abrir na bancada"). Roda
    /// algumas sementes e fica com o craft de custo mais perto da mediana. A bancada guarda o caminho desde a última
    /// base nova.
    pub fn example(&self, result: &RecipeResult, max_moves: u32) -> Bench {
        let policy = RecipePolicy::of_spec(self, &result.spec, result.tier);
        // O craft de exemplo é o mais perto da mediana do que a prioridade olha (o custo, ou os passos).
        let (alvo, medida): (f64, fn(&Run) -> f64) = match self.priority {
            Priority::Cost => (result.median.unwrap_or(0.0), |craft| craft.cost),
            Priority::Steps => (result.moves_median.unwrap_or(0.0), |craft| f64::from(craft.moves)),
        };
        let mut escolhida = (f64::INFINITY, 1u64);
        for semente in 1..=24u64 {
            let mut rng = Rng::new(semente);
            let craft = self.run_once(&policy, result.spec.restart, &mut rng, max_moves, &mut Tally::default());
            if craft.finished && (medida(&craft) - alvo).abs() < escolhida.0 {
                escolhida = ((medida(&craft) - alvo).abs(), semente);
            }
        }
        let mut bench = Bench::with(self.data.clone(), self.start.ilvl);
        bench.pick_base(&self.start.base.name);
        if !result.spec.restart {
            bench.item = self.start.clone();
        }
        // A mesma sequência do [`Plan::run_once`], para a mesma semente dar o mesmo craft.
        let mut rng = Rng::new(escolhida.1);
        let mut eco = false;
        for _ in 0..max_moves {
            if bench.unrevealed() {
                let mut opcoes = bench.reveal_options(&mut || rng.next_f64());
                loop {
                    let refs: Vec<&CraftRow> = opcoes.iter().collect();
                    match policy.reveal(&bench.item, &refs, eco) {
                        Reveal::Reroll if eco => {
                            eco = false;
                            bench.spend_omen(ECHOES);
                            opcoes = bench.reveal_options(&mut || rng.next_f64());
                        }
                        escolha => {
                            let k = match escolha {
                                Reveal::Pick(k) => k,
                                Reveal::Reroll => 0,
                            };
                            let Some(row) = opcoes.get(k).cloned() else { return bench };
                            if bench.reveal(&row, &mut || rng.next_f64()).is_none() {
                                return bench;
                            }
                            break;
                        }
                    }
                }
                eco = false;
            }
            match policy.next(&bench.item) {
                Next::Done | Next::Stuck => break,
                Next::NewBase => bench.reset(),
                Next::Use(mat, omens) => {
                    if bench.apply(mat, &omens, &mut || rng.next_f64()).is_err() {
                        break;
                    }
                    eco = mat.action == craft::Action::Desecrate && omens.iter().any(|o| o.id == ECHOES);
                }
            }
        }
        bench
    }

    /// O que o item tem, olhando os alvos.
    fn look(&self, item: &CraftItem) -> Look {
        let n = self.targets.len();
        let mut look = Look {
            done: vec![false; n],
            blocker: vec![None; n],
            junk: [0; 2],
            removable: [0; 2],
            count: [0; 2],
            creation: false,
        };
        for m in &item.mods {
            let lado = side_index(m.row.gen);
            look.count[lado] += 1;
            if !m.fractured {
                look.removable[lado] += 1;
            }
            if m.src == ModSource::Essence {
                look.creation = true;
            }
            match self.target_of(m) {
                Some(i) if self.targets[i].accepts(&m.row, &self.tiers) => look.done[i] = true,
                Some(i) => {
                    look.blocker[i] = Some(m.fractured);
                    if !m.fractured {
                        look.junk[lado] += 1;
                    }
                }
                None if !m.fractured => look.junk[lado] += 1,
                None => {}
            }
        }
        look
    }

    /// O alvo da família do modificador, se há um.
    pub(crate) fn target_of(&self, m: &CraftMod) -> Option<usize> {
        self.targets.iter().position(|alvo| alvo.fam() == m.row.fam && alvo.side() == m.row.gen)
    }

    /// O modificador serve a algum alvo.
    fn is_good(&self, m: &CraftMod) -> bool {
        self.target_of(m).is_some_and(|i| self.targets[i].accepts(&m.row, &self.tiers))
    }
}

/// Os passos da medição: os de uma linha (o `uses` de cada craft aponta para eles) ou os da conta toda.
#[derive(Debug, Default)]
struct Tally {
    steps: Vec<StepAgg>,
    /// O passo pela chave (`id do material+presságios`, ou `base`).
    by_key: HashMap<String, usize>,
}

/// Os acumuladores de um passo na medição.
#[derive(Debug, Clone)]
struct StepAgg {
    /// A chave do passo, para juntar os das linhas.
    key: String,
    step: Step,
    price: Option<f64>,
    total: u64,
    first_sum: f64,
    seen: u32,
}

/// Um craft simulado.
struct Run {
    cost: f64,
    bases: u32,
    finished: bool,
    /// (passo, quantas vezes, em que passo foi o primeiro uso).
    uses: Vec<(usize, u32, u32)>,
    /// Usos de material, bases novas e novas opções da revelação.
    moves: u32,
    /// O craft revelou um profanado.
    reveals: bool,
    /// O que ele usou sem cotação (sem repetir).
    unpriced: Vec<String>,
}

impl Run {
    fn missing_price(&mut self, name: &str) {
        if !self.unpriced.iter().any(|n| n == name) {
            self.unpriced.push(name.to_owned());
        }
    }
}

/// O item de agora, olhando os alvos.
#[derive(Debug, Clone)]
struct Look {
    done: Vec<bool>,
    /// A família do alvo está ocupada por um modificador que não serve (tier fraco ou outro tipo da família):
    /// `Some(true)` quando ele é fraturado (não sai mais).
    blocker: Vec<Option<bool>>,
    /// Modificadores que não servem e podem sair, por lado.
    junk: [usize; 2],
    /// Modificadores que podem sair (não fraturados), por lado.
    removable: [usize; 2],
    count: [usize; 2],
    /// O item já tem o modificador de criação.
    creation: bool,
}

const fn side_index(side: Side) -> usize {
    match side {
        Side::Prefix => 0,
        Side::Suffix => 1,
    }
}

const SIDES: [Side; 2] = [Side::Prefix, Side::Suffix];

fn omen(id: &str) -> &'static Omen {
    craft::omen(id).expect("presságio da lista fixa")
}

/// O presságio de um lorde da profanação (pelo id do lorde nos dados).
pub(crate) fn lord_omen(lord: &str) -> Option<&'static Omen> {
    craft::omen(match lord {
        "kurgal" => "om-black",
        "amanamu" => "om-liege",
        "ulaman" => "om-sover",
        _ => return None,
    })
}

/// O osso da profanação de um alvo: o Ancient quando todas as linhas que servem são do nível 40 para cima (o piso dele
/// tira as mais fracas da revelação); senão, o mais barato entre o Gnawed (até o iLvl 64) e o Preserved.
pub(crate) fn bone_for(plan: &Plan, target: usize) -> Option<Material> {
    let ossos = craft::bone_materials(&plan.data);
    let alvo = &plan.targets[target];
    let piso = plan
        .data
        .mods
        .iter()
        .chain(&plan.data.desecrated)
        .filter(|row| row.lvl <= plan.start.ilvl && alvo.accepts(row, &plan.tiers))
        .map(|row| row.lvl)
        .min()?;
    let serve = |mat: &&Material| !mat.altered && mat.max_ilvl.is_none_or(|maximo| plan.start.ilvl <= maximo);
    if let Some(antigo) = ossos.iter().filter(serve).find(|mat| mat.min_lvl > 0 && mat.min_lvl <= piso) {
        return Some(antigo.clone());
    }
    ossos
        .iter()
        .filter(serve)
        .filter(|mat| mat.min_lvl == 0)
        .min_by(|a, b| {
            let preco = |m: &Material| plan.prices.of(&m.name).unwrap_or(f64::INFINITY);
            preco(a).total_cmp(&preco(b))
        })
        .cloned()
}

/// O presságio de lado de cada moeda.
fn side_omen(action: craft::Action, side: Side) -> &'static Omen {
    omen(match (action, side) {
        (craft::Action::Exalt, Side::Prefix) => "om-sin-exal",
        (craft::Action::Exalt, Side::Suffix) => "om-dex-exal",
        (craft::Action::Annul, Side::Prefix) => "om-sin-ann",
        (craft::Action::Annul, Side::Suffix) => "om-dex-ann",
        (_, Side::Prefix) => "om-sin-eras",
        (_, Side::Suffix) => "om-dex-eras",
    })
}

/// As moedas de uma versão (normal, Greater, Perfect). A que o nível do item não alcança fica na normal.
#[derive(Debug, Clone, Copy)]
struct Coins {
    transmute: &'static Material,
    augment: &'static Material,
    regal: &'static Material,
    exalt: &'static Material,
    chaos: &'static Material,
    alchemy: &'static Material,
    annul: &'static Material,
}

impl Coins {
    fn of(tier: MatTier, ilvl: u32) -> Self {
        let moeda = |id: &str| -> &'static Material {
            let versao = match tier {
                MatTier::Greater => craft::currency(&format!("{id}:greater")),
                MatTier::Perfect => craft::currency(&format!("{id}:perfect")),
                _ => None,
            };
            versao.filter(|mat| mat.min_lvl <= ilvl).or_else(|| craft::currency(id)).expect("moeda da lista fixa")
        };
        Self {
            transmute: moeda("transmute"),
            augment: moeda("augment"),
            regal: moeda("regal"),
            exalt: moeda("exalt"),
            chaos: moeda("chaos"),
            alchemy: moeda("alchemy"),
            annul: moeda("annul"),
        }
    }
}

/// A estratégia de uma receita do catálogo.
pub(crate) struct RecipePolicy<'p> {
    plan: &'p Plan,
    id: RecipeId,
    coins: Coins,
    essence: Option<(&'p Material, usize)>,
    /// Recomeçar leva a algum lugar: todo alvo sai da base nova por esta receita.
    fresh_ok: bool,
    /// O Exalted leva o Omen of Homogenising Exaltation quando ele ajuda ([`RecipeSpec::homo`]).
    homo: bool,
}

impl<'p> RecipePolicy<'p> {
    /// A receita `id`, com as moedas da versão `tier`. O otimizador usa a do Exalted como reserva.
    pub(crate) fn new(plan: &'p Plan, id: RecipeId, essence: Option<(&'p Material, usize)>, tier: MatTier) -> Self {
        let fresh_ok = (0..plan.targets.len()).all(|i| plan.sources[i].currency || essence.is_some_and(|(_, e)| e == i));
        let homo = id == RecipeId::Homogenising;
        Self { plan, id, coins: Coins::of(tier, plan.start.ilvl), essence, fresh_ok, homo }
    }

    fn of_spec(plan: &'p Plan, spec: &'p RecipeSpec, tier: MatTier) -> Self {
        let policy = Self::new(plan, spec.id, spec.essence.as_ref().map(|(mat, i)| (mat, *i)), tier);
        Self { homo: policy.homo || spec.homo, ..policy }
    }

    /// Desistir do item: base nova, quando ela leva ao item; senão, não dá.
    fn give_up(&self) -> Next<'p> {
        if self.fresh_ok { Next::NewBase } else { Next::Stuck }
    }

    /// Tirar o lixo de um item mágico: Annulment uma vez por lixo, ou base nova, o que custar menos (ou, por passos, o
    /// que der menos passos). Empate: Annulment (não gasta base à toa).
    fn reroll(&self, junk: usize) -> Next<'p> {
        if junk == 0 {
            return self.give_up();
        }
        if !self.fresh_ok {
            return Next::Use(self.coins.annul, Vec::new());
        }
        if self.plan.priority == Priority::Steps {
            return if junk <= 1 { Next::Use(self.coins.annul, Vec::new()) } else { Next::NewBase };
        }
        let base = self.plan.prices.base_price();
        match self.plan.prices.of(&self.coins.annul.name) {
            Some(preco) if preco * junk as f64 <= base => Next::Use(self.coins.annul, Vec::new()),
            _ => Next::NewBase,
        }
    }

    /// O item mágico, nas receitas que passam por ele: refaz se só tem lixo; Augmentation se o outro lado ainda tem um
    /// alvo das moedas; senão, Regal.
    fn magic(&self, item: &CraftItem, look: &Look) -> Next<'p> {
        let bons: Vec<&CraftMod> = item.mods.iter().filter(|m| self.plan.is_good(m)).collect();
        if bons.is_empty() {
            let fraturado = item.mods.iter().any(|m| m.fractured);
            if !fraturado {
                return self.reroll(look.junk[0] + look.junk[1]);
            }
        }
        if item.mods.len() == 1 {
            if let Some(bom) = bons.first() {
                let outro = bom.row.gen.other();
                let falta_la = (0..self.plan.targets.len())
                    .any(|i| !look.done[i] && self.plan.targets[i].side() == outro && self.plan.sources[i].currency);
                if falta_la {
                    return Next::Use(self.coins.augment, Vec::new());
                }
            }
        }
        Next::Use(self.coins.regal, Vec::new())
    }

    /// O item raro: tira o que atrapalha e põe o que falta, com Exalted e o presságio do lado (ou com Chaos, na receita
    /// do Chaos). `skip` é o alvo que a Perfect Essence põe no fim. `None` = nada falta (fora o `skip`).
    fn finish(&self, item: &CraftItem, look: &Look, skip: Option<usize>) -> Option<Next<'p>> {
        let alvos = &self.plan.targets;
        let faltam: Vec<usize> = (0..alvos.len()).filter(|&i| !look.done[i] && Some(i) != skip).collect();
        if faltam.is_empty() {
            return None;
        }
        if faltam.iter().any(|&i| look.blocker[i] == Some(true) || !self.plan.sources[i].currency) {
            return Some(self.give_up());
        }
        let maximo = craft::max_per_side(item.rarity);
        let mut precisa = [0usize; 2];
        let mut bloqueado = [0usize; 2];
        for &i in &faltam {
            let lado = side_index(alvos[i].side());
            precisa[lado] += 1;
            if look.blocker[i] == Some(false) {
                bloqueado[lado] += 1;
            }
        }
        let livre = [maximo.saturating_sub(look.count[0]), maximo.saturating_sub(look.count[1])];
        let tirar = SIDES
            .iter()
            .copied()
            .find(|&lado| bloqueado[side_index(lado)] > 0)
            .or_else(|| SIDES.iter().copied().find(|&lado| precisa[side_index(lado)] > livre[side_index(lado)]));
        if let Some(lado) = tirar {
            let s = side_index(lado);
            if look.junk[s] == 0 {
                return Some(self.give_up());
            }
            return Some(self.remove(item, look, lado));
        }
        if let Some(lado) = self.clean_side(item, look, &faltam) {
            return Some(self.remove(item, look, lado));
        }
        let abertos: Vec<Side> = SIDES.iter().copied().filter(|&lado| precisa[side_index(lado)] > 0 && livre[side_index(lado)] > 0).collect();
        // A receita do Homogenising (e a versão com o presságio das de Essência, Perfect e Profanação): o Exalted vem com o
        // Omen of Homogenising Exaltation (a pool fica só com o que divide etiqueta com o item) quando ele aumenta a
        // chance de sair um alvo que falta, pela conta das Chances.
        let mesma_tag = |omens: &[&'static Omen], lados: &[Side]| -> Option<&'static Omen> {
            if !self.homo || item.mods.is_empty() {
                return None;
            }
            let tipos: HashSet<String> = faltam
                .iter()
                .filter(|&&i| lados.contains(&alvos[i].side()) && self.plan.shares_tag(item, i))
                .map(|&i| alvos[i].kind.clone())
                .collect();
            if tipos.is_empty() {
                return None;
            }
            let homo = omen("om-homo");
            let chance = |omens: &[&Omen]| {
                craft_odds::target_chance(item, &self.plan.data, self.coins.exalt, omens, &tipos).unwrap_or(0.0)
            };
            let com: Vec<&Omen> = omens.iter().copied().chain([homo]).collect();
            (chance(&com) > chance(omens)).then_some(homo)
        };
        match abertos[..] {
            [lado] => {
                let outro = side_index(lado.other());
                let mut omens = if livre[outro] > 0 { vec![side_omen(craft::Action::Exalt, lado)] } else { Vec::new() };
                omens.extend(mesma_tag(&omens, &[lado]));
                Some(Next::Use(self.coins.exalt, omens))
            }
            [_, _] => Some(Next::Use(self.coins.exalt, mesma_tag(&[], &SIDES).into_iter().collect())),
            _ => Some(self.give_up()),
        }
    }

    /// A receita da profanação, no item raro: o alvo do osso (`d`) fica para o fim; o lugar dele e o profanado de antes
    /// (que não serviu) saem com Annulment; depois o osso, com o presságio do lado, o do lorde (o alvo só da profanação,
    /// em arma e bijuteria) e o Omen of Abyssal Echoes.
    fn desecrate(&self, item: &CraftItem, look: &Look, bone: &'p Material, d: usize) -> Next<'p> {
        let lado = self.plan.targets[d].side();
        let s = side_index(lado);
        if let Some(velho) = item.mods.iter().find(|m| m.src == ModSource::Desecrated && !m.unrevealed) {
            if velho.fractured {
                return self.give_up();
            }
            return self.remove(item, look, velho.row.gen);
        }
        match look.blocker[d] {
            Some(true) => return self.give_up(),
            Some(false) => return self.remove(item, look, lado),
            None => {}
        }
        let maximo = craft::max_per_side(item.rarity);
        if look.count[s] >= maximo {
            return if look.junk[s] == 0 { self.give_up() } else { self.remove(item, look, lado) };
        }
        let mut omens = Vec::new();
        if look.count[1 - s] < maximo {
            omens.push(omen(if lado == Side::Prefix { "om-sin-necro" } else { "om-dex-necro" }));
        }
        if let Some(lorde) = self.plan.lord_of(d) {
            omens.extend(lord_omen(lorde));
        }
        omens.push(omen(ECHOES));
        Next::Use(bone, omens)
    }

    /// Tirar um modificador de um lado: Annulment com o presságio do lado, ou Chaos com Erasure (e Whittling, quando o
    /// de nível mais baixo é lixo) na receita do Chaos. Sem nada para tirar do outro lado, a moeda vai sem o presságio.
    fn remove(&self, item: &CraftItem, look: &Look, lado: Side) -> Next<'p> {
        let precisa_lado = look.removable[side_index(lado.other())] > 0;
        if self.id != RecipeId::Chaos {
            let omens = if precisa_lado { vec![side_omen(craft::Action::Annul, lado)] } else { Vec::new() };
            return Next::Use(self.coins.annul, omens);
        }
        let mut omens = if precisa_lado { vec![side_omen(craft::Action::Chaos, lado)] } else { Vec::new() };
        let candidatos: Vec<&CraftMod> =
            item.mods.iter().filter(|m| !m.fractured && (!precisa_lado || m.row.gen == lado)).collect();
        if let Some(menor) = candidatos.iter().map(|m| m.row.lvl).min() {
            let todos_lixo = candidatos.iter().filter(|m| m.row.lvl == menor).all(|m| !self.plan.is_good(m));
            if todos_lixo {
                omens.push(omen("om-whit"));
            }
        }
        Next::Use(self.coins.chaos, omens)
    }

    /// Na versão da mesma tag: o lado cujo lixo vale tirar antes do Exalted. Só quando aquele lado tem só lixo (o
    /// Annulment, com o presságio do lado, não arrisca um alvo) e a chance de sair um alvo com o Omen of Homogenising
    /// Exaltation, sem aquele lixo, poupa mais Exalted do que o Annulment gasta: 1 + 1/depois < 1/agora, em usos.
    fn clean_side(&self, item: &CraftItem, look: &Look, faltam: &[usize]) -> Option<Side> {
        if !self.homo {
            return None;
        }
        let tipos: HashSet<String> = faltam.iter().map(|&i| self.plan.targets[i].kind.clone()).collect();
        let homo = [omen("om-homo")];
        let chance = |it: &CraftItem| {
            craft_odds::target_chance(it, &self.plan.data, self.coins.exalt, &homo, &tipos).unwrap_or(0.0)
        };
        let agora = chance(item);
        SIDES.iter().copied().find(|&lado| {
            let s = side_index(lado);
            if look.junk[s] == 0 || look.junk[s] != look.removable[s] {
                return false;
            }
            let mut limpo = item.clone();
            limpo.mods.retain(|m| m.row.gen != lado || m.fractured);
            let depois = chance(&limpo);
            depois > 0.0 && (agora <= 0.0 || 1.0 + 1.0 / depois < 1.0 / agora)
        })
    }
}

impl Policy for RecipePolicy<'_> {
    fn next(&self, item: &CraftItem) -> Next<'_> {
        if item.corrupted {
            return self.give_up();
        }
        let look = self.plan.look(item);
        // Pronto, mesmo mágico: dois alvos, um de cada lado, cabem num item mágico.
        if look.done.iter().all(|&feito| feito) {
            return Next::Done;
        }
        match self.id {
            RecipeId::Essence => {
                let Some((essencia, e)) = self.essence else { return Next::Stuck };
                match item.rarity {
                    Rarity::Normal => Next::Use(self.coins.transmute, Vec::new()),
                    Rarity::Magic if look.done[e] => self.magic(item, &look),
                    Rarity::Magic => {
                        let fam = essencia.row.as_ref().map_or("", |row| row.fam.as_str());
                        let tomada = item.mods.iter().any(|m| m.row.fam == fam);
                        let bons = item.mods.iter().filter(|m| self.plan.is_good(m)).count();
                        let outros = (0..self.plan.targets.len())
                            .any(|i| i != e && !look.done[i] && self.plan.sources[i].currency);
                        // Na versão da mesma tag, a essência vai já, mesmo com lixo: ela planta a etiqueta, o lixo sai
                        // depois, no item raro, quando isso poupa Exalted ([`RecipePolicy::clean_side`]), e os Exalted
                        // com o Omen of Homogenising Exaltation puxam o que divide etiqueta com ela. (Tirar o lixo do
                        // item mágico não serve: sem modificador, ele volta a normal.)
                        if tomada || (bons == 0 && outros && !self.homo) {
                            self.reroll(look.junk[0] + look.junk[1])
                        } else {
                            Next::Use(essencia, Vec::new())
                        }
                    }
                    Rarity::Rare => self.finish(item, &look, None).unwrap_or(Next::Done),
                }
            }
            RecipeId::Perfect => {
                let Some((perfeita, p)) = self.essence else { return Next::Stuck };
                match item.rarity {
                    Rarity::Normal => Next::Use(self.coins.transmute, Vec::new()),
                    Rarity::Magic => self.magic(item, &look),
                    Rarity::Rare => {
                        if let Some(next) = self.finish(item, &look, Some(p)) {
                            return next;
                        }
                        if look.done[p] {
                            return Next::Done;
                        }
                        if look.creation {
                            return self.give_up();
                        }
                        match look.blocker[p] {
                            Some(true) => self.give_up(),
                            Some(false) => self.remove(item, &look, self.plan.targets[p].side()),
                            None => Next::Use(perfeita, Vec::new()),
                        }
                    }
                }
            }
            RecipeId::Chaos => match item.rarity {
                Rarity::Normal => Next::Use(self.coins.alchemy, Vec::new()),
                Rarity::Magic => Next::Use(self.coins.regal, Vec::new()),
                Rarity::Rare => self.finish(item, &look, None).unwrap_or(Next::Done),
            },
            RecipeId::Desecration => {
                let Some((osso, d)) = self.essence else { return Next::Stuck };
                match item.rarity {
                    Rarity::Normal => Next::Use(self.coins.transmute, Vec::new()),
                    Rarity::Magic => self.magic(item, &look),
                    Rarity::Rare => {
                        if let Some(next) = self.finish(item, &look, Some(d)) {
                            return next;
                        }
                        if look.done[d] { Next::Done } else { self.desecrate(item, &look, osso, d) }
                    }
                }
            }
            // Exaltar o que falta, Mágico e Regal e a do Homogenising: o mesmo caminho, que no raro é o mesmo acabamento
            // (o do Homogenising põe o presságio no Exalted).
            _ => match item.rarity {
                Rarity::Normal => Next::Use(self.coins.transmute, Vec::new()),
                Rarity::Magic => self.magic(item, &look),
                Rarity::Rare => self.finish(item, &look, None).unwrap_or(Next::Done),
            },
        }
    }

    fn reveal(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal {
        self.plan.reveal_choice(item, options, can_reroll)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft::currency;

    fn arco() -> CraftClassData {
        craft::class_data("Bows").expect("arco")
    }

    fn tipo(data: &CraftClassData, fam: &str) -> String {
        let row = data.mods.iter().find(|row| row.fam == fam && row.w > 0.0).expect("família");
        craft::mod_type(row).into_owned()
    }

    fn precos() -> PriceBook {
        let mut quotes = CraftPrices::default();
        // 1 Divine = 100 Exalted; os preços em Divine.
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
                ("Divine Orb".to_owned(), 1.0),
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
                ("Omen of Whittling".to_owned(), 0.2),
            ],
        );
        PriceBook { quotes, typed: HashMap::new(), base: None }
    }

    fn base_branca(data: &CraftClassData, ilvl: u32) -> CraftItem {
        craft_bench::fresh(data, "Heavy Bow", ilvl)
    }

    fn rapido() -> SimOpts {
        SimOpts { min_runs: 60, max_runs: 300, rel_error: 0.05, budget: Duration::from_secs(20), screen_runs: 30, ..SimOpts::default() }
    }

    #[test]
    fn a_checagem_diz_cada_motivo() {
        let data = arco();
        let fisico = tipo(&data, "LocalPhysicalDamagePercent");
        let destreza = tipo(&data, "Dexterity");
        // Mesma família.
        let p = check(&data, 82, &[Target::new(&fisico, None), Target::new(&fisico, Some(1))]);
        assert!(p.iter().any(|p| p.key == "plan.check.sameFamily" && p.target == 1 && p.other == Some(0)), "{p:?}");
        // Tier que pede nível maior: o T1 da destreza é de nível 74.
        let p = check(&data, 40, &[Target::new(&destreza, Some(1))]);
        assert!(p.iter().any(|p| p.key == "plan.check.tierIlvl" && p.n == Some(74)), "{p:?}");
        // Tipo que não existe.
        let p = check(&data, 82, &[Target::new("Nada|1|nada", None)]);
        assert!(p.iter().any(|p| p.key == "plan.check.notAtIlvl"), "{p:?}");
        // Quatro do mesmo lado.
        let prefixos: Vec<Target> = target_options(&data, 82)
            .into_iter()
            .filter(|o| o.side == Side::Prefix && o.currency)
            .fold(Vec::<TargetOption>::new(), |mut lista, o| {
                if !lista.iter().any(|x| x.fam == o.fam) {
                    lista.push(o);
                }
                lista
            })
            .into_iter()
            .take(4)
            .map(|o| Target::new(o.kind, None))
            .collect();
        assert_eq!(prefixos.len(), 4);
        let p = check(&data, 82, &prefixos);
        assert!(p.iter().any(|p| p.key == "plan.check.sideFull" && p.n == Some(4)), "{p:?}");
        // Alvos possíveis: nada.
        assert!(check(&data, 82, &[Target::new(&fisico, Some(1)), Target::new(&destreza, None)]).is_empty());
    }

    #[test]
    fn dois_alvos_so_de_criacao_nao_dao() {
        // Procura, em todas as classes, dois tipos que só saem de essência, Perfect Essence ou Alloy.
        for slug in craft::class_slugs() {
            let data = craft::class_data(slug).expect("classe");
            let tiers = craft::tier_map(&data);
            let so_criacao: Vec<Target> = target_options(&data, 82)
                .into_iter()
                .filter(|o| !o.currency)
                .map(|o| Target::new(o.kind, None))
                .filter(|alvo| Sources::of(alvo, &data, 82, &tiers).creation_only())
                .fold(Vec::<Target>::new(), |mut lista, alvo| {
                    if !lista.iter().any(|x| x.fam() == alvo.fam()) {
                        lista.push(alvo);
                    }
                    lista
                });
            if so_criacao.len() >= 2 {
                let p = check(&data, 82, &so_criacao[..2]);
                assert!(p.iter().any(|p| p.key == "plan.check.twoCreation"), "{slug}: {p:?}");
                return;
            }
        }
        panic!("nenhuma classe tem dois tipos só de criação");
    }

    /// Uma estratégia de teste: Transmutation até sair o alvo, base nova quando não sai.
    struct SoTransmute<'p> {
        plan: &'p Plan,
    }

    impl Policy for SoTransmute<'_> {
        fn next(&self, item: &CraftItem) -> Next<'_> {
            match item.rarity {
                Rarity::Normal => Next::Use(currency("transmute").expect("transmute"), Vec::new()),
                _ if self.plan.look(item).done[0] => Next::Done,
                _ => Next::NewBase,
            }
        }

        fn reveal(&self, item: &CraftItem, options: &[&CraftRow], can_reroll: bool) -> Reveal {
            self.plan.reveal_choice(item, options, can_reroll)
        }
    }

    /// A conta fechada: com a base sem valor, o custo médio de "Transmutation até sair" é o preço ÷ a chance.
    #[test]
    fn transmutation_repetida_bate_com_a_conta_fechada() {
        let data = arco();
        let destreza = tipo(&data, "Dexterity");
        let item = base_branca(&data, 82);
        let plan = Plan::new(data.clone(), item.clone(), vec![Target::new(&destreza, None)], precos());
        let (_, chance) = craft_odds::odds_for_targets(
            &item,
            &data,
            currency("transmute").expect("transmute"),
            &[],
            &HashSet::from([destreza.clone()]),
        )
        .expect("a Transmutation serve na base branca");
        let preco = plan.prices.of("Orb of Transmutation").expect("cotado");
        let esperado = preco / chance;
        let spec = RecipeSpec { id: RecipeId::Regal, restart: false, essence: None, homo: false };
        let opts = SimOpts { min_runs: 2_000, max_runs: 2_000, budget: Duration::from_secs(60), ..SimOpts::default() };
        let r = plan.measure(&SoTransmute { plan: &plan }, &spec, MatTier::Normal, &opts, &AtomicBool::new(false));
        let media = r.mean.expect("chegou");
        assert!((media - esperado).abs() / esperado < 0.08, "simulado {media}, conta {esperado}");
        // Base sem valor: não vira "sem cotação", e o número de bases aparece (1 ÷ chance, menos a primeira).
        assert!(r.unpriced.is_empty());
        assert!((r.bases - (1.0 / chance - 1.0)).abs() / (1.0 / chance) < 0.1, "bases {}", r.bases);
    }

    #[test]
    fn a_mesma_semente_da_o_mesmo_resultado() {
        let data = arco();
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos());
        let (specs, _) = plan.recipes();
        let spec = specs.iter().find(|s| s.id == RecipeId::Regal).expect("regal");
        let a = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        let b = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert_eq!(a.mean, b.mean);
        assert_eq!(a.runs, b.runs);
    }

    #[test]
    fn a_medicao_nao_depende_do_numero_de_linhas() {
        let data = arco();
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(4)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos());
        let (specs, _) = plan.recipes();
        for spec in specs.iter().take(3) {
            let uma = plan.simulate(spec, &SimOpts { threads: 1, ..rapido() }, &AtomicBool::new(false));
            for linhas in [2, 5] {
                let varias = plan.simulate(spec, &SimOpts { threads: linhas, ..rapido() }, &AtomicBool::new(false));
                assert_eq!(uma, varias, "{:?} com {linhas} linhas", spec.id);
            }
        }
    }

    #[test]
    fn as_receitas_chegam_ao_item() {
        let data = arco();
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(4)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos());
        assert!(plan.recipes().1.iter().any(|f| f.id == RecipeId::Exalt && f.reason == "plan.out.needRare"));
        let (specs, _) = plan.recipes();
        assert!(specs.iter().any(|s| s.id == RecipeId::Regal));
        assert!(specs.iter().any(|s| s.id == RecipeId::Chaos));
        let mut resultados: Vec<RecipeResult> =
            specs.iter().map(|spec| plan.simulate(spec, &rapido(), &AtomicBool::new(false))).collect();
        for r in &resultados {
            assert!(r.complete(), "{:?} chegou em {}", r.spec.id, r.success());
            assert!(r.mean.expect("custo") > 0.0);
            // As essências não estão nos preços do teste; as moedas estão todas.
            if r.spec.essence.is_none() {
                assert!(r.unpriced.is_empty(), "{:?}: {:?}", r.spec.id, r.unpriced);
            }
            assert!(r.p90 >= r.median);
        }
        rank(&mut resultados, Priority::Cost);
        let medias: Vec<f64> =
            resultados.iter().filter(|r| r.unpriced.is_empty()).map(|r| r.mean.unwrap_or(f64::INFINITY)).collect();
        assert!(medias.windows(2).all(|par| par[0] <= par[1]), "{medias:?}");
        assert!(resultados[0].unpriced.is_empty(), "a incompleta não vem primeiro");
        // O exemplo na bancada termina com os alvos.
        let bench = plan.example(&resultados[0], 5_000);
        assert!(plan.look(&bench.item).done.iter().all(|&feito| feito), "{:?}", bench.item.mods);
    }

    #[test]
    fn material_sem_cotacao_nunca_entra_como_gratis() {
        let data = arco();
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None)];
        let mut precos = precos();
        precos.quotes = CraftPrices::default();
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos);
        let (specs, _) = plan.recipes();
        let spec = specs.iter().find(|s| s.id == RecipeId::Regal).expect("regal");
        let r = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert!(r.unpriced.contains(&"Orb of Transmutation".to_owned()), "{:?}", r.unpriced);
        // Digitado, entra.
        let mut com_preco = plan.clone();
        com_preco.prices.typed.insert("orb of transmutation".to_owned(), 0.1);
        com_preco.prices.typed.insert("regal orb".to_owned(), 1.0);
        let r2 = com_preco.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert!(!r2.unpriced.contains(&"Orb of Transmutation".to_owned()));
        let mut lista = vec![r.clone(), r2.clone()];
        rank(&mut lista, Priority::Cost);
        assert!(lista[0].unpriced.len() < lista[1].unpriced.len(), "a incompleta vai para o fim");
        // Por passos, não: a sem cotação com menos passos vem primeiro.
        let mut sem = r.clone();
        sem.moves = Some(5.0);
        let mut com = r2.clone();
        com.moves = Some(9.0);
        let mut lista = vec![com, sem];
        rank(&mut lista, Priority::Steps);
        assert!(!lista[0].unpriced.is_empty(), "por passos, a sem cotação de menos passos vem primeiro");
        rank(&mut lista, Priority::Cost);
        assert!(lista[0].unpriced.is_empty());
    }

    #[test]
    fn o_item_raro_continua_ou_recomeca_e_o_corrompido_so_recomeca() {
        let data = arco();
        let mut bench = Bench::with(data.clone(), 82);
        bench.pick_base("Heavy Bow");
        let mut rng = Rng::new(3);
        bench.apply(currency("alchemy").expect("alchemy"), &[], &mut || rng.next_f64()).expect("alchemy");
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None)];
        let plan = Plan::new(data.clone(), bench.item.clone(), alvos.clone(), precos());
        let (specs, fora) = plan.recipes();
        assert!(specs.iter().any(|s| s.id == RecipeId::Exalt && !s.restart), "{specs:?}");
        assert!(specs.iter().any(|s| s.id == RecipeId::Regal && s.restart));
        assert!(fora.iter().any(|f| f.id == RecipeId::Regal && !f.restart && f.reason == "plan.out.notRare"));

        let mut corrompido = bench.item.clone();
        corrompido.corrupted = true;
        let plan = Plan::new(data, corrompido, alvos, precos());
        let (specs, fora) = plan.recipes();
        assert!(specs.iter().all(|s| s.restart), "{specs:?}");
        assert!(fora.iter().any(|f| f.reason == "plan.out.corrupted"));
    }

    #[test]
    fn com_a_base_cara_o_magico_conserta_em_vez_de_recomecar() {
        let data = arco();
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None)];
        let mut cara = precos();
        cara.base = Some(1_000.0);
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos.clone(), cara);
        let spec = RecipeSpec { id: RecipeId::Regal, restart: false, essence: None, homo: false };
        let r = plan.simulate(&spec, &rapido(), &AtomicBool::new(false));
        assert!(r.bases < 0.01, "base cara: não recomeça ({})", r.bases);
        assert!(r.steps.iter().any(|s| matches!(&s.step, Step::Use { mat, .. } if mat.id == "annul")));
        // Sem valor: recomeça no lugar do Annulment, e as bases aparecem.
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos());
        let r = plan.simulate(&spec, &rapido(), &AtomicBool::new(false));
        assert!(r.bases > 0.5, "base sem valor: recomeça ({})", r.bases);
        assert!(r.unpriced.is_empty());
    }

    /// Os preços do teste com os ossos e os presságios da profanação e do Homogenising.
    fn precos_da_profanacao() -> PriceBook {
        let mut precos = precos();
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
                ("Omen of Homogenising Exaltation".to_owned(), 0.05),
            ],
        );
        precos
    }

    /// Os tipos que só a profanação dá no arco (os exclusivos dos lordes).
    fn so_da_profanacao(data: &CraftClassData) -> Vec<TargetOption> {
        let mut lista: Vec<TargetOption> = target_options(data, 82)
            .into_iter()
            .filter(|o| o.desecrated && !o.currency && !o.essence && !o.perfect)
            .collect();
        lista.sort_by(|a, b| a.kind.cmp(&b.kind));
        lista
    }

    #[test]
    fn os_passos_contam_e_a_chance_em_n_sobe() {
        let data = arco();
        let plan = Plan::new(data.clone(), base_branca(&data, 82), vec![Target::new(tipo(&data, "Dexterity"), None)], precos());
        let spec = RecipeSpec { id: RecipeId::Regal, restart: false, essence: None, homo: false };
        let r = plan.simulate(&spec, &rapido(), &AtomicBool::new(false));
        let passos = r.moves.expect("passos");
        // Pelo menos a Transmutation; e cada base nova também conta.
        assert!(passos >= 1.0 + r.bases - 1e-9, "{passos} passos com {} bases", r.bases);
        assert!(r.moves_median.expect("mediana") <= r.moves_p90.expect("9 em 10"));
        assert!(r.within.windows(2).all(|par| par[0] <= par[1]) && r.within[2] <= 1.0, "{:?}", r.within);
        assert!(!r.reveals);
    }

    #[test]
    fn menos_passos_poe_a_receita_curta_primeiro() {
        let data = arco();
        let alvos = vec![
            Target::new(tipo(&data, "LocalPhysicalDamagePercent"), Some(4)),
            Target::new(tipo(&data, "Dexterity"), None),
        ];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos()).with_priority(Priority::Steps);
        assert_eq!(plan.priority, Priority::Steps);
        let (specs, _) = plan.recipes();
        let mut resultados: Vec<RecipeResult> =
            specs.iter().map(|spec| plan.simulate(spec, &rapido(), &AtomicBool::new(false))).collect();
        rank(&mut resultados, Priority::Steps);
        let passos: Vec<f64> = resultados
            .iter()
            .filter(|r| r.complete() && r.unpriced.is_empty())
            .map(|r| r.moves.unwrap_or(f64::INFINITY))
            .collect();
        assert!(passos.len() > 1 && passos.windows(2).all(|par| par[0] <= par[1]), "{passos:?}");
    }

    #[test]
    fn dois_alvos_so_da_profanacao_nao_dao() {
        let data = arco();
        let exclusivos = so_da_profanacao(&data);
        let primeiro = exclusivos.first().expect("exclusivo de lorde");
        let segundo = exclusivos.iter().find(|o| o.fam != primeiro.fam).expect("outro exclusivo");
        let p = check(&data, 82, &[Target::new(&primeiro.kind, None), Target::new(&segundo.kind, None)]);
        assert!(p.iter().any(|p| p.key == "plan.check.twoDesecrated" && p.target == 1), "{p:?}");
        // Um só passa.
        let p = check(&data, 82, &[Target::new(&primeiro.kind, None), Target::new(tipo(&data, "Dexterity"), None)]);
        assert!(p.iter().all(|p| p.key != "plan.check.twoDesecrated"), "{p:?}");
    }

    #[test]
    fn o_alvo_so_da_profanacao_sai_pelo_osso_e_pela_revelacao() {
        let data = arco();
        let exclusivo = so_da_profanacao(&data).into_iter().next().expect("exclusivo de lorde");
        let alvos = vec![Target::new(tipo(&data, "Dexterity"), None), Target::new(&exclusivo.kind, None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos_da_profanacao());
        assert!(plan.sources[1].desecrated);
        // O alvo só da profanação vem primeiro na revelação.
        assert_eq!(plan.reveal_order.first(), Some(&1));
        let (specs, fora) = plan.recipes();
        let spec = specs.iter().find(|s| s.id == RecipeId::Desecration).unwrap_or_else(|| panic!("{fora:?}"));
        // As outras receitas não chegam ao exclusivo: ficam de fora.
        assert!(specs.iter().all(|s| s.id == RecipeId::Desecration), "{specs:?}");
        let r = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert!(r.complete(), "chegou em {}", r.success());
        assert!(r.reveals);
        assert!(r.unpriced.is_empty(), "{:?}", r.unpriced);
        assert!(r.steps.iter().any(|s| matches!(&s.step, Step::Use { mat, .. } if mat.action == craft::Action::Desecrate)));
        // O exemplo na bancada revela e termina com os dois alvos.
        let bench = plan.example(&r, 5_000);
        assert!(plan.look(&bench.item).done.iter().all(|&feito| feito), "{:?}", bench.item.mods);
        assert!(!bench.unrevealed(), "{:?}", bench.item.mods);
    }

    #[test]
    fn a_revelacao_escolhe_o_alvo_ou_sorteia_de_novo() {
        let data = arco();
        let exclusivo = so_da_profanacao(&data).into_iter().next().expect("exclusivo de lorde");
        let plan = Plan::new(data.clone(), base_branca(&data, 82), vec![Target::new(&exclusivo.kind, None)], precos_da_profanacao());
        let do_alvo = data.desecrated.iter().find(|row| plan.targets[0].accepts(row, &plan.tiers)).expect("linha do alvo");
        let outra = data.desecrated.iter().find(|row| row.fam != do_alvo.fam && row.gen == do_alvo.gen).expect("outra linha");
        let item = base_branca(&data, 82);
        assert_eq!(plan.reveal_choice(&item, &[outra, do_alvo, outra], false), Reveal::Pick(1));
        assert_eq!(plan.reveal_choice(&item, &[outra, outra], true), Reveal::Reroll);
        assert_eq!(plan.reveal_choice(&item, &[outra, outra], false), Reveal::Pick(0));
    }

    #[test]
    fn o_homogenising_entra_quando_os_alvos_dividem_etiqueta() {
        let data = arco();
        let fisico = tipo(&data, "LocalPhysicalDamagePercent");
        let etiquetas: HashSet<String> = data
            .mods
            .iter()
            .filter(|row| row.fam == "LocalPhysicalDamagePercent")
            .flat_map(|row| row.tags.iter().cloned())
            .collect();
        let parceiro = target_options(&data, 82)
            .into_iter()
            .find(|o| {
                o.currency
                    && o.side == Side::Prefix
                    && o.fam != "LocalPhysicalDamagePercent"
                    && o.best.tags.iter().any(|etiqueta| etiquetas.contains(etiqueta))
            })
            .expect("outro prefixo com etiqueta em comum");
        let alvos = vec![Target::new(&fisico, None), Target::new(&parceiro.kind, None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos_da_profanacao());
        let (specs, fora) = plan.recipes();
        let spec = specs.iter().find(|s| s.id == RecipeId::Homogenising).unwrap_or_else(|| panic!("{fora:?}"));
        let r = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert!(r.complete(), "chegou em {}", r.success());
        assert!(r.unpriced.is_empty(), "{:?}", r.unpriced);
        assert!(
            r.steps.iter().any(|s| matches!(&s.step, Step::Use { omens, .. } if omens.contains(&"om-homo"))),
            "{:?}",
            r.steps.iter().map(|s| &s.step).collect::<Vec<_>>()
        );
        // Sem etiqueta em comum, fica de fora.
        let alvos = vec![Target::new(&fisico, None), Target::new(tipo(&data, "Dexterity"), None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos_da_profanacao());
        let (specs, fora) = plan.recipes();
        assert!(specs.iter().all(|s| s.id != RecipeId::Homogenising));
        assert!(fora.iter().any(|f| f.id == RecipeId::Homogenising && f.reason == "plan.out.noSharedTag"), "{fora:?}");
    }

    /// A receita de Essência ganha a versão com o Omen of Homogenising Exaltation quando a essência põe um modificador
    /// com etiqueta de um alvo que sai do Exalted (a versão sem o presságio continua), e o presságio entra no Exalted.
    /// Sem etiqueta em comum, não há a versão.
    #[test]
    fn a_essencia_ganha_a_versao_da_mesma_tag() {
        let data = craft::class_data("Body_Armours_str").expect("a classe abre");
        let opcoes = target_options(&data, 82);
        let (essencia, parceiro) = opcoes
            .iter()
            .filter(|o| o.essence)
            .find_map(|e| {
                let parceiro = opcoes.iter().find(|o| {
                    o.currency && !o.essence && o.fam != e.fam && o.best.tags.iter().any(|etiqueta| e.best.tags.contains(etiqueta))
                });
                parceiro.map(|p| (e, p))
            })
            .expect("uma essência e um alvo das moedas com etiqueta em comum");
        let alvos = vec![Target::new(&essencia.kind, None), Target::new(&parceiro.kind, None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos_da_profanacao());
        let (specs, fora) = plan.recipes();
        let spec = specs.iter().find(|s| s.id == RecipeId::Essence && s.homo).unwrap_or_else(|| panic!("{specs:?} {fora:?}"));
        assert!(specs.iter().any(|s| s.id == RecipeId::Essence && !s.homo), "a versão sem o presságio continua");
        let r = plan.simulate(spec, &rapido(), &AtomicBool::new(false));
        assert!(r.complete(), "chegou em {}", r.success());
        assert!(
            r.steps.iter().any(|s| matches!(&s.step, Step::Use { omens, .. } if omens.contains(&"om-homo"))),
            "{:?}",
            r.steps.iter().map(|s| &s.step).collect::<Vec<_>>()
        );

        // Um alvo sem etiqueta nenhuma: o presságio nunca o traz, e a versão não entra.
        let sem_etiqueta = opcoes
            .iter()
            .find(|o| o.currency && !o.essence && o.fam != essencia.fam && o.best.tags.is_empty())
            .expect("um tipo sem etiqueta");
        let alvos = vec![Target::new(&essencia.kind, None), Target::new(&sem_etiqueta.kind, None)];
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos_da_profanacao());
        let (specs, _) = plan.recipes();
        assert!(specs.iter().any(|s| s.id == RecipeId::Essence) && specs.iter().all(|s| !s.homo), "{specs:?}");
    }
}
