//! A checagem de preço: o estado da janela, a conversa com a rede e o retrato que vai para o overlay.
//!
//! Porte de `price-check.component.ts` e de `price.service.ts`. As contas são do `gde-core` (`price`,
//! `price::check`, `price::tip`); a rede é do `gde-net`, sempre pelo contrato [`TradeApi`]; o desenho é do
//! processo dos overlays (`overlays/price.rs`). Aqui fica a **sequência**: o que pedir à rede, em que ordem, o
//! que fazer com a resposta e o que mostrar enquanto isso.
//!
//! Nada aqui espera a rede. Cada pedido vira um [`Job`], que o app roda numa thread ([`crate::net_task`]) e cuja
//! resposta volta como [`Message`]. Com isso a janela inteira se testa como máquina de estados, com um cliente de
//! mentira e sem thread nenhuma ([`run`] é chamado direto nos testes).
//!
//! **Um pedido por ação do jogador**, como no app em Electron: o atalho faz uma busca; mexer num filtro só marca o
//! botão "Pesquisar", e a próxima busca sai quando ele clica. Resposta que chega de uma busca velha é jogada fora (o
//! `token`).

use std::sync::Arc;
use std::time::Instant;

use serde::Deserialize;
use serde_json::Value;

use gde_core::config::{AppConfig, CoreCurrency, GameNames};
use gde_core::data::{GameData, GameView, NameKind, ReverseNames};
use gde_core::item::{parse_item, ParsedItem};
use gde_core::item::lang::{self as item_lang, NameGroup, PtDicts, StatGroup, StatTexts};
use gde_core::price::{
    self, AffixCount, LevelCol, Listing, ModGroup, PriceData, PriceMode, PricePlan, RawItemGroup, RawStatGroup, RawStaticGroup,
    StatFilter, StatKind,
};
use gde_core::price::check::{
    self as check, BulkRow, CurrencyValues, ListingRow, NinjaEntry, NinjaRef, NumKey, PriceLinger, UniqueEntry,
};
use gde_core::economy::Kind;
use gde_core::Dictionary;
use gde_net::{NetError, NetErrorKind, TradeApi};

use crate::overlays::price::{
    AugView, BulkView, ChipView, Dropdown, EstimateView, GroupHead, Mode, MoneyView, PlanView, PriceCommand, PriceFrame,
    PriceView, RefView, ResultView, RowView, StatView, Target, TypeKey, TypingView,
};
use crate::overlays::Spot;

// ───────────────────────── a rede ─────────────────────────

/// O que já está pronto depois de preparar.
#[derive(Debug, Clone, Default)]
pub struct Prepared {
    pub data: Option<Arc<PriceData>>,
    pub league: Option<String>,
    pub pt: Option<Arc<PtDicts>>,
}

/// Um pedido à rede. Roda fora da thread da interface, por [`run`].
#[derive(Debug, Clone)]
pub enum Job {
    /// As listas do site, a liga e, para item em português, as listas em português.
    Prepare { token: u64, data: bool, league: bool, pt: Option<Arc<ReverseNames>> },
    /// O câmbio de moedas do poe.ninja (para converter preço em Divine).
    Currency { league: String },
    Search { token: u64, league: String, query: Value },
    /// Uma página (até 10) de anúncios.
    Fetch { token: u64, page: usize, ids: Vec<String>, query_id: String },
    Exchange { token: u64, league: String, query: Value },
    /// A referência do poe.ninja de um item do câmbio.
    Ninja { token: u64, league: String, kind: String },
    /// Os únicos do poe.ninja de uma página (`UniqueWeapons`…), para o preço de um único.
    Uniques { token: u64, league: String, kind: String },
}

/// O que volta da rede (ou do overlay, pelo app).
#[derive(Debug, Clone)]
pub enum Message {
    Prepared { token: u64, result: Result<Prepared, NetError> },
    Currency { league: String, result: Result<Option<CurrencyValues>, NetError> },
    Searched { token: u64, result: Result<gde_net::SearchResult, NetError> },
    Fetched { token: u64, page: usize, result: Result<Vec<Value>, NetError> },
    Exchanged { token: u64, result: Result<gde_net::ExchangeResult, NetError> },
    Ninja { token: u64, result: Result<Option<Vec<NinjaEntry>>, NetError> },
    Uniques { token: u64, result: Result<Option<Vec<UniqueEntry>>, NetError> },
    /// A thread da rede morreu no meio (pânico): o pedido não volta.
    Lost(u64),
    /// O jogador clicou na janela.
    Command(PriceCommand),
}

/// As listas do site, prontas para consulta.
fn price_data(raw: &gde_net::TradeData) -> Result<PriceData, NetError> {
    let falha = |_| NetError::new(NetErrorKind::Parse);
    let stats = Vec::<RawStatGroup>::deserialize(&raw.stats).map_err(falha)?;
    let items = Vec::<RawItemGroup>::deserialize(&raw.items).map_err(falha)?;
    let statics = Vec::<RawStaticGroup>::deserialize(&raw.statics).map_err(falha)?;
    Ok(PriceData::new(&stats, &items, &statics))
}

/// Os dicionários que traduzem o item copiado do cliente em português. `en` são as listas em inglês, já lidas.
fn pt_dicts(api: &dyn TradeApi, en: &gde_net::TradeData, names: &ReverseNames) -> Result<PtDicts, NetError> {
    let pt = api.stats_pt()?;
    let falha = |_| NetError::new(NetErrorKind::Parse);
    let stats = |v: &Value| Vec::<StatGroup>::deserialize(v).map_err(falha);
    let nomes = |v: &Value| Vec::<NameGroup>::deserialize(v).map_err(falha);
    let (pt_stats, en_stats) = (stats(&pt.stats)?, stats(&en.stats)?);
    let stat_map = item_lang::build_stat_map(&pt_stats, &en_stats);
    let stat_texts = item_lang::build_stat_texts(&pt_stats, &en_stats);
    let trade_names = item_lang::build_name_map(&nomes(&en.items)?, &nomes(&pt.items)?, &nomes(&en.statics)?, &nomes(&pt.statics)?);
    Ok(PtDicts::new(names, stat_map, trade_names).with_stat_texts(stat_texts))
}

/// Os dicionários do item em português, do zero (as listas em inglês do disco e as em português do site). **Bloqueante.**
/// O comparador com o PoB2 usa quando a checagem de preço ainda não os carregou.
pub fn load_pt(api: &dyn TradeApi, names: &ReverseNames) -> Result<PtDicts, NetError> {
    let en = api.data()?;
    pt_dicts(api, &en, names)
}

/// Roda um pedido. **Bloqueante**: o app chama numa thread; os testes, direto.
pub fn run(job: Job, api: &dyn TradeApi) -> Message {
    match job {
        Job::Prepare { token, data, league, pt } => {
            let result = (|| {
                let mut out = Prepared::default();
                // As listas em inglês servem aos índices e aos dicionários: lidas uma vez só (vêm do disco).
                let mut en = None;
                if data {
                    let raw = api.data()?;
                    out.data = Some(Arc::new(price_data(&raw)?));
                    en = Some(raw);
                }
                if league {
                    out.league = Some(api.leagues()?.suggested);
                }
                if let Some(names) = pt {
                    let en = match en {
                        Some(en) => en,
                        None => api.data()?,
                    };
                    out.pt = Some(Arc::new(pt_dicts(api, &en, &names)?));
                }
                Ok(out)
            })();
            Message::Prepared { token, result }
        }
        Job::Currency { league } => {
            let result = api.ninja(&league, "Currency").map(|prices| {
                prices.map(|p| {
                    CurrencyValues::new(
                        p.lines.iter().map(|(id, line)| (id.as_str(), line.value)),
                        p.rates.iter().map(|(id, rate)| (id.as_str(), *rate)),
                        &p.primary,
                    )
                })
            });
            Message::Currency { league, result }
        }
        Job::Search { token, league, query } => Message::Searched { token, result: api.search(&league, &query) },
        Job::Fetch { token, page, ids, query_id } => {
            Message::Fetched { token, page, result: api.fetch_listings(&ids, &query_id) }
        }
        Job::Exchange { token, league, query } => Message::Exchanged { token, result: api.exchange(&league, &query) },
        Job::Ninja { token, league, kind } => {
            let result = api.ninja(&league, &kind).map(|prices| {
                prices.map(|p| {
                    p.lines
                        .into_iter()
                        .map(|(id, l)| NinjaEntry {
                            id,
                            name: l.name,
                            value: l.value,
                            change: l.change,
                            volume: l.volume,
                            details_id: l.details_id,
                            spark: l.spark,
                        })
                        .collect()
                })
            });
            Message::Ninja { token, result }
        }
        Job::Uniques { token, league, kind } => {
            let result = api.ninja_uniques(&league, &kind).map(|found| {
                found.map(|uniques| {
                    uniques
                        .lines
                        .into_iter()
                        .map(|l| UniqueEntry {
                            name: l.name,
                            base: l.base,
                            value: l.value,
                            change: l.change,
                            listings: l.listings,
                            corrupted: l.corrupted,
                            details_id: l.details_id,
                            spark: l.spark,
                        })
                        .collect()
                })
            });
            Message::Uniques { token, result }
        }
    }
}

/// O token de um pedido, para o caso de a thread morrer no meio.
pub fn token_of(job: &Job) -> u64 {
    match job {
        Job::Prepare { token, .. }
        | Job::Search { token, .. }
        | Job::Fetch { token, .. }
        | Job::Exchange { token, .. }
        | Job::Ninja { token, .. }
        | Job::Uniques { token, .. } => *token,
        Job::Currency { .. } => 0,
    }
}

// ───────────────────────── o estado ─────────────────────────

/// O que só o app pode fazer.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Rode este pedido.
    Run(JobTag),
    /// Abra este endereço no navegador.
    Open(String),
    /// Uma linha para o `debug.log`. Nunca o texto do item.
    Log(&'static str),
}

/// Só para os testes e o registro saberem o que saiu, sem comparar JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JobTag {
    Prepare,
    Currency,
    Search,
    Fetch,
    Exchange,
    Ninja,
    Uniques,
}

/// Por que a janela não chegou a buscar.
#[derive(Debug, Clone, PartialEq)]
enum Problem {
    /// Chave do dicionário, com o `{cls}` quando houver.
    Key(String, Option<String>),
    Net(NetError),
}

/// Uma checagem à vista.
#[derive(Debug, Clone)]
struct Check {
    serial: u64,
    /// O texto copiado, até ser lido (o item em português espera as listas para ser traduzido).
    text: String,
    portuguese: bool,
    locked: bool,
    spot: Spot,
    clicks_blocked: bool,
    since: Instant,
    linger: PriceLinger,
    /// Onde o overlay a pôs.
    rect: Option<gde_core::overlay::Rect>,
    preparing: bool,
    problem: Option<Problem>,
    item: Option<ParsedItem>,
    plan: Option<PricePlan>,
    listing: Listing,
    dirty: bool,
    show_hidden: bool,
    collapsed: bool,
    dropdown: Option<Dropdown>,
    /// O editor de runas: aberto, a família à vista e a runa encaixada.
    aug_open: bool,
    aug_kind: String,
    aug_picked: String,
    /// O campo de número aberto para digitar (só na janela "sem fechar sozinha").
    typing: Option<Typing>,
    // ── o resultado ──
    busy: bool,
    error: Option<NetError>,
    searched: bool,
    /// As duas páginas de anúncios, na ordem; `None` = ainda não chegou.
    pages: Vec<Option<Vec<ListingRow>>>,
    rows: Vec<ListingRow>,
    total: u64,
    bulk: Vec<BulkRow>,
    reference: Option<NinjaRef>,
    query_id: String,
    // ── o único no poe.ninja ──
    /// A página de únicos do poe.ninja da classe do item; `None` = não é único, ou o poe.ninja não tem a página.
    ninja_kind: Option<Kind>,
    /// Os únicos dessa página, quando chegaram (vazio também quando o pedido falhou).
    uniques: Option<Vec<UniqueEntry>>,
    /// O pedido dos únicos falhou.
    uniques_failed: bool,
    /// O token do pedido dos únicos a caminho.
    uniques_wait: Option<u64>,
    /// O Ctrl+Alt+D num único: a janela mostra o preço do poe.ninja e não busca no site; o "Pesquisar" busca.
    quick: bool,
    /// Por que o Ctrl+Alt+D buscou no site em vez de ficar no poe.ninja (chave do dicionário).
    ninja_note: Option<&'static str>,
    /// Quantos filtros a janela desligou ao abrir para a busca caber no teto do site (`PricePlan::fit`). Volta a zero
    /// quando o jogador mexe num filtro: daí em diante a escolha é dele.
    trimmed: usize,
    /// A nota que o app calculou para a busca que saiu, para comparar com a que o site devolve.
    sent_score: Option<u32>,
}

/// A checagem de preço, do lado do app.
#[derive(Default)]
pub struct State {
    /// A liga em uso: a do ajuste, ou a sugerida pelo site.
    league: String,
    league_from_setting: bool,
    data: Option<Arc<PriceData>>,
    pt: Option<Arc<PtDicts>>,
    values: CurrencyValues,
    /// O câmbio de moedas está a caminho.
    values_loading: bool,
    /// As runas, núcleos d'alma e ídolos: lidos na primeira vez que o editor abre.
    augments: Option<Arc<Vec<price::Augment>>>,
    /// A nota que o site devolveu numa busca não bateu com a conta do app (`price::budget`): o site mudou a conta. Até
    /// o app fechar, a janela deixa de desligar filtros e de segurar a busca, e quem decide é o site.
    off_budget: bool,
    token: u64,
    serial: u64,
    check: Option<Check>,
    jobs: Vec<Job>,
}

/// O pedido de abrir a janela: o item copiado e onde.
#[derive(Debug, Clone)]
pub struct Ask {
    pub text: String,
    /// Aberta pelo atalho "sem fechar sozinho".
    pub locked: bool,
    pub spot: Spot,
    /// O jogo está num modo em que o clique não chega ao overlay.
    pub blocked: bool,
}

/// Quanto tempo depois de abrir o mesmo atalho é ignorado: a tecla segurada se repete (porte do `shownAt` de
/// 1200 ms do `startPriceCheck()`), e cada repetição seria uma busca nova no site.
const REPEAT: std::time::Duration = std::time::Duration::from_millis(1200);

/// As linhas da lista: até 20 (duas páginas de 10), como o Exiled Exchange 2.
const PAGE: usize = 10;
const PAGES: usize = 2;

impl State {
    /// A janela está à vista.
    pub fn is_open(&self) -> bool {
        self.check.is_some()
    }

    /// Aberta pelo atalho "sem fechar sozinho".
    pub fn is_locked(&self) -> bool {
        self.check.as_ref().is_some_and(|check| check.locked)
    }

    /// O jogador está digitando num campo de número: as teclas de um número são da janela, e não do jogo.
    pub fn typing(&self) -> bool {
        self.check.as_ref().is_some_and(|check| check.typing.is_some())
    }

    /// Acabou de abrir: o atalho que chega agora é a tecla se repetindo, e não um pedido novo.
    pub fn just_opened(&self, now: Instant) -> bool {
        self.check.as_ref().is_some_and(|check| now.saturating_duration_since(check.since) < REPEAT)
    }

    /// Os dicionários do item em português, se já vieram (o comparador com o PoB2 divide com a checagem).
    pub fn pt_dicts(&self) -> Option<Arc<PtDicts>> {
        self.pt.clone()
    }

    /// Guarda os dicionários que o comparador carregou.
    pub fn keep_pt(&mut self, pt: Arc<PtDicts>) {
        if self.pt.is_none() {
            self.pt = Some(pt);
        }
    }

    /// Os pedidos que a última chamada deixou para o app rodar.
    pub fn take_jobs(&mut self) -> Vec<Job> {
        std::mem::take(&mut self.jobs)
    }

    fn run(&mut self, job: Job, effects: &mut Vec<Effect>) {
        let tag = match &job {
            Job::Prepare { .. } => JobTag::Prepare,
            Job::Currency { .. } => JobTag::Currency,
            Job::Search { .. } => JobTag::Search,
            Job::Fetch { .. } => JobTag::Fetch,
            Job::Exchange { .. } => JobTag::Exchange,
            Job::Ninja { .. } => JobTag::Ninja,
            Job::Uniques { .. } => JobTag::Uniques,
        };
        effects.push(Effect::Run(tag));
        self.jobs.push(job);
    }

    /// A liga escolhida nas Configurações mudou desde a última checagem? Porte do `syncLeague()`.
    fn sync_league(&mut self, config: &AppConfig) {
        let wanted = config.price.league.trim();
        if !wanted.is_empty() && wanted != self.league {
            self.league = wanted.to_owned();
            self.values = CurrencyValues::default();
        } else if wanted.is_empty() && self.league_from_setting {
            // Voltou para "Automática": escolhe de novo a liga corrente.
            self.league.clear();
            self.values = CurrencyValues::default();
        }
        self.league_from_setting = !wanted.is_empty();
    }

    /// O item copiado chegou: abre a janela e começa. `names` = os nomes do jogo ao contrário, para o item em
    /// português.
    pub fn start(&mut self, ask: Ask, config: &AppConfig, names: &ReverseNames, now: Instant) -> Vec<Effect> {
        let Ask { text, locked, spot, blocked: clicks_blocked } = ask;
        let mut effects = Vec::new();
        self.serial += 1;
        self.token += 1;
        self.sync_league(config);
        let portuguese = item_lang::is_pt_item_text(&text);
        let linger = PriceLinger::new(spot.cursor, locked);
        self.check = Some(Check {
            serial: self.serial,
            text,
            portuguese,
            locked,
            spot,
            clicks_blocked,
            since: now,
            linger,
            rect: None,
            preparing: false,
            problem: None,
            item: None,
            plan: None,
            listing: config.price.listing,
            dirty: false,
            show_hidden: false,
            collapsed: false,
            dropdown: None,
            aug_open: false,
            aug_kind: "rune".into(),
            aug_picked: String::new(),
            typing: None,
            busy: false,
            error: None,
            searched: false,
            pages: Vec::new(),
            rows: Vec::new(),
            total: 0,
            bulk: Vec::new(),
            reference: None,
            query_id: String::new(),
            ninja_kind: None,
            uniques: None,
            uniques_failed: false,
            uniques_wait: None,
            quick: false,
            ninja_note: None,
            trimmed: 0,
            sent_score: None,
        });
        let need_data = self.data.is_none();
        let need_league = self.league.is_empty();
        let need_pt = portuguese && self.pt.is_none();
        if need_data || need_league || need_pt {
            if let Some(check) = &mut self.check {
                check.preparing = true;
            }
            let pt = need_pt.then(|| Arc::new(names.clone()));
            let token = self.token;
            self.run(Job::Prepare { token, data: need_data, league: need_league, pt }, &mut effects);
        } else {
            self.currency(&mut effects);
            self.proceed(config, &mut effects);
        }
        effects
    }

    /// Pede o câmbio de moedas, se ainda não há. Corre junto com a busca: as linhas ganham o valor em Divine
    /// quando ele chegar.
    fn currency(&mut self, effects: &mut Vec<Effect>) {
        if self.values.is_empty() && !self.values_loading && !self.league.is_empty() {
            self.values_loading = true;
            self.run(Job::Currency { league: self.league.clone() }, effects);
        }
    }

    /// Lê o item, monta o plano e busca.
    fn proceed(&mut self, config: &AppConfig, effects: &mut Vec<Effect>) {
        let (Some(check), Some(data)) = (&mut self.check, &self.data) else { return };
        check.preparing = false;
        let text = match (&self.pt, check.portuguese) {
            (Some(pt), true) => item_lang::translate_item_text(&check.text, pt),
            _ => check.text.clone(),
        };
        let Some(item) = parse_item(&text) else {
            check.problem = Some(Problem::Key("price.notItem".into(), None));
            return;
        };
        let mut plan = price::build_plan(&item, data, f64::from(config.price.stat_range));
        // O Ctrl+Alt+D abre com tudo marcado; o "sem fechar sozinha" (Ctrl+D) fica com a escolha do plano.
        if !check.locked {
            plan.select_all();
        }
        // O site recusa, a quem busca sem login, a busca com filtros demais: o que passa do teto sai antes de ela ir,
        // do que menos muda o resultado para o que mais muda, e a janela diz quantos saíram.
        check.trimmed = if self.off_budget { 0 } else { plan.fit(check.listing) };
        if plan.mode == PriceMode::Unsupported {
            check.item = Some(item);
            let key = plan.reason.clone().unwrap_or_else(|| "price.unsupported".into());
            check.problem = Some(Problem::Key(key, plan.reason_arg.clone()));
            check.plan = Some(plan);
            return;
        }
        // Único: o preço do poe.ninja vem junto. No Ctrl+Alt+D ele é a resposta, e o site só é buscado quando o
        // poe.ninja não tem o único; no Ctrl+D a busca sai como sempre, e o preço fica em cima, como referência.
        let unique = plan.rarity == "Unique" && (plan.unique.is_some() || !plan.candidates.is_empty());
        check.ninja_kind = if unique { check::ninja_unique_kind(&item.item_class) } else { None };
        check.quick = check.ninja_kind.is_some() && !check.locked;
        let quick = check.quick;
        check.item = Some(item);
        check.plan = Some(plan);
        self.ask_uniques(effects);
        if !quick {
            self.search(config, effects);
        }
    }

    /// Pede os únicos do poe.ninja da página do item, se ele tem uma. A resposta volta pelo token guardado na
    /// checagem, e não pelo da busca: ela vale para a checagem inteira, mesmo depois de outra busca.
    fn ask_uniques(&mut self, effects: &mut Vec<Effect>) {
        let Some(kind) = self.check.as_ref().and_then(|check| check.ninja_kind) else { return };
        self.token += 1;
        let token = self.token;
        if let Some(check) = &mut self.check {
            check.uniques_wait = Some(token);
        }
        self.run(Job::Uniques { token, league: self.league.clone(), kind: kind.id.to_owned() }, effects);
    }

    /// Os únicos do poe.ninja chegaram (ou não vieram): a referência do único e, no Ctrl+Alt+D, a resposta. Sem o
    /// preço dele (no não identificado, sem o de nenhum dos possíveis), a janela busca no site, como antes.
    fn settle_uniques(&mut self, config: &AppConfig, effects: &mut Vec<Effect>) {
        let league = self.league.clone();
        let Some(check) = &mut self.check else { return };
        check.reference = unique_reference(check, &league);
        if !check.quick || check.uniques_wait.is_some() {
            return;
        }
        let lines = check.uniques.as_deref().unwrap_or_default();
        let found = match check.plan.as_ref() {
            Some(plan) if plan.unique.is_some() => check.reference.is_some(),
            Some(plan) => {
                let base = plan.base_type.as_deref().unwrap_or_default();
                plan.candidates.iter().any(|name| check::unique_line(lines, name, base, false).is_some())
            }
            None => false,
        };
        if !found {
            check.quick = false;
            check.ninja_note = Some(if check.uniques_failed { "price.ninjaFailed" } else { "price.ninjaMissing" });
            self.search(config, effects);
        }
    }

    /// Busca com os filtros de agora. Porte do `search()` e do `run()`.
    fn search(&mut self, config: &AppConfig, effects: &mut Vec<Effect>) {
        let Some(check) = &mut self.check else { return };
        let Some(plan) = &check.plan else { return };
        if check.busy || check.preparing {
            return;
        }
        // Acima do teto do site, a busca não sai: a janela diz quantos filtros desmarcar, e o pedido que o site ia
        // recusar não é feito.
        if !self.off_budget && plan.excess(check.listing) > 0 {
            return;
        }
        self.token += 1;
        let token = self.token;
        let league = self.league.clone();
        check.quick = false;
        check.dirty = false;
        check.busy = true;
        check.error = None;
        check.searched = false;
        check.pages.clear();
        check.rows.clear();
        check.bulk.clear();
        check.total = 0;
        // A referência do câmbio vem com a busca; a do único, das linhas que já vieram do poe.ninja.
        check.reference = unique_reference(check, &league);
        check.query_id.clear();
        check.dropdown = None;
        let job = match (plan.mode, &plan.bulk) {
            (PriceMode::Bulk, Some(bulk)) => {
                let have = check::bulk_have(config.price.core_currency, &bulk.id);
                let query = price::build_exchange_query(&bulk.id, &have, check.listing, None);
                let ninja = Job::Ninja { token, league: league.clone(), kind: bulk.group.clone() };
                Some((Job::Exchange { token, league, query }, Some(ninja)))
            }
            (PriceMode::Search, _) => {
                let query = price::build_search_query(plan, check.listing, None);
                check.sent_score = Some(price::budget::score(&query));
                Some((Job::Search { token, league, query }, None))
            }
            _ => None,
        };
        match job {
            Some((job, ninja)) => {
                if let Some(ninja) = ninja {
                    self.run(ninja, effects);
                }
                self.run(job, effects);
            }
            None => {
                if let Some(check) = &mut self.check {
                    check.busy = false;
                }
            }
        }
    }

    /// Fecha a janela. O que estiver a caminho é jogado fora quando chegar.
    pub fn close(&mut self) {
        if self.check.take().is_some() {
            self.token += 1;
        }
    }

    /// Onde o overlay pôs a janela: com o mouse em cima, ela não some.
    pub fn placed(&mut self, rect: gde_core::overlay::Rect) {
        if let Some(check) = &mut self.check {
            check.rect = Some(rect);
        }
    }

    /// Uma volta do relógio: hora de sumir? Porte do `priceTick()`, sem o Esc e sem o clique fora (o app não lê
    /// o teclado nem o mouse do sistema). `true` = fechou agora.
    pub fn tick(
        &mut self,
        now: Instant,
        cursor: Option<gde_core::overlay::Point>,
        game_focused: bool,
        holding: bool,
    ) -> bool {
        let Some(check) = &mut self.check else { return false };
        // Outra janela tomou a frente (o navegador que a própria janela abriu, por exemplo): a janela de preço não
        // fica por cima dela.
        let age = now.saturating_duration_since(check.since).as_millis() as u64;
        let zoom = gde_core::overlay::Overlay::Price.zoom(check.spot.screen, check.spot.scale);
        let away = !game_focused || check.linger.over(cursor, check.rect, age, zoom, holding);
        if away {
            self.close();
        }
        away
    }

    /// Uma resposta da rede, ou um clique na janela.
    pub fn update(&mut self, message: Message, config: &AppConfig) -> Vec<Effect> {
        let mut effects = Vec::new();
        match message {
            Message::Prepared { token, result } => {
                if token != self.token {
                    return effects;
                }
                match result {
                    Ok(prepared) => {
                        if let Some(data) = prepared.data {
                            self.data = Some(data);
                        }
                        if let Some(league) = prepared.league.filter(|l| !l.is_empty()) {
                            if self.league.is_empty() {
                                self.league = league;
                            }
                        }
                        if let Some(pt) = prepared.pt {
                            self.pt = Some(pt);
                        }
                        self.currency(&mut effects);
                        self.proceed(config, &mut effects);
                    }
                    Err(err) => {
                        if let Some(check) = &mut self.check {
                            check.preparing = false;
                            check.problem = Some(Problem::Net(err));
                        }
                        effects.push(Effect::Log("checagem de preço: a rede não respondeu ao preparar"));
                    }
                }
            }
            Message::Currency { league, result } => {
                self.values_loading = false;
                if league != self.league {
                    return effects;
                }
                if let Ok(Some(values)) = result {
                    self.values = values;
                    if let Some(check) = &mut self.check {
                        check::revalue(&mut check.rows, &self.values);
                        for page in check.pages.iter_mut().flatten() {
                            check::revalue(page, &self.values);
                        }
                        check::revalue_bulk(&mut check.bulk, &self.values);
                    }
                }
            }
            Message::Searched { token, result } => {
                if token != self.token {
                    return effects;
                }
                let Some(check) = &mut self.check else { return effects };
                match result {
                    Ok(found) => {
                        // A nota que o site deu à busca é a prova da conta do app. Se não bater, o site mudou a
                        // conta: a janela para de se guiar por ela.
                        if let (Some(site), Some(app)) = (found.complexity, check.sent_score) {
                            if site != app && !self.off_budget {
                                self.off_budget = true;
                                effects.push(Effect::Log("checagem de preço: a nota do site não bateu com a conta do app"));
                            }
                        }
                        check.total = found.total;
                        check.query_id = found.id.clone();
                        let pages: Vec<Vec<String>> =
                            found.result.chunks(PAGE).take(PAGES).map(<[String]>::to_vec).collect();
                        if pages.is_empty() {
                            check.busy = false;
                            check.searched = true;
                        }
                        check.pages = vec![None; pages.len()];
                        for (page, ids) in pages.into_iter().enumerate() {
                            let job = Job::Fetch { token, page, ids, query_id: found.id.clone() };
                            self.run(job, &mut effects);
                        }
                    }
                    Err(err) => {
                        check.error = Some(err);
                        check.busy = false;
                        check.searched = true;
                    }
                }
            }
            Message::Fetched { token, page, result } => {
                if token != self.token {
                    return effects;
                }
                let (Some(check), Some(data)) = (&mut self.check, &self.data) else { return effects };
                match result {
                    Ok(items) => {
                        if let Some(slot) = check.pages.get_mut(page) {
                            *slot = Some(check::to_rows(&items, data, &self.values));
                        }
                    }
                    Err(err) => {
                        // A segunda página falhar não apaga a primeira.
                        if page == 0 {
                            check.error = Some(err);
                        }
                        if let Some(slot) = check.pages.get_mut(page) {
                            *slot = Some(Vec::new());
                        }
                    }
                }
                // A lista aparece assim que a primeira página chega, na ordem do site.
                let mut rows = Vec::new();
                for page in check.pages.iter().map_while(Option::as_ref) {
                    rows.extend(page.iter().cloned());
                }
                check.rows = check::group(rows);
                if check.pages.iter().all(Option::is_some) {
                    check.busy = false;
                    check.searched = true;
                }
            }
            Message::Exchanged { token, result } => {
                if token != self.token {
                    return effects;
                }
                let (Some(check), Some(data)) = (&mut self.check, &self.data) else { return effects };
                match result {
                    Ok(found) => {
                        check.total = found.total;
                        check.query_id = found.id;
                        check.bulk = check::to_bulk(&found.result, data, &self.values);
                    }
                    Err(err) => check.error = Some(err),
                }
                check.busy = false;
                check.searched = true;
            }
            Message::Uniques { token, result } => {
                let Some(check) = &mut self.check else { return effects };
                if check.uniques_wait != Some(token) {
                    return effects;
                }
                check.uniques_wait = None;
                check.uniques_failed = !matches!(result, Ok(Some(_)));
                check.uniques = Some(result.ok().flatten().unwrap_or_default());
                if check.uniques_failed {
                    effects.push(Effect::Log("checagem de preço: o poe.ninja não trouxe os únicos"));
                }
                self.settle_uniques(config, &mut effects);
            }
            Message::Ninja { token, result } => {
                if token != self.token {
                    return effects;
                }
                let Some(check) = &mut self.check else { return effects };
                let Some(bulk) = check.plan.as_ref().and_then(|plan| plan.bulk.as_ref()) else { return effects };
                if let Ok(Some(lines)) = result {
                    check.reference = check::ninja_ref(&lines, &bulk.id, &bulk.group, &self.league);
                }
            }
            Message::Lost(token) => {
                // O pedido dos únicos que não volta é como o poe.ninja sem resposta: a janela segue sem ele.
                if self.check.as_ref().is_some_and(|check| check.uniques_wait == Some(token)) {
                    effects.push(Effect::Log("checagem de preço: a thread da rede caiu no meio do pedido"));
                    let lost = Message::Uniques { token, result: Err(NetError::new(NetErrorKind::Parse)) };
                    effects.extend(self.update(lost, config));
                    return effects;
                }
                if token != self.token {
                    return effects;
                }
                if let Some(check) = &mut self.check {
                    let err = NetError::new(NetErrorKind::Parse);
                    if check.preparing {
                        check.preparing = false;
                        check.problem = Some(Problem::Net(err));
                    } else {
                        check.busy = false;
                        check.searched = true;
                        check.error = Some(err);
                    }
                }
                effects.push(Effect::Log("checagem de preço: a thread da rede caiu no meio do pedido"));
            }
            Message::Command(command) => self.command(command, config, &mut effects),
        }
        effects
    }

    /// O jogador mexeu na janela. Porte dos tratadores do `price-check.component.ts`.
    fn command(&mut self, command: PriceCommand, config: &AppConfig, effects: &mut Vec<Effect>) {
        let range = f64::from(config.price.stat_range);
        if command == PriceCommand::AugToggle && self.augments.is_none() {
            self.augments = Some(Arc::new(price::augments()));
        }
        let augments = self.augments.clone().unwrap_or_default();
        let Some(check) = &mut self.check else { return };
        // O campo de número aberto: as teclas dele só mexem nele. Qualquer outro clique o fecha antes, ficando com o que
        // foi digitado (o "Pesquisar" logo depois de digitar já busca com o número novo).
        match command {
            PriceCommand::Type(key) => {
                let Some(typing) = &mut check.typing else { return };
                match typing.key(key) {
                    None => {}
                    Some(true) => finish_typing(check, range),
                    Some(false) => check.typing = None,
                }
                return;
            }
            PriceCommand::Edit(target) => {
                finish_typing(check, range);
                // Só na janela "sem fechar sozinha": na outra, o mouse que sai a fecha no meio da digitação.
                if check.locked && number_of(check, target).is_some() {
                    check.typing = Some(Typing::new(target, number_of(check, target).flatten()));
                }
                return;
            }
            _ => finish_typing(check, range),
        }
        // Mexeu em filtro: o botão "Pesquisar" chama, e a busca só sai quando ele clicar.
        let mut touched = true;
        match command {
            PriceCommand::Close => {
                self.close();
                return;
            }
            PriceCommand::Search => {
                self.search(config, effects);
                return;
            }
            PriceCommand::OpenSite => {
                let bulk = check.plan.as_ref().is_some_and(|plan| plan.mode == PriceMode::Bulk);
                let url = if bulk {
                    check::exchange_url(&self.league, &check.query_id)
                } else {
                    check::trade_url(&self.league, &check.query_id)
                };
                if !url.is_empty() {
                    effects.push(Effect::Open(url));
                }
                return;
            }
            PriceCommand::OpenNinja => {
                if let Some(url) = check.reference.as_ref().map(|r| r.url.clone()).filter(|u| !u.is_empty()) {
                    effects.push(Effect::Open(url));
                }
                return;
            }
            PriceCommand::Drop(which) => {
                check.dropdown = if check.dropdown == Some(which) { None } else { Some(which) };
                touched = false;
            }
            PriceCommand::ShowHidden => {
                check.show_hidden = !check.show_hidden;
                touched = false;
            }
            PriceCommand::Collapse => {
                check.collapsed = !check.collapsed;
                touched = false;
            }
            PriceCommand::Listing(listing) => {
                check.listing = listing;
                check.dropdown = None;
            }
            PriceCommand::PickUnique(name) => {
                // Escolher o único busca na hora, como no app em Electron.
                if let Some(plan) = &mut check.plan {
                    let base = plan.base_type.clone().unwrap_or_default();
                    plan.unique = Some(price::UniqueName { name: name.clone(), r#type: base.clone() });
                    plan.title = name;
                    plan.subtitle.clone_from(&base);
                    plan.candidates.clear();
                    plan.reason = None;
                    plan.reason_arg = None;
                    plan.can_toggle_base = false;
                    plan.fixed_label = base;
                    plan.filters.by_base = false;
                    plan.filters.no_mirrored = false;
                    plan.filters.no_sanctified = false;
                }
                // No Ctrl+Alt+D, o preço do poe.ninja do escolhido, sem buscar no site (sem ele, a busca).
                if !check.locked && check.ninja_kind.is_some() {
                    // A busca de antes era pela base: ela sai da janela, e a resposta dela, se vier, é jogada fora.
                    self.token += 1;
                    check.busy = false;
                    check.searched = false;
                    check.error = None;
                    check.pages.clear();
                    check.rows.clear();
                    check.total = 0;
                    check.query_id.clear();
                    check.quick = true;
                    check.ninja_note = None;
                    check.dropdown = None;
                    self.settle_uniques(config, effects);
                    return;
                }
                self.search(config, effects);
                return;
            }
            PriceCommand::AugToggle => {
                check.aug_open = !check.aug_open;
                touched = false;
            }
            PriceCommand::AugKind(kind) => {
                if ["rune", "soulcore", "idol"].contains(&kind.as_str()) {
                    check.aug_kind = kind;
                }
                touched = false;
            }
            PriceCommand::AugPick(i) => {
                let Some(plan) = &mut check.plan else { return };
                let Some(category) = plan.aug_category.clone() else { return };
                let rows = check::aug_rows(&augments, &category, plan.sockets_empty, &check.aug_kind);
                let Some(row) = rows.get(i) else { return };
                check.aug_picked = check::pick_aug(plan, row, &check.aug_picked);
            }
            PriceCommand::ResetQuality => {
                if let (Some(plan), Some(item)) = (&check.plan, &check.item) {
                    check.plan = Some(price::apply_quality(plan, item, None, range));
                }
            }
            PriceCommand::Nudge(Target::Quality, delta) => {
                if let (Some(plan), Some(item)) = (&check.plan, &check.item) {
                    let atual = plan.sim_quality.unwrap_or(plan.item_quality);
                    let nova = (atual + f64::from(delta)).clamp(0.0, 30.0);
                    check.plan = Some(price::apply_quality(plan, item, Some(nova), range));
                }
            }
            PriceCommand::Clear(Target::Quality) => {
                if let (Some(plan), Some(item)) = (&check.plan, &check.item) {
                    check.plan = Some(price::apply_quality(plan, item, None, range));
                }
            }
            other => {
                let Some(plan) = &mut check.plan else { return };
                let rarity = check.item.as_ref().map(|item| item.rarity.clone()).unwrap_or_default();
                edit(plan, other, &rarity, range);
            }
        }
        if touched {
            check.dirty = true;
            check.trimmed = 0;
        }
    }

    /// O retrato para o overlay. `None` = nada à vista. O processo dos overlays não carrega os dados do jogo, então
    /// cada moeda já vai daqui com o nome no idioma do jogo e o caminho do ícone embutido.
    pub fn frame(&self, config: &AppConfig, data: &GameData, now_ms: i64) -> Option<PriceFrame> {
        let check = self.check.as_ref()?;
        let dict = Dictionary::new(config.ui.lang).with_game(config.ui.game_names);
        Some(PriceFrame {
            serial: check.serial,
            lang: config.ui.lang,
            names: config.ui.game_names,
            motion: config.motion(),
            spot: check.spot.clone(),
            clicks_blocked: check.clicks_blocked,
            locked: check.locked,
            view: self.view(check, config, data, dict, now_ms),
            pob: None,
        })
    }

    fn view(
        &self,
        check: &Check,
        config: &AppConfig,
        data: &GameData,
        dict: Dictionary,
        now_ms: i64,
    ) -> PriceView {
        let lang = config.ui.lang;
        // Os nomes das moedas vêm da lista do site em inglês, a língua das chaves do `icons.json` e do `names-pt.json`:
        // o ícone sai pelo nome em inglês, e o nome escrito segue o idioma do jogo (o oficial do PoE2DB).
        let icon = |english: &str| crate::game_icons::path_by_name(&data.icons, english);
        let game = data.view(lang, config.ui.game_names);
        let name = |english: &str| game.game_name(english, None);
        let core = config.price.core_currency;
        let money = |div: Option<f64>| check::format_div(div, core, &self.values, lang);
        let (note, bad) = match (&check.problem, check.preparing) {
            (Some(problem), _) => (Some(problem_text(problem, dict)), true),
            (None, true) => (Some(dict.t("price.loading")), false),
            (None, false) => (None, false),
        };
        let augments = self.augments.as_deref().map_or(&[][..], Vec::as_slice);
        // Um valor em Divine na moeda que se lê melhor, com o nome oficial e o ícone dela.
        let parts = |div: f64| {
            let (amount, id) = check::best_unit(div, core, &self.values);
            let english = match id {
                "exalted" => "Exalted Orb",
                "chaos" => "Chaos Orb",
                _ => "Divine Orb",
            };
            MoneyView { amount: check::num(amount, lang), currency: name(english), icon: icon(english) }
        };
        let plan = check.plan.as_ref().map(|plan| {
            let mut view = plan_view(plan, check, dict, &self.values, core, game, augments);
            // A figura do item: no câmbio, a do item; na busca, a do único (pelo nome), a da gema ou a da base. O
            // plano já vem em inglês, mesmo com o item copiado do jogo em português.
            // O mágico copiado sem os nomes dos afixos traz o nome inteiro no lugar da base: vale a base conhecida
            // dentro dele.
            view.icon = match &plan.bulk {
                Some(bulk) => icon(&bulk.text),
                None => [plan.unique.as_ref().map(|u| u.name.as_str()), plan.gem.as_deref(), plan.base_type.as_deref()]
                    .into_iter()
                    .flatten()
                    .find_map(icon)
                    .or_else(|| {
                        let name = plan.base_type.as_deref().filter(|_| plan.rarity == "Magic")?;
                        icon(data.base_in_name(name)?)
                    }),
            };
            if game.names == GameNames::Pt {
                // As listas do site em português só existem depois de um item copiado em português.
                let texts = self.pt.as_deref().map(|pt| &pt.stat_texts);
                for shown in &mut view.stats {
                    if let Some(stat) = plan.stats.get(shown.index) {
                        shown.text = stat_text_pt(stat, texts);
                    }
                }
            }
            if let (Some(seen), Some(reference)) = (view.reference.as_mut(), check.reference.as_ref()) {
                for ((shown, _, slot), x) in seen.related.iter_mut().zip(&reference.related) {
                    *shown = name(&x.name);
                    *slot = icon(&x.name);
                }
                // O preço do único em destaque, como a estimativa: a quantia, o nome da moeda e o ícone dela.
                if plan.mode == PriceMode::Search {
                    seen.money = Some(parts(reference.div));
                }
            }
            view
        });
        let mut result = ResultView {
            total: check.total,
            busy: check.busy,
            dirty: check.dirty,
            error: check.error.as_ref().map(|err| match &err.kind {
                // A recusa por filtros demais (o teto mudou no site, ou a conta do app): a frase do app, que diz o que
                // fazer, no lugar da do site, que manda fazer login.
                NetErrorKind::Site(message) if price::budget::refused(message) => dict.t("price.tooComplex"),
                _ => net_text(err, dict),
            }),
            can_open_site: !check.query_id.is_empty(),
            ..Default::default()
        };
        if let Some(plan) = &check.plan {
            // Filtros demais para o teto do site: quantos desmarcar (a mesma conta que segura a busca, em `search`).
            let over = if self.off_budget { 0 } else { plan.excess(check.listing) };
            if over > 0 {
                let n = over.to_string();
                result.over = Some((dict.tp("price.overShort", &[("n", &n)]), dict.tp("price.over", &[("n", &n)])));
            }
            result.estimate = check::estimate(plan, &check.rows, check.total).map(|e| EstimateView {
                mid: parts(e.mid),
                low: parts(e.low),
                high: parts(e.high),
                at: if e.high > e.low { ((e.mid - e.low) / (e.high - e.low)).clamp(0.0, 1.0) as f32 } else { 0.5 },
                level: e.level,
            });
            if result.estimate.is_none() && plan.mode == PriceMode::Search {
                result.summary = check::summary(&check.rows).map(|s| (money(Some(s.low)), money(Some(s.median))));
            }
            result.gem_cols = plan.gem.is_some();
            result.dps_col = check.rows.iter().any(|r| r.dps.is_some_and(|d| d > 0.0));
            result.ilvl_col = plan.level_col != LevelCol::Hidden;
            result.uses_col = plan.level_col == LevelCol::Uses;
            let uses_col = result.uses_col;
            result.seller_col = config.price.show_seller;
            result.rows = check
                .rows
                .iter()
                .map(|r| RowView {
                    price: check::num(r.amount, lang),
                    currency: name(&r.currency_text),
                    icon: icon(&r.currency_text),
                    presence: r.presence,
                    instant: r.instant,
                    count: r.count,
                    level: r.level,
                    quality: r.quality,
                    dps: r.dps.filter(|d| *d > 0.0).map(|d| check::num(d, lang)),
                    ilvl: if uses_col { r.uses } else { r.ilvl },
                    corrupted: r.corrupted,
                    seller: config.price.show_seller.then(|| if r.ign.is_empty() { r.account.clone() } else { r.ign.clone() }),
                    ago: check::ago(dict, now_ms, r.indexed),
                    tip: r.tip.clone(),
                })
                .collect();
            result.bulk = check
                .bulk
                .iter()
                .map(|b| BulkView {
                    rate: check::num(b.rate, lang),
                    currency: name(&b.have_text),
                    icon: icon(&b.have_text),
                    norm: b.div.map(|d| money(Some(d))),
                    stock: check::num(b.stock, lang),
                    presence: b.presence,
                    ago: check::ago(dict, now_ms, b.indexed),
                })
                .collect();
            let nada = match plan.mode {
                PriceMode::Bulk => check.bulk.is_empty(),
                _ => check.rows.is_empty(),
            };
            result.empty = check.searched && !check.busy && check.error.is_none() && nada;
        }
        PriceView { league: self.league.clone(), note, bad, plan, result }
    }
}

/// A referência do poe.ninja do único escolhido, com as linhas que já vieram. O não identificado só tem uma depois de o
/// jogador escolher qual é.
fn unique_reference(check: &Check, league: &str) -> Option<NinjaRef> {
    let (kind, lines, plan) = (check.ninja_kind?, check.uniques.as_deref()?, check.plan.as_ref()?);
    let unique = plan.unique.as_ref()?;
    let corrupted = check.item.as_ref().is_some_and(|item| item.corrupted);
    let line = check::unique_line(lines, &unique.name, &unique.r#type, corrupted)?;
    Some(check::unique_ref(line, kind, league))
}

/// O texto de um erro da rede: o mesmo do resto do app (`net_text`), com os segundos, o código HTTP e a mensagem
/// do site no lugar.
fn net_text(err: &NetError, dict: Dictionary) -> String {
    crate::net_text::error_text(dict, err)
}

fn problem_text(problem: &Problem, dict: Dictionary) -> String {
    match problem {
        Problem::Key(key, arg) => dict.tp(key, &[("cls", arg.as_deref().unwrap_or("?"))]),
        Problem::Net(err) => net_text(err, dict),
    }
}

/// A chave do nome do grupo do site. `rune` sai pelo termo do jogo.
/// Os grupos do site que dizem de onde o modificador veio, e não o tipo dele: continuam na linha dentro dos grupos.
const ORIGIN_TAGS: [&str; 3] = ["fractured", "crafted", "desecrated"];

/// O título do grupo, com "3 de 3" em prefixos e sufixos quando a raridade tem limite.
fn group_head(dict: Dictionary, group: ModGroup, affixes: AffixCount) -> GroupHead {
    let (key, n) = match group {
        ModGroup::Item => ("", None),
        ModGroup::Enchant => ("price.group.enchant", None),
        ModGroup::Augment => ("price.group.augment", None),
        ModGroup::Implicit => ("price.group.implicit", None),
        ModGroup::Prefix => ("price.group.prefix", Some(affixes.prefixes)),
        ModGroup::Suffix => ("price.group.suffix", Some(affixes.suffixes)),
        ModGroup::Unique => ("price.group.unique", None),
        ModGroup::Explicit => ("price.group.explicit", None),
        ModGroup::Sanctum => ("price.group.sanctum", None),
        ModGroup::Skill => ("price.group.skill", None),
    };
    let count = match n {
        Some(n) if affixes.max > 0 => {
            dict.tp("price.group.count", &[("n", &n.to_string()), ("m", &affixes.max.to_string())])
        }
        _ => String::new(),
    };
    GroupHead { title: if key.is_empty() { String::new() } else { dict.t(key) }, count }
}

fn tag_key(tag: &str) -> Option<&'static str> {
    Some(match tag {
        "implicit" => "price.tag.implicit",
        "fractured" => "price.tag.fractured",
        "crafted" => "price.tag.crafted",
        "enchant" => "price.tag.enchant",
        "rune" => "pcheck.tag.rune",
        "desecrated" => "price.tag.desecrated",
        "sanctum" => "price.tag.sanctum",
        "skill" => "price.tag.skill",
        "pseudo" => "price.tag.pseudo",
        "explicit" => "price.tag.explicit",
        _ => return None,
    })
}

/// Um filtro mexido pelo jogador. Mexer no número liga o filtro, como no app em Electron.
fn edit(plan: &mut PricePlan, command: PriceCommand, item_rarity: &str, range: f64) {
    let f = &mut plan.filters;
    match command {
        PriceCommand::ToggleStat(i) => {
            if let Some(stat) = plan.stats.get_mut(i) {
                stat.enabled = !stat.enabled;
            }
        }
        PriceCommand::ResetRange(i) => {
            if let Some(stat) = plan.stats.get_mut(i) {
                if let Some(valor) = stat.value {
                    let (min, max) = price::with_range(valor, range, None);
                    (stat.min, stat.max) = (Some(min), max);
                }
            }
        }
        PriceCommand::ToggleNum(key) => {
            let filtro = key.of_mut(f);
            filtro.enabled = !filtro.enabled;
        }
        PriceCommand::Nudge(target, delta) => {
            let delta = f64::from(delta);
            match target {
                Target::StatMin(i) | Target::StatMax(i) => {
                    if let Some(stat) = plan.stats.get_mut(i) {
                        let campo = if matches!(target, Target::StatMin(_)) { &mut stat.min } else { &mut stat.max };
                        *campo = Some((campo.or(stat.value).unwrap_or(0.0) + delta).max(-9999.0));
                        stat.enabled = true;
                    }
                }
                Target::NumMin(key) | Target::NumMax(key) => {
                    let filtro = key.of_mut(f);
                    let campo = if matches!(target, Target::NumMin(_)) { &mut filtro.min } else { &mut filtro.max };
                    *campo = Some((campo.unwrap_or(0.0) + delta).max(0.0));
                    filtro.enabled = true;
                }
                Target::Quality => {}
            }
        }
        PriceCommand::Clear(target) => match target {
            Target::StatMin(i) | Target::StatMax(i) => {
                if let Some(stat) = plan.stats.get_mut(i) {
                    if matches!(target, Target::StatMin(_)) {
                        stat.min = None;
                    } else {
                        stat.max = None;
                    }
                }
            }
            Target::NumMin(key) => key.of_mut(f).min = None,
            Target::NumMax(key) => key.of_mut(f).max = None,
            Target::Quality => {}
        },
        PriceCommand::ByBase => f.by_base = !f.by_base,
        PriceCommand::Corrupted => f.corrupted = check::cycle_corrupted(f.corrupted),
        PriceCommand::Rarity => check::cycle_rarity(f, item_rarity),
        PriceCommand::NoMirrored => f.no_mirrored = !f.no_mirrored,
        PriceCommand::NoSanctified => f.no_sanctified = !f.no_sanctified,
        PriceCommand::Listed(value) if price::LISTED_OPTIONS.contains(&value.as_str()) => f.listed = value,
        PriceCommand::Currency(value) if price::CURRENCY_OPTIONS.contains(&value.as_str()) => f.currency = value,
        _ => {}
    }
}

// ── o campo de número ──

/// Quantos caracteres cabem no campo (o menos e a vírgula contam).
const TYPING_MAX: usize = 7;

/// O campo de número aberto: qual é, o que já foi digitado (com o ponto como separador; a vírgula só aparece na tela)
/// e se ainda é o valor de antes.
#[derive(Debug, Clone, PartialEq)]
struct Typing {
    target: Target,
    text: String,
    /// Recém-aberto: o texto é o valor de antes, e a primeira tecla o substitui (como num campo com tudo marcado).
    fresh: bool,
}

/// O que o campo deixa ao fechar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Typed {
    /// Nada novo: o valor de antes, intocado, ou um texto que não é número ("-", ",").
    Keep,
    Set(f64),
    /// Apagou tudo: o mesmo do botão direito.
    Clear,
}

impl Typing {
    fn new(target: Target, value: Option<f64>) -> Self {
        // O número como a janela o mostra, sem o separador de milhar.
        let text = value
            .filter(|v| v.is_finite())
            .map(|v| check::num(v, gde_core::UiLang::En).replace(',', ""))
            .unwrap_or_default();
        Self { target, fresh: !text.is_empty(), text }
    }

    /// Uma tecla. `Some(true)` = confirmar (Enter), `Some(false)` = desistir (Esc), `None` = o campo continua aberto.
    fn key(&mut self, key: TypeKey) -> Option<bool> {
        let fresh = std::mem::replace(&mut self.fresh, false);
        match key {
            TypeKey::Enter => {
                self.fresh = fresh;
                return Some(true);
            }
            TypeKey::Escape => return Some(false),
            TypeKey::Backspace if fresh => self.text.clear(),
            TypeKey::Backspace => {
                self.text.pop();
            }
            other => {
                if fresh {
                    self.text.clear();
                }
                let room = self.text.len() < TYPING_MAX;
                let signed = matches!(self.target, Target::StatMin(_) | Target::StatMax(_));
                match other {
                    TypeKey::Digit(digit) if room && digit <= 9 => self.text.push(char::from(b'0' + digit)),
                    TypeKey::Decimal if room && !self.text.contains('.') => {
                        if matches!(self.text.as_str(), "" | "-") {
                            self.text.push('0');
                        }
                        self.text.push('.');
                    }
                    // Só o modificador tem número negativo ("reduced"); o nível, a qualidade e os soquetes, não.
                    TypeKey::Minus if signed && self.text.is_empty() => self.text.push('-'),
                    _ => {}
                }
            }
        }
        None
    }

    fn result(&self) -> Typed {
        if self.fresh {
            return Typed::Keep;
        }
        if self.text.is_empty() {
            return Typed::Clear;
        }
        self.text.parse::<f64>().ok().filter(|v| v.is_finite()).map_or(Typed::Keep, Typed::Set)
    }

    fn view(&self, lang: gde_core::UiLang) -> TypingView {
        let text = match lang {
            gde_core::UiLang::PtBr => self.text.replace('.', ","),
            gde_core::UiLang::En => self.text.clone(),
        };
        TypingView { target: self.target, text, fresh: self.fresh }
    }
}

/// O número de um campo como a janela o mostra. `None` = este campo não existe; `Some(None)` = existe e está vazio.
fn number_of(check: &Check, target: Target) -> Option<Option<f64>> {
    let plan = check.plan.as_ref().filter(|plan| plan.mode == PriceMode::Search)?;
    let stat = |i: usize| plan.stats.get(i).filter(|stat| stat.value.is_some());
    Some(match target {
        Target::StatMin(i) => stat(i)?.min,
        Target::StatMax(i) => stat(i)?.max,
        Target::NumMin(key) => key.of(&plan.filters).min,
        Target::NumMax(key) => key.of(&plan.filters).max,
        Target::Quality => Some(plan.sim_quality.unwrap_or(plan.item_quality)),
    })
}

/// Fecha o campo aberto, se houver, e leva o que foi digitado ao filtro. Como mexer na roda: o filtro liga, e o
/// "Pesquisar" chama.
fn finish_typing(check: &mut Check, range: f64) {
    let Some(typing) = check.typing.take() else { return };
    let value = match typing.result() {
        Typed::Keep => return,
        Typed::Set(value) => Some(value),
        Typed::Clear => None,
    };
    match typing.target {
        Target::Quality => {
            if let (Some(plan), Some(item)) = (&check.plan, &check.item) {
                check.plan = Some(price::apply_quality(plan, item, value.map(|q| q.clamp(0.0, 30.0)), range));
            }
        }
        target => {
            let Some(plan) = &mut check.plan else { return };
            match value {
                Some(value) => set_number(plan, target, value),
                None => edit(plan, PriceCommand::Clear(target), "", range),
            }
        }
    }
    check.dirty = true;
}

/// O número digitado num filtro. Ligar o filtro é o mesmo que a roda faz.
fn set_number(plan: &mut PricePlan, target: Target, value: f64) {
    match target {
        Target::StatMin(i) | Target::StatMax(i) => {
            if let Some(stat) = plan.stats.get_mut(i) {
                let campo = if matches!(target, Target::StatMin(_)) { &mut stat.min } else { &mut stat.max };
                *campo = Some(value.max(-9999.0));
                stat.enabled = true;
            }
        }
        Target::NumMin(key) | Target::NumMax(key) => {
            let filtro = key.of_mut(&mut plan.filters);
            let campo = if matches!(target, Target::NumMin(_)) { &mut filtro.min } else { &mut filtro.max };
            *campo = Some(value.max(0.0));
            filtro.enabled = true;
        }
        Target::Quality => {}
    }
}

/// Um nome do jogo (item, base, único, gema, moeda) no idioma do jogo: o oficial do PoE2DB. O plano guarda tudo em
/// inglês, porque é o que vai para o site; a tradução é só do que aparece. Nome que o PoE2DB não tem (o nome
/// aleatório de um raro, que já vem no idioma em que foi copiado) fica como está.
fn game_label(game: GameView<'_>, english: &str) -> String {
    game.game_name(english, None)
}

/// O texto de um filtro no português do jogo: o modificador pela frase oficial ([`item_lang::stat_line_pt`]), a
/// propriedade pelo rótulo do cliente em português (`Escudo de Energia: 600`). O que não acha fica em inglês, como
/// o plano guarda (o "DPS" das armas, que é conta do app e não texto do jogo, por exemplo).
fn stat_text_pt(stat: &StatFilter, texts: Option<&StatTexts>) -> String {
    let translated = match stat.kind {
        StatKind::Prop | StatKind::Map => stat.text.split_once(": ").and_then(|(label, value)| {
            // O filtro do waystone encurta "Monster Pack Size" para "Pack Size".
            let pt = item_lang::pt_label(label).or_else(|| item_lang::pt_label(&format!("Monster {label}")))?;
            Some(format!("{pt}: {value}"))
        }),
        StatKind::Stat => item_lang::stat_line_pt(&stat.text, &stat.trade_id, texts.unwrap_or(&StatTexts::new())),
    };
    translated.unwrap_or_else(|| stat.text.clone())
}

/// A classe do item no idioma do jogo. O plano a guarda no singular (`Body Armour`); o PoE2DB tem a do jogo, no plural
/// (`Body Armours` = Peitorais). O que não é classe (a base, nos únicos) cai no [`game_label`].
fn class_label(game: GameView<'_>, class: &str) -> String {
    if game.names == GameNames::En {
        return class.to_owned();
    }
    game.data
        .pt_name(class, Some(NameKind::Classes))
        .or_else(|| game.data.pt_name(&format!("{class}s"), Some(NameKind::Classes)))
        .map_or_else(|| game_label(game, class), str::to_owned)
}

fn plan_view(
    plan: &PricePlan,
    check: &Check,
    dict: Dictionary,
    values: &CurrencyValues,
    core: CoreCurrency,
    game: GameView<'_>,
    augments: &[price::Augment],
) -> PlanView {
    let f = &plan.filters;
    let lang = game.lang;
    let subtitle = match (plan.subtitle.is_empty(), plan.subtitle_level) {
        (true, Some(n)) => dict.tp("price.gemLevelN", &[("n", &n.to_string())]),
        _ => game_label(game, &plan.subtitle),
    };
    let category = if plan.can_toggle_base {
        if f.by_base {
            game_label(game, plan.base_type.as_deref().unwrap_or_default())
        } else {
            format!("{}: {}", dict.t("price.category"), class_label(game, &plan.category_label))
        }
    } else if plan.is_waystone || plan.gem.is_some() {
        format!("{}: {}", dict.t("price.category"), class_label(game, &plan.fixed_label))
    } else {
        class_label(game, &plan.fixed_label)
    };
    // Item com prefixo ou sufixo: a lista vira um grupo por tipo, na ordem do jogo (proposta A do canvas "Janela de
    // preço", 03/12/2026). Sem eles (único, item normal, texto básico), fica a lista de sempre.
    let grouped = plan.stats.iter().any(|s| matches!(s.group, ModGroup::Prefix | ModGroup::Suffix));
    let mut shown: Vec<(usize, &StatFilter)> =
        plan.stats.iter().enumerate().filter(|(_, s)| check.show_hidden || !s.hidden).collect();
    if grouped {
        // Estável: dentro do grupo, a ordem do item.
        shown.sort_by_key(|(_, s)| s.group);
    }
    let mut above: Option<&StatFilter> = None;
    let mut stats: Vec<StatView> = Vec::with_capacity(shown.len());
    for (index, s) in shown {
        let in_group = grouped && s.group != ModGroup::Item;
        let head = (in_group && above.is_none_or(|a| a.group != s.group)).then(|| group_head(dict, s.group, plan.affixes));
        let joined = in_group && s.source.is_some() && above.is_some_and(|a| a.group == s.group && a.source == s.source);
        // Dentro do grupo, o tipo já está no título: a linha só diz a origem (trincado, refinado, profanado).
        let tag = if s.tag == "property" || (in_group && !ORIGIN_TAGS.contains(&s.tag.as_str())) {
            String::new()
        } else {
            tag_key(&s.tag).map(|k| dict.t(k)).unwrap_or_default()
        };
        stats.push(StatView {
            index,
            text: s.text.clone(),
            tag,
            tier: s.tier,
            enabled: s.enabled,
            editable: s.value.is_some(),
            min: s.min,
            max: s.max,
            pseudo: s.tag == "pseudo",
            hidden: s.hidden,
            head,
            joined,
        });
        above = Some(s);
    }
    let can_quality = plan.stats.iter().any(|s| {
        s.kind == StatKind::Prop && s.prop_key.as_deref().is_some_and(|k| ["ar", "ev", "es", "pdps"].contains(&k))
    });
    let reference = check.reference.as_ref().map(|r| {
        let money = |div: f64| check::format_div(Some(div), core, values, lang);
        let stack = plan.bulk.as_ref().map(|b| b.stack).filter(|n| *n > 1).map(|n| {
            format!("{}: {}", dict.tp("price.stackTotal", &[("n", &n.to_string())]), money(r.div * f64::from(n)))
        });
        RefView {
            value: money(r.div),
            stack,
            change: r.change,
            change_text: r
                .change
                .map(|c| format!("{}{}%", if c > 0.0 { "+" } else { "" }, check::num(c, lang)))
                .unwrap_or_default(),
            spark: check::spark_points(&r.spark),
            related: r.related.iter().map(|x| (x.name.clone(), money(x.div), None)).collect(),
            has_url: !r.url.is_empty(),
            money: None,
            listings: r.listings.map(|n| dict.tp("price.ninjaListings", &[("n", &n.to_string())])),
        }
    });
    // O não identificado: cada único possível com o preço do poe.ninja, quando ele tem.
    let corrupted = check.item.as_ref().is_some_and(|item| item.corrupted);
    let candidate = |name: &String| {
        let label = game_label(game, name);
        let base = plan.base_type.as_deref().unwrap_or_default();
        let line = check.uniques.as_deref().and_then(|lines| check::unique_line(lines, name, base, corrupted));
        let label = match line {
            Some(line) => format!("{label} · {}", check::format_div(Some(line.value), core, values, lang)),
            None => label,
        };
        (name.clone(), label)
    };
    PlanView {
        title: game_label(game, &plan.title),
        subtitle,
        rarity: plan.rarity.clone(),
        mode: if plan.mode == PriceMode::Bulk { Mode::Bulk } else { Mode::Search },
        icon: None,
        reason: plan
            .reason
            .as_ref()
            .filter(|_| plan.mode == PriceMode::Search)
            .map(|key| {
                let class = plan.reason_arg.as_deref().filter(|c| *c != "?").map(|c| class_label(game, c));
                dict.tp(key, &[("cls", class.as_deref().unwrap_or("?"))])
            }),
        category,
        can_toggle_base: plan.can_toggle_base,
        corrupted: f.corrupted,
        flags: check::show_flags(plan),
        rarity_filter: f.rarity_enabled.then_some(f.rarity),
        no_mirrored: f.no_mirrored,
        no_sanctified: f.no_sanctified,
        chips: check::num_chips(plan)
            .into_iter()
            .map(|chip| {
                let filtro = chip.key.of(f);
                ChipView {
                    key: chip.key,
                    enabled: filtro.enabled,
                    min: filtro.min,
                    max: filtro.max,
                    show_min: !chip.max_only,
                    show_max: chip.max || chip.max_only,
                }
            })
            .collect(),
        enabled_count: plan.stats.iter().filter(|s| s.enabled).count(),
        total_count: plan.stats.len(),
        candidates: plan.candidates.iter().map(candidate).collect(),
        quick: check.quick,
        ninja_wait: check.quick && check.uniques_wait.is_some(),
        fit_note: (check.trimmed > 0).then(|| dict.tp("price.fit", &[("n", &check.trimmed.to_string())])),
        ninja_note: match (check.ninja_note, &check.reference) {
            (Some(key), _) => Some(dict.t(key)),
            // O preço que o poe.ninja tem é o do único sem corrupção.
            (None, Some(r)) if check.ninja_kind.is_some() && corrupted && !r.corrupted => Some(dict.t("price.ninjaCorrupted")),
            _ => None,
        },
        quality: can_quality.then(|| (plan.sim_quality.unwrap_or(plan.item_quality), plan.sim_quality.map(|_| plan.item_quality))),
        stats,
        hidden_count: plan.stats.iter().filter(|s| s.hidden).count(),
        show_hidden: check.show_hidden,
        collapsed: check.collapsed,
        unmatched: plan.unmatched.len(),
        listed: f.listed.clone(),
        currency: f.currency.clone(),
        listing: check.listing,
        dropdown: check.dropdown,
        typing: check.typing.as_ref().map(|typing| typing.view(lang)),
        reference,
        aug: plan.aug_category.as_ref().filter(|_| plan.sockets_empty > 0).map(|category| AugView {
            empty: plan.sockets_empty,
            open: check.aug_open,
            kind: check.aug_kind.clone(),
            picked: check.aug_picked.clone(),
            rows: if check.aug_open {
                check::aug_rows(augments, category, plan.sockets_empty, &check.aug_kind)
                    .into_iter()
                    .map(|row| (row.name, row.text))
                    .collect()
            } else {
                Vec::new()
            },
        }),
    }
}

/// A chave do nome de uma opção de "anunciado".
pub fn listed_key(value: &str) -> String {
    format!("price.listed.{}", if value.is_empty() { "any" } else { value })
}

/// A chave do nome de uma moeda do filtro.
pub fn currency_key(value: &str) -> String {
    format!("price.currency.{}", if value.is_empty() { "any" } else { value })
}

/// A chave do tipo de anúncio.
pub const fn listing_key(listing: Listing) -> &'static str {
    match listing {
        Listing::Securable => "price.listing.securable",
        Listing::Available => "price.listing.available",
        Listing::Online => "price.listing.online",
        Listing::Any => "price.listing.any",
    }
}

/// A chave do nome do chip.
pub const fn chip_key(key: NumKey) -> &'static str {
    key.label()
}

#[cfg(test)]
mod testes {
    use super::*;

    use std::sync::Mutex;
    use std::time::Duration;

    use gde_core::config::GameNames;
    use gde_core::UiLang;
    use gde_core::overlay::{Point, Screen};
    use gde_net::{ExchangeResult, Leagues, NinjaLine, NinjaPrices, NinjaUnique, NinjaUniques, SearchResult, TradeData};
    use serde_json::json;

    const ARMADURA: &str = include_str!("../../gde-core/tests/itens/armadura-rara-pain-guardian.txt");
    const LIGA: &str = "Fate of the Vaal";

    /// O site de mentira: responde com JSON pequeno escrito aqui, e anota o que pediram.
    #[derive(Default)]
    struct Site {
        pedidos: Mutex<Vec<String>>,
        /// Quantos anúncios a busca acha.
        achados: usize,
        /// A busca falha com este erro.
        falha_busca: Mutex<Option<NetError>>,
        /// As listas do site falham.
        sem_dados: bool,
        /// Os únicos do poe.ninja (de qualquer página), e se o pedido deles falha.
        unicos: Vec<NinjaUnique>,
        unicos_falham: bool,
        /// Outras listas do site, no lugar das de sempre.
        listas: Option<TradeData>,
        /// O corpo de cada busca que chegou.
        corpos: Mutex<Vec<Value>>,
        /// A nota de complexidade que o site devolve na busca (`None` = não devolve).
        nota: Option<u32>,
    }

    impl Site {
        fn com(achados: usize) -> Self {
            Self { achados, ..Default::default() }
        }

        fn anota(&self, pedido: String) {
            self.pedidos.lock().unwrap().push(pedido);
        }

        fn pedidos(&self) -> Vec<String> {
            self.pedidos.lock().unwrap().clone()
        }
    }

    fn listas() -> TradeData {
        TradeData {
            stats: json!([
                { "id": "explicit", "label": "Explicit", "entries": [
                    { "id": "explicit.life", "text": "+# to maximum Life", "type": "explicit" },
                    { "id": "explicit.es", "text": "+# to maximum Energy Shield", "type": "explicit" },
                    { "id": "explicit.esinc", "text": "#% increased Energy Shield", "type": "explicit" }
                ]},
                { "id": "pseudo", "label": "Pseudo", "entries": [
                    { "id": "pseudo.pseudo_total_life", "text": "+# total maximum Life", "type": "pseudo" }
                ]}
            ]),
            items: json!([{ "entries": [{ "name": "Headhunter", "type": "Leather Belt", "flags": { "unique": true } }] }]),
            statics: json!([{ "id": "Currency", "label": "Currency", "entries": [
                { "id": "exalted", "text": "Exalted Orb", "image": "/ex.png" },
                { "id": "divine", "text": "Divine Orb" },
                { "id": "chaos", "text": "Chaos Orb" },
                { "id": "swift-alloy", "text": "Swift Alloy" }
            ]}]),
        }
    }

    /// As mesmas listas, como o site em português escreve (mesmos ids; o total "pseudo" é só do site).
    fn listas_pt() -> TradeData {
        TradeData {
            stats: json!([
                { "id": "explicit", "label": "Explícito", "entries": [
                    { "id": "explicit.life", "text": "+# de vida máxima", "type": "explicit" },
                    { "id": "explicit.es", "text": "+# de escudo de energia máximo", "type": "explicit" },
                    { "id": "explicit.esinc", "text": "Escudo de energia aumentado em #%", "type": "explicit" }
                ]},
                { "id": "pseudo", "label": "Pseudo", "entries": [
                    { "id": "pseudo.pseudo_total_life", "text": "+# total de Vida máxima", "type": "pseudo" }
                ]}
            ]),
            ..listas()
        }
    }

    impl TradeApi for Site {
        fn leagues(&self) -> Result<Leagues, NetError> {
            self.anota("ligas".into());
            Ok(Leagues { list: Vec::new(), suggested: LIGA.into() })
        }
        fn data(&self) -> Result<Arc<TradeData>, NetError> {
            self.anota("listas".into());
            if self.sem_dados {
                return Err(NetError::new(NetErrorKind::NotReady));
            }
            Ok(Arc::new(self.listas.clone().unwrap_or_else(listas)))
        }
        fn stats_pt(&self) -> Result<Arc<TradeData>, NetError> {
            self.anota("listas-pt".into());
            Ok(Arc::new(listas_pt()))
        }
        fn search(&self, league: &str, query: &Value) -> Result<SearchResult, NetError> {
            self.anota(format!("busca {league} {}", query["query"]["stats"][0]["filters"].as_array().map_or(0, Vec::len)));
            self.corpos.lock().unwrap().push(query.clone());
            if let Some(err) = self.falha_busca.lock().unwrap().take() {
                return Err(err);
            }
            let result = (0..self.achados).map(|i| format!("id{i}")).collect();
            Ok(SearchResult { id: "Q1w2".into(), result, total: self.achados as u64 * 3, inexact: false, complexity: self.nota })
        }
        fn fetch_listings(&self, ids: &[String], query_id: &str) -> Result<Vec<Value>, NetError> {
            self.anota(format!("anúncios {} {query_id}", ids.len()));
            Ok(ids
                .iter()
                .enumerate()
                .map(|(i, id)| {
                    json!({
                        "id": id,
                        "listing": {
                            "indexed": "2026-12-02T11:00:00Z",
                            "price": { "amount": 1 + i, "currency": "exalted" },
                            "account": { "name": format!("conta{id}"), "online": {} }
                        },
                        "item": { "name": "Pain Guardian", "typeLine": "Sacramental Robe", "frameType": 2, "ilvl": 79 }
                    })
                })
                .collect())
        }
        fn exchange(&self, league: &str, query: &Value) -> Result<ExchangeResult, NetError> {
            self.anota(format!("câmbio {league} {}", query["query"]["want"][0].as_str().unwrap_or_default()));
            let oferta = |moeda: &str, paga: f64| {
                json!({ "listing": {
                    "indexed": "2026-12-02T10:00:00Z",
                    "account": { "name": "v", "online": {} },
                    "offers": [{ "exchange": { "currency": moeda, "amount": paga }, "item": { "amount": 1, "stock": 9 } }]
                }})
            };
            Ok(ExchangeResult { id: "Ex9".into(), total: 2, result: vec![oferta("chaos", 3.0), oferta("exalted", 2.0)] })
        }
        fn ninja(&self, league: &str, kind: &str) -> Result<Option<NinjaPrices>, NetError> {
            self.anota(format!("ninja {league} {kind}"));
            let linha = |nome: &str, valor: f64| NinjaLine { name: nome.into(), value: valor, details_id: nome.to_lowercase(), ..Default::default() };
            let mut lines = std::collections::BTreeMap::new();
            lines.insert("exalted".to_owned(), linha("Exalted Orb", 0.01));
            lines.insert("chaos".to_owned(), linha("Chaos Orb", 0.04));
            lines.insert("swift-alloy".to_owned(), linha("Swift Alloy", 0.02));
            let mut rates = std::collections::BTreeMap::new();
            rates.insert("exalted".to_owned(), 100.0);
            Ok(Some(NinjaPrices { rates, primary: "divine".into(), lines, fetched_at: 0 }))
        }
        fn ninja_uniques(&self, league: &str, kind: &str) -> Result<Option<NinjaUniques>, NetError> {
            self.anota(format!("únicos {league} {kind}"));
            if self.unicos_falham {
                return Err(NetError::new(NetErrorKind::Offline));
            }
            Ok(Some(NinjaUniques { lines: self.unicos.clone(), fetched_at: 0 }))
        }
    }

    const ELMO: &str = include_str!("../../gde-core/tests/itens/elmo-unico-ironride.txt");
    const CINTO_NAO_IDENTIFICADO: &str =
        "Item Class: Belts\nRarity: Unique\nLeather Belt\n--------\nItem Level: 80\n--------\nUnidentified\n";

    /// O site com o elmo Ironride (o item de teste, corrompido) e o Headhunter no poe.ninja.
    fn com_unicos(achados: usize) -> Site {
        let ironride = NinjaUnique {
            name: "Ironride".into(),
            base: "Visored Helm".into(),
            value: 2.5,
            change: Some(40.0),
            listings: Some(22),
            details_id: "ironride-visored-helm".into(),
            spark: vec![None, Some(0.0), Some(12.0), Some(40.0)],
            ..Default::default()
        };
        let headhunter = NinjaUnique { name: "Headhunter".into(), base: "Leather Belt".into(), value: 120.0, ..Default::default() };
        Site { achados, unicos: vec![ironride, headhunter], ..Default::default() }
    }

    fn texto(cfg: &AppConfig, chave: &str) -> String {
        Dictionary::new(cfg.ui.lang).with_game(cfg.ui.game_names).t(chave)
    }

    /// O Ctrl+Alt+D num único: o preço do poe.ninja, sem buscar no site. O clique nele abre a página do único; o
    /// Pesquisar busca no site, e o preço fica em cima, como referência.
    #[test]
    fn o_ctrl_alt_d_num_unico_mostra_o_preco_do_poe_ninja() {
        let (site, cfg) = (com_unicos(3), config());
        let mut state = State::default();
        let efeitos = abre(&mut state, &site, &cfg, ELMO, false);
        assert_eq!(
            site.pedidos(),
            ["listas", "ligas", &format!("ninja {LIGA} Currency"), &format!("únicos {LIGA} UniqueArmours")],
            "sem busca no site"
        );
        assert!(!efeitos.contains(&Effect::Run(JobTag::Search)));
        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert!(plano.quick && !plano.ninja_wait);
        let r = plano.reference.as_ref().expect("o preço do poe.ninja");
        let quantia = r.money.as_ref().unwrap();
        assert_eq!((quantia.amount.as_str(), quantia.currency.as_str()), ("2,5", "Divine Orb"));
        assert_eq!(quantia.icon.as_deref(), Some("icons/ninja/currency-divine.webp"));
        assert_eq!((r.listings.as_deref(), r.change_text.as_str(), r.spark.len()), (Some("~22 à venda"), "+40%", 3));
        // O elmo de teste é corrompido, e o poe.ninja só tem o preço sem corrupção.
        assert_eq!(plano.ninja_note.as_deref(), Some(texto(&cfg, "price.ninjaCorrupted").as_str()));
        assert!(v.result.rows.is_empty() && !v.result.busy && !v.result.can_open_site && !v.result.empty);

        let efeitos = state.update(Message::Command(PriceCommand::OpenNinja), &cfg);
        let pagina = "https://poe.ninja/poe2/economy/fateofthevaal/unique-armours/ironride-visored-helm";
        assert_eq!(efeitos, [Effect::Open(pagina.into())]);

        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert!(!plano.quick);
        assert_eq!(v.result.rows.len(), 3);
        assert_eq!(plano.reference.as_ref().unwrap().value, "2,5 div", "o preço fica, como referência");
        assert_eq!(site.pedidos().iter().filter(|p| p.starts_with("únicos")).count(), 1, "os únicos não vêm de novo");
        assert!(site.pedidos().iter().any(|p| p.starts_with(&format!("busca {LIGA}"))));
    }

    /// O Ctrl+D num único: a busca de sempre, para editar os filtros, com o preço do poe.ninja em cima.
    #[test]
    fn o_ctrl_d_num_unico_busca_com_o_poe_ninja_em_cima() {
        let (site, cfg) = (com_unicos(2), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ELMO, true);
        assert!(site.pedidos().iter().any(|p| p.starts_with("busca")), "{:?}", site.pedidos());
        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert!(!plano.quick);
        assert_eq!(v.result.rows.len(), 2);
        let r = plano.reference.as_ref().unwrap();
        assert_eq!((r.value.as_str(), r.listings.as_deref()), ("2,5 div", Some("~22 à venda")));
        assert!(r.money.is_some() && plano.ninja_note.is_some(), "o aviso do corrompido também aparece");
    }

    /// Sem o único no poe.ninja, ou sem resposta dele, o Ctrl+Alt+D busca no site, como antes, e diz por quê.
    #[test]
    fn sem_o_poe_ninja_o_ctrl_alt_d_busca_no_site() {
        let cfg = config();
        let site = Site::com(2);
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ELMO, false);
        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert!(!plano.quick && plano.reference.is_none());
        assert_eq!(plano.ninja_note.as_deref(), Some(texto(&cfg, "price.ninjaMissing").as_str()));
        assert_eq!(v.result.rows.len(), 2);

        let site = Site { achados: 1, unicos_falham: true, ..Default::default() };
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ELMO, false);
        let v = quadro(&state, &cfg);
        assert_eq!(v.plan.unwrap().ninja_note.as_deref(), Some(texto(&cfg, "price.ninjaFailed").as_str()));
        assert_eq!(v.result.rows.len(), 1);

        // A thread que cai no meio do pedido dos únicos: o mesmo.
        let site = com_unicos(2);
        let mut state = State::default();
        let ask = Ask { text: ELMO.into(), locked: false, spot: lugar(), blocked: false };
        let mut efeitos = state.start(ask, &cfg, &ReverseNames::default(), Instant::now());
        for job in state.take_jobs() {
            efeitos.extend(state.update(run(job, &site), &cfg));
        }
        for job in state.take_jobs() {
            let resposta = match job {
                Job::Uniques { .. } => Message::Lost(token_of(&job)),
                _ => run(job, &site),
            };
            efeitos.extend(state.update(resposta, &cfg));
        }
        roda(&mut state, &site, &cfg, efeitos);
        let v = quadro(&state, &cfg);
        assert_eq!(v.plan.unwrap().ninja_note.as_deref(), Some(texto(&cfg, "price.ninjaFailed").as_str()));
        assert_eq!(v.result.rows.len(), 2);
    }

    /// O único não identificado no Ctrl+Alt+D: cada possível com o preço do poe.ninja; escolher mostra o dele, sem
    /// buscar no site. No Ctrl+D, escolher busca, como antes.
    #[test]
    fn o_unico_nao_identificado_mostra_o_preco_de_cada_possivel() {
        let (site, cfg) = (com_unicos(2), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, CINTO_NAO_IDENTIFICADO, false);
        assert!(!site.pedidos().iter().any(|p| p.starts_with("busca")), "{:?}", site.pedidos());
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert!(plano.quick && plano.reference.is_none());
        assert_eq!(plano.candidates, [("Headhunter".to_owned(), "Headhunter · 120 div".to_owned())]);
        let efeitos = state.update(Message::Command(PriceCommand::PickUnique("Headhunter".into())), &cfg);
        assert!(efeitos.is_empty() && state.take_jobs().is_empty(), "escolher não busca no site");
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert!(plano.quick && plano.ninja_note.is_none());
        assert_eq!(plano.reference.unwrap().value, "120 div");

        let mut state = State::default();
        abre(&mut state, &site, &cfg, CINTO_NAO_IDENTIFICADO, true);
        let antes = site.pedidos().len();
        let efeitos = state.update(Message::Command(PriceCommand::PickUnique("Headhunter".into())), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        assert!(site.pedidos()[antes..].iter().any(|p| p.starts_with("busca")));
        let v = quadro(&state, &cfg);
        assert!(!v.plan.as_ref().unwrap().quick);
        assert_eq!(v.plan.unwrap().reference.unwrap().value, "120 div");
    }

    fn config() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    fn lugar() -> Spot {
        Spot { monitor: "DP-1".into(), screen: Screen::new(1920, 1080), scale: 1.0, cursor: Point { x: 1500, y: 500 } }
    }

    /// Roda os pedidos como o app, um atrás do outro, até a rede parar de ser chamada.
    fn roda(state: &mut State, site: &dyn TradeApi, cfg: &AppConfig, mut effects: Vec<Effect>) -> Vec<Effect> {
        loop {
            let jobs = state.take_jobs();
            if jobs.is_empty() {
                return effects;
            }
            for job in jobs {
                let answer = run(job, site);
                effects.extend(state.update(answer, cfg));
            }
        }
    }

    fn abre(state: &mut State, site: &dyn TradeApi, cfg: &AppConfig, text: &str, locked: bool) -> Vec<Effect> {
        let ask = Ask { text: text.into(), locked, spot: lugar(), blocked: false };
        let first = state.start(ask, cfg, &ReverseNames::default(), Instant::now());
        roda(state, site, cfg, first)
    }

    /// Os dados do jogo de verdade (ícones e nomes em português), os mesmos que o app passa.
    fn dados() -> &'static GameData {
        static DADOS: std::sync::LazyLock<GameData> =
            std::sync::LazyLock::new(|| GameData::load().expect("os dados embutidos abrem"));
        &DADOS
    }

    fn quadro(state: &State, cfg: &AppConfig) -> PriceView {
        let agora = gde_core::price::check::iso_ms("2026-12-02T12:00:00Z").unwrap();
        state.frame(cfg, dados(), agora).expect("a janela está à vista").view
    }

    /// O caminho inteiro de um raro: as listas e a liga, o câmbio de moedas junto com a busca, e as duas páginas
    /// de anúncios — na ordem, sem pedido a mais.
    #[test]
    fn o_raro_busca_e_mostra_os_anuncios() {
        let (site, cfg) = (Site::com(15), config());
        let mut state = State::default();
        let efeitos = abre(&mut state, &site, &cfg, ARMADURA, false);
        assert_eq!(
            site.pedidos(),
            [
                "listas",
                "ligas",
                format!("ninja {LIGA} Currency").as_str(),
                site.pedidos()[3].as_str(),
                "anúncios 10 Q1w2",
                "anúncios 5 Q1w2"
            ]
        );
        assert!(site.pedidos()[3].starts_with(&format!("busca {LIGA}")), "{:?}", site.pedidos());
        let tags: Vec<&JobTag> = efeitos.iter().filter_map(|e| match e { Effect::Run(tag) => Some(tag), _ => None }).collect();
        assert_eq!(tags, [&JobTag::Prepare, &JobTag::Currency, &JobTag::Search, &JobTag::Fetch, &JobTag::Fetch]);

        let v = quadro(&state, &cfg);
        assert_eq!(v.league, LIGA);
        assert!(v.note.is_none());
        let plano = v.plan.as_ref().unwrap();
        assert_eq!((plano.title.as_str(), plano.subtitle.as_str()), ("Pain Guardian", "Sacramental Robe"));
        assert_eq!(plano.mode, Mode::Search);
        assert_eq!(v.result.total, 45);
        assert_eq!(v.result.rows.len(), 15);
        assert!(!v.result.busy && !v.result.empty && v.result.can_open_site);
        // O câmbio chegou: 1 exalted = 0,01 div = 1 ex (moeda núcleo), e a estimativa dos raros aparece.
        let r = &v.result.rows[0];
        assert_eq!((r.price.as_str(), r.currency.as_str(), r.ago.as_str()), ("1", "Exalted Orb", "há 1 h"));
        assert_eq!(r.icon.as_deref(), Some("icons/ninja/currency-exalted.webp"), "o ícone da moeda vai junto");
        assert!(r.tip.is_some());
        let estimativa = v.result.estimate.as_ref().unwrap();
        let quantia = |m: &MoneyView| (m.amount.clone(), m.currency.clone());
        assert_eq!(quantia(&estimativa.low), ("1".to_owned(), "Exalted Orb".to_owned()));
        assert_eq!(quantia(&estimativa.mid), ("6".to_owned(), "Exalted Orb".to_owned()));
        assert_eq!(estimativa.mid.icon.as_deref(), Some("icons/ninja/currency-exalted.webp"), "a moeda vem com o ícone");
        assert!((0.0..=1.0).contains(&estimativa.at), "o ponto da faixa fica entre as pontas: {}", estimativa.at);
        assert!(v.result.summary.is_none(), "o raro já tem a estimativa");
        // Vendedor só com o ajuste.
        assert!(r.seller.is_none() && !v.result.seller_col);
        let mut com_vendedor = cfg.clone();
        com_vendedor.price.show_seller = true;
        let agora = gde_core::price::check::iso_ms("2026-12-02T12:00:00Z").unwrap();
        let v = state.frame(&com_vendedor, dados(), agora).unwrap().view;
        assert_eq!(v.result.rows[0].seller.as_deref(), Some("contaid0"));
        // O nome da moeda segue o idioma do jogo, não o da interface.
        let mut em_portugues = cfg.clone();
        em_portugues.ui.game_names = GameNames::Pt;
        let v = state.frame(&em_portugues, dados(), agora).unwrap().view;
        assert_eq!(v.result.rows[0].currency, "Orbe Exaltado");
        let mut em_ingles = em_portugues.clone();
        (em_ingles.ui.lang, em_ingles.ui.game_names) = (UiLang::En, GameNames::En);
        assert_eq!(state.frame(&em_ingles, dados(), agora).unwrap().view.result.rows[0].currency, "Exalted Orb");
    }

    /// A segunda checagem já tem as listas, a liga e o câmbio: só a busca e os anúncios saem.
    #[test]
    fn a_segunda_checagem_nao_baixa_tudo_de_novo() {
        let (site, cfg) = (Site::com(3), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let antes = site.pedidos().len();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let depois: Vec<String> = site.pedidos().split_off(antes);
        assert_eq!(depois.len(), 2, "{depois:?}");
        assert!(depois[0].starts_with("busca") && depois[1] == "anúncios 3 Q1w2");
        assert!(state.is_locked());
    }

    #[test]
    fn a_liga_do_ajuste_vence_a_sugerida() {
        let (site, mut cfg) = (Site::com(1), config());
        cfg.price.league = "Standard".into();
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        assert!(!site.pedidos().contains(&"ligas".to_owned()));
        assert!(site.pedidos().iter().any(|p| p.starts_with("busca Standard")));
        // Voltou para "Automática": a sugerida de novo.
        cfg.price.league.clear();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        assert!(site.pedidos().contains(&"ligas".to_owned()));
        assert_eq!(quadro(&state, &cfg).league, LIGA);
    }

    /// O limite do site: o erro aparece com os segundos, a janela não fica presa, e "Pesquisar" tenta de novo.
    #[test]
    fn o_limite_do_site_aparece_com_os_segundos_e_da_para_tentar_de_novo() {
        let (site, cfg) = (Site::com(2), config());
        *site.falha_busca.lock().unwrap() = Some(NetError::retry_in(NetErrorKind::RateLimited, 30));
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let v = quadro(&state, &cfg);
        let dict = Dictionary::new(UiLang::PtBr);
        let esperado = net_text(&NetError::retry_in(NetErrorKind::RateLimited, 30), dict);
        assert_eq!(v.result.error.as_deref(), Some(esperado.as_str()));
        assert!(!v.result.busy && !v.result.empty, "erro não é 'nada encontrado'");
        assert!(v.result.rows.is_empty());

        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        assert_eq!(efeitos, [Effect::Run(JobTag::Search)]);
        roda(&mut state, &site, &cfg, efeitos);
        let v = quadro(&state, &cfg);
        assert!(v.result.error.is_none());
        assert_eq!(v.result.rows.len(), 2);
    }

    #[test]
    fn o_texto_do_erro_traz_os_segundos() {
        let dict = Dictionary::new(UiLang::PtBr);
        // A frase vem da outra frente (net.err.*); o número entra no lugar de {n}, se a frase tiver.
        let err = NetError::retry_in(NetErrorKind::MustWait, 12);
        assert!(net_text(&err, dict).contains("12"), "{}", net_text(&err, dict));
        let site = NetError::new(NetErrorKind::Site("Query is too complex".into()));
        assert!(net_text(&site, dict).contains("Query is too complex"));
        // A resposta fora do comum mostra o código: antes saía "({code})".
        let status = net_text(&NetError::new(NetErrorKind::Status(502)), dict);
        assert!(status.contains("502") && !status.contains('{'), "{status}");
    }

    #[test]
    fn sem_as_listas_do_site_a_janela_explica_e_nao_busca() {
        let site = Site { sem_dados: true, ..Site::com(1) };
        let cfg = config();
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let v = quadro(&state, &cfg);
        assert_eq!(v.note.as_deref(), Some(Dictionary::new(UiLang::PtBr).t("net.err.notReady").as_str()));
        assert!(v.bad && v.plan.is_none());
        assert!(!site.pedidos().iter().any(|p| p.starts_with("busca")));
    }

    #[test]
    fn enquanto_prepara_aparece_carregando() {
        let cfg = config();
        let mut state = State::default();
        let ask = Ask { text: ARMADURA.into(), locked: false, spot: lugar(), blocked: false };
        let efeitos = state.start(ask, &cfg, &ReverseNames::default(), Instant::now());
        assert!(state.just_opened(Instant::now()));
        assert!(!state.just_opened(Instant::now() + Duration::from_secs(2)));
        assert_eq!(efeitos, [Effect::Run(JobTag::Prepare)]);
        let v = quadro(&state, &cfg);
        assert_eq!(v.note, Some(Dictionary::new(UiLang::PtBr).t("price.loading")));
        assert!(!v.bad);
    }

    #[test]
    fn texto_que_nao_e_item() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, "Rarity: Rare\nqualquer coisa", false);
        let v = quadro(&state, &cfg);
        assert_eq!(v.note, Some(Dictionary::new(UiLang::PtBr).t("price.notItem")));
        assert!(v.bad);
    }

    #[test]
    fn moeda_vai_para_o_cambio_com_a_referencia_do_poe_ninja() {
        let (site, cfg) = (Site::com(0), config());
        let mut state = State::default();
        let moeda = include_str!("../../gde-core/tests/itens/moeda-swift-alloy.txt");
        abre(&mut state, &site, &cfg, moeda, false);
        assert!(site.pedidos().contains(&format!("câmbio {LIGA} swift-alloy")), "{:?}", site.pedidos());
        assert!(site.pedidos().contains(&format!("ninja {LIGA} Currency")));
        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert_eq!(plano.mode, Mode::Bulk);
        // A mais barata primeiro: 2 exalted (0,02 div) antes de 3 chaos (0,12 div).
        let moedas: Vec<&str> = v.result.bulk.iter().map(|b| b.currency.as_str()).collect();
        assert_eq!(moedas, ["Exalted Orb", "Chaos Orb"]);
        assert_eq!(v.result.bulk[0].norm.as_deref(), Some("2 ex"));
        // Cada moeda leva o ícone embutido, e a Swift Alloy também (a figura do PoE2DB, desde 04/12/2026).
        let icones: Vec<Option<&str>> = v.result.bulk.iter().map(|b| b.icon.as_deref()).collect();
        assert_eq!(icones, [Some("icons/ninja/currency-exalted.webp"), Some("icons/ninja/currency-chaos.webp")]);
        assert_eq!(plano.icon.as_deref(), Some("icons/poe2db/currency-expedition2-pureverisium.webp"));
        let referencia = plano.reference.as_ref().unwrap();
        let vizinhas: Vec<(&str, Option<&str>)> =
            referencia.related.iter().map(|(nome, _, icone)| (nome.as_str(), icone.as_deref())).collect();
        assert_eq!(
            vizinhas,
            [("Exalted Orb", Some("icons/ninja/currency-exalted.webp")), ("Chaos Orb", Some("icons/ninja/currency-chaos.webp"))]
        );
        // Com o jogo em português, o nome escrito é o oficial do PoE2DB; o ícone continua achado pelo inglês.
        let mut em_portugues = cfg.clone();
        em_portugues.ui.game_names = GameNames::Pt;
        let agora = gde_core::price::check::iso_ms("2026-12-02T12:00:00Z").unwrap();
        let v = state.frame(&em_portugues, dados(), agora).unwrap().view;
        let moedas: Vec<(&str, Option<&str>)> =
            v.result.bulk.iter().map(|b| (b.currency.as_str(), b.icon.as_deref())).collect();
        assert_eq!(
            moedas,
            [("Orbe Exaltado", Some("icons/ninja/currency-exalted.webp")), ("Orbe do Caos", Some("icons/ninja/currency-chaos.webp"))]
        );
        let vizinhas: Vec<&str> =
            v.plan.as_ref().unwrap().reference.as_ref().unwrap().related.iter().map(|(nome, ..)| nome.as_str()).collect();
        assert_eq!(vizinhas, ["Orbe Exaltado", "Orbe do Caos"]);
        assert_eq!(referencia.value, "2 ex");
        assert_eq!(referencia.stack.as_deref(), Some("Pilha de 6: 12 ex"));
        assert!(referencia.has_url);
        // E o botão do site abre o câmbio, não a busca de itens.
        let efeitos = state.update(Message::Command(PriceCommand::OpenSite), &cfg);
        assert_eq!(efeitos, [Effect::Open("https://www.pathofexile.com/trade2/exchange/poe2/Fate%20of%20the%20Vaal/Ex9".into())]);
        let efeitos = state.update(Message::Command(PriceCommand::OpenNinja), &cfg);
        assert_eq!(efeitos, [Effect::Open("https://poe.ninja/poe2/economy/fateofthevaal/currency/swift alloy".into())]);
    }

    /// Com o jogo em português, o topo da janela usa os nomes oficiais do PoE2DB: o item, a base e a classe. O que vai
    /// para o site continua em inglês.
    #[test]
    fn o_topo_segue_o_idioma_do_jogo() {
        let site = Site::com(1);
        let mut cfg = config();
        cfg.ui.game_names = GameNames::Pt;
        let topo = |state: &State, cfg: &AppConfig| {
            let plano = quadro(state, cfg).plan.unwrap();
            (plano.title, plano.subtitle, plano.category)
        };
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        // O nome aleatório do raro não é do PoE2DB: fica como veio.
        assert_eq!(topo(&state, &cfg), ("Pain Guardian".into(), "Traje Sacramental".into(), "Categoria: Peitorais".into()));
        state.update(Message::Command(PriceCommand::ByBase), &cfg);
        assert_eq!(topo(&state, &cfg).2, "Traje Sacramental");
        assert_eq!(state.check.as_ref().unwrap().plan.as_ref().unwrap().base_type.as_deref(), Some("Sacramental Robe"));

        let mut state = State::default();
        abre(&mut state, &site, &cfg, include_str!("../../gde-core/tests/itens/gema-herald-of-ice.txt"), false);
        let (titulo, _, categoria) = topo(&state, &cfg);
        assert_eq!((titulo.as_str(), categoria.as_str()), ("Arauto Glacial", "Categoria: Gemas de Habilidade"));

        let mut state = State::default();
        abre(&mut state, &site, &cfg, include_str!("../../gde-core/tests/itens/elmo-unico-ironride.txt"), false);
        assert_eq!(topo(&state, &cfg), ("Montaria de Ferro".into(), "Elmo com Viseira".into(), "Elmo com Viseira".into()));

        let mut state = State::default();
        abre(&mut state, &site, &cfg, include_str!("../../gde-core/tests/itens/waystone-t15-barren-frontier.txt"), false);
        assert_eq!(topo(&state, &cfg), ("Pedra-guia (Nível 15)".into(), String::new(), "Categoria: Pedras-guia".into()));

        // O único não identificado: o botão mostra o nome em português e devolve o inglês, que é o que o site conhece.
        let mut state = State::default();
        let cinto = "Item Class: Belts\nRarity: Unique\nLeather Belt\n--------\nItem Level: 80\n--------\nUnidentified\n";
        abre(&mut state, &site, &cfg, cinto, false);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert_eq!(plano.candidates, [("Headhunter".to_owned(), "Caça-cabeças".to_owned())]);
        state.update(Message::Command(PriceCommand::PickUnique(plano.candidates[0].0.clone())), &cfg);
        assert_eq!(state.check.as_ref().unwrap().plan.as_ref().unwrap().unique.as_ref().unwrap().name, "Headhunter");
        assert_eq!(topo(&state, &cfg).0, "Caça-cabeças");

        // Com o jogo em inglês, nada muda.
        cfg.ui.game_names = GameNames::En;
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        assert_eq!(topo(&state, &cfg), ("Pain Guardian".into(), "Sacramental Robe".into(), "Categoria: Body Armour".into()));
    }

    /// A figura do item vai no topo da busca (04/12/2026): a do único pelo nome, a da gema, a da base do raro e do
    /// mágico, a da waystone. O nome escrito segue o idioma do jogo; a figura, não.
    #[test]
    fn a_figura_do_item_vai_no_topo() {
        let site = Site::com(1);
        let mut cfg = config();
        let item = |nome: &str| match nome {
            "armadura" => ARMADURA,
            "elmo" => include_str!("../../gde-core/tests/itens/elmo-unico-ironride.txt"),
            "gema" => include_str!("../../gde-core/tests/itens/gema-herald-of-ice.txt"),
            "waystone" => include_str!("../../gde-core/tests/itens/waystone-t15-barren-frontier.txt"),
            "frasco" => include_str!("../../gde-core/tests/itens/frasco-de-vida-magico.txt"),
            "reliquia" => include_str!("../../gde-core/tests/itens/reliquia-magica-urna.txt"),
            _ => include_str!("../../gde-core/tests/itens/joia-unica-megalomaniac.txt"),
        };
        for nomes in [GameNames::En, GameNames::Pt] {
            cfg.ui.game_names = nomes;
            let figuras: Vec<(&str, Option<String>)> = ["armadura", "elmo", "gema", "waystone", "frasco", "reliquia", "joia"]
                .into_iter()
                .map(|nome| {
                    let mut state = State::default();
                    abre(&mut state, &site, &cfg, item(nome), false);
                    (nome, quadro(&state, &cfg).plan.and_then(|plano| plano.icon))
                })
                .collect();
            let esperado = [
                ("armadura", "icons/bases/BodyInt08.webp"),
                ("elmo", "icons/poe2db/armours-helmets-uniques-ironride.webp"),
                ("gema", "icons/poe2db/gems-new-heraldoficeskillgem.webp"),
                ("waystone", "icons/poe2db/maps-endgamemaps-endgamemap15.webp"),
                ("frasco", "icons/poe2db/flasks-basetypes-flasklife09.webp"),
                ("reliquia", "icons/poe2db/relics-relicbase1x2.webp"),
                ("joia", "icons/poe2db/jewels-deliriumjewel.webp"),
            ]
            .map(|(nome, figura)| (nome, Some(figura.to_owned())));
            assert_eq!(figuras, esperado, "{nomes:?}");
        }

        // Copiado do cliente em português: o plano vem em inglês, e a figura é a da mesma base.
        cfg.ui.game_names = GameNames::Pt;
        let anel = "Classe do Item: Anéis\nRaridade: Raro\nPresságio Fatal\nAnel de Ouro\n--------\nNível do Item: 20\n--------\n+46(42-49) de vida máxima\n";
        let mut state = State::default();
        let ask = Ask { text: anel.into(), locked: false, spot: lugar(), blocked: false };
        let first = state.start(ask, &cfg, &dados().names_reverse, Instant::now());
        roda(&mut state, &site, &cfg, first);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert_eq!((plano.subtitle.as_str(), plano.icon.as_deref()), ("Anel de Ouro", Some("icons/bases/GoldRing.webp")));
    }

    /// Com o jogo em português, a lista de modificadores também: a frase do PoE2DB, o rótulo da propriedade como o
    /// cliente escreve e, depois de um item copiado em português, o total "pseudo" como o site em português escreve.
    #[test]
    fn os_modificadores_seguem_o_idioma_do_jogo() {
        let site = Site::com(1);
        let mut cfg = config();
        cfg.ui.game_names = GameNames::Pt;
        let linhas = |state: &State, cfg: &AppConfig| -> Vec<String> {
            quadro(state, cfg).plan.unwrap().stats.into_iter().map(|s| s.text).collect()
        };
        // Item copiado em inglês: sem as listas em português, o total "pseudo" fica como o site em inglês escreve.
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let vistas = linhas(&state, &cfg);
        assert!(vistas.contains(&"+46 total maximum Life".to_owned()), "{vistas:?}");
        assert!(vistas.contains(&"Escudo de Energia: 600".to_owned()), "{vistas:?}");
        assert!(vistas.contains(&"Escudo de energia aumentado em 42%".to_owned()), "{vistas:?}");
        // O que vai para o site continua em inglês.
        let plano = state.check.as_ref().unwrap().plan.as_ref().unwrap();
        assert!(plano.stats.iter().any(|s| s.text == "42% increased Energy Shield"));

        // Item copiado do cliente em português: as listas do site em português chegam junto.
        let anel = "Classe do Item: Anéis\nRaridade: Raro\nPresságio Fatal\nAnel de Ouro\n--------\nNível do Item: 20\n--------\n+46(42-49) de vida máxima\n";
        let mut state = State::default();
        let ask = Ask { text: anel.into(), locked: false, spot: lugar(), blocked: false };
        let first = state.start(ask, &cfg, &dados().names_reverse, Instant::now());
        roda(&mut state, &site, &cfg, first);
        assert!(site.pedidos().contains(&"listas-pt".to_owned()));
        state.update(Message::Command(PriceCommand::ShowHidden), &cfg);
        let vistas = linhas(&state, &cfg);
        assert_eq!(vistas, ["+46 total de Vida máxima", "+46 de vida máxima"]);

        // Com o jogo em inglês, tudo como o plano guarda.
        cfg.ui.game_names = GameNames::En;
        assert_eq!(linhas(&state, &cfg), ["+46 total maximum Life", "+46 to maximum Life"]);
    }

    /// A primeira checagem com um item em português monta os índices e os dicionários de uma vez: as listas em
    /// inglês (que agora vêm do disco, e não da memória) são pedidas uma vez só.
    #[test]
    fn a_primeira_checagem_em_portugues_le_as_listas_em_ingles_uma_vez() {
        let site = Site::com(1);
        let mut cfg = config();
        cfg.ui.game_names = GameNames::Pt;
        let anel = "Classe do Item: Anéis\nRaridade: Raro\nPresságio Fatal\nAnel de Ouro\n--------\nNível do Item: 20\n--------\n+46(42-49) de vida máxima\n";
        let mut state = State::default();
        let ask = Ask { text: anel.into(), locked: false, spot: lugar(), blocked: false };
        let first = state.start(ask, &cfg, &dados().names_reverse, Instant::now());
        roda(&mut state, &site, &cfg, first);
        let pedidos = site.pedidos();
        assert_eq!(pedidos.iter().filter(|p| *p == "listas").count(), 1, "{pedidos:?}");
        assert_eq!(pedidos.iter().filter(|p| *p == "listas-pt").count(), 1, "{pedidos:?}");
    }

    /// O `priceCheck` (Ctrl+Alt+D) abre com todas as linhas à vista marcadas, e a primeira busca já vai com elas; o
    /// `priceLocked` (Ctrl+D) fica com a escolha do plano (nenhum modificador marcado).
    #[test]
    fn a_que_fecha_sozinha_abre_com_tudo_marcado() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert!(!plano.stats.is_empty());
        assert!(plano.stats.iter().all(|s| s.enabled), "{:?}", plano.stats);
        let busca = site.pedidos().iter().find(|p| p.starts_with("busca")).cloned().unwrap();
        let na_busca: usize = busca.rsplit(' ').next().unwrap().parse().unwrap();

        let (site, mut state) = (Site::com(1), State::default());
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let fixa = quadro(&state, &cfg).plan.unwrap();
        assert!(fixa.stats.iter().any(|s| !s.enabled), "{:?}", fixa.stats);
        let busca_fixa = site.pedidos().iter().find(|p| p.starts_with("busca")).cloned().unwrap();
        let na_fixa: usize = busca_fixa.rsplit(' ').next().unwrap().parse().unwrap();
        assert!(na_busca > na_fixa, "a busca da que fecha sozinha leva mais filtros: {busca} × {busca_fixa}");
    }

    /// Item com prefixo ou sufixo: os modificadores vêm num grupo por tipo, depois dos pseudo-mods e das propriedades.
    /// O título abre o grupo com a contagem do item ("3 de 3"), as linhas não repetem o tipo, e as duas linhas de um
    /// híbrido ficam juntas.
    #[test]
    fn os_modificadores_vem_num_grupo_por_tipo() {
        let (site, cfg) = (Site::com(1), config());
        let dict = Dictionary::new(cfg.ui.lang);
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let plano = quadro(&state, &cfg).plan.unwrap();
        // O site de mentira só conhece vida e escudo de energia: dos grupos, só os prefixos têm linha.
        let titulos: Vec<GroupHead> = plano.stats.iter().filter_map(|s| s.head.clone()).collect();
        let prefixos = GroupHead {
            title: dict.t("price.group.prefix"),
            count: dict.tp("price.group.count", &[("n", "3"), ("m", "3")]),
        };
        assert_eq!(titulos, vec![prefixos]);
        let inicio = plano.stats.iter().position(|s| s.head.is_some()).unwrap();
        assert!(plano.stats[..inicio].iter().any(|s| s.pseudo), "o pseudo-mod fica em cima: {:?}", plano.stats);
        assert!(plano.stats[inicio..].iter().all(|s| s.tag.is_empty()), "{:?}", plano.stats);
        // "Archon's": +24 e 37% de escudo de energia, um prefixo só.
        assert_eq!(plano.stats.iter().filter(|s| s.joined).count(), 1);

        // Os ocultos entram no grupo deles: a vida somada no pseudo-mod volta para junto do 42% ("Pope's").
        let _ = state.update(Message::Command(PriceCommand::ShowHidden), &cfg);
        let com_ocultos = quadro(&state, &cfg).plan.unwrap();
        assert_eq!(com_ocultos.stats.iter().filter(|s| s.joined).count(), 2);
        assert_eq!(com_ocultos.stats.iter().filter(|s| s.head.is_some()).count(), 1);
    }

    /// Mexer num filtro não busca: só acende o botão. A busca sai no clique, já com o filtro.
    #[test]
    fn filtro_mexido_espera_o_clique_em_pesquisar() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        // Pelo "sem fechar sozinha": a que fecha sozinha abre com tudo marcado, e aqui é preciso um filtro desligado.
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let plano = quadro(&state, &cfg).plan.unwrap();
        let marcados = plano.enabled_count;
        // Um modificador do site (as propriedades vão para outro lugar da busca): uma linha dos grupos, que começam
        // depois dos pseudo-mods e das propriedades.
        let desligado = plano
            .stats
            .iter()
            .skip_while(|s| s.head.is_none())
            .find(|s| !s.enabled && !s.pseudo)
            .map(|s| s.index)
            .expect("algum filtro desligado");
        let primeira = site.pedidos().iter().find(|p| p.starts_with("busca")).cloned().unwrap();
        let na_primeira: usize = primeira.rsplit(' ').next().unwrap().parse().unwrap();
        let antes = site.pedidos().len();
        let efeitos = state.update(Message::Command(PriceCommand::ToggleStat(desligado)), &cfg);
        assert!(efeitos.is_empty() && state.take_jobs().is_empty(), "nada sai para a rede");
        let v = quadro(&state, &cfg);
        assert!(v.result.dirty);
        assert_eq!(v.plan.as_ref().unwrap().enabled_count, marcados + 1);

        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        let busca = &site.pedidos()[antes];
        assert!(busca.ends_with(&format!(" {}", na_primeira + 1)), "a busca leva o filtro novo: {busca} × {primeira}");
        assert!(!quadro(&state, &cfg).result.dirty);
    }

    /// A roda e os botões mudam o número, e mexer liga o filtro; o botão direito apaga.
    #[test]
    fn os_numeros_mudam_sem_teclado() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let plano = quadro(&state, &cfg).plan.unwrap();
        let stat = plano.stats.iter().find(|s| s.editable).unwrap().clone();
        let i = stat.index;
        state.update(Message::Command(PriceCommand::Nudge(Target::StatMin(i), 1)), &cfg);
        state.update(Message::Command(PriceCommand::Nudge(Target::StatMin(i), 1)), &cfg);
        let depois = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.index == i).unwrap();
        assert_eq!(depois.min, stat.min.map(|m| m + 2.0));
        assert!(depois.enabled);
        state.update(Message::Command(PriceCommand::Clear(Target::StatMin(i))), &cfg);
        let depois = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.index == i).unwrap();
        assert_eq!(depois.min, None);
        // O nível do item: mexer liga o chip.
        state.update(Message::Command(PriceCommand::Nudge(Target::NumMin(NumKey::Ilvl), -1)), &cfg);
        let chip = quadro(&state, &cfg).plan.unwrap().chips.into_iter().find(|c| c.key == NumKey::Ilvl).unwrap();
        assert_eq!((chip.enabled, chip.min), (true, Some(78.0)));
        // Nunca abaixo de zero.
        for _ in 0..200 {
            state.update(Message::Command(PriceCommand::Nudge(Target::NumMin(NumKey::Ilvl), -1)), &cfg);
        }
        let chip = quadro(&state, &cfg).plan.unwrap().chips.into_iter().find(|c| c.key == NumKey::Ilvl).unwrap();
        assert_eq!(chip.min, Some(0.0));
    }

    /// A quantidade de prefixos e de sufixos: dois chips com o número do item no mínimo e no máximo. No Ctrl+Alt+D
    /// vêm marcados, com o resto do "tudo marcado", e já entram na primeira busca; no Ctrl+D vêm desligados, e
    /// ligados entram na busca seguinte.
    #[test]
    fn a_quantidade_de_prefixos_e_sufixos_e_uma_opcao() {
        let cfg = config();
        for locked in [false, true] {
            let (site, mut state) = (Site::com(1), State::default());
            abre(&mut state, &site, &cfg, ARMADURA, locked);
            let chips = quadro(&state, &cfg).plan.unwrap().chips;
            for key in [NumKey::Prefixes, NumKey::Suffixes] {
                let chip = chips.iter().find(|c| c.key == key).unwrap_or_else(|| panic!("{key:?} em {chips:?}"));
                assert_eq!((chip.enabled, chip.min, chip.max), (!locked, Some(3.0), Some(3.0)), "{key:?} com {locked}");
                assert!(chip.show_min && chip.show_max);
            }
        }

        // No Ctrl+Alt+D a primeira busca já leva as duas contagens: desmarcar os dois chips tira duas exigências.
        let (site, mut state) = (Site::com(1), State::default());
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let primeira = site.pedidos().iter().find(|p| p.starts_with("busca")).cloned().unwrap();
        let na_primeira: usize = primeira.rsplit(' ').next().unwrap().parse().unwrap();
        let antes = site.pedidos().len();
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Prefixes)), &cfg);
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Suffixes)), &cfg);
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        let busca = &site.pedidos()[antes];
        assert!(busca.ends_with(&format!(" {}", na_primeira - 2)), "sem as duas contagens: {busca} × {primeira}");

        let (site, mut state) = (Site::com(1), State::default());
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let primeira = site.pedidos().iter().find(|p| p.starts_with("busca")).cloned().unwrap();
        let na_primeira: usize = primeira.rsplit(' ').next().unwrap().parse().unwrap();
        let antes = site.pedidos().len();
        // Marcar os prefixos; nos sufixos, a roda no mínimo liga o chip ("2 ou 3 sufixos").
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Prefixes)), &cfg);
        state.update(Message::Command(PriceCommand::Nudge(Target::NumMin(NumKey::Suffixes), -1)), &cfg);
        let v = quadro(&state, &cfg);
        assert!(v.result.dirty && state.take_jobs().is_empty(), "mexer no chip não busca");
        let chips = v.plan.unwrap().chips;
        let sufixos = chips.iter().find(|c| c.key == NumKey::Suffixes).unwrap();
        assert_eq!((sufixos.enabled, sufixos.min, sufixos.max), (true, Some(2.0), Some(3.0)));

        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        let busca = &site.pedidos()[antes];
        assert!(busca.ends_with(&format!(" {}", na_primeira + 2)), "a busca leva as duas contagens: {busca} × {primeira}");
    }

    fn tecla(state: &mut State, cfg: &AppConfig, teclas: &[TypeKey]) {
        for tecla in teclas {
            state.update(Message::Command(PriceCommand::Type(*tecla)), cfg);
        }
    }

    fn mod_de(state: &State, cfg: &AppConfig, i: usize) -> StatView {
        quadro(state, cfg).plan.unwrap().stats.into_iter().find(|s| s.index == i).unwrap()
    }

    /// No Ctrl+Alt+D o clique abre o campo com o valor de agora marcado; o que se digita o substitui, e o Enter leva o
    /// número ao filtro (que liga) sem buscar: o "Pesquisar" chama.
    #[test]
    fn no_ctrl_alt_d_o_numero_se_digita() {
        use TypeKey::{Digit, Enter};
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let stat = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.editable).unwrap();
        let (i, antes) = (stat.index, stat.min.expect("o mínimo da faixa"));
        assert!(!state.typing());

        state.update(Message::Command(PriceCommand::Edit(Target::StatMin(i))), &cfg);
        assert!(state.typing());
        let campo = quadro(&state, &cfg).plan.unwrap().typing.expect("o campo aberto");
        let mostrado = gde_core::price::check::num(antes, UiLang::PtBr).replace('.', "");
        assert_eq!((campo.target, campo.text.as_str(), campo.fresh), (Target::StatMin(i), mostrado.as_str(), true));

        tecla(&mut state, &cfg, &[Digit(5), Digit(0)]);
        let campo = quadro(&state, &cfg).plan.unwrap().typing.unwrap();
        assert_eq!((campo.text.as_str(), campo.fresh), ("50", false), "a primeira tecla troca o valor de antes");
        assert_eq!(mod_de(&state, &cfg, i).min, Some(antes), "até o Enter, o filtro não muda");
        assert!(state.take_jobs().is_empty(), "digitar não busca");

        tecla(&mut state, &cfg, &[Enter]);
        assert!(!state.typing());
        let depois = mod_de(&state, &cfg, i);
        assert_eq!((depois.min, depois.enabled), (Some(50.0), true));
        assert!(quadro(&state, &cfg).result.dirty, "o Pesquisar chama");
        assert!(state.take_jobs().is_empty(), "e a busca só sai quando ele clicar");
    }

    /// O Esc desiste; o Enter sem digitar nada não muda nada; apagar tudo e confirmar apaga o número.
    #[test]
    fn o_esc_desiste_e_o_campo_vazio_apaga() {
        use TypeKey::{Backspace, Digit, Enter, Escape};
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let stat = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.editable).unwrap();
        let i = stat.index;
        let max = Target::StatMax(i);

        state.update(Message::Command(PriceCommand::Edit(Target::StatMin(i))), &cfg);
        tecla(&mut state, &cfg, &[Digit(9), Digit(9), Escape]);
        assert!(!state.typing());
        assert_eq!(mod_de(&state, &cfg, i).min, stat.min, "o Esc deixa como estava");

        state.update(Message::Command(PriceCommand::Edit(Target::StatMin(i))), &cfg);
        tecla(&mut state, &cfg, &[Enter]);
        assert_eq!(mod_de(&state, &cfg, i).min, stat.min);
        assert!(!quadro(&state, &cfg).result.dirty, "abrir e confirmar sem digitar não é mexer");

        // O máximo vazio: abre vazio, e o Backspace num campo vazio não faz nada.
        state.update(Message::Command(PriceCommand::Edit(max)), &cfg);
        let campo = quadro(&state, &cfg).plan.unwrap().typing.unwrap();
        assert_eq!((campo.text.as_str(), campo.fresh), ("", false));
        tecla(&mut state, &cfg, &[Backspace, Digit(7), Enter]);
        assert_eq!(mod_de(&state, &cfg, i).max, Some(7.0));

        // Recém-aberto, o Backspace apaga o valor inteiro; confirmar o vazio é o botão direito.
        state.update(Message::Command(PriceCommand::Edit(max)), &cfg);
        tecla(&mut state, &cfg, &[Backspace, Enter]);
        assert_eq!(mod_de(&state, &cfg, i).max, None);
    }

    /// Clicar em outra coisa fecha o campo com o que foi digitado: o "Pesquisar" logo depois já busca com ele. Outro
    /// número abre o dele.
    #[test]
    fn clicar_fora_fica_com_o_que_foi_digitado() {
        use TypeKey::Digit;
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let ilvl = Target::NumMin(NumKey::Ilvl);
        state.update(Message::Command(PriceCommand::Edit(ilvl)), &cfg);
        tecla(&mut state, &cfg, &[Digit(7), Digit(5)]);
        let i = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.editable).unwrap().index;
        state.update(Message::Command(PriceCommand::Edit(Target::StatMin(i))), &cfg);
        let chip = quadro(&state, &cfg).plan.unwrap().chips.into_iter().find(|c| c.key == NumKey::Ilvl).unwrap();
        assert_eq!((chip.enabled, chip.min), (true, Some(75.0)), "o outro número fechou o campo do nível");
        assert_eq!(quadro(&state, &cfg).plan.unwrap().typing.map(|t| t.target), Some(Target::StatMin(i)));

        tecla(&mut state, &cfg, &[Digit(3)]);
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        assert!(!state.typing(), "o Pesquisar fecha o campo");
        assert_eq!(mod_de(&state, &cfg, i).min, Some(3.0));
        roda(&mut state, &site, &cfg, efeitos);
        assert!(!quadro(&state, &cfg).result.dirty, "e busca com o número novo");
    }

    /// A vírgula e o ponto valem como separador (e aparecem como vírgula em português); o menos só no modificador; o
    /// campo tem tamanho.
    #[test]
    fn separador_menos_e_tamanho_do_campo() {
        use TypeKey::{Decimal, Digit, Enter, Minus};
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, true);
        let i = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.editable).unwrap().index;
        state.update(Message::Command(PriceCommand::Edit(Target::StatMax(i))), &cfg);
        tecla(&mut state, &cfg, &[Minus, Decimal, Digit(5), Decimal, Digit(2)]);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().typing.unwrap().text, "-0,52", "um separador só");
        tecla(&mut state, &cfg, &[Enter]);
        assert_eq!(mod_de(&state, &cfg, i).max, Some(-0.52));

        let ilvl = Target::NumMin(NumKey::Ilvl);
        state.update(Message::Command(PriceCommand::Edit(ilvl)), &cfg);
        tecla(&mut state, &cfg, &[Minus, Digit(8), Digit(2), Minus]);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().typing.unwrap().text, "82", "o nível não é negativo");
        tecla(&mut state, &cfg, &[Digit(1); 10]);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().typing.unwrap().text.len(), TYPING_MAX);

        // Só "-" ou ",": não é número, e nada muda.
        let mut so_menos = Typing::new(Target::StatMin(0), None);
        so_menos.key(Minus);
        assert_eq!(so_menos.result(), Typed::Keep);
    }

    /// Na janela que fecha sozinha (Ctrl+Alt+D) o clique não abre campo: o mouse que sai a fecharia no meio da
    /// digitação. A tecla sem campo aberto não faz nada.
    #[test]
    fn na_que_fecha_sozinha_nao_se_digita() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let i = quadro(&state, &cfg).plan.unwrap().stats.into_iter().find(|s| s.editable).unwrap().index;
        let antes = mod_de(&state, &cfg, i);
        state.update(Message::Command(PriceCommand::Edit(Target::StatMin(i))), &cfg);
        assert!(!state.typing());
        tecla(&mut state, &cfg, &[TypeKey::Digit(1), TypeKey::Enter]);
        assert_eq!(mod_de(&state, &cfg, i), antes);
        assert!(!quadro(&state, &cfg).result.dirty);
    }

    #[test]
    fn as_listas_abrem_uma_por_vez_e_a_escolha_fecha() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        state.update(Message::Command(PriceCommand::Drop(Dropdown::Listed)), &cfg);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().dropdown, Some(Dropdown::Listed));
        state.update(Message::Command(PriceCommand::Drop(Dropdown::Currency)), &cfg);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().dropdown, Some(Dropdown::Currency));
        state.update(Message::Command(PriceCommand::Currency("divine".into())), &cfg);
        state.update(Message::Command(PriceCommand::Listing(Listing::Any)), &cfg);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert_eq!((plano.currency.as_str(), plano.listing, plano.dropdown), ("divine", Listing::Any, None));
        // Opção que não existe não entra.
        state.update(Message::Command(PriceCommand::Listed("1year".into())), &cfg);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().listed, "");
    }

    /// Resposta de uma busca que já foi trocada por outra (ou de uma janela fechada) é jogada fora.
    #[test]
    fn resposta_velha_e_jogada_fora() {
        let (site, cfg) = (Site::com(4), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        state.update(Message::Command(PriceCommand::Search), &cfg);
        let velhos = state.take_jobs();
        state.update(Message::Command(PriceCommand::Close), &cfg);
        assert!(!state.is_open());
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let linhas = quadro(&state, &cfg).result.rows.len();
        for job in velhos {
            let answer = run(job, &site);
            assert!(state.update(answer, &cfg).is_empty());
        }
        assert!(state.take_jobs().is_empty(), "a resposta velha não puxa outra página");
        assert_eq!(quadro(&state, &cfg).result.rows.len(), linhas);
        // A thread que morreu no meio de um pedido velho também não mexe em nada.
        assert!(state.update(Message::Lost(1), &cfg).is_empty());
    }

    #[test]
    fn a_thread_que_cai_nao_deixa_a_janela_esperando() {
        let (site, cfg) = (Site::com(4), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        state.update(Message::Command(PriceCommand::Search), &cfg);
        let token = state.take_jobs().first().map(token_of).unwrap();
        state.update(Message::Lost(token), &cfg);
        let v = quadro(&state, &cfg);
        assert!(!v.result.busy && v.result.error.is_some());
    }

    #[test]
    fn abrir_no_site_de_trade() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let efeitos = state.update(Message::Command(PriceCommand::OpenSite), &cfg);
        assert_eq!(efeitos, [Effect::Open("https://www.pathofexile.com/trade2/search/poe2/Fate%20of%20the%20Vaal/Q1w2".into())]);
    }

    /// No modo comum a janela some com o mouse longe; travada, não. Outra janela na frente fecha as duas.
    #[test]
    fn quando_a_janela_some() {
        let (site, cfg) = (Site::com(1), config());
        let agora = Instant::now();
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let longe = Some(Point { x: 100, y: 100 });
        assert!(!state.tick(agora, longe, true, false), "logo depois de abrir, fica");
        assert!(state.tick(agora + Duration::from_secs(2), longe, true, false));
        assert!(!state.is_open());

        abre(&mut state, &site, &cfg, ARMADURA, true);
        assert!(!state.tick(agora + Duration::from_secs(60), longe, true, false), "travada fica");
        assert!(state.tick(agora + Duration::from_secs(61), longe, false, false), "o navegador na frente fecha");
    }

    /// O retrato inteiro, com anúncios e prévias, chega igual do outro lado do cano.
    #[test]
    fn o_retrato_atravessa_para_o_overlay() {
        use crate::overlays::wire::{line, parse, Reply, Request};
        let (site, cfg) = (Site::com(12), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let frame = state.frame(&cfg, dados(), 0).unwrap();
        assert!(frame.view.result.rows.iter().all(|r| r.tip.is_some()));
        let pedido = Request::Price(Some(Box::new(frame)));
        let texto = line(&pedido).unwrap();
        assert_eq!(texto.matches('\n').count(), 1);
        assert_eq!(parse::<Request>(&texto), Some(pedido));
        assert_eq!(parse::<Request>(&line(&Request::Price(None)).unwrap()), Some(Request::Price(None)));
        // E os cliques voltam.
        for comando in [
            PriceCommand::Nudge(Target::StatMax(3), -1),
            PriceCommand::Clear(Target::NumMin(NumKey::GemLevel)),
            PriceCommand::Listing(Listing::Online),
            PriceCommand::PickUnique("Headhunter".into()),
            PriceCommand::Drop(Dropdown::Currency),
        ] {
            let volta = Reply::Event(crate::overlays::Event::Price(comando));
            assert_eq!(parse::<Reply>(&line(&volta).unwrap()), Some(volta));
        }
        let lugar = Reply::Event(crate::overlays::Event::PricePlaced(gde_core::overlay::Rect { x: 1, y: 6, width: 518, height: 900 }));
        assert_eq!(parse::<Reply>(&line(&lugar).unwrap()), Some(lugar));
    }

    /// O editor de runas: abre com a lista do que vale para o equipamento, encaixar põe o filtro no topo e
    /// encaixar a mesma tira.
    #[test]
    fn o_editor_de_runas_encaixa_e_tira() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, include_str!("../../gde-core/tests/itens/elmo-unico-ironride.txt"), false);
        let aug = quadro(&state, &cfg).plan.unwrap().aug.expect("um soquete vazio");
        assert_eq!((aug.empty, aug.open), (1, false));
        assert!(aug.rows.is_empty(), "fechado, a lista não atravessa");
        state.update(Message::Command(PriceCommand::AugToggle), &cfg);
        let aug = quadro(&state, &cfg).plan.unwrap().aug.unwrap();
        assert!(aug.open && !aug.rows.is_empty());
        let (nome, efeito) = aug.rows[0].clone();
        state.update(Message::Command(PriceCommand::AugPick(0)), &cfg);
        let v = quadro(&state, &cfg);
        let plano = v.plan.unwrap();
        assert_eq!(plano.aug.as_ref().unwrap().picked, nome);
        assert_eq!(plano.stats[0].text, format!("{efeito} ({nome})"));
        assert!(plano.stats[0].enabled && v.result.dirty);
        state.update(Message::Command(PriceCommand::AugPick(0)), &cfg);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert!(plano.aug.unwrap().picked.is_empty());
        assert!(!plano.stats.iter().any(|s| s.text.contains(&nome)));
        // Outra família.
        state.update(Message::Command(PriceCommand::AugKind("soulcore".into())), &cfg);
        state.update(Message::Command(PriceCommand::AugKind("qualquer".into())), &cfg);
        assert_eq!(quadro(&state, &cfg).plan.unwrap().aug.unwrap().kind, "soulcore");
    }

    #[test]
    fn os_atalhos_do_compositor() {
        use crate::app::Outside;
        assert_eq!(Outside::from_action("priceCheck"), Some(Outside::PriceCheck));
        assert_eq!(Outside::from_action("priceLocked"), Some(Outside::PriceLocked));
        assert!(!Outside::PriceCheck.quits() && !Outside::PriceLocked.quits());
    }

    // ── o limite do site para a busca sem login ──

    const LANCA: &str = include_str!("../../gde-core/tests/itens/lanca-rara-rune-edge.txt");
    const RECUSA: &str = "Query is too complex. Please reduce the amount of filters used. Logging in will increase this limit.";

    /// O site com as linhas da lança (os ids são os da lista de verdade).
    fn site_da_lanca() -> Site {
        let linha = |id: &str, text: &str| json!({ "id": id, "text": text, "type": "explicit" });
        let listas = TradeData {
            stats: json!([
                { "id": "explicit", "label": "Explicit", "entries": [
                    linha("explicit.stat_709508406", "Adds # to # Fire Damage"),
                    linha("explicit.stat_387439868", "#% increased Elemental Damage with Attacks"),
                    linha("explicit.stat_1940865751", "Adds # to # Physical Damage"),
                    linha("explicit.stat_587431675", "#% increased Critical Hit Chance"),
                    linha("explicit.stat_2375316951", "#% increased Critical Hit Chance"),
                    linha("explicit.stat_3261801346", "# to Dexterity"),
                    linha("explicit.stat_791928121", "Causes #% increased Stun Buildup"),
                ]},
                { "id": "implicit", "label": "Implicit", "entries": [
                    linha("implicit.stat_3552135623", "Prevent +#% of Damage from Deflected Hits"),
                ]}
            ]),
            ..listas()
        };
        Site { achados: 1, listas: Some(listas), ..Default::default() }
    }

    fn buscas(site: &Site) -> usize {
        site.corpos.lock().unwrap().len()
    }

    /// O relato de 31/12/2026: o Ctrl+Alt+D numa lança rara cheia fazia o site responder que a busca era complexa
    /// demais e mandar fazer login. Agora a busca sai dentro do teto, com as 9 linhas, e a janela diz o que desligou.
    #[test]
    fn o_ctrl_alt_d_cabe_no_limite_do_site() {
        let (site, cfg) = (site_da_lanca(), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, LANCA, false);
        let corpo = site.corpos.lock().unwrap().first().cloned().expect("a busca saiu");
        assert_eq!(price::budget::score(&corpo), price::budget::CEILING, "{corpo}");
        assert_eq!(corpo["query"]["stats"][0]["filters"].as_array().map_or(0, Vec::len), 7, "{corpo}");
        assert_eq!(corpo["query"]["filters"]["equipment_filters"]["filters"].as_object().map_or(0, |f| f.len()), 2);

        let v = quadro(&state, &cfg);
        let plano = v.plan.as_ref().unwrap();
        assert_eq!((plano.enabled_count, plano.total_count), (9, 9));
        // Saíram a quantidade de prefixos, a de sufixos e o "Espelhado: Não".
        let nota = plano.fit_note.as_deref().expect("a janela diz quantos filtros desligou");
        assert!(nota.contains('3'), "{nota}");
        assert!(!plano.no_mirrored && plano.no_sanctified);
        assert!(plano.chips.iter().filter(|chip| matches!(chip.key, NumKey::Prefixes | NumKey::Suffixes)).all(|chip| !chip.enabled));
        assert!(v.result.over.is_none() && v.result.error.is_none());
        assert_eq!(v.result.rows.len(), 1);

        // Mexeu num filtro: daí em diante a escolha é do jogador, e o aviso de abertura some.
        let linha = plano.stats.iter().find(|s| s.enabled && !s.pseudo && s.head.is_none()).map(|s| s.index).unwrap();
        state.update(Message::Command(PriceCommand::ToggleStat(linha)), &cfg);
        assert!(quadro(&state, &cfg).plan.unwrap().fit_note.is_none());

        // Em inglês também.
        let mut em_ingles = cfg.clone();
        em_ingles.ui.lang = UiLang::En;
        let mut state = State::default();
        abre(&mut state, &site, &em_ingles, LANCA, false);
        let nota = quadro(&state, &em_ingles).plan.unwrap().fit_note.unwrap();
        assert!(nota.contains("3 filter(s)"), "{nota}");
    }

    /// Marcar mais do que cabe: a janela diz quantos filtros desmarcar e a busca não sai, em vez de ir e voltar
    /// recusada. Desmarcou, volta a sair.
    #[test]
    fn filtro_a_mais_segura_a_busca_ate_caber() {
        let (site, cfg) = (site_da_lanca(), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, LANCA, false);
        assert_eq!(buscas(&site), 1);

        // O nível do item a mais: um filtro acima do teto.
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Ilvl)), &cfg);
        let v = quadro(&state, &cfg);
        let (curto, inteiro) = v.result.over.clone().expect("a janela avisa");
        assert_eq!(curto, texto(&cfg, "price.overShort").replace("{n}", "1"));
        assert_eq!(inteiro, texto(&cfg, "price.over").replace("{n}", "1"));
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        assert!(efeitos.is_empty() && state.take_jobs().is_empty(), "a busca não sai");
        assert_eq!(buscas(&site), 1);
        assert!(!quadro(&state, &cfg).result.busy);

        // Mais um (o "Espelhado: Não" de volta): dois a mais.
        state.update(Message::Command(PriceCommand::NoMirrored), &cfg);
        let (curto, _) = quadro(&state, &cfg).result.over.unwrap();
        assert_eq!(curto, texto(&cfg, "price.overShort").replace("{n}", "2"));

        // Desmarcou dois: cabe, e o Pesquisar busca.
        state.update(Message::Command(PriceCommand::NoMirrored), &cfg);
        state.update(Message::Command(PriceCommand::NoSanctified), &cfg);
        assert!(quadro(&state, &cfg).result.over.is_none());
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        assert_eq!(efeitos, [Effect::Run(JobTag::Search)]);
        roda(&mut state, &site, &cfg, efeitos);
        assert_eq!(buscas(&site), 2);
        let corpo = site.corpos.lock().unwrap().last().cloned().unwrap();
        assert_eq!(price::budget::score(&corpo), price::budget::CEILING);
        assert_eq!(corpo["query"]["filters"]["type_filters"]["filters"]["ilvl"]["min"], 83);
    }

    /// Se o site recusar mesmo assim (o teto dele mudou), a frase é a do app, que diz o que fazer, e não a do site,
    /// que manda fazer login.
    #[test]
    fn a_recusa_do_site_ganha_a_frase_do_app() {
        let (site, cfg) = (site_da_lanca(), config());
        *site.falha_busca.lock().unwrap() = Some(NetError::new(NetErrorKind::Site(RECUSA.into())));
        let mut state = State::default();
        abre(&mut state, &site, &cfg, LANCA, false);
        let erro = quadro(&state, &cfg).result.error.expect("o erro aparece");
        assert_eq!(erro, texto(&cfg, "price.tooComplex"));
        assert!(!erro.contains("Logging in"));
        // Outra recusa do site continua com a frase dele.
        *site.falha_busca.lock().unwrap() = Some(NetError::new(NetErrorKind::Site("Invalid query".into())));
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        roda(&mut state, &site, &cfg, efeitos);
        assert!(quadro(&state, &cfg).result.error.unwrap().contains("Invalid query"));
    }

    /// A nota que o site devolve é a prova da conta do app. Enquanto bate, nada muda; se um dia não bater (o site
    /// mudou a conta), a janela para de se guiar por ela até o app fechar: não desliga filtro nem segura a busca.
    #[test]
    fn nota_diferente_da_do_site_solta_a_busca() {
        let cfg = config();
        // A nota bate: a janela continua segurando o que passa.
        let site = Site { nota: Some(100), ..site_da_lanca() };
        let mut state = State::default();
        let efeitos = abre(&mut state, &site, &cfg, LANCA, false);
        assert!(!efeitos.iter().any(|efeito| matches!(efeito, Effect::Log(_))), "{efeitos:?}");
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Ilvl)), &cfg);
        assert!(quadro(&state, &cfg).result.over.is_some());

        // A nota não bate: fica registrado, e daí em diante quem decide é o site.
        let site = Site { nota: Some(60), ..site_da_lanca() };
        let mut state = State::default();
        let efeitos = abre(&mut state, &site, &cfg, LANCA, false);
        assert!(efeitos.contains(&Effect::Log("checagem de preço: a nota do site não bateu com a conta do app")));
        state.update(Message::Command(PriceCommand::ToggleNum(NumKey::Ilvl)), &cfg);
        assert!(quadro(&state, &cfg).result.over.is_none());
        let efeitos = state.update(Message::Command(PriceCommand::Search), &cfg);
        assert_eq!(efeitos, [Effect::Run(JobTag::Search)]);
        // A checagem seguinte abre com tudo marcado, sem desligar nada.
        roda(&mut state, &site, &cfg, efeitos);
        abre(&mut state, &site, &cfg, LANCA, false);
        let plano = quadro(&state, &cfg).plan.unwrap();
        assert!(plano.fit_note.is_none() && plano.no_mirrored);
    }

    /// Os dois idiomas têm todas as chaves que a janela usa.
    #[test]
    fn os_textos_da_janela_existem_nos_dois_idiomas() {
        let chaves = [
            "pcheck.ago.now", "pcheck.ago.min", "pcheck.ago.hour", "pcheck.ago.yesterday", "pcheck.ago.day",
            "pcheck.ago.month", "pcheck.tag.rune", "price.loading", "price.notItem", "price.search", "price.searching",
            "price.openSite", "price.matched", "price.cheapest", "price.estimate", "price.low", "price.median",
            "price.noResults", "price.bulkHint", "price.related", "price.candidates", "price.simQuality",
            "price.simReset", "price.modifiers", "price.min", "price.max", "price.collapse", "price.expand",
            "price.hidden", "price.countOf", "price.noMirrored", "price.noSanctified", "price.rarity",
            "price.rarityAnyShort", "price.th.price", "price.th.listed", "price.th.seller", "price.stock",
            "price.lvl", "price.stackTotal", "price.unmatched", "price.tierShort", "price.category", "pcheck.aug",
            "pcheck.augKind.rune", "price.augKind.soulcore", "price.augKind.idol", "price.augNone",
            // A janela nova (02/12/2026), com os textos do site de trade.
            "price.stale", "price.corruptedYes", "price.notCorrupted", "price.corruptedAny", "price.mirroredAny",
            "price.sanctifiedAny", "price.th.level", "price.th.quality", "price.ilvl", "price.currencyLabel",
            "price.listedLabel", "price.listing", "price.instant", "price.corruptedShort", "price.corrupted",
            "price.status.online", "price.status.afk", "price.status.offline", "price.results",
            // A tábua (28/12/2026).
            "price.th.uses", "price.r.tablet",
            // O limite do site para a busca sem login (31/12/2026).
            "price.fit", "price.over", "price.overShort", "price.tooComplex",
        ];
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in chaves {
                assert!(dict.has(chave), "{} sem {chave}", lang.tag());
            }
            for opcao in price::LISTED_OPTIONS {
                assert!(dict.has(&listed_key(opcao)), "{opcao}");
            }
            for opcao in price::CURRENCY_OPTIONS {
                assert!(dict.has(&currency_key(opcao)), "{opcao}");
            }
            for listing in [Listing::Securable, Listing::Available, Listing::Online, Listing::Any] {
                assert!(dict.has(listing_key(listing)));
            }
        }
        // O grupo do modificador é o do site ("Augment"/"Aprimoramento"), no idioma da interface, como os outros.
        let pt = Dictionary::new(UiLang::En).with_game(GameNames::Pt);
        assert_eq!(pt.t("pcheck.tag.rune"), "augment");
        assert_eq!(Dictionary::new(UiLang::PtBr).t("pcheck.tag.rune"), "aprimoramento");
        // As moedas do filtro seguem o idioma do jogo, pelo nome inteiro, como o site escreve.
        let filtro: Vec<String> = ["exalted", "chaos", "divine"].iter().map(|o| pt.t(&currency_key(o))).collect();
        assert_eq!(filtro, ["Orbe Exaltado", "Orbe do Caos", "Orbe Divino"]);
        assert_eq!(pt.t(&currency_key("")), "Orbe Exaltado Equivalent", "interface em inglês, jogo em português");
        let en = Dictionary::new(UiLang::PtBr);
        assert_eq!(en.t(&currency_key("exalted")), "Exalted Orb", "jogo em inglês, interface em português");
        assert_eq!(en.t(&currency_key("")), "Equivalente a Exalted Orb");
    }
}
