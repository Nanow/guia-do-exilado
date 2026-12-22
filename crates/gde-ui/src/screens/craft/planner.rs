//! O Planejador — a subaba ao lado da Bancada (docs/ESTUDO_PLANEJADOR_CRAFT.md; canvas "Craft — Planejador").
//!
//! O ponto de partida é sempre o item colado: o botão Colar e o Ctrl+V da subaba leem a área de transferência **uma vez
//! por clique ou tecla do jogador**, com o Guia em foco (docs/POLITICAS_GGG.md). O jogador marca o que quer no item (os
//! modificadores do item colado com um clique, os outros pela busca), diz o preço da base se ela tiver um, e aperta
//! Calcular. As receitas da Etapa 1 rodam uma por vez fora da interface ([`Job`]); por último, o otimizador da Etapa 2
//! acha o melhor caminho. Os preços são as cotações que a bancada já tem: o planejador não faz consulta nova.
//!
//! As contas são do `gde_core` ([`craft_plan`], [`craft_optimizer`], [`craft_paste`]); aqui fica o que se vê.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use iced::border::Radius;
use iced::widget::{button, column, container, row, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{self, Action, CraftMod, CraftRow, Effect, MatTier, Material, Rarity, Side, TierMap};
use gde_core::craft::bench::Bench;
use gde_core::craft::optimizer::{self as craft_optimizer, BestPath, Facts, Level, OptError, OptOpts, PathStep};
use gde_core::craft::paste::{self as craft_paste, PasteError, Pasted};
use gde_core::craft::plan::{
    self as craft_plan, MaterialGroup, OutOfScope, Plan, PlanMaterial, PriceBook, RecipeId, RecipeResult, RecipeSpec, SimOpts, Step, Target, TargetOption,
    DEFAULT_OFF, STANDARD_ONLY, WITHIN,
};
use gde_core::craft::slots::{Outline, Source, StepKind};
use gde_core::craft::prices::CraftPrices;
use gde_core::data::NameKind;
use gde_core::{Dictionary, GameView};

use super::{
    amount, base_name, frame, mat_name, mod_lang, named_icon, note, orb_word, panel_title, shown, tag_chips, Choice, Message as Up, Money, Unit,
};
use crate::motion::{self, Look, Pace};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

mod guide;

/// A largura da coluna da esquerda (o item colado e o que você quer), em pixels do desenho.
const LEFT_WIDTH: f32 = 400.0;
/// As colunas de número da tabela das receitas.
const NUMBER_COL: f32 = 84.0;
const BASES_COL: f32 = 56.0;
const RANK_COL: f32 = 24.0;
/// Quantos tipos a busca "Adicionar modificador" mostra de uma vez.
const SEARCH_MAX: usize = 8;
/// O medido e o calculado do melhor caminho estão "perto" até esta diferença (0,15 = 15%).
const NEAR_GAP: f64 = 0.15;
/// O melhor caminho é "longo" acima destes passos em média: a tela avisa antes de o jogador começar.
const LONG_PATH: f64 = 200.0;

/// O que a subaba mostra: o plano guiado (o padrão, para quem chega: três passos e um plano só) ou a tela completa,
/// com as abas Receitas e Melhor caminho.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Guided,
    Recipes,
    Best,
}

/// Os três passos do plano guiado, na ordem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    Paste,
    Targets,
    Plan,
}

impl View {
    /// As abas da tela completa.
    const ALL: [Self; 2] = [Self::Recipes, Self::Best];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Guided => "plan.tab.guided",
            Self::Recipes => "plan.tab.recipes",
            Self::Best => "plan.tab.best",
        }
    }
}

/// "≈ 34 passos" (e "≈ 1 passo").
fn moves_text(dict: Dictionary, moves: f64) -> String {
    let n = amount(dict, moves);
    if n == "1" { dict.t("plan.movesOne") } else { dict.tp("plan.movesN", &[("n", &n)]) }
}

/// "34 passos" (e "1 passo"), para dentro de uma frase.
fn steps_text(dict: Dictionary, moves: f64) -> String {
    let n = amount(dict, moves);
    if n == "1" { dict.t("plan.stepsOne") } else { dict.tp("plan.stepsN", &[("n", &n)]) }
}

/// Quanto um passo é usado por craft: "≈ 3,2 usos por craft"; abaixo de um, "1 uso a cada 2 crafts".
fn uses_text(dict: Dictionary, per_run: f64) -> String {
    if per_run > 0.0 && per_run < 0.95 {
        let cada = (1.0 / per_run).round().max(2.0);
        return dict.tp("plan.usesRare", &[("n", &format!("{cada:.0}"))]);
    }
    let n = amount(dict, per_run);
    if n == "1" { dict.t("plan.usesOne") } else { dict.tp("plan.uses", &[("n", &n)]) }
}

#[derive(Debug, Clone)]
pub enum Message {
    /// O botão Colar (ou o Ctrl+V da subaba): a raiz lê a área de transferência uma vez.
    Paste,
    /// O texto lido (`None` = a área de transferência não tinha texto).
    Pasted(Option<String>),
    /// Abre ou encolhe o "Ponto de partida".
    ToggleStart,
    /// Um clique num modificador do item colado: vira alvo, ou deixa de ser.
    ToggleMod(usize),
    /// O tier mínimo de um alvo (`None` = qualquer tier).
    Tier(usize, Option<u32>),
    Remove(usize),
    Query(String),
    /// Um tipo da busca vira alvo (a chave de `craft::mod_type`).
    Add(String),
    BasePrice(String),
    /// O preço digitado de um material sem cotação (nome em inglês, texto do campo).
    Typed(String, String),
    Calc,
    Cancel,
    /// Abre ou fecha a lista "Materiais na conta".
    ToggleMaterials,
    /// Marca ou desmarca um material da lista (o nome em inglês).
    Material(String),
    View(View),
    /// Quanto o melhor caminho mostrado pode arriscar.
    Level(Level),
    /// Abre ou fecha os passos de uma receita (pela chave dela).
    Open(String),
    /// "Abrir na bancada": um craft de exemplo da receita, com o histórico.
    Example(String),
    /// Uma conta feita fora da interface voltou (`None` = a thread não rodou).
    Finished(u64, Option<Outcome>),
    /// Plano guiado: ir a um dos três passos.
    Stage(Stage),
    /// Plano guiado: "Aceito arriscar para terminar" (ou voltar ao plano sem risco).
    Risk(bool),
    /// Plano guiado: marca ou desmarca um passo como feito (a posição no roteiro).
    Done(usize),
    /// Plano guiado, arriscando: o jogador diz o que saiu (0 = deu certo; depois, os "se" do passo, a partir de 1).
    Outcome(usize),
    /// Plano guiado: cola um anel de exemplo, para quem ainda não tem item.
    PasteExample,
    /// Plano guiado: um tipo da lista por assunto vira alvo, ou deixa de ser (a chave de `craft::mod_type`).
    Pick(String),
    /// Plano guiado: marca um material que destrava um alvo e refaz a conta (o nome em inglês).
    Unlock(String),
}

/// O que uma conta fora da interface devolve.
#[derive(Debug, Clone)]
pub enum Outcome {
    Recipe(Box<RecipeResult>),
    Best(Level, Result<Box<BestPath>, OptError>),
    Example(Box<Bench>),
}

/// Uma conta a fazer.
#[derive(Debug, Clone)]
enum Work {
    Recipe(Box<RecipeSpec>),
    /// O melhor caminho de um nível de risco.
    Best(Level),
    Example(Box<RecipeResult>),
}

/// Uma conta para a raiz rodar fora da interface ([`crate::net_task::blocking`]). Uma por vez: a próxima sai quando a
/// anterior volta.
#[derive(Debug)]
pub struct Job {
    gen: u64,
    plan: Arc<Plan>,
    cancel: Arc<AtomicBool>,
    work: Work,
}

impl Job {
    /// Faz a conta (na thread de fora) e devolve a mensagem da tela.
    pub fn run(self) -> Up {
        self.run_with(&SimOpts::default(), &OptOpts::default())
    }

    /// A conta com outros limites. Os testes da tela pedem uma curta: eles só conferem que ela volta e desenha, e a do
    /// jogador (até 4.000 crafts), compilada sem otimização como nos testes, gastava 15 s de processador num teste só.
    pub(crate) fn run_with(self, sim: &SimOpts, opt: &OptOpts) -> Up {
        let out = match self.work {
            Work::Recipe(spec) => Outcome::Recipe(Box::new(self.plan.simulate(&spec, sim, &self.cancel))),
            Work::Best(level) => {
                let opt = OptOpts { level, ..*opt };
                Outcome::Best(level, craft_optimizer::best_path(&self.plan, &opt, &self.cancel).map(Box::new))
            }
            Work::Example(result) => Outcome::Example(Box::new(self.plan.example(&result, sim.max_moves))),
        };
        Up::Plan(Message::Finished(self.gen, Some(out)))
    }

    /// A mensagem de quando a thread nem começou.
    pub fn lost(&self) -> Up {
        Up::Plan(Message::Finished(self.gen, None))
    }
}

/// O que o planejador pede à tela do Craft.
#[derive(Debug)]
pub enum Act {
    None,
    /// Ler a área de transferência (um clique ou um Ctrl+V do jogador).
    Paste,
    Work(Job),
    /// Pôr este craft de exemplo na bancada, com os alvos (as chaves de `craft::mod_type`).
    Bench(Box<Bench>, Vec<String>),
}

/// A conta em andamento.
#[derive(Debug)]
struct Run {
    gen: u64,
    cancel: Arc<AtomicBool>,
    plan: Arc<Plan>,
    queue: VecDeque<Work>,
    total: usize,
    current: Option<Work>,
}

#[derive(Debug, Default)]
pub struct Planner {
    pasted: Option<Pasted>,
    /// Os tiers da classe do item colado.
    tiers: TierMap,
    /// Os tipos que o item colado pode ter, para a busca.
    options: Vec<TargetOption>,
    /// Por que o último Colar não serviu: a chave e a classe (no `NoCraftData`).
    paste_error: Option<(&'static str, String)>,
    start_closed: bool,
    targets: Vec<Target>,
    query: String,
    base_text: String,
    /// Os preços digitados dos materiais sem cotação: nome em inglês e o texto do campo.
    typed: Vec<(String, String)>,
    /// O que a conta pode usar para o item colado e estes alvos ("Materiais na conta").
    materials: Vec<PlanMaterial>,
    /// Os materiais que o jogador mudou do padrão (o nome em inglês, em minúsculas). O padrão marca tudo menos o
    /// [`DEFAULT_OFF`]; a escolha fica até fechar o app, como os preços digitados.
    flipped: Vec<String>,
    materials_open: bool,
    view: View,
    open: Option<String>,
    gen: u64,
    run: Option<Run>,
    /// O plano da última conta (o "Abrir na bancada" usa).
    plan: Option<Arc<Plan>>,
    results: Vec<RecipeResult>,
    outs: Vec<OutOfScope>,
    /// O melhor caminho de cada nível de risco, na ordem em que as contas chegam.
    best: Vec<(Level, Result<BestPath, OptError>)>,
    /// O nível mostrado é o "mais rápido" (o que aposta); o padrão é o de risco limitado.
    fastest: bool,
    /// Os alvos ou os preços mudaram depois da última conta.
    stale: bool,
    /// Um aviso da última conta (cancelada, item já pronto).
    note: Option<&'static str>,
    /// Modo captura (`GDE_SECTION=planner-calc`): calcular quando as cotações chegarem e abrir a primeira receita.
    demo: bool,
    /// Plano guiado: o passo que o jogador pediu para ver (`None` = o que o estado pede; [`Planner::stage`]).
    stage: Option<Stage>,
    /// Plano guiado: o jogador aceitou arriscar para terminar.
    risk: bool,
    /// Plano guiado: os passos do roteiro marcados como feitos (as posições). Vale até a próxima conta.
    done: Vec<usize>,
    /// Plano guiado, arriscando: o que o jogador disse que saiu no passo de agora ([`Message::Outcome`]).
    outcome: Option<usize>,
}

/// A chave de uma receita na tela (a ordem muda enquanto as contas chegam).
fn recipe_key(spec: &RecipeSpec) -> String {
    let essence = spec.essence.as_ref().map(|(mat, _)| mat.id.as_str()).unwrap_or_default();
    format!("{:?}|{}|{essence}|{}", spec.id, spec.restart, spec.homo)
}

/// Um número digitado ("1,5" ou "1.5"), maior ou igual a zero.
fn parse_price(text: &str) -> Option<f64> {
    let value: f64 = text.trim().replace(',', ".").parse().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

/// O texto de um campo de preço: só algarismos e um separador.
fn price_chars(text: &str) -> String {
    let mut seen = false;
    text.chars()
        .filter(|c| {
            if c.is_ascii_digit() {
                return true;
            }
            if (*c == ',' || *c == '.') && !seen {
                seen = true;
                return true;
            }
            false
        })
        .take(10)
        .collect()
}

impl Planner {
    /// A subaba responde a uma mensagem. `prices` são as cotações que a bancada já tem.
    pub fn update(&mut self, message: Message, view: GameView<'_>, prices: Option<&CraftPrices>) -> Act {
        match message {
            Message::Paste => return Act::Paste,
            Message::Pasted(text) => {
                // No plano guiado com uma conta feita, colar de novo um item da mesma classe continua o plano dali.
                let again = self.view == View::Guided && self.plan.is_some();
                self.paste(text, view);
                if again && self.can_calc() {
                    return self.calc(prices);
                }
            }
            Message::ToggleStart => self.start_closed = !self.start_closed,
            Message::ToggleMod(index) => self.toggle_mod(index),
            Message::Tier(index, tier) => {
                if let Some(target) = self.targets.get_mut(index) {
                    target.min_tier = tier;
                    self.targets_changed();
                }
            }
            Message::Remove(index) => {
                if index < self.targets.len() {
                    self.targets.remove(index);
                    self.targets_changed();
                }
            }
            Message::Query(query) => self.query = query,
            Message::Add(kind) => {
                if !self.targets.iter().any(|t| t.kind == kind) {
                    self.targets.push(Target::new(kind, None));
                    self.query.clear();
                    self.targets_changed();
                }
            }
            Message::BasePrice(value) => {
                self.base_text = price_chars(&value);
                self.touched();
            }
            Message::Typed(name, value) => {
                let value = price_chars(&value);
                match self.typed.iter_mut().find(|(n, _)| *n == name) {
                    Some(slot) => slot.1 = value,
                    None => self.typed.push((name, value)),
                }
                self.touched();
            }
            Message::Calc => return self.calc(prices),
            Message::Cancel => {
                if let Some(run) = self.run.take() {
                    run.cancel.store(true, Ordering::Relaxed);
                    self.note = Some("plan.cancelled");
                }
            }
            Message::ToggleMaterials => self.materials_open = !self.materials_open,
            Message::Material(name) => {
                let name = name.to_lowercase();
                match self.flipped.iter().position(|n| *n == name) {
                    Some(at) => {
                        self.flipped.remove(at);
                    }
                    None => self.flipped.push(name),
                }
                self.touched();
            }
            Message::View(pane) => self.view = pane,
            Message::Level(level) => self.fastest = level == Level::Fastest,
            Message::Open(key) => {
                self.open = if self.open.as_deref() == Some(key.as_str()) { None } else { Some(key) };
            }
            Message::Example(key) => return self.example(&key),
            Message::Finished(gen, out) => return self.finished(gen, out),
            Message::Stage(stage) => self.stage = Some(stage),
            Message::Risk(on) => {
                self.risk = on;
                self.outcome = None;
            }
            Message::Done(step) => match self.done.iter().position(|d| *d == step) {
                Some(at) => {
                    self.done.remove(at);
                }
                None => self.done.push(step),
            },
            Message::Outcome(which) => self.outcome = (self.outcome != Some(which)).then_some(which),
            Message::PasteExample => self.paste_example(view),
            Message::Pick(kind) => {
                match self.targets.iter().position(|t| t.kind == kind) {
                    Some(at) => {
                        self.targets.remove(at);
                    }
                    None => self.targets.push(Target::new(kind, None)),
                }
                self.targets_changed();
            }
            Message::Unlock(name) => {
                if !self.material_on(&name) {
                    let name = name.to_lowercase();
                    match self.flipped.iter().position(|n| *n == name) {
                        Some(at) => {
                            self.flipped.remove(at);
                        }
                        None => self.flipped.push(name),
                    }
                }
                return self.calc(prices);
            }
        }
        Act::None
    }

    /// Uma conta está rodando.
    pub fn busy(&self) -> bool {
        self.run.is_some()
    }

    /// A chave da primeira receita da tabela, para os testes da tela do Craft.
    #[cfg(test)]
    pub(crate) fn first_recipe_key(&self) -> Option<String> {
        self.results.first().map(|r| recipe_key(&r.spec))
    }

    fn paste(&mut self, text: Option<String>, view: GameView<'_>) {
        let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
            self.paste_error = Some(("plan.paste.empty", String::new()));
            return;
        };
        match craft_paste::read(&text, &view.data.names_reverse) {
            Err(err) => {
                let class = if let PasteError::NoCraftData(class) = &err { class.clone() } else { String::new() };
                self.paste_error = Some((err.key(), class));
            }
            Ok(pasted) => self.take(pasted),
        }
    }

    /// O item colado vira o ponto de partida: as contas de antes saem. Os alvos também, menos quando o item é da mesma
    /// classe do anterior: aí ficam os que ele ainda pode ter (é o "cole de novo" depois de um passo do plano).
    fn take(&mut self, pasted: Pasted) {
        if let Some(run) = self.run.take() {
            run.cancel.store(true, Ordering::Relaxed);
        }
        let same = self.pasted.as_ref().is_some_and(|old| old.item.slug == pasted.item.slug);
        let kept = if same { std::mem::take(&mut self.targets) } else { Vec::new() };
        self.tiers = craft::tier_map(&pasted.data);
        self.options = craft_plan::target_options(&pasted.data, pasted.item.ilvl);
        self.pasted = Some(pasted);
        self.paste_error = None;
        self.start_closed = false;
        let fits = |target: &Target| {
            self.options.iter().any(|o| o.kind == target.kind)
                || self.pasted.as_ref().is_some_and(|p| p.item.mods.iter().any(|m| craft::mod_type(&m.row) == target.kind))
        };
        self.targets = kept.into_iter().filter(fits).collect();
        self.refresh_materials();
        self.query.clear();
        self.plan = None;
        self.results.clear();
        self.outs.clear();
        self.best.clear();
        self.open = None;
        self.stale = false;
        self.note = None;
        self.stage = None;
        self.done.clear();
        self.outcome = None;
    }

    /// O anel de exemplo do plano guiado: uma base branca, copiada como o jogo copia, para quem ainda não tem item.
    fn paste_example(&mut self, view: GameView<'_>) {
        let Some(data) = craft::class_data("Rings") else { return };
        let mut bench = Bench::with(data, gde_core::craft::bench::DEFAULT_ILVL);
        bench.pick_base("Ruby Ring");
        self.paste(Some(bench.copy_text()), view);
    }

    /// O nível de risco do melhor caminho mostrado.
    fn level(&self) -> Level {
        if self.fastest { Level::Fastest } else { Level::Limited }
    }

    /// O melhor caminho de um nível, quando a conta dele já chegou.
    fn best_of(&self, level: Level) -> Option<&Result<BestPath, OptError>> {
        self.best.iter().find(|(l, _)| *l == level).map(|(_, best)| best)
    }

    /// Só para a captura de tela (`GDE_SECTION`, ver `State::from_env` do Craft): cola o texto, pede o primeiro
    /// modificador do item e um tipo que falta e, com `calc`, faz as contas aqui mesmo, na thread da chamada.
    pub fn demo(&mut self, text: &str, calc: bool, best: bool) {
        let Ok(pasted) = craft_paste::read(text, &gde_core::data::ReverseNames::default()) else { return };
        self.take(pasted);
        self.toggle_mod(0);
        if let Some(kind) = self.missing_kind() {
            self.targets.push(Target::new(kind, None));
            self.refresh_materials();
        }
        self.materials_open = true;
        self.view = if best { View::Best } else { View::Recipes };
        // A conta espera as cotações do poe.ninja, que a aba pede ao abrir ([`Planner::wants_demo_calc`]).
        self.demo = calc;
    }

    /// Só para a captura de tela: mostra o plano guiado (com `risk`, o "Aceito arriscar") no lugar da tela completa.
    pub fn demo_guide(&mut self, risk: bool) {
        self.view = View::Guided;
        self.risk = risk;
    }

    /// A captura pediu a conta e ela ainda não foi feita: a tela do Craft chama quando as cotações chegam.
    pub fn wants_demo_calc(&self) -> bool {
        self.demo && self.results.is_empty() && self.run.is_none() && self.plan.is_none()
    }

    /// Um tipo que o item colado não tem, de uma família que ele não tem, num lado com lugar e que sai das moedas.
    fn missing_kind(&self) -> Option<String> {
        let item = &self.pasted.as_ref()?.item;
        let room = |side: Side| item.mods.iter().filter(|m| m.row.gen == side).count() < craft::side_cap(&item.base, side, Rarity::Rare);
        self.options
            .iter()
            .find(|o| o.currency && room(o.side) && item.mods.iter().all(|m| m.row.fam != o.fam))
            .map(|o| o.kind.clone())
    }

    fn toggle_mod(&mut self, index: usize) {
        let Some(m) = self.pasted.as_ref().and_then(|p| p.item.mods.get(index)) else { return };
        if craft_paste::is_unknown(&m.row) || m.unrevealed {
            return;
        }
        let kind = craft::mod_type(&m.row).into_owned();
        if let Some(at) = self.targets.iter().position(|t| t.kind == kind) {
            self.targets.remove(at);
        } else {
            let target = Target::of_row(&m.row, &self.tiers);
            self.targets.push(target);
        }
        self.targets_changed();
    }

    /// Os alvos, os preços ou os materiais marcados mudaram: a conta que está na tela é de antes.
    fn touched(&mut self) {
        self.stale = !self.results.is_empty() || !self.best.is_empty();
    }

    /// Os alvos mudaram: a lista dos materiais segue, e a conta fica velha.
    fn targets_changed(&mut self) {
        self.refresh_materials();
        self.touched();
    }

    /// Refaz a lista "Materiais na conta" para o item colado e os alvos de agora.
    fn refresh_materials(&mut self) {
        self.materials = match &self.pasted {
            Some(pasted) => craft_plan::plan_materials(&pasted.data, &pasted.item, &self.targets),
            None => Vec::new(),
        };
    }

    /// O material (nome em inglês) está marcado: entra na conta.
    fn material_on(&self, name: &str) -> bool {
        let name = name.to_lowercase();
        let default_off = DEFAULT_OFF.iter().any(|n| n.eq_ignore_ascii_case(&name));
        default_off == self.flipped.contains(&name)
    }

    /// Os materiais desmarcados, para a conta ([`Plan::with_off`]).
    fn off(&self) -> Vec<String> {
        let mut off: Vec<String> =
            DEFAULT_OFF.iter().map(|n| n.to_lowercase()).chain(self.flipped.iter().cloned()).filter(|n| !self.material_on(n)).collect();
        off.sort();
        off.dedup();
        off
    }

    fn base_price(&self) -> Option<f64> {
        parse_price(&self.base_text)
    }

    fn typed_prices(&self) -> HashMap<String, f64> {
        self.typed.iter().filter_map(|(name, value)| Some((name.to_lowercase(), parse_price(value)?))).collect()
    }

    /// O que impede a conta (alvo impossível, família repetida...).
    fn problems(&self) -> Vec<craft_plan::Problem> {
        match &self.pasted {
            Some(pasted) => craft_plan::check(&pasted.data, &pasted.item.base, pasted.item.ilvl, &self.targets),
            None => Vec::new(),
        }
    }

    fn can_calc(&self) -> bool {
        self.pasted.is_some() && !self.targets.is_empty() && self.run.is_none() && self.problems().is_empty()
    }

    fn calc(&mut self, prices: Option<&CraftPrices>) -> Act {
        if !self.can_calc() {
            return Act::None;
        }
        let Some(pasted) = &self.pasted else { return Act::None };
        let book = PriceBook { quotes: prices.cloned().unwrap_or_default(), typed: self.typed_prices(), base: self.base_price() };
        let plan = Plan::new(pasted.data.clone(), pasted.item.clone(), self.targets.clone(), book).with_off(self.off());
        self.results.clear();
        self.outs.clear();
        self.best.clear();
        self.open = None;
        self.stale = false;
        self.note = None;
        self.stage = None;
        self.done.clear();
        self.outcome = None;
        if plan.already_done() {
            self.plan = None;
            self.note = Some("plan.alreadyDone");
            return Act::None;
        }
        let (specs, outs) = plan.recipes();
        self.outs = outs;
        let mut queue: VecDeque<Work> = specs.into_iter().map(|spec| Work::Recipe(Box::new(spec))).collect();
        queue.extend(Level::ALL.map(Work::Best));
        let plan = Arc::new(plan);
        self.plan = Some(Arc::clone(&plan));
        self.start(plan, queue)
    }

    fn start(&mut self, plan: Arc<Plan>, queue: VecDeque<Work>) -> Act {
        self.gen += 1;
        let total = queue.len();
        self.run = Some(Run { gen: self.gen, cancel: Arc::new(AtomicBool::new(false)), plan, queue, total, current: None });
        self.next_job()
    }

    fn next_job(&mut self) -> Act {
        let Some(run) = &mut self.run else { return Act::None };
        match run.queue.pop_front() {
            Some(work) => {
                run.current = Some(work.clone());
                Act::Work(Job { gen: run.gen, plan: Arc::clone(&run.plan), cancel: Arc::clone(&run.cancel), work })
            }
            None => {
                self.run = None;
                Act::None
            }
        }
    }

    fn example(&mut self, key: &str) -> Act {
        if self.run.is_some() {
            return Act::None;
        }
        let (Some(plan), Some(result)) = (&self.plan, self.results.iter().find(|r| recipe_key(&r.spec) == key)) else {
            return Act::None;
        };
        let work = Work::Example(Box::new(result.clone()));
        self.start(Arc::clone(plan), VecDeque::from([work]))
    }

    fn finished(&mut self, gen: u64, out: Option<Outcome>) -> Act {
        if self.run.as_ref().map(|run| run.gen) != Some(gen) {
            return Act::None;
        }
        match out {
            Some(Outcome::Recipe(result)) => {
                self.results.push(*result);
                craft_plan::rank(&mut self.results);
                if self.demo {
                    self.open = self.results.first().map(|r| recipe_key(&r.spec));
                }
            }
            Some(Outcome::Best(level, best)) => {
                self.best.retain(|(l, _)| *l != level);
                self.best.push((level, best.map(|b| *b)));
            }
            Some(Outcome::Example(bench)) => {
                self.run = None;
                let kinds = self.plan.as_ref().map(|plan| plan.targets.iter().map(|t| t.kind.clone()).collect::<Vec<_>>()).unwrap_or_default();
                return Act::Bench(bench, kinds);
            }
            None => {}
        }
        self.next_job()
    }

    /// Os materiais sem cotação da última conta, pelo nome em inglês, sem repetir.
    fn unpriced(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        let best = self.best.iter().filter_map(|(_, b)| b.as_ref().ok()).filter_map(|b| b.measured.as_ref());
        let lists = self.results.iter().map(|r| &r.unpriced).chain(best.map(|m| &m.unpriced));
        for name in lists.flatten() {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                names.push(name.clone());
            }
        }
        // O que o jogador já digitou fica na lista mesmo depois de a conta usar o preço.
        for (name, _) in &self.typed {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                names.push(name.clone());
            }
        }
        names
    }

    // ───────────────────────────── o desenho ─────────────────────────────

    pub fn view<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        let mut title = Column::new()
            .spacing(theme.px(2.0))
            .push(text(dict.t("plan.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE));
        if theme.room() >= 0.97 {
            title = title.push(text(dict.t("plan.intro")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED));
        }
        // À direita do título: os três passos (no plano guiado) e a troca entre o plano guiado e a tela completa.
        let guided = self.view == View::Guided;
        let switch = widgets::filter_pills(
            theme,
            vec![
                (dict.t("plan.tab.guided"), Up::Plan(Message::View(View::Guided))),
                (dict.t("plan.tab.all"), Up::Plan(Message::View(View::Recipes))),
            ],
            Some(usize::from(!guided)),
        );
        let mut tools = Row::new().spacing(theme.px(16.0)).align_y(iced::Alignment::Center);
        if guided {
            tools = tools.push(self.stepper(theme, dict));
        }
        let top = row![container(title).width(Length::Fill), tools.push(switch)].spacing(theme.px(16.0)).align_y(iced::Alignment::End);
        let head = container(top).padding(Padding {
            top: theme.px(10.0),
            right: theme.px(super::SIDE),
            bottom: theme.px(12.0),
            left: theme.px(super::LEFT),
        });
        let body: Element<'a, Up> = if guided {
            self.guide(theme, dict, pace, view, prices, unit)
        } else {
            let left = scrollable(
                column![self.start_panel(theme, dict, view), self.targets_panel(theme, dict, pace, view, prices, unit)]
                    .spacing(theme.px(16.0))
                    .padding(Padding { right: theme.px(10.0), ..Padding::ZERO }),
            )
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .width(Length::Fixed(theme.px(LEFT_WIDTH)))
            .height(Length::Fill);
            row![left, self.results_panel(theme, dict, pace, view, prices, unit)].spacing(theme.px(16.0)).height(Length::Fill).into()
        };
        column![
            head,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            container(body).height(Length::Fill).padding(Padding {
                top: theme.px(14.0),
                right: theme.px(super::SIDE),
                bottom: 0.0,
                left: theme.px(super::SIDE),
            }),
            container(self.quotes(theme, dict, prices)).padding(Padding::from([theme.px(12.0), theme.px(super::SIDE)])),
        ]
        .height(Length::Fill)
        .into()
    }

    /// "Ponto de partida": o item colado, que encolhe numa linha, e o botão Colar.
    fn start_panel<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Up> {
        let lang = mod_lang(view);
        let chevron = if self.start_closed { Icon::ChevronRight } else { Icon::ChevronDown };
        let name: Element<'a, Up> = match &self.pasted {
            Some(pasted) => {
                let item = &pasted.item;
                let base = base_name(view, &item.base.name, &item.base.pt);
                let facts = dict.tp("plan.startLine", &[("rarity", &rarity_word(dict, item.rarity)), ("ilvl", &item.ilvl.to_string())]);
                row![
                    text(base).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
                    text(format!("· {facts}")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center)
                .wrap()
                .into()
            }
            None => text(dict.t("plan.noItem")).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TEXT_2).into(),
        };
        let label = column![eyebrow(theme, dict.t("plan.start"), tk::MUTED), name].spacing(theme.px(2.0)).width(Length::Fill);
        let toggle = button(
            row![widgets::glyph(theme, chevron, theme.px(14.0), tk::MUTED), label]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(6.0)]))
        .on_press(Up::Plan(Message::ToggleStart))
        .style(|_, status| button::Style {
            background: Touch::of(status).lit().then_some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
            text_color: tk::TEXT,
            border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
            ..Default::default()
        });
        let paste = widgets::hint(
            theme,
            widgets::small_action_btn(theme, Icon::Copy, dict.t("plan.paste"), Up::Plan(Message::Paste)),
            dict.t("plan.pasteTip"),
            iced::widget::tooltip::Position::Top,
        );
        let top = row![toggle, paste].spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
        let mut parts = Column::new().push(container(top).padding(Padding::from([theme.px(8.0), theme.px(10.0)])));
        if let Some((key, class)) = &self.paste_error {
            let class = view.game_name(class, Some(NameKind::Classes));
            let why = container(note(theme, dict.tp(key, &[("class", &class)]), tk::WARN))
                .padding(Padding { top: 0.0, right: theme.px(16.0), bottom: theme.px(10.0), left: theme.px(16.0) });
            parts = parts.push(why);
        }
        if !self.start_closed {
            let mut body = Column::new().spacing(theme.px(10.0));
            match &self.pasted {
                Some(pasted) => {
                    body = body.push(self.item_art(theme, view, pasted));
                    body = body.push(self.item_mods(theme, dict, lang, pasted));
                    for line in self.item_notes(dict, pasted) {
                        body = body.push(note(theme, line, tk::MUTED));
                    }
                }
                None => {
                    body = body
                        .push(line(theme, dict.t("plan.emptyHelp1"), tk::TEXT_2))
                        .push(note(theme, dict.t("plan.emptyHelp2"), tk::MUTED))
                        .push(note(theme, dict.t("plan.emptyHelp3"), tk::MUTED));
                }
            }
            body = body.push(note(theme, dict.t("plan.howTo"), tk::MUTED));
            parts = parts
                .push(widgets::hairline(tk::LINE))
                .push(container(body).padding(Padding { top: theme.px(12.0), right: theme.px(16.0), bottom: theme.px(14.0), left: theme.px(16.0) }));
        }
        card(parts)
    }

    /// A arte da base e as propriedades dela, no idioma do jogo.
    fn item_art<'a>(&'a self, theme: Theme, view: GameView<'_>, pasted: &'a Pasted) -> Element<'a, Up> {
        let base = &pasted.item.base;
        let props = if view.names == gde_core::config::GameNames::Pt && !base.pt_props.is_empty() { &base.pt_props } else { &base.props };
        let mut facts = Column::new().spacing(theme.px(1.0)).width(Length::Fill);
        for prop in props {
            facts = facts.push(note(theme, prop.clone(), tk::TEXT_2));
        }
        if !base.req.is_empty() {
            facts = facts.push(note(theme, base.req.clone(), tk::MUTED));
        }
        let mut line = Row::new().spacing(theme.px(14.0)).align_y(iced::Alignment::Center);
        if let Some(handle) = crate::game_icons::by_path(&base.img) {
            line = line.push(
                container(iced::widget::image(handle).content_fit(iced::ContentFit::ScaleDown))
                    .max_width(theme.px(54.0))
                    .max_height(theme.px(84.0)),
            );
        }
        line.push(facts).into()
    }

    /// Os modificadores do item colado, por lado: um clique pede o modificador como alvo.
    fn item_mods<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang, pasted: &'a Pasted) -> Element<'a, Up> {
        let item = &pasted.item;
        let mut list = Column::new();
        for (side, head) in [(Side::Prefix, "craft.prefixes"), (Side::Suffix, "craft.suffixes")] {
            let max = craft::side_cap(&item.base, side, item.rarity);
            let mods: Vec<(usize, &CraftMod)> = item.mods.iter().enumerate().filter(|(_, m)| m.row.gen == side).collect();
            let count = dict.tp("plan.sideCount", &[("n", &mods.len().to_string()), ("max", &max.to_string())]);
            list = list.push(side_head(theme, dict.t(head), count));
            if mods.is_empty() {
                list = list.push(container(note(theme, dict.t("plan.noMods"), tk::MUTED)).padding(Padding::from([theme.px(5.0), 0.0])));
            }
            for (index, m) in mods {
                list = list.push(self.item_mod(theme, dict, lang, index, m));
            }
        }
        list.push(container(note(theme, dict.t("plan.clickHint"), tk::MUTED)).padding(Padding { top: theme.px(6.0), ..Padding::ZERO })).into()
    }

    fn item_mod<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang, index: usize, m: &'a CraftMod) -> Element<'a, Up> {
        let unknown = craft_paste::is_unknown(&m.row);
        let target = !unknown && self.targets.iter().any(|t| t.accepts(&m.row, &self.tiers));
        let wanted = !unknown && self.targets.iter().any(|t| t.kind == craft::mod_type(&m.row));
        let mut tag = if unknown {
            dict.t("plan.tagUnknown")
        } else {
            let tier = format!("T{}", craft::tier_of(&self.tiers, &m.row));
            let kind = if target { dict.t("plan.tagTarget") } else { dict.t("plan.tagExtra") };
            format!("{kind} · {tier}")
        };
        if m.fractured {
            tag = format!("{tag} · {}", dict.t("craft.fractured").to_lowercase());
        }
        let ink = if target { tk::TEXT } else { tk::TEXT_2 };
        let tag_ink = if target {
            tk::OK
        } else if wanted {
            tk::WARN
        } else {
            tk::MUTED
        };
        let face = row![
            text(craft::mod_text(m, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(ink).width(Length::Fill),
            text(tag).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tag_ink),
        ]
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center);
        let message = (!unknown && !m.unrevealed).then_some(Up::Plan(Message::ToggleMod(index)));
        column![
            button(face)
                .width(Length::Fill)
                .padding(Padding::from([theme.px(5.0), 0.0]))
                .on_press_maybe(message)
                .style(|_, status| button::Style {
                    background: Touch::of(status).lit().then_some(Background::Color(tk::with_alpha(Color::WHITE, 0.03))),
                    text_color: tk::TEXT,
                    ..Default::default()
                }),
            widgets::hairline(tk::LINE),
        ]
        .into()
    }

    /// As notas embaixo do item colado.
    fn item_notes(&self, dict: Dictionary, pasted: &Pasted) -> Vec<String> {
        let item = &pasted.item;
        let mut notes = Vec::new();
        if item.corrupted {
            notes.push(dict.t(if pasted.mirrored { "plan.mirrored" } else { "plan.corrupted" }));
        } else if item.rarity != Rarity::Normal {
            let free = |side: Side| {
                let max = craft::side_cap(&item.base, side, Rarity::Rare);
                max.saturating_sub(item.mods.iter().filter(|m| m.row.gen == side).count()).to_string()
            };
            notes.push(format!(
                "{} {}",
                dict.tp("plan.freeNote", &[("p", &free(Side::Prefix)), ("s", &free(Side::Suffix))]),
                dict.t("plan.spentNote")
            ));
        }
        if !pasted.advanced && !item.mods.is_empty() {
            notes.push(dict.t("plan.basic"));
        }
        if !pasted.unknown.is_empty() {
            notes.push(dict.tp("plan.unknownN", &[("n", &pasted.unknown.len().to_string())]));
        }
        notes
    }

    /// "O que você quer": os alvos por lado, a busca, a checagem, o preço da base e o Calcular.
    fn targets_panel<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        let lang = mod_lang(view);
        let count = dict.tp("plan.targetsN", &[("n", &self.targets.len().to_string())]);
        let head = row![container(panel_title(theme, dict.t("plan.want"))).width(Length::Fill), note(theme, count, tk::MUTED)]
            .align_y(iced::Alignment::Center);
        let mut parts = Column::new()
            .push(container(head).padding(Padding { top: theme.px(12.0), right: theme.px(16.0), bottom: theme.px(10.0), left: theme.px(16.0) }))
            .push(widgets::hairline(tk::LINE));
        let mut body = Column::new();
        match &self.pasted {
            Some(pasted) => {
                for side in [Side::Prefix, Side::Suffix] {
                    let rows: Vec<usize> = (0..self.targets.len()).filter(|&i| self.targets[i].side() == side).collect();
                    let head = if side == Side::Prefix { "craft.prefixes" } else { "craft.suffixes" };
                    let max = craft::side_cap(&pasted.item.base, side, Rarity::Rare);
                    let count = dict.tp("plan.sideCount", &[("n", &rows.len().to_string()), ("max", &max.to_string())]);
                    body = body.push(side_head(theme, dict.t(head), count));
                    if rows.is_empty() {
                        body = body.push(
                            column![
                                container(note(theme, dict.t("plan.noTargetSide"), tk::MUTED)).padding(Padding::from([theme.px(8.0), 0.0])),
                                widgets::hairline(tk::LINE)
                            ],
                        );
                    }
                    for index in rows {
                        body = body.push(self.target_row(theme, dict, lang, pasted, index));
                    }
                }
                body = body.push(Space::new().height(theme.px(12.0))).push(widgets::search_field(
                    theme,
                    &dict.t("plan.add"),
                    &self.query,
                    |q| Up::Plan(Message::Query(q)),
                ));
                body = body.push(self.search_results(theme, dict, lang));
                body = body.push(Space::new().height(theme.px(12.0))).push(self.check_line(theme, dict, lang));
            }
            None => {
                body = body
                    .push(line(theme, dict.t("plan.pasteFirst"), tk::TEXT_2))
                    .push(note(theme, dict.t("plan.pasteFirstSub"), tk::MUTED));
            }
        }
        parts = parts.push(container(body).padding(Padding { top: theme.px(4.0), right: theme.px(16.0), bottom: theme.px(14.0), left: theme.px(16.0) }));

        let foot = self.calc_foot(theme, dict, pace, view, prices, unit, dict.t("plan.calc"));
        parts = parts
            .push(widgets::hairline(tk::LINE))
            .push(container(foot).padding(Padding::from([theme.px(14.0), theme.px(16.0)])));
        card(parts)
    }

    /// O pé do painel dos alvos: os "Materiais na conta", o preço da base (opcional) e o botão que faz a conta (ou o
    /// andamento dela, com o Cancelar). `label` é o nome do botão: "Calcular" na tela completa, "Montar o plano" no
    /// plano guiado.
    #[expect(clippy::too_many_arguments, reason = "os mesmos da vista, mais o nome do botão")]
    fn calc_foot<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
        label: String,
    ) -> Column<'a, Up> {
        let orb = orb_word(view, "Exalted Orb");
        let price = row![
            container(widgets::field(theme, &dict.t("plan.basePlaceholder"), &self.base_text, |v| Up::Plan(Message::BasePrice(v))))
                .width(Length::Fill),
            note(theme, orb, tk::MUTED),
        ]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center);
        let hint = match self.base_price() {
            Some(_) => dict.t("plan.baseHintPriced"),
            None => dict.t("plan.baseHint"),
        };
        let mut foot = Column::new().spacing(theme.px(6.0));
        if self.pasted.is_some() {
            foot = foot.push(self.materials_view(theme, dict, view, prices, unit)).push(Space::new().height(theme.px(6.0)));
        }
        foot = foot
            .push(note(theme, dict.t("plan.basePrice"), tk::MUTED))
            .push(price)
            .push(note(theme, hint, tk::MUTED))
            .push(Space::new().height(theme.px(6.0)));
        if let Some(run) = &self.run {
            let progress = self.progress_text(dict, view, run);
            foot = foot.push(
                row![
                    container(line(theme, progress, tk::TEXT_2)).width(Length::Fill),
                    widgets::small_action_btn(theme, Icon::Hide, dict.t("plan.cancel"), Up::Plan(Message::Cancel)),
                ]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
            );
        } else {
            let calc = self.can_calc().then_some(Up::Plan(Message::Calc));
            foot = foot.push(widgets::forge_btn(theme, pace, label, Icon::Play, calc));
        }
        foot
    }

    /// O texto de um alvo: o do tipo, com `#` no lugar dos números.
    fn target_text(&self, lang: craft::ModLang, target: &Target) -> String {
        if let Some(option) = self.options.iter().find(|o| o.kind == target.kind) {
            return craft::generic_text(&option.best, lang);
        }
        let pasted = self.pasted.as_ref().and_then(|p| p.item.mods.iter().find(|m| craft::mod_type(&m.row) == target.kind));
        pasted.map_or_else(|| target.kind.clone(), |m| craft::generic_text(&m.row, lang))
    }

    /// A linha de onde saem as tags de um alvo: a do tipo na pool do item; sem ela, a do item colado.
    fn target_source(&self, target: &Target) -> Option<&CraftRow> {
        if let Some(option) = self.options.iter().find(|o| o.kind == target.kind) {
            return Some(&option.best);
        }
        let pasted = self.pasted.as_ref().and_then(|p| p.item.mods.iter().find(|m| craft::mod_type(&m.row) == target.kind));
        pasted.map(|m| &m.row)
    }

    fn target_row<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang, pasted: &'a Pasted, index: usize) -> Element<'a, Up> {
        let target = &self.targets[index];
        let on_item: Vec<&CraftMod> = pasted.item.mods.iter().filter(|m| craft::mod_type(&m.row) == target.kind).collect();
        let (status, ink) = match on_item.iter().find(|m| target.accepts(&m.row, &self.tiers)) {
            Some(m) => {
                let what = format!("{}, T{}", craft::mod_text(m, lang), craft::tier_of(&self.tiers, &m.row));
                (dict.tp("plan.have", &[("what", &what)]), tk::OK)
            }
            None => match on_item.first() {
                Some(m) => {
                    let what = format!("{}, T{}", craft::mod_text(m, lang), craft::tier_of(&self.tiers, &m.row));
                    (dict.tp("plan.haveWeak", &[("what", &what)]), tk::WARN)
                }
                None => (dict.t("plan.missing"), tk::MUTED),
            },
        };
        // Os tiers que o item alcança; sem a lista (tipo só do item colado), o tier do alvo.
        let tiers: Vec<u32> = self
            .options
            .iter()
            .find(|o| o.kind == target.kind)
            .map(|o| o.tiers.clone())
            .unwrap_or_else(|| target.min_tier.into_iter().collect());
        let tier_choice = |tier: Option<u32>| Choice {
            value: tier.map(|t| t.to_string()).unwrap_or_default(),
            label: match tier {
                None => dict.t("plan.tierAny"),
                Some(1) => "T1".to_owned(),
                Some(t) => dict.tp("plan.tierOrBetter", &[("n", &t.to_string())]),
            },
        };
        let mut choices: Vec<Choice> = tiers.iter().map(|&t| tier_choice(Some(t))).collect();
        if let Some(t) = target.min_tier.filter(|t| !tiers.contains(t)) {
            choices.push(tier_choice(Some(t)));
        }
        choices.push(tier_choice(None));
        let selected = Some(tier_choice(target.min_tier));
        let select = widgets::select(theme, choices, selected, move |c: Choice| Up::Plan(Message::Tier(index, c.value.parse().ok())));
        let remove = widgets::tool(theme, Icon::Hide, tk::MUTED, dict.t("plan.remove"), Some(Up::Plan(Message::Remove(index))));
        let mut words = column![line(theme, self.target_text(lang, target), tk::TEXT)].spacing(theme.px(1.0)).width(Length::Fill);
        if let Some(chips) = self.target_source(target).and_then(|row| tag_chips(theme, row, lang)) {
            words = words.push(chips);
        }
        let words = words.push(note(theme, status, ink));
        column![
            container(
                row![words, container(select).width(Length::Fixed(theme.px(128.0))), remove]
                    .spacing(theme.px(8.0))
                    .align_y(iced::Alignment::Center)
            )
            .padding(Padding::from([theme.px(6.0), 0.0])),
            widgets::hairline(tk::LINE),
        ]
        .into()
    }

    /// A lista da busca "Adicionar modificador": os tipos do item com o texto digitado.
    fn search_results<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang) -> Element<'a, Up> {
        let query = self.query.trim().to_lowercase();
        if query.is_empty() {
            return Space::new().into();
        }
        let found: Vec<&TargetOption> = self
            .options
            .iter()
            .filter(|o| !self.targets.iter().any(|t| t.kind == o.kind))
            .filter(|o| {
                craft::generic_text(&o.best, lang).to_lowercase().contains(&query)
                    || o.best.en.to_lowercase().contains(&query)
                    || craft::tag_matches(&o.best, &query)
            })
            .take(SEARCH_MAX)
            .collect();
        if found.is_empty() {
            return container(note(theme, dict.t("plan.noMatch"), tk::MUTED)).padding(Padding::from([theme.px(8.0), 0.0])).into();
        }
        let mut list = Column::new().padding(Padding { top: theme.px(6.0), ..Padding::ZERO });
        for option in found {
            let side = if option.side == Side::Prefix { dict.t("plan.prefix") } else { dict.t("plan.suffix") };
            let mut tags = vec![side];
            if !option.currency {
                tags.push(dict.t(if option.essence {
                    "plan.srcEssence"
                } else if option.perfect {
                    "plan.srcPerfect"
                } else {
                    "plan.srcDesecrated"
                }));
            }
            // O texto e, embaixo, as tags do tipo (as do jogo, como o PoE2DB mostra), cada uma na cor dela.
            let mut words = Column::new()
                .spacing(theme.px(2.0))
                .width(Length::Fill)
                .push(text(craft::generic_text(&option.best, lang)).font(tk::body_font()).size(theme.fs(Fs::Sm)));
            if let Some(chips) = tag_chips(theme, &option.best, lang) {
                words = words.push(chips);
            }
            let face = row![words, text(tags.join(" · ")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED)]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center);
            list = list.push(
                button(face)
                    .width(Length::Fill)
                    .padding(Padding::from([theme.px(6.0), theme.px(8.0)]))
                    .on_press(Up::Plan(Message::Add(option.kind.clone())))
                    .style(|_, status| button::Style {
                        background: Some(Background::Color(if Touch::of(status).lit() { tk::PANEL_2 } else { tk::PANEL })),
                        text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::TEXT },
                        border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                        ..Default::default()
                    }),
            );
        }
        list.spacing(theme.px(4.0)).into()
    }

    /// A linha da checagem: "tudo possível" ou o primeiro problema.
    fn check_line<'a>(&'a self, theme: Theme, dict: Dictionary, lang: craft::ModLang) -> Element<'a, Up> {
        let problems = self.problems();
        let (color, title, sub) = if self.targets.is_empty() {
            (tk::MUTED, dict.t("plan.noTargets"), dict.t("plan.noTargetsSub"))
        } else if let Some(problem) = problems.first() {
            let name = |i: usize| self.targets.get(i).map(|t| self.target_text(lang, t)).unwrap_or_default();
            let other = problem.other.map(name).unwrap_or_default();
            let n = problem.n.map(|n| n.to_string()).unwrap_or_default();
            let text = dict.tp(problem.key, &[("a", &name(problem.target)), ("b", &other), ("n", &n)]);
            let sub = if problems.len() > 1 { dict.tp("plan.moreProblems", &[("n", &(problems.len() - 1).to_string())]) } else { String::new() };
            (tk::DANGER, text, sub)
        } else {
            (tk::OK, dict.t("plan.allPossible"), dict.t("plan.allPossibleSub"))
        };
        let mut words = Column::new().spacing(theme.px(2.0)).push(line(theme, title, tk::TEXT));
        if !sub.is_empty() {
            words = words.push(note(theme, sub, tk::MUTED));
        }
        row![container(dot(theme, color)).padding(Padding { top: theme.px(7.0), ..Padding::ZERO }), words]
            .spacing(theme.px(10.0))
            .into()
    }

    fn progress_text(&self, dict: Dictionary, view: GameView<'_>, run: &Run) -> String {
        let done = (run.total - run.queue.len()).to_string();
        match &run.current {
            Some(Work::Recipe(spec)) => {
                let name = recipe_name(dict, view, spec);
                dict.tp("plan.running", &[("name", &name), ("i", &done), ("n", &run.total.to_string())])
            }
            Some(Work::Best(level)) => dict.tp("plan.runningBest", &[("level", &dict.t(level.key()))]),
            Some(Work::Example(_)) => dict.t("plan.runningExample"),
            None => String::new(),
        }
    }

    /// A coluna da direita: as abas Receitas e Melhor caminho.
    fn results_panel<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        pace: Pace,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        let tabs = View::ALL.iter().fold(Row::new().spacing(theme.px(22.0)).height(Length::Fill), |line, pane| {
            let active = *pane == self.view;
            let face = text(tk::spaced(&dict.t(pane.label_key()).to_uppercase()))
                .font(tk::title_font())
                .size(theme.fs(Fs::Xs))
                .height(Length::Fill)
                .align_y(iced::alignment::Vertical::Center);
            line.push(button(face).height(Length::Fill).padding(0).on_press(Up::Plan(Message::View(*pane))).style(move |_, status| {
                button::Style {
                    background: None,
                    text_color: if active {
                        tk::NAV_ACTIVE
                    } else if Touch::of(status).lit() {
                        tk::EMBER
                    } else {
                        tk::MUTED
                    },
                    ..Default::default()
                }
            }))
        });
        let selected = View::ALL.iter().position(|pane| *pane == self.view);
        let marker: Element<'a, Up> = motion::marker(pace, Look::Line, selected, tabs).into();
        let side = match self.view {
            View::Guided | View::Recipes => self.results.iter().map(|r| r.runs).max().map(|n| dict.tp("plan.simulated", &[("n", &n.to_string())])),
            View::Best => self.best_of(self.level()).and_then(|b| b.as_ref().ok()).and_then(|b| b.measured.as_ref()).map(|m| {
                dict.tp("plan.best.found", &[("n", &m.runs.to_string())])
            }),
        };
        let head = row![container(marker).width(Length::Fill).height(Length::Fill)]
            .extend(side.map(|s| note(theme, s, tk::MUTED)))
            .align_y(iced::Alignment::Center)
            .height(Length::Fill);
        let body = match self.view {
            View::Guided | View::Recipes => self.recipes_view(theme, dict, view, prices, unit),
            View::Best => self.best_view(theme, dict, view, prices, unit),
        };
        let body = motion::reveal(pace, motion::key(self.view.label_key()), body).rise(theme.px(10.0)).veil(tk::PANEL);
        frame(theme, head.into(), super::scroll(theme, body.into()), None)
    }

    /// "Materiais na conta": o que a conta pode usar para estes alvos, para marcar ou desmarcar, em grupos, com o preço
    /// ao lado só como referência. As moedas normais ficam sempre na conta e não aparecem.
    fn materials_view<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        view: GameView<'_>,
        prices: Option<&CraftPrices>,
        unit: Unit,
    ) -> Element<'a, Up> {
        let on = self.materials.iter().filter(|m| self.material_on(&m.name)).count();
        let count = dict.tp("plan.materialsN", &[("n", &on.to_string()), ("total", &self.materials.len().to_string())]);
        let chevron = if self.materials_open { Icon::ChevronDown } else { Icon::ChevronRight };
        let head = button(
            row![
                widgets::glyph(theme, chevron, theme.px(14.0), tk::MUTED),
                container(note(theme, dict.t("plan.materials"), tk::TEXT_2)).width(Length::Fill),
                note(theme, count, tk::MUTED),
            ]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([theme.px(4.0), theme.px(4.0)]))
        .on_press(Up::Plan(Message::ToggleMaterials))
        .style(|_, status| button::Style {
            background: Touch::of(status).lit().then_some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
            text_color: tk::TEXT,
            border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
            ..Default::default()
        });
        let mut list = Column::new().spacing(theme.px(4.0)).push(head);
        if !self.materials_open {
            return list.into();
        }
        list = list.push(note(theme, dict.t("plan.materialsHint"), tk::MUTED));
        let money = Money::new(unit, view, prices);
        let typed = self.typed_prices();
        for group in MaterialGroup::ALL {
            let items: Vec<&PlanMaterial> = self.materials.iter().filter(|m| m.group == group).collect();
            if items.is_empty() {
                continue;
            }
            list = list.push(
                container(eyebrow(theme, dict.t(group.key()), tk::MUTED)).padding(Padding { top: theme.px(6.0), ..Padding::ZERO }),
            );
            for mat in items {
                let on = self.material_on(&mat.name);
                let price = typed.get(&mat.name.to_lowercase()).copied().or_else(|| prices.and_then(|p| p.ex_of(&mat.name)));
                let price = match price {
                    Some(ex) => note(theme, money.exact(dict, ex), tk::MUTED),
                    None => note(theme, dict.t("craft.noPrice"), tk::WARN),
                };
                let figure = named_icon(view, &mat.name, theme.px(20.0));
                let ink = if on { tk::TEXT_2 } else { tk::MUTED };
                let check = widgets::check_with(theme, figure, shown(view, &mat.name), on, false, ink, Up::Plan(Message::Material(mat.name.clone())));
                let mut face = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center).push(container(check).width(Length::Fill));
                if STANDARD_ONLY.iter().any(|n| n.eq_ignore_ascii_case(&mat.name)) {
                    face = face.push(widgets::hint(
                        theme,
                        widgets::state_pill(theme, dict.t("plan.materials.standardOnly"), Fs::Xs, tk::MUTED),
                        dict.t("plan.materials.standardOnlyTip"),
                        iced::widget::tooltip::Position::Top,
                    ));
                }
                list = list.push(face.push(price));
            }
        }
        list.into()
    }

    /// O aviso do estado da conta: rodando, desatualizada, cancelada, item já pronto.
    fn status_lines<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Column<'a, Up> {
        let mut lines = Column::new().spacing(theme.px(6.0));
        if let Some(run) = &self.run {
            lines = lines.push(line(theme, self.progress_text(dict, view, run), tk::COPPER_2));
        }
        if self.stale {
            lines = lines.push(note(theme, dict.t("plan.stale"), tk::WARN));
        }
        if let Some(key) = self.note {
            lines = lines.push(note(theme, dict.t(key), tk::TEXT_2));
        }
        lines
    }

    fn recipes_view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, prices: Option<&CraftPrices>, unit: Unit) -> Element<'a, Up> {
        if self.pasted.is_none() {
            return self.empty_state(theme, dict);
        }
        let mut page = Column::new().spacing(theme.px(12.0)).push(self.status_lines(theme, dict, view));
        if self.results.is_empty() {
            if self.run.is_none() && self.note.is_none() {
                page = page.push(line(theme, dict.t("plan.ready"), tk::TEXT_2));
            }
            if !self.outs.is_empty() {
                page = page.push(self.outs_view(theme, dict));
            }
            return page.into();
        }
        let money = Money::new(unit, view, prices);
        // A de menos passos: a primeira da ordem, que já põe as incompletas no fim. O custo vai ao lado, de referência
        // (com material sem cotação, é um "pelo menos").
        if let Some(best) = self.results.first().filter(|r| r.complete() && !r.gambles()) {
            let mean = best.mean.unwrap_or(0.0);
            let moves = best.moves.unwrap_or(0.0);
            let cost = if best.unpriced.is_empty() { money.exact(dict, mean) } else { format!("≥ {}", money.exact(dict, mean)) };
            let right = Row::new()
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center)
                .push(text(moves_text(dict, moves)).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::COPPER_2))
                .push(note(theme, dict.tp("plan.avgCost", &[("n", &cost)]), tk::MUTED));
            let top = row![
                eyebrow(theme, dict.t("plan.shortest"), tk::COPPER),
                container(text(recipe_name(dict, view, &best.spec)).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE))
                    .width(Length::Fill),
                right,
            ]
            .spacing(theme.px(14.0))
            .align_y(iced::Alignment::Center);
            page = page.push(highlight(theme, top.into(), tk::COPPER_DIM));
        }
        page = page.push(note(theme, dict.tp("plan.unit", &[("orb", &money.orb)]), tk::MUTED));
        if let Some(missing) = money.missing(dict, view) {
            page = page.push(note(theme, missing, tk::WARN));
        }

        let header = table_row(
            theme,
            note(theme, String::new(), tk::MUTED),
            note(theme, dict.t("plan.col.recipe"), tk::MUTED),
            Self::columns().map(|column| -> Element<'a, Up> {
                text(dict.t(column.label_key())).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED).into()
            }),
        );
        let mut table = Column::new().push(header).push(widgets::hairline(tk::LINE));
        for (rank, result) in self.results.iter().enumerate() {
            table = table.push(self.recipe_row(theme, dict, view, &money, rank, result)).push(widgets::hairline(tk::LINE));
        }
        page = page.push(table);
        // Como ler os números, numa frase por coluna.
        let mut legend = Column::new().spacing(theme.px(3.0)).push(eyebrow(theme, dict.t("plan.legend.title"), tk::MUTED));
        for key in ["plan.legend.reach", "plan.legend.steps", "plan.legend.p90", "plan.legend.cost"] {
            legend = legend.push(note(theme, dict.t(key), tk::MUTED));
        }
        page = page.push(legend);
        if !self.outs.is_empty() {
            page = page.push(self.outs_view(theme, dict));
        }
        let unpriced = self.unpriced();
        if !unpriced.is_empty() {
            page = page.push(self.typed_view(theme, dict, view, &unpriced));
        }
        page.into()
    }

    /// As colunas de número da tabela: os passos primeiro (o que ordena), depois o custo de referência e as bases.
    const fn columns() -> [Col; 5] {
        [Col::Moves, Col::MovesP90, Col::Mean, Col::P90, Col::Bases]
    }

    /// Antes de colar: o convite para colar o item.
    fn empty_state<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Up> {
        let ring = container(widgets::glyph(theme, Icon::Copy, theme.px(26.0), tk::COPPER))
            .width(Length::Fixed(theme.px(64.0)))
            .height(Length::Fixed(theme.px(64.0)))
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(|_| container::Style {
                border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
                ..Default::default()
            });
        let page = column![
            ring,
            text(dict.t("plan.empty.title")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
            container(
                text(dict.t("plan.empty.text"))
                    .font(tk::body_font())
                    .size(theme.fs(Fs::Md))
                    .color(tk::MUTED)
                    .align_x(iced::alignment::Horizontal::Center)
            )
            .max_width(theme.px(480.0)),
            widgets::forge_action_btn(theme, Icon::Copy, dict.t("plan.empty.btn"), Some(Up::Plan(Message::Paste))),
        ]
        .spacing(theme.px(12.0))
        .align_x(iced::Alignment::Center);
        container(page).width(Length::Fill).padding(Padding::from([theme.px(64.0), theme.px(24.0)])).center_x(Length::Fill).into()
    }

    /// Uma linha da tabela, que abre os passos da receita.
    fn recipe_row<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        view: GameView<'_>,
        money: &Money,
        rank: usize,
        result: &'a RecipeResult,
    ) -> Element<'a, Up> {
        let key = recipe_key(&result.spec);
        let open = self.open.as_deref() == Some(key.as_str());
        let partial = !result.unpriced.is_empty();
        let first = rank == 0 && result.complete();
        let mut badges = Row::new()
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center)
            .push(text(recipe_name(dict, view, &result.spec)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT));
        if result.spec.restart {
            badges = badges.push(widgets::state_pill(theme, dict.t("plan.restart"), Fs::Xs, tk::MUTED));
        }
        if partial {
            badges = badges.push(widgets::state_pill(theme, dict.t("craft.noPrice"), Fs::Xs, tk::WARN));
        }
        if result.gambles() {
            badges = badges.push(widgets::state_pill(theme, dict.t("plan.gamble"), Fs::Xs, tk::DANGER));
        }
        if !result.complete() {
            // A receita que não aposta para quando não há passo seguro; a outra só não chegou no limite de passos.
            let (key, part) = if result.stopped > 0.0 { ("plan.stops", result.stopped) } else { ("plan.reaches", result.success()) };
            badges = badges.push(widgets::state_pill(theme, dict.tp(key, &[("n", &format!("{:.0}", part * 100.0))]), Fs::Xs, tk::WARN));
        }
        let icons = step_icons(theme, view, &result.steps, theme.px(22.0));
        let name = column![badges.wrap(), icons].spacing(theme.px(4.0));
        let cost = |value: Option<f64>| match value {
            Some(v) if partial => format!("≥ {}", money.number(dict, v)),
            Some(v) => money.number(dict, v),
            None => "—".to_owned(),
        };
        let moves = |value: Option<f64>| value.map_or_else(|| "—".to_owned(), |v| amount(dict, v));
        let columns = Self::columns();
        let cells = columns.map(|column| -> Element<'a, Up> {
            let (value, ink) = match column {
                Col::Mean => (cost(result.mean), if partial { tk::WARN } else { tk::TEXT }),
                Col::P90 => (cost(result.p90), tk::TEXT_2),
                Col::Moves => (moves(result.moves), tk::TEXT),
                Col::MovesP90 => (moves(result.moves_p90), tk::TEXT_2),
                Col::Bases => (amount(dict, result.bases), tk::MUTED),
            };
            // A primeira coluna é a dos passos, que ordena: maior, e em cobre na melhor receita.
            let lead = column == columns[0];
            let ink = if lead && first { tk::COPPER_2 } else { ink };
            let size = if lead { Fs::Md } else { Fs::Sm };
            text(value).font(tk::body_font()).size(theme.fs(size)).color(ink).into()
        });
        let rank_ink = if first { tk::COPPER_2 } else { tk::MUTED };
        let face = table_row(theme, text((rank + 1).to_string()).font(tk::body_font()).size(theme.fs(Fs::Md)).color(rank_ink).into(), name.into(), cells);
        let toggle = button(face)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(8.0), 0.0]))
            .on_press(Up::Plan(Message::Open(key.clone())))
            .style(move |_, status| button::Style {
                background: (open || Touch::of(status).lit()).then_some(Background::Color(tk::with_alpha(Color::WHITE, 0.025))),
                text_color: tk::TEXT,
                ..Default::default()
            });
        let mut block = Column::new().push(toggle);
        if open {
            block = block.push(self.recipe_steps(theme, dict, view, money, result, key));
        }
        block.into()
    }

    /// Os passos de uma receita aberta, as notas e os botões.
    fn recipe_steps<'a>(
        &'a self,
        theme: Theme,
        dict: Dictionary,
        view: GameView<'_>,
        money: &Money,
        result: &'a RecipeResult,
        key: String,
    ) -> Element<'a, Up> {
        let mut steps: Vec<&craft_plan::StepStat> = result.steps.iter().filter(|s| s.per_run > 0.0).collect();
        steps.sort_by(|a, b| a.first.total_cmp(&b.first));
        let mut list = Column::new().spacing(theme.px(8.0));
        if let Some(outline) = &result.outline {
            list = list.push(self.outline_view(theme, dict, view, money, outline));
            if !steps.is_empty() {
                list = list.push(container(eyebrow(theme, dict.t("plan.slot.measured"), tk::COPPER)).padding(Padding { top: theme.px(6.0), ..Padding::ZERO }));
            }
        }
        // Na receita por vaga o roteiro acima já diz para que serve cada passo; nas outras, cada passo ganha a frase.
        let explain = result.outline.is_none();
        let aim = result.spec.essence.as_ref().map(|(mat, target)| (mat, *target));
        if explain && !steps.is_empty() {
            list = list.push(
                row![eyebrow(theme, dict.t("plan.stepsTitle"), tk::COPPER), note(theme, dict.t("plan.stepsSub"), tk::MUTED)]
                    .spacing(theme.px(12.0))
                    .align_y(iced::Alignment::Center)
                    .wrap(),
            );
        }
        for (n, stat) in steps.iter().enumerate() {
            let uses = uses_text(dict, stat.per_run);
            let each = match (&stat.step, stat.price) {
                (Step::NewBase, _) if self.plan.as_ref().is_none_or(|p| p.prices.base.is_none()) => dict.t("plan.baseFree"),
                (_, Some(price)) => dict.tp("plan.each", &[("price", &money.exact(dict, price))]),
                (_, None) => dict.t("craft.noPrice"),
            };
            let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, &stat.step, theme.px(26.0)));
            let mut words =
                Column::new().spacing(theme.px(1.0)).width(Length::Fill).push(line(theme, self.step_text(dict, view, &stat.step), tk::TEXT));
            let why = if explain { self.step_why(dict, view, &stat.step, aim) } else { String::new() };
            if !why.is_empty() {
                words = words.push(note(theme, why, tk::TEXT_2));
            }
            list = list.push(
                row![
                    container(note(theme, (n + 1).to_string(), tk::MUTED)).width(Length::Fixed(theme.px(18.0))),
                    icons,
                    words.push(note(theme, format!("{uses} · {each}"), tk::MUTED)),
                ]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
            );
        }
        let mut notes = Column::new().spacing(theme.px(6.0));
        if result.runs > 0 {
            let per_cent = |part: f64| format!("{:.0}", part * 100.0);
            // Primeiro, o que acontece: aposta, chega sempre, para no meio ou passa do limite de passos.
            if result.gambles() {
                notes = notes.push(line(theme, dict.tp("plan.note.lost", &[("n", &amount(dict, result.lost))]), tk::DANGER));
            } else if result.complete() {
                notes = notes.push(line(theme, dict.t("plan.sum.always"), tk::OK));
            }
            if !result.complete() && result.stopped > 0.0 {
                let stops = dict.tp("plan.sum.stops", &[("ok", &per_cent(result.success())), ("n", &per_cent(result.stopped))]);
                // O que fazer quando ela para: o material que destrava (a receita por vaga o aponta) ou o melhor caminho.
                let unlocks = result.outline.as_ref().is_some_and(|outline| !outline.unlocks.is_empty());
                let next = match (unlocks, result.spec.id) {
                    (true, _) => dict.t("plan.sum.stopsDoHere"),
                    (false, RecipeId::Slots) => dict.t("plan.sum.stopsDoBest"),
                    (false, _) => dict.tp("plan.sum.stopsDo", &[("name", &dict.t(RecipeId::Slots.key()))]),
                };
                notes = notes.push(line(theme, stops, tk::WARN)).push(note(theme, next, tk::TEXT_2));
            } else if !result.complete() {
                notes = notes.push(line(theme, dict.tp("plan.sum.partial", &[("n", &per_cent(result.success()))]), tk::WARN));
            }
        }
        // Depois, quanto custa.
        if let (Some(cost), Some(moves)) = (result.median, result.moves_median) {
            let key = if result.complete() { "plan.note.half" } else { "plan.note.halfOk" };
            let half = dict.tp(key, &[("cost", &money.exact(dict, cost)), ("moves", &steps_text(dict, moves))]);
            notes = notes.push(note(theme, half, tk::TEXT_2));
        }
        if result.runs > 0 {
            // "Quantos terminam rápido" só diz algo quando a receita chega sempre e nem todos terminam logo.
            if result.complete() && result.within[0] < 0.995 {
                notes = notes.push(note(theme, within_text(dict, &result.within), tk::TEXT_2));
            }
            if result.luck > 0.0 {
                notes = notes.push(note(theme, dict.tp("plan.note.luck", &[("n", &amount(dict, result.luck))]), tk::TEXT_2));
            }
        }
        if result.bases > 0.0 {
            let n = amount(dict, result.bases);
            let text = match self.plan.as_ref().and_then(|p| p.prices.base) {
                Some(price) => dict.tp("plan.note.bases", &[("n", &n), ("price", &money.exact(dict, price))]),
                None => dict.tp("plan.note.basesFree", &[("n", &n)]),
            };
            notes = notes.push(note(theme, text, tk::MUTED));
        }
        if result.reveals {
            notes = notes.push(note(theme, dict.t("plan.note.reveal"), tk::WARN));
        }
        if !result.unpriced.is_empty() {
            let names: Vec<String> = result.unpriced.iter().map(|n| shown(view, n)).collect();
            notes = notes.push(note(theme, dict.tp("plan.note.unpriced", &[("names", &names.join(", "))]), tk::WARN));
        }
        if result.rel_error.is_finite() && result.rel_error > 0.0 {
            let pct = format!("{:.0}", (result.rel_error * 100.0).max(1.0));
            notes = notes.push(note(theme, dict.tp("plan.note.error", &[("n", &pct), ("runs", &result.runs.to_string())]), tk::MUTED));
        }
        let open_bench = (self.run.is_none() && result.finished > 0).then_some(Up::Plan(Message::Example(key)));
        let open_bench = widgets::hint(
            theme,
            widgets::action_btn(theme, Icon::Hammer, Some(dict.t("plan.openBench")), open_bench),
            dict.t("plan.openBenchTip"),
            iced::widget::tooltip::Position::Top,
        );
        let buttons = row![open_bench, widgets::accent_link(theme, dict.t("plan.seeBest"), Up::Plan(Message::View(View::Best)))]
            .spacing(theme.px(14.0))
            .align_y(iced::Alignment::Center);
        container(column![list, notes, buttons].spacing(theme.px(10.0)))
            .padding(Padding { top: theme.px(4.0), right: 0.0, bottom: theme.px(14.0), left: theme.px(RANK_COL + 12.0) })
            .into()
    }

    /// O roteiro da receita por vaga: de onde vem cada alvo, os passos do ramo mais provável (com a chance e o que
    /// desfaz o erro), o que ficou sem fonte segura e os materiais desmarcados que destravariam um alvo.
    fn outline_view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, money: &Money, outline: &'a Outline) -> Element<'a, Up> {
        let lang = mod_lang(view);
        let targets = self.plan.as_ref().map_or(&self.targets, |plan| &plan.targets);
        let name = |i: usize| targets.get(i).map(|t| self.target_text(lang, t)).unwrap_or_default();
        // Dentro de uma frase, o modificador de duas linhas (o híbrido) vai numa só.
        let names = |list: &[usize]| list.iter().map(|&i| name(i).replace('\n', " / ")).collect::<Vec<_>>().join("; ");

        let mut sources = Column::new().spacing(theme.px(3.0)).push(eyebrow(theme, dict.t("plan.slot.sources"), tk::COPPER));
        for (i, source) in outline.sources.iter().enumerate() {
            let ink = match source {
                Source::None => tk::DANGER,
                Source::Luck => tk::WARN,
                Source::Have => tk::MUTED,
                _ => tk::OK,
            };
            sources = sources.push(
                row![
                    container(line(theme, name(i), tk::TEXT)).width(Length::FillPortion(3)),
                    container(note(theme, dict.t(source.key()), ink)).width(Length::FillPortion(2)),
                ]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
            );
        }

        let mut script = Column::new().spacing(theme.px(8.0)).push(
            row![eyebrow(theme, dict.t("plan.slot.script"), tk::COPPER), note(theme, dict.t("plan.slot.scriptSub"), tk::MUTED)]
                .spacing(theme.px(12.0))
                .align_y(iced::Alignment::Center)
                .wrap(),
        );
        for (n, step) in outline.steps.iter().enumerate() {
            let undo = step.undo.as_ref().map(|u| self.step_text(dict, view, u)).unwrap_or_default();
            let once = step.kind == StepKind::Desecrate && step.undo.is_none();
            let key = if once { "plan.slot.step.desecrateOnce" } else { step.kind.key() };
            let about = dict.tp(
                key,
                &[
                    ("targets", &names(&step.targets)),
                    ("pct", &chance_text(step.chance)),
                    ("undo", &undo),
                    ("n", &step.tries.unwrap_or(1).to_string()),
                ],
            );
            let mut words = Column::new()
                .spacing(theme.px(1.0))
                .width(Length::Fill)
                .push(line(theme, self.step_text(dict, view, &step.step), tk::TEXT))
                .push(note(theme, about, tk::TEXT_2));
            if step.lock > 0.0 {
                words = words.push(note(theme, dict.tp("plan.slot.lock", &[("pct", &chance_text(step.lock))]), tk::WARN));
            }
            let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, &step.step, theme.px(26.0)));
            script = script.push(
                row![container(note(theme, (n + 1).to_string(), tk::MUTED)).width(Length::Fixed(theme.px(18.0))), icons, words]
                    .spacing(theme.px(10.0))
                    .align_y(iced::Alignment::Center),
            );
        }

        let mut foot = Column::new().spacing(theme.px(4.0));
        if outline.uncovered.is_empty() {
            foot = foot.push(note(theme, dict.t("plan.slot.allSafe"), tk::OK));
        } else {
            foot = foot
                .push(line(theme, dict.tp("plan.slot.uncovered", &[("targets", &names(&outline.uncovered))]), tk::WARN))
                .push(note(theme, dict.t("plan.slot.uncoveredSub"), tk::MUTED));
            if !outline.unlocks.is_empty() {
                foot = foot.push(note(theme, dict.t("plan.slot.unlocks"), tk::TEXT_2));
                for material in &outline.unlocks {
                    let price = match self.plan.as_ref().and_then(|plan| plan.prices.of(material)) {
                        Some(ex) => note(theme, money.exact(dict, ex), tk::MUTED),
                        None => note(theme, dict.t("craft.noPrice"), tk::WARN),
                    };
                    let mut face = Row::new().spacing(theme.px(8.0)).align_y(iced::Alignment::Center);
                    face = face.extend(named_icon(view, material, theme.px(20.0)));
                    foot = foot.push(face.push(line(theme, shown(view, material), tk::TEXT)).push(price));
                }
            }
        }
        column![sources, script, foot].spacing(theme.px(12.0)).into()
    }

    /// "Fora da conta": as receitas que não entraram, com o motivo.
    fn outs_view<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Up> {
        let mut list = Column::new().spacing(theme.px(6.0)).push(eyebrow(theme, dict.t("plan.outTitle"), tk::MUTED));
        for out in &self.outs {
            let mut name = dict.t(out.id.key());
            if out.restart {
                name = format!("{name} ({})", dict.t("plan.restart"));
            }
            list = list.push(
                row![line(theme, name, tk::TEXT_2), note(theme, dict.t(out.reason), tk::MUTED)]
                    .spacing(theme.px(12.0))
                    .align_y(iced::Alignment::Center)
                    .wrap(),
            );
        }
        list.into()
    }

    /// Os preços que faltam: um campo por material sem cotação.
    fn typed_view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, names: &[String]) -> Element<'a, Up> {
        let unit = orb_word(view, "Exalted Orb");
        let mut list = Column::new()
            .spacing(theme.px(8.0))
            .push(eyebrow(theme, dict.t("plan.typedTitle"), tk::WARN))
            .push(note(theme, dict.tp("plan.typedHint", &[("orb", &unit)]), tk::MUTED));
        for name in names {
            let value = self.typed.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| v.as_str()).unwrap_or_default();
            let key = name.clone();
            list = list.push(
                row![
                    container(line(theme, shown(view, name), tk::TEXT_2)).width(Length::Fill),
                    container(widgets::field(theme, "—", value, move |v| Up::Plan(Message::Typed(key.clone(), v)))).width(Length::Fixed(theme.px(110.0))),
                    note(theme, unit.clone(), tk::MUTED),
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
            );
        }
        list.into()
    }

    /// O melhor caminho: continuar ou recomeçar, o medido e o caminho principal com os "se".
    fn best_view<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, prices: Option<&CraftPrices>, unit: Unit) -> Element<'a, Up> {
        if self.pasted.is_none() {
            return self.empty_state(theme, dict);
        }
        let mut page = Column::new().spacing(theme.px(12.0)).push(self.status_lines(theme, dict, view));
        // Quanto o caminho pode arriscar: o de risco limitado ou o mais rápido. O que não arrisca nada é a receita.
        let level = self.level();
        let pills = Level::ALL.iter().map(|l| (dict.t(l.key()), Up::Plan(Message::Level(*l)))).collect();
        let about = match level {
            Level::Limited => {
                let weight = format!("{:.0}", craft_optimizer::LOSS_WEIGHT);
                dict.tp("plan.best.level.limitedSub", &[("n", &weight), ("name", &dict.t(RecipeId::Slots.key()))])
            }
            Level::Fastest => dict.t("plan.best.level.fastestSub"),
        };
        page = page
            .push(widgets::filter_pills(theme, pills, Level::ALL.iter().position(|l| *l == level)))
            .push(note(theme, about, tk::MUTED));
        let best = match self.best_of(level) {
            None => {
                let key = if self.run.is_some() { "plan.best.waiting" } else { "plan.best.notYet" };
                return page.push(line(theme, dict.t(key), tk::TEXT_2)).into();
            }
            Some(Err(err)) => {
                let n = craft_optimizer::MAX_TARGETS.to_string();
                return page.push(line(theme, dict.tp(err.key(), &[("n", &n)]), tk::WARN)).into();
            }
            Some(Ok(best)) => best,
        };
        let money = Money::new(unit, view, prices);
        // O número grande de cada opção são os passos; o custo vai embaixo, de referência.
        let measure = |cost: Option<f64>, moves: Option<f64>| -> (Option<String>, Option<String>) {
            (moves.map(|m| moves_text(dict, m)), cost.map(|c| money.about(dict, c)))
        };

        // Continuar ou recomeçar.
        let start = best.steps.first().map(|s| &s.before);
        let mut head = Row::new().spacing(theme.px(14.0)).align_y(iced::Alignment::Center).push(eyebrow(theme, dict.t("plan.best.title"), tk::COPPER));
        if let Some(facts) = start {
            head = head.push(note(theme, dict.tp("plan.best.startFacts", &[("facts", &self.facts_text(dict, facts))]), tk::MUTED));
        }
        let continues = best.continues();
        let base_note = match self.plan.as_ref().and_then(|p| p.prices.base) {
            Some(price) => dict.tp("plan.best.basePriced", &[("price", &money.about(dict, price))]),
            None => dict.t("plan.best.baseFree"),
        };
        let choice = |label: String, (big, small): (Option<String>, Option<String>), sub: String, chosen: bool| -> Element<'a, Up> {
            let can = big.is_some();
            let ink = if chosen { tk::COPPER_2 } else if can { tk::TEXT } else { tk::MUTED };
            let mut body = Column::new()
                .spacing(theme.px(2.0))
                .push(note(theme, label, tk::TEXT_2))
                .push(text(big.unwrap_or_else(|| dict.t("plan.best.cant"))).font(tk::body_font()).size(theme.fs(Fs::Xl)).color(ink));
            if let Some(small) = small {
                body = body.push(note(theme, small, tk::TEXT_2));
            }
            highlight(theme, body.push(note(theme, sub, tk::MUTED)).into(), if chosen { tk::COPPER } else { tk::LINE_2 })
        };
        let cards = row![
            container(choice(
                dict.t("plan.best.continue"),
                measure(best.continue_cost, best.continue_moves),
                dict.t("plan.best.continueSub"),
                continues == Some(true),
            ))
            .width(Length::FillPortion(1)),
            container(choice(dict.t("plan.best.restart"), measure(best.restart_cost, best.restart_moves), base_note, continues == Some(false)))
                .width(Length::FillPortion(1)),
        ]
        .spacing(theme.px(10.0));
        let verdict = match (best.continue_moves, best.restart_moves) {
            (Some(c), Some(r)) if (c - r).abs() <= 1e-9 * c.abs().max(1.0) => dict.t("plan.best.tieSteps"),
            (Some(c), Some(r)) if c < r => dict.tp("plan.best.goContinueSteps", &[("n", &amount(dict, r - c))]),
            (Some(c), Some(r)) => dict.tp("plan.best.goRestartSteps", &[("n", &amount(dict, c - r))]),
            (None, Some(_)) => dict.t("plan.best.onlyRestart"),
            _ => String::new(),
        };
        let mut decide = Column::new().spacing(theme.px(10.0)).push(head.wrap()).push(cards);
        if !verdict.is_empty() {
            decide = decide.push(line(theme, format!("{verdict} {}", dict.t("plan.spentNote")), tk::TEXT));
        }
        page = page.push(highlight(theme, decide.into(), tk::COPPER_DIM));
        // O caminho longo demais: o aviso vem antes dos números, com o que fazer no lugar.
        let shortest = best.continue_moves.into_iter().chain(best.restart_moves).fold(f64::INFINITY, f64::min);
        if shortest.is_finite() && shortest > LONG_PATH {
            page = page.push(line(theme, dict.tp("plan.best.long", &[("n", &format!("{LONG_PATH:.0}"))]), tk::WARN));
        }
        if let Some(missing) = money.missing(dict, view) {
            page = page.push(note(theme, missing, tk::WARN));
        }

        // O medido.
        if let Some(measured) = &best.measured {
            let mean = measured.mean.unwrap_or(0.0);
            let moves = measured.moves.unwrap_or(0.0);
            // O custo de referência (com material sem cotação, um "pelo menos") e os passos calculados.
            let mut sub = Vec::new();
            let cost = money.about(dict, mean);
            sub.push(if measured.unpriced.is_empty() { cost } else { format!("≥ {cost}") });
            if let Some(calc) = best.calculated_moves() {
                sub.push(dict.tp("plan.best.calculated", &[("n", &amount(dict, calc))]));
            }
            let stat = |label: String, value: String, sub: Element<'a, Up>, lit: bool| -> Element<'a, Up> {
                container(
                    column![
                        note(theme, label, tk::MUTED),
                        text(value).font(tk::body_font()).size(theme.fs(Fs::Xl)).color(if lit { tk::COPPER_2 } else { tk::TEXT }),
                        sub
                    ]
                    .spacing(theme.px(2.0)),
                )
                .width(Length::FillPortion(1))
                .padding(Padding::from([theme.px(10.0), theme.px(12.0)]))
                .style(|_| container::Style {
                    background: Some(Background::Color(tk::BG_2)),
                    border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                    ..Default::default()
                })
                .into()
            };
            let (this, spread, half) = (
                moves_text(dict, moves),
                (dict.t("plan.col.movesP90"), measured.moves_p90.map_or_else(|| "—".to_owned(), |m| moves_text(dict, m))),
                measured.moves_median.map(|m| dict.tp("plan.best.halfMoves", &[("n", &amount(dict, m))])),
            );
            // A melhor receita pronta, a de menos passos (a tabela já está nessa ordem).
            let ready = self.results.iter().find(|r| r.complete());
            let ready_card = match ready {
                Some(r) => stat(
                    dict.t("plan.best.bestRecipe"),
                    moves_text(dict, r.moves.unwrap_or(0.0)),
                    widgets::accent_link(theme, format!("{} →", recipe_name(dict, view, &r.spec)), Up::Plan(Message::View(View::Recipes))),
                    false,
                ),
                None => stat(dict.t("plan.best.bestRecipe"), "—".to_owned(), note(theme, dict.t("plan.best.noRecipe"), tk::MUTED), false),
            };
            page = page.push(
                row![
                    stat(dict.t("plan.best.this"), this, note(theme, sub.join(" · "), tk::MUTED), true),
                    stat(spread.0, spread.1, note(theme, half.unwrap_or_default(), tk::MUTED), false),
                    ready_card,
                ]
                .spacing(theme.px(10.0)),
            );
            if measured.within[0] < 0.995 {
                page = page.push(note(theme, within_text(dict, &measured.within), tk::TEXT_2));
            }
            if let Some(gap) = best.gap() {
                let pct = format!("{:.0}", gap * 100.0);
                let near = gap <= NEAR_GAP;
                let key = if near { "plan.best.nearSteps" } else { "plan.best.farSteps" };
                let color = if near { tk::OK } else { tk::WARN };
                page = page.push(
                    row![container(dot(theme, color)).padding(Padding { top: theme.px(7.0), ..Padding::ZERO }), line(theme, dict.tp(key, &[("n", &pct)]), tk::TEXT_2)]
                        .spacing(theme.px(10.0)),
                );
            }
            page = page.push(if measured.gambles() {
                note(theme, dict.tp("plan.best.lost", &[("n", &amount(dict, measured.lost))]), tk::WARN)
            } else {
                note(theme, dict.t("plan.best.noLoss"), tk::OK)
            });
            if !measured.complete() {
                let pct = format!("{:.0}", measured.success() * 100.0);
                page = page.push(note(theme, dict.tp("plan.note.success", &[("n", &pct)]), tk::WARN));
            }
            if measured.reveals {
                page = page.push(note(theme, dict.t("plan.note.reveal"), tk::WARN));
            }
        }
        if let Some(measured) = best.measured.as_ref().filter(|m| !m.unpriced.is_empty()) {
            let names: Vec<String> = measured.unpriced.iter().map(|n| shown(view, n)).collect();
            page = page.push(note(theme, dict.tp("plan.note.unpriced", &[("names", &names.join(", "))]), tk::WARN));
        }

        // O caminho principal.
        page = page.push(
            row![eyebrow(theme, dict.t("plan.best.path"), tk::COPPER), note(theme, dict.t("plan.best.pathSub"), tk::MUTED)]
                .spacing(theme.px(12.0))
                .align_y(iced::Alignment::Center),
        );
        let from = if start.is_some_and(|f| f.new_base) { dict.t("plan.best.fromNew") } else { dict.t("plan.best.from") };
        let from_sub = start.map(|f| self.facts_text(dict, f)).unwrap_or_default();
        let mut path = Column::new().push(
            container(
                row![
                    circle(theme, String::new(), tk::MUTED),
                    column![line(theme, from, tk::TEXT), note(theme, from_sub, tk::MUTED)].spacing(theme.px(2.0)),
                ]
                .spacing(theme.px(12.0))
                .align_y(iced::Alignment::Center),
            )
            .padding(Padding::from([theme.px(8.0), 0.0])),
        );
        for (n, step) in best.steps.iter().enumerate() {
            path = path.push(widgets::hairline(tk::LINE)).push(self.path_step(theme, dict, view, n + 1, step));
        }
        if best.steps.is_empty() {
            path = path.push(note(theme, dict.t("plan.best.noSteps"), tk::MUTED));
        }
        page.push(path).into()
    }

    /// Um passo do caminho principal, com os "se".
    fn path_step<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>, n: usize, step: &'a PathStep) -> Element<'a, Up> {
        let icons = Row::new().spacing(theme.px(2.0)).extend(step_icon_list(theme, view, &step.step, theme.px(28.0)));
        let mut words = Column::new()
            .spacing(theme.px(2.0))
            .width(Length::Fill)
            .push(line(theme, self.step_text(dict, view, &step.step), tk::TEXT))
            .push(note(theme, self.goal_text(dict, view, step), tk::TEXT_2));
        for branch in &step.branches {
            let pct = format!("{:.0}", branch.chance * 100.0);
            // Jogar fora um item que já tem alvo é a saída cara: vem dita com todas as letras, em vermelho.
            let keeps = !branch.facts.new_base && branch.facts.targets.contains(&1);
            let (when, then, ink) = if keeps && branch.then == Some(Step::NewBase) {
                let (base, ilvl) = self.new_base_words(view);
                (dict.tp("plan.best.ifToss", &[("pct", &pct)]), dict.tp("plan.best.toss", &[("base", &base), ("ilvl", &ilvl)]), tk::DANGER)
            } else {
                let then = match &branch.then {
                    Some(next) => dict.tp("plan.best.then", &[("step", &self.step_text(dict, view, next))]),
                    None => dict.t("plan.best.done"),
                };
                (dict.tp("plan.best.if", &[("facts", &self.facts_text(dict, &branch.facts)), ("pct", &pct)]), then, tk::TEXT)
            };
            let card = container(
                row![
                    widgets::glyph(theme, Icon::ArrowRight, theme.px(13.0), tk::COPPER),
                    column![note(theme, when, tk::MUTED), note(theme, then, ink)].spacing(theme.px(1.0)),
                ]
                .spacing(theme.px(8.0))
                .align_y(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::BG_2)),
                border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            });
            words = words.push(container(card).padding(Padding { top: theme.px(4.0), ..Padding::ZERO }));
        }
        if step.risk > craft_plan::LOST_EPS {
            words = words.push(note(theme, dict.tp("plan.best.risk", &[("n", &chance_text(step.risk))]), tk::WARN));
        }
        // O passo certo diz só isso; o de sorte, a chance por uso e os usos em média até dar certo.
        let numbers = if step.chance >= 0.995 {
            column![note(theme, dict.t("plan.best.sure"), tk::OK)]
        } else {
            column![
                text(dict.tp("plan.best.chance", &[("n", &chance_text(step.chance))])).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT),
                note(theme, dict.tp("plan.best.tries", &[("n", &amount(dict, step.uses))]), tk::MUTED),
            ]
        }
        .spacing(theme.px(2.0))
        .align_x(iced::Alignment::End)
        .width(Length::Fixed(theme.px(150.0)));
        container(
            row![circle(theme, n.to_string(), tk::COPPER_2), icons, words, numbers]
                .spacing(theme.px(12.0))
                .align_y(iced::Alignment::Start),
        )
        .padding(Padding::from([theme.px(10.0), 0.0]))
        .into()
    }

    /// O nome de um alvo, curto, para as listas do melhor caminho. O modificador de duas linhas (o híbrido) vai numa só.
    fn target_names(&self, view: GameView<'_>, wanted: impl Iterator<Item = usize>) -> String {
        let lang = mod_lang(view);
        let targets = self.plan.as_ref().map_or(&self.targets, |plan| &plan.targets);
        wanted.filter_map(|i| targets.get(i)).map(|t| self.target_text(lang, t).replace('\n', " / ")).collect::<Vec<_>>().join("; ")
    }

    /// A situação do item em palavras: a raridade, quantos alvos e o que sobra.
    fn facts_text(&self, dict: Dictionary, facts: &Facts) -> String {
        let total = facts.targets.len();
        let have = facts.targets.iter().filter(|&&t| t == 1).count();
        let mut parts = Vec::new();
        if facts.new_base {
            parts.push(dict.t("plan.facts.new"));
        }
        parts.push(rarity_word(dict, facts.rarity));
        parts.push(dict.tp("plan.facts.targets", &[("n", &have.to_string()), ("m", &total.to_string())]));
        // Só os lados que têm modificador que não serve: "1 de sufixo".
        let junk: Vec<String> = [(facts.junk[0], "plan.prefix"), (facts.junk[1], "plan.suffix")]
            .into_iter()
            .filter(|(n, _)| *n > 0)
            .map(|(n, side)| dict.tp("plan.facts.junkSide", &[("n", &n.to_string()), ("side", &dict.t(side))]))
            .collect();
        if !junk.is_empty() {
            parts.push(dict.tp("plan.facts.junk", &[("list", &junk.join(", "))]));
        }
        parts.join(" · ")
    }

    /// O que o passo busca, comparando a situação de antes com a melhor saída.
    fn goal_text(&self, dict: Dictionary, view: GameView<'_>, step: &PathStep) -> String {
        let (before, after) = (&step.before, &step.after);
        let mut parts = Vec::new();
        if after.new_base && !before.new_base {
            parts.push(dict.t("plan.goal.newBase"));
        }
        let gained: Vec<usize> = (0..after.targets.len()).filter(|&i| after.targets[i] == 1 && before.targets.get(i) != Some(&1)).collect();
        if !gained.is_empty() {
            parts.push(dict.tp("plan.goal.adds", &[("names", &self.target_names(view, gained.into_iter()))]));
        }
        if after.rarity != before.rarity && !after.new_base {
            parts.push(dict.tp("plan.goal.rarity", &[("rarity", &rarity_word(dict, after.rarity).to_lowercase())]));
        }
        if after.junk[0] + after.junk[1] < before.junk[0] + before.junk[1] {
            parts.push(dict.t("plan.goal.removes"));
        }
        if parts.is_empty() {
            parts.push(dict.t("plan.goal.reroll"));
        }
        parts.join(" · ")
    }

    /// A base nova de um recomeço: o nome da base do item colado e o nível de item dele.
    fn new_base_words(&self, view: GameView<'_>) -> (String, String) {
        match &self.pasted {
            Some(p) => (base_name(view, &p.item.base.name, &p.item.base.pt), p.item.ilvl.to_string()),
            None => (String::new(), String::new()),
        }
    }

    /// Para que serve um passo, numa frase: o que o material faz no item e o que se quer com ele. `aim` é o material
    /// da receita (o osso) e o alvo que ela busca com ele. Vazio para o material que nenhuma receita usa.
    fn step_why(&self, dict: Dictionary, view: GameView<'_>, step: &Step, aim: Option<(&Material, usize)>) -> String {
        let (mat, ids) = match step {
            Step::NewBase => return dict.t("plan.why.newBase"),
            Step::Reroll(_) => return dict.t("plan.why.reroll"),
            Step::Use { mat, omens } => (mat, omens),
        };
        let omens = craft::omens_for(&craft::omens_of(ids), mat);
        let has = |effect: Effect| craft::has_effect(&omens, effect);
        // Com o presságio de lado, a frase diz o lado (a chave com "Side" no fim).
        let side = craft::side_of(&omens).map(|side| dict.t(if side == Side::Prefix { "plan.prefix" } else { "plan.suffix" }));
        let say = |key: &str, guaranteed: &str| match &side {
            Some(side) => dict.tp(&format!("{key}Side"), &[("side", side), ("mod", guaranteed)]),
            None => dict.tp(key, &[("mod", guaranteed)]),
        };
        match mat.action {
            Action::Transmute => dict.t("plan.why.transmute"),
            Action::Augment => dict.t("plan.why.augment"),
            Action::Regal => dict.t("plan.why.regal"),
            Action::Alchemy => dict.t("plan.why.alchemy"),
            Action::Exalt if has(Effect::Greater) => say("plan.why.exaltTwo", ""),
            Action::Exalt => say("plan.why.exalt", ""),
            Action::Chaos if has(Effect::Whittling) => dict.t("plan.why.chaosLowest"),
            Action::Chaos => say("plan.why.chaos", ""),
            Action::Annul if has(Effect::Light) => dict.t("plan.why.annulLight"),
            Action::Annul => say("plan.why.annul", ""),
            Action::Essence => {
                let guaranteed = mat.row.as_ref().map(|row| craft::generic_text(row, mod_lang(view))).unwrap_or_default();
                // A Perfect Essence, a corrompida e o Alloy tiram um modificador em troca; a essência comum, não.
                let swaps = matches!(mat.tier, MatTier::Perfect | MatTier::Corrupted | MatTier::Alloy) || mat.row.as_ref().is_some_and(|row| row.removes);
                if swaps { say("plan.why.swap", &guaranteed) } else { dict.tp("plan.why.essence", &[("mod", &guaranteed)]) }
            }
            Action::Desecrate => {
                let opens = say("plan.why.bone", "");
                match aim.filter(|(bone, _)| bone.id == mat.id) {
                    Some((_, target)) => {
                        format!("{} {opens}", dict.tp("plan.why.for", &[("mod", &self.target_names(view, std::iter::once(target)))]))
                    }
                    None => opens,
                }
            }
            // O planejador não usa estes materiais.
            Action::Divine | Action::Fracture | Action::Flux | Action::Socket | Action::Bloodmark | Action::Forgemark => String::new(),
        }
    }

    /// O passo em palavras: o material com os presságios, ou a base nova.
    fn step_text(&self, dict: Dictionary, view: GameView<'_>, step: &Step) -> String {
        match step {
            Step::Use { mat, omens } => {
                let name = mat_name(view, mat);
                let omens: Vec<String> = omens.iter().filter_map(|id| craft::omen(id)).map(|o| shown(view, o.name)).collect();
                if omens.is_empty() { name } else { dict.tp("plan.step.with", &[("mat", &name), ("extra", &omens.join(" + "))]) }
            }
            Step::NewBase => {
                let (base, ilvl) = self.new_base_words(view);
                dict.tp("plan.step.newBase", &[("base", &base), ("ilvl", &ilvl)])
            }
            Step::Reroll(id) => {
                let omen = craft::omen(id).map(|o| shown(view, o.name)).unwrap_or_default();
                dict.tp("plan.step.reroll", &[("extra", &omen)])
            }
        }
    }

    /// A faixa de baixo: de onde vêm as cotações e quantos materiais estão sem preço.
    fn quotes<'a>(&'a self, theme: Theme, dict: Dictionary, prices: Option<&CraftPrices>) -> Element<'a, Up> {
        let source = if prices.is_some_and(|p| !p.is_empty()) { dict.t("plan.quotesFrom") } else { dict.t("plan.quotesNone") };
        let mut line = Row::new()
            .spacing(theme.px(14.0))
            .align_y(iced::Alignment::Center)
            .push(eyebrow(theme, dict.t("plan.quotes"), tk::COPPER))
            .push(container(text(source).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2)).width(Length::Fill));
        let typed = self.typed_prices();
        let missing = self.unpriced().into_iter().filter(|name| !typed.contains_key(&name.to_lowercase())).count();
        if missing > 0 {
            line = line.push(widgets::state_pill(theme, dict.tp("plan.unpricedN", &[("n", &missing.to_string())]), Fs::Xs, tk::WARN));
        }
        container(line)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(7.0), theme.px(14.0)]))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::BG_2)),
                border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS) },
                ..Default::default()
            })
            .into()
    }
}

/// O nome de uma receita, com o material dela (a essência) e, na versão com o Omen of Homogenising Exaltation das
/// receitas de Essência, Perfect e Profanação, o presságio.
fn recipe_name(dict: Dictionary, view: GameView<'_>, spec: &RecipeSpec) -> String {
    let name = dict.t(spec.id.key());
    let name = match (&spec.essence, spec.id) {
        (Some((mat, _)), RecipeId::Essence | RecipeId::Perfect) => format!("{name}: {}", mat_name(view, mat)),
        _ => name,
    };
    if spec.homo && spec.id != RecipeId::Homogenising {
        dict.tp("plan.recipe.withHomo", &[("name", &name)])
    } else {
        name
    }
}

/// Uma chance em por cento, sem o "%": inteira, ou com uma casa quando é menor que 10% (1 em 59 não vira "2").
fn chance_text(chance: f64) -> String {
    let pct = chance * 100.0;
    if pct > 0.0 && pct < 9.95 { format!("{pct:.1}") } else { format!("{pct:.0}") }
}

/// A raridade pelo nome do jogo.
fn rarity_word(dict: Dictionary, rarity: Rarity) -> String {
    dict.t(match rarity {
        Rarity::Normal => "plan.rarity.normal",
        Rarity::Magic => "plan.rarity.magic",
        Rarity::Rare => "plan.rarity.rare",
    })
}

/// Os ícones de um passo: o do material e os dos presságios.
fn step_icon_list<'a>(theme: Theme, view: GameView<'_>, step: &Step, side: f32) -> Vec<Element<'a, Up>> {
    match step {
        Step::Use { mat, omens } => {
            let mut icons: Vec<Element<'a, Up>> = named_icon(view, &mat.name, side).into_iter().collect();
            icons.extend(omens.iter().filter_map(|id| craft::omen(id)).filter_map(|o| named_icon(view, o.name, side)));
            icons
        }
        Step::NewBase => vec![widgets::glyph(theme, Icon::Plus, side * 0.6, tk::MUTED)],
        Step::Reroll(id) => craft::omen(id).and_then(|o| named_icon(view, o.name, side)).into_iter().collect(),
    }
}

/// Os nomes em inglês dos materiais e presságios de um passo.
fn step_names(step: &Step) -> Vec<&str> {
    match step {
        Step::Use { mat, omens } => std::iter::once(mat.name.as_str()).chain(omens.iter().filter_map(|id| craft::omen(id)).map(|o| o.name)).collect(),
        Step::NewBase => Vec::new(),
        Step::Reroll(id) => craft::omen(id).map(|o| o.name).into_iter().collect(),
    }
}

/// "Terminam em até 10 passos: 12% · em até 20: 40% · em até 50: 85%."
fn within_text(dict: Dictionary, within: &[f64; 3]) -> String {
    let pct = |p: f64| format!("{:.0}", p * 100.0);
    dict.tp(
        "plan.note.within",
        &[
            ("n1", &WITHIN[0].to_string()),
            ("a", &pct(within[0])),
            ("n2", &WITHIN[1].to_string()),
            ("b", &pct(within[1])),
            ("n3", &WITHIN[2].to_string()),
            ("c", &pct(within[2])),
        ],
    )
}

/// As colunas de número da tabela das receitas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Col {
    Mean,
    P90,
    Moves,
    MovesP90,
    Bases,
}

impl Col {
    const fn label_key(self) -> &'static str {
        match self {
            Self::Mean => "plan.col.mean",
            Self::P90 => "plan.col.p90",
            Self::Moves => "plan.col.moves",
            Self::MovesP90 => "plan.col.movesP90",
            Self::Bases => "plan.col.bases",
        }
    }
}

/// Os ícones dos materiais de uma receita, sem repetir.
fn step_icons<'a>(theme: Theme, view: GameView<'_>, steps: &[craft_plan::StepStat], side: f32) -> Element<'a, Up> {
    let mut seen: Vec<String> = Vec::new();
    let mut ordered: Vec<&craft_plan::StepStat> = steps.iter().filter(|s| s.per_run > 0.0).collect();
    ordered.sort_by(|a, b| a.first.total_cmp(&b.first));
    let mut line = Row::new().spacing(theme.px(2.0));
    for stat in ordered {
        for name in step_names(&stat.step) {
            if seen.iter().any(|n| n == name) || seen.len() >= 8 {
                continue;
            }
            seen.push(name.to_owned());
            line = line.extend(named_icon(view, name, side));
        }
    }
    line.into()
}

/// Um painel da coluna da esquerda.
fn card<'a>(content: Column<'a, Up>) -> Element<'a, Up> {
    widgets::panel(content).padding(0).width(Length::Fill).clip(true).into()
}

/// Um destaque: o fundo um pouco mais claro e a borda na cor dada.
fn highlight<'a>(theme: Theme, content: Element<'a, Up>, edge: Color) -> Element<'a, Up> {
    container(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(16.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// O rótulo em versal, espaçado, numa cor.
fn eyebrow<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Up> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(color).into()
}

/// A cabeça de um lado (PREFIXOS, "2 de 3").
fn side_head<'a>(theme: Theme, label: String, count: String) -> Element<'a, Up> {
    container(
        row![container(eyebrow(theme, label, tk::COPPER)).width(Length::Fill), note(theme, count, tk::MUTED)].align_y(iced::Alignment::Center),
    )
    .padding(Padding { top: theme.px(10.0), right: 0.0, bottom: theme.px(2.0), left: 0.0 })
    .into()
}

/// Um texto do tamanho do corpo.
fn line<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Up> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color).into()
}

/// O ponto de cor de um estado (tudo certo, aviso, problema).
fn dot<'a>(theme: Theme, color: Color) -> Element<'a, Up> {
    let side = theme.px(8.0);
    container(Space::new().width(Length::Fixed(side)).height(Length::Fixed(side)))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O número de um passo num círculo.
fn circle<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Up> {
    let side = theme.px(28.0);
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Uma linha da tabela das receitas: a posição, a receita e as cinco colunas de número, alinhadas à direita (a última,
/// das bases, mais estreita).
fn table_row<'a>(theme: Theme, rank: Element<'a, Up>, name: Element<'a, Up>, numbers: [Element<'a, Up>; 5]) -> Element<'a, Up> {
    let last = numbers.len() - 1;
    let cells = numbers.into_iter().enumerate().map(|(i, content)| -> Element<'a, Up> {
        let width = if i == last { BASES_COL } else { NUMBER_COL };
        container(content).width(Length::Fixed(theme.px(width))).align_x(iced::alignment::Horizontal::Right).into()
    });
    row![
        container(rank).width(Length::Fixed(theme.px(RANK_COL))).align_x(iced::alignment::Horizontal::Center),
        container(name).width(Length::Fill),
    ]
    .extend(cells)
    .spacing(theme.px(12.0))
    .align_y(iced::Alignment::Center)
    .into()
}

#[cfg(test)]
mod testes {
    use super::*;
    use gde_core::craft::bench::Rng;

    fn arco_raro() -> String {
        let mut bench = Bench::open("Bows", 82).expect("arco");
        bench.pick_base("Heavy Bow");
        let mut rng = Rng::new(11);
        let alchemy = craft::currency("alchemy").expect("alchemy");
        bench.apply(alchemy, &[], &mut || rng.next_f64()).expect("alchemy");
        bench.copy_text()
    }

    fn anel() -> String {
        let mut bench = Bench::open("Rings", 82).expect("anel");
        bench.pick_base("Ruby Ring");
        bench.copy_text()
    }

    /// O plano guiado: os três passos seguem o estado, o anel de exemplo entra pelo mesmo leitor do Colar, a lista por
    /// assunto pede e deixa de pedir um tipo, e colar de novo um item da mesma classe guarda os alvos e continua o plano.
    #[test]
    fn o_plano_guiado_segue_os_tres_passos() {
        com_dados(|view| {
            let mut planner = Planner::default();
            assert_eq!((planner.view, planner.stage()), (View::Guided, Stage::Paste), "a subaba abre no plano guiado");
            let _ = planner.update(Message::PasteExample, view, None);
            let item = &planner.pasted.as_ref().expect("o anel de exemplo").item;
            assert_eq!((item.base.name.as_str(), item.rarity), ("Ruby Ring", Rarity::Normal));
            assert_eq!(planner.stage(), Stage::Targets);
            // Por assunto: a vida é do primeiro assunto; a resistência, do segundo (e não do dano, apesar da tag elemental).
            let tipo = |fam: &str| planner.options.iter().find(|o| o.fam == fam).expect("o tipo").clone();
            let (vida, frio) = (tipo("IncreasedLife"), tipo("ColdResistance"));
            assert_eq!((guide::subject_of(&vida.best), guide::subject_of(&frio.best)), (Some(0), Some(1)));
            let _ = planner.update(Message::Pick(vida.kind.clone()), view, None);
            let _ = planner.update(Message::Pick(frio.kind.clone()), view, None);
            assert_eq!(planner.targets.len(), 2);
            let _ = planner.update(Message::Pick(frio.kind.clone()), view, None);
            assert_eq!(planner.targets.len(), 1, "o segundo clique deixa de pedir");
            let _ = planner.update(Message::Pick(frio.kind), view, None);
            // A conta leva ao passo 3; dá para voltar ao 2 e ir de novo ao 3, mas não a um passo que ainda não existe.
            assert!(matches!(planner.update(Message::Calc, view, None), Act::Work(_)));
            assert_eq!(planner.stage(), Stage::Plan);
            let _ = planner.update(Message::Stage(Stage::Targets), view, None);
            assert_eq!(planner.stage(), Stage::Targets);
            let _ = planner.update(Message::Stage(Stage::Plan), view, None);
            assert_eq!(planner.stage(), Stage::Plan);
            // Marcar um passo, aceitar o risco e dizer o que saiu: cada um liga e desliga.
            let _ = planner.update(Message::Done(1), view, None);
            assert_eq!(planner.done, [1]);
            let _ = planner.update(Message::Done(1), view, None);
            assert!(planner.done.is_empty());
            let _ = planner.update(Message::Risk(true), view, None);
            let _ = planner.update(Message::Outcome(2), view, None);
            assert_eq!((planner.risk, planner.outcome), (true, Some(2)));
            let _ = planner.update(Message::Outcome(2), view, None);
            assert_eq!(planner.outcome, None);
            // "Tenho: refazer o plano" marca o material que começa desmarcado e pede a conta de novo.
            let _ = planner.update(Message::Cancel, view, None);
            assert!(!planner.material_on("Omen of Light"));
            assert!(matches!(planner.update(Message::Unlock("Omen of Light".to_owned()), view, None), Act::Work(_)));
            assert!(planner.material_on("Omen of Light"));
            // Colar de novo um anel guarda os alvos e, com a conta feita, continua o plano dali.
            assert!(matches!(planner.update(Message::Pasted(Some(anel())), view, None), Act::Work(_)), "colar de novo refaz o plano");
            assert_eq!((planner.targets.len(), planner.stage()), (2, Stage::Plan));
            // Outra classe de item: os alvos saem, e o passo volta a ser o 2.
            let _ = planner.update(Message::Pasted(Some(arco_raro())), view, None);
            assert!(planner.targets.is_empty());
            assert_eq!(planner.stage(), Stage::Targets);
            // Na tela completa, colar não dispara conta nenhuma.
            let _ = planner.update(Message::View(View::Recipes), view, None);
            let _ = planner.update(Message::ToggleMod(0), view, None);
            assert!(matches!(planner.update(Message::Pasted(Some(arco_raro())), view, None), Act::None));
        });
    }

    fn com_dados<T>(f: impl FnOnce(GameView<'_>) -> T) -> T {
        static DATA: std::sync::OnceLock<gde_core::GameData> = std::sync::OnceLock::new();
        let data = DATA.get_or_init(|| gde_core::GameData::load().expect("dados do jogo"));
        f(GameView { data, lang: gde_core::UiLang::PtBr, names: gde_core::config::GameNames::En })
    }

    /// Colar um item, marcar um modificador dele como alvo e Calcular: sai a primeira conta para rodar fora da
    /// interface, e a resposta de uma conta velha (outra geração) não entra.
    #[test]
    fn colar_marcar_e_calcular() {
        com_dados(|view| {
            let mut planner = Planner::default();
            assert!(matches!(planner.update(Message::Paste, view, None), Act::Paste), "o Colar pede a leitura à raiz");
            let _ = planner.update(Message::Pasted(Some(arco_raro())), view, None);
            assert!(planner.pasted.is_some(), "o arco virou ponto de partida: {:?}", planner.paste_error);
            assert!(!planner.can_calc(), "sem alvo não calcula");
            let _ = planner.update(Message::ToggleMod(0), view, None);
            assert_eq!(planner.targets.len(), 1);
            // Só o que o item já tem: nada a calcular.
            assert!(matches!(planner.update(Message::Calc, view, None), Act::None));
            assert_eq!(planner.note, Some("plan.alreadyDone"));
            // Um alvo que falta, de uma família que o item não tem, no lado com lugar.
            let falta = planner.missing_kind().expect("um tipo que falta");
            let _ = planner.update(Message::Add(falta), view, None);
            assert_eq!(planner.targets.len(), 2);
            assert!(planner.problems().is_empty(), "{:?}", planner.problems());
            let Act::Work(job) = planner.update(Message::Calc, view, None) else { panic!("a primeira conta") };
            assert!(planner.busy());
            assert!(!planner.can_calc(), "uma conta por vez");
            // A resposta de outra geração fica de fora.
            let gen = job.gen;
            let _ = planner.update(Message::Finished(gen + 7, None), view, None);
            assert!(planner.results.is_empty());
            // Cancelar solta a conta; a resposta dela, quando chegar, não entra.
            let _ = planner.update(Message::Cancel, view, None);
            assert!(!planner.busy());
            let _ = planner.update(Message::Finished(gen, None), view, None);
            assert!(planner.results.is_empty());
        });
    }

    /// O texto que não é item não troca o item colado: fica o aviso.
    #[test]
    fn texto_que_nao_e_item() {
        com_dados(|view| {
            let mut planner = Planner::default();
            let _ = planner.update(Message::Pasted(Some(arco_raro())), view, None);
            let _ = planner.update(Message::Pasted(Some("olá".into())), view, None);
            assert!(planner.pasted.is_some(), "o arco continua");
            assert_eq!(planner.paste_error.as_ref().map(|e| e.0), Some("plan.paste.notItem"));
            let _ = planner.update(Message::Pasted(None), view, None);
            assert_eq!(planner.paste_error.as_ref().map(|e| e.0), Some("plan.paste.empty"));
        });
    }

    /// A moeda dos valores troca só a tela: sem a cotação dela, os valores ficam em Exalted, com o aviso.
    #[test]
    fn a_moeda_do_total() {
        com_dados(|view| {
            let mut quotes = CraftPrices::default();
            // 1 Divine = 100 Exalted; o Chaos sai a 0,05 Divine, 5 Exalted.
            quotes.add("Currency", Some(100.0), [("Chaos Orb".to_owned(), 0.05)]);
            let divine = Money::new(Unit::Divine, view, Some(&quotes));
            assert!((divine.per - 100.0).abs() < 1e-9 && !divine.fell_back);
            let chaos = Money::new(Unit::Chaos, view, Some(&quotes));
            assert!((chaos.per - 5.0).abs() < 1e-9 && !chaos.fell_back);
            let sem = Money::new(Unit::Divine, view, None);
            assert!(sem.fell_back && (sem.per - 1.0).abs() < 1e-9);
            assert!(!Money::new(Unit::Exalted, view, None).fell_back);
            assert!(sem.missing(Dictionary::new(gde_core::UiLang::En), view).is_some());
            assert!(divine.missing(Dictionary::new(gde_core::UiLang::En), view).is_none());
        });
    }

    /// A lista "Materiais na conta" segue os alvos; o Omen of Homogenising Exaltation começa desmarcado; marcar ou
    /// desmarcar deixa a conta velha e muda o que vai para a conta.
    #[test]
    fn os_materiais_marcados_vao_para_a_conta() {
        com_dados(|view| {
            let mut planner = Planner::default();
            let _ = planner.update(Message::Pasted(Some(arco_raro())), view, None);
            assert!(planner.materials.iter().any(|m| m.name == "Perfect Exalted Orb"), "{:?}", planner.materials);
            assert!(!planner.material_on("Omen of Homogenising Exaltation"), "começa desmarcado");
            assert!(!planner.material_on("Omen of Dextral Erasure"), "começa desmarcado");
            assert!(!planner.material_on("Omen of Light"), "começa desmarcado");
            assert!(planner.material_on("Omen of Sinistral Exaltation"));
            let mut ordenado: Vec<String> = DEFAULT_OFF.iter().map(|n| n.to_lowercase()).collect();
            ordenado.sort();
            assert_eq!(planner.off(), ordenado);
            planner.results = vec![receita_de_teste(RecipeId::Chaos, 10.0, 200.0)];
            let _ = planner.update(Message::Material("Omen of Sinistral Exaltation".into()), view, None);
            assert!(planner.stale, "desmarcar deixa a conta velha");
            assert!(!planner.material_on("Omen of Sinistral Exaltation"));
            let _ = planner.update(Message::Material("Omen of Homogenising Exaltation".into()), view, None);
            assert!(planner.material_on("Omen of Homogenising Exaltation"), "marcado pelo jogador");
            let off = planner.off();
            assert!(off.contains(&"omen of sinistral exaltation".to_owned()), "{off:?}");
            assert!(!off.contains(&"omen of homogenising exaltation".to_owned()), "{off:?}");
            assert_eq!(off.len(), DEFAULT_OFF.len(), "{off:?}");
            let _ = planner.update(Message::Material("Omen of Sinistral Exaltation".into()), view, None);
            for nome in DEFAULT_OFF.iter().filter(|n| !n.eq_ignore_ascii_case("Omen of Homogenising Exaltation")) {
                let _ = planner.update(Message::Material((*nome).into()), view, None);
            }
            assert!(planner.off().is_empty(), "tudo marcado");
        });
    }

    fn receita_de_teste(id: RecipeId, mean: f64, moves: f64) -> RecipeResult {
        RecipeResult {
            spec: RecipeSpec { id, restart: false, essence: None, homo: false },
            tier: craft::MatTier::Normal,
            runs: 100,
            finished: 100,
            mean: Some(mean),
            median: Some(mean),
            p90: Some(mean),
            bases: 0.0,
            rel_error: 0.01,
            unpriced: Vec::new(),
            steps: Vec::new(),
            moves: Some(moves),
            moves_median: Some(moves),
            moves_p90: Some(moves),
            within: [0.0; 3],
            reveals: false,
            lost: 0.0,
            luck: 0.0,
            stopped: 0.0,
            outline: None,
        }
    }

    /// As receitas vão pelos passos, com o custo só de referência: a de menos passos vem primeiro mesmo sendo a mais
    /// cara, e a primeira coluna é a dos passos.
    #[test]
    fn as_receitas_vao_por_passos() {
        let mut results = vec![receita_de_teste(RecipeId::Chaos, 10.0, 200.0), receita_de_teste(RecipeId::Essence, 50.0, 8.0)];
        craft_plan::rank(&mut results);
        assert_eq!(results[0].spec.id, RecipeId::Essence, "menos passos primeiro, mesmo mais cara");
        assert_eq!(Planner::columns()[0], Col::Moves);
    }

    /// O preço digitado aceita vírgula e ponto; vazio é "sem valor".
    #[test]
    fn precos_digitados() {
        assert_eq!(parse_price("1,5"), Some(1.5));
        assert_eq!(parse_price("2.25"), Some(2.25));
        assert_eq!(parse_price(""), None);
        assert_eq!(price_chars("1a2,3,4"), "12,34");
    }
}
