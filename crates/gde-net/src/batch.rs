//! O lote da busca de upgrades (Fase C5 do comparador, `docs/PLANO_COMPARADOR_POB2.md`): uma busca e algumas páginas de
//! anúncios em seguida, pelo mesmo [`TradeApi`] da checagem de preço (os mesmos limites lidos dos cabeçalhos do site).
//!
//! A diferença para a checagem de preço é a espera: lá, espera acima de 1,5 s vira aviso (o jogador está com o jogo na
//! frente, e o pedido não sai). Aqui o jogador pediu um lote e vê o progresso, então **dentro do lote esperar é
//! permitido**: quando o cliente diz [`NetErrorKind::MustWait`], o lote dorme o tempo dito (até [`MAX_WAIT_S`]),
//! avisando a tela, e tenta de novo. Um 429 ([`NetErrorKind::RateLimited`]) encerra o lote com o que já chegou: o
//! site bloqueou, e insistir só alonga o bloqueio. O botão de parar ([`Watch::stopped`]) também guarda o que chegou.

use std::time::Duration;

use serde_json::Value;

use crate::error::{NetError, NetErrorKind};
use crate::trade::{SearchResult, TradeApi};

/// Espera mais longa que o lote aceita; acima disso, ele para com o que tem.
pub const MAX_WAIT_S: u64 = 60;
/// Quantas vezes o mesmo pedido espera e tenta de novo.
const MAX_TRIES: usize = 4;
/// De quanto em quanto tempo a espera olha o botão de parar.
const SLICE: Duration = Duration::from_millis(200);
/// Anúncios por pedido (o máximo do `fetch` do site).
pub const PAGE_SIZE: usize = 10;
/// O teto de páginas de um lote, contando as que repõem o anúncio que não serviu: os 100 anúncios que uma busca do site
/// devolve.
pub const MAX_PAGES: usize = 10;

/// Quem acompanha o lote (a tela, por memória dividida com a thread).
pub trait Watch: Sync {
    /// O jogador apertou Parar?
    fn stopped(&self) -> bool;
    /// O lote vai esperar `seconds` segundos pelo site (0: acabou a espera).
    fn waiting(&self, seconds: u64);
    /// Chegaram `got` de `total` anúncios.
    fn fetched(&self, got: usize, total: usize);
}

/// O que o lote trouxe.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Lot {
    /// Os resultados do `fetch`, na ordem do site.
    pub listings: Vec<Value>,
    /// Parou no meio porque o jogador pediu.
    pub stopped: bool,
    /// Parou no meio por erro da rede (os anúncios que chegaram antes ficam).
    pub error: Option<NetError>,
}

/// Um pedido com paciência: se o cliente diz para esperar, espera (olhando o botão de parar) e tenta de novo.
/// `Ok(None)`: o jogador parou durante a espera.
pub fn patiently<T>(
    watch: &dyn Watch,
    sleep: &dyn Fn(Duration),
    mut call: impl FnMut() -> Result<T, NetError>,
) -> Result<Option<T>, NetError> {
    let mut tries = 0;
    loop {
        if watch.stopped() {
            return Ok(None);
        }
        match call() {
            Ok(value) => return Ok(Some(value)),
            Err(error) => {
                let seconds = error.retry.unwrap_or(1).max(1);
                tries += 1;
                if error.kind != NetErrorKind::MustWait || seconds > MAX_WAIT_S || tries >= MAX_TRIES {
                    return Err(error);
                }
                watch.waiting(seconds);
                let mut left = Duration::from_secs(seconds);
                while !left.is_zero() {
                    if watch.stopped() {
                        watch.waiting(0);
                        return Ok(None);
                    }
                    let step = left.min(SLICE);
                    sleep(step);
                    left -= step;
                }
                watch.waiting(0);
            }
        }
    }
}

/// A busca, com paciência.
pub fn search(
    api: &dyn TradeApi,
    league: &str,
    body: &Value,
    watch: &dyn Watch,
    sleep: &dyn Fn(Duration),
) -> Result<Option<SearchResult>, NetError> {
    patiently(watch, sleep, || api.search(league, body))
}

/// As primeiras `pages` páginas de anúncios de uma busca feita, uma por pedido. O anúncio que não serve (`fits`) é reposto
/// com as páginas seguintes da mesma busca, até o total pedido ou [`MAX_PAGES`].
pub fn fetch_pages(
    api: &dyn TradeApi,
    found: &SearchResult,
    pages: usize,
    fits: &dyn Fn(&Value) -> bool,
    watch: &dyn Watch,
    sleep: &dyn Fn(Duration),
) -> Lot {
    let ids = &found.result[..found.result.len().min(MAX_PAGES * PAGE_SIZE)];
    let mut missing = pages * PAGE_SIZE;
    let mut left = ids.len();
    let mut lot = Lot::default();
    watch.fetched(0, missing.min(left));
    for page in ids.chunks(PAGE_SIZE) {
        if missing == 0 {
            break;
        }
        match patiently(watch, sleep, || api.fetch_listings(page, &found.id)) {
            Ok(Some(listings)) => {
                // O anúncio que sumiu nesse meio-tempo não volta na resposta: a vaga dele não é reposta.
                let refused = listings.iter().filter(|listing| !fits(listing)).count();
                missing = missing.saturating_sub(page.len() - refused.min(page.len()));
                left -= page.len();
                lot.listings.extend(listings);
                let got = lot.listings.len();
                watch.fetched(got, got + missing.min(left));
            }
            Ok(None) => {
                lot.stopped = true;
                break;
            }
            Err(error) => {
                lot.error = Some(error);
                break;
            }
        }
    }
    lot
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use crate::trade::{ExchangeResult, Leagues, NinjaPrices, TradeData};

    /// Responde cada `fetch` com o que estiver na fila (sem fila: os anúncios pedidos) e conta os pedidos.
    #[derive(Default)]
    struct Site {
        fetches: Mutex<VecDeque<Result<(), NetError>>>,
        searches: Mutex<VecDeque<Result<SearchResult, NetError>>>,
        asked: Mutex<Vec<String>>,
    }

    impl TradeApi for Site {
        fn leagues(&self) -> Result<Leagues, NetError> {
            Err(NetError::new(NetErrorKind::NotReady))
        }
        fn data(&self) -> Result<Arc<TradeData>, NetError> {
            Err(NetError::new(NetErrorKind::NotReady))
        }
        fn stats_pt(&self) -> Result<Arc<TradeData>, NetError> {
            Err(NetError::new(NetErrorKind::NotReady))
        }
        fn search(&self, _league: &str, _query: &Value) -> Result<SearchResult, NetError> {
            self.asked.lock().unwrap().push("search".into());
            self.searches.lock().unwrap().pop_front().unwrap_or_else(|| Ok(busca(3)))
        }
        fn fetch_listings(&self, ids: &[String], _query_id: &str) -> Result<Vec<Value>, NetError> {
            self.asked.lock().unwrap().push(format!("fetch {}", ids.len()));
            self.fetches.lock().unwrap().pop_front().unwrap_or(Ok(()))?;
            Ok(ids.iter().map(|id| json!({ "id": id })).collect())
        }
        fn exchange(&self, _league: &str, _query: &Value) -> Result<ExchangeResult, NetError> {
            Err(NetError::new(NetErrorKind::NotReady))
        }
        fn ninja(&self, _league: &str, _kind: &str) -> Result<Option<NinjaPrices>, NetError> {
            Ok(None)
        }
    }

    fn todos(_: &Value) -> bool {
        true
    }

    fn busca(n: usize) -> SearchResult {
        SearchResult { id: "Q1".into(), result: (0..n).map(|i| format!("{i:02x}")).collect(), total: n as u64, inexact: false, complexity: None }
    }

    /// A tela de mentira: guarda as esperas e o progresso, e aperta Parar depois de `stop_after` dormidas.
    #[derive(Default)]
    struct Tela {
        stop: AtomicBool,
        waits: Mutex<Vec<u64>>,
        progress: Mutex<Vec<(usize, usize)>>,
        slept_ms: AtomicU64,
        stop_after_ms: Option<u64>,
    }

    impl Watch for Tela {
        fn stopped(&self) -> bool {
            self.stop.load(Ordering::SeqCst)
        }
        fn waiting(&self, seconds: u64) {
            self.waits.lock().unwrap().push(seconds);
        }
        fn fetched(&self, got: usize, total: usize) {
            self.progress.lock().unwrap().push((got, total));
        }
    }

    impl Tela {
        fn sleeper(&self) -> impl Fn(Duration) + '_ {
            move |step| {
                let total = self.slept_ms.fetch_add(step.as_millis() as u64, Ordering::SeqCst) + step.as_millis() as u64;
                if self.stop_after_ms.is_some_and(|after| total >= after) {
                    self.stop.store(true, Ordering::SeqCst);
                }
            }
        }
    }

    #[test]
    fn lote_baixa_so_as_paginas_pedidas() {
        let site = Site::default();
        let tela = Tela::default();
        let lote = fetch_pages(&site, &busca(47), 3, &todos, &tela, &tela.sleeper());
        assert_eq!(lote.listings.len(), 30);
        assert_eq!(*site.asked.lock().unwrap(), ["fetch 10", "fetch 10", "fetch 10"]);
        assert_eq!(*tela.progress.lock().unwrap(), [(0, 30), (10, 30), (20, 30), (30, 30)]);
        let curto = fetch_pages(&site, &busca(12), 5, &todos, &tela, &tela.sleeper());
        assert_eq!(curto.listings.len(), 12, "a última página vem com o que sobrou");
        assert_eq!((curto.stopped, curto.error), (false, None));
    }

    /// O anúncio que não serve é reposto com as páginas seguintes, até o total pedido, o fim da busca ou o teto do lote.
    #[test]
    fn lote_repoe_o_que_nao_serve() {
        let tela = Tela::default();
        let baixados = |n: usize, pages: usize, fits: &dyn Fn(&Value) -> bool| {
            let site = Site::default();
            fetch_pages(&site, &busca(n), pages, fits, &tela, &tela.sleeper()).listings.len()
        };
        // Serve metade: duas páginas pedidas viram quatro.
        let par = |anuncio: &Value| anuncio["id"].as_str().is_some_and(|id| id.ends_with(['0', '2', '4', '6', '8', 'a', 'c', 'e']));
        assert_eq!(baixados(100, 2, &par), 40);
        assert_eq!(tela.progress.lock().unwrap()[..3], [(0, 20), (10, 25), (20, 30)]);
        assert_eq!(baixados(27, 2, &par), 27, "a busca acabou antes");
        assert_eq!(baixados(250, 1, &|_| false), MAX_PAGES * PAGE_SIZE, "o teto");
    }

    #[test]
    fn lote_espera_o_tempo_que_o_site_manda_e_segue() {
        let site = Site::default();
        site.fetches.lock().unwrap().extend([Ok(()), Err(NetError::retry_in(NetErrorKind::MustWait, 4))]);
        let tela = Tela::default();
        let lote = fetch_pages(&site, &busca(30), 3, &todos, &tela, &tela.sleeper());
        assert_eq!(lote.listings.len(), 30);
        assert_eq!(*tela.waits.lock().unwrap(), [4, 0], "avisa a espera e o fim dela");
        assert_eq!(tela.slept_ms.load(Ordering::SeqCst), 4000);
        assert_eq!(site.asked.lock().unwrap().len(), 4, "o pedido que esperou sai de novo");
    }

    #[test]
    fn lote_para_no_429_e_guarda_o_que_chegou() {
        let site = Site::default();
        site.fetches.lock().unwrap().extend([Ok(()), Err(NetError::retry_in(NetErrorKind::RateLimited, 60))]);
        let tela = Tela::default();
        let lote = fetch_pages(&site, &busca(30), 3, &todos, &tela, &tela.sleeper());
        assert_eq!(lote.listings.len(), 10);
        assert_eq!(lote.error.map(|e| e.kind), Some(NetErrorKind::RateLimited));
        assert_eq!(site.asked.lock().unwrap().len(), 2, "depois do 429 nada mais sai");
        assert!(tela.waits.lock().unwrap().is_empty(), "429 não vira espera");
    }

    #[test]
    fn lote_para_no_meio_da_espera_quando_o_jogador_pede() {
        let site = Site::default();
        site.fetches.lock().unwrap().extend([Ok(()), Err(NetError::retry_in(NetErrorKind::MustWait, 10))]);
        let tela = Tela { stop_after_ms: Some(1000), ..Tela::default() };
        let lote = fetch_pages(&site, &busca(30), 3, &todos, &tela, &tela.sleeper());
        assert!(lote.stopped);
        assert_eq!(lote.listings.len(), 10);
        assert!(tela.slept_ms.load(Ordering::SeqCst) < 1500, "não dorme a espera inteira");
        assert_eq!(tela.waits.lock().unwrap().last(), Some(&0));
    }

    #[test]
    fn lote_nao_espera_demais_nem_para_sempre() {
        let site = Site::default();
        site.searches.lock().unwrap().push_back(Err(NetError::retry_in(NetErrorKind::MustWait, MAX_WAIT_S + 1)));
        let tela = Tela::default();
        let longa = search(&site, "Standard", &json!({}), &tela, &tela.sleeper());
        assert_eq!(longa.unwrap_err().kind, NetErrorKind::MustWait, "espera longa demais devolve o erro");
        assert_eq!(tela.slept_ms.load(Ordering::SeqCst), 0);
        site.searches.lock().unwrap().extend((0..MAX_TRIES).map(|_| Err(NetError::retry_in(NetErrorKind::MustWait, 1))));
        let teimosa = search(&site, "Standard", &json!({}), &tela, &tela.sleeper());
        assert!(teimosa.is_err(), "depois de {MAX_TRIES} tentativas, desiste");
        let ok = search(&site, "Standard", &json!({}), &tela, &tela.sleeper()).unwrap();
        assert_eq!(ok.map(|s| s.result.len()), Some(3));
    }
}
