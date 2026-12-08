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
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::craft::{self, CraftClassData, CraftItem, CraftMod, CraftRow, MatTier, Material, ModSource, Omen, Rarity, Side, TierMap};
use crate::craft_bench::{self, Bench, Rng};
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
    /// Só a profanação dá este tipo (ainda fora da simulação).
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
}

/// Os tipos que o item pode ter no nível dele: os das moedas e os das essências e Alloys. Os só da profanação ficam de
/// fora (a simulação ainda não a faz).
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
        }));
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
        });
        match fonte {
            0 => opcao.currency = true,
            1 => opcao.essence = true,
            _ => opcao.perfect = true,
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
            if fontes[i].desecrated {
                problemas.push(Problem { key: "plan.check.desecratedOnly", target: i, other: None, n: None });
            }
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
        }
    }
}

/// Um passo da receita, como a tela mostra.
#[expect(clippy::large_enum_variant, reason = "a tela mostra uns poucos passos; pôr o material atrás de um Box não ganha nada")]
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Use { mat: Material, omens: Vec<&'static str> },
    NewBase,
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
}

/// Põe as receitas na ordem da tela: as que chegam sempre e têm tudo cotado, da mais barata para a mais cara (em empate,
/// a que gasta menos bases); depois as com material sem cotação (o custo é um "pelo menos"); por fim as que nem sempre
/// chegam.
pub fn rank(results: &mut [RecipeResult]) {
    results.sort_by(|a, b| {
        let chave = |r: &RecipeResult| (!r.complete(), !r.unpriced.is_empty());
        chave(a)
            .cmp(&chave(b))
            .then(a.mean.unwrap_or(f64::INFINITY).total_cmp(&b.mean.unwrap_or(f64::INFINITY)))
            .then(a.bases.total_cmp(&b.bases))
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

/// Uma estratégia: o próximo passo para o item de agora.
pub trait Policy {
    fn next(&self, item: &CraftItem) -> Next<'_>;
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
}

impl Plan {
    pub fn new(data: CraftClassData, start: CraftItem, targets: Vec<Target>, prices: PriceBook) -> Self {
        let tiers = craft::tier_map(&data);
        let sources = targets.iter().map(|alvo| Sources::of(alvo, &data, start.ilvl, &tiers)).collect();
        let fresh = craft_bench::fresh(&data, &start.base.name, start.ilvl);
        Self { data, tiers, targets, sources, start, fresh, prices }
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

        for id in [RecipeId::Exalt, RecipeId::Regal, RecipeId::Essence, RecipeId::Perfect, RecipeId::Chaos] {
            let materiais: Vec<Option<(Material, usize)>> = match id {
                RecipeId::Essence => essencias.iter().cloned().map(Some).collect(),
                RecipeId::Perfect => perfeitas.iter().cloned().map(Some).collect(),
                _ => vec![None],
            };
            if materiais.is_empty() {
                sai(id, false, if id == RecipeId::Essence { "plan.out.noEssence" } else { "plan.out.noPerfect" });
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
                    let motivo = match id {
                        RecipeId::Exalt if raridade != Rarity::Rare => Some("plan.out.needRare"),
                        RecipeId::Regal | RecipeId::Essence if raridade == Rarity::Rare => Some("plan.out.notRare"),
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
                    dentro.push(RecipeSpec { id, restart, essence: material.clone() });
                }
            }
        }
        for (id, motivo) in [
            (RecipeId::Desecration, "plan.out.desecration"),
            (RecipeId::Homogenising, "plan.out.homogenising"),
            (RecipeId::Fracture, "plan.out.fracture"),
        ] {
            sai(id, false, motivo);
        }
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
            let chave = |r: &RecipeResult| (!r.unpriced.is_empty(), !r.complete(), r.mean.unwrap_or(f64::INFINITY));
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
    pub fn measure(&self, policy: &dyn Policy, spec: &RecipeSpec, tier: MatTier, opts: &SimOpts, cancel: &AtomicBool) -> RecipeResult {
        let inicio = Instant::now();
        let mut rng = Rng::new(opts.seed);
        let mut custos: Vec<f64> = Vec::new();
        let mut bases_total = 0u64;
        let mut rodadas = 0u32;
        let mut tally = Tally::default();
        let (mut soma, mut soma2) = (0.0, 0.0);
        let mut erro = f64::INFINITY;
        while rodadas < opts.max_runs {
            if cancel.load(Ordering::Relaxed) || (rodadas >= 1 && inicio.elapsed() > opts.budget) {
                break;
            }
            let craft = self.run_once(policy, spec.restart, &mut rng, opts.max_moves, &mut tally);
            rodadas += 1;
            if craft.finished {
                custos.push(craft.cost);
                bases_total += u64::from(craft.bases);
                soma += craft.cost;
                soma2 += craft.cost * craft.cost;
                for (indice, usos, primeiro) in craft.uses {
                    let passo = &mut tally.steps[indice];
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
                break;
            }
        }
        let chegaram = custos.len() as u32;
        custos.sort_by(f64::total_cmp);
        let quantil = |q: f64| -> Option<f64> {
            (!custos.is_empty()).then(|| custos[((custos.len() as f64 - 1.0) * q).round() as usize])
        };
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
        let mut unpriced: Vec<String> = tally.unpriced.into_iter().collect();
        unpriced.sort();
        RecipeResult {
            spec: spec.clone(),
            tier,
            runs: rodadas,
            finished: chegaram,
            mean: (chegaram > 0).then(|| soma / f64::from(chegaram)),
            median: quantil(0.5),
            p90: quantil(0.9),
            bases: if chegaram > 0 { bases_total as f64 / f64::from(chegaram) } else { 0.0 },
            rel_error: if erro.is_finite() { erro } else { 0.0 },
            unpriced,
            steps,
        }
    }

    /// Um craft, do item colado (ou de uma base nova) até o fim.
    fn run_once(&self, policy: &dyn Policy, restart: bool, rng: &mut Rng, max_moves: u32, tally: &mut Tally) -> Run {
        let mut item = if restart { self.fresh.clone() } else { self.start.clone() };
        let mut run = Run { cost: 0.0, bases: 0, finished: false, uses: Vec::new() };
        if restart {
            run.cost += self.prices.base_price();
            run.bases += 1;
        }
        let Tally { steps: passos, by_key: por_chave, unpriced: sem_cotacao } = tally;
        let mut anota = |chave: String, step: &dyn Fn() -> (Step, Option<f64>), ordem: u32, uses: &mut Vec<(usize, u32, u32)>| {
            let indice = *por_chave.entry(chave).or_insert_with(|| {
                let (step, price) = step();
                passos.push(StepAgg { step, price, total: 0, first_sum: 0.0, seen: 0 });
                passos.len() - 1
            });
            match uses.iter_mut().find(|(i, _, _)| *i == indice) {
                Some((_, n, _)) => *n += 1,
                None => uses.push((indice, 1, ordem)),
            }
            passos[indice].price
        };
        for ordem in 0..max_moves {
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
                    anota("base".to_owned(), &|| (Step::NewBase, Some(self.prices.base_price())), ordem, &mut run.uses);
                }
                Next::Use(mat, omens) => {
                    let novo = match craft::apply(&item, &self.data, mat, &omens, &mut || rng.next_f64()) {
                        craft::ApplyResult::Ok { item, .. } => item,
                        // A receita pediu o que a bancada recusa: é defeito da receita, e o craft conta como não chegou.
                        craft::ApplyResult::Err(_) => break,
                    };
                    item = novo;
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
                                None => {
                                    sem_cotacao.insert(mat.name.clone());
                                }
                            }
                            for omen in &validos {
                                match self.prices.of(omen.name) {
                                    Some(p) => run.cost += p,
                                    None => {
                                        sem_cotacao.insert(omen.name.to_owned());
                                    }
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
        let alvo = result.median.unwrap_or(0.0);
        let mut escolhida = (f64::INFINITY, 1u64);
        for semente in 1..=24u64 {
            let mut rng = Rng::new(semente);
            let craft = self.run_once(&policy, result.spec.restart, &mut rng, max_moves, &mut Tally::default());
            if craft.finished && (craft.cost - alvo).abs() < escolhida.0 {
                escolhida = ((craft.cost - alvo).abs(), semente);
            }
        }
        let mut bench = Bench::with(self.data.clone(), self.start.ilvl);
        bench.pick_base(&self.start.base.name);
        if !result.spec.restart {
            bench.item = self.start.clone();
        }
        let mut rng = Rng::new(escolhida.1);
        for _ in 0..max_moves {
            match policy.next(&bench.item) {
                Next::Done | Next::Stuck => break,
                Next::NewBase => bench.reset(),
                Next::Use(mat, omens) => {
                    if bench.apply(mat, &omens, &mut || rng.next_f64()).is_err() {
                        break;
                    }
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

/// Os acumuladores da medição.
#[derive(Debug, Default)]
struct Tally {
    steps: Vec<StepAgg>,
    /// O passo pela chave (`id do material+presságios`, ou `base`).
    by_key: HashMap<String, usize>,
    unpriced: HashSet<String>,
}

/// Os acumuladores de um passo na medição.
#[derive(Debug)]
struct StepAgg {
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
}

impl<'p> RecipePolicy<'p> {
    /// A receita `id`, com as moedas da versão `tier`. O otimizador usa a do Exalted como reserva.
    pub(crate) fn new(plan: &'p Plan, id: RecipeId, essence: Option<(&'p Material, usize)>, tier: MatTier) -> Self {
        let fresh_ok = (0..plan.targets.len()).all(|i| plan.sources[i].currency || essence.is_some_and(|(_, e)| e == i));
        Self { plan, id, coins: Coins::of(tier, plan.start.ilvl), essence, fresh_ok }
    }

    fn of_spec(plan: &'p Plan, spec: &'p RecipeSpec, tier: MatTier) -> Self {
        Self::new(plan, spec.id, spec.essence.as_ref().map(|(mat, i)| (mat, *i)), tier)
    }

    /// Desistir do item: base nova, quando ela leva ao item; senão, não dá.
    fn give_up(&self) -> Next<'p> {
        if self.fresh_ok { Next::NewBase } else { Next::Stuck }
    }

    /// Tirar o lixo de um item mágico: Annulment uma vez por lixo, ou base nova, o que custar menos. Empate: Annulment
    /// (não gasta base à toa).
    fn reroll(&self, junk: usize) -> Next<'p> {
        if junk == 0 {
            return self.give_up();
        }
        let base = self.plan.prices.base_price();
        match self.plan.prices.of(&self.coins.annul.name) {
            Some(preco) if preco * junk as f64 <= base || !self.fresh_ok => Next::Use(self.coins.annul, Vec::new()),
            None if !self.fresh_ok => Next::Use(self.coins.annul, Vec::new()),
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
        let abertos: Vec<Side> = SIDES.iter().copied().filter(|&lado| precisa[side_index(lado)] > 0 && livre[side_index(lado)] > 0).collect();
        match abertos[..] {
            [lado] => {
                let outro = side_index(lado.other());
                let omens = if livre[outro] > 0 { vec![side_omen(craft::Action::Exalt, lado)] } else { Vec::new() };
                Some(Next::Use(self.coins.exalt, omens))
            }
            [_, _] => Some(Next::Use(self.coins.exalt, Vec::new())),
            _ => Some(self.give_up()),
        }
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
                        if tomada || (bons == 0 && outros) {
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
            // Exaltar o que falta e Mágico e Regal: o mesmo caminho, que no raro é o mesmo acabamento.
            _ => match item.rarity {
                Rarity::Normal => Next::Use(self.coins.transmute, Vec::new()),
                Rarity::Magic => self.magic(item, &look),
                Rarity::Rare => self.finish(item, &look, None).unwrap_or(Next::Done),
            },
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::craft::currency;
    use crate::craft_odds;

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
        let spec = RecipeSpec { id: RecipeId::Regal, restart: false, essence: None };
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
        rank(&mut resultados);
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
        rank(&mut lista);
        assert!(lista[0].unpriced.len() < lista[1].unpriced.len(), "a incompleta vai para o fim");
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
        let spec = RecipeSpec { id: RecipeId::Regal, restart: false, essence: None };
        let r = plan.simulate(&spec, &rapido(), &AtomicBool::new(false));
        assert!(r.bases < 0.01, "base cara: não recomeça ({})", r.bases);
        assert!(r.steps.iter().any(|s| matches!(&s.step, Step::Use { mat, .. } if mat.id == "annul")));
        // Sem valor: recomeça no lugar do Annulment, e as bases aparecem.
        let plan = Plan::new(data.clone(), base_branca(&data, 82), alvos, precos());
        let r = plan.simulate(&spec, &rapido(), &AtomicBool::new(false));
        assert!(r.bases > 0.5, "base sem valor: recomeça ({})", r.bases);
        assert!(r.unpriced.is_empty());
    }
}
