//! O comparador com o PoB2 do lado do app (Fase C4 de `docs/PLANO_COMPARADOR_POB2.md`): o motor (o processo `--pob`)
//! dividido entre as threads dos pedidos, o card por cima do jogo e as frases do veredito, que a aba PoB2 também usa.
//!
//! - O motor abre na primeira comparação e fecha sozinho depois de [`IDLE`] parado: os ~350 MB do PoB2 voltam ao
//!   sistema. Cada pedido roda numa thread ([`crate::net_task::blocking`]), e o motor fica atrás de um `Mutex`: dois
//!   pedidos seguidos esperam a vez.
//! - O card mora na janela de preço (o mesmo lugar, o mesmo jeito de fechar) e nunca aparece junto com a checagem de
//!   preço. A tecla de novo **no mesmo item** mostra o próximo slot sem refazer a conta (decidido na C3).
//! - O item copiado em português é traduzido para o inglês do PoB2 pelo `item_lang`, com os dicionários que a
//!   checagem de preço também usa. O que o PoB2 não reconhece fica fora da conta, e o card diz quantas linhas foram.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gde_core::config::{AppConfig, GameNames};
use gde_core::item::lang::{self as item_lang, PtDicts};
use gde_core::overlay::{Point, Rect};
use gde_core::pob::skills::SkillDps;
use gde_core::pob::trade::{StatWeight, TradeWeights, WeightOptions};
use gde_core::pob::{self, BuildSummary, Comparison};
use gde_core::pob::verdict::{self as pob_verdict, Attr, Band, Reason, Row, StatKey, Verdict, LIMITS};
use gde_core::price::check::PriceLinger;
use gde_core::{Dictionary, UiLang};
use gde_pob::{Client, Code, Failure};

use crate::overlays::pob_card::{
    CardBody, CardView, ChangeRow, PobCommand, SlotLine, StateView, Tone, VerdictView,
};
use crate::overlays::price::{PriceFrame, PriceView, ResultView};
use crate::overlays::Spot;

/// O PoB2 parado há este tempo fecha sozinho.
pub const IDLE: Duration = Duration::from_secs(5 * 60);
/// As versões do PoB2 com que o Guia foi conferido: a 0.23.1 (a do Rusty PoB do Flathub, em 04/12/2026), a 0.24.0 (o
/// PoB2 oficial no Windows, em 09/12/2026), a 0.25.0 (a da 1.0 do jogo, pelo código-fonte dela, no Windows, em
/// 11/12/2026), a 0.26.0 (o PoB2 oficial instalado no Windows, em 14/12/2026), a 0.27.0 (o mesmo, em 21/12/2026), a
/// 0.28.0 (pelo código-fonte dela) e a 0.28.1 (o PoB2 oficial instalado no Windows), as duas em 26/12/2026. A última é a
/// que o aviso cita.
pub const TESTED: &[&str] = &["0.23.1", "0.24.0", "0.25.0", "0.26.0", "0.27.0", "0.28.0", "0.28.1"];

/// A versão do PoB2 está entre as conferidas?
pub fn is_tested(version: Option<&str>) -> bool {
    version.is_some_and(|version| TESTED.contains(&version))
}

/// A última versão conferida, a que o aviso cita.
pub fn latest_tested() -> &'static str {
    TESTED[TESTED.len() - 1]
}
/// Quanto a primeira comparação leva, para o aviso (subir o PoB2 e carregar a build: 2 s medidos na C2).
pub const OPENING_SECONDS: u32 = 3;
/// Quantas diferenças o card mostra antes do "Todas as diferenças".
const TOP: usize = 3;
/// Logo depois de abrir, o mesmo atalho é a tecla segurada se repetindo (como na janela de preço).
const REPEAT: Duration = Duration::from_millis(1200);

// ───────────────────────── o motor ─────────────────────────

/// O motor, dividido entre as threads dos pedidos. Barato de clonar.
#[derive(Clone, Default)]
pub struct Motor(Arc<Mutex<Engine>>);

#[derive(Default)]
struct Engine {
    client: Option<Client>,
    program: Option<PathBuf>,
    loaded: Option<PathBuf>,
    summary: Option<BuildSummary>,
    /// Os pesos da busca de upgrades já calculados (veja [`Motor::trade_weights`]).
    weights: WeightsCache,
}

/// O que o Guia troca na build só na memória do PoB2, em cada pedido. Um `Option<u32>` sozinho é a habilidade principal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Using {
    /// A habilidade principal escolhida no Guia (o grupo de gemas); `None`, a do PoB2.
    pub main: Option<u32>,
    /// O conjunto de armas escolhido na busca de upgrades (1, 2 ou 3); `None`, o da build.
    pub weapon_set: Option<u32>,
}

impl From<Option<u32>> for Using {
    fn from(main: Option<u32>) -> Self {
        Self { main, weapon_set: None }
    }
}

impl Engine {
    /// Abre o PoB2 e a build, se ainda não estão, com a habilidade principal e o conjunto de armas de `using`. Devolve a
    /// versão do PoB2.
    fn ready(&mut self, program: &Path, build: &Path, using: Using) -> Result<Option<String>, Failure> {
        if self.program.as_deref() != Some(program) {
            self.loaded = None;
            self.program = Some(program.to_path_buf());
        }
        let client = self.client.get_or_insert_with(Client::for_app);
        client.set_main(using.main);
        client.set_weapon_set(using.weapon_set);
        let status = client.open(program)?;
        if self.loaded.as_deref() != Some(build) {
            self.loaded = None;
            self.summary = Some(client.load_build(build)?);
            self.loaded = Some(build.to_path_buf());
        }
        Ok(status.version)
    }
}

/// O cliente sumiu depois de [`Engine::ready`] (não acontece: ele o cria).
fn no_client() -> Failure {
    Failure::new(Code::NotOpen, "motor sem cliente")
}

/// O que a busca de upgrades pede ao PoB2 para calcular os pesos de um slot.
#[derive(Debug, Clone, PartialEq)]
pub struct WeightsAsk {
    /// O slot do PoB2 (`Helmet`, `Ring 1`).
    pub slot: String,
    /// O item copiado no jogo, já em inglês, que fica no slot durante a conta.
    pub item: Option<String>,
    pub weights: Vec<StatWeight>,
    pub options: WeightOptions,
}

/// De onde saíram uns pesos: o pedido, a build (e quando foi salva), o PoB2 (e a versão), a habilidade principal e o
/// conjunto de armas.
#[derive(Debug, Clone, PartialEq)]
struct WeightsKey {
    ask: WeightsAsk,
    program: PathBuf,
    build: PathBuf,
    saved_ms: Option<i64>,
    version: Option<String>,
    using: Using,
}

/// Os últimos pesos calculados, do mais velho para o mais novo.
#[derive(Default)]
struct WeightsCache(Vec<(WeightsKey, TradeWeights)>);

impl WeightsCache {
    /// Quantos ficam guardados (cada um tem só os modificadores de um slot: poucos KB).
    const KEEP: usize = 8;

    fn get(&mut self, key: &WeightsKey) -> Option<TradeWeights> {
        let at = self.0.iter().position(|(k, _)| k == key)?;
        let entry = self.0.remove(at);
        let weights = entry.1.clone();
        self.0.push(entry);
        Some(weights)
    }

    fn keep(&mut self, key: WeightsKey, weights: TradeWeights) {
        self.0.retain(|(k, _)| *k != key);
        if self.0.len() >= Self::KEEP {
            self.0.remove(0);
        }
        self.0.push((key, weights));
    }
}

/// O que comparar: a pasta do PoB2, a build e o item como o jogo copiou.
#[derive(Clone)]
pub struct Ask {
    pub program: PathBuf,
    pub build: PathBuf,
    pub text: String,
    /// A habilidade principal escolhida no Guia para a build (o grupo de gemas; `None`: a do PoB2).
    pub main: Option<u32>,
    /// Os dicionários do português já carregados; sem eles (e com item em português), o pedido os carrega.
    pub pt: Option<Arc<PtDicts>>,
    /// Para carregar os dicionários: a rede e os nomes do jogo ao contrário.
    pub api: Arc<dyn gde_net::TradeApi>,
    pub names: Arc<gde_core::data::ReverseNames>,
}

/// A comparação pronta.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub comparison: Comparison,
    pub verdict: Verdict,
    /// A versão do PoB2 que fez a conta.
    pub version: Option<String>,
    /// A classe da build (para o rótulo do card).
    pub class: String,
    /// Quando a build foi salva (milissegundos desde a época).
    pub saved_ms: Option<i64>,
    pub build: PathBuf,
    /// O texto do item como chegou (o copiado no jogo, no idioma dele, ou o colado): o Comparar mostra o item com ele.
    pub text: String,
}

/// Por que a comparação não saiu.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// O PoB2 não foi achado.
    NoPob,
    /// Nenhuma build escolhida; quantas há salvas.
    NoBuild(usize),
    /// O motor recusou ou caiu.
    Failed(Failure),
    /// O item é de um cliente em português e os dicionários não vieram.
    Translate,
}

/// A resposta de um pedido, com os dicionários que ele carregou (para guardar).
#[derive(Debug, Clone)]
pub struct Answer {
    pub result: Result<Outcome, Problem>,
    pub pt: Option<Arc<PtDicts>>,
}

impl Motor {
    /// Um motor com este cliente (os exemplos passam o `gde-pob-motor`; o app usa o próprio executável).
    pub fn with_client(client: Client) -> Self {
        Self(Arc::new(Mutex::new(Engine { client: Some(client), ..Engine::default() })))
    }

    /// Compara. **Bloqueante**: roda numa thread.
    pub fn compare(&self, ask: Ask) -> Answer {
        let Ask { program, build, main, text, pt, api, names } = ask;
        let copied = text.clone();
        let (text, loaded_pt) = match english_text(text, pt, api.as_ref(), &names) {
            Ok(done) => done,
            Err(problem) => return Answer { result: Err(problem), pt: None },
        };
        let result = self.run(&program, &build, main, &text).map_err(Problem::Failed);
        let result = result.map(|outcome| Outcome { text: copied, ..outcome });
        Answer { result, pt: loaded_pt }
    }

    /// Abre o PoB2 e a build (se ainda não estão) e roda `work` com o cliente. `using` é a habilidade principal escolhida no
    /// Guia (e, na busca, o conjunto de armas), que vai junto em cada pedido do `work`. **Bloqueante.**
    pub fn session<R>(
        &self,
        program: &Path,
        build: &Path,
        using: impl Into<Using>,
        work: impl FnOnce(&mut Client, Session<'_>) -> Result<R, Failure>,
    ) -> Result<R, Failure> {
        let mut engine = self.lock();
        let engine = &mut *engine;
        let version = engine.ready(program, build, using.into())?;
        let client = engine.client.as_mut().ok_or_else(no_client)?;
        work(client, Session { version, summary: engine.summary.as_ref() })
    }

    /// Os pesos da busca de upgrades de um slot, pela conta do PoB2 (de 0,2 a 2,4 s com uma build de verdade, medido em
    /// 11/12/2026), e o resumo da build. Ficam guardados: buscar de novo o mesmo slot, com o mesmo item e os mesmos pesos,
    /// na mesma build salva e no mesmo PoB2 (só o preço, a página ou a liga mudaram), não refaz a conta. A build salva de
    /// novo, outra habilidade principal, outro conjunto de armas ou outro PoB2 contam de novo. **Bloqueante.**
    pub fn trade_weights(
        &self,
        program: &Path,
        build: &Path,
        using: impl Into<Using>,
        ask: &WeightsAsk,
    ) -> Result<(TradeWeights, Option<BuildSummary>), Failure> {
        let using = using.into();
        let mut engine = self.lock();
        let engine = &mut *engine;
        let version = engine.ready(program, build, using)?;
        let client = engine.client.as_mut().ok_or_else(no_client)?;
        let key = WeightsKey {
            ask: ask.clone(),
            program: program.to_path_buf(),
            build: build.to_path_buf(),
            saved_ms: saved_ms(build),
            version,
            using: Using { main: client.main(), ..using },
        };
        if let Some(weights) = engine.weights.get(&key) {
            return Ok((weights, engine.summary.clone()));
        }
        let weights = client.trade_query(&ask.slot, ask.item.as_deref(), &ask.weights, ask.options)?;
        engine.weights.keep(key, weights.clone());
        Ok((weights, engine.summary.clone()))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Engine> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn run(&self, program: &Path, build: &Path, main: Option<u32>, text: &str) -> Result<Outcome, Failure> {
        self.session(program, build, main, |client, session| {
            let comparison = client.evaluate(text)?;
            let verdict = pob_verdict::judge(&comparison);
            Ok(Outcome {
                comparison,
                verdict,
                version: session.version,
                class: session.summary.map(|s| s.class.clone()).unwrap_or_default(),
                saved_ms: saved_ms(build),
                build: build.to_path_buf(),
                text: String::new(),
            })
        })
    }

    /// As habilidades da build com o DPS de cada uma como principal (o PoB2 recalcula a build uma vez por grupo de
    /// gemas). **Bloqueante.**
    pub fn skills(&self, program: &Path, build: &Path, main: Option<u32>) -> Result<Vec<SkillDps>, Failure> {
        self.session(program, build, main, |client, _| client.skills())
    }

    /// Os números da build com a habilidade principal `main`, pela conta do PoB2 (sem os itens nem os grupos de gemas,
    /// que vêm da build salva). **Bloqueante.**
    pub fn numbers(&self, program: &Path, build: &Path, main: Option<u32>) -> Result<BuildSummary, Failure> {
        self.session(program, build, main, |client, _| client.summary())
    }

    /// O PoB2 está aberto? Ocupado (um pedido no meio) conta como aberto.
    pub fn running(&self) -> bool {
        match self.0.try_lock() {
            Ok(mut engine) => engine.client.as_mut().is_some_and(Client::is_running),
            Err(_) => true,
        }
    }

    /// Fecha o PoB2 parado há `after`. **Bloqueante** (até uns segundos): roda numa thread. `true` se fechou.
    pub fn close_if_idle(&self, after: Duration) -> bool {
        let Ok(mut engine) = self.0.try_lock() else { return false };
        engine.client.as_mut().is_some_and(|client| client.close_if_idle(after))
    }

    /// Fecha o PoB2 agora (o app saindo). **Bloqueante.**
    pub fn close(&self) {
        if let Ok(mut engine) = self.0.lock() {
            if let Some(client) = engine.client.as_mut() {
                client.close();
            }
        }
    }
}

/// O que o motor sabe da build aberta, para quem roda dentro de [`Motor::session`].
pub struct Session<'a> {
    /// A versão do PoB2.
    pub version: Option<String>,
    pub summary: Option<&'a BuildSummary>,
}

/// Quando a build foi salva (milissegundos desde a época).
pub fn saved_ms(build: &Path) -> Option<i64> {
    std::fs::metadata(build)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|since| since.as_millis() as i64)
}

/// O item como o PoB2 lê: traduzido do português (com os dicionários dados ou carregados agora, que voltam para serem
/// guardados) e no formato do Ctrl+C comum (o atalho copia o detalhado, Ctrl+Alt+C).
pub fn english_text(
    text: String,
    pt: Option<Arc<PtDicts>>,
    api: &dyn gde_net::TradeApi,
    names: &gde_core::data::ReverseNames,
) -> Result<(String, Option<Arc<PtDicts>>), Problem> {
    let mut loaded = None;
    let text = if item_lang::is_pt_item_text(&text) {
        let dicts = match pt {
            Some(dicts) => dicts,
            None => {
                let dicts = Arc::new(crate::price::load_pt(api, names).map_err(|_| Problem::Translate)?);
                loaded = Some(dicts.clone());
                dicts
            }
        };
        item_lang::translate_item_text(&text, &dicts)
    } else {
        text
    };
    Ok((pob::plain_item_text(&text), loaded))
}

// ───────────────────────── o card ─────────────────────────

/// Por onde o pedido vai: o PoB2 e a build achados, ou por que não.
#[derive(Debug, Clone, PartialEq)]
pub enum Setup {
    NoPob,
    NoBuild(usize),
    Ready { program: PathBuf, build: PathBuf },
}

/// Em que pé está o card.
#[derive(Debug, Clone)]
enum Phase {
    /// Esperando o PoB2. `opening` = o motor estava fechado (a primeira conta demora).
    Busy { opening: bool },
    Ready(Box<Outcome>),
    Problem(Problem),
}

struct Open {
    serial: u64,
    digest: u64,
    /// O item como o jogo copiou: o nome no idioma do jogo.
    head: Head,
    spot: Spot,
    blocked: bool,
    since: Instant,
    linger: PriceLinger,
    rect: Option<Rect>,
    phase: Phase,
    /// O slot escolhido (`None`: o recomendado).
    slot: Option<usize>,
    all: bool,
}

/// O nome, a base e a raridade, do texto copiado (no idioma do jogo).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Head {
    pub name: String,
    pub base: String,
    pub rarity: String,
}

impl Head {
    /// A primeira seção do item: `Rarity: Rare` (ou `Raridade: Raro`) e as linhas do nome.
    pub fn read(text: &str) -> Self {
        let mut head = Self::default();
        let mut names = Vec::new();
        for line in text.lines().map(str::trim) {
            if line.starts_with("--------") {
                break;
            }
            if let Some(value) = line.strip_prefix("Rarity: ").or_else(|| line.strip_prefix("Raridade: ")) {
                head.rarity = match value.trim() {
                    "Mágico" => "Magic",
                    "Raro" => "Rare",
                    "Único" => "Unique",
                    other => other,
                }
                .to_owned();
            } else if !line.is_empty() && !line.contains(": ") {
                names.push(line.to_owned());
            }
        }
        match names.as_slice() {
            [name, base, ..] => {
                head.name.clone_from(name);
                head.base.clone_from(base);
            }
            [name] => head.name.clone_from(name),
            [] => {}
        }
        head
    }
}

/// Um pedido que o card deixou para o app rodar.
#[derive(Debug, Clone)]
pub struct Job {
    pub token: u64,
    pub setup: (PathBuf, PathBuf),
    pub text: String,
}

/// O card no jogo.
#[derive(Default)]
pub struct Card {
    serial: u64,
    token: u64,
    open: Option<Open>,
    job: Option<Job>,
}

/// O que o clique no card pede ao app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardEffect {
    /// Abrir a janela do Guia na aba PoB2.
    OpenWindow,
}

fn digest(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

impl Card {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// Acabou de abrir (ou de trocar de slot): o atalho que chega agora é a tecla se repetindo, não um pedido novo.
    pub fn just_opened(&self, now: Instant) -> bool {
        self.open.as_ref().is_some_and(|open| now.saturating_duration_since(open.since) < REPEAT)
    }

    /// Esperando o PoB2.
    pub fn busy(&self) -> bool {
        self.open.as_ref().is_some_and(|open| matches!(open.phase, Phase::Busy { .. }))
    }

    /// O pedido que a última chamada deixou.
    pub fn take_job(&mut self) -> Option<Job> {
        self.job.take()
    }

    /// O item copiado chegou. O mesmo item com o card aberto e mais de um slot mostra o próximo slot, sem conta nova.
    /// `warm` = o PoB2 já está aberto.
    pub fn start(&mut self, text: &str, spot: Spot, blocked: bool, setup: Setup, warm: bool, now: Instant) {
        let found = digest(text);
        if let Some(open) = &mut self.open {
            if open.digest == found {
                if let Phase::Ready(outcome) = &open.phase {
                    let count = outcome.verdict.slots.len();
                    if count > 1 {
                        let current = open.slot.or(outcome.verdict.best).unwrap_or(0);
                        open.slot = Some((current + 1) % count);
                        open.since = now;
                        open.linger = PriceLinger::new(spot.cursor, false);
                        open.spot = spot;
                        open.blocked = blocked;
                        return;
                    }
                }
            }
        }
        self.serial += 1;
        self.token += 1;
        let phase = match setup {
            Setup::NoPob => Phase::Problem(Problem::NoPob),
            Setup::NoBuild(count) => Phase::Problem(Problem::NoBuild(count)),
            Setup::Ready { program, build } => {
                self.job = Some(Job { token: self.token, setup: (program, build), text: text.to_owned() });
                Phase::Busy { opening: !warm }
            }
        };
        self.open = Some(Open {
            serial: self.serial,
            digest: found,
            head: Head::read(text),
            linger: PriceLinger::new(spot.cursor, false),
            spot,
            blocked,
            since: now,
            rect: None,
            phase,
            slot: None,
            all: false,
        });
    }

    /// A resposta do PoB2. `false` = era de um card que já fechou.
    pub fn done(&mut self, token: u64, result: Result<Outcome, Problem>) -> bool {
        if token != self.token {
            return false;
        }
        let Some(open) = &mut self.open else { return false };
        open.phase = match result {
            Ok(outcome) => Phase::Ready(Box::new(outcome)),
            Err(problem) => Phase::Problem(problem),
        };
        true
    }

    pub fn command(&mut self, command: PobCommand) -> Option<CardEffect> {
        let open = self.open.as_mut()?;
        match command {
            PobCommand::Slot(index) => open.slot = Some(index),
            PobCommand::More => open.all = !open.all,
            PobCommand::OpenWindow => return Some(CardEffect::OpenWindow),
        }
        None
    }

    pub fn close(&mut self) {
        if self.open.take().is_some() {
            self.token += 1;
            self.job = None;
        }
    }

    pub fn placed(&mut self, rect: Rect) {
        if let Some(open) = &mut self.open {
            open.rect = Some(rect);
        }
    }

    /// Hora de sumir? O mesmo da janela de preço que fecha sozinha. `true` = fechou agora.
    pub fn tick(&mut self, now: Instant, cursor: Option<Point>, focused: bool, holding: bool) -> bool {
        let Some(open) = &mut self.open else { return false };
        let age = now.saturating_duration_since(open.since).as_millis() as u64;
        let zoom = gde_core::overlay::Overlay::Price.zoom(open.spot.screen, open.spot.scale);
        let away = !focused || open.linger.over(cursor, open.rect, age, zoom, holding);
        if away {
            self.close();
        }
        away
    }

    /// A última comparação pronta (para a aba).
    pub fn outcome(&self) -> Option<&Outcome> {
        match &self.open.as_ref()?.phase {
            Phase::Ready(outcome) => Some(outcome),
            _ => None,
        }
    }

    /// O retrato para a janela de preço.
    pub fn frame(&self, config: &AppConfig) -> Option<PriceFrame> {
        let open = self.open.as_ref()?;
        let lang = config.ui.lang;
        let game = config.ui.game_names;
        let dict = Dictionary::new(lang).with_game(game);
        let key = config.hotkeys.pob_compare.trim();
        let mut card = CardView {
            label: dict.t("pob.card.labelBare"),
            title: open.head.name.clone(),
            subtitle: if open.head.base == open.head.name { String::new() } else { open.head.base.clone() },
            rarity: open.head.rarity.clone(),
            body: CardBody::State(StateView {
                title: dict.t("pob.card.loading"),
                detail: Vec::new(),
                tone: Tone::Text,
                busy: true,
                open_window: None,
            }),
            stamp: None,
            keys: Vec::new(),
            fullscreen: open.blocked.then(|| dict.t("pob.card.fullscreen")),
        };
        match &open.phase {
            Phase::Busy { opening } => {
                if *opening {
                    if let CardBody::State(state) = &mut card.body {
                        state.detail.push(dict.tp("pob.card.opening", &[("s", &OPENING_SECONDS.to_string())]));
                    }
                }
            }
            Phase::Problem(problem) => card.body = CardBody::State(problem_view(problem, dict, !open.blocked)),
            Phase::Ready(outcome) => {
                if !outcome.class.is_empty() {
                    card.label = dict.tp("pob.card.label", &[("class", &outcome.class)]);
                }
                if outcome.verdict.slots.is_empty() {
                    card.body = CardBody::State(StateView {
                        title: dict.t("pob.card.noSlot"),
                        detail: Vec::new(),
                        tone: Tone::Warn,
                        busy: false,
                        open_window: None,
                    });
                } else {
                    let shown = open.slot.or(outcome.verdict.best).unwrap_or(0);
                    let verdict = verdict_view(outcome, shown, open.all, !open.blocked, dict, game, lang);
                    card.body = CardBody::Verdict(Box::new(verdict));
                    card.keys = keys(outcome, shown, key, open.blocked, dict, game);
                }
                card.stamp = Some(stamp(outcome, dict));
            }
        }
        if card.keys.is_empty() && !key.is_empty() {
            card.keys.push((key.to_owned(), dict.t(if open.blocked { "pob.card.keyOther" } else { "pob.card.keyNext" })));
        }
        Some(PriceFrame {
            serial: open.serial,
            lang,
            names: game,
            motion: config.motion(),
            spot: open.spot.clone(),
            clicks_blocked: open.blocked,
            locked: false,
            view: PriceView { league: String::new(), note: None, bad: false, plan: None, result: ResultView::default() },
            pob: Some(Box::new(card)),
        })
    }
}

/// As teclas que valem: a do comparador de novo (o próximo slot do mesmo item, ou outro item).
fn keys(outcome: &Outcome, shown: usize, key: &str, blocked: bool, dict: Dictionary, game: GameNames) -> Vec<(String, String)> {
    if key.is_empty() {
        return Vec::new();
    }
    let slots = &outcome.verdict.slots;
    let next = (slots.len() > 1).then(|| pob::slot_name(&slots[(shown + 1) % slots.len()].slot, game));
    let mut out = Vec::new();
    match (next, blocked) {
        (Some(slot), false) => {
            out.push((key.to_owned(), dict.t("pob.card.keyNext")));
            out.push((key.to_owned(), dict.tp("pob.card.keyAgain", &[("slot", &slot)])));
        }
        (Some(slot), true) => {
            out.push((key.to_owned(), dict.tp("pob.card.keyAgainSame", &[("slot", &slot)])));
            out.push((key.to_owned(), dict.t("pob.card.keyOther")));
        }
        (None, false) => out.push((key.to_owned(), dict.t("pob.card.keyNext"))),
        (None, true) => out.push((key.to_owned(), dict.t("pob.card.keyOther"))),
    }
    out
}

/// "Contas do PoB2 0.23.1 com a build salva às 21:40."
fn stamp(outcome: &Outcome, dict: Dictionary) -> String {
    let version = outcome.version.clone().unwrap_or_else(|| "?".to_owned());
    let time = outcome.saved_ms.map_or_else(|| "?".to_owned(), clock);
    dict.tp("pob.card.stamp", &[("version", &version), ("time", &time)])
}

/// O estado de um problema. `clicks` = o card recebe clique (fora da tela cheia), e o botão da janela aparece.
pub fn problem_view(problem: &Problem, dict: Dictionary, clicks: bool) -> StateView {
    let open_window = clicks.then(|| dict.t("pob.card.openWindow"));
    let state = |title: &str, detail: Vec<String>, tone: Tone, open_window: Option<String>| StateView {
        title: dict.t(title),
        detail,
        tone,
        busy: false,
        open_window,
    };
    match problem {
        Problem::NoPob => {
            let hint = if cfg!(windows) { "pob.card.noPob.d.windows" } else { "pob.card.noPob.d" };
            state("pob.card.noPob", vec![dict.t(hint)], Tone::Warn, open_window)
        }
        Problem::NoBuild(count) => {
            let mut detail = vec![dict.t("pob.card.noBuild.d")];
            if *count > 0 {
                detail.push(counted(dict, "pob.card.found", *count));
            }
            state("pob.card.noBuild", detail, Tone::Warn, open_window)
        }
        Problem::Translate => state("pob.card.failed", vec![dict.t("pob.card.translate")], Tone::Warn, None),
        Problem::Failed(failure) => match failure.code {
            Code::WorkerDied | Code::WorkerTimeout | Code::WorkerFailed | Code::PobBootFailed => {
                state("pob.card.crashed", vec![dict.t("pob.card.crashed.d")], Tone::Danger, None)
            }
            Code::ItemUnsupported => state("pob.card.unsupported", Vec::new(), Tone::Warn, None),
            Code::ItemParseFailed => state("pob.card.notItem", Vec::new(), Tone::Warn, None),
            Code::PobPathInvalid | Code::NotOpen => {
                let hint = if cfg!(windows) { "pob.card.noPob.d.windows" } else { "pob.card.noPob.d" };
                state("pob.card.noPob", vec![dict.t(hint)], Tone::Warn, open_window)
            }
            Code::BuildNotFound | Code::NoBuildLoaded => state(
                "pob.card.buildGone",
                vec![dict.tp("pob.card.buildGone.d", &[("file", &file_of(&failure.message))])],
                Tone::Warn,
                open_window,
            ),
            Code::BuildTooBig | Code::BuildParseFailed => StateView {
                title: dict.tp("pob.card.buildBad", &[("file", &file_of(&failure.message))]),
                detail: Vec::new(),
                tone: Tone::Danger,
                busy: false,
                open_window,
            },
            Code::SlotInvalid | Code::SlotUnsupported | Code::BaselineInvalid => {
                state("pob.card.noSlot", Vec::new(), Tone::Warn, None)
            }
            Code::SlotEmpty => state("pob.trade.slotEmpty", vec![dict.t("pob.trade.slotEmpty.d")], Tone::Warn, None),
            Code::WeaponSetUnused => state("pob.trade.set.unused", vec![dict.t("pob.trade.set.unused.d")], Tone::Warn, None),
            Code::QueryModsMissing => state("pob.card.failed", vec![dict.t("pob.trade.noQueryMods")], Tone::Warn, None),
            Code::CalcFailed | Code::InvalidInput | Code::UnknownMethod | Code::Unknown => {
                state("pob.card.failed", vec![dict.t("pob.card.crashed.d")], Tone::Danger, None)
            }
        },
    }
}

/// O nome do arquivo numa mensagem do motor (que traz o caminho): só o nome, sem a pasta pessoal.
fn file_of(message: &str) -> String {
    message
        .split(|c: char| c == '"' || c.is_whitespace())
        .find(|word| word.ends_with(".xml"))
        .and_then(|path| Path::new(path).file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// O texto no singular ou no plural (`chave.1` e `chave.n`).
fn counted(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.1"))
    } else {
        dict.tp(&format!("{key}.n"), &[("n", &n.to_string())])
    }
}

pub(crate) const fn band_key(band: Band) -> (&'static str, Tone) {
    match band {
        Band::Better => ("pob.verdict.better", Tone::Ok),
        Band::Tradeoff => ("pob.verdict.tradeoff", Tone::Edge),
        Band::Same => ("pob.verdict.same", Tone::Muted),
        Band::Worse => ("pob.verdict.worse", Tone::Danger),
    }
}

/// O rótulo de um número (começo de frase e linha da lista).
const fn stat_label(stat: StatKey) -> &'static str {
    match stat {
        StatKey::Dps => "pob.stat.dps",
        StatKey::MinionDps => "pob.stat.minionDps",
        StatKey::TotalEhp => "pob.stat.ehp",
        StatKey::Life => "pob.stat.life",
        StatKey::EnergyShield => "pob.stat.es",
        StatKey::Mana => "pob.stat.mana",
        StatKey::Spirit => "pob.stat.spirit",
        StatKey::Armour => "pob.stat.armour",
        StatKey::Evasion => "pob.stat.evasion",
        StatKey::FireRes => "pob.stat.fireRes",
        StatKey::ColdRes => "pob.stat.coldRes",
        StatKey::LightningRes => "pob.stat.lightningRes",
        StatKey::ChaosRes => "pob.stat.chaosRes",
    }
}

/// O nome no meio da frase ("mas resistência a dano de fogo sai do máximo").
const fn stat_name(stat: StatKey) -> &'static str {
    match stat {
        StatKey::FireRes => "pob.name.fireRes",
        StatKey::ColdRes => "pob.name.coldRes",
        StatKey::LightningRes => "pob.name.lightningRes",
        StatKey::ChaosRes => "pob.name.chaosRes",
        other => stat_label(other),
    }
}

pub(crate) const fn attr_name(attr: Attr) -> &'static str {
    match attr {
        Attr::Str => "pob.name.str",
        Attr::Dex => "pob.name.dex",
        Attr::Int => "pob.name.int",
    }
}

fn reason_text(reason: Reason, dict: Dictionary, lang: UiLang) -> String {
    match reason {
        Reason::BothUp => dict.t("pob.why.bothUp"),
        Reason::DamageUp => dict.t("pob.why.dmgUp"),
        Reason::DefenceUp => dict.t("pob.why.defUp"),
        Reason::DamageForDefence => dict.t("pob.why.dmgForDef"),
        Reason::DefenceForDamage => dict.t("pob.why.defForDmg"),
        Reason::DamageDown => dict.t("pob.why.dmgDown"),
        Reason::DefenceDown => dict.t("pob.why.defDown"),
        Reason::BothDown => dict.t("pob.why.bothDown"),
        Reason::Same => dict.tp("pob.why.same", &[("pct", &format!("{}%", number(LIMITS.meaningful_pct, 0, lang)))]),
        Reason::DamageButCap(stat) => dict.tp("pob.why.dmgButCap", &[("stat", &dict.t(stat_name(stat)))]),
        Reason::Cap(stat) => dict.tp("pob.why.cap", &[("stat", &dict.t(stat_label(stat)))]),
        Reason::Requirement(attr) => dict.tp("pob.why.req", &[("stat", &dict.t(attr_name(attr)))]),
    }
}

/// Um número com `decimals` casas e a vírgula da interface.
fn number(value: f64, decimals: usize, lang: UiLang) -> String {
    let text = format!("{value:.decimals$}");
    match lang {
        UiLang::PtBr => text.replace('.', ","),
        UiLang::En => text,
    }
}

/// O valor de um número da build: inteiro com milhar, ou a resistência com `%`.
fn value_text(stat: StatKey, value: f64, lang: UiLang) -> String {
    if stat.is_resist() { format!("{}%", pob::whole(value, lang)) } else { pob::whole(value, lang) }
}

fn change_row(row: &Row, dict: Dictionary, lang: UiLang) -> ChangeRow {
    let delta = match row.pct {
        Some(pct) if pct.abs() >= LIMITS.min_pct => format!("{}{}%", if pct > 0.0 { "+" } else { "" }, number(pct, 1, lang)),
        _ if row.delta.abs() >= LIMITS.min_delta => {
            format!("{}{}", if row.delta > 0.0 { "+" } else { "" }, pob::whole(row.delta, lang))
        }
        _ => dict.t("pob.card.equal"),
    };
    let tone = if row.cap_lost() {
        Tone::Danger
    } else if row.delta > 0.0 {
        Tone::Ok
    } else if row.delta < 0.0 {
        Tone::Danger
    } else {
        Tone::Muted
    };
    ChangeRow {
        label: dict.t(stat_label(row.stat)),
        before: value_text(row.stat, row.before, lang),
        after: value_text(row.stat, row.after, lang),
        delta,
        tone: if row.cap_kept() { Tone::Muted } else { tone },
        note: (row.capped_after == Some(true)).then(|| dict.t("pob.card.atCap")),
    }
}

/// O veredito de um slot, com as palavras. `clicks` = o botão "Todas as diferenças" recebe clique (fora da tela
/// cheia); sem clique, as diferenças que não couberam ficam na janela do Guia, e o card diz quantas.
pub fn verdict_view(
    outcome: &Outcome,
    shown: usize,
    all: bool,
    clicks: bool,
    dict: Dictionary,
    game: GameNames,
    lang: UiLang,
) -> VerdictView {
    verdict_lines(outcome, shown, all, clicks, Lines { top: TOP, except: &[] }, dict, game, lang)
}

/// Quantas diferenças a aba PoB2 mostra antes do "Todas as diferenças" (o card, por cima do jogo, mostra [`TOP`]).
const TAB_TOP: usize = 6;

/// O veredito na aba PoB2: o DPS e o EHP ficam fora da lista, porque a aba os mostra em destaque ([`headlines`]).
pub fn tab_verdict_view(outcome: &Outcome, shown: usize, all: bool, dict: Dictionary, game: GameNames, lang: UiLang) -> VerdictView {
    let damage = pob_verdict::damage_stat(&outcome.comparison.before);
    verdict_lines(outcome, shown, all, true, Lines { top: TAB_TOP, except: &[damage, StatKey::TotalEhp] }, dict, game, lang)
}

/// Quantas diferenças aparecem e quais ficam de fora da lista.
#[derive(Clone, Copy)]
struct Lines<'a> {
    top: usize,
    except: &'a [StatKey],
}

/// Um número em destaque no resultado da aba (o DPS, o EHP): quanto muda e o antes → depois.
#[derive(Debug, Clone, PartialEq)]
pub struct Headline {
    pub label: String,
    /// `+6,2%`, ou "igual".
    pub delta: String,
    /// A seta: `Some(true)` subiu, `Some(false)` caiu, `None` igual.
    pub up: Option<bool>,
    pub tone: Tone,
    /// `12.480 → 13.254`.
    pub span: String,
}

/// O DPS (o dos lacaios, numa build de lacaio) e o EHP de um slot, para o destaque da aba. Fica de fora o número que o
/// PoB2 não calculou.
pub fn headlines(outcome: &Outcome, shown: usize, dict: Dictionary, lang: UiLang) -> Vec<Headline> {
    let comparison = &outcome.comparison;
    let Some(slot) = outcome.verdict.slots.get(shown).and_then(|v| comparison.slots.iter().find(|s| s.slot == v.slot))
    else {
        return Vec::new();
    };
    let damage = pob_verdict::damage_stat(&comparison.before);
    [damage, StatKey::TotalEhp]
        .into_iter()
        .filter_map(|stat| {
            let (before, after) = (stat.value(&comparison.before)?, stat.value(&slot.after)?);
            let pct = (before > 0.0).then(|| (after - before) / before * 100.0);
            let moved = match pct {
                Some(pct) => pct.abs() >= LIMITS.min_pct,
                None => (after - before).abs() >= LIMITS.min_delta,
            };
            let up = moved.then_some(after > before);
            let delta = match (moved, pct) {
                (false, _) => dict.t("pob.card.equal"),
                (true, Some(pct)) => format!("{}{}%", if pct > 0.0 { "+" } else { "" }, number(pct, 1, lang)),
                (true, None) => format!("{}{}", if after > before { "+" } else { "" }, pob::whole(after - before, lang)),
            };
            Some(Headline {
                label: dict.t(stat_label(stat)),
                delta,
                up,
                tone: match up {
                    Some(true) => Tone::Ok,
                    Some(false) => Tone::Danger,
                    None => Tone::Muted,
                },
                span: format!("{} → {}", pob::whole(before, lang), pob::whole(after, lang)),
            })
        })
        .collect()
}

/// "Contas do PoB2 0.23.1 com a build salva às 21:40.", sem o conselho do card (na aba, a faixa da build já mostra a
/// hora em que ela foi salva).
pub fn tab_stamp(outcome: &Outcome, dict: Dictionary) -> String {
    let version = outcome.version.clone().unwrap_or_else(|| "?".to_owned());
    let time = outcome.saved_ms.map_or_else(|| "?".to_owned(), clock);
    dict.tp("pob.result.stamp", &[("version", &version), ("time", &time)])
}

/// A hora de um instante, `21:40`.
pub(crate) fn clock(ms: i64) -> String {
    let moment = gde_platform::local_time::local(ms);
    format!("{:02}:{:02}", moment.hour, moment.minute)
}

#[allow(clippy::too_many_arguments)]
fn verdict_lines(
    outcome: &Outcome,
    shown: usize,
    all: bool,
    clicks: bool,
    lines: Lines<'_>,
    dict: Dictionary,
    game: GameNames,
    lang: UiLang,
) -> VerdictView {
    let Lines { top, except } = lines;
    let verdict = &outcome.verdict;
    let shown = shown.min(verdict.slots.len().saturating_sub(1));
    let current = &verdict.slots[shown];
    let replaced = |slot: &pob_verdict::SlotVerdict| slot.replacing.clone().filter(|name| !name.is_empty());
    let slots = if verdict.slots.len() > 1 {
        verdict
            .slots
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let (band, tone) = band_key(slot.band);
                SlotLine {
                    index,
                    name: pob::slot_name(&slot.slot, game),
                    detail: replaced(slot).map_or_else(
                        || dict.t("pob.card.emptySlot"),
                        |item| dict.tp("pob.card.replacesShort", &[("item", &item)]),
                    ),
                    band: dict.t(band),
                    tone,
                    tag: (Some(index) == verdict.best).then(|| dict.t("pob.card.best")),
                    current: index == shown,
                }
            })
            .collect()
    } else {
        Vec::new()
    };
    let heading = if slots.is_empty() {
        dict.t("pob.card.verdict")
    } else {
        dict.tp("pob.card.verdictIn", &[("slot", &pob::slot_name(&current.slot, game))])
    };
    let (band, tone) = band_key(current.band);
    let mut alerts = Vec::new();
    for row in current.caps_lost() {
        alerts.push((
            Tone::Danger,
            dict.tp(
                "pob.card.capLost",
                &[
                    ("stat", &dict.t(stat_label(row.stat))),
                    ("from", &value_text(row.stat, row.before, lang)),
                    ("to", &value_text(row.stat, row.after, lang)),
                ],
            ),
        ));
    }
    for unmet in &current.unmet {
        alerts.push((
            Tone::Danger,
            dict.tp(
                "pob.card.req",
                &[
                    ("need", &pob::whole(unmet.need, lang)),
                    ("stat", &dict.t(attr_name(unmet.attr))),
                    ("have", &pob::whole(unmet.have, lang)),
                ],
            ),
        ));
    }
    let unread = outcome.comparison.item.unread as usize;
    if unread > 0 {
        alerts.push((Tone::Warn, counted(dict, "pob.card.unread", unread)));
    }
    if let Some(version) = outcome.version.as_deref().filter(|v| !is_tested(Some(v))) {
        alerts.push((Tone::Warn, dict.tp("pob.card.untested", &[("version", version), ("tested", latest_tested())])));
    }
    let listed: Vec<&Row> = current.rows.iter().filter(|row| !except.contains(&row.stat)).collect();
    let total = listed.len();
    let count = if all { total } else { total.min(top) };
    let rows: Vec<ChangeRow> = listed.iter().take(count).map(|row| change_row(row, dict, lang)).collect();
    let mut notes = Vec::new();
    for row in current.caps_kept().filter(|row| row.delta.abs() >= LIMITS.min_delta) {
        notes.push(dict.tp(
            "pob.card.capKept",
            &[
                ("stat", &dict.t(stat_label(row.stat))),
                ("from", &value_text(row.stat, row.before, lang)),
                ("to", &value_text(row.stat, row.after, lang)),
            ],
        ));
    }
    if current.rows.is_empty() {
        notes.push(dict.t("pob.card.nothing"));
    }
    let more = if total <= top {
        None
    } else if !clicks {
        notes.push(counted(dict, "pob.card.inWindow", total - count));
        None
    } else if all {
        Some(dict.t("pob.card.fewer"))
    } else {
        Some(dict.tp("pob.card.all", &[("n", &total.to_string())]))
    };
    VerdictView {
        where_title: dict.t("pob.card.where"),
        slots,
        heading,
        band: dict.t(band),
        tone,
        reason: reason_text(current.reason, dict, lang),
        replaces: (verdict.slots.len() == 1).then(|| {
            (
                dict.t("pob.card.replaces"),
                replaced(current).unwrap_or_else(|| dict.t("pob.card.emptySlot")),
            )
        }),
        alerts,
        changes_title: dict.t("pob.card.changes"),
        shown: dict.tp("pob.card.shown", &[("shown", &count.to_string()), ("total", &total.to_string())]),
        rows,
        more,
        notes,
    }
}

/// O veredito de um anúncio da busca de upgrades (o slot buscado, só ele), com o mesmo desenho do card.
pub fn candidate_view(
    verdict: &pob_verdict::SlotVerdict,
    all: bool,
    dict: Dictionary,
    game: GameNames,
    lang: UiLang,
) -> VerdictView {
    let outcome = Outcome {
        comparison: Comparison { item: pob::ItemInfo::default(), before: pob::Stats::default(), slots: Vec::new() },
        verdict: Verdict { slots: vec![verdict.clone()], best: Some(0) },
        version: None,
        class: String::new(),
        saved_ms: None,
        build: PathBuf::new(),
        text: String::new(),
    };
    verdict_view(&outcome, 0, all, true, dict, game, lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeMap;

    use gde_core::pob::{ItemInfo, SlotChange, Stats};

    fn stats(pairs: &[(&str, f64)]) -> Stats {
        Stats { player: pairs.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(), minion: BTreeMap::new() }
    }

    fn outcome(slots: Vec<SlotChange>) -> Outcome {
        let comparison = Comparison {
            item: ItemInfo { name: "Gloom Band".into(), base: "Ruby Ring".into(), rarity: "RARE".into(), unread: 2 },
            before: stats(&[("CombinedDPS", 1000.0), ("TotalEHP", 9000.0), ("FireResist", 75.0), ("MissingFireResist", 0.0)]),
            slots,
        };
        let verdict = pob_verdict::judge(&comparison);
        Outcome {
            comparison,
            verdict,
            // Uma versão que o Guia não conferiu (a do PoB2 de mentira dos testes): o aviso aparece.
            version: Some("9.9.9".into()),
            class: "Witch".into(),
            saved_ms: Some(0),
            build: PathBuf::from("/b/x.xml"),
            text: String::new(),
        }
    }

    fn anel(slot: &str, dps: f64, fogo: f64) -> SlotChange {
        SlotChange {
            slot: slot.into(),
            replacing: Some("Woe Coil".into()),
            after: stats(&[
                ("CombinedDPS", dps),
                ("TotalEHP", 9000.0),
                ("FireResist", fogo),
                ("MissingFireResist", 75.0 - fogo),
            ]),
        }
    }

    fn spot() -> Spot {
        Spot {
            monitor: String::new(),
            screen: gde_core::overlay::Screen { x: 0, y: 0, width: 1920, height: 1080 },
            scale: 1.0,
            cursor: Point { x: 900, y: 500 },
        }
    }

    #[test]
    fn le_o_nome_do_item_no_idioma_do_jogo() {
        let pt = "Classe do Item: Anéis\nRaridade: Raro\nAro da Tristeza\nAnel de Rubi\n--------\nNível do Item: 80";
        assert_eq!(
            Head::read(pt),
            Head { name: "Aro da Tristeza".into(), base: "Anel de Rubi".into(), rarity: "Rare".into() }
        );
        let en = "Item Class: Rings\nRarity: Magic\nBurning Ruby Ring of the Fox\n--------\n";
        assert_eq!(Head::read(en).name, "Burning Ruby Ring of the Fox");
        assert_eq!(Head::read(en).rarity, "Magic");
    }

    #[test]
    fn o_veredito_vira_frases_nos_dois_idiomas() {
        let o = outcome(vec![anel("Ring 1", 1100.0, 75.0), anel("Ring 2", 1200.0, 60.0)]);
        let dict = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        let v = verdict_view(&o, 1, false, true, dict, GameNames::Pt, UiLang::PtBr);
        assert_eq!(v.slots.len(), 2);
        assert_eq!(v.slots[0].name, "Anel 1");
        assert_eq!(v.slots[0].tag.as_deref(), Some("recomendado"), "o Anel 2 tira a resistência do máximo");
        assert_eq!(v.heading, "Veredito · Anel 2");
        assert_eq!(v.band, "Piora");
        assert_eq!(v.reason, "Mais dano, mas resistência a dano de fogo sai do máximo.");
        assert!(v.alerts[0].1.starts_with("Resistência a dano de fogo fica abaixo do máximo (75% → 60%)"), "{:?}", v.alerts);
        assert!(v.alerts.iter().any(|(_, a)| a.starts_with("2 linhas do item")));
        assert!(v.alerts.iter().any(|(_, a)| a.contains("9.9.9") && a.contains(latest_tested())));
        assert_eq!(v.rows[0].delta, "-15", "a resistência perdida vem primeiro");
        assert_eq!(v.rows[1].delta, "+20,0%");

        let en = Dictionary::new(UiLang::En);
        let v = verdict_view(&o, 0, false, true, en, GameNames::En, UiLang::En);
        assert_eq!(v.heading, "Verdict · Ring 1");
        assert_eq!(v.band, "Upgrade");
        assert_eq!(v.reason, "More damage, same defence.");
        assert_eq!(v.rows[0].delta, "+10.0%");
    }

    #[test]
    fn a_aba_destaca_o_dano_e_o_ehp_e_tira_os_dois_da_lista() {
        let o = outcome(vec![anel("Ring 1", 1100.0, 75.0), anel("Ring 2", 1200.0, 60.0)]);
        let dict = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        let heads = headlines(&o, 0, dict, UiLang::PtBr);
        assert_eq!(heads.len(), 2);
        assert_eq!((heads[0].label.as_str(), heads[0].delta.as_str(), heads[0].up), ("DPS", "+10,0%", Some(true)));
        assert_eq!(heads[0].span, "1.000 → 1.100");
        assert_eq!((heads[1].label.as_str(), heads[1].delta.as_str(), heads[1].up), ("EHP", "igual", None));
        assert_eq!(heads[1].tone, Tone::Muted);

        let card = verdict_view(&o, 1, false, true, dict, GameNames::Pt, UiLang::PtBr);
        let tab = tab_verdict_view(&o, 1, false, dict, GameNames::Pt, UiLang::PtBr);
        assert!(card.rows.iter().any(|r| r.label == heads[0].label), "o card lista o DPS");
        assert!(tab.rows.iter().all(|r| r.label != "DPS" && r.label != "EHP"), "{:?}", tab.rows);
        assert_eq!(tab.rows[0].delta, "-15", "o resto continua na mesma ordem");
        assert_eq!(tab.band, card.band);

        let stamp = tab_stamp(&o, Dictionary::new(UiLang::En));
        assert!(stamp.starts_with("PoB2 9.9.9 numbers, with the build saved at "), "{stamp}");
        assert!(headlines(&o, 9, dict, UiLang::PtBr).is_empty(), "slot que não existe: nada em destaque");
    }

    #[test]
    fn a_tecla_de_novo_no_mesmo_item_mostra_o_outro_slot() {
        let mut card = Card::default();
        let texto = "Item Class: Rings\nRarity: Rare\nGloom Band\nRuby Ring\n--------\n";
        let agora = Instant::now();
        let setup = Setup::Ready { program: "/pob".into(), build: "/b/x.xml".into() };
        card.start(texto, spot(), false, setup.clone(), false, agora);
        let job = card.take_job().expect("pede a conta");
        assert!(card.busy());
        assert!(card.done(job.token, Ok(outcome(vec![anel("Ring 1", 1100.0, 75.0), anel("Ring 2", 1200.0, 60.0)]))));
        let mut config = AppConfig::default();
        config.hotkeys.pob_compare = "F7".into();
        let quadro = card.frame(&config).unwrap();
        let CardBody::Verdict(v) = &quadro.pob.as_ref().unwrap().body else { panic!() };
        assert!(v.slots[0].current, "abre no recomendado");

        card.start(texto, spot(), false, setup.clone(), true, agora);
        assert!(card.take_job().is_none(), "o mesmo item não refaz a conta");
        let quadro = card.frame(&config).unwrap();
        let CardBody::Verdict(v) = &quadro.pob.as_ref().unwrap().body else { panic!() };
        assert!(v.slots[1].current, "mostra o outro slot");

        card.start("Item Class: Rings\nRarity: Rare\nWoe Coil\nRuby Ring\n", spot(), false, setup, true, agora);
        assert!(card.take_job().is_some(), "outro item: conta nova");
    }

    #[test]
    fn sem_build_ou_sem_pob2_o_card_diz_o_que_fazer() {
        let mut card = Card::default();
        let config = AppConfig::default();
        card.start("Item Class: Rings\n", spot(), false, Setup::NoBuild(3), false, Instant::now());
        assert!(card.take_job().is_none());
        let quadro = card.frame(&config).unwrap();
        let CardBody::State(state) = &quadro.pob.as_ref().unwrap().body else { panic!() };
        assert_eq!(state.title, Dictionary::new(config.ui.lang).t("pob.card.noBuild"));
        assert!(state.open_window.is_some());

        card.start("Item Class: Boots\n", spot(), true, Setup::NoPob, false, Instant::now());
        let quadro = card.frame(&config).unwrap();
        let CardBody::State(state) = &quadro.pob.as_ref().unwrap().body else { panic!() };
        assert!(state.open_window.is_none(), "em tela cheia o botão não recebe clique");
    }

    #[test]
    fn a_resposta_de_um_card_fechado_e_jogada_fora() {
        let mut card = Card::default();
        let setup = Setup::Ready { program: "/pob".into(), build: "/b/x.xml".into() };
        card.start("Item Class: Rings\n", spot(), false, setup, false, Instant::now());
        let job = card.take_job().unwrap();
        card.close();
        assert!(!card.done(job.token, Err(Problem::Translate)));
        assert!(card.frame(&AppConfig::default()).is_none());
    }

    #[test]
    fn o_arquivo_da_build_sai_sem_a_pasta() {
        assert_eq!(file_of("build não encontrada: /home/x/Builds/minions/dark.xml"), "dark.xml");
        assert_eq!(file_of("sem arquivo"), "");
    }

    fn pesos(slot: &str) -> TradeWeights {
        TradeWeights {
            slot: slot.into(),
            category: "accessory.ring".into(),
            pob_category: "Ring".into(),
            item: None,
            temporary: false,
            stats: StatWeight::defaults(),
            min_weight: 0.0,
            mods: Vec::new(),
            query: None,
            attributes: Vec::new(),
        }
    }

    fn chave(slot: &str, saved_ms: Option<i64>) -> WeightsKey {
        WeightsKey {
            ask: WeightsAsk { slot: slot.into(), item: None, weights: Vec::new(), options: WeightOptions::default() },
            program: "/pob".into(),
            build: "/pob/b.xml".into(),
            saved_ms,
            version: Some("0.24.0".into()),
            using: Using::default(),
        }
    }

    #[test]
    fn os_pesos_ficam_guardados_ate_a_build_mudar() {
        let mut cache = WeightsCache::default();
        assert_eq!(cache.get(&chave("Ring 1", Some(1))), None, "vazio");
        cache.keep(chave("Ring 1", Some(1)), pesos("Ring 1"));
        assert_eq!(cache.get(&chave("Ring 1", Some(1))), Some(pesos("Ring 1")), "a mesma busca de novo");
        assert_eq!(cache.get(&chave("Ring 1", Some(2))), None, "a build salva de novo conta de novo");
        assert_eq!(cache.get(&chave("Ring 2", Some(1))), None, "outro slot");
        let mut outro_item = chave("Ring 1", Some(1));
        outro_item.ask.item = Some("Rarity: Rare".into());
        assert_eq!(cache.get(&outro_item), None, "outro item copiado");
        let mut outra_principal = chave("Ring 1", Some(1));
        outra_principal.using.main = Some(3);
        assert_eq!(cache.get(&outra_principal), None, "outra habilidade principal");
        let mut outro_pob = chave("Ring 1", Some(1));
        outro_pob.version = Some("0.26.0".into());
        assert_eq!(cache.get(&outro_pob), None, "o PoB2 atualizado");

        // Guardar de novo a mesma chave troca, não repete.
        cache.keep(chave("Ring 1", Some(1)), pesos("Ring 1 novo"));
        assert_eq!(cache.0.len(), 1);
        assert_eq!(cache.get(&chave("Ring 1", Some(1))).map(|p| p.slot), Some("Ring 1 novo".to_owned()));
    }

    #[test]
    fn guarda_os_ultimos_e_esquece_o_mais_velho() {
        let mut cache = WeightsCache::default();
        for n in 0..WeightsCache::KEEP {
            cache.keep(chave(&format!("Jewel {n}"), None), pesos(&format!("Jewel {n}")));
        }
        // Usar o primeiro o deixa como o mais novo: quem sai é o segundo.
        assert!(cache.get(&chave("Jewel 0", None)).is_some());
        cache.keep(chave("Helmet", None), pesos("Helmet"));
        assert_eq!(cache.0.len(), WeightsCache::KEEP);
        assert!(cache.get(&chave("Jewel 1", None)).is_none(), "o mais velho saiu");
        assert!(cache.get(&chave("Jewel 0", None)).is_some() && cache.get(&chave("Helmet", None)).is_some());
    }
}
