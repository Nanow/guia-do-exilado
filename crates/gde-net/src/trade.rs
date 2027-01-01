//! O site de trade da GGG e o poe.ninja — porte de `electron/trade.cjs`.
//!
//! Segue o modelo do Exiled Exchange 2 (MIT): consulta pública do site de trade, um pedido por ação do jogador,
//! limites lidos dos cabeçalhos `X-Rate-Limit-*` (espera maior que 1,5 s não enfileira: vira aviso), cache em
//! memória e lista fechada de hosts. Nada do jogo é enviado, só a consulta de busca do item.
//!
//! O contrato ([`TradeApi`]) e os tipos foram fixados antes do corpo (02/12/2026): só se acrescenta.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::error::{NetError, NetErrorKind};
use crate::gate::RateGate;
use crate::http::{encode_component, host_allowed, Reply, Request, Transport, Ureq};

/// Tipos do poe.ninja que têm preços de câmbio (o id do grupo "static" do trade é o mesmo nome).
pub const NINJA_TYPES: &[&str] = &[
    "Currency",
    "Fragments",
    "Abyss",
    "UncutGems",
    "LineageSupportGems",
    "Essences",
    "SoulCores",
    "Idols",
    "Runes",
    "Ritual",
    "Expedition",
    "Delirium",
    "Breach",
    // As ligas (alloys) e o Verisium, e os Forgemarks e Bloodvials da 1.0 do jogo (vistos no poe.ninja em 13/12/2026).
    "Verisium",
    "Forgemarks",
    // As tábuas precursoras (vistas no poe.ninja em 16/12/2026), que vêm da rota dos itens: ver [`NINJA_ITEM_TYPES`].
    "PrecursorTablets",
];

/// Os tipos de [`NINJA_TYPES`] que não têm câmbio: o poe.ninja os dá pelos anúncios, na rota dos itens
/// (`/poe2/api/economy/stash/current/item/overview`), com uma linha para cada raridade.
const NINJA_ITEM_TYPES: &[&str] = &["PrecursorTablets"];

/// Tipos do poe.ninja com o preço dos únicos (`/poe2/api/economy/stash/current/item/overview`), os mesmos das páginas
/// "Unique …" do site (vistos em 15/12/2026; as relíquias são `UniqueSanctumRelics`).
pub const NINJA_UNIQUE_TYPES: &[&str] = &[
    "UniqueWeapons",
    "UniqueArmours",
    "UniqueAccessories",
    "UniqueFlasks",
    "UniqueCharms",
    "UniqueJewels",
    "UniqueSanctumRelics",
    "UniqueTablets",
];

/// O site de trade.
const GGG: &str = "https://www.pathofexile.com";
/// O site de trade em português: só as listas, para traduzir itens copiados num cliente em português.
const GGG_PT: &str = "https://br.pathofexile.com";
const NINJA: &str = "https://poe.ninja";
/// Só estes hosts são acessados.
pub const ALLOWED_HOSTS: &[&str] = &["www.pathofexile.com", "br.pathofexile.com", "poe.ninja"];

/// Espera mais longa que ainda vale fazer em silêncio; acima disso o pedido não sai e o jogador é avisado.
const MAX_WAIT_MS: u64 = 1500;
/// Busca, anúncios e câmbio.
const CACHE_TTL_MS: u64 = 5 * 60 * 1000;
/// Ligas e poe.ninja.
const LONG_TTL_MS: u64 = 30 * 60 * 1000;
/// As listas do site, em memória e em disco.
const DATA_TTL_MS: u64 = 12 * 60 * 60 * 1000;
/// Quantas respostas o cache guarda; passou, sai a mais antiga.
const CACHE_MAX: usize = 300;
/// Tempo máximo de um pedido inteiro (as listas do site têm alguns MB).
const TIMEOUT: Duration = Duration::from_secs(30);

/// Os arquivos do cache em disco, com os mesmos nomes do app em Electron (os dois apps dividem a pasta).
const DATA_DIR: &str = "price-data";
const DATA_EN: &str = "trade-data-en.json";
const DATA_PT: &str = "trade-data-pt.json";

/// Uma liga do site de trade.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct League {
    pub id: String,
    pub text: String,
}

/// As ligas e a sugerida (a corrente, pelo poe.ninja; sem ele, a primeira que não é Standard nem Hardcore).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Leagues {
    pub list: Vec<League>,
    pub suggested: String,
}

/// As listas do site (`/api/trade2/data/{stats,items,static}`), cada uma o `result` do JSON. É a entrada de
/// `gde_core::price::PriceData::new`.
#[derive(Debug, Clone, Default)]
pub struct TradeData {
    pub stats: Value,
    pub items: Value,
    pub statics: Value,
}

/// O que a busca devolveu.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SearchResult {
    pub id: String,
    /// Os ids dos anúncios, na ordem do site.
    pub result: Vec<String>,
    pub total: u64,
    pub inexact: bool,
    /// A nota de complexidade que o site deu à busca (o `complexity` da resposta), quando ele a manda.
    pub complexity: Option<u32>,
}

/// O que a busca de câmbio (bulk) devolveu.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExchangeResult {
    pub id: String,
    pub total: u64,
    /// As ofertas, como o site manda (o `result` vira lista mesmo quando vem como objeto).
    pub result: Vec<Value>,
}

/// Uma linha de preço do poe.ninja, em unidades da moeda primária (Divine; a leitura converte quando o poe.ninja manda
/// em outra, ver `in_divine`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NinjaLine {
    pub name: String,
    pub value: f64,
    /// Variação acumulada dos 7 dias, em %.
    pub change: Option<f64>,
    pub volume: Option<f64>,
    pub details_id: String,
    pub image: String,
    /// A variação de cada dia (o `sparkline.data` do poe.ninja); `None` onde o dia não tem número.
    pub spark: Vec<Option<f64>>,
    /// O que separa duas linhas de mesmo nome: a raridade das tábuas (`Normal`, `Magic`, `Rare`). Vazia no câmbio.
    pub variant: String,
}

/// Os preços de câmbio de um tipo do poe.ninja.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NinjaPrices {
    pub rates: BTreeMap<String, f64>,
    /// A moeda primária (normalmente `divine`). Ela entra nas linhas com valor 1.
    pub primary: String,
    /// Por id do poe.ninja.
    pub lines: BTreeMap<String, NinjaLine>,
    /// Quando o poe.ninja respondeu (ms desde 1970, pelo relógio do cliente). Vindo do cache, continua a hora da
    /// resposta, não a do pedido. 0: não se sabe (a leitura sozinha, sem o cliente).
    pub fetched_at: u64,
}

/// Um único no poe.ninja: o preço de um nome numa base (a mesma base com `Runeforged` na frente é outra linha), em
/// Divine.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NinjaUnique {
    pub name: String,
    pub base: String,
    pub value: f64,
    /// Variação acumulada dos 7 dias, em %.
    pub change: Option<f64>,
    /// Quantos anúncios o poe.ninja viu (`listingCount`).
    pub listings: Option<u64>,
    pub corrupted: bool,
    pub details_id: String,
    /// A variação de cada dia; `None` onde o dia não tem número.
    pub spark: Vec<Option<f64>>,
}

/// Os únicos de um tipo do poe.ninja.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NinjaUniques {
    pub lines: Vec<NinjaUnique>,
    /// Quando o poe.ninja respondeu, como em [`NinjaPrices::fetched_at`].
    pub fetched_at: u64,
}

/// Tudo o que a interface pede à rede. **Bloqueante**: quem chama roda fora da thread da interface.
///
/// A interface guarda um `Arc<dyn TradeApi>`; nos testes, um cliente de mentira.
pub trait TradeApi: Send + Sync {
    /// Ligas do site e a sugerida. Guardado por 30 min.
    fn leagues(&self) -> Result<Leagues, NetError>;
    /// As listas do site em inglês. Guardadas em disco por 12 h (`price-data/trade-data-en.json`).
    fn data(&self) -> Result<Arc<TradeData>, NetError>;
    /// As mesmas listas no site em português (br), para ler item copiado no cliente em português. 12 h em disco.
    fn stats_pt(&self) -> Result<Arc<TradeData>, NetError>;
    /// Busca de itens (`/api/trade2/search/poe2/<liga>`). Cache de 5 min.
    fn search(&self, league: &str, query: &Value) -> Result<SearchResult, NetError>;
    /// Os anúncios de até 10 ids (`/api/trade2/fetch/...`). Cache de 5 min.
    fn fetch_listings(&self, ids: &[String], query_id: &str) -> Result<Vec<Value>, NetError>;
    /// Busca de câmbio (`/api/trade2/exchange/poe2/<liga>`). Cache de 5 min.
    fn exchange(&self, league: &str, query: &Value) -> Result<ExchangeResult, NetError>;
    /// Preços do poe.ninja de um tipo de [`NINJA_TYPES`]; `Ok(None)` para tipo fora da lista. Cache de 30 min.
    fn ninja(&self, league: &str, kind: &str) -> Result<Option<NinjaPrices>, NetError>;

    /// Os únicos do poe.ninja de um tipo de [`NINJA_UNIQUE_TYPES`]; `Ok(None)` para tipo fora da lista. Cache de 30 min.
    ///
    /// Acrescentado ao contrato com corpo (15/12/2026): quem implementa o [`TradeApi`] e não tem os únicos fica com
    /// `Ok(None)`, e a checagem de preço busca no site como antes.
    fn ninja_uniques(&self, league: &str, kind: &str) -> Result<Option<NinjaUniques>, NetError> {
        let _ = (league, kind);
        Ok(None)
    }

    /// Deixa as listas (em português, com `pt`) prontas para o primeiro uso, sem precisar segurá-las: o cliente de
    /// verdade só confere o disco e, se ele não está em dia, baixa e grava. Por padrão, carrega e solta.
    ///
    /// Acrescentado ao contrato com corpo (02/12/2026): quem implementa o [`TradeApi`] não precisa escrevê-lo.
    fn ready_lists(&self, pt: bool) -> Result<(), NetError> {
        if pt {
            self.stats_pt().map(drop)
        } else {
            self.data().map(drop)
        }
    }

    /// Carrega as listas, a liga e os preços de câmbio antes do primeiro uso — o `warmUp` do app em Electron.
    /// Falha aqui não importa: o primeiro uso de verdade tenta de novo. `league` vazia é a sugerida; `pt` também
    /// prepara as listas em português (quem joga em português; o primeiro pedido ao site br leva alguns segundos).
    ///
    /// Acrescentado ao contrato com corpo: quem implementa o [`TradeApi`] não precisa escrevê-lo.
    fn warm_up(&self, league: &str, pt: bool) {
        std::thread::scope(|scope| {
            if pt {
                scope.spawn(|| {
                    let _ = self.ready_lists(true);
                });
            }
            let _ = self.ready_lists(false);
            let suggested = self.leagues().map(|leagues| leagues.suggested).unwrap_or_default();
            let id = if league.is_empty() { suggested.as_str() } else { league };
            if !id.is_empty() {
                let _ = self.ninja(id, "Currency");
            }
        });
    }
}

// ─────────────────────────────── o cliente ───────────────────────────────

/// As três famílias de limites do site de trade.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Search,
    Fetch,
    Exchange,
}

#[derive(Debug)]
struct Gates {
    search: RateGate,
    fetch: RateGate,
    exchange: RateGate,
}

impl Gates {
    /// Os limites conhecidos de antemão (o servidor corrige na primeira resposta).
    fn new() -> Self {
        Self {
            search: RateGate::new(&[(5, 10), (15, 60)]),
            fetch: RateGate::new(&[(12, 4), (16, 12)]),
            exchange: RateGate::new(&[(5, 15), (10, 90)]),
        }
    }

    fn get(&mut self, family: Family) -> &mut RateGate {
        match family {
            Family::Search => &mut self.search,
            Family::Fetch => &mut self.fetch,
            Family::Exchange => &mut self.exchange,
        }
    }
}

/// Uma resposta guardada.
#[derive(Debug, Clone)]
enum Cached {
    Leagues(Leagues),
    Data(Arc<TradeData>),
    Search(SearchResult),
    Listings(Vec<Value>),
    Exchange(ExchangeResult),
    Ninja(NinjaPrices),
    NinjaUniques(NinjaUniques),
}

/// O cache em memória: no máximo [`CACHE_MAX`] respostas; passou, sai a que entrou primeiro (como o `Map` do JS).
#[derive(Debug, Default)]
struct Cache {
    entries: HashMap<String, (u64, Cached)>,
    order: VecDeque<String>,
}

impl Cache {
    fn get(&self, key: &str, ttl: u64, now: u64) -> Option<Cached> {
        let (at, value) = self.entries.get(key)?;
        (now.saturating_sub(*at) < ttl).then(|| value.clone())
    }

    fn put(&mut self, key: String, value: Cached, now: u64) {
        if !self.entries.contains_key(&key) {
            self.order.push_back(key.clone());
        }
        self.entries.insert(key, (now, value));
        while self.entries.len() > CACHE_MAX {
            match self.order.pop_front() {
                Some(oldest) => {
                    self.entries.remove(&oldest);
                }
                None => break,
            }
        }
    }

    fn len(&self) -> usize {
        self.entries.len()
    }
}

type Clock = Box<dyn Fn() -> u64 + Send + Sync>;
type Sleep = Box<dyn Fn(Duration) + Send + Sync>;
type Log = Box<dyn Fn(&str) + Send + Sync>;

/// O cliente de verdade.
pub struct TradeClient {
    transport: Box<dyn Transport>,
    /// Agora, em ms desde 1970. Injetável para os testes andarem com o relógio à mão.
    clock: Clock,
    /// A espera curta antes de um pedido (até 1,5 s). Injetável para os testes não dormirem.
    sleep: Sleep,
    /// O registro de depuração (só o caminho do pedido, o tempo e o código; nunca a consulta).
    log: Option<Log>,
    gates: Mutex<Gates>,
    cache: Mutex<Cache>,
    /// `<pasta de dados>/price-data`. `None`: só memória.
    data_dir: Option<PathBuf>,
    /// Um carregamento de cada lista por vez (inglês e português, cada um com a sua trava): quem chega no meio
    /// espera e pega o cache.
    loading_en: Mutex<()>,
    loading_pt: Mutex<()>,
}

impl std::fmt::Debug for TradeClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TradeClient").field("data_dir", &self.data_dir).finish_non_exhaustive()
    }
}

/// Sem pasta de dados (só memória), com a versão deste crate no `User-Agent`. Não faz pedido nenhum até alguém
/// chamar um método.
impl Default for TradeClient {
    fn default() -> Self {
        Self::with_transport(Box::new(Ureq::new(&user_agent(env!("CARGO_PKG_VERSION")), TIMEOUT)), None)
    }
}

/// O `User-Agent`: o nome e a versão do app, e mais nada.
pub fn user_agent(version: &str) -> String {
    format!("GuiaDoExilado/{version}")
}

fn system_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Uma thread que caiu no meio não estraga o estado (contagens e cache): segue com o que está lá.
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl TradeClient {
    /// O cliente do app: listas guardadas em `<data_dir>/price-data`, `User-Agent` com a versão do app.
    pub fn new(data_dir: &Path, version: &str) -> Self {
        Self::with_transport(Box::new(Ureq::new(&user_agent(version), TIMEOUT)), Some(data_dir.join(DATA_DIR)))
    }

    /// Com outro transporte (os testes) e a pasta do cache em disco (`price-data` já incluída), se houver.
    pub fn with_transport(transport: Box<dyn Transport>, data_dir: Option<PathBuf>) -> Self {
        Self {
            transport,
            clock: Box::new(system_now),
            sleep: Box::new(std::thread::sleep),
            log: None,
            gates: Mutex::new(Gates::new()),
            cache: Mutex::new(Cache::default()),
            data_dir,
            loading_en: Mutex::new(()),
            loading_pt: Mutex::new(()),
        }
    }

    /// Um cliente que nunca sai da máquina (todo pedido falha como sem conexão). Para os testes.
    pub fn offline() -> Self {
        Self::with_transport(Box::new(crate::http::NoNetwork), None)
    }

    /// Troca o relógio (ms desde 1970) e a espera curta. Para os testes.
    pub fn with_clock(
        mut self,
        clock: impl Fn() -> u64 + Send + Sync + 'static,
        sleep: impl Fn(Duration) + Send + Sync + 'static,
    ) -> Self {
        self.clock = Box::new(clock);
        self.sleep = Box::new(sleep);
        self
    }

    /// Liga o registro de depuração: uma linha por pedido, com o caminho (sem a consulta), o tempo e o código.
    pub fn with_log(mut self, log: impl Fn(&str) + Send + Sync + 'static) -> Self {
        self.log = Some(Box::new(log));
        self
    }

    fn now(&self) -> u64 {
        (self.clock)()
    }

    fn cached(&self, key: &str, ttl: u64) -> Option<Cached> {
        lock(&self.cache).get(key, ttl, self.now())
    }

    fn remember(&self, key: String, value: Cached) {
        let now = self.now();
        lock(&self.cache).put(key, value, now);
    }

    /// Um pedido, com a lista de hosts, os limites e a leitura do erro. Devolve o JSON da resposta.
    fn http(&self, request: &Request, family: Option<Family>) -> Result<Value, NetError> {
        if !host_allowed(&request.url, ALLOWED_HOSTS) {
            return Err(NetError::new(NetErrorKind::HostNotAllowed));
        }
        if let Some(family) = family {
            let now = self.now();
            let wait = {
                let mut gates = lock(&self.gates);
                let gate = gates.get(family);
                let wait = gate.wait_ms(now);
                // Como o Exiled Exchange 2: espera longa não vira fila; o jogador é avisado.
                if wait > MAX_WAIT_MS {
                    return Err(NetError::retry_in(NetErrorKind::MustWait, wait.div_ceil(1000)));
                }
                // O pedido é contado na hora em que vai sair: outro que chegue durante a espera já o vê.
                gate.record(now + wait);
                wait
            };
            if wait > 0 {
                (self.sleep)(Duration::from_millis(wait));
            }
        }
        let started = self.now();
        let reply = self.transport.send(request)?;
        if let Some(log) = &self.log {
            log(&format!(
                "preço: pedido {} ({} ms, {})",
                request_path(&request.url),
                self.now().saturating_sub(started),
                reply.status
            ));
        }
        self.read(reply, family)
    }

    /// A resposta: atualiza os limites e separa o JSON bom dos erros.
    fn read(&self, reply: Reply, family: Option<Family>) -> Result<Value, NetError> {
        let now = self.now();
        if let Some(family) = family {
            lock(&self.gates).get(family).sync(|name| reply.header(name), now);
        }
        if reply.status == 429 {
            let retry = reply
                .header("retry-after")
                .and_then(|value| value.trim().parse::<u64>().ok())
                .filter(|&seconds| seconds > 0)
                .unwrap_or(10);
            if let Some(family) = family {
                lock(&self.gates).get(family).block(now, retry);
            }
            return Err(NetError::retry_in(NetErrorKind::RateLimited, retry));
        }
        // Resposta que não é JSON (a página do Cloudflare, por exemplo) conta como resposta inesperada.
        let json = serde_json::from_slice::<Value>(&reply.body).ok().filter(|json| !json.is_null());
        let ok = (200..300).contains(&reply.status);
        match json {
            Some(json) if ok => match json.get("error") {
                Some(error) if is_truthy(error) => Err(site_error(error, reply.status)),
                _ => Ok(json),
            },
            json => {
                if let Some(message) = json.as_ref().and_then(|json| error_message(&json["error"])) {
                    return Err(NetError::new(NetErrorKind::Site(message)));
                }
                if reply.status == 403 {
                    return Err(NetError::new(NetErrorKind::Forbidden));
                }
                Err(NetError::new(NetErrorKind::Status(reply.status)))
            }
        }
    }

    /// As listas do site (stats, items, static), em memória, em disco ou pela rede — nessa ordem.
    ///
    /// **Com a pasta de dados, as listas não ficam na memória:** quem pede de novo lê o disco (alguns ms). Só a
    /// primeira checagem de preço da sessão pede, e ela guarda os índices que monta; segurar as listas cruas
    /// custava 7 MB (14 MB com o jogo em português) e mais o que o alocador retinha, para nada (medido em
    /// 02/12/2026). Sem disco, ficam na memória, como antes.
    fn load_lists(&self, key: &str, base: &str, file: &str, stamp: bool) -> Result<Arc<TradeData>, NetError> {
        if let Some(Cached::Data(data)) = self.cached(key, DATA_TTL_MS) {
            return Ok(data);
        }
        // Quem chega enquanto outro carrega espera por ele e sai com o disco ou o cache: as listas são baixadas
        // uma vez.
        let _one_at_a_time = lock(if stamp { &self.loading_en } else { &self.loading_pt });
        if let Some(Cached::Data(data)) = self.cached(key, DATA_TTL_MS) {
            return Ok(data);
        }
        let path = self.data_dir.as_ref().map(|dir| dir.join(file));
        if let Some(data) = path.as_deref().and_then(|path| self.read_lists(path)) {
            return Ok(Arc::new(data));
        }
        self.download_lists(key, base, path.as_deref(), stamp)
    }

    /// As listas prontas para a primeira checagem de preço, sem abri-las: em dia no disco, nada a fazer; senão,
    /// baixa e grava. É o aquecimento ([`TradeApi::warm_up`]).
    fn ensure_lists(&self, key: &str, base: &str, file: &str, stamp: bool) -> Result<(), NetError> {
        if self.cached(key, DATA_TTL_MS).is_some() {
            return Ok(());
        }
        let _one_at_a_time = lock(if stamp { &self.loading_en } else { &self.loading_pt });
        if self.cached(key, DATA_TTL_MS).is_some() {
            return Ok(());
        }
        let path = self.data_dir.as_ref().map(|dir| dir.join(file));
        if path.as_deref().is_some_and(|path| self.fresh(path)) {
            return Ok(());
        }
        self.download_lists(key, base, path.as_deref(), stamp).map(drop)
    }

    /// Baixa as três listas e grava em `path`. Só ficam na memória se não houver onde gravar.
    fn download_lists(&self, key: &str, base: &str, path: Option<&Path>, stamp: bool) -> Result<Arc<TradeData>, NetError> {
        // Os três pedidos saem juntos, como o `Promise.all` do app em Electron.
        let (stats, items, statics) = std::thread::scope(|scope| {
            let stats = scope.spawn(|| self.http(&Request::get(format!("{base}/api/trade2/data/stats")), None));
            let items = scope.spawn(|| self.http(&Request::get(format!("{base}/api/trade2/data/items")), None));
            let statics = self.http(&Request::get(format!("{base}/api/trade2/data/static")), None);
            let join = |handle: std::thread::ScopedJoinHandle<'_, Result<Value, NetError>>| {
                handle.join().unwrap_or_else(|_| Err(NetError::new(NetErrorKind::Parse)))
            };
            (join(stats), join(items), statics)
        });
        let (stats, items, statics) = (stats?, items?, statics?);
        // O `result` sai da resposta, sem cópia: as listas têm dezenas de milhares de valores.
        let data = TradeData { stats: result_of(stats), items: result_of(items), statics: result_of(statics) };
        // Sem disco, só não guarda.
        let saved = path.is_some_and(|path| write_lists(path, &data, stamp.then(|| self.now())).is_ok());
        let data = Arc::new(data);
        if !saved {
            self.remember(key.to_owned(), Cached::Data(Arc::clone(&data)));
        }
        Ok(data)
    }

    /// O arquivo de listas existe e tem menos de 12 h.
    fn fresh(&self, path: &Path) -> bool {
        let modified = std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
        let modified = modified
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .and_then(|at| u64::try_from(at.as_millis()).ok());
        modified.is_some_and(|modified| self.now().saturating_sub(modified) < DATA_TTL_MS)
    }

    /// As listas guardadas em disco, se têm menos de 12 h.
    fn read_lists(&self, path: &Path) -> Option<TradeData> {
        if !self.fresh(path) {
            return None;
        }
        let file: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        lists_from_file(file)
    }

    /// Quantas respostas o cache em memória guarda (para os testes).
    pub fn cached_len(&self) -> usize {
        lock(&self.cache).len()
    }
}

impl TradeApi for TradeClient {
    fn leagues(&self) -> Result<Leagues, NetError> {
        if let Some(Cached::Leagues(leagues)) = self.cached("leagues", LONG_TTL_MS) {
            return Ok(leagues);
        }
        // Os dois pedidos saem juntos; o poe.ninja diz qual é a liga corrente, e sem ele segue a regra simples.
        let (trade, ninja) = std::thread::scope(|scope| {
            let ninja = scope.spawn(|| self.http(&Request::get(format!("{NINJA}/poe2/api/data/index-state")), None));
            let trade = self.http(&Request::get(format!("{GGG}/api/trade2/data/leagues")), None);
            (trade, ninja.join().ok().and_then(Result::ok))
        });
        let leagues = parse_leagues(&trade?, ninja.as_ref());
        self.remember("leagues".into(), Cached::Leagues(leagues.clone()));
        Ok(leagues)
    }

    fn data(&self) -> Result<Arc<TradeData>, NetError> {
        self.load_lists("data", GGG, DATA_EN, true)
    }

    fn stats_pt(&self) -> Result<Arc<TradeData>, NetError> {
        // Modificadores, itens e moedas em português: mesmas listas e mesma ordem do site em inglês (ids iguais).
        self.load_lists("data-pt", GGG_PT, DATA_PT, false)
    }

    fn ready_lists(&self, pt: bool) -> Result<(), NetError> {
        if pt {
            self.ensure_lists("data-pt", GGG_PT, DATA_PT, false)
        } else {
            self.ensure_lists("data", GGG, DATA_EN, true)
        }
    }

    fn search(&self, league: &str, query: &Value) -> Result<SearchResult, NetError> {
        let key = format!("search:{league}{query}");
        if let Some(Cached::Search(hit)) = self.cached(&key, CACHE_TTL_MS) {
            return Ok(hit);
        }
        let url = format!("{GGG}/api/trade2/search/poe2/{}", encode_component(league));
        let json = self.http(&Request::post(url, query.to_string().into_bytes()), Some(Family::Search))?;
        let result = parse_search(&json);
        self.remember(key, Cached::Search(result.clone()));
        Ok(result)
    }

    fn fetch_listings(&self, ids: &[String], query_id: &str) -> Result<Vec<Value>, NetError> {
        if ids.is_empty() || ids.len() > 10 {
            return Err(NetError::new(NetErrorKind::InvalidBatch));
        }
        if !valid_query_id(query_id) || !ids.iter().all(|id| valid_listing_id(id)) {
            return Err(NetError::new(NetErrorKind::InvalidQuery));
        }
        let joined = ids.join(",");
        let key = format!("fetch:{joined}");
        if let Some(Cached::Listings(hit)) = self.cached(&key, CACHE_TTL_MS) {
            return Ok(hit);
        }
        let url = format!("{GGG}/api/trade2/fetch/{joined}?query={query_id}&realm=poe2");
        let json = self.http(&Request::get(url), Some(Family::Fetch))?;
        let listings: Vec<Value> = match json.get("result") {
            Some(Value::Array(list)) => list.iter().filter(|item| is_truthy(item)).cloned().collect(),
            _ => Vec::new(),
        };
        self.remember(key, Cached::Listings(listings.clone()));
        Ok(listings)
    }

    fn exchange(&self, league: &str, query: &Value) -> Result<ExchangeResult, NetError> {
        let key = format!("exchange:{league}{query}");
        if let Some(Cached::Exchange(hit)) = self.cached(&key, CACHE_TTL_MS) {
            return Ok(hit);
        }
        let url = format!("{GGG}/api/trade2/exchange/poe2/{}", encode_component(league));
        let json = self.http(&Request::post(url, query.to_string().into_bytes()), Some(Family::Exchange))?;
        let result = parse_exchange(&json);
        self.remember(key, Cached::Exchange(result.clone()));
        Ok(result)
    }

    fn ninja(&self, league: &str, kind: &str) -> Result<Option<NinjaPrices>, NetError> {
        if !NINJA_TYPES.contains(&kind) {
            return Ok(None);
        }
        let key = format!("ninja:{league}:{kind}");
        if let Some(Cached::Ninja(hit)) = self.cached(&key, LONG_TTL_MS) {
            return Ok(Some(hit));
        }
        let items = NINJA_ITEM_TYPES.contains(&kind);
        let url = format!(
            "{NINJA}/poe2/api/economy/{}/overview?league={}&type={}",
            if items { "stash/current/item" } else { "exchange/current" },
            encode_component(league),
            encode_component(kind)
        );
        let reply = self.http(&Request::get(url), None)?;
        let mut prices = if items { parse_ninja_items(&reply) } else { parse_ninja(&reply) };
        prices.fetched_at = self.now();
        self.remember(key, Cached::Ninja(prices.clone()));
        Ok(Some(prices))
    }

    fn ninja_uniques(&self, league: &str, kind: &str) -> Result<Option<NinjaUniques>, NetError> {
        if !NINJA_UNIQUE_TYPES.contains(&kind) {
            return Ok(None);
        }
        let key = format!("ninja-uniques:{league}:{kind}");
        if let Some(Cached::NinjaUniques(hit)) = self.cached(&key, LONG_TTL_MS) {
            return Ok(Some(hit));
        }
        let url = format!(
            "{NINJA}/poe2/api/economy/stash/current/item/overview?league={}&type={}",
            encode_component(league),
            encode_component(kind)
        );
        let mut uniques = parse_ninja_uniques(&self.http(&Request::get(url), None)?);
        uniques.fetched_at = self.now();
        self.remember(key, Cached::NinjaUniques(uniques.clone()));
        Ok(Some(uniques))
    }
}

// ─────────────────────────────── leitura das respostas ───────────────────────────────

/// O "verdadeiro" do JavaScript, para os `if (json.error)` e `.filter(Boolean)` do app em Electron.
fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `error.message` do site, quando há texto.
fn error_message(error: &Value) -> Option<String> {
    error.get("message").and_then(Value::as_str).filter(|m| !m.trim().is_empty()).map(str::to_owned)
}

/// O erro que o site mandou junto de um 200.
fn site_error(error: &Value, status: u16) -> NetError {
    match error_message(error) {
        Some(message) => NetError::new(NetErrorKind::Site(message)),
        None => NetError::new(NetErrorKind::Status(status)),
    }
}

/// O caminho do pedido, para o registro: sem a consulta e no máximo 40 letras (como no app em Electron).
fn request_path(url: &str) -> String {
    let rest = url.strip_prefix("https://").unwrap_or(url);
    let path = rest.find('/').map_or("/", |at| &rest[at..]);
    let path = path.split(['?', '#']).next().unwrap_or_default();
    path.chars().take(40).collect()
}

/// O id da consulta, que vai no endereço dos anúncios.
fn valid_query_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// O id de um anúncio (hexadecimal).
fn valid_listing_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// As ligas do site e a sugerida, com o `index-state` do poe.ninja quando ele respondeu.
pub fn parse_leagues(trade: &Value, ninja: Option<&Value>) -> Leagues {
    let list: Vec<League> = trade["result"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|league| {
                    let id = league["id"].as_str().filter(|id| !id.is_empty())?;
                    let text = league["text"].as_str().filter(|t| !t.is_empty()).unwrap_or(id);
                    Some(League { id: id.to_owned(), text: text.to_owned() })
                })
                .collect()
        })
        .unwrap_or_default();
    // A liga corrente do poe.ninja: indexada, sem hardcore, que não seja a Standard e que o site de trade conheça.
    let current = ninja
        .and_then(|state| state["economyLeagues"].as_array())
        .and_then(|leagues| {
            leagues.iter().find_map(|league| {
                let name = league["name"].as_str()?;
                let fits = league["indexed"].as_bool() == Some(true)
                    && league["hardcore"].as_bool() != Some(true)
                    && name != "Standard"
                    && list.iter().any(|known| known.id == name);
                fits.then(|| name.to_owned())
            })
        });
    let suggested = current
        .or_else(|| list.iter().find(|league| !is_special_league(&league.id)).map(|league| league.id.clone()))
        .or_else(|| list.first().map(|league| league.id.clone()))
        .unwrap_or_else(|| "Standard".to_owned());
    Leagues { list, suggested }
}

/// `^(HC |Hardcore|Standard|SSF)`, sem diferença de maiúsculas.
fn is_special_league(id: &str) -> bool {
    let lower = id.to_lowercase();
    ["hc ", "hardcore", "standard", "ssf"].iter().any(|prefix| lower.starts_with(prefix))
}

fn parse_search(json: &Value) -> SearchResult {
    SearchResult {
        id: text(&json["id"]),
        result: json["result"]
            .as_array()
            .map(|ids| ids.iter().filter_map(Value::as_str).map(str::to_owned).collect())
            .unwrap_or_default(),
        total: json["total"].as_u64().unwrap_or(0),
        inexact: json["inexact"].as_bool().unwrap_or(false),
        complexity: json["complexity"].as_u64().and_then(|nota| u32::try_from(nota).ok()),
    }
}

fn parse_exchange(json: &Value) -> ExchangeResult {
    let result = match &json["result"] {
        Value::Array(list) => list.clone(),
        Value::Object(map) => map.values().cloned().collect(),
        _ => Vec::new(),
    };
    ExchangeResult { id: text(&json["id"]), total: json["total"].as_u64().unwrap_or(0), result }
}

/// Os preços de um tipo do poe.ninja (`/poe2/api/economy/exchange/current/overview`).
pub fn parse_ninja(json: &Value) -> NinjaPrices {
    let items: HashMap<&str, &Value> = json["items"]
        .as_array()
        .map(|items| items.iter().filter_map(|item| Some((item["id"].as_str()?, item))).collect())
        .unwrap_or_default();
    let mut lines = BTreeMap::new();
    for line in json["lines"].as_array().into_iter().flatten() {
        let Some(id) = line["id"].as_str() else { continue };
        let item = items.get(id);
        let field = |name: &str| item.map(|item| text(&item[name])).unwrap_or_default();
        let name = Some(field("name")).filter(|n| !n.is_empty()).unwrap_or_else(|| id.to_owned());
        lines.insert(
            id.to_owned(),
            NinjaLine {
                name,
                value: line["primaryValue"].as_f64().unwrap_or(0.0),
                change: line["sparkline"]["totalChange"].as_f64(),
                volume: line["volumePrimaryValue"].as_f64(),
                details_id: field("detailsId"),
                image: field("image"),
                spark: line["sparkline"]["data"]
                    .as_array()
                    .map(|days| days.iter().map(Value::as_f64).collect())
                    .unwrap_or_default(),
                variant: String::new(),
            },
        );
    }
    // A moeda primária (Divine) pode não ter linha própria: entra com valor 1 para o conversor e os cartões.
    let own_line = |lines: &mut BTreeMap<String, NinjaLine>, id: &str| {
        if let Some(item) = items.get(id) {
            lines.entry(id.to_owned()).or_insert_with(|| NinjaLine {
                name: text(&item["name"]),
                value: 1.0,
                change: None,
                volume: None,
                details_id: text(&item["detailsId"]),
                image: text(&item["image"]),
                spark: Vec::new(),
                variant: String::new(),
            });
        }
    };
    let (primary, rates) = money(json);
    own_line(&mut lines, &primary);
    let mut prices = NinjaPrices { rates, primary, lines, fetched_at: 0 };
    if in_divine(&mut prices) {
        own_line(&mut prices.lines, DIVINE);
    }
    prices
}

/// A moeda primária e o câmbio de uma resposta do poe.ninja.
fn money(json: &Value) -> (String, BTreeMap<String, f64>) {
    let primary = json["core"]["primary"].as_str().filter(|p| !p.is_empty()).unwrap_or(DIVINE).to_owned();
    let rates = json["core"]["rates"]
        .as_object()
        .map(|rates| rates.iter().filter_map(|(id, rate)| Some((id.clone(), rate.as_f64()?))).collect())
        .unwrap_or_default();
    (primary, rates)
}

/// Os preços de um tipo de [`NINJA_ITEM_TYPES`], na mesma forma do câmbio. O id da linha é o `detailsId`, que traz a
/// raridade: o `id` de lá é um número da tabela deles, e o favorito do jogador precisa de um que não mude. A moeda
/// primária não entra como linha, porque ela não é uma tábua.
pub fn parse_ninja_items(json: &Value) -> NinjaPrices {
    let lines = json["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|line| {
            let field = |name: &str| line[name].as_str().filter(|text| !text.is_empty());
            let (name, id) = (field("name")?, field("detailsId")?);
            let spark = line["sparkLine"]["data"].as_array();
            let row = NinjaLine {
                name: name.to_owned(),
                value: line["primaryValue"].as_f64().unwrap_or(0.0),
                change: line["sparkLine"]["totalChange"].as_f64(),
                volume: None,
                details_id: id.to_owned(),
                image: text(&line["icon"]),
                spark: spark.map(|days| days.iter().map(Value::as_f64).collect()).unwrap_or_default(),
                variant: text(&line["variant"]),
            };
            Some((id.to_owned(), row))
        })
        .collect();
    let (primary, rates) = money(json);
    let mut prices = NinjaPrices { rates, primary, lines, fetched_at: 0 };
    in_divine(&mut prices);
    prices
}

/// A moeda em que o app inteiro conta.
const DIVINE: &str = "divine";

/// Deixa os preços em Divine quando o poe.ninja os manda em outra moeda, e diz se mexeu. No começo de uma liga ele cota
/// tudo em Exalted (`"primary":"exalted"`, visto na Conquerors of Wraeclast em 11/12/2026, no dia em que ela abriu), e
/// o app mostraria esses números como Divine. A conta sai do câmbio que vem junto: `rates` diz quantas de cada moeda
/// vale uma da primária, então `rates.divine` converte tudo, e a que era a primária vira um câmbio como os outros. Sem
/// esse câmbio, fica como veio. Conferido em 12 e 13/12/2026 com a resposta da liga Hardcore, que seguia cotada em
/// Exalted (o teste `a_resposta_de_verdade_em_exalted_vira_divine`); a liga comum já vinha em Divine.
fn in_divine(prices: &mut NinjaPrices) -> bool {
    if prices.primary == DIVINE {
        return false;
    }
    let Some(rate) = prices.rates.get(DIVINE).copied().filter(|rate| rate.is_finite() && *rate > 0.0) else {
        return false;
    };
    for line in prices.lines.values_mut() {
        line.value *= rate;
        line.volume = line.volume.map(|volume| volume * rate);
    }
    if let Some(divine) = prices.lines.get_mut(DIVINE) {
        divine.value = 1.0;
    }
    let old = std::mem::replace(&mut prices.primary, DIVINE.to_owned());
    let mut rates: BTreeMap<String, f64> =
        prices.rates.iter().filter(|(id, _)| id.as_str() != DIVINE).map(|(id, other)| (id.clone(), other / rate)).collect();
    rates.insert(old, 1.0 / rate);
    prices.rates = rates;
    true
}

/// Os únicos de um tipo do poe.ninja (`/poe2/api/economy/stash/current/item/overview`), com o preço em Divine. A moeda
/// primária segue a regra do câmbio ([`in_divine`]): cotado em outra, o `rates.divine` converte; sem ele, fica como
/// veio. O mini-gráfico aqui é `sparkLine`, com L maiúsculo (no câmbio é `sparkline`).
pub fn parse_ninja_uniques(json: &Value) -> NinjaUniques {
    let primary = json["core"]["primary"].as_str().filter(|p| !p.is_empty()).unwrap_or(DIVINE);
    let rate = if primary == DIVINE {
        1.0
    } else {
        json["core"]["rates"][DIVINE].as_f64().filter(|rate| rate.is_finite() && *rate > 0.0).unwrap_or(1.0)
    };
    let lines = json["lines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|line| {
            let name = line["name"].as_str().filter(|name| !name.is_empty())?;
            Some(NinjaUnique {
                name: name.to_owned(),
                base: text(&line["baseType"]),
                value: line["primaryValue"].as_f64().unwrap_or(0.0) * rate,
                change: line["sparkLine"]["totalChange"].as_f64(),
                listings: line["listingCount"].as_u64(),
                corrupted: line["corrupted"].as_bool().unwrap_or(false),
                details_id: text(&line["detailsId"]),
                spark: line["sparkLine"]["data"]
                    .as_array()
                    .map(|days| days.iter().map(Value::as_f64).collect())
                    .unwrap_or_default(),
            })
        })
        .collect();
    NinjaUniques { lines, fetched_at: 0 }
}

/// O `result` de uma resposta do site, tirado dela sem cópia.
fn result_of(mut reply: Value) -> Value {
    reply.get_mut("result").map(Value::take).unwrap_or(Value::Null)
}

/// O arquivo do cache em disco (`{stats, items, static}`) de volta às listas, sem cópia.
fn lists_from_file(mut file: Value) -> Option<TradeData> {
    let stats = file.get_mut("stats")?.take();
    let items = file.get_mut("items")?.take();
    let statics = file.get_mut("static")?.take();
    (!stats.is_null() && !items.is_null() && !statics.is_null()).then_some(TradeData { stats, items, statics })
}

/// Grava as listas no formato do app em Electron — `{stats, items, static}`, e o inglês com o `at` (ms) — direto
/// delas, sem montar uma cópia. Em `<arquivo>.tmp`, renomeado no fim: o app em Electron que leia no meio pega o
/// arquivo antigo inteiro.
fn write_lists(path: &Path, data: &TradeData, at: Option<u64>) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("json.tmp");
    let mut out = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
    out.write_all(b"{\"stats\":")?;
    serde_json::to_writer(&mut out, &data.stats)?;
    out.write_all(b",\"items\":")?;
    serde_json::to_writer(&mut out, &data.items)?;
    out.write_all(b",\"static\":")?;
    serde_json::to_writer(&mut out, &data.statics)?;
    if let Some(at) = at {
        write!(out, ",\"at\":{at}")?;
    }
    out.write_all(b"}")?;
    out.flush()?;
    drop(out);
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::atomic::{AtomicU64, Ordering};

    const T0: u64 = 1_764_547_200_000;

    /// Um transporte de mentira: responde pela ordem das respostas escritas e guarda o que foi pedido.
    #[derive(Default)]
    struct Fake {
        replies: Mutex<HashMap<String, VecDeque<Reply>>>,
        asked: Mutex<Vec<Request>>,
    }

    impl Fake {
        /// Respostas para os endereços que começam com `prefix`.
        fn on(self, prefix: &str, reply: Reply) -> Self {
            lock(&self.replies).entry(prefix.to_owned()).or_default().push_back(reply);
            self
        }

        fn asked(&self) -> Vec<String> {
            lock(&self.asked).iter().map(|r| r.url.clone()).collect()
        }
    }

    impl Transport for Arc<Fake> {
        fn send(&self, request: &Request) -> Result<Reply, NetError> {
            lock(&self.asked).push(request.clone());
            let mut replies = lock(&self.replies);
            let key = replies.keys().filter(|prefix| request.url.starts_with(prefix.as_str())).max_by_key(|p| p.len());
            let key = key.cloned().ok_or(NetError::new(NetErrorKind::Offline))?;
            let queue = replies.get_mut(&key).ok_or(NetError::new(NetErrorKind::Offline))?;
            // A última resposta fica para os pedidos seguintes.
            if queue.len() > 1 {
                queue.pop_front().ok_or(NetError::new(NetErrorKind::Offline))
            } else {
                queue.front().cloned().ok_or(NetError::new(NetErrorKind::Offline))
            }
        }
    }

    fn ok(body: &str) -> Reply {
        Reply { status: 200, headers: vec![], body: body.as_bytes().to_vec() }
    }

    fn status(code: u16, body: &str, headers: &[(&str, &str)]) -> Reply {
        Reply {
            status: code,
            headers: headers.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
            body: body.as_bytes().to_vec(),
        }
    }

    /// Um cliente com o relógio na mão e sem dormir de verdade (as esperas ficam anotadas).
    struct Mesa {
        client: TradeClient,
        fake: Arc<Fake>,
        clock: Arc<AtomicU64>,
        slept: Arc<Mutex<Vec<Duration>>>,
    }

    impl Mesa {
        fn new(fake: Fake, dir: Option<PathBuf>) -> Self {
            let fake = Arc::new(fake);
            let clock = Arc::new(AtomicU64::new(T0));
            let slept = Arc::new(Mutex::new(Vec::new()));
            let (c, s) = (Arc::clone(&clock), Arc::clone(&slept));
            let client = TradeClient::with_transport(Box::new(Arc::clone(&fake)), dir)
                .with_clock(move || c.load(Ordering::SeqCst), move |d| lock(&s).push(d));
            Self { client, fake, clock, slept }
        }

        fn advance(&self, ms: u64) {
            self.clock.fetch_add(ms, Ordering::SeqCst);
        }
    }

    fn pasta(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gde-net-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    const LEAGUES: &str = r#"{"result":[{"id":"Forbidden Rites","realm":"poe2","text":"Forbidden Rites"},
        {"id":"HC Forbidden Rites","realm":"poe2","text":"HC Forbidden Rites"},
        {"id":"Runes of Aldur","realm":"poe2","text":"Runes of Aldur"},
        {"id":"Standard","realm":"poe2","text":"Standard"},{"id":"Hardcore","realm":"poe2"}]}"#;

    const INDEX: &str = r#"{"economyLeagues":[
        {"name":"Forbidden Rites","url":"forbiddenrites","hardcore":false,"indexed":false},
        {"name":"HC Runes of Aldur","hardcore":true,"indexed":true},
        {"name":"Runes of Aldur","url":"runesofaldur","hardcore":false,"indexed":true}]}"#;

    const NINJA_CURRENCY: &str = r#"{"core":{"items":[],"rates":{"exalted":461.0,"chaos":7.66},"primary":"divine","secondary":"chaos"},
        "lines":[
          {"id":"exalted","primaryValue":0.002169,"volumePrimaryValue":35.0,"sparkline":{"totalChange":18.43,"data":[3.91,6.19,null,1.41,3.46,8.61,18.43]}},
          {"id":"semnome","primaryValue":2}],
        "items":[
          {"id":"divine","name":"Divine Orb","image":"/gen/divine.png","category":"Currency","detailsId":"divine-orb"},
          {"id":"exalted","name":"Exalted Orb","image":"/gen/ex.png","category":"Currency","detailsId":"exalted-orb"}]}"#;

    /// Os únicos do poe.ninja como vieram em 15/12/2026 (Conquerors of Wraeclast, `UniqueWeapons`), sem os textos dos
    /// modificadores. A mesma arma em duas bases são duas linhas.
    const NINJA_UNIQUES: &str = r#"{"core":{"items":[{"id":"divine","name":"Divine Orb","category":"Currency","detailsId":"divine-orb"}],
        "rates":{"chaos":25.98,"exalted":153.6},"primary":"divine","secondary":"chaos"},
        "lines":[
          {"baseType":"Runemastered Runic Fork","category":"[Wand]","corrupted":false,"detailsId":"runeseekers-call-runemastered-runic-fork","id":729,"itemId":"Runeseeker's Call Runemastered Runic Fork","levelRequired":84,"listingCount":9,"name":"Runeseeker's Call","primaryValue":80,"sparkLine":{"data":[null,null,null,null,null,0,-45.95],"totalChange":-45.95},"explicitModifiers":[{"text":"x","optional":false}]},
          {"baseType":"Runic Fork","category":"[Wand]","corrupted":false,"detailsId":"runeseekers-call-runic-fork","id":730,"itemId":"Runeseeker's Call Runic Fork","levelRequired":90,"listingCount":22,"name":"Runeseeker's Call","primaryValue":70,"sparkLine":{"data":[null,null,null,0,-42.6,56,40],"totalChange":40}},
          {"baseType":"Winged Dagger","name":"","primaryValue":1},
          {"baseType":"Winged Dagger","category":"[Dagger]","detailsId":"belmunds-bane-winged-dagger","name":"Belmund's Bane","primaryValue":67.1}]}"#;

    #[test]
    fn a_liga_sugerida_vem_do_poe_ninja() {
        let trade: Value = serde_json::from_str(LEAGUES).unwrap();
        let index: Value = serde_json::from_str(INDEX).unwrap();
        let leagues = parse_leagues(&trade, Some(&index));
        assert_eq!(leagues.suggested, "Runes of Aldur", "a primeira indexada, sem hardcore");
        assert_eq!(leagues.list.len(), 5);
        assert_eq!(leagues.list[4], League { id: "Hardcore".into(), text: "Hardcore".into() }, "sem texto, o id");
    }

    #[test]
    fn sem_o_poe_ninja_a_sugerida_e_a_primeira_comum() {
        let trade: Value = serde_json::from_str(LEAGUES).unwrap();
        assert_eq!(parse_leagues(&trade, None).suggested, "Forbidden Rites");
        let so_especiais = json!({"result":[{"id":"HC X"},{"id":"SSF Y"}]});
        assert_eq!(parse_leagues(&so_especiais, None).suggested, "HC X", "sem comum, a primeira");
        assert_eq!(parse_leagues(&json!({}), None).suggested, "Standard");
    }

    #[test]
    fn os_precos_do_poe_ninja_com_a_primaria_valendo_um() {
        let prices = parse_ninja(&serde_json::from_str(NINJA_CURRENCY).unwrap());
        assert_eq!(prices.primary, "divine");
        assert_eq!(prices.rates["exalted"], 461.0);
        let ex = &prices.lines["exalted"];
        assert_eq!(ex.name, "Exalted Orb");
        assert_eq!(ex.change, Some(18.43));
        assert_eq!(ex.volume, Some(35.0));
        assert_eq!(ex.details_id, "exalted-orb");
        assert_eq!(ex.spark.len(), 7);
        assert_eq!(ex.spark[2], None, "dia sem número");
        let div = &prices.lines["divine"];
        assert_eq!((div.value, div.name.as_str(), div.change), (1.0, "Divine Orb", None));
        assert_eq!(prices.lines["semnome"].name, "semnome", "sem item, o id");
    }

    /// No começo da liga o poe.ninja cota em Exalted: o app recebe tudo em Divine, como sempre.
    #[test]
    fn a_primaria_exalted_do_comeco_da_liga_vira_divine() {
        let json = json!({"core":{"rates":{"divine":0.002,"chaos":0.02},"primary":"exalted","secondary":"divine"},
            "lines":[
              {"id":"divine","primaryValue":500.0,"volumePrimaryValue":1000.0},
              {"id":"chaos","primaryValue":50.0}],
            "items":[
              {"id":"exalted","name":"Exalted Orb","detailsId":"exalted-orb"},
              {"id":"divine","name":"Divine Orb","detailsId":"divine-orb"},
              {"id":"chaos","name":"Chaos Orb","detailsId":"chaos-orb"}]});
        let prices = parse_ninja(&json);
        assert_eq!(prices.primary, "divine");
        assert_eq!(prices.lines["divine"].value, 1.0);
        assert_eq!(prices.lines["divine"].volume, Some(2.0));
        assert!((prices.lines["exalted"].value - 0.002).abs() < 1e-12, "a que era a primária vale o câmbio dela");
        assert!((prices.lines["chaos"].value - 0.1).abs() < 1e-12);
        assert!((prices.rates["exalted"] - 500.0).abs() < 1e-9, "1 Divine = 500 Exalted");
        assert!((prices.rates["chaos"] - 10.0).abs() < 1e-9);
        assert!(!prices.rates.contains_key("divine"));

        // Sem a linha da Divine, ela entra valendo 1.
        let sem_linha = json!({"core":{"rates":{"divine":0.002},"primary":"exalted"},"lines":[],
            "items":[{"id":"exalted","name":"Exalted Orb"},{"id":"divine","name":"Divine Orb"}]});
        let prices = parse_ninja(&sem_linha);
        assert_eq!((prices.lines["divine"].value, prices.lines["divine"].name.as_str()), (1.0, "Divine Orb"));
        assert!((prices.lines["exalted"].value - 0.002).abs() < 1e-12);

        // Sem o câmbio da Divine (a liga no primeiro dia, ainda sem preços), fica como veio.
        let sem_cambio = json!({"core":{"rates":{},"primary":"exalted","secondary":"divine"},"lines":[],
            "items":[{"id":"exalted","name":"Exalted Orb"}]});
        let prices = parse_ninja(&sem_cambio);
        assert_eq!((prices.primary.as_str(), prices.lines["exalted"].value), ("exalted", 1.0));
        assert!(prices.rates.is_empty());
    }

    /// A resposta de verdade do poe.ninja para as moedas da liga Hardcore em 13/12/2026 (cinco das 28 linhas, com os
    /// números como vieram): ainda em Exalted, e ali a própria Exalted tem linha, valendo 1.
    #[test]
    fn a_resposta_de_verdade_em_exalted_vira_divine() {
        let json = json!({"core":{"items":[
                {"id":"exalted","name":"Exalted Orb","detailsId":"exalted-orb"},
                {"id":"divine","name":"Divine Orb","detailsId":"divine-orb"},
                {"id":"chaos","name":"Chaos Orb","detailsId":"chaos-orb"}],
              "rates":{"chaos":0.8698,"divine":0.0256},"primary":"exalted","secondary":"divine"},
            "lines":[
              {"id":"exalted","primaryValue":1,"volumePrimaryValue":3581,"sparkline":{"totalChange":-28.13,"data":[]}},
              {"id":"annul","primaryValue":5.06,"volumePrimaryValue":28.67,"sparkline":{"totalChange":31.97,"data":[]}},
              {"id":"chaos","primaryValue":1.15,"volumePrimaryValue":387.8,"sparkline":{"totalChange":-7.81,"data":[]}},
              {"id":"divine","primaryValue":39.06,"volumePrimaryValue":3581,"sparkline":{"totalChange":35.55,"data":[]}},
              {"id":"regal","primaryValue":0.2162,"volumePrimaryValue":10.67,"sparkline":{"totalChange":-61.88,"data":[]}}],
            "items":[
              {"id":"exalted","name":"Exalted Orb","detailsId":"exalted-orb"},
              {"id":"annul","name":"Orb of Annulment","detailsId":"orb-of-annulment"},
              {"id":"chaos","name":"Chaos Orb","detailsId":"chaos-orb"},
              {"id":"divine","name":"Divine Orb","detailsId":"divine-orb"},
              {"id":"regal","name":"Regal Orb","detailsId":"regal-orb"}]});
        let prices = parse_ninja(&json);
        let perto = |achado: f64, esperado: f64| (achado - esperado).abs() < 1e-9;
        assert_eq!(prices.primary, "divine");
        assert_eq!(prices.lines.len(), 5);
        assert_eq!(prices.lines["divine"].value, 1.0);
        assert!(perto(prices.lines["exalted"].value, 0.0256), "1 Exalted = 0,0256 Divine");
        assert!(perto(prices.lines["annul"].value, 5.06 * 0.0256));
        assert!(perto(prices.lines["chaos"].value, 1.15 * 0.0256));
        assert!(perto(prices.lines["regal"].value, 0.2162 * 0.0256));
        assert!(perto(prices.lines["divine"].volume.unwrap(), 3581.0 * 0.0256), "o volume também vai para Divine");
        // 1 Divine = 39,06 Exalted, o mesmo número da linha da Divine na resposta.
        assert!(perto(prices.rates["exalted"], 1.0 / 0.0256));
        assert!((prices.rates["exalted"] - 39.06).abs() < 0.01);
        assert!(perto(prices.rates["chaos"], 0.8698 / 0.0256));
        assert!(!prices.rates.contains_key("divine"));
        // O nome e a variação seguem os da linha.
        assert_eq!(prices.lines["annul"].name, "Orb of Annulment");
        assert_eq!(prices.lines["annul"].change, Some(31.97));
    }

    #[test]
    fn a_primaria_com_linha_propria_fica_com_o_valor_dela() {
        let json = json!({"core":{"primary":"divine"},"lines":[{"id":"divine","primaryValue":1.0,"sparkline":{"totalChange":-0.13,"data":[]}}],
            "items":[{"id":"divine","name":"Divine Orb"}]});
        assert_eq!(parse_ninja(&json).lines["divine"].change, Some(-0.13));
    }

    #[test]
    fn o_cambio_aceita_lista_ou_objeto() {
        let objeto = parse_exchange(&json!({"id":"abc","total":3,"result":{"x":{"a":1},"y":{"a":2}}}));
        assert_eq!(objeto.result.len(), 2);
        assert_eq!((objeto.id.as_str(), objeto.total), ("abc", 3));
        let lista = parse_exchange(&json!({"id":"abc","result":[{"a":1}]}));
        assert_eq!((lista.result.len(), lista.total), (1, 0));
    }

    #[test]
    fn a_busca_le_ids_total_e_inexact() {
        let r = parse_search(&json!({"id":"Q1","complexity":45,"result":["a1","b2"],"total":120,"inexact":true}));
        let esperado =
            SearchResult { id: "Q1".into(), result: vec!["a1".into(), "b2".into()], total: 120, inexact: true, complexity: Some(45) };
        assert_eq!(r, esperado);
        assert_eq!(parse_search(&json!({})), SearchResult::default());
    }

    #[test]
    fn host_fora_da_lista_nao_sai() {
        let mesa = Mesa::new(Fake::default(), None);
        let err = mesa.client.http(&Request::get("https://evil.example/api"), None).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::HostNotAllowed);
        assert!(mesa.fake.asked().is_empty(), "nada foi pedido");
        let err = mesa.client.http(&Request::get("http://poe.ninja/api"), None).unwrap_err();
        assert_eq!(err.kind, NetErrorKind::HostNotAllowed, "só https");
    }

    #[test]
    fn um_429_vira_aviso_com_o_retry_after_e_bloqueia_a_familia() {
        let fake = Fake::default().on(&format!("{GGG}/api/trade2/search/"), status(429, "", &[("Retry-After", "30")]));
        let mesa = Mesa::new(fake, None);
        let err = mesa.client.search("Standard", &json!({"q":1})).unwrap_err();
        assert_eq!((err.kind, err.retry), (NetErrorKind::RateLimited, Some(30)));
        // A próxima busca nem sai: a espera (30 s) passa de 1,5 s.
        let err = mesa.client.search("Standard", &json!({"q":2})).unwrap_err();
        assert_eq!((err.kind, err.retry), (NetErrorKind::MustWait, Some(30)));
        assert_eq!(mesa.fake.asked().len(), 1);
        // Outra família não foi bloqueada.
        let fake_ex = mesa.client.exchange("Standard", &json!({})).unwrap_err();
        assert_ne!(fake_ex.kind, NetErrorKind::MustWait);
    }

    #[test]
    fn um_429_sem_retry_after_espera_dez_segundos() {
        let fake = Fake::default().on(GGG, status(429, "", &[]));
        let mesa = Mesa::new(fake, None);
        assert_eq!(mesa.client.search("Standard", &json!({})).unwrap_err().retry, Some(10));
    }

    #[test]
    fn espera_curta_dorme_e_longa_vira_aviso() {
        let fake = Fake::default().on(GGG, ok(r#"{"id":"Q","result":[],"total":0}"#));
        let mesa = Mesa::new(fake, None);
        // Limite inicial da busca: 5 em 10 s. Cinco buscas diferentes passam sem esperar.
        for q in 0..5 {
            mesa.client.search("Standard", &json!({ "q": q })).unwrap();
            mesa.advance(100);
        }
        assert!(lock(&mesa.slept).is_empty());
        // A sexta, logo depois: a vaga abre só em T0 + 10 s, longe demais.
        let err = mesa.client.search("Standard", &json!({"q": 5})).unwrap_err();
        assert_eq!((err.kind, err.retry), (NetErrorKind::MustWait, Some(10)));
        // Perto da vaga abrir: espera em silêncio e manda.
        mesa.clock.store(T0 + 9000, Ordering::SeqCst);
        mesa.client.search("Standard", &json!({"q": 6})).unwrap();
        assert_eq!(*lock(&mesa.slept), vec![Duration::from_millis(1000)]);
    }

    #[test]
    fn os_cabecalhos_do_servidor_mandam_nos_limites() {
        let headers = [
            ("X-Rate-Limit-Rules", "Ip"),
            ("X-Rate-Limit-Ip", "1:10:60"),
            ("X-Rate-Limit-Ip-State", "1:10:0"),
        ];
        let fake = Fake::default().on(GGG, status(200, r#"{"id":"Q","result":[],"total":0}"#, &headers));
        let mesa = Mesa::new(fake, None);
        mesa.client.search("Standard", &json!({"q": 1})).unwrap();
        // O servidor disse 1 por 10 s (11 com a folga): a segunda busca tem de esperar ~11 s.
        let err = mesa.client.search("Standard", &json!({"q": 2})).unwrap_err();
        assert_eq!((err.kind, err.retry), (NetErrorKind::MustWait, Some(11)));
    }

    #[test]
    fn restricted_no_estado_bloqueia() {
        let headers = [
            ("x-rate-limit-rules", "Ip"),
            ("x-rate-limit-ip", "5:10:60"),
            ("x-rate-limit-ip-state", "6:10:60"),
        ];
        let fake = Fake::default().on(GGG, status(200, r#"{"id":"Q","result":[]}"#, &headers));
        let mesa = Mesa::new(fake, None);
        mesa.client.search("Standard", &json!({"q": 1})).unwrap();
        let err = mesa.client.search("Standard", &json!({"q": 2})).unwrap_err();
        assert_eq!((err.kind, err.retry), (NetErrorKind::MustWait, Some(60)));
    }

    #[test]
    fn os_erros_do_site() {
        let casos = [
            (status(403, "<html>Cloudflare</html>", &[]), NetErrorKind::Forbidden),
            (status(500, "<html>", &[]), NetErrorKind::Status(500)),
            (status(200, "<html>não é json</html>", &[]), NetErrorKind::Status(200)),
            (status(200, "null", &[]), NetErrorKind::Status(200)),
            (status(400, r#"{"error":{"code":2,"message":"Invalid query"}}"#, &[]), NetErrorKind::Site("Invalid query".into())),
            (status(200, r#"{"error":{"code":2,"message":"Unknown league"}}"#, &[]), NetErrorKind::Site("Unknown league".into())),
            (status(200, r#"{"error":{"code":2}}"#, &[]), NetErrorKind::Status(200)),
            (status(403, r#"{"error":{"message":""}}"#, &[]), NetErrorKind::Forbidden),
        ];
        for (reply, kind) in casos {
            let mesa = Mesa::new(Fake::default().on(NINJA, reply), None);
            let err = mesa.client.ninja("Standard", "Currency").unwrap_err();
            assert_eq!(err.kind, kind);
        }
    }

    #[test]
    fn sem_conexao_e_offline() {
        let mesa = Mesa::new(Fake::default(), None);
        assert_eq!(mesa.client.ninja("Standard", "Currency").unwrap_err().kind, NetErrorKind::Offline);
    }

    #[test]
    fn o_poe_ninja_guarda_por_meia_hora_e_tipo_fora_da_lista_nem_pede() {
        let fake = Fake::default().on(NINJA, ok(NINJA_CURRENCY));
        let mesa = Mesa::new(fake, None);
        assert_eq!(mesa.client.ninja("Runes of Aldur", "Weapons").unwrap(), None);
        assert!(mesa.fake.asked().is_empty());
        let first = mesa.client.ninja("Runes of Aldur", "Currency").unwrap().unwrap();
        assert_eq!(first.fetched_at, T0);
        mesa.advance(29 * 60 * 1000);
        let cached = mesa.client.ninja("Runes of Aldur", "Currency").unwrap().unwrap();
        assert_eq!(mesa.fake.asked().len(), 1, "dentro dos 30 min, do cache");
        assert_eq!(cached.fetched_at, T0, "do cache, a hora é a da resposta, não a do pedido");
        mesa.advance(2 * 60 * 1000);
        let fresh = mesa.client.ninja("Runes of Aldur", "Currency").unwrap().unwrap();
        assert_eq!(mesa.fake.asked().len(), 2, "passou dos 30 min, pede de novo");
        assert_eq!(fresh.fetched_at, T0 + 31 * 60 * 1000);
        assert_eq!(
            mesa.fake.asked()[0],
            "https://poe.ninja/poe2/api/economy/exchange/current/overview?league=Runes%20of%20Aldur&type=Currency"
        );
    }

    /// Duas linhas da resposta de 16/12/2026, com o que a leitura usa, e uma sem o endereço.
    const NINJA_TABLETS: &str = r#"{"core":{"items":[{"id":"divine","name":"Divine Orb","detailsId":"divine-orb"}],
        "rates":{"exalted":505.9,"chaos":5.51},"primary":"divine","secondary":"chaos"},"lines":[
        {"id":755,"detailsId":"overseer-tablet-overseer-tablet-normal","name":"Overseer Tablet",
         "baseType":"Overseer Tablet","variant":"Normal","icon":"https://web.poecdn.com/x.png","primaryValue":0.514,
         "listingCount":9,"sparkLine":{"totalChange":-1.3,"data":[0,null,-1.5,-10.48,null,-9.74,-1.3]}},
        {"id":756,"detailsId":"overseer-tablet-overseer-tablet-rare","name":"Overseer Tablet",
         "baseType":"Overseer Tablet","variant":"Rare","primaryValue":0.1,"sparkLine":{"totalChange":null,"data":[]}},
        {"id":757,"name":"Abyss Tablet","primaryValue":1.0}]}"#;

    #[test]
    fn as_tabuas_do_poe_ninja_vem_uma_por_raridade() {
        let prices = parse_ninja_items(&serde_json::from_str(NINJA_TABLETS).unwrap());
        assert_eq!(prices.primary, "divine");
        assert_eq!(prices.rates["exalted"], 505.9);
        assert_eq!(prices.lines.len(), 2, "sem detailsId não entra, e a moeda primária também não");
        let normal = &prices.lines["overseer-tablet-overseer-tablet-normal"];
        assert_eq!((normal.name.as_str(), normal.variant.as_str()), ("Overseer Tablet", "Normal"));
        assert_eq!((normal.value, normal.change), (0.514, Some(-1.3)));
        assert_eq!((normal.spark.len(), normal.spark[1]), (7, None), "dia sem número");
        let rare = &prices.lines["overseer-tablet-overseer-tablet-rare"];
        assert_eq!((rare.variant.as_str(), rare.change), ("Rare", None));
        // No começo de uma liga o poe.ninja cota em Exalted: vira Divine, como no câmbio.
        let prices = parse_ninja_items(&json!({
            "core": { "primary": "exalted", "rates": { "divine": 0.002 } },
            "lines": [{ "detailsId": "a", "name": "Abyss Tablet", "variant": "Magic", "primaryValue": 50.0 }]
        }));
        assert!((prices.lines["a"].value - 0.1).abs() < 1e-9);
        assert!((prices.rates["exalted"] - 500.0).abs() < 1e-9);
    }

    #[test]
    fn as_tabuas_saem_da_rota_dos_itens() {
        let mesa = Mesa::new(Fake::default().on(NINJA, ok(NINJA_TABLETS)), None);
        for _ in 0..2 {
            let prices = mesa.client.ninja("Runes of Aldur", "PrecursorTablets").unwrap().unwrap();
            assert_eq!((prices.lines.len(), prices.fetched_at), (2, T0));
        }
        assert_eq!(
            mesa.fake.asked(),
            ["https://poe.ninja/poe2/api/economy/stash/current/item/overview?league=Runes%20of%20Aldur&type=PrecursorTablets"],
            "e a segunda vez sai do cache"
        );
        assert!(NINJA_ITEM_TYPES.iter().all(|kind| NINJA_TYPES.contains(kind)));
    }

    #[test]
    fn os_unicos_do_poe_ninja_vem_com_nome_base_e_anuncios() {
        let uniques = parse_ninja_uniques(&serde_json::from_str(NINJA_UNIQUES).unwrap());
        assert_eq!(uniques.lines.len(), 3, "a linha sem nome fica de fora");
        let fork = &uniques.lines[0];
        assert_eq!((fork.name.as_str(), fork.base.as_str()), ("Runeseeker's Call", "Runemastered Runic Fork"));
        assert_eq!((fork.value, fork.change, fork.listings), (80.0, Some(-45.95), Some(9)));
        assert_eq!(fork.details_id, "runeseekers-call-runemastered-runic-fork");
        assert_eq!(fork.spark, [None, None, None, None, None, Some(0.0), Some(-45.95)]);
        assert!(!fork.corrupted);
        assert_eq!(uniques.lines[1].base, "Runic Fork", "a outra base é outra linha");
        let dagger = &uniques.lines[2];
        assert_eq!((dagger.value, dagger.change, dagger.listings), (67.1, None, None), "sem os campos, nada inventado");
        assert!(dagger.spark.is_empty());
    }

    /// No começo de uma liga o poe.ninja cotou o câmbio em Exalted: os únicos seguem a mesma conta.
    #[test]
    fn os_unicos_cotados_em_exalted_viram_divine() {
        let json = json!({
            "core": { "primary": "exalted", "rates": { "divine": 0.005, "chaos": 0.2 } },
            "lines": [{ "name": "Agnar", "baseType": "Vampiric Longsword", "primaryValue": 600.0 }]
        });
        assert_eq!(parse_ninja_uniques(&json).lines[0].value, 3.0);
        let sem_cambio = json!({ "core": { "primary": "exalted" }, "lines": [{ "name": "Agnar", "primaryValue": 600.0 }] });
        assert_eq!(parse_ninja_uniques(&sem_cambio).lines[0].value, 600.0, "sem o câmbio, fica como veio");
    }

    #[test]
    fn os_unicos_guardam_por_meia_hora_e_tipo_fora_da_lista_nem_pede() {
        let fake = Fake::default().on(NINJA, ok(NINJA_UNIQUES));
        let mesa = Mesa::new(fake, None);
        assert_eq!(mesa.client.ninja_uniques("Conquerors of Wraeclast", "Currency").unwrap(), None);
        assert_eq!(mesa.client.ninja_uniques("Conquerors of Wraeclast", "UniqueWeapon").unwrap(), None, "é no plural");
        assert!(mesa.fake.asked().is_empty());
        let first = mesa.client.ninja_uniques("Conquerors of Wraeclast", "UniqueWeapons").unwrap().unwrap();
        assert_eq!((first.lines.len(), first.fetched_at), (3, T0));
        mesa.advance(29 * 60 * 1000);
        mesa.client.ninja_uniques("Conquerors of Wraeclast", "UniqueWeapons").unwrap().unwrap();
        assert_eq!(mesa.fake.asked().len(), 1, "dentro dos 30 min, do cache");
        mesa.client.ninja_uniques("Conquerors of Wraeclast", "UniqueArmours").unwrap().unwrap();
        assert_eq!(mesa.fake.asked().len(), 2, "cada tipo é um pedido");
        mesa.advance(2 * 60 * 1000);
        mesa.client.ninja_uniques("Conquerors of Wraeclast", "UniqueWeapons").unwrap().unwrap();
        assert_eq!(mesa.fake.asked().len(), 3, "passou dos 30 min, pede de novo");
        assert_eq!(
            mesa.fake.asked()[0],
            "https://poe.ninja/poe2/api/economy/stash/current/item/overview?league=Conquerors%20of%20Wraeclast&type=UniqueWeapons"
        );
    }

    #[test]
    fn a_busca_guarda_por_cinco_minutos_por_liga_e_consulta() {
        let fake = Fake::default().on(GGG, ok(r#"{"id":"Q","result":["ab"],"total":1}"#));
        let mesa = Mesa::new(fake, None);
        let query = json!({"query":{"status":{"option":"online"}}});
        mesa.client.search("Standard", &query).unwrap();
        mesa.client.search("Standard", &query).unwrap();
        mesa.client.search("Hardcore", &query).unwrap();
        assert_eq!(mesa.fake.asked().len(), 2);
        mesa.advance(5 * 60 * 1000);
        mesa.client.search("Standard", &query).unwrap();
        assert_eq!(mesa.fake.asked().len(), 3);
        let pedido = &lock(&mesa.fake.asked)[0];
        assert_eq!(pedido.method, crate::http::Method::Post);
        assert_eq!(pedido.body.as_deref(), Some(query.to_string().as_bytes()));
        assert_eq!(pedido.url, "https://www.pathofexile.com/api/trade2/search/poe2/Standard");
    }

    #[test]
    fn o_cache_guarda_no_maximo_trezentas_respostas() {
        let mut cache = Cache::default();
        for k in 0..305 {
            cache.put(format!("k{k}"), Cached::Listings(vec![]), T0);
        }
        assert_eq!(cache.len(), 300);
        assert!(cache.get("k0", 1000, T0).is_none(), "a mais antiga saiu");
        assert!(cache.get("k304", 1000, T0).is_some());
        assert!(cache.get("k304", 1000, T0 + 1000).is_none(), "vencida");
    }

    #[test]
    fn os_anuncios_conferem_o_lote_e_os_ids() {
        let fake = Fake::default().on(GGG, ok(r#"{"result":[{"id":"ab"},null,{"id":"cd"}]}"#));
        let mesa = Mesa::new(fake, None);
        let ids = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(mesa.client.fetch_listings(&[], "Q").unwrap_err().kind, NetErrorKind::InvalidBatch);
        let onze = ids(&["a"; 11]);
        assert_eq!(mesa.client.fetch_listings(&onze, "Q").unwrap_err().kind, NetErrorKind::InvalidBatch);
        assert_eq!(mesa.client.fetch_listings(&ids(&["ab"]), "Q/../x").unwrap_err().kind, NetErrorKind::InvalidQuery);
        assert_eq!(mesa.client.fetch_listings(&ids(&["zz"]), "Q").unwrap_err().kind, NetErrorKind::InvalidQuery);
        assert!(mesa.fake.asked().is_empty());
        let got = mesa.client.fetch_listings(&ids(&["ab", "CD"]), "Q_1-x").unwrap();
        assert_eq!(got.len(), 2, "o null sai");
        assert_eq!(mesa.fake.asked()[0], "https://www.pathofexile.com/api/trade2/fetch/ab,CD?query=Q_1-x&realm=poe2");
    }

    #[test]
    fn as_ligas_pedem_os_dois_sites_e_guardam() {
        let fake = Fake::default().on(&format!("{GGG}/api/trade2/data/leagues"), ok(LEAGUES)).on(NINJA, ok(INDEX));
        let mesa = Mesa::new(fake, None);
        assert_eq!(mesa.client.leagues().unwrap().suggested, "Runes of Aldur");
        assert_eq!(mesa.client.leagues().unwrap().suggested, "Runes of Aldur");
        assert_eq!(mesa.fake.asked().len(), 2, "um pedido a cada site, e depois o cache");
    }

    #[test]
    fn as_ligas_seguem_sem_o_poe_ninja() {
        let fake = Fake::default().on(&format!("{GGG}/api/trade2/data/leagues"), ok(LEAGUES)).on(NINJA, status(503, "", &[]));
        let mesa = Mesa::new(fake, None);
        assert_eq!(mesa.client.leagues().unwrap().suggested, "Forbidden Rites");
    }

    fn fake_lists(base: &str) -> Fake {
        Fake::default()
            .on(&format!("{base}/api/trade2/data/stats"), ok(r#"{"result":[{"id":"explicit","entries":[]}]}"#))
            .on(&format!("{base}/api/trade2/data/items"), ok(r#"{"result":[{"id":"accessory"}]}"#))
            .on(&format!("{base}/api/trade2/data/static"), ok(r#"{"result":[{"id":"Currency"}]}"#))
    }

    #[test]
    fn as_listas_vao_para_o_disco_no_formato_do_app_em_electron() {
        let dir = pasta("listas");
        let mesa = Mesa::new(fake_lists(GGG), Some(dir.clone()));
        let data = mesa.client.data().unwrap();
        assert_eq!(data.stats[0]["id"], "explicit");
        assert_eq!(data.statics[0]["id"], "Currency");
        assert_eq!(mesa.fake.asked().len(), 3);
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join(DATA_EN)).unwrap()).unwrap();
        assert_eq!(file["items"][0]["id"], "accessory");
        assert_eq!(file["static"][0]["id"], "Currency");
        assert_eq!(file["at"], json!(T0), "o inglês leva o `at`");
        // Outro cliente (o app reaberto) lê do disco, sem rede.
        let outro = Mesa::new(Fake::default(), Some(dir.clone()));
        outro.clock.store(system_now(), Ordering::SeqCst);
        assert_eq!(outro.client.data().unwrap().items[0]["id"], "accessory");
        assert!(outro.fake.asked().is_empty());
        // Com mais de 12 h, o disco não vale e o pedido sai (aqui, sem rede, falha).
        let velho = Mesa::new(Fake::default(), Some(dir.clone()));
        velho.clock.store(system_now() + DATA_TTL_MS + 1000, Ordering::SeqCst);
        assert_eq!(velho.client.data().unwrap_err().kind, NetErrorKind::Offline);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn duas_chamadas_ao_mesmo_tempo_baixam_as_listas_uma_vez() {
        let mesa = Mesa::new(fake_lists(GGG), None);
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| mesa.client.data().unwrap());
            }
        });
        assert_eq!(mesa.fake.asked().len(), 3, "três listas, uma vez cada");
    }

    #[test]
    fn com_disco_as_listas_nao_ficam_na_memoria() {
        let dir = pasta("listas-memoria");
        let mesa = Mesa::new(fake_lists(GGG), Some(dir.clone()));
        mesa.client.data().unwrap();
        assert_eq!(mesa.client.cached_len(), 0, "gravadas no disco, soltas da memória");
        // A segunda vez lê o disco, sem rede.
        assert_eq!(mesa.client.data().unwrap().items[0]["id"], "accessory");
        assert_eq!(mesa.fake.asked().len(), 3);
        // Sem disco, ficam na memória, como antes.
        let sem_disco = Mesa::new(fake_lists(GGG), None);
        sem_disco.client.data().unwrap();
        assert_eq!(sem_disco.client.cached_len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_aquecimento_com_o_disco_em_dia_nem_abre_nem_baixa_as_listas() {
        let dir = pasta("listas-aquecimento");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(DATA_EN), r#"{"stats":[],"items":[],"static":[],"at":1764547200000}"#).unwrap();
        let mesa = Mesa::new(Fake::default(), Some(dir.clone()));
        mesa.clock.store(system_now(), Ordering::SeqCst);
        mesa.client.ready_lists(false).unwrap();
        assert!(mesa.fake.asked().is_empty());
        assert_eq!(mesa.client.cached_len(), 0);
        // Com mais de 12 h, baixa e grava, e nada fica na memória.
        let velho = Mesa::new(fake_lists(GGG), Some(dir.clone()));
        velho.clock.store(system_now() + DATA_TTL_MS + 1000, Ordering::SeqCst);
        velho.client.ready_lists(false).unwrap();
        assert_eq!(velho.fake.asked().len(), 3);
        assert_eq!(velho.client.cached_len(), 0);
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join(DATA_EN)).unwrap()).unwrap();
        assert_eq!(file["items"][0]["id"], "accessory");
        assert!(!dir.join("trade-data-en.json.tmp").exists(), "o temporário vira o arquivo");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn as_listas_em_portugues_vem_do_site_br() {
        let dir = pasta("listas-pt");
        let mesa = Mesa::new(fake_lists(GGG_PT), Some(dir.clone()));
        mesa.client.stats_pt().unwrap();
        assert!(mesa.fake.asked().iter().all(|url| url.starts_with("https://br.pathofexile.com/")));
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join(DATA_PT)).unwrap()).unwrap();
        assert!(file.get("at").is_none(), "o português vai sem o `at`, como no app em Electron");
        mesa.client.stats_pt().unwrap();
        assert_eq!(mesa.fake.asked().len(), 3, "a segunda vez, do disco");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_arquivo_do_app_em_electron_e_lido() {
        // Escrito pelo `JSON.stringify` do app em Electron.
        let dir = pasta("listas-electron");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(DATA_EN), r#"{"stats":[{"id":"a"}],"items":[],"static":[],"at":1764547200000}"#).unwrap();
        let mesa = Mesa::new(Fake::default(), Some(dir.clone()));
        mesa.clock.store(system_now(), Ordering::SeqCst);
        assert_eq!(mesa.client.data().unwrap().stats[0]["id"], "a");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn o_aquecimento_carrega_listas_liga_e_moedas() {
        let fake = fake_lists(GGG)
            .on(&format!("{GGG}/api/trade2/data/leagues"), ok(LEAGUES))
            .on(&format!("{NINJA}/poe2/api/data/index-state"), ok(INDEX))
            .on(&format!("{NINJA}/poe2/api/economy/"), ok(NINJA_CURRENCY));
        let mesa = Mesa::new(fake, None);
        mesa.client.warm_up("", false);
        let asked = mesa.fake.asked();
        assert!(asked.iter().any(|u| u.contains("type=Currency") && u.contains("league=Runes%20of%20Aldur")), "{asked:?}");
        assert_eq!(asked.len(), 6);
        // E agora tudo sai do cache.
        mesa.client.data().unwrap();
        mesa.client.ninja("Runes of Aldur", "Currency").unwrap();
        assert_eq!(mesa.fake.asked().len(), 6);
    }

    #[test]
    fn o_user_agent_e_so_nome_e_versao() {
        assert_eq!(user_agent("0.6.0"), "GuiaDoExilado/0.6.0");
    }

    #[test]
    fn o_registro_leva_so_o_caminho() {
        assert_eq!(request_path("https://poe.ninja/poe2/api/economy/exchange/current/overview?league=X"), "/poe2/api/economy/exchange/current/overv");
        assert_eq!(request_path("https://www.pathofexile.com/api/trade2/fetch/ab?query=Q"), "/api/trade2/fetch/ab");
    }
}
