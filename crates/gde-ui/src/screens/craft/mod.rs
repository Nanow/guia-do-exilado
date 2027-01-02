//! Craft — a bancada de craft, porte de `pages/tools/craft`.
//!
//! Até 02/12/2026 morava nas Ferramentas como "Craft (BETA)". A pedido do autor virou **aba própria do
//! cabeçalho** (depois de Mapas, desde que Guias e Builds saíram dele), sem o selo de beta, com o desenho
//! aprovado no canvas "Craft — tela exclusiva": o título e o item na faixa de cima, três colunas e a faixa do
//! gasto embaixo.
//!
//! As regras são do `gde_core::craft` (porte do `craft-engine.ts`) e as contas da tela, do
//! `gde_core::craft::bench`; aqui fica só o que se vê e o que se clica.
//!
//! | Arquivo | O quê |
//! | --- | --- |
//! | [`materials`] | a coluna dos materiais: os tipos na trilha da esquerda, um material por linha, com o preço e o motivo de não servir |
//! | [`item_card`] | a coluna do item: o cartão, as vagas livres, a revelação do profanado e a faixa "na mão" |
//! | [`odds`] | a aba Chances da coluna da direita: a chance de cada modificador e a conta dos alvos |
//! | [`pool`] | a aba Pool: a pool com a chance de cada tipo de modificador e as listas de origem |
//! | [`history`] | a aba Histórico: o que cada passo fez no item |
//! | [`planner`] | a subaba Planejador: o item colado, os alvos, os materiais na conta e as receitas da de menos passos para a de mais |
//!
//! O ícone que seguia o mouse no app em Electron virou a faixa "na mão" embaixo do item; o Shift + clique virou a
//! opção "manter na mão".
//!
//! Desde 08/12/2026 a aba tem duas subabas: a Bancada (tudo o que havia antes, sem mudança) e o Planejador, uma função a
//! mais, a pedido do mantenedor.

mod history;
mod item_card;
mod materials;
mod odds;
pub mod planner;
mod pool;

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::border::Radius;
use iced::widget::{button, column, container, row, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::craft::{self, CraftClassInfo, CraftRow, Material, ModLang, Omen};
use gde_core::craft::bench::{self as craft_bench, Bench, MatTab, Rng, SideFilter, DEFAULT_ILVL, DEFAULT_SLUG};
use gde_core::craft::odds::{self as craft_odds, Odds, Sample};
use gde_core::craft::paste::{self as craft_paste, PasteError};
use gde_core::craft::{CraftClassData, CraftItem, PoolGroup};
use gde_core::craft::prices::CraftPrices;
use gde_core::config::GameNames;
use gde_core::data::NameKind;
use gde_core::{Dictionary, GameView};

use crate::motion::{self, Look, Pace};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quanto o aviso de resultado fica à vista.
const TOAST_OK: Duration = Duration::from_millis(6000);
const TOAST_ERR: Duration = Duration::from_millis(4500);
/// Quanto o modificador novo fica aceso.
const FLASH: Duration = Duration::from_millis(1400);
/// De quanto em quanto tempo a bancada renova as cotações do gasto: o mesmo tempo que o `gde-net` guarda cada categoria
/// do poe.ninja na memória. Assim cada renovação sai uma vez para a rede, e o que outra tela (a checagem de preço, a
/// Economia) pediu nesse tempo vem do cache, sem pedido novo.
const PRICES_MAX_AGE: Duration = Duration::from_secs(30 * 60);
/// Sem cotação (sem rede, ou o poe.ninja fora do ar) e com a aba aberta: quanto esperar para tentar de novo.
const PRICES_RETRY: Duration = Duration::from_secs(5 * 60);

/// A margem esquerda da faixa do título: a ponta do estandarte pende ali, como nas outras abas.
const LEFT: f32 = 100.0;
/// A margem dos lados da bancada (as colunas começam abaixo do estandarte).
const SIDE: f32 = 32.0;
/// A largura da coluna dos materiais e a da coluna da direita, em pixels do desenho. O item fica com o resto.
const MATERIALS_WIDTH: f32 = 400.0;
const ANALYSIS_WIDTH: f32 = 352.0;
/// A altura da cabeça das três colunas: as três linhas de cima se alinham.
const HEAD: f32 = 48.0;

/// O que a tela recebe para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    /// Os nomes do jogo, no idioma do jogo.
    pub view: GameView<'s>,
}

/// As abas da lista de origem da pool: de onde cada modificador pode vir.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Base,
    Desecrated,
    Essence,
    Emotion,
    Alloy,
    Other,
}

/// As abas da coluna da direita.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Pane {
    /// A chance de cada modificador sair com o material na mão, e a conta dos alvos.
    #[default]
    Chances,
    /// A pool da classe e as listas de origem.
    Pool,
    /// O que cada passo fez no item.
    History,
}

impl Pane {
    pub const ALL: [Self; 3] = [Self::Chances, Self::Pool, Self::History];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Chances => "craft.odds.title",
            Self::Pool => "craft.pane.pool",
            Self::History => "craft.history",
        }
    }
}

/// As duas subabas do Craft.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Sub {
    #[default]
    Bench,
    Planner,
}

impl Sub {
    pub const ALL: [Self; 2] = [Self::Bench, Self::Planner];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Bench => "craft.subBench",
            Self::Planner => "craft.subPlanner",
        }
    }
}

/// A moeda em que os valores aparecem, na Bancada e no Planejador (o seletor de ícones ao lado das subabas). As
/// contas são em Exalted; a troca é só na tela, pelas cotações do poe.ninja.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Unit {
    Divine,
    #[default]
    Exalted,
    Chaos,
}

impl Unit {
    pub const ALL: [Self; 3] = [Self::Divine, Self::Exalted, Self::Chaos];

    /// O nome oficial em inglês.
    const fn orb(self) -> &'static str {
        match self {
            Self::Divine => "Divine Orb",
            Self::Exalted => "Exalted Orb",
            Self::Chaos => "Chaos Orb",
        }
    }

    /// Quantos Exalted vale uma desta moeda (`None` = sem cotação).
    fn per(self, prices: Option<&CraftPrices>) -> Option<f64> {
        let per = match self {
            Self::Exalted => Some(1.0),
            Self::Divine => prices.and_then(CraftPrices::ex_per_divine),
            Self::Chaos => prices.and_then(|p| p.ex_of("Chaos Orb")),
        };
        per.filter(|p| p.is_finite() && *p > 0.0)
    }
}

/// Como os valores aparecem: a moeda escolhida (ou o Exalted, quando ela não tem cotação) e quantos Exalted ela vale.
#[derive(Debug, Clone)]
struct Money {
    /// A moeda escolhida (a do seletor, mesmo sem cotação).
    unit: Unit,
    per: f64,
    orb: String,
    /// A moeda escolhida não tem cotação: os valores ficam em Exalted.
    fell_back: bool,
}

impl Money {
    fn new(unit: Unit, view: GameView<'_>, prices: Option<&CraftPrices>) -> Self {
        match unit.per(prices) {
            Some(per) => Self { unit, per, orb: orb_word(view, unit.orb()), fell_back: false },
            None => Self { unit, per: 1.0, orb: orb_word(view, Unit::Exalted.orb()), fell_back: unit != Unit::Exalted },
        }
    }

    /// O número na moeda escolhida (de um valor em Exalted).
    fn number(&self, dict: Dictionary, ex: f64) -> String {
        amount(dict, ex / self.per)
    }

    /// "≈ 12 Exaltado".
    fn about(&self, dict: Dictionary, ex: f64) -> String {
        format!("≈ {} {}", self.number(dict, ex), self.orb)
    }

    /// "12 Exaltado".
    fn exact(&self, dict: Dictionary, ex: f64) -> String {
        format!("{} {}", self.number(dict, ex), self.orb)
    }

    /// "Sem a cotação de Divino: os valores ficam em Exaltado." (`None` quando a moeda escolhida tem cotação).
    fn missing(&self, dict: Dictionary, view: GameView<'_>) -> Option<String> {
        self.fell_back.then(|| dict.tp("plan.unitMissing", &[("orb", &orb_word(view, self.unit.orb())), ("ex", &self.orb)]))
    }
}

/// As teclas da aba, que a janela principal repassa quando nenhum campo as usou e a aba está aberta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Esc: fecha a revelação do profanado, ou solta o material (na Bancada).
    Escape,
    /// Ctrl+Z: desfaz o último passo (na Bancada).
    Undo,
    /// Ctrl+V: cola o item na subaba aberta (uma leitura da área de transferência por tecla).
    Paste,
}

#[derive(Debug, Clone)]
pub enum Message {
    Class(String),
    Base(String),
    Ilvl(String),
    Sockets(u32),
    Reset,
    Tab(MatTab),
    /// Escolhe (ou solta) este material.
    Pick(String),
    /// O texto da pesquisa de materiais (vazio = sem pesquisa). Ela olha todos os tipos e níveis de uma vez.
    Search(String),
    /// Liga ou desliga um presságio. Vários ficam ativos, como no jogo; cada moeda usa só os dela.
    Omen(&'static str),
    /// Tira este presságio da mão.
    ClearOmen(&'static str),
    Keep(bool),
    /// O clique no item com o material na mão.
    Apply,
    /// O clique num modificador do item (pelo identificador), com o material que pede a escolha na mão: o sufixo que o
    /// Bloodvial troca, o modificador que a moeda de Forgemark marca.
    ApplyOn(u64),
    /// O "Reforjar" do item: as marcas de Forgemark viram o que prometem.
    Reforge,
    Cancel,
    Undo,
    Unsocket(usize),
    OpenReveal,
    Reroll,
    RevealPick(usize),
    CloseReveal,
    /// Troca a aba da coluna da direita.
    Pane(Pane),
    Side(SideFilter),
    Query(String),
    /// Abre ou fecha um tipo de modificador da pool (a chave de `craft::mod_type`).
    Toggle(String),
    /// O "+" de um tier da pool: põe a linha (pelo id) no item, sem moeda.
    AddMod(String),
    Origin(Origin),
    Copy,
    /// O Colar da Bancada: pede à raiz a área de transferência.
    Paste,
    /// O texto que a área de transferência devolveu, para a subaba que pediu.
    Pasted(Sub, Option<String>),
    /// Marca (ou desmarca) um tipo de modificador como alvo, pela chave de `craft::mod_type`.
    Target(String),
    ClearTargets,
    /// As cotações do poe.ninja chegaram (vazias = sem rede: a próxima abertura pede de novo).
    Prices(CraftPrices),
    /// Troca a subaba (Bancada ou Planejador).
    Sub(Sub),
    /// Troca a moeda em que os valores aparecem (na Bancada e no Planejador).
    Unit(Unit),
    /// Mensagem do Planejador.
    Plan(planner::Message),
    /// O sorteio repetido de uma escolha (a chave de `draw_key`) voltou de fora da interface: [`OddsJob::run`].
    Sampled(String, Option<Arc<Sample>>),
    /// A thread do sorteio nem começou: a conta é feita aqui mesmo, como antes de 10/12/2026.
    SampleLost(String),
}

/// O sorteio repetido das Chances (Alchemy, Exalted com o Omen of Greater Exaltation) para a raiz rodar fora da
/// interface ([`crate::net_task::blocking`]): as 4.000 tentativas levavam ~100 ms na linha da interface a cada escolha
/// (medido no Windows em 10/12/2026, `docs/OTIMIZACAO.md`).
#[derive(Debug)]
pub struct OddsJob {
    key: String,
    item: CraftItem,
    data: CraftClassData,
    mat: Material,
    omens: Vec<&'static Omen>,
}

impl OddsJob {
    /// Sorteia (na thread de fora) e devolve a mensagem da tela.
    pub fn run(self) -> Message {
        let sample = craft_odds::sample(&self.item, &self.data, &self.mat, &self.omens).map(Arc::new);
        Message::Sampled(self.key, sample)
    }

    /// A mensagem de quando a thread nem começou.
    pub fn lost(&self) -> Message {
        Message::SampleLost(self.key.clone())
    }
}

/// O que a tela não resolve sozinha.
#[derive(Debug)]
pub enum Action {
    None,
    /// Pôr este texto na área de transferência (o item no formato do jogo).
    Copy(String),
    /// Ler a área de transferência uma vez (o Colar ou o Ctrl+V de uma subaba) e devolver em [`Message::Pasted`], com a
    /// subaba que pediu.
    Paste(Sub),
    /// Rodar uma conta do Planejador fora da interface: [`planner::Job::run`] devolve a mensagem.
    Work(planner::Job),
}

#[derive(Debug, Clone, PartialEq)]
struct Toast {
    text: String,
    ok: bool,
    until: Instant,
}

/// A revelação de um profanado em andamento: as opções sorteadas.
#[derive(Debug, Clone, PartialEq)]
struct Revealing {
    options: Vec<CraftRow>,
    rerolled: bool,
}

#[derive(Debug)]
pub struct State {
    classes: Vec<CraftClassInfo>,
    slug: String,
    bench: Option<Bench>,
    tab: MatTab,
    /// O que está escrito na pesquisa de materiais.
    mat_query: String,
    pane: Pane,
    selected: Option<String>,
    /// Os presságios ativos, na ordem em que foram escolhidos.
    omens: Vec<&'static str>,
    keep: bool,
    toast: Option<Toast>,
    flash: HashSet<u64>,
    /// Dos acesos, os que entraram agora (os outros só tiveram os valores rerrolados): ganham o selo "Novo".
    fresh: HashSet<u64>,
    flash_until: Option<Instant>,
    side: SideFilter,
    query: String,
    open: HashSet<String>,
    origin: Origin,
    revealing: Option<Revealing>,
    ilvl_text: String,
    rng: Rng,
    /// As famílias que o jogador quer acertar.
    targets: HashSet<String>,
    /// As chances do material na mão, e a de pelo menos um alvo sair. Feitas quando a escolha muda.
    odds: Option<(Odds, f64)>,
    /// Do que são as chances guardadas.
    odds_key: String,
    /// O último sorteio repetido que voltou, com a chave da escolha (sem os alvos): marcar outro alvo só reconta.
    sample: Option<(String, Arc<Sample>)>,
    /// O sorteio que a tela espera (a chave da escolha): enquanto isso, a aba Chances diz que está contando.
    sampling: Option<String>,
    /// O sorteio a mandar para fora da interface, que a raiz busca em [`State::take_odds_job`].
    odds_job: Option<OddsJob>,
    /// A pool da aba Pool, com a chave da escolha de que ela é ([`State::refresh_pool`]).
    pool: Option<(String, Vec<PoolGroup>, f64)>,
    /// As cotações do poe.ninja para o gasto (`None` = ainda não chegaram).
    prices: Option<CraftPrices>,
    /// Um pedido das cotações está a caminho.
    prices_pending: bool,
    /// Quando pedir de novo: [`PRICES_MAX_AGE`] depois da última cotação, [`PRICES_RETRY`] depois de uma resposta vazia.
    /// `None` = nunca pediu.
    prices_due: Option<Instant>,
    /// A última resposta veio vazia (sem rede, ou o poe.ninja fora do ar).
    prices_failed: bool,
    /// A subaba aberta.
    sub: Sub,
    /// A moeda dos valores, na Bancada e no Planejador.
    unit: Unit,
    planner: planner::Planner,
}

impl Default for State {
    fn default() -> Self {
        // Só as classes que entram no binário: o índice pode citar uma que ainda não veio.
        let slugs = craft::class_slugs();
        let classes = craft::index().classes.into_iter().filter(|class| slugs.contains(&class.slug.as_str())).collect();
        // A semente do sorteio vem do relógio: cada abertura rola diferente, como o `Math.random` de lá.
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |since| since.as_nanos() as u64);
        Self {
            classes,
            slug: DEFAULT_SLUG.to_owned(),
            bench: Bench::open(DEFAULT_SLUG, DEFAULT_ILVL),
            tab: MatTab::Currencies,
            mat_query: String::new(),
            pane: Pane::Chances,
            selected: None,
            omens: Vec::new(),
            keep: false,
            toast: None,
            flash: HashSet::new(),
            fresh: HashSet::new(),
            flash_until: None,
            side: SideFilter::All,
            query: String::new(),
            open: HashSet::new(),
            origin: Origin::Base,
            revealing: None,
            ilvl_text: DEFAULT_ILVL.to_string(),
            rng: Rng::new(seed),
            targets: HashSet::new(),
            odds: None,
            odds_key: String::new(),
            sample: None,
            sampling: None,
            odds_job: None,
            pool: None,
            prices: None,
            prices_pending: false,
            prices_due: None,
            prices_failed: false,
            sub: Sub::Bench,
            unit: Unit::default(),
            planner: planner::Planner::default(),
        }
    }
}

/// O idioma dos textos de modificador: o do jogo.
fn mod_lang(view: GameView<'_>) -> ModLang {
    if view.names == GameNames::Pt { ModLang::Pt } else { ModLang::En }
}

/// O nome de um item do jogo no idioma do jogo (PoE2DB).
fn shown(view: GameView<'_>, name: &str) -> String {
    view.game_name(name, Some(NameKind::Items))
}

/// O aviso de quem tem na mão um material que pede a escolha do modificador: o sufixo do Bloodvial, o modificador que
/// a marca de Forgemark toma ou o que sobe de tier.
fn pick_key(mat: &Material) -> &'static str {
    match mat.mark {
        Some(craft::Forgemark::Upgrading) => "craft.pickUpgrade",
        Some(_) => "craft.pickMark",
        None => "craft.pickSuffix",
    }
}

/// O nome de um material no idioma do jogo. As ligas que o `names-pt.json` não tem (Protective Alloy, The Runebinder's
/// Alloy) trazem o nome oficial nos próprios dados do Craft (o `essence` da linha garantida).
fn mat_name(view: GameView<'_>, mat: &Material) -> String {
    let official = shown(view, &mat.name);
    if view.names != GameNames::Pt || official != mat.name {
        return official;
    }
    mat.row
        .as_ref()
        .and_then(|row| row.essence.as_ref())
        .filter(|essence| essence.en == mat.name && !essence.pt.is_empty())
        .map_or(official, |essence| essence.pt.clone())
}

/// As classes do seletor, com o nome oficial no idioma do JOGO (PoE2DB) e os atributos encurtados. Os oito jewels, que
/// nos dados são uma classe cada, entram como uma só, igual ao jogo ("Joias"): qual deles, quem escolhe é a lista de
/// bases ([`jewel_choices`]). O valor é o do jewel que está na bancada, ou o do primeiro.
fn class_choices(view: GameView<'_>, classes: &[craft::CraftClassInfo], slug: &str) -> Vec<Choice> {
    let pt = |en: &str| view.data.pt_name(en, Some(NameKind::Classes)).map(str::to_owned);
    let first = classes.iter().find(|class| craft::is_jewel(&class.slug)).map(|class| class.slug.as_str());
    let jewel = if craft::is_jewel(slug) { Some(slug) } else { first };
    classes
        .iter()
        .filter(|class| !craft::is_jewel(&class.slug) || jewel == Some(class.slug.as_str()))
        .map(|class| Choice { value: class.slug.clone(), label: craft::class_label(class, view.names == GameNames::Pt, pt) })
        .collect()
}

/// Os oito jewels, para a lista de bases: o valor é a classe de cada um nos dados.
fn jewel_choices(view: GameView<'_>, classes: &[craft::CraftClassInfo]) -> Vec<Choice> {
    classes
        .iter()
        .filter(|class| craft::is_jewel(&class.slug))
        .map(|class| Choice { value: class.slug.clone(), label: view.game_name(&class.slug.replace('_', " "), Some(NameKind::Bases)) })
        .collect()
}

/// O nome de uma base no idioma do jogo. Os dados do Craft trazem o `pt` da base em inglês quando o PoE2DB não
/// tinha a tradução na hora da importação ("Fanatic Bow"); o `names-pt.json` tem o nome oficial ("Arco Fanático").
fn base_name(view: GameView<'_>, en: &str, pt: &str) -> String {
    if view.names != GameNames::Pt {
        return en.to_owned();
    }
    let official = view.game_name(en, Some(NameKind::Bases));
    if official == en && !pt.is_empty() { pt.to_owned() } else { official }
}

impl State {
    /// O estado de partida. `GDE_SECTION` abre o Planejador (`planner`: o plano guiado, antes de colar), já com um arco
    /// raro colado e dois alvos (`planner-item`), com as contas (`planner-calc`) ou com elas e o melhor caminho à vista
    /// (`planner-best`), sempre na tela completa. O plano guiado com o item colado: `planner-targets` (o passo 2),
    /// `planner-guide` (o plano) e `planner-risk` (o plano que arrisca). As contas
    /// começam quando as cotações do poe.ninja chegam e levam alguns segundos: capturar com um `GDE_SNAPSHOT_FRAME` alto.
    /// Na Bancada, `bench-search` abre com "exalted" na pesquisa de materiais e `bench-essences`, nas Essências com
    /// uma Perfect na mão; `bench-pool`, na aba Pool; `bench-chances`, com um arco raro e o Exalted na mão. Só serve ao
    /// modo captura.
    pub fn from_env() -> Self {
        let wanted = std::env::var("GDE_SECTION").unwrap_or_default();
        let mut state = Self::default();
        if !wanted.starts_with("planner") {
            match wanted.as_str() {
                "bench-search" => state.mat_query = "exalted".to_owned(),
                "bench-essences" => {
                    state.tab = MatTab::Essences;
                    let perfect = state.bench.as_ref().and_then(|bench| {
                        bench.materials.essences.iter().find(|m| m.tier == craft::MatTier::Perfect).map(|m| m.id.clone())
                    });
                    state.selected = perfect;
                }
                "bench-pool" => state.pane = Pane::Pool,
                "bench-chances" => {
                    let rng = &mut state.rng;
                    if let (Some(bench), Some(alchemy)) = (state.bench.as_mut(), craft::currency("alchemy")) {
                        let _ = bench.apply(alchemy, &[], &mut || rng.next_f64());
                    }
                    state.selected = Some("exalt".to_owned());
                    state.refresh_odds();
                }
                _ => {}
            }
            return state;
        }
        state.sub = Sub::Planner;
        if wanted == "planner" {
            return state;
        }
        let rng = &mut state.rng;
        let text = state.bench.as_mut().and_then(|bench| {
            let alchemy = craft::currency("alchemy")?;
            bench.apply(alchemy, &[], &mut || rng.next_f64()).ok()?;
            Some(bench.copy_text())
        });
        if let Some(text) = text {
            state.planner.demo(&text, wanted != "planner-item" && wanted != "planner-targets", wanted == "planner-best");
            if matches!(wanted.as_str(), "planner-targets" | "planner-guide" | "planner-risk") {
                state.planner.demo_guide(wanted == "planner-risk");
            }
        }
        state
    }

    fn say(&mut self, text: String, ok: bool, now: Instant) {
        let until = now + if ok { TOAST_OK } else { TOAST_ERR };
        self.toast = Some(Toast { text, ok, until });
    }

    /// Há texto na pesquisa de materiais, com a Bancada à vista: o Esc dado num campo limpa a pesquisa.
    pub fn searching_materials(&self) -> bool {
        self.sub == Sub::Bench && !self.mat_query.is_empty()
    }

    fn selected_material(&self) -> Option<Material> {
        let id = self.selected.as_deref()?;
        self.bench.as_ref()?.materials.find(id).cloned()
    }

    fn omens(&self) -> Vec<&'static Omen> {
        craft::omens_of(&self.omens)
    }

    /// Algum presságio ativo é o Omen of Abyssal Echoes (rerrola a revelação).
    fn echoes(&self) -> bool {
        craft::has_effect(&self.omens(), craft::Effect::Echoes)
    }

    /// Material na mão e revelação aberta não andam juntos: abrir a revelação solta o material, e pegar um material
    /// fecha a revelação. Até 08/12/2026 a revelação ficava aberta, o material mudava o item e as opções velhas
    /// continuavam clicáveis (uma delas podia ser de uma família que o material acabara de pôr).
    fn close_reveal_if_holding(&mut self) {
        if self.selected.is_some() {
            self.revealing = None;
        }
    }

    /// Soltar tudo o que dependia do item de antes.
    fn forget(&mut self) {
        self.selected = None;
        self.omens.clear();
        self.toast = None;
        self.open.clear();
        self.revealing = None;
        self.flash.clear();
        self.fresh.clear();
    }

    /// Está na hora de pedir as cotações ao poe.ninja: marca o pedido e diz à raiz para pedir. A raiz pergunta ao abrir a
    /// aba (`opening`) e a cada pulso com a aba aberta.
    ///
    /// Pede na primeira vez, e de novo quando a cotação passa de [`PRICES_MAX_AGE`]. Enquanto isso, as cotações velhas
    /// continuam valendo. Sem resposta, tenta de novo ao abrir a aba ou, com ela aberta, a cada [`PRICES_RETRY`].
    pub fn wants_prices(&mut self, now: Instant, opening: bool) -> bool {
        if self.prices_pending {
            return false;
        }
        let due = self.prices_due.is_none_or(|due| now >= due);
        if !due && !(opening && self.prices_failed) {
            return false;
        }
        self.prices_pending = true;
        true
    }

    /// A resposta do pedido das cotações. Vazia (sem rede), as velhas ficam.
    fn prices_arrived(&mut self, prices: CraftPrices, now: Instant) {
        self.prices_pending = false;
        self.prices_failed = prices.is_empty();
        if self.prices_failed {
            self.prices_due = Some(now + PRICES_RETRY);
        } else {
            self.prices = Some(prices);
            self.prices_due = Some(now + PRICES_MAX_AGE);
        }
    }

    /// As cotações, quando já chegaram.
    fn prices(&self) -> Option<&CraftPrices> {
        self.prices.as_ref()
    }

    /// O preço de `n` unidades de um material na moeda escolhida (o nome do jogo sem "Orb"), quando o poe.ninja cota.
    fn price_text(&self, name: &str, n: u32, dict: Dictionary, view: GameView<'_>) -> Option<String> {
        let prices = self.prices()?;
        let ex = prices.ex_of(name)?;
        Some(Money::new(self.unit, view, Some(prices)).exact(dict, ex * f64::from(n)))
    }

    /// A moeda dos valores, com as cotações que já chegaram.
    fn money(&self, view: GameView<'_>) -> Money {
        Money::new(self.unit, view, self.prices())
    }

    pub fn update(&mut self, message: Message, view: GameView<'_>, now: Instant) -> Action {
        let message = match message {
            Message::Prices(prices) => {
                self.prices_arrived(prices, now);
                if self.prices.is_some() && self.planner.wants_demo_calc() {
                    return self.update(Message::Plan(planner::Message::Calc), view, now);
                }
                return Action::None;
            }
            Message::Plan(message) => {
                let action = match self.planner.update(message, view, self.prices.as_ref()) {
                    planner::Act::None => Action::None,
                    planner::Act::Paste => Action::Paste(Sub::Planner),
                    planner::Act::Work(job) => Action::Work(job),
                    planner::Act::Bench(bench, targets) => {
                        self.open_bench(*bench, targets);
                        Action::None
                    }
                };
                self.refresh_odds();
                self.refresh_pool();
                return action;
            }
            Message::Pasted(Sub::Planner, text) => return self.update(Message::Plan(planner::Message::Pasted(text)), view, now),
            Message::Sampled(key, sample) => {
                self.sampled(key, sample);
                return Action::None;
            }
            Message::SampleLost(key) => {
                if self.sampling.as_deref() == Some(key.as_str()) && key == self.draw_key() {
                    let sample = self.bench.as_ref().zip(self.selected_material()).and_then(|(bench, mat)| {
                        craft_odds::sample(&bench.item, &bench.data, &mat, &self.omens()).map(Arc::new)
                    });
                    self.sampled(key, sample);
                }
                return Action::None;
            }
            other => other,
        };
        let action = self.handle(message, view, now);
        self.refresh_odds();
        self.refresh_pool();
        action
    }

    /// "Abrir na bancada" do Planejador: o craft de exemplo vai para a bancada, com o histórico, e os alvos da conta
    /// viram os alvos das Chances.
    fn open_bench(&mut self, bench: Bench, targets: impl IntoIterator<Item = String>) {
        self.slug = bench.data.slug.clone();
        self.ilvl_text = bench.ilvl.to_string();
        if !bench.materials.tabs().contains(&self.tab) {
            self.tab = MatTab::Currencies;
        }
        self.bench = Some(bench);
        self.forget();
        self.targets = targets.into_iter().collect();
        self.sub = Sub::Bench;
    }

    /// O item colado do jogo vira o ponto de partida da bancada, no lugar do que estava nela; o texto que não serve só dá
    /// o aviso, e a bancada fica como está. Na mesma classe os alvos continuam (é o mesmo craft, colado de novo depois de
    /// um passo no jogo).
    fn paste(&mut self, text: Option<String>, dict: Dictionary, view: GameView<'_>, now: Instant) {
        let Some(text) = text.filter(|text| !text.trim().is_empty()) else {
            self.say(dict.t("plan.paste.empty"), false, now);
            return;
        };
        let pasted = match craft_paste::read(&text, &view.data.names_reverse) {
            Ok(pasted) => pasted,
            Err(err) => {
                let class = if let PasteError::NoCraftData(class) = &err { class.as_str() } else { "" };
                self.say(dict.tp(err.key(), &[("class", class)]), false, now);
                return;
            }
        };
        let mut said = vec![dict.t("craft.pasted")];
        if pasted.mirrored {
            said.push(dict.t("craft.pasted.mirrored"));
        } else if pasted.item.corrupted {
            said.push(dict.t("craft.pasted.corrupted"));
        }
        if !pasted.unknown.is_empty() {
            said.push(dict.tp("craft.pasted.unknown", &[("n", &pasted.unknown.len().to_string())]));
        }
        if !pasted.advanced && !pasted.item.mods.is_empty() {
            said.push(dict.t("craft.pasted.basic"));
        }
        let targets = if pasted.item.slug == self.slug { std::mem::take(&mut self.targets) } else { HashSet::new() };
        self.open_bench(Bench::from_pasted(pasted), targets);
        self.say(said.join(" · "), true, now);
    }

    /// Esc e Ctrl+Z na Bancada, como o `@HostListener('window:keydown')` do app em Electron; Ctrl+V nas duas subabas.
    pub fn key(&mut self, key: Key, view: GameView<'_>, now: Instant) -> Action {
        if self.sub == Sub::Planner {
            return if key == Key::Paste { Action::Paste(Sub::Planner) } else { Action::None };
        }
        let messages: &[Message] = match key {
            // Abrir a revelação já solta o material: fechar e soltar juntos é o mesmo que o app em Electron fazia.
            Key::Escape => &[Message::CloseReveal, Message::Cancel],
            Key::Undo => &[Message::Undo],
            Key::Paste => return Action::Paste(Sub::Bench),
        };
        for message in messages {
            let _ = self.update(message.clone(), view, now);
        }
        Action::None
    }

    /// De que escolha seriam as chances agora, sem os alvos: o item, o material e o presságio na mão.
    fn draw_key(&self) -> String {
        if self.selected.is_none() {
            return String::new();
        }
        self.choice_key()
    }

    /// O item, o material na mão (ou nenhum) e os presságios: de que são as chances e a pool. Vazio sem bancada.
    fn choice_key(&self) -> String {
        let Some(bench) = &self.bench else { return String::new() };
        let item = &bench.item;
        // O fraturado entra na chave: o Fracturing (e o desfazer dele) muda o que o Chaos pode tirar sem trocar os
        // uids. Até 08/12/2026, depois do Ctrl+Z num Fracturing, as Chances do Chaos ficavam com o item de antes.
        // A marca de subir tier também: ela não troca o uid, e o modificador marcado deixa de ser alvo.
        let uids: Vec<(u64, bool, bool)> = item.mods.iter().map(|m| (m.uid, m.fractured, m.forgemark.is_some())).collect();
        let selected = self.selected.as_deref().unwrap_or_default();
        format!(
            "{}|{}|{}|{:?}|{}|{uids:?}|{selected}|{:?}",
            self.slug, item.base.name, item.ilvl, item.rarity, item.corrupted, self.omens
        )
    }

    /// Refaz a pool da aba Pool se a escolha mudou, e só com a aba à vista: até 10/12/2026 ela era refeita a cada
    /// desenho (as chances de cada linha e os grupos da classe inteira).
    fn refresh_pool(&mut self) {
        if self.pane != Pane::Pool {
            return;
        }
        let key = self.choice_key();
        if self.pool.as_ref().is_some_and(|(known, ..)| *known == key) {
            return;
        }
        let mat = self.selected_material();
        let omens = self.omens();
        self.pool = self.bench.as_ref().map(|bench| {
            let (groups, total) = bench.pool(mat.as_ref(), &omens);
            (key, groups, total)
        });
    }

    /// A pool guardada, se é a da escolha de agora.
    fn pool_now(&self) -> Option<(&[PoolGroup], f64)> {
        let (known, groups, total) = self.pool.as_ref()?;
        (*known == self.choice_key()).then_some((groups.as_slice(), *total))
    }

    /// A escolha e os alvos.
    fn odds_key(&self, draw: &str) -> String {
        let mut targets: Vec<&String> = self.targets.iter().collect();
        targets.sort();
        format!("{draw}|{targets:?}")
    }

    /// Refaz as chances se a escolha mudou. A conta fechada é feita aqui; o sorteio repetido (4.000 tentativas da
    /// Alchemy) vai para fora da interface e volta em [`Message::Sampled`]. Com o sorteio guardado, marcar outro alvo só
    /// reconta.
    fn refresh_odds(&mut self) {
        let draw = self.draw_key();
        let key = self.odds_key(&draw);
        if key == self.odds_key {
            return;
        }
        self.odds_key = key;
        let (Some(bench), Some(mat)) = (&self.bench, self.selected_material()) else {
            self.odds = None;
            self.sampling = None;
            return;
        };
        let omens = self.omens();
        if !craft_odds::is_sampled(&mat, &omens) || craft::why_not(&bench.item, &bench.data, &mat, &omens).is_some() {
            self.odds = bench.odds(&mat, &omens, &self.targets);
            self.sampling = None;
            return;
        }
        if let Some((known, sample)) = &self.sample {
            if *known == draw {
                self.odds = Some((sample.odds.clone(), sample.hit(&self.targets)));
                self.sampling = None;
                return;
            }
        }
        self.odds = None;
        // Os alvos mudaram com o sorteio ainda fora: ele volta e a conta usa os alvos de então.
        if self.sampling.as_deref() == Some(draw.as_str()) {
            return;
        }
        self.odds_job =
            Some(OddsJob { key: draw.clone(), item: bench.item.clone(), data: bench.data.clone(), mat, omens });
        self.sampling = Some(draw);
    }

    /// Um sorteio voltou: fica guardado (o jogador pode voltar a ele) e vira as chances se é o que a tela espera.
    fn sampled(&mut self, key: String, sample: Option<Arc<Sample>>) {
        let awaited = self.sampling.as_deref() == Some(key.as_str());
        if awaited {
            self.sampling = None;
            self.odds = sample.as_ref().map(|sample| (sample.odds.clone(), sample.hit(&self.targets)));
        }
        if let Some(sample) = sample {
            self.sample = Some((key, sample));
        }
    }

    /// O sorteio que a raiz deve rodar fora da interface, se a última escolha pediu um.
    pub fn take_odds_job(&mut self) -> Option<OddsJob> {
        self.odds_job.take()
    }

    /// O sorteio das Chances ainda está fora: a aba diz que está contando.
    fn counting(&self) -> bool {
        self.sampling.is_some()
    }

    fn handle(&mut self, message: Message, view: GameView<'_>, now: Instant) -> Action {
        let dict = Dictionary::new(view.lang).with_game(view.names);
        let lang = mod_lang(view);
        match message {
            Message::Class(slug) => {
                if let Some(mut bench) = Bench::open(&slug, DEFAULT_ILVL) {
                    bench.set_ilvl(self.bench.as_ref().map_or(DEFAULT_ILVL, |b| b.ilvl));
                    self.slug = slug;
                    if !bench.materials.tabs().contains(&self.tab) {
                        self.tab = MatTab::Currencies;
                    }
                    if !pool::origins(&bench).iter().any(|(origin, _)| *origin == self.origin) {
                        self.origin = Origin::Base;
                    }
                    self.bench = Some(bench);
                    self.targets.clear();
                    self.forget();
                }
            }
            Message::Base(name) => {
                if let Some(bench) = &mut self.bench {
                    bench.pick_base(&name);
                    // Os soquetes são da base: a aba deles some numa base sem soquete.
                    if !bench.materials.tabs().contains(&self.tab) {
                        self.tab = MatTab::Currencies;
                    }
                }
                self.forget();
            }
            Message::Ilvl(value) => {
                self.ilvl_text = value.chars().filter(char::is_ascii_digit).take(3).collect();
                if let (Ok(n), Some(bench)) = (self.ilvl_text.parse::<u32>(), &mut self.bench) {
                    bench.set_ilvl(n);
                    // As opções da revelação dependem do nível do item.
                    self.revealing = None;
                }
            }
            Message::Sockets(n) => {
                if let Some(bench) = &mut self.bench {
                    bench.set_sockets(n);
                }
            }
            Message::Reset => {
                if let Some(bench) = &mut self.bench {
                    bench.reset();
                }
                self.forget();
            }
            // Abrir um tipo sai da pesquisa: ou se pesquisa em todos, ou se anda por um.
            Message::Tab(tab) => {
                self.tab = tab;
                self.mat_query.clear();
            }
            Message::Search(query) => self.mat_query = query,
            Message::Pick(id) => {
                self.selected = if self.selected.as_deref() == Some(id.as_str()) { None } else { Some(id) };
                self.close_reveal_if_holding();
            }
            Message::Omen(id) => craft::toggle_omen(&mut self.omens, id),
            Message::ClearOmen(id) => self.omens.retain(|omen| *omen != id),
            Message::Keep(keep) => self.keep = keep,
            Message::Apply => self.apply(None, dict, view, now),
            Message::ApplyOn(uid) => self.apply(Some(uid), dict, view, now),
            Message::Reforge => self.reforge(dict, view, now),
            Message::Cancel => {
                self.selected = None;
                self.revealing = None;
            }
            Message::Undo => {
                if self.bench.as_mut().is_some_and(Bench::undo) {
                    self.flash.clear();
                    self.fresh.clear();
                    self.toast = None;
                    self.revealing = None;
                }
            }
            Message::Unsocket(index) => {
                if self.selected.is_none() {
                    if let Some(bench) = &mut self.bench {
                        bench.unsocket(index);
                    }
                }
            }
            Message::OpenReveal => {
                let rng = &mut self.rng;
                if let Some(bench) = self.bench.as_ref().filter(|b| b.unrevealed()) {
                    let options = bench.reveal_options(&mut || rng.next_f64());
                    self.selected = None;
                    self.revealing = Some(Revealing { options, rerolled: false });
                }
            }
            Message::Reroll => {
                let echoes = self.echoes();
                let rng = &mut self.rng;
                if let (Some(bench), Some(revealing), true) = (&mut self.bench, &mut self.revealing, echoes) {
                    if !revealing.rerolled {
                        // Só o Abyssal Echoes é gasto aqui; os outros presságios continuam na mão.
                        self.omens.retain(|id| {
                            let spent = craft::omen(id).is_some_and(|omen| omen.effect == craft::Effect::Echoes);
                            if spent {
                                bench.spend_omen(id);
                            }
                            !spent
                        });
                        revealing.options = bench.reveal_options(&mut || rng.next_f64());
                        revealing.rerolled = true;
                    }
                }
            }
            Message::RevealPick(index) => {
                let row = self.revealing.as_ref().and_then(|r| r.options.get(index).cloned());
                let rng = &mut self.rng;
                if let (Some(bench), Some(row)) = (&mut self.bench, row) {
                    if let Some(added) = bench.reveal(&row, &mut || rng.next_f64()) {
                        self.revealing = None;
                        self.flash = HashSet::from([added.uid]);
                        self.fresh = self.flash.clone();
                        self.flash_until = Some(now + FLASH);
                        let text = dict.tp("craft.revealed", &[("mod", &craft::mod_text(&added, lang))]);
                        self.say(text, true, now);
                    }
                }
            }
            Message::CloseReveal => self.revealing = None,
            Message::Pane(pane) => self.pane = pane,
            Message::Side(side) => self.side = side,
            Message::Query(query) => self.query = query,
            Message::Toggle(key) => {
                if !self.open.remove(&key) {
                    self.open.insert(key);
                }
            }
            Message::AddMod(id) => self.add_mod(&id, dict, view, now),
            Message::Origin(origin) => self.origin = origin,
            Message::Copy => {
                if let Some(bench) = &self.bench {
                    return Action::Copy(bench.copy_text());
                }
            }
            Message::Paste => return Action::Paste(Sub::Bench),
            Message::Pasted(_, text) => self.paste(text, dict, view, now),
            Message::Target(fam) => {
                if !self.targets.remove(&fam) {
                    self.targets.insert(fam);
                }
            }
            Message::ClearTargets => self.targets.clear(),
            Message::Sub(sub) => self.sub = sub,
            Message::Unit(unit) => self.unit = unit,
            // Atendidas em `update`, antes de chegar aqui.
            Message::Prices(_) | Message::Plan(_) | Message::Sampled(..) | Message::SampleLost(_) => {}
        }
        Action::None
    }

    /// O clique no item com o material na mão. `target` é o modificador clicado, para o material que pede a escolha (o
    /// sufixo que o Bloodvial troca): com um só que serve, o clique no item já vale por ele; com mais de um, o aviso
    /// pede a escolha.
    fn apply(&mut self, target: Option<u64>, dict: Dictionary, view: GameView<'_>, now: Instant) {
        let (Some(mat), Some(bench)) = (self.selected_material(), self.bench.as_mut()) else { return };
        let picks = craft_bench::pick_targets(&bench.item, &bench.data, &mat);
        let target = match (target, picks.as_slice()) {
            (Some(uid), _) if picks.contains(&uid) => Some(uid),
            (_, [only]) => Some(*only),
            // O material não pede escolha, ou não serve agora: a regra responde.
            (_, []) => None,
            _ => {
                self.say(dict.t(pick_key(&mat)), false, now);
                return;
            }
        };
        let omens = craft::omens_of(&self.omens);
        let rng = &mut self.rng;
        match bench.apply_on(&mat, &omens, target, &mut || rng.next_f64()) {
            Err(err) => {
                let n = err.n.map(|n| n.to_string()).unwrap_or_default();
                let why = dict.tp(err.key, &[("n", &n)]);
                self.say(dict.tp("craft.blocked", &[("why", &why)]), false, now);
            }
            Ok(applied) => {
                let lang = mod_lang(view);
                // O item mudou: opções de revelação sorteadas antes não valem mais.
                self.revealing = None;
                self.flash = craft_bench::flashed(&bench.item, &applied);
                self.fresh = applied.added.iter().map(|m| m.uid).collect();
                self.flash_until = Some(now + FLASH);
                let mut parts = vec![dict.tp("craft.applied", &[("name", &mat_name(view, &mat))])];
                // A marca de subir tier fica no próprio modificador: nada entra nem sai, e é ele que acende.
                if mat.mark == Some(craft::Forgemark::Upgrading) {
                    if let Some(m) = target.and_then(|uid| bench.item.mods.iter().find(|m| m.uid == uid)) {
                        self.flash = HashSet::from([m.uid]);
                        parts.push(dict.tp("craft.markedUp", &[("mod", &craft::mod_text(m, lang))]));
                    }
                }
                for m in &applied.removed {
                    parts.push(dict.tp("craft.removed", &[("mod", &craft::mod_text(m, lang))]));
                }
                for m in &applied.added {
                    parts.push(if m.unrevealed {
                        dict.t("craft.addedUnrevealed")
                    } else {
                        dict.tp("craft.added", &[("mod", &craft::mod_text(m, lang))])
                    });
                }
                if applied.rerolled {
                    parts.push(dict.t("craft.rerolled"));
                }
                if mat.action == craft::Action::Fracture {
                    parts.push(dict.t("craft.fracturedMsg"));
                }
                if let Some(socket) = &mat.socket {
                    parts.push(if lang == ModLang::Pt && !socket.pt.is_empty() { socket.pt.clone() } else { socket.en.clone() });
                }
                // Saem da mão só os presságios gastos (os deste material); os de outra moeda continuam ativos.
                self.omens.retain(|id| !applied.omens.contains(id));
                if !self.keep {
                    self.selected = None;
                }
                self.say(parts.join(" · "), true, now);
            }
        }
    }

    /// O "Reforjar" do item: cada marca de Forgemark vira o que promete, e o aviso diz o que entrou.
    fn reforge(&mut self, dict: Dictionary, view: GameView<'_>, now: Instant) {
        let Some(bench) = self.bench.as_mut() else { return };
        let rng = &mut self.rng;
        match bench.reforge(&mut || rng.next_f64()) {
            Err(err) => {
                let n = err.n.map(|n| n.to_string()).unwrap_or_default();
                let why = dict.tp(err.key, &[("n", &n)]);
                self.say(dict.tp("craft.blocked", &[("why", &why)]), false, now);
            }
            Ok(applied) => {
                let lang = mod_lang(view);
                self.revealing = None;
                self.flash = applied.added.iter().map(|m| m.uid).collect();
                self.fresh = self.flash.clone();
                self.flash_until = Some(now + FLASH);
                let mut parts = vec![dict.t("craft.reforged")];
                parts.extend(applied.removed.iter().map(|m| dict.tp("craft.removed", &[("mod", &craft::mod_text(m, lang))])));
                parts.extend(applied.added.iter().map(|m| dict.tp("craft.added", &[("mod", &craft::mod_text(m, lang))])));
                self.say(parts.join(" · "), true, now);
            }
        }
    }

    /// O "+" de um tier da pool: o modificador entra no item sem moeda, e o aviso diz o que entrou (ou por que não).
    fn add_mod(&mut self, id: &str, dict: Dictionary, view: GameView<'_>, now: Instant) {
        let Some(bench) = self.bench.as_mut() else { return };
        let Some(row) = bench.data.mods.iter().find(|row| row.id == id).cloned() else { return };
        let rng = &mut self.rng;
        match bench.add_manual(&row, &mut || rng.next_f64()) {
            Err(err) => {
                let n = err.n.map(|n| n.to_string()).unwrap_or_default();
                let why = dict.tp(err.key, &[("n", &n)]);
                self.say(dict.tp("craft.blocked", &[("why", &why)]), false, now);
            }
            Ok(added) => {
                // O item mudou: opções de revelação sorteadas antes não valem mais.
                self.revealing = None;
                self.flash = HashSet::from([added.uid]);
                self.fresh = self.flash.clone();
                self.flash_until = Some(now + FLASH);
                let what = dict.tp("craft.added", &[("mod", &craft::mod_text(&added, mod_lang(view)))]);
                self.say(format!("{} · {what}", dict.t("craft.hist.manual")), true, now);
            }
        }
    }

    /// O pulso de 250 ms: o aviso e o brilho que somem sozinhos.
    pub fn tick(&mut self, now: Instant) {
        if self.toast.as_ref().is_some_and(|toast| now >= toast.until) {
            self.toast = None;
        }
        if self.flash_until.is_some_and(|until| now >= until) {
            self.flash.clear();
            self.fresh.clear();
            self.flash_until = None;
        }
    }

    /// Quantos passos a bancada guarda, para os testes da raiz.
    #[cfg(test)]
    pub(crate) fn steps(&self) -> usize {
        self.bench.as_ref().map_or(0, |bench| bench.history.len())
    }

    /// A área de transferência respondeu ao [`Action::Copy`].
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        let key = if done { "craft.copied" } else { "regex.copyFail" };
        self.say(dict.t(key), done, now);
    }

    /// A subaba aberta.
    pub fn sub(&self) -> Sub {
        self.sub
    }

    /// A moeda dos valores, na ponta direita da fila das subabas: "Valores em" e as três moedas soltas, a escolhida
    /// acesa, com o nome ao passar o mouse. Vale para a Bancada e para o Planejador.
    fn unit_picker<'a>(&self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
        let options = Unit::ALL
            .iter()
            .map(|&unit| {
                let chosen = unit == self.unit;
                let word = orb_word(view, unit.orb());
                let names = craft_bench::material_icon_names(unit.orb());
                let face: Element<'a, Message> = match craft_bench::icon_path(&view.data.icons, names.iter().map(String::as_str))
                    .and_then(crate::game_icons::by_path)
                {
                    Some(handle) => iced::widget::image(handle)
                        .width(Length::Fixed(theme.px(26.0)))
                        .height(Length::Fixed(theme.px(26.0)))
                        .opacity(if chosen { 1.0 } else { tk::UNCHOSEN })
                        .into(),
                    // Sem o ícone, o nome da moeda.
                    None => text(word.clone())
                        .font(tk::body_font())
                        .size(theme.fs(Fs::Xs))
                        .color(if chosen { tk::FORGE_TEXT } else { tk::TEXT_2 })
                        .into(),
                };
                (face, word, Message::Unit(unit))
            })
            .collect();
        let coins = widgets::icon_choices(theme, options, Unit::ALL.iter().position(|&unit| unit == self.unit));
        row![text(dict.t("craft.unitIn")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), coins]
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center)
            .into()
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, view } = scene;
        let tabs = widgets::subtabs(
            theme,
            pace,
            Sub::ALL.iter().map(|sub| (dict.t(sub.label_key()), Message::Sub(*sub))).collect(),
            Sub::ALL.iter().position(|sub| *sub == self.sub),
        );
        let tabs = row![tabs, Space::new().width(Length::Fill), self.unit_picker(theme, dict, view)]
            .spacing(theme.px(16.0))
            .height(Length::Fixed(theme.px(widgets::SUBTABS_HEIGHT)))
            .align_y(iced::Alignment::Center);
        let tabs = container(tabs).padding(Padding { right: theme.px(SIDE), left: theme.px(LEFT), ..Padding::ZERO });
        let body = match self.sub {
            Sub::Bench => self.bench_view(Scene { theme, dict, pace, view }),
            Sub::Planner => self.planner.view(theme, dict, pace, view, self.prices.as_ref(), self.unit),
        };
        let body = motion::reveal(pace, motion::key(self.sub.label_key()), body).rise(theme.px(12.0)).veil(tk::BG);
        column![tabs, body].height(Length::Fill).into()
    }

    /// A Bancada: a faixa de cima, as três colunas e a faixa do gasto.
    fn bench_view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, view } = scene;
        let head = container(self.header(theme, dict, view)).padding(Padding {
            top: theme.px(10.0),
            right: theme.px(SIDE),
            bottom: theme.px(12.0),
            left: theme.px(LEFT),
        });
        let Some(bench) = &self.bench else {
            let error = text(dict.t("craft.loadError")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::DANGER);
            return column![head, container(error).padding(Padding::from([0.0, theme.px(LEFT)]))].into();
        };
        let columns = row![
            container(materials::view(self, bench, theme, dict, view)).width(Length::Fixed(theme.px(MATERIALS_WIDTH))).height(Length::Fill),
            container(item_card::view(self, bench, theme, dict, view)).width(Length::Fill).height(Length::Fill),
            container(self.analysis(bench, theme, dict, pace, view)).width(Length::Fixed(theme.px(ANALYSIS_WIDTH))).height(Length::Fill),
        ]
        .spacing(theme.px(16.0))
        .height(Length::Fill);
        let page = column![
            head,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            container(columns).height(Length::Fill).padding(Padding {
                top: theme.px(14.0),
                right: theme.px(SIDE),
                bottom: 0.0,
                left: theme.px(SIDE),
            }),
            container(self.spent(bench, theme, dict, view)).padding(Padding::from([theme.px(12.0), theme.px(SIDE)])),
        ]
        .height(Length::Fill);
        // O botão direito em qualquer lugar da bancada solta o material, como no app em Electron.
        iced::widget::mouse_area(page).on_right_press(Message::Cancel).into()
    }

    /// A faixa de cima: o título à esquerda; à direita, o item que está na bancada (tipo, base, nível, soquetes),
    /// o reiniciar e o copiar.
    fn header<'a>(&'a self, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
        let mut title = Column::new()
            .spacing(theme.px(2.0))
            .width(Length::Fill)
            .push(text(dict.t("craft.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE));
        // Na janela estreita a frase de baixo quebraria em três linhas e empurraria a bancada: fica só o título.
        if theme.room() >= 0.97 {
            title = title.push(text(dict.t("craft.sub")).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED));
        }

        let classes = class_choices(view, &self.classes, &self.slug);
        let class = classes.iter().find(|c| c.value == self.slug).cloned();
        let mut controls = Row::new().spacing(theme.px(12.0)).align_y(iced::Alignment::End).push(labeled(
            theme,
            dict.t("craft.class"),
            container(widgets::select(theme, classes, class, |c: Choice| Message::Class(c.value))).width(Length::Fixed(theme.px(190.0))),
        ));
        if let Some(bench) = &self.bench {
            let bases: Vec<Choice> = bench
                .bases()
                .into_iter()
                .map(|base| {
                    let name = base_name(view, &base.name, &base.pt);
                    let label = if base.lvl > 0 { format!("{name} ({})", base.lvl) } else { name };
                    Choice { value: base.name.clone(), label }
                })
                .collect();
            let base = bases.iter().find(|b| b.value == bench.base).cloned();
            // O jewel tem uma base só nos dados: a lista traz os oito, e escolher outro troca a classe.
            let bases = if craft::is_jewel(&self.slug) {
                let jewels = jewel_choices(view, &self.classes);
                let jewel = jewels.iter().find(|j| j.value == self.slug).cloned();
                widgets::select(theme, jewels, jewel, |j: Choice| Message::Class(j.value))
            } else {
                widgets::select(theme, bases, base, |b: Choice| Message::Base(b.value))
            };
            controls = controls
                .push(labeled(theme, dict.t("craft.base"), container(bases).width(Length::Fixed(theme.px(230.0)))))
                .push(labeled(
                    theme,
                    dict.t("craft.ilvl"),
                    container(widgets::field(theme, "82", &self.ilvl_text, Message::Ilvl)).width(Length::Fixed(theme.px(64.0))),
                ));
            let max = bench.materials.socket_max;
            if max > 0 {
                let n = bench.item.sockets;
                let sockets = row![
                    widgets::icon_btn_maybe(theme, Icon::Minus, (n > 0).then(|| Message::Sockets(n - 1))),
                    text(n.to_string()).font(tk::body_font()).size(theme.fs(Fs::Lg)).color(tk::TEXT),
                    widgets::icon_btn_maybe(theme, Icon::Plus, (n < max).then(|| Message::Sockets(n + 1))),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center);
                controls = controls.push(labeled(theme, dict.t("craft.socketsN"), sockets));
            }
            controls = controls
                .push(widgets::tool(theme, Icon::Reset, tk::TEXT_2, dict.t("craft.reset"), Some(Message::Reset)))
                .push(widgets::forge_action_btn(theme, Icon::Copy, dict.t("craft.copy"), Some(Message::Copy)));
        }
        row![title, controls].spacing(theme.px(24.0)).align_y(iced::Alignment::End).into()
    }

    /// A coluna da direita: as abas Chances, Pool e Histórico, com o fio que desliza até a aberta.
    fn analysis<'a>(&'a self, bench: &'a Bench, theme: Theme, dict: Dictionary, pace: Pace, view: GameView<'_>) -> Element<'a, Message> {
        let tabs = Pane::ALL.iter().fold(Row::new().spacing(theme.px(22.0)).height(Length::Fill), |line, pane| {
            let active = *pane == self.pane;
            let mut label = dict.t(pane.label_key());
            if *pane == Pane::History && !bench.history.is_empty() {
                label = format!("{label} {}", bench.history.len());
            }
            let face = text(tk::spaced(&label.to_uppercase()))
                .font(tk::title_font())
                .size(theme.fs(Fs::Xs))
                .height(Length::Fill)
                .align_y(iced::alignment::Vertical::Center);
            line.push(button(face).height(Length::Fill).padding(0).on_press(Message::Pane(*pane)).style(move |_, status| button::Style {
                background: None,
                text_color: if active {
                    tk::NAV_ACTIVE
                } else if Touch::of(status).lit() {
                    tk::EMBER
                } else {
                    tk::MUTED
                },
                ..Default::default()
            }))
        });
        let selected = Pane::ALL.iter().position(|pane| *pane == self.pane);
        let head = motion::marker(pace, Look::Line, selected, tabs);
        let body: Element<'a, Message> = match self.pane {
            Pane::Chances => odds::view(self, bench, theme, dict, view),
            Pane::Pool => pool::view(self, bench, theme, dict, view),
            Pane::History => history::view(bench, theme, dict, view),
        };
        frame(theme, head.into(), scroll(theme, body), None)
    }

    /// A faixa do gasto: o que foi usado, com o ícone e a quantidade, e o total pelas cotações do poe.ninja.
    fn spent<'a>(&'a self, bench: &'a Bench, theme: Theme, dict: Dictionary, view: GameView<'_>) -> Element<'a, Message> {
        let label = text(tk::spaced(&dict.t("craft.cost").to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER);
        let source = if self.prices().is_some() { dict.t("craft.pricesFrom") } else { dict.t("craft.noPrices") };
        let source = text(source).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED);
        let mut line = Row::new().spacing(theme.px(14.0)).align_y(iced::Alignment::Center).push(label);
        if bench.used_count() == 0 {
            line = line
                .push(text(dict.t("craft.noUsed")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED))
                .push(Space::new().width(Length::Fill))
                .push(source);
        } else {
            let chips = bench.used_list().into_iter().fold(Row::new().spacing(theme.px(6.0)), |chips, (id, n)| {
                let name = bench.used_name(&id);
                let shown_name = bench.materials.find(&id).map_or_else(|| shown(view, &name), |mat| mat_name(view, mat));
                let mut label = format!("{shown_name} ×{n}");
                if let Some(price) = self.price_text(&name, n, dict, view) {
                    label = format!("{label} · {price}");
                }
                chips.push(used_chip(theme, named_icon(view, &name, theme.px(22.0)), label))
            });
            let total: Element<'a, Message> = match self.prices() {
                Some(prices) => {
                    let names: Vec<(String, u32)> = bench.used_list().into_iter().map(|(id, n)| (bench.used_name(&id), n)).collect();
                    let spent = prices.spent(names.iter().map(|(name, n)| (name.as_str(), *n)));
                    let money = self.money(view);
                    let mut total = Row::new()
                        .spacing(theme.px(10.0))
                        .align_y(iced::Alignment::Center)
                        .push(note(theme, dict.t("craft.total"), tk::MUTED))
                        .push(
                            text(money.exact(dict, spent.ex))
                                .font(tk::body_font())
                                .size(theme.fs(Fs::Lg))
                                .color(tk::COPPER_2),
                        );
                    // A outra moeda, de referência: o Divine, ou o Exalted quando o total já está em Divine.
                    let other = if money.unit == Unit::Divine && !money.fell_back {
                        Some(format!("≈ {} {}", amount(dict, spent.ex), orb_word(view, "Exalted Orb")))
                    } else {
                        spent.divine.map(|divine| format!("≈ {} {}", amount(dict, divine), orb_word(view, "Divine Orb")))
                    };
                    if let Some(other) = other {
                        total = total.push(note(theme, other, tk::MUTED));
                    }
                    if let Some(missing) = money.missing(dict, view) {
                        total = total.push(note(theme, missing, tk::WARN));
                    }
                    if spent.unpriced > 0 {
                        total = total.push(note(theme, dict.tp("craft.unpriced", &[("n", &spent.unpriced.to_string())]), tk::MUTED));
                    }
                    total.into()
                }
                None => note(theme, format!("{}: {}", dict.t("craft.total"), dict.t("craft.noPrice")), tk::MUTED),
            };
            line = line
                .push(container(chips.wrap().vertical_spacing(theme.px(6.0))).width(Length::Fill))
                .push(total)
                .push(source);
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

/// Um valor de moeda com os separadores do idioma da interface (o mesmo formato da Economia).
fn amount(dict: Dictionary, value: f64) -> String {
    gde_core::economy::format_amount(value, dict.lang())
}

/// A moeda pelo nome oficial sem "Orb"/"Orbe", como na Economia ("Exaltado", "Divino").
fn orb_word(view: GameView<'_>, en: &str) -> String {
    crate::screens::economy::orb_word(view, en)
}

/// Uma opção de lista de escolha: o valor e o nome que aparece.
#[derive(Debug, Clone, PartialEq)]
struct Choice {
    value: String,
    label: String,
}

impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// Um rótulo pequeno em cima de um controle.
fn labeled<'a>(theme: Theme, label: String, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED), control.into()]
        .spacing(theme.px(4.0))
        .into()
}

/// Uma coluna da bancada: a cabeça (da mesma altura nas três), o corpo e, se houver, o pé.
fn frame<'a>(theme: Theme, head: Element<'a, Message>, body: Element<'a, Message>, foot: Option<Element<'a, Message>>) -> Element<'a, Message> {
    let head = container(head)
        .height(Length::Fixed(theme.px(HEAD)))
        .width(Length::Fill)
        .align_y(iced::alignment::Vertical::Center)
        .padding(Padding::from([0.0, theme.px(16.0)]));
    let mut parts = Column::new().push(head).push(widgets::hairline(tk::LINE)).push(container(body).height(Length::Fill));
    if let Some(foot) = foot {
        parts = parts.push(widgets::hairline(tk::LINE)).push(foot);
    }
    widgets::panel(parts).padding(0).width(Length::Fill).height(Length::Fill).clip(true).into()
}

/// O corpo que rola de uma coluna.
fn scroll<'a>(theme: Theme, content: Element<'a, Message>) -> Element<'a, Message> {
    scrollable(container(content).width(Length::Fill).padding(Padding {
        top: theme.px(12.0),
        right: theme.px(18.0),
        bottom: theme.px(14.0),
        left: theme.px(14.0),
    }))
    .direction(widgets::slim_bar())
    .style(widgets::slim_rail)
    .height(Length::Fill)
    .into()
}

/// O título de uma coluna.
fn panel_title<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    text(label).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE).into()
}

/// Um botão pequeno de escolha: aceso quando escolhido, apagado quando não serve agora.
fn chip_btn<'a>(theme: Theme, label: String, on: bool, dim: bool, message: Option<Message>) -> Element<'a, Message> {
    icon_chip_btn(theme, None, label, on, dim, message)
}

/// O mesmo botão, com o ícone do material antes do nome (quando o app tem o ícone dele).
fn icon_chip_btn<'a>(
    theme: Theme,
    icon: Option<Element<'a, Message>>,
    label: String,
    on: bool,
    dim: bool,
    message: Option<Message>,
) -> Element<'a, Message> {
    let face = Row::new()
        .spacing(theme.px(6.0))
        .align_y(iced::Alignment::Center)
        .extend(icon)
        .push(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)));
    button(face)
        .padding(Padding::from([theme.px(5.0), theme.px(12.0)]))
        .on_press_maybe(message)
        .style(move |_, status| chip_skin(on, dim, status))
        .into()
}

/// O chip miúdo dos níveis de um material (Normal, Greater, Perfect), embaixo da linha dele: só o nome do nível.
fn tier_chip<'a>(theme: Theme, label: String, on: bool, dim: bool, message: Message) -> Element<'a, Message> {
    button(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)))
        .padding(Padding::from([theme.px(2.0), theme.px(12.0)]))
        .on_press(message)
        .style(move |_, status| chip_skin(on, dim, status))
        .into()
}

/// A pele dos chips de escolha: aceso em cobre quando escolhido, apagado quando não serve agora.
fn chip_skin(on: bool, dim: bool, status: button::Status) -> button::Style {
    let lit = Touch::of(status).lit();
    let (background, edge, ink) = if on {
        (tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT)
    } else {
        let ink = if lit { tk::EMBER } else if dim { tk::faded(tk::TEXT_2) } else { tk::TEXT_2 };
        (tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM), if lit { tk::COPPER_DIM } else { tk::LINE_2 }, ink)
    };
    button::Style {
        background: Some(background),
        text_color: ink,
        border: Border { color: edge, width: 1.0, radius: Radius::new(999.0) },
        ..Default::default()
    }
}

/// Uma pílula do gasto: o ícone do material e o texto.
fn used_chip<'a>(theme: Theme, icon: Option<Element<'a, Message>>, label: String) -> Element<'a, Message> {
    let face = Row::new()
        .spacing(theme.px(6.0))
        .align_y(iced::Alignment::Center)
        .extend(icon)
        .push(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT_2));
    container(face)
        .padding(Padding { top: theme.px(2.0), right: theme.px(10.0), bottom: theme.px(2.0), left: theme.px(4.0) })
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// O ícone de um material: o do primeiro nome da lista que o app tiver (`craft_bench::icon_path`, a regra do app
/// em Electron). Apagado quando o material não serve agora.
fn mat_icon<'a, 'n>(view: GameView<'_>, names: impl IntoIterator<Item = &'n str>, side: f32, dim: bool) -> Option<Element<'a, Message>> {
    let handle = craft_bench::icon_path(&view.data.icons, names).and_then(crate::game_icons::by_path)?;
    let opacity = if dim { tk::DISABLED } else { 1.0 };
    Some(iced::widget::image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).opacity(opacity).into())
}

/// O ícone de um material pelo nome dele, ou pelo do tipo sem Lesser/Greater/Perfect (o `matIcon` do app em Electron).
fn named_icon<'a>(view: GameView<'_>, name: &str, side: f32) -> Option<Element<'a, Message>> {
    let names = craft_bench::material_icon_names(name);
    mat_icon(view, names.iter().map(String::as_str), side, false)
}

/// Um selo pequeno (origem do modificador, lorde).
fn badge<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Message> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(color))
        .padding(Padding::from([theme.px(1.0), theme.px(8.0)]))
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(color, 0.08))),
            border: Border { color: tk::with_alpha(color, 0.45), width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// A cor de uma tag de modificador: os tokens `TAG_*` do tema e, para as outras, os de sempre. As raras (lacaio, gema,
/// aura, maldição, afecção, patuá) e o "dano", que está em quase tudo, ficam discretas.
fn tag_color(tag: &str) -> Color {
    match tag {
        "fire" => tk::TAG_FIRE,
        "cold" => tk::TAG_COLD,
        "lightning" => tk::TAG_LIGHTNING,
        "chaos" => tk::TAG_CHAOS,
        "physical" => tk::TAG_PHYSICAL,
        "elemental" => tk::TAG_ELEMENTAL,
        "life" => tk::TAG_LIFE,
        "mana" => tk::TAG_MANA,
        "energy_shield" => tk::TAG_ENERGY_SHIELD,
        "armour" => tk::TAG_ARMOUR,
        "evasion" => tk::TAG_EVASION,
        "resistance" => tk::TAG_RESISTANCE,
        "caster" => tk::TAG_CASTER,
        "attack" => tk::COPPER_2,
        "critical" => tk::TAG_CRITICAL,
        "speed" => tk::OK,
        "attribute" => tk::ROSE,
        _ => tk::MUTED,
    }
}

/// As tags de um modificador, cada uma numa pílula da cor dela, pelo nome do jogo (como o PoE2DB mostra). `None` =
/// linha sem tag. Miúdas (`Fs::Xxs`), embaixo do texto do modificador na pool, no Planejador e no item: acompanham o
/// texto sem disputar com ele (até 09/12/2026 eram do tamanho `Fs::Xs`, quase o do texto).
fn tag_chips<'a>(theme: Theme, row: &CraftRow, lang: ModLang) -> Option<Element<'a, Message>> {
    if row.tags.is_empty() {
        return None;
    }
    let chips = row.tags.iter().fold(Row::new().spacing(theme.px(3.0)), |line, tag| {
        let color = tag_color(tag);
        line.push(
            container(text(craft::tag_name(tag, lang)).font(tk::body_font()).size(theme.fs(Fs::Xxs)).color(color))
                .padding(Padding::from([0.0, theme.px(4.0)]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(tk::with_alpha(color, 0.10))),
                    border: Border { color: tk::with_alpha(color, 0.35), width: 1.0, radius: Radius::new(999.0) },
                    ..Default::default()
                }),
        )
    });
    Some(chips.wrap().vertical_spacing(theme.px(3.0)).into())
}

/// A pílula do tier ("T2"), em cobre.
fn tier_pill<'a>(theme: Theme, label: String, color: Color) -> Element<'a, Message> {
    container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(color))
        .padding(Padding::from([theme.px(1.0), theme.px(7.0)]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::COPPER_DIM, 0.25))),
            border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(999.0) },
            ..Default::default()
        })
        .into()
}

/// Um texto pequeno.
fn note<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Message> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(color).into()
}

/// Um texto do tamanho do corpo das colunas.
fn line_text<'a>(theme: Theme, content: String, color: Color) -> Element<'a, Message> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(color).into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use std::sync::OnceLock;

    use gde_core::craft::optimizer::OptOpts;
    use gde_core::craft::plan::SimOpts;
    use gde_core::craft::Rarity;
    use gde_core::{GameData, UiLang};

    /// As tags que têm cor própria não repetem cor (as que aparecem juntas no mesmo modificador, como ataque, elemental,
    /// fogo e crítico, ficam distinguíveis); as outras ficam discretas.
    #[test]
    fn cada_tag_tem_a_propria_cor() {
        let coloridas = [
            "fire", "cold", "lightning", "chaos", "physical", "elemental", "life", "mana", "energy_shield", "armour", "evasion",
            "resistance", "caster", "attack", "critical", "speed", "attribute",
        ];
        let cores: Vec<Color> = coloridas.iter().map(|tag| tag_color(tag)).collect();
        for (i, a) in cores.iter().enumerate() {
            assert_ne!(*a, tk::MUTED, "{}", coloridas[i]);
            for (j, b) in cores.iter().enumerate().skip(i + 1) {
                assert_ne!(a, b, "{} e {} com a mesma cor", coloridas[i], coloridas[j]);
            }
        }
        assert_eq!(tag_color("damage"), tk::MUTED);
        assert_eq!(tag_color("nada"), tk::MUTED);
        let linha = CraftRow { tags: vec!["fire".into(), "attack".into()], ..CraftRow::default() };
        assert!(tag_chips(Theme::default(), &linha, ModLang::Pt).is_some());
        assert!(tag_chips(Theme::default(), &CraftRow::default(), ModLang::Pt).is_none());
    }

    /// Um arco copiado com o Ctrl+Alt+C, com um fraturado e uma linha inventada, que o leitor não reconhece.
    const COLADO: &str = "Item Class: Bows\nRarity: Rare\nDoom Song\nHeavy Bow\n--------\nSockets: S \n--------\n\
        Item Level: 82\n--------\n{ Prefix Modifier \"Merciless\" (Tier: 1) — Damage, Physical, Attack }\n\
        172(170-179)% increased Physical Damage\n\
        { Fractured Suffix Modifier \"of the Mongoose\" (Tier: 8) — Attribute }\n+7(5-8) to Dexterity\n\
        { Suffix Modifier \"of Nothing\" (Tier: 1) }\n+3 to Something Strange";

    fn dados() -> &'static GameData {
        static DATA: OnceLock<GameData> = OnceLock::new();
        DATA.get_or_init(|| GameData::load().unwrap())
    }

    fn jogo(names: GameNames) -> GameView<'static> {
        GameView { data: dados(), lang: UiLang::PtBr, names }
    }

    /// Manda a mensagem e, como a raiz, roda o sorteio das Chances que ela pedir (aqui mesmo, e não numa thread).
    fn manda(state: &mut State, message: Message) -> Action {
        let action = state.update(message, jogo(GameNames::En), Instant::now());
        if let Some(job) = state.take_odds_job() {
            assert!(state.counting(), "enquanto o sorteio está fora, a aba diz que está contando");
            let _ = state.update(job.run(), jogo(GameNames::En), Instant::now());
            assert!(!state.counting());
        }
        action
    }

    /// Roda a conta do Planejador como a raiz, mas curta: o teste da tela só confere que ela volta e desenha. Com 2 linhas,
    /// como nos testes do `gde-core` (`TEST_THREADS`): o `cargo test` já roda um teste por núcleo.
    fn conta_curta(job: planner::Job) -> Message {
        let sim = SimOpts { min_runs: 20, max_runs: 60, screen_runs: 10, threads: 2, ..SimOpts::default() };
        job.run_with(&sim, &OptOpts { check: sim, ..OptOpts::default() })
    }

    fn bancada(state: &State) -> &Bench {
        state.bench.as_ref().unwrap()
    }

    fn cena(lang: UiLang, names: GameNames) -> Scene<'static> {
        Scene { theme: Theme::default(), dict: Dictionary::new(lang).with_game(names), pace: Pace::POSED, view: GameView { data: dados(), lang, names } }
    }

    /// As cotações do gasto chegam: `chaos` é o preço do Chaos Orb em Divine (0 = resposta vazia, sem rede), com 1
    /// Divine = 200 Exalted.
    fn cotacao(state: &mut State, chaos: f64, quando: Instant) {
        let mut prices = CraftPrices::default();
        if chaos > 0.0 {
            prices.add("Currency", Some(200.0), [("Chaos Orb".to_owned(), chaos)]);
        }
        state.update(Message::Prices(prices), jogo(GameNames::En), quando);
    }

    fn chaos_em_exalted(state: &State) -> Option<f64> {
        state.prices().and_then(|prices| prices.ex_of("Chaos Orb"))
    }

    /// As cotações do gasto (expansão de 02/12/2026): a bancada pede ao abrir; sem rede, pede de novo na próxima
    /// abertura; com preço, o material e o gasto saem em Exalted.
    #[test]
    fn as_cotacoes_do_gasto() {
        let mut state = State::default();
        let agora = Instant::now();
        assert!(state.wants_prices(agora, true), "a primeira abertura pede");
        assert!(!state.wants_prices(agora, true), "não pede duas vezes");
        cotacao(&mut state, 0.0, agora);
        assert!(state.prices().is_none());
        assert!(state.wants_prices(agora, true), "sem rede, a próxima abertura pede de novo");
        cotacao(&mut state, 0.05, agora);
        assert!(!state.wants_prices(agora, true), "com preço, não pede de novo logo");
        let dict = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        assert_eq!(state.price_text("Chaos Orb", 3, dict, jogo(GameNames::Pt)).as_deref(), Some("30 Exaltado"));
        let dict = Dictionary::new(UiLang::En);
        assert_eq!(state.price_text("Chaos Orb", 1, dict, jogo(GameNames::En)).as_deref(), Some("10 Exalted"));
        assert_eq!(state.price_text("Mirror of Kalandra", 1, dict, jogo(GameNames::En)), None);
    }

    /// A moeda do seletor ao lado das subabas troca os valores da Bancada (o Planejador recebe a mesma): o preço de
    /// cada material sai nela, pelas cotações do poe.ninja.
    #[test]
    fn a_moeda_troca_os_valores_da_bancada() {
        let mut state = State::default();
        cotacao(&mut state, 0.05, Instant::now());
        let dict = Dictionary::new(UiLang::En);
        let en = jogo(GameNames::En);
        assert_eq!(state.unit, Unit::Exalted, "o Exalted é o padrão");
        assert_eq!(state.price_text("Chaos Orb", 3, dict, en).as_deref(), Some("30 Exalted"));
        manda(&mut state, Message::Unit(Unit::Divine));
        assert_eq!(state.price_text("Chaos Orb", 3, dict, en).as_deref(), Some("0.15 Divine"));
        manda(&mut state, Message::Unit(Unit::Chaos));
        assert_eq!(state.price_text("Chaos Orb", 3, dict, en).as_deref(), Some("3 Chaos"));
        assert!(state.money(en).missing(dict, en).is_none());
    }

    /// A cotação passa de 30 min: a bancada pede de novo (no pulso, com a aba aberta, ou ao abrir a aba), e a velha
    /// vale até a nova chegar. Sem rede, fica a velha, e o pulso tenta de novo a cada 5 min (pedido do mantenedor,
    /// 08/12/2026).
    #[test]
    fn as_cotacoes_se_renovam_depois_de_30_min() {
        let segundo = Duration::from_secs(1);
        let mut state = State::default();
        let inicio = Instant::now();
        assert!(state.wants_prices(inicio, true));
        cotacao(&mut state, 0.05, inicio);

        let quase = inicio + PRICES_MAX_AGE - segundo;
        assert!(!state.wants_prices(quase, false), "antes de 30 min, o pulso não pede");
        assert!(!state.wants_prices(quase, true), "nem a abertura da aba");

        let vencida = inicio + PRICES_MAX_AGE;
        assert!(state.wants_prices(vencida, false), "com 30 min, o pulso pede");
        assert!(!state.wants_prices(vencida, true), "um pedido por vez");
        assert_eq!(chaos_em_exalted(&state), Some(10.0), "a velha vale até a nova chegar");

        cotacao(&mut state, 0.0, vencida);
        assert_eq!(chaos_em_exalted(&state), Some(10.0), "sem rede, fica a velha");
        assert!(!state.wants_prices(vencida + PRICES_RETRY - segundo, false), "o pulso espera 5 min");
        let de_novo = vencida + PRICES_RETRY;
        assert!(state.wants_prices(de_novo, false), "e tenta de novo");

        cotacao(&mut state, 0.1, de_novo);
        assert_eq!(chaos_em_exalted(&state), Some(20.0), "a nova toma o lugar da velha");
        assert!(!state.wants_prices(de_novo + PRICES_MAX_AGE - segundo, false));
        assert!(state.wants_prices(de_novo + PRICES_MAX_AGE, true), "e o ciclo recomeça");
    }

    #[test]
    fn abre_no_arco_com_as_classes_que_existem() {
        let state = State::default();
        assert_eq!(state.slug, "Bows");
        assert!(state.classes.len() >= 13);
        assert!(state.classes.iter().all(|c| craft::class_data(&c.slug).is_some()));
        assert_eq!(bancada(&state).item.rarity, Rarity::Normal);
        assert_eq!(state.pane, Pane::Chances, "a coluna da direita abre nas Chances, como no desenho aprovado");
    }

    /// A base aparece com o nome oficial do jogo: os dados do Craft trazem "Fanatic Bow" no campo em português.
    #[test]
    fn a_base_usa_o_nome_oficial_em_portugues() {
        let state = State::default();
        let base = &bancada(&state).item.base;
        assert_eq!(base.name, "Fanatic Bow");
        assert_eq!(base_name(jogo(GameNames::Pt), &base.name, &base.pt), "Arco Fanático");
        assert_eq!(base_name(jogo(GameNames::En), &base.name, &base.pt), "Fanatic Bow");
        // Sem o nome no `names-pt.json`, fica o do dado (ou o inglês).
        assert_eq!(base_name(jogo(GameNames::Pt), "Nada Assim", "Nada em pt"), "Nada em pt");
        assert_eq!(base_name(jogo(GameNames::Pt), "Nada Assim", ""), "Nada Assim");
    }

    /// As ligas que o `names-pt.json` não tem saem com o nome oficial que vem nos dados do Craft.
    #[test]
    fn as_ligas_usam_o_nome_dos_dados_quando_o_dicionario_nao_tem() {
        let state = State::default();
        let alloys = &bancada(&state).materials.alloys;
        let protective = alloys.iter().find(|m| m.name == "Protective Alloy").expect("a liga no arco");
        assert_eq!(mat_name(jogo(GameNames::Pt), protective), "Liga Protetora");
        assert_eq!(mat_name(jogo(GameNames::En), protective), "Protective Alloy");
        let sovereign = alloys.iter().find(|m| m.name == "Sovereign Alloy").expect("a Sovereign no arco");
        assert_eq!(mat_name(jogo(GameNames::Pt), sovereign), "Liga Soberana");
    }

    /// O "+" de um tier da pool põe o modificador no item, conta um passo no histórico e o Desfazer o tira.
    #[test]
    fn o_mais_da_pool_poe_o_modificador_e_o_desfazer_tira() {
        let mut state = State::default();
        let (grupos, _) = bancada(&state).pool(None, &[]);
        let linha = grupos.iter().find(|g| !g.on_item).and_then(|g| g.rows.last()).map(|(row, _)| row.clone()).expect("a pool tem linhas");
        manda(&mut state, Message::AddMod(linha.id.clone()));
        assert!(bancada(&state).item.mods.iter().any(|m| m.row.id == linha.id), "{:?}", state.toast);
        assert_eq!(bancada(&state).item.rarity, Rarity::Magic);
        assert!(state.toast.as_ref().is_some_and(|t| t.ok));
        assert_eq!(state.steps(), 1);

        manda(&mut state, Message::AddMod(linha.id.clone()));
        let toast = state.toast.clone().expect("explica a recusa");
        assert!(!toast.ok, "a mesma família não entra duas vezes: {}", toast.text);

        manda(&mut state, Message::Undo);
        assert!(bancada(&state).item.mods.is_empty());
        assert_eq!(bancada(&state).item.rarity, Rarity::Normal);
    }

    #[test]
    fn escolher_aplicar_manter_e_desfazer() {
        let mut state = State::default();
        manda(&mut state, Message::Apply);
        assert!(state.toast.is_none(), "sem material na mão, o clique no item não faz nada");
        manda(&mut state, Message::Pick("transmute".into()));
        assert_eq!(state.selected.as_deref(), Some("transmute"), "a linha escolhe o nível normal");
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.rarity, Rarity::Magic);
        assert!(state.toast.as_ref().is_some_and(|t| t.ok));
        assert!(state.selected.is_none(), "sem \"manter\", o material sai da mão");
        assert!(!state.flash.is_empty(), "o modificador novo acende");

        manda(&mut state, Message::Keep(true));
        manda(&mut state, Message::Pick("transmute".into()));
        manda(&mut state, Message::Apply);
        let toast = state.toast.clone().unwrap();
        assert!(!toast.ok && toast.text.contains("normal"), "erro explicado: {}", toast.text);
        assert_eq!(state.selected.as_deref(), Some("transmute"), "com erro, o material fica na mão");
        manda(&mut state, Message::Pick("augment".into()));
        manda(&mut state, Message::Apply);
        assert_eq!(state.selected.as_deref(), Some("augment"), "com \"manter\", continua na mão");
        assert_eq!(bancada(&state).history.len(), 2);
        manda(&mut state, Message::Undo);
        assert_eq!(bancada(&state).history.len(), 1);
        manda(&mut state, Message::Pick("augment".into()));
        assert!(state.selected.is_none(), "clicar de novo na linha solta");
    }

    /// Esc fecha a revelação e solta o material; Ctrl+Z desfaz. Quem decide se a aba está aberta é a raiz.
    #[test]
    fn as_teclas_da_bancada() {
        let mut state = State::default();
        let view = jogo(GameNames::En);
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        state.key(Key::Escape, view, Instant::now());
        assert!(state.selected.is_none(), "o Esc solta o material");
        assert_eq!(bancada(&state).history.len(), 1);
        state.key(Key::Undo, view, Instant::now());
        assert!(bancada(&state).history.is_empty(), "o Ctrl+Z desfaz");
        assert_eq!(bancada(&state).item.rarity, Rarity::Normal);
    }

    #[test]
    fn o_pressagio_e_gasto_com_a_moeda() {
        let mut state = State::default();
        manda(&mut state, Message::Tab(MatTab::Omens));
        manda(&mut state, Message::Omen("om-sin-alch"));
        assert_eq!(state.omens, ["om-sin-alch"]);
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        assert!(state.omens.is_empty(), "o presságio foi usado");
        let bench = bancada(&state);
        let prefixos = bench.item.mods.iter().filter(|m| m.row.gen == craft::Side::Prefix).count();
        assert_eq!(prefixos, 3, "sinistro: três prefixos");
        assert_eq!(bench.used_count(), 2);
        manda(&mut state, Message::Omen("om-whit"));
        manda(&mut state, Message::Omen("om-whit"));
        assert!(state.omens.is_empty(), "clicar de novo tira");
    }

    /// Vários presságios na mão, como no jogo: Sinistral com Dextral recusa a moeda, o x tira um só, o uso gasta só os
    /// da moeda e o de outra moeda fica esperando.
    #[test]
    fn varios_pressagios_na_mao() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.mods.len(), 2, "{:?}", state.toast);

        manda(&mut state, Message::Tab(MatTab::Omens));
        for id in ["om-gr-exal", "om-sin-exal", "om-dex-exal", "om-whit"] {
            manda(&mut state, Message::Omen(id));
        }
        assert_eq!(state.omens, ["om-gr-exal", "om-sin-exal", "om-dex-exal", "om-whit"], "todos ficam ativos");

        // Sinistral com Dextral: o Exalted é recusado e nada sai da mão.
        let antes = bancada(&state).used_count();
        manda(&mut state, Message::Pick("exalt".into()));
        manda(&mut state, Message::Apply);
        let aviso = state.toast.clone().expect("explica a recusa");
        assert!(!aviso.ok && aviso.text.contains("combinação de omens"), "{}", aviso.text);
        assert_eq!(state.omens.len(), 4);
        assert_eq!(bancada(&state).used_count(), antes);

        // O x tira um só.
        manda(&mut state, Message::ClearOmen("om-sin-exal"));
        assert_eq!(state.omens, ["om-gr-exal", "om-dex-exal", "om-whit"]);

        // Exalted com Greater + Dextral: dois sufixos; os dois saem da mão e o Whittling fica esperando o Chaos.
        // Depois da recusa, o Exalted continua na mão.
        assert_eq!(state.selected.as_deref(), Some("exalt"));
        let sufixos = bancada(&state).item.mods.iter().filter(|m| m.row.gen == craft::Side::Suffix).count();
        manda(&mut state, Message::Apply);
        if sufixos <= 1 {
            assert!(state.toast.as_ref().is_some_and(|t| t.ok), "{:?}", state.toast);
            let bench = bancada(&state);
            assert_eq!(bench.item.mods.iter().filter(|m| m.row.gen == craft::Side::Suffix).count(), sufixos + 2);
            assert_eq!(bench.used_count(), antes + 3, "a moeda e os dois presságios");
            assert_eq!(state.omens, ["om-whit"], "o Whittling continua ativo");
        }

        // Trocar de item solta todos.
        manda(&mut state, Message::Reset);
        assert!(state.omens.is_empty());
    }

    #[test]
    fn profanar_e_revelar_pela_tela() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        // O Abyssal Echoes ativado antes do osso fica esperando a revelação.
        manda(&mut state, Message::Tab(MatTab::Omens));
        manda(&mut state, Message::Omen("om-echoes"));
        let osso = bancada(&state).materials.bones[1].id.clone();
        manda(&mut state, Message::Pick(osso));
        manda(&mut state, Message::Apply);
        assert!(bancada(&state).unrevealed(), "{:?}", state.toast);
        assert_eq!(state.omens, ["om-echoes"], "a profanação não gasta o Abyssal Echoes");
        manda(&mut state, Message::OpenReveal);
        let opcoes = state.revealing.as_ref().unwrap().options.clone();
        assert!(!opcoes.is_empty());
        manda(&mut state, Message::Reroll);
        assert!(state.revealing.as_ref().unwrap().rerolled);
        assert!(state.omens.is_empty(), "Abyssal Echoes foi usado");
        manda(&mut state, Message::Reroll);
        manda(&mut state, Message::RevealPick(0));
        assert!(state.revealing.is_none());
        assert!(!bancada(&state).unrevealed());
        assert!(state.toast.as_ref().is_some_and(|t| t.ok));
    }

    /// A revelação não fica aberta com um material na mão: as opções eram sorteadas para o item de antes, e um
    /// Exalted aplicado por baixo dela podia trazer a família de uma delas (o defeito de 08/12/2026).
    #[test]
    fn pegar_material_ou_mudar_o_nivel_fecha_a_revelacao() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        let osso = bancada(&state).materials.bones[1].id.clone();
        manda(&mut state, Message::Pick(osso));
        manda(&mut state, Message::Apply);
        assert!(bancada(&state).unrevealed(), "{:?}", state.toast);

        manda(&mut state, Message::OpenReveal);
        assert!(state.revealing.is_some());
        manda(&mut state, Message::Pick("exalt".into()));
        assert!(state.revealing.is_none(), "pegar a moeda fecha a revelação");
        manda(&mut state, Message::Cancel);

        manda(&mut state, Message::OpenReveal);
        manda(&mut state, Message::Pick("exalt:greater".into()));
        assert!(state.revealing.is_none(), "pelo chip do nível também");
        manda(&mut state, Message::Cancel);

        manda(&mut state, Message::OpenReveal);
        manda(&mut state, Message::Ilvl("60".into()));
        assert!(state.revealing.is_none(), "o nível do item muda as opções");
    }

    #[test]
    fn trocar_de_classe_de_base_nivel_e_soquete() {
        let mut state = State::default();
        manda(&mut state, Message::Tab(MatTab::Sockets));
        manda(&mut state, Message::Class("Rings".into()));
        assert_eq!(state.slug, "Rings");
        assert_eq!(state.tab, MatTab::Currencies, "anel não tem a aba de soquetes");
        manda(&mut state, Message::Class("Nada".into()));
        assert_eq!(state.slug, "Rings", "classe que não existe não troca");
        let base = bancada(&state).bases()[2].name.clone();
        manda(&mut state, Message::Base(base.clone()));
        assert_eq!(bancada(&state).item.base.name, base);
        manda(&mut state, Message::Ilvl("7x5".into()));
        assert_eq!(state.ilvl_text, "75");
        assert_eq!(bancada(&state).item.ilvl, 75);
        manda(&mut state, Message::Class("Bows".into()));
        assert_eq!(bancada(&state).item.ilvl, 75, "o nível passa para a classe nova");
        manda(&mut state, Message::Sockets(1));
        assert_eq!(bancada(&state).item.sockets, 1);
        let runa = bancada(&state).materials.sockets[0].id.clone();
        manda(&mut state, Message::Pick(runa));
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.socketed.len(), 1);
        manda(&mut state, Message::Unsocket(0));
        assert!(bancada(&state).item.socketed.is_empty());
    }

    /// O jewel na tela (02/01/2027): uma classe só no seletor e os oito na lista de bases, a aba e a lista que ele não tem saem, a emoção entra pela
    /// bancada, e a de lado sorteado mostra as duas linhas que pode dar.
    #[test]
    fn o_jewel_na_bancada() {
        let mut state = State::default();
        manda(&mut state, Message::Tab(MatTab::Essences));
        manda(&mut state, Message::Origin(Origin::Essence));
        manda(&mut state, Message::Class("Ruby".into()));
        assert_eq!((state.tab, state.origin), (MatTab::Currencies, Origin::Base), "o jewel não tem essências");
        for (names, classe, rubi, antigo) in
            [(GameNames::Pt, "Joias", "Rubi", "Rubi Perdido no Tempo"), (GameNames::En, "Jewels", "Ruby", "Time-Lost Ruby")]
        {
            let das_classes = class_choices(jogo(names), &state.classes, "Ruby");
            let joias: Vec<&Choice> = das_classes.iter().filter(|c| c.label == classe).collect();
            assert_eq!(joias.iter().map(|c| c.value.as_str()).collect::<Vec<_>>(), ["Ruby"], "uma entrada só");
            assert!(class_choices(jogo(names), &state.classes, "Time-Lost_Ruby").iter().any(|c| c.value == "Time-Lost_Ruby"));
            assert!(class_choices(jogo(names), &state.classes, "Bows").iter().any(|c| c.value == "Ruby"), "do arco, o primeiro");
            let bases = jewel_choices(jogo(names), &state.classes);
            let nome = |slug: &str| bases.iter().find(|b| b.value == slug).map(|b| b.label.as_str());
            assert_eq!((bases.len(), nome("Ruby"), nome("Time-Lost_Ruby")), (8, Some(rubi), Some(antigo)));
        }

        for material in ["alchemy", "emotion:Potent Liquid Contempt", "exalt"] {
            manda(&mut state, Message::Pick(material.into()));
            manda(&mut state, Message::Apply);
            assert!(state.toast.as_ref().is_some_and(|t| t.ok), "{material}: {:?}", state.toast);
        }
        assert_eq!(bancada(&state).item.mods.len(), 5, "a Contempt abriu a quinta vaga");
        manda(&mut state, Message::Tab(MatTab::Emotions));
        manda(&mut state, Message::Origin(Origin::Emotion));
        for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En)] {
            let view = GameView { data: dados(), lang, names };
            let dict = Dictionary::new(lang).with_game(names);
            let contempt = bancada(&state).materials.find("emotion:Potent Liquid Contempt").expect("a emoção");
            let (_, dois) = materials::desc(dict, view, contempt);
            let dois = dois.expect("as duas linhas");
            let (prefixo, sufixo) =
                if names == GameNames::Pt { ("prefixo", "sufixo") } else { ("Prefix Modifier", "Suffix Modifier") };
            assert!(dois.contains(prefixo) && dois.contains(sufixo), "{dois}");
            for pane in Pane::ALL {
                state.pane = pane;
                let _ = state.view(cena(lang, names));
            }
        }
        manda(&mut state, Message::Class("Bows".into()));
        assert_eq!((state.tab, state.origin), (MatTab::Currencies, Origin::Base), "e o arco não tem emoções");
    }

    #[test]
    fn copiar_o_aviso_some_sozinho_e_a_pool_abre() {
        let mut state = State::default();
        let Action::Copy(texto) = manda(&mut state, Message::Copy) else { panic!("copia") };
        assert!(texto.starts_with("Item Class: Bows"));
        let agora = Instant::now();
        state.copied(true, Dictionary::new(UiLang::PtBr), agora);
        assert!(state.toast.is_some());
        state.tick(agora + TOAST_OK + Duration::from_millis(1));
        assert!(state.toast.is_none());
        manda(&mut state, Message::Toggle("x|1".into()));
        assert!(state.open.contains("x|1"));
        manda(&mut state, Message::Toggle("x|1".into()));
        assert!(state.open.is_empty());
        manda(&mut state, Message::Reset);
        assert_eq!(bancada(&state).used_count(), 0);
    }

    /// As 55 classes aparecem com o nome oficial no idioma do jogo, abrem, aceitam uma moeda e desenham.
    #[test]
    fn todas_as_classes_abrem_aplicam_e_desenham() {
        let mut state = State::default();
        assert_eq!(state.classes.len(), craft::class_slugs().len(), "todo arquivo embutido está no índice");
        assert!(state.classes.len() >= 55, "{}", state.classes.len());
        for names in [GameNames::En, GameNames::Pt] {
            let view = jogo(names);
            let escolhas = class_choices(view, &state.classes, "Bows");
            let rotulos: HashSet<&str> = escolhas.iter().map(|c| c.label.as_str()).collect();
            assert_eq!(rotulos.len(), escolhas.len(), "um nome para cada classe: {rotulos:?}");
            assert_eq!(escolhas.len() + 7, state.classes.len(), "os oito jewels são uma entrada só");
        }
        let slugs: Vec<String> = state.classes.iter().map(|c| c.slug.clone()).collect();
        for slug in slugs {
            manda(&mut state, Message::Class(slug.clone()));
            assert_eq!(state.slug, slug);
            manda(&mut state, Message::Pick("transmute".into()));
            manda(&mut state, Message::Apply);
            assert_eq!(bancada(&state).item.rarity, Rarity::Magic, "{slug}: {:?}", state.toast);
            for tab in bancada(&state).materials.tabs() {
                state.tab = tab;
                let _ = state.view(cena(UiLang::PtBr, GameNames::Pt));
            }
        }
    }

    #[test]
    fn as_chances_acompanham_o_material_e_os_alvos() {
        let mut state = State::default();
        assert!(state.odds.is_none(), "sem material, sem conta");
        manda(&mut state, Message::Pick("transmute".into()));
        let (odds, cada) = state.odds.clone().unwrap();
        assert!(odds.exact);
        assert_eq!(cada, 0.0, "sem alvo");
        let fam = odds.families[0].key.clone();
        manda(&mut state, Message::Target(fam.clone()));
        let (_, cada) = state.odds.clone().unwrap();
        assert!((cada - odds.families[0].chance).abs() < 1e-9);
        manda(&mut state, Message::Pick("divine".into()));
        assert!(state.odds.is_none(), "Divine não sorteia");
        manda(&mut state, Message::Pick("alchemy".into()));
        let (sorteio, cada) = state.odds.clone().unwrap();
        assert!(!sorteio.exact, "a Alquimia é estimativa");
        assert!(cada > 0.0, "o alvo marcado continua valendo");
        manda(&mut state, Message::Target(fam.clone()));
        assert!(state.targets.is_empty(), "a estrela de novo desmarca");
        manda(&mut state, Message::Target(fam));
        manda(&mut state, Message::ClearTargets);
        assert!(state.targets.is_empty());
        manda(&mut state, Message::Class("Rings".into()));
        assert!(state.odds.is_none() && state.targets.is_empty(), "outra classe, outra conta");
    }

    /// A pool só é feita com a aba Pool à vista, e acompanha o material, os presságios e o item.
    #[test]
    fn a_pool_guardada_acompanha_a_escolha() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("transmute".into()));
        assert!(state.pool.is_none(), "com a aba Chances à vista, nada");
        manda(&mut state, Message::Pane(Pane::Pool));
        let mesma = |state: &State| {
            let mat = state.selected_material();
            let feita = bancada(state).pool(mat.as_ref(), &state.omens());
            state.pool_now().map(|(groups, total)| (groups.to_vec(), total)) == Some(feita)
        };
        assert!(mesma(&state));
        manda(&mut state, Message::Apply);
        assert!(mesma(&state), "o item mudou");
        manda(&mut state, Message::Pick("exalt".into()));
        assert!(mesma(&state), "outro material");
        manda(&mut state, Message::Pick("exalt".into()));
        assert!(state.selected.is_none() && mesma(&state), "sem material");
        let _ = state.view(cena(UiLang::PtBr, GameNames::Pt));
    }

    /// A Alquimia sorteia fora da interface: marcar outro alvo só reconta o sorteio guardado, o sorteio que volta
    /// depois de o jogador trocar de material não vira as chances, e sem a thread a conta é feita aqui.
    #[test]
    fn o_sorteio_da_alquimia_sai_da_interface() {
        let view = jogo(GameNames::En);
        let agora = Instant::now();
        let mut state = State::default();
        let _ = state.update(Message::Pick("alchemy".into()), view, agora);
        let job = state.take_odds_job().expect("a Alquimia sorteia fora");
        assert!(state.counting() && state.odds.is_none());
        let _ = state.view(cena(UiLang::PtBr, GameNames::Pt));
        // Troca para a Transmutation antes de o sorteio voltar: a conta fechada vale na hora; o sorteio só fica guardado.
        let _ = state.update(Message::Pick("transmute".into()), view, agora);
        assert!(state.take_odds_job().is_none() && !state.counting());
        let transmute = state.odds.clone().expect("conta fechada");
        let _ = state.update(job.run(), view, agora);
        assert_eq!(state.odds, Some(transmute), "o sorteio velho não muda as chances");
        // De volta à Alquimia: vale o sorteio guardado, sem sortear de novo.
        let _ = state.update(Message::Pick("alchemy".into()), view, agora);
        assert!(state.take_odds_job().is_none(), "o sorteio guardado serve");
        let alchemy = bancada(&state).materials.find("alchemy").cloned().unwrap();
        assert_eq!(state.odds, bancada(&state).odds(&alchemy, &[], &state.targets));
        let alvo = state.odds.as_ref().unwrap().0.families[0].key.clone();
        let _ = state.update(Message::Target(alvo), view, agora);
        assert!(state.take_odds_job().is_none(), "outro alvo só reconta");
        let (_, acerto) = state.odds.clone().unwrap();
        assert!(acerto > 0.0);
        assert_eq!(state.odds, bancada(&state).odds(&alchemy, &[], &state.targets));
        // Sem a thread, a conta é feita aqui.
        let mut sem_thread = State::default();
        let _ = sem_thread.update(Message::Pick("alchemy".into()), view, agora);
        let job = sem_thread.take_odds_job().expect("a Alquimia sorteia fora");
        let _ = sem_thread.update(job.lost(), view, agora);
        assert!(!sem_thread.counting());
        assert_eq!(sem_thread.odds, bancada(&sem_thread).odds(&alchemy, &[], &HashSet::new()));
    }

    /// Desfazer um Fracturing não muda os uids, mas muda o que o Chaos pode tirar: as chances são refeitas. Até
    /// 08/12/2026 ficavam as do item fraturado.
    #[test]
    fn desfazer_o_fracturing_refaz_as_chances() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("fracture".into()));
        manda(&mut state, Message::Apply);
        assert!(bancada(&state).item.mods.iter().any(|m| m.fractured), "{:?}", state.toast);
        manda(&mut state, Message::Pick("chaos".into()));
        let fraturado = state.odds.clone().expect("o Chaos serve");
        manda(&mut state, Message::Undo);
        let chaos = bancada(&state).materials.find("chaos").cloned().unwrap();
        let agora = bancada(&state).odds(&chaos, &[], &state.targets);
        assert_ne!(Some(fraturado), agora, "o item mudou, a conta também");
        assert_eq!(state.odds, agora, "as chances são as do item de agora");
    }

    /// Todas as abas de material, as três da direita e as de origem desenham, nos dois idiomas, com o jogo nos dois
    /// idiomas, com e sem material na mão, com a revelação aberta e com o gasto cotado.
    #[test]
    fn o_planejador_do_colar_a_bancada() {
        let view = jogo(GameNames::En);
        // A semente fixa: com a do relógio, uns 0,6% dos sorteios davam os dois prefixos "% de dano físico" e "precisão",
        // que o texto colado lê como o híbrido das duas linhas; o tipo "que falta" escolhido abaixo era esse híbrido, o
        // Planejador dizia "já está pronto" e a conta não saía (falhou assim no Windows do GitHub, na tag v0.9.14).
        let mut state = State { rng: Rng::new(1), ..State::default() };
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        let texto = bancada(&state).copy_text();
        let passos = state.steps();

        // O Ctrl+V pede a leitura para a subaba aberta; no Planejador, o Ctrl+Z não mexe na bancada escondida.
        assert!(matches!(state.key(Key::Paste, view, Instant::now()), Action::Paste(Sub::Bench)));
        manda(&mut state, Message::Sub(Sub::Planner));
        assert_eq!(state.sub(), Sub::Planner);
        assert!(matches!(state.key(Key::Paste, view, Instant::now()), Action::Paste(Sub::Planner)));
        assert!(matches!(state.key(Key::Undo, view, Instant::now()), Action::None));
        assert_eq!(state.steps(), passos);
        assert!(matches!(manda(&mut state, Message::Plan(planner::Message::Paste)), Action::Paste(Sub::Planner)));

        // O item colado, um alvo que ele tem e um que falta, e a primeira conta.
        manda(&mut state, Message::Pasted(Sub::Planner, Some(texto)));
        assert_eq!(state.steps(), passos, "o que se cola no Planejador não mexe na bancada");
        manda(&mut state, Message::Plan(planner::Message::ToggleMod(0)));
        let kind = {
            let item = &bancada(&state).item;
            let livre = |side: craft::Side| item.mods.iter().filter(|m| m.row.gen == side).count() < 3;
            gde_core::craft::plan::target_options(&bancada(&state).data, item.ilvl)
                .into_iter()
                .find(|o| o.currency && livre(o.side) && item.mods.iter().all(|m| m.row.fam != o.fam))
                .map(|o| o.kind)
                .expect("um tipo que falta")
        };
        manda(&mut state, Message::Plan(planner::Message::Add(kind)));
        let Action::Work(job) = manda(&mut state, Message::Plan(planner::Message::Calc)) else { panic!("a primeira conta") };
        // A conta roda (aqui, na mesma thread) e volta como mensagem; depois, Cancelar solta o resto.
        manda(&mut state, conta_curta(job));
        manda(&mut state, Message::Plan(planner::Message::Cancel));
        for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En), (UiLang::PtBr, GameNames::En)] {
            for pane in [planner::View::Guided, planner::View::Recipes, planner::View::Best] {
                manda(&mut state, Message::Plan(planner::Message::View(pane)));
                let _ = state.view(cena(lang, names));
            }
            // O plano guiado: o plano que arrisca e os passos anteriores, a que o jogador pode voltar.
            manda(&mut state, Message::Plan(planner::Message::View(planner::View::Guided)));
            manda(&mut state, Message::Plan(planner::Message::Risk(true)));
            let _ = state.view(cena(lang, names));
            manda(&mut state, Message::Plan(planner::Message::Risk(false)));
            for stage in [planner::Stage::Targets, planner::Stage::Paste, planner::Stage::Plan] {
                manda(&mut state, Message::Plan(planner::Message::Stage(stage)));
                let _ = state.view(cena(lang, names));
            }
        }

        // "Abrir na bancada": o craft de exemplo vai para a bancada, e a subaba volta para ela.
        let key = state.planner.first_recipe_key().expect("uma receita calculada");
        manda(&mut state, Message::Plan(planner::Message::Open(key.clone())));
        let _ = state.view(cena(UiLang::PtBr, GameNames::Pt));
        let Action::Work(job) = manda(&mut state, Message::Plan(planner::Message::Example(key))) else { panic!("o exemplo") };
        manda(&mut state, conta_curta(job));
        assert_eq!(state.sub(), Sub::Bench);
        assert_eq!(state.targets.len(), 2, "os alvos da conta viram os alvos das Chances");
    }

    /// O Colar da Bancada: o item do jogo toma o lugar do que estava nela, com a classe, a base e o nível dele na faixa
    /// de cima; a moeda funciona em cima dele, e o Reiniciar volta a ele.
    #[test]
    fn o_colar_da_bancada_poe_o_item_do_jogo() {
        let mut state = State { rng: Rng::new(1), ..State::default() };
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Target("Dexterity".into()));
        assert!(matches!(manda(&mut state, Message::Paste), Action::Paste(Sub::Bench)), "o botão pede a leitura");

        manda(&mut state, Message::Pasted(Sub::Bench, Some(COLADO.into())));
        assert_eq!((state.slug.as_str(), state.ilvl_text.as_str()), ("Bows", "82"));
        assert_eq!(bancada(&state).base, "Heavy Bow");
        assert_eq!(bancada(&state).item.mods.len(), 3);
        assert_eq!(state.steps(), 0, "o histórico do item de antes saiu");
        assert!(state.targets.contains("Dexterity"), "na mesma classe, os alvos continuam");
        let toast = state.toast.clone().expect("diz o que entrou");
        assert!(toast.ok && toast.text.contains("Linhas não reconhecidas: 1"), "{}", toast.text);
        assert!(!toast.text.contains("Ctrl+Alt+C"), "o texto avançado já traz os tiers: {}", toast.text);

        let colado = bancada(&state).item.clone();
        manda(&mut state, Message::Pick("annul".into()));
        manda(&mut state, Message::Apply);
        assert_eq!(bancada(&state).item.mods.len(), 2, "{:?}", state.toast);
        manda(&mut state, Message::Reset);
        assert_eq!(bancada(&state).item, colado);

        // Outra classe: os alvos do arco saem. O texto básico com modificador lembra do Ctrl+Alt+C.
        let anel = "Item Class: Rings\nRarity: Magic\nRuby Ring of the Mongoose\n--------\nItem Level: 60\n--------\n+7 to Dexterity";
        manda(&mut state, Message::Pasted(Sub::Bench, Some(anel.into())));
        assert_eq!((state.slug.as_str(), state.ilvl_text.as_str()), ("Rings", "60"));
        assert!(state.targets.is_empty());
        assert!(state.toast.as_ref().is_some_and(|t| t.ok && t.text.contains("Ctrl+Alt+C")), "{:?}", state.toast);
        // O aviso da faixa corta em 120 letras: o pior caso cabe nos dois idiomas.
        for lang in [UiLang::PtBr, UiLang::En] {
            let dict = Dictionary::new(lang);
            let pior = [
                dict.t("craft.pasted"),
                dict.t("craft.pasted.corrupted"),
                dict.tp("craft.pasted.unknown", &[("n", "6")]),
            ];
            assert!(pior.join(" · ").chars().count() <= 120, "{pior:?}");
        }
    }

    /// O que não serve só dá o aviso: a bancada, o histórico e o material na mão ficam como estavam.
    #[test]
    fn o_colar_da_bancada_recusa_sem_mexer_em_nada() {
        let mut state = State::default();
        manda(&mut state, Message::Pick("alchemy".into()));
        manda(&mut state, Message::Apply);
        manda(&mut state, Message::Pick("exalt".into()));
        let antes = bancada(&state).clone();
        let unico = "Item Class: Bows\nRarity: Unique\nDeath's Harp\nHeavy Bow\n--------\nItem Level: 82";
        let garra = "Item Class: Claws\nRarity: Rare\nX\nY Claw\n--------\nItem Level: 82";
        for (texto, aviso) in [
            (None, "vazia"),
            (Some("  \n"), "vazia"),
            (Some("qualquer coisa"), "não é de um item"),
            (Some(unico), "não tem craft"),
            (Some(garra), "Claws"),
        ] {
            manda(&mut state, Message::Pasted(Sub::Bench, texto.map(str::to_owned)));
            let toast = state.toast.clone().expect("explica a recusa");
            assert!(!toast.ok && toast.text.contains(aviso), "{}", toast.text);
            assert_eq!(*bancada(&state), antes);
            assert_eq!(state.selected.as_deref(), Some("exalt"));
        }
    }

    /// O item colado desenha nos dois idiomas: com a linha desconhecida, o corrompido e o espelhado.
    #[test]
    fn o_item_colado_desenha_na_bancada() {
        for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En), (UiLang::PtBr, GameNames::En)] {
            for fim in ["", "\n--------\nCorrupted", "\n--------\nMirrored"] {
                let mut state = State::default();
                manda(&mut state, Message::Pasted(Sub::Bench, Some(format!("{COLADO}{fim}"))));
                assert_eq!(bancada(&state).item.corrupted, !fim.is_empty());
                assert_eq!(bancada(&state).mirrored, fim.ends_with("Mirrored"));
                for pane in Pane::ALL {
                    manda(&mut state, Message::Pane(pane));
                    let _ = state.view(cena(lang, names));
                }
            }
        }
    }

    #[test]
    fn tudo_desenha_sem_cair() {
        for (lang, names) in [(UiLang::PtBr, GameNames::Pt), (UiLang::En, GameNames::En), (UiLang::PtBr, GameNames::En)] {
            let view = GameView { data: dados(), lang, names };
            let mut state = State::default();
            let _ = state.view(cena(lang, names));
            state.update(Message::Pick("alchemy".into()), view, Instant::now());
            state.update(Message::Apply, view, Instant::now());
            let mut prices = CraftPrices::default();
            prices.add("Currency", Some(200.0), [("Orb of Alchemy".to_owned(), 0.5)]);
            state.update(Message::Prices(prices), view, Instant::now());
            for tab in bancada(&state).materials.tabs() {
                for pane in Pane::ALL {
                    for origin in [Origin::Base, Origin::Desecrated, Origin::Essence, Origin::Emotion, Origin::Alloy, Origin::Other] {
                        state.tab = tab;
                        state.pane = pane;
                        state.origin = origin;
                        state.open.insert("Life|1".into());
                        let _ = state.view(cena(lang, names));
                    }
                }
            }
            state.update(Message::Pick("exalt".into()), view, Instant::now());
            state.update(Message::Target("IncreasedLife".into()), view, Instant::now());
            state.pane = Pane::Chances;
            let _ = state.view(cena(lang, names));
            let osso = bancada(&state).materials.bones[1].id.clone();
            state.update(Message::Pick(osso), view, Instant::now());
            state.update(Message::Apply, view, Instant::now());
            state.update(Message::OpenReveal, view, Instant::now());
            assert!(state.revealing.is_some());
            let _ = state.view(cena(lang, names));
            // A pesquisa de materiais: com achados em vários tipos, num tipo só e sem nada.
            for busca in ["exalted", "perfect", "zzz"] {
                state.update(Message::Search(busca.into()), view, Instant::now());
                let _ = state.view(cena(lang, names));
            }
        }
    }

    /// A pesquisa de materiais (11/12/2026) olha todos os tipos e níveis de uma vez: "exalted" acha a moeda (uma linha
    /// só, no nível normal) e os presságios dela, que só a dizem no efeito; com duas palavras, as duas precisam
    /// aparecer, e a linha mostra o nível achado; maiúscula, acento e espaço sobrando não contam. Pegar um achado não
    /// troca o tipo aberto, e clicar num tipo sai da pesquisa.
    #[test]
    fn a_pesquisa_de_materiais_olha_todos_os_tipos() {
        let mut state = State::default();
        let Scene { dict, view, .. } = cena(UiLang::PtBr, GameNames::En);
        let acha = |state: &State, texto: &str| materials::search(bancada(state), dict, view, &materials::words(texto));

        let achados = acha(&state, "exalted");
        let tipos: Vec<MatTab> = achados.iter().map(|achado| achado.tab).collect();
        assert_eq!(tipos, [MatTab::Currencies, MatTab::Omens]);
        let (grupo, mostrado) = &achados[0].groups[0];
        assert_eq!((achados[0].groups.len(), grupo.list.len()), (1, 3), "os três níveis do Exalted são uma linha só");
        assert_eq!(mostrado.id, "exalt", "a linha mostra o nível normal");
        let pressagios: Vec<&str> = achados[1].omens.iter().map(|omen| omen.id).collect();
        assert_eq!(pressagios, ["om-sin-exal", "om-dex-exal", "om-gr-exal", "om-homo"], "o presságio só diz a moeda no efeito");

        let achados = acha(&state, "  PERFECT   haste ");
        assert_eq!(achados.len(), 1);
        assert_eq!(achados[0].tab, MatTab::Essences);
        assert_eq!(achados[0].groups[0].1.name, "Perfect Essence of Haste", "a linha mostra o nível achado");

        let achados = acha(&state, "essencias");
        assert_eq!((achados.len(), achados[0].tab), (1, MatTab::Essences), "o nome do tipo conta, sem o acento");
        assert_eq!(achados[0].groups.len(), bancada(&state).materials.groups(MatTab::Essences).len());
        // O nome do tipo é o que a trilha mostra: com o jogo em inglês, "Omens" e não "Presságios".
        let achados = acha(&state, "omens");
        assert_eq!((achados.len(), achados[0].tab), (1, MatTab::Omens));
        assert_eq!(achados[0].omens.len(), craft::OMENS.len());
        assert!(acha(&state, "pressagios").is_empty());
        assert!(acha(&state, "zzz").is_empty());
        assert!(materials::words("   ").is_empty(), "só espaços não é pesquisa");

        manda(&mut state, Message::Tab(MatTab::Essences));
        manda(&mut state, Message::Search("exalted".into()));
        assert!(state.searching_materials());
        manda(&mut state, Message::Pick("exalt:perfect".into()));
        assert_eq!(state.selected.as_deref(), Some("exalt:perfect"));
        assert_eq!(state.tab, MatTab::Essences, "pegar um achado de outro tipo não troca o tipo aberto");
        let achados = acha(&state, "exalted");
        assert_eq!(achados[0].groups[0].1.id, "exalt", "o que a linha mostra na mão é com a tela; a pesquisa não muda");
        manda(&mut state, Message::Tab(MatTab::Omens));
        assert!(!state.searching_materials(), "clicar num tipo sai da pesquisa");
        assert_eq!(state.tab, MatTab::Omens);
        assert_eq!(state.selected.as_deref(), Some("exalt:perfect"), "e o material continua na mão");

        manda(&mut state, Message::Search("fogo".into()));
        manda(&mut state, Message::Sub(Sub::Planner));
        assert!(!state.searching_materials(), "no Planejador a pesquisa não está à vista");
    }

    /// A linha do material diz o que ele faz sem clique (11/12/2026): a frase curta, o nível mínimo no Greater e no
    /// Perfect, o modificador da essência à parte, e o presságio com a moeda em que age.
    #[test]
    fn as_linhas_dizem_o_que_o_material_faz() {
        let Scene { dict, view, .. } = cena(UiLang::PtBr, GameNames::En);
        let moeda = |id: &str| materials::desc(dict, view, craft::currency(id).unwrap());
        assert_eq!(moeda("exalt"), ("Põe mais 1 modificador num raro que ainda tenha vaga.".to_owned(), None));
        let (frase, fixo) = moeda("exalt:greater");
        assert_eq!(frase, "Põe mais 1 modificador num raro que ainda tenha vaga. Só rola modificadores de nível 35 ou mais.");
        assert!(fixo.is_none());

        let state = State::default();
        let essencias = &bancada(&state).materials.essences;
        let perfeita = essencias.iter().find(|m| m.tier == craft::MatTier::Perfect).unwrap();
        let comum = essencias.iter().find(|m| m.tier == craft::MatTier::Normal).unwrap();
        for (essencia, frase) in [(comum, "Mágico vira raro, com este modificador:"), (perfeita, "Num raro, troca 1 modificador ao acaso por este:")] {
            let (dita, fixo) = materials::desc(dict, view, essencia);
            assert_eq!(dita, frase, "{}", essencia.name);
            assert!(fixo.is_some_and(|texto| !texto.is_empty()), "o modificador vai à parte: {}", essencia.name);
        }

        let efeito = |id: &str| materials::omen_effect(dict, view, craft::omen(id).unwrap());
        assert_eq!(efeito("om-sin-exal"), "Exalted Orb: só prefixos");
        assert_eq!(efeito("om-whit"), "Chaos Orb: remove o modificador de menor nível");
        assert_eq!(efeito("om-dex-necro"), "Profanar: só sufixos");
        assert_eq!(efeito("om-sin-crys"), "Essência que troca um modificador: só prefixos");
        assert_eq!(efeito("om-echoes"), "rerrola as opções da próxima revelação", "o da revelação já diz onde age");
        // Com o jogo em português, a moeda vem com o nome oficial.
        let pt = cena(UiLang::PtBr, GameNames::Pt);
        let em_pt = materials::omen_effect(pt.dict, pt.view, craft::omen("om-sin-exal").unwrap());
        assert!(em_pt.ends_with(": só prefixos") && em_pt != efeito("om-sin-exal"), "{em_pt}");
    }

    /// O Bloodvial pede a escolha do sufixo: com dois, o clique no item só avisa, e o clique no sufixo troca aquele; com
    /// um só, o clique no item já vale por ele.
    #[test]
    fn o_bloodvial_troca_o_sufixo_clicado() {
        let mut state = State::default();
        manda(&mut state, Message::Class("Rings".into()));
        assert!(bancada(&state).materials.tabs().contains(&MatTab::Bloodmarks));
        let sufixos: Vec<String> = {
            let mut familias = HashSet::new();
            let pool = &bancada(&state).data.mods;
            pool.iter()
                .filter(|linha| linha.gen == craft::Side::Suffix && linha.w > 0.0 && linha.lvl <= 82 && familias.insert(linha.fam.clone()))
                .take(2)
                .map(|linha| linha.id.clone())
                .collect()
        };
        for id in &sufixos {
            manda(&mut state, Message::AddMod(id.clone()));
        }
        let uids: Vec<u64> = bancada(&state).item.mods.iter().map(|m| m.uid).collect();
        assert_eq!(uids.len(), 2, "{:?}", state.toast);

        manda(&mut state, Message::Pick("bloodvial:rithva".into()));
        manda(&mut state, Message::Apply);
        assert!(state.toast.as_ref().is_some_and(|t| !t.ok && t.text == "Clique no sufixo que vai sair"), "{:?}", state.toast);
        assert_eq!(bancada(&state).item.mods.iter().map(|m| m.uid).collect::<Vec<_>>(), uids, "nada foi gasto");
        assert_eq!(state.selected.as_deref(), Some("bloodvial:rithva"), "o material continua na mão");
        assert_eq!(state.steps(), 2);

        manda(&mut state, Message::ApplyOn(uids[1]));
        let item = &bancada(&state).item;
        assert_eq!(item.mods[0].uid, uids[0], "o outro sufixo fica");
        assert!(item.mods[1].fractured && item.mods[1].src == craft::ModSource::Bloodforged);
        assert!(state.flash.contains(&item.mods[1].uid), "o Bloodmark acende");
        let toast = state.toast.clone().expect("diz o que trocou");
        assert!(toast.ok && toast.text.starts_with("Bloodvial of Rithva") && toast.text.contains("Removido") && toast.text.contains("Adicionado"), "{}", toast.text);
        assert!(state.selected.is_none());
        assert_eq!(state.steps(), 3);

        // O item já tem um fraturado: o Bloodvial não serve de novo, e o aviso diz por quê.
        manda(&mut state, Message::Pick("bloodvial:rithva".into()));
        manda(&mut state, Message::Apply);
        assert!(state.toast.as_ref().is_some_and(|t| !t.ok && t.text.contains("fraturado")), "{:?}", state.toast);

        // Com um sufixo só, o clique no item troca esse.
        manda(&mut state, Message::Undo);
        manda(&mut state, Message::Undo);
        assert_eq!(bancada(&state).item.mods.len(), 1);
        assert_eq!(state.selected.as_deref(), Some("bloodvial:rithva"));
        manda(&mut state, Message::Apply);
        let item = &bancada(&state).item;
        assert!(item.mods.len() == 1 && item.mods[0].fractured && item.mods[0].uid != uids[0], "{:?}", state.toast);
    }

    /// Por enquanto (decisão de 14/12/2026), o Bloodvial, o Bloodmark e os modificadores dele aparecem em inglês também
    /// com o jogo em português: o PoE2DB ainda não traz esses modificadores traduzidos.
    #[test]
    fn os_bloodmarks_ficam_em_ingles_com_o_jogo_em_portugues() {
        let mut state = State::default();
        manda(&mut state, Message::Class("Belts".into()));
        let vial = bancada(&state).materials.find("bloodvial:sevira").cloned().expect("o cinto tem o Bloodvial of Sevira");
        for nomes in [GameNames::Pt, GameNames::En] {
            let Scene { dict, view, .. } = cena(UiLang::PtBr, nomes);
            assert_eq!(mat_name(view, &vial), "Bloodvial of Sevira");
            assert_eq!(dict.t(MatTab::Bloodmarks.label_key()), "Bloodmarks");
            assert_eq!(dict.t("craft.badge.bloodforged"), "Bloodforged");
            let (frase, fixo) = materials::desc(dict, view, &vial);
            assert_eq!(
                frase,
                "Troca um sufixo à sua escolha por um modificador de Bloodmark, que já entra fraturado. O item precisa de nível 65 ou mais e não pode ter outro modificador fraturado."
            );
            assert!(fixo.is_none());
        }
        let ingles = cena(UiLang::En, GameNames::En);
        let (frase, _) = materials::desc(ingles.dict, ingles.view, &vial);
        assert!(frase.starts_with("Swaps a suffix of your choice for a Bloodmark modifier") && frase.contains("level 65"), "{frase}");
        // O texto do modificador: sem português nos dados, sai o inglês.
        for linha in craft::bloodmark_rows(&bancada(&state).data, "sevira") {
            assert_eq!(craft_bench::row_text(linha, ModLang::Pt), craft_bench::row_text(linha, ModLang::En));
            assert!(!craft_bench::row_text(linha, ModLang::Pt).is_empty());
        }
        // A pesquisa de materiais acha o Bloodvial pelo nome e pelo tipo.
        let Scene { dict, view, .. } = cena(UiLang::PtBr, GameNames::Pt);
        for busca in ["sevira", "bloodmark", "bloodvial"] {
            let achados = materials::search(bancada(&state), dict, view, &materials::words(busca));
            assert!(achados.iter().any(|achado| achado.tab == MatTab::Bloodmarks && achado.groups.len() == 1), "{busca}");
        }
    }

    /// A moeda de Forgemark pede a escolha do modificador, dos dois lados; a marca fica no cartão até o Reforjar, que a
    /// troca por um fraturado. Enquanto ela espera, as outras moedas recusam, e o aviso diz por quê.
    #[test]
    fn a_forgemark_marca_o_clicado_e_o_reforjar_resolve() {
        let mut state = State::default();
        manda(&mut state, Message::Class("Bows".into()));
        assert!(bancada(&state).materials.tabs().contains(&MatTab::Forgemarks));
        let linhas: Vec<String> = {
            let mut familias = HashSet::new();
            let pool = &bancada(&state).data.mods;
            [craft::Side::Prefix, craft::Side::Suffix]
                .into_iter()
                .filter_map(|lado| {
                    pool.iter()
                        .find(|l| l.gen == lado && l.w > 0.0 && l.lvl <= 82 && familias.insert(l.fam.clone()))
                        .map(|l| l.id.clone())
                })
                .collect()
        };
        for id in &linhas {
            manda(&mut state, Message::AddMod(id.clone()));
        }
        let uids: Vec<u64> = bancada(&state).item.mods.iter().map(|m| m.uid).collect();
        assert_eq!(uids.len(), 2, "{:?}", state.toast);

        manda(&mut state, Message::Pick("forgemark:crimson-iron".into()));
        manda(&mut state, Message::Apply);
        assert!(state.toast.as_ref().is_some_and(|t| !t.ok && t.text == "Clique no modificador que vai dar lugar à marca"), "{:?}", state.toast);
        manda(&mut state, Message::ApplyOn(uids[0]));
        let item = &bancada(&state).item;
        assert!(craft::is_mark_slot(&item.mods[0]) && item.mods[1].uid == uids[1], "o prefixo virou a marca");
        let toast = state.toast.clone().expect("diz o que marcou");
        assert!(toast.ok && toast.text.contains("Forgemark (Weapons)") && toast.text.contains("Removido"), "{}", toast.text);

        // Com a marca à espera, o Chaos recusa; a reforja põe um fraturado no lugar.
        manda(&mut state, Message::Pick("chaos".into()));
        manda(&mut state, Message::Apply);
        assert!(state.toast.as_ref().is_some_and(|t| !t.ok && t.text.contains("reforje o item antes")), "{:?}", state.toast);
        manda(&mut state, Message::Cancel);
        manda(&mut state, Message::Reforge);
        let item = &bancada(&state).item;
        assert!(!bancada(&state).forgemarks() && item.mods[0].fractured && item.mods[0].row.gen == craft::Side::Prefix);
        assert!(state.flash.contains(&item.mods[0].uid), "o fraturado acende");
        assert!(state.toast.as_ref().is_some_and(|t| t.ok && t.text.starts_with("Item reforjado · Adicionado")), "{:?}", state.toast);
        assert_eq!(bancada(&state).history.last().map(|s| s.label.as_str()), Some("reforge"));
        manda(&mut state, Message::Reforge);
        assert!(state.toast.as_ref().is_some_and(|t| !t.ok && t.text.contains("não tem marca")), "{:?}", state.toast);
    }

    /// As moedas de Forgemark com o jogo em português: o nome oficial (Ferro Carmesim), a aba "Marcas da Forja", a marca
    /// no cartão com o texto do jogo e a descrição com o nível de cada uma. A Sanguar Resin ficou em inglês até
    /// 26/12/2026, quando o PoE2DB e o site de trade em português passaram a chamá-la de Resina Sanguar.
    #[test]
    fn os_forgemarks_com_o_jogo_em_portugues() {
        let mut state = State::default();
        manda(&mut state, Message::Class("Bows".into()));
        let mat = |id: &str| bancada(&state).materials.find(id).cloned().expect(id);
        let Scene { dict, view, .. } = cena(UiLang::PtBr, GameNames::Pt);
        assert_eq!(mat_name(view, &mat("forgemark:crimson-iron")), "Ferro Carmesim");
        assert_eq!(mat_name(view, &mat("forgemark:sovereign-iron")), "Ferro Soberano");
        assert_eq!(mat_name(view, &mat("forgemark:sanguar-resin")), "Resina Sanguar");
        assert_eq!(dict.t(MatTab::Forgemarks.label_key()), "Marcas da Forja");
        let (frase, fixo) = materials::desc(dict, view, &mat("forgemark:sanguine-iron"));
        assert!(frase.ends_with("fraturado de nível 35 ou mais.") && fixo.is_none(), "{frase}");
        let (frase, _) = materials::desc(dict, view, &mat("forgemark:sanguar-resin"));
        assert!(frase.ends_with("Só em itens de nível até 35."), "{frase}");
        let ingles = cena(UiLang::En, GameNames::En);
        assert_eq!(ingles.dict.t(MatTab::Forgemarks.label_key()), "Forgemarks");
        // A pesquisa acha pelo nome do jogo e pelo inglês.
        for busca in ["ferro", "sovereign", "marca"] {
            let achados = materials::search(bancada(&state), dict, view, &materials::words(busca));
            assert!(achados.iter().any(|achado| achado.tab == MatTab::Forgemarks), "{busca}");
        }
    }
}
