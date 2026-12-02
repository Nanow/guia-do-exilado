//! A checagem de preço: o estado da janela, a conversa com a rede e o retrato que vai para o overlay.
//!
//! Porte de `price-check.component.ts` e de `price.service.ts`. As contas são do `gde-core` (`price`,
//! `price_check`, `price_tip`); a rede é do `gde-net`, sempre pelo contrato [`TradeApi`]; o desenho é do
//! processo dos overlays (`overlays/price.rs`). Aqui fica a **sequência**: o que pedir à rede, em que ordem, o
//! que fazer com a resposta e o que mostrar enquanto isso.
//!
//! Nada aqui espera a rede. Cada pedido vira um [`Job`], que o app roda numa thread ([`crate::net_task`]) e cuja
//! resposta volta como [`Message`]. Com isso a janela inteira se testa como máquina de estados, com um cliente de
//! mentira e sem thread nenhuma ([`run`] é chamado direto nos testes).
//!
//! **Um pedido por ação do jogador**, como no app atual: o atalho faz uma busca; mexer num filtro só marca o botão
//! "Pesquisar", e a próxima busca sai quando ele clica. Resposta que chega de uma busca velha é jogada fora (o
//! `token`).

use std::sync::Arc;
use std::time::Instant;

use serde::Deserialize;
use serde_json::Value;

use gde_core::config::{AppConfig, CoreCurrency};
use gde_core::data::ReverseNames;
use gde_core::item::{parse_item, ParsedItem};
use gde_core::item_lang::{self, NameGroup, PtDicts, StatGroup};
use gde_core::price::{
    self, Listing, PriceData, PriceMode, PricePlan, RawItemGroup, RawStatGroup, RawStaticGroup, StatKind,
};
use gde_core::price_check::{
    self as check, BulkRow, CurrencyValues, ListingRow, NinjaEntry, NinjaRef, NumKey, PriceLinger,
};
use gde_core::{Dictionary, UiLang};
use gde_net::{NetError, NetErrorKind, TradeApi};

use crate::overlays::price::{
    AugView, BulkView, ChipView, Dropdown, EstimateView, Mode, PlanView, PriceCommand, PriceFrame, PriceView, RefView,
    ResultView, RowView, StatView, Target,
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

/// Os dicionários que traduzem o item copiado do cliente em português.
fn pt_dicts(api: &dyn TradeApi, names: &ReverseNames) -> Result<PtDicts, NetError> {
    let (en, pt) = (api.data()?, api.stats_pt()?);
    let falha = |_| NetError::new(NetErrorKind::Parse);
    let stats = |v: &Value| Vec::<StatGroup>::deserialize(v).map_err(falha);
    let nomes = |v: &Value| Vec::<NameGroup>::deserialize(v).map_err(falha);
    let stat_map = item_lang::build_stat_map(&stats(&pt.stats)?, &stats(&en.stats)?);
    let trade_names = item_lang::build_name_map(&nomes(&en.items)?, &nomes(&pt.items)?, &nomes(&en.statics)?, &nomes(&pt.statics)?);
    Ok(PtDicts::new(names, stat_map, trade_names))
}

/// Roda um pedido. **Bloqueante**: o app chama numa thread; os testes, direto.
pub fn run(job: Job, api: &dyn TradeApi) -> Message {
    match job {
        Job::Prepare { token, data, league, pt } => {
            let result = (|| {
                let mut out = Prepared::default();
                if data {
                    let raw = api.data()?;
                    out.data = Some(Arc::new(price_data(&raw)?));
                }
                if league {
                    out.league = Some(api.leagues()?.suggested);
                }
                if let Some(names) = pt {
                    out.pt = Some(Arc::new(pt_dicts(api, &names)?));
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
    }
}

/// O token de um pedido, para o caso de a thread morrer no meio.
pub fn token_of(job: &Job) -> u64 {
    match job {
        Job::Prepare { token, .. }
        | Job::Search { token, .. }
        | Job::Fetch { token, .. }
        | Job::Exchange { token, .. }
        | Job::Ninja { token, .. } => *token,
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

    /// Acabou de abrir: o atalho que chega agora é a tecla se repetindo, e não um pedido novo.
    pub fn just_opened(&self, now: Instant) -> bool {
        self.check.as_ref().is_some_and(|check| now.saturating_duration_since(check.since) < REPEAT)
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
            busy: false,
            error: None,
            searched: false,
            pages: Vec::new(),
            rows: Vec::new(),
            total: 0,
            bulk: Vec::new(),
            reference: None,
            query_id: String::new(),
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
        let plan = price::build_plan(&item, data, f64::from(config.price.stat_range));
        check.item = Some(item);
        if plan.mode == PriceMode::Unsupported {
            let key = plan.reason.clone().unwrap_or_else(|| "price.unsupported".into());
            check.problem = Some(Problem::Key(key, plan.reason_arg.clone()));
            check.plan = Some(plan);
            return;
        }
        check.plan = Some(plan);
        self.search(config, effects);
    }

    /// Busca com os filtros de agora. Porte do `search()` e do `run()`.
    fn search(&mut self, config: &AppConfig, effects: &mut Vec<Effect>) {
        let Some(check) = &mut self.check else { return };
        let Some(plan) = &check.plan else { return };
        if check.busy || check.preparing {
            return;
        }
        self.token += 1;
        let token = self.token;
        check.dirty = false;
        check.busy = true;
        check.error = None;
        check.searched = false;
        check.pages.clear();
        check.rows.clear();
        check.bulk.clear();
        check.total = 0;
        check.reference = None;
        check.query_id.clear();
        check.dropdown = None;
        let league = self.league.clone();
        let job = match (plan.mode, &plan.bulk) {
            (PriceMode::Bulk, Some(bulk)) => {
                let have = check::bulk_have(config.price.core_currency, &bulk.id);
                let query = price::build_exchange_query(&bulk.id, &have, check.listing, None);
                let ninja = Job::Ninja { token, league: league.clone(), kind: bulk.group.clone() };
                Some((Job::Exchange { token, league, query }, Some(ninja)))
            }
            (PriceMode::Search, _) => {
                let query = price::build_search_query(plan, check.listing, None);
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
                // Escolher o único busca na hora, como no app atual.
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
        }
    }

    /// O retrato para o overlay. `None` = nada à vista.
    pub fn frame(&self, config: &AppConfig, now_ms: i64) -> Option<PriceFrame> {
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
            view: self.view(check, config, dict, now_ms),
        })
    }

    fn view(&self, check: &Check, config: &AppConfig, dict: Dictionary, now_ms: i64) -> PriceView {
        let lang = config.ui.lang;
        let core = config.price.core_currency;
        let money = |div: Option<f64>| check::format_div(div, core, &self.values, lang);
        let (note, bad) = match (&check.problem, check.preparing) {
            (Some(problem), _) => (Some(problem_text(problem, dict)), true),
            (None, true) => (Some(dict.t("price.loading")), false),
            (None, false) => (None, false),
        };
        let augments = self.augments.as_deref().map_or(&[][..], Vec::as_slice);
        let plan = check.plan.as_ref().map(|plan| plan_view(plan, check, dict, &self.values, core, lang, augments));
        let mut result = ResultView {
            total: check.total,
            busy: check.busy,
            dirty: check.dirty,
            error: check.error.as_ref().map(|err| net_text(err, dict)),
            can_open_site: !check.query_id.is_empty(),
            ..Default::default()
        };
        if let Some(plan) = &check.plan {
            result.estimate = check::estimate(plan, &check.rows, check.total).map(|e| EstimateView {
                mid: money(Some(e.mid)),
                low: money(Some(e.low)),
                high: money(Some(e.high)),
                level: e.level,
            });
            if result.estimate.is_none() && plan.mode == PriceMode::Search {
                result.summary = check::summary(&check.rows).map(|s| (money(Some(s.low)), money(Some(s.median))));
            }
            result.gem_cols = plan.gem.is_some();
            result.dps_col = check.rows.iter().any(|r| r.dps.is_some_and(|d| d > 0.0));
            result.ilvl_col = !plan.is_waystone;
            result.seller_col = config.price.show_seller;
            result.rows = check
                .rows
                .iter()
                .map(|r| RowView {
                    price: check::num(r.amount, lang),
                    currency: r.currency_text.clone(),
                    presence: r.presence,
                    instant: r.instant,
                    count: r.count,
                    level: r.level,
                    quality: r.quality,
                    dps: r.dps.filter(|d| *d > 0.0).map(|d| check::num(d, lang)),
                    ilvl: r.ilvl,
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
                    currency: b.have_text.clone(),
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

/// O texto de um erro da rede, com o `retry` em segundos.
fn net_text(err: &NetError, dict: Dictionary) -> String {
    let site = match &err.kind {
        NetErrorKind::Site(texto) => texto.clone(),
        NetErrorKind::Status(codigo) => codigo.to_string(),
        _ => String::new(),
    };
    let n = err.retry.unwrap_or(0).to_string();
    dict.tp(err.key(), &[("n", &n), ("site", &site)])
}

fn problem_text(problem: &Problem, dict: Dictionary) -> String {
    match problem {
        Problem::Key(key, arg) => dict.tp(key, &[("cls", arg.as_deref().unwrap_or("?"))]),
        Problem::Net(err) => net_text(err, dict),
    }
}

/// A chave do nome do grupo do site. `rune` sai pelo termo do jogo.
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

/// Um filtro mexido pelo jogador. Mexer no número liga o filtro, como no app atual.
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

fn plan_view(
    plan: &PricePlan,
    check: &Check,
    dict: Dictionary,
    values: &CurrencyValues,
    core: CoreCurrency,
    lang: UiLang,
    augments: &[price::Augment],
) -> PlanView {
    let f = &plan.filters;
    let subtitle = match (plan.subtitle.is_empty(), plan.subtitle_level) {
        (true, Some(n)) => dict.tp("price.gemLevelN", &[("n", &n.to_string())]),
        _ => plan.subtitle.clone(),
    };
    let category = if plan.can_toggle_base {
        if f.by_base {
            plan.base_type.clone().unwrap_or_default()
        } else {
            format!("{}: {}", dict.t("price.category"), plan.category_label)
        }
    } else if plan.is_waystone || plan.gem.is_some() {
        format!("{}: {}", dict.t("price.category"), plan.fixed_label)
    } else {
        plan.fixed_label.clone()
    };
    let stats: Vec<StatView> = plan
        .stats
        .iter()
        .enumerate()
        .filter(|(_, s)| check.show_hidden || !s.hidden)
        .map(|(index, s)| StatView {
            index,
            text: s.text.clone(),
            tag: if s.tag == "property" { String::new() } else { tag_key(&s.tag).map(|k| dict.t(k)).unwrap_or_default() },
            tier: s.tier,
            enabled: s.enabled,
            editable: s.value.is_some(),
            min: s.min,
            max: s.max,
            pseudo: s.tag == "pseudo",
            hidden: s.hidden,
        })
        .collect();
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
            related: r.related.iter().map(|x| (x.name.clone(), money(x.div))).collect(),
            has_url: !r.url.is_empty(),
        }
    });
    PlanView {
        title: plan.title.clone(),
        subtitle,
        rarity: plan.rarity.clone(),
        mode: if plan.mode == PriceMode::Bulk { Mode::Bulk } else { Mode::Search },
        reason: plan
            .reason
            .as_ref()
            .filter(|_| plan.mode == PriceMode::Search)
            .map(|key| dict.tp(key, &[("cls", plan.reason_arg.as_deref().unwrap_or("?"))])),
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
        candidates: plan.candidates.clone(),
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

    use gde_core::overlay::{Point, Screen};
    use gde_net::{ExchangeResult, Leagues, NinjaLine, NinjaPrices, SearchResult, TradeData};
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
            stats: json!([{ "id": "explicit", "label": "Explicit", "entries": [
                { "id": "explicit.life", "text": "+# to maximum Life", "type": "explicit" },
                { "id": "explicit.es", "text": "+# to maximum Energy Shield", "type": "explicit" },
                { "id": "explicit.esinc", "text": "#% increased Energy Shield", "type": "explicit" }
            ]}]),
            items: json!([{ "entries": [{ "name": "Headhunter", "type": "Leather Belt", "flags": { "unique": true } }] }]),
            statics: json!([{ "id": "Currency", "label": "Currency", "entries": [
                { "id": "exalted", "text": "Exalted Orb", "image": "/ex.png" },
                { "id": "divine", "text": "Divine Orb" },
                { "id": "chaos", "text": "Chaos Orb" },
                { "id": "swift-alloy", "text": "Swift Alloy" }
            ]}]),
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
            Ok(Arc::new(listas()))
        }
        fn stats_pt(&self) -> Result<Arc<TradeData>, NetError> {
            self.anota("listas-pt".into());
            Ok(Arc::new(listas()))
        }
        fn search(&self, league: &str, query: &Value) -> Result<SearchResult, NetError> {
            self.anota(format!("busca {league} {}", query["query"]["stats"][0]["filters"].as_array().map_or(0, Vec::len)));
            if let Some(err) = self.falha_busca.lock().unwrap().take() {
                return Err(err);
            }
            let result = (0..self.achados).map(|i| format!("id{i}")).collect();
            Ok(SearchResult { id: "Q1w2".into(), result, total: self.achados as u64 * 3, inexact: false })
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
            Ok(Some(NinjaPrices { rates, primary: "divine".into(), lines }))
        }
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

    fn quadro(state: &State, cfg: &AppConfig) -> PriceView {
        let agora = gde_core::price_check::iso_ms("2026-12-02T12:00:00Z").unwrap();
        state.frame(cfg, agora).expect("a janela está à vista").view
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
        assert!(r.tip.is_some());
        let estimativa = v.result.estimate.as_ref().unwrap();
        assert_eq!((estimativa.low.as_str(), estimativa.mid.as_str()), ("1 ex", "6 ex"));
        assert!(v.result.summary.is_none(), "o raro já tem a estimativa");
        // Vendedor só com o ajuste.
        assert!(r.seller.is_none() && !v.result.seller_col);
        let mut com_vendedor = cfg.clone();
        com_vendedor.price.show_seller = true;
        let agora = gde_core::price_check::iso_ms("2026-12-02T12:00:00Z").unwrap();
        let v = state.frame(&com_vendedor, agora).unwrap().view;
        assert_eq!(v.result.rows[0].seller.as_deref(), Some("contaid0"));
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
        assert_eq!(net_text(&err, dict), dict.tp(err.key(), &[("n", "12"), ("site", "")]));
        let site = NetError::new(NetErrorKind::Site("Query is too complex".into()));
        assert_eq!(net_text(&site, dict), dict.tp(site.key(), &[("n", "0"), ("site", "Query is too complex")]));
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
        let referencia = plano.reference.as_ref().unwrap();
        assert_eq!(referencia.value, "2 ex");
        assert_eq!(referencia.stack.as_deref(), Some("Pilha de 6: 12 ex"));
        assert!(referencia.has_url);
        // E o botão do site abre o câmbio, não a busca de itens.
        let efeitos = state.update(Message::Command(PriceCommand::OpenSite), &cfg);
        assert_eq!(efeitos, [Effect::Open("https://www.pathofexile.com/trade2/exchange/poe2/Fate%20of%20the%20Vaal/Ex9".into())]);
        let efeitos = state.update(Message::Command(PriceCommand::OpenNinja), &cfg);
        assert_eq!(efeitos, [Effect::Open("https://poe.ninja/poe2/economy/fateofthevaal/currency/swift alloy".into())]);
    }

    /// Mexer num filtro não busca: só acende o botão. A busca sai no clique, já com o filtro.
    #[test]
    fn filtro_mexido_espera_o_clique_em_pesquisar() {
        let (site, cfg) = (Site::com(1), config());
        let mut state = State::default();
        abre(&mut state, &site, &cfg, ARMADURA, false);
        let plano = quadro(&state, &cfg).plan.unwrap();
        let marcados = plano.enabled_count;
        // Um modificador do site (as propriedades vão para outro lugar da busca).
        let desligado = plano
            .stats
            .iter()
            .find(|s| !s.enabled && !s.tag.is_empty() && !s.pseudo)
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
        let frame = state.frame(&cfg, 0).unwrap();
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
        // O termo do jogo segue o idioma do jogo.
        let pt = Dictionary::new(UiLang::En).with_game(gde_core::config::GameNames::Pt);
        assert_eq!(pt.t("pcheck.tag.rune"), "runa");
    }
}
