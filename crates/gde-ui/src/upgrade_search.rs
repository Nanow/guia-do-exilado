//! A busca de upgrades rodando (Fase C5 de `docs/PLANO_COMPARADOR_POB2.md`): o PoB2 calcula os pesos do slot, o site
//! público devolve os anúncios (o lote do `gde-net`), e cada anúncio volta ao PoB2 para o antes e depois na build.
//!
//! Roda inteira numa thread ([`run`] é bloqueante). A tela acompanha pelo [`Shared`] (o progresso e o botão de parar),
//! lido a cada pulso do app. O motor é o mesmo do card ([`Motor`]): ele fica preso só enquanto calcula (os pesos e
//! cada anúncio), nunca durante a espera pelo site, então o card no jogo continua respondendo no meio de uma busca.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gde_core::data::ReverseNames;
use gde_core::item::lang::PtDicts;
use gde_core::pob::trade::{listing_from_fetch, StatWeight, TradeWeights, WeightOptions};
use gde_core::pob::upgrade::{
    self as pob_upgrade, attribute_needs, build_search, is_complex, loosen, shrink, without_forbidden, AttrNeed, Candidate,
    Requirements, UpgradeFilters, MAX_ADJUST,
};
use gde_core::pob::verdict::{self as pob_verdict, Attr};
use gde_core::pob::wanted::{off_site, on_site, Asked, Refusal};
use gde_core::price::{PriceData, RawStatGroup, RawStaticGroup};
use gde_core::price::check::CurrencyValues;
use gde_net::batch::{self, Watch};
use gde_net::{NetError, NetErrorKind, TradeApi};
use gde_pob::{Code, Failure};

use crate::comparator::{english_text, Motor, Problem, Using, WeightsAsk};

/// O que buscar.
#[derive(Clone)]
pub struct Request {
    pub program: PathBuf,
    pub build: PathBuf,
    /// A habilidade principal escolhida no Guia para a build (`None`: a do PoB2) e o conjunto de armas escolhido na tela.
    pub using: Using,
    /// O slot do PoB2 (`Helmet`, `Ring 1`).
    pub slot: String,
    /// O item copiado no jogo (pelo popup), que fica no slot durante a conta dos pesos.
    pub item: Option<String>,
    pub weights: Vec<StatWeight>,
    pub options: WeightOptions,
    pub filters: UpgradeFilters,
    /// O que o item precisa ter e o que não pode ter, escolhido pelo jogador.
    pub asked: Asked,
    /// Só o que a build consegue usar: o filtro de requisitos com o nível e os atributos da build.
    pub wearable: bool,
    /// A liga; vazia é a sugerida pelo site.
    pub league: String,
    pub pt: Option<Arc<PtDicts>>,
    pub api: Arc<dyn TradeApi>,
    pub names: Arc<ReverseNames>,
}

/// A etapa em que a busca está.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Weights,
    Search,
    Fetch,
    Simulate,
}

impl Step {
    pub const ALL: [Self; 4] = [Self::Weights, Self::Search, Self::Fetch, Self::Simulate];

    pub fn number(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0) + 1
    }
}

/// Onde a busca está, para a tela.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Progress {
    pub step: Step,
    /// Quantos anúncios a busca achou no site.
    pub found: Option<u64>,
    /// Anúncios baixados e a baixar.
    pub got: usize,
    pub to_get: usize,
    /// Anúncios já simulados.
    pub simulated: usize,
    /// Esperando o site (segundos).
    pub wait: Option<u64>,
}

/// O que a thread e a tela dividem.
#[derive(Debug, Default)]
pub struct Shared {
    stop: AtomicBool,
    progress: Mutex<Progress>,
}

impl Shared {
    /// O botão de parar: a busca termina com o que já chegou.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::SeqCst);
    }

    pub fn progress(&self) -> Progress {
        self.lock().clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Progress> {
        self.progress.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A busca entrou nesta etapa (a thread avisa; o exemplo de captura também usa).
    pub fn step(&self, step: Step) {
        self.lock().step = step;
    }
}

impl Watch for Shared {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }

    fn waiting(&self, seconds: u64) {
        self.lock().wait = (seconds > 0).then_some(seconds);
    }

    fn fetched(&self, got: usize, total: usize) {
        let mut progress = self.lock();
        progress.got = got;
        progress.to_get = total;
    }
}

/// Os anúncios que o site trouxe e o Guia tirou, por motivo ([`Asked::refuses`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dropped {
    pub sockets: usize,
    pub blocked: usize,
}

impl Dropped {
    pub fn total(self) -> usize {
        self.sockets + self.blocked
    }

    fn add(&mut self, refusal: Refusal) {
        match refusal {
            Refusal::Sockets => self.sockets += 1,
            Refusal::Blocked => self.blocked += 1,
        }
    }
}

/// A busca pronta (ou parada no meio, com o que chegou).
#[derive(Debug, Clone)]
pub struct Found {
    pub weights: TradeWeights,
    pub asked: Asked,
    pub league: String,
    /// A busca que foi ao site (o corpo) e o id que ele devolveu (para abrir no navegador).
    pub body: serde_json::Value,
    pub search_id: String,
    /// Quantos anúncios o site achou.
    pub total: u64,
    /// Os anúncios simulados, na ordem do site (a tela ordena).
    pub candidates: Vec<Candidate>,
    /// Quantos anúncios chegaram (alguns podem não ter virado candidato: sem item, por exemplo).
    pub fetched: usize,
    /// Os que chegaram e não serviam: o filtro do site não confere tudo o que o jogador pede.
    pub dropped: Dropped,
    pub pages: u8,
    /// O jogador parou no meio.
    pub stopped: bool,
    /// O lote parou por erro da rede; o que chegou antes está em `candidates`.
    pub net_error: Option<NetError>,
    /// O motor caiu no meio da simulação; o que foi simulado antes está em `candidates`.
    pub motor_error: Option<Failure>,
    /// Os atributos que a busca exigiu porque o item de hoje os garante à build (com "Só o que a build consegue usar").
    pub needs: Vec<AttrNeed>,
    /// O site achou a busca complexa demais, e ela saiu de novo com metade dos modificadores.
    pub shrunk: bool,
    /// Quantas buscas de ajuste do peso saíram.
    pub adjusted: u8,
    /// O nome em inglês de cada moeda dos preços, pela lista do site (`exalted` → `Exalted Orb`): a tela acha o ícone
    /// por ele. Pode faltar (a lista não carregou): a tela tem as três de sempre e, sem ícone, escreve o preço.
    pub coins: HashMap<String, String>,
}

/// Por que a busca não saiu.
#[derive(Debug, Clone, PartialEq)]
pub enum SearchProblem {
    /// O motor recusou (inclusive o PoB2 ou a build) ou o item não traduziu.
    Motor(Problem),
    /// A rede (a busca nem saiu).
    Net(NetError),
    /// O PoB2 não achou modificador que melhore o slot.
    NoMods,
    /// O jogador parou antes de a busca sair.
    Stopped,
}

/// A resposta da thread, com os dicionários do português que ela carregou (para guardar).
#[derive(Debug, Clone)]
pub struct Outcome {
    pub result: Result<Found, SearchProblem>,
    pub pt: Option<Arc<PtDicts>>,
}

/// A busca inteira. **Bloqueante**: roda numa thread, com `sleep` para as esperas (o `std::thread::sleep` no app).
pub fn run(motor: &Motor, request: Request, shared: &Shared, sleep: &dyn Fn(Duration)) -> Outcome {
    let Request { program, build, using, slot, item, weights, options, filters, asked, wearable, league, pt, api, names } = request;
    let mut loaded_pt = None;
    let item = match item {
        Some(text) => match english_text(text, pt, api.as_ref(), &names) {
            Ok((text, dicts)) => {
                loaded_pt = dicts;
                Some(text)
            }
            Err(problem) => return Outcome { result: Err(SearchProblem::Motor(problem)), pt: None },
        },
        None => None,
    };
    let mut filters = filters;
    let result = (|| {
        shared.step(Step::Weights);
        // Guardados no motor: buscar de novo o mesmo slot (outro preço, outra página) não refaz a conta.
        let ask = WeightsAsk { slot, item, weights, options };
        let (weights, summary) = motor
            .trade_weights(&program, &build, using, &ask)
            .map_err(|failure| SearchProblem::Motor(Problem::Failed(failure)))?;
        let requirements = summary.as_ref().and_then(requirements_of);
        if wearable && filters.requirements.is_none() {
            filters.requirements = requirements;
        }
        // O que o item de hoje garante à build também é "o que a build consegue usar".
        let needs = if wearable { attribute_needs(&weights) } else { Vec::new() };
        let league = if league.trim().is_empty() {
            api.leagues().map_err(SearchProblem::Net)?.suggested
        } else {
            league
        };

        shared.step(Step::Search);
        filters.sockets = Some(asked.sockets);
        filters.no_mirrored = asked.no_mirrored;
        // A lista do site é a mesma da checagem de preço, guardada no disco; sem modificador escolhido nem atributo que
        // falte, nem se abre.
        let (asked, needs) = if asked.mods.is_empty() && asked.blocked.is_empty() && needs.is_empty() {
            (asked, needs)
        } else {
            let data = api.data().map_err(SearchProblem::Net)?;
            let site = site_stats(&data.stats)?;
            let asked = put_mods(&site, asked, &weights.category, &mut filters);
            let needs = put_needs(&site, needs, &weights.category, &mut filters);
            (asked, needs)
        };
        let mut body = build_search(&weights, &filters).ok_or(SearchProblem::NoMods)?;
        let mut shrunk = false;
        let mut adjusted = 0;
        let mut found = loop {
            match batch::search(api.as_ref(), &league, &body, shared, sleep) {
                Ok(Some(found)) => break found,
                Ok(None) => return Err(SearchProblem::Stopped),
                Err(error) => {
                    let complex = matches!(&error.kind, NetErrorKind::Site(message) if is_complex(message));
                    match complex.then(|| lighter(&body, &mut shrunk)).flatten() {
                        Some(next) => body = next,
                        None => return Err(SearchProblem::Net(error)),
                    }
                }
            }
        };
        // Menos de uma página: o mínimo do grupo de pesos estava alto demais para o mercado.
        while (found.result.len() < pob_upgrade::PAGE_SIZE) && adjusted < MAX_ADJUST {
            let Some(looser) = loosen(&body) else { break };
            match batch::search(api.as_ref(), &league, &looser, shared, sleep) {
                Ok(Some(more)) => {
                    adjusted += 1;
                    body = looser;
                    found = more;
                }
                Ok(None) => return Err(SearchProblem::Stopped),
                // A busca que já deu fica; o ajuste é só um extra.
                Err(_) => break,
            }
        }
        shared.lock().found = Some(found.total);

        shared.step(Step::Fetch);
        // O filtro do site deixa passar anúncio que não serve (o encaixe que já tem runa): as páginas seguintes repõem.
        let fits = |result: &serde_json::Value| {
            listing_from_fetch(result, Some(&weights.category)).is_none_or(|listing| asked.refuses(&listing).is_none())
        };
        let lot = batch::fetch_pages(api.as_ref(), &found, usize::from(filters.pages()), &fits, shared, sleep);
        let pages = u8::try_from(lot.listings.len().div_ceil(pob_upgrade::PAGE_SIZE)).unwrap_or(u8::MAX).max(filters.pages());
        let values = currency(api.as_ref(), &league);

        shared.step(Step::Simulate);
        // O slot que o motor usou, e não o pedido: com o segundo conjunto de armas, a "Weapon 1" é a "Weapon 1 Swap", que é o
        // nome que a comparação de cada anúncio devolve.
        let Simulated { candidates, dropped, motor_error, stopped: stopped_in_sim } =
            simulate(motor, (&program, &build, using), (&weights.slot, &weights.category), &asked, &lot.listings, &values, shared);
        let coins = coin_names(api.as_ref(), &candidates);
        Ok(Found {
            asked,
            league,
            search_id: found.id.clone(),
            total: found.total,
            fetched: lot.listings.len(),
            dropped,
            pages,
            stopped: lot.stopped || stopped_in_sim,
            net_error: lot.error,
            motor_error,
            needs,
            shrunk,
            adjusted,
            candidates,
            coins,
            body,
            weights,
        })
    })();
    Outcome { result, pt: loaded_pt }
}

/// A mesma busca, mais leve, para quando o site a acha complexa demais: primeiro com metade dos modificadores do PoB2
/// (uma vez só); depois, sem o grupo dos proibidos, que o [`simulate`] confere em cada anúncio. `None`: não há mais o
/// que tirar.
fn lighter(body: &serde_json::Value, shrunk: &mut bool) -> Option<serde_json::Value> {
    if let Some(smaller) = shrink(body).filter(|_| !*shrunk) {
        *shrunk = true;
        return Some(smaller);
    }
    without_forbidden(body)
}

/// A lista de modificadores do site (`stats`), pronta para achar o filtro de cada um.
fn site_stats(stats: &serde_json::Value) -> Result<PriceData, SearchProblem> {
    let groups = <Vec<RawStatGroup> as serde::Deserialize>::deserialize(stats)
        .map_err(|_| SearchProblem::Net(NetError::new(NetErrorKind::Parse)))?;
    Ok(PriceData::new(&groups, &[], &[]))
}

/// Põe na busca os modificadores que o jogador exigiu e proibiu, com os ids da lista do site. O exigido que ela não tem
/// fica de fora, e a tela avisa; o proibido, o [`simulate`] confere em cada anúncio.
fn put_mods(site: &PriceData, asked: Asked, category: &str, filters: &mut UpgradeFilters) -> Asked {
    let (mut mods, mut left_out) = (Vec::new(), Vec::new());
    for want in asked.mods {
        match on_site(&want.spec.key, want.min, category, site) {
            Some(filter) => {
                filters.required.push(filter);
                mods.push(want);
            }
            None => left_out.push(want.spec),
        }
    }
    filters.forbidden.extend(asked.blocked.iter().filter_map(|spec| off_site(&spec.key, category, site)));
    let at_least = asked.at_least.filter(|n| (1..mods.len()).contains(n));
    filters.at_least = at_least;
    Asked { mods, at_least, left_out, ..asked }
}

/// O modificador do total do atributo, com a chave da lista de exigidos ([`gde_core::pob::wanted`]).
const fn attr_key(attr: Attr) -> &'static str {
    match attr {
        Attr::Str => "# to strength",
        Attr::Dex => "# to dexterity",
        Attr::Int => "# to intelligence",
    }
}

/// Põe na busca os atributos que a build precisa do item (depois de [`put_mods`]), pelo total de cada um no site, e
/// devolve os que entraram. Fica de fora o que o jogador proibiu (a escolha é dele) e o que a lista do site não tem. Se ele
/// já exigiu o mesmo atributo em "todos", vale o maior mínimo, num filtro só.
fn put_needs(site: &PriceData, needs: Vec<AttrNeed>, category: &str, filters: &mut UpgradeFilters) -> Vec<AttrNeed> {
    let mut kept = Vec::new();
    for need in needs {
        let Some(filter) = on_site(attr_key(need.attr), need.min, category, site) else { continue };
        if filters.forbidden.iter().any(|banned| banned.id == filter.id) {
            continue;
        }
        let all = filters.at_least.is_none();
        match filters.required.iter_mut().find(|asked| all && asked.id == filter.id) {
            Some(asked) => asked.min = Some(asked.min.map_or(need.min, |min| min.max(need.min))),
            None => filters.needed.push(filter),
        }
        kept.push(need);
    }
    kept
}

/// O que a build tem para vestir um item: o nível e os atributos que o PoB2 calculou.
fn requirements_of(summary: &gde_core::pob::BuildSummary) -> Option<Requirements> {
    Some(Requirements {
        level: summary.level,
        str: summary.player("Str")?,
        dex: summary.player("Dex")?,
        int: summary.player("Int")?,
    })
}

/// O nome em inglês das moedas que aparecem nos preços, pela lista do site (a mesma da checagem de preço, guardada no
/// disco). Sem a lista, nada: a tela se vira.
fn coin_names(api: &dyn TradeApi, candidates: &[Candidate]) -> HashMap<String, String> {
    let wanted: HashSet<&str> =
        candidates.iter().filter_map(|c| c.listing.price.as_ref()).map(|price| price.currency.as_str()).collect();
    if wanted.is_empty() {
        return HashMap::new();
    }
    api.data().map_or_else(|_| HashMap::new(), |data| names_in(&data.statics, &wanted))
}

/// Os nomes dos ids pedidos, na lista de moedas e itens avulsos do site (`/data/static`).
fn names_in(statics: &serde_json::Value, wanted: &HashSet<&str>) -> HashMap<String, String> {
    let Ok(groups) = <Vec<RawStaticGroup> as serde::Deserialize>::deserialize(statics) else { return HashMap::new() };
    groups
        .iter()
        .flat_map(|group| &group.entries)
        .filter(|entry| wanted.contains(entry.id.as_str()) && !entry.text.is_empty())
        .map(|entry| (entry.id.clone(), entry.text.clone()))
        .collect()
}

/// Os preços do poe.ninja (sem eles, os candidatos ficam sem preço convertido).
fn currency(api: &dyn TradeApi, league: &str) -> CurrencyValues {
    match api.ninja(league, "Currency") {
        Ok(Some(prices)) => CurrencyValues::new(
            prices.lines.iter().map(|(id, line)| (id.as_str(), line.value)),
            prices.rates.iter().map(|(id, rate)| (id.as_str(), *rate)),
            &prices.primary,
        ),
        _ => CurrencyValues::default(),
    }
}

/// O que saiu da simulação.
struct Simulated {
    candidates: Vec<Candidate>,
    dropped: Dropped,
    motor_error: Option<Failure>,
    stopped: bool,
}

/// Cada anúncio no slot, um por vez (o motor fica livre entre um e outro), e só nele: o PoB2 não calcula os outros slots
/// onde o item cabe (o outro anel, as outras joias). O PoB2 que não lê um item deixa o candidato sem veredito; o motor que
/// cai encerra a simulação. O anúncio que não tem o que o jogador pediu, e o filtro do site deixou passar, nem é simulado.
fn simulate(
    motor: &Motor,
    (program, build, using): (&std::path::Path, &std::path::Path, Using),
    (slot, category): (&str, &str),
    asked: &Asked,
    listings: &[serde_json::Value],
    values: &CurrencyValues,
    shared: &Shared,
) -> Simulated {
    let mut out = Simulated { candidates: Vec::new(), dropped: Dropped::default(), motor_error: None, stopped: false };
    for result in listings {
        if shared.stopped() {
            out.stopped = true;
            break;
        }
        let Some(listing) = listing_from_fetch(result, Some(category)) else { continue };
        if let Some(refusal) = asked.refuses(&listing) {
            out.dropped.add(refusal);
        } else {
            let verdict = motor.session(program, build, using, |client, _| client.evaluate_in(&listing.item_text, Some(slot)));
            let verdict = match verdict {
                Ok(comparison) => pob_verdict::judge(&comparison).slots.into_iter().find(|v| v.slot == slot),
                Err(failure) if worker_down(failure.code) => {
                    out.motor_error = Some(failure);
                    break;
                }
                Err(_) => None,
            };
            out.candidates.push(Candidate::new(listing, verdict, values));
        }
        shared.lock().simulated = out.candidates.len() + out.dropped.total();
    }
    out
}

/// O motor em si caiu (e não só recusou um item).
fn worker_down(code: Code) -> bool {
    matches!(code, Code::WorkerDied | Code::WorkerTimeout | Code::WorkerFailed | Code::PobBootFailed | Code::NotOpen)
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::pob::wanted::Want;

    #[test]
    fn o_nome_das_moedas_sai_da_lista_do_site() {
        let statics = serde_json::json!([
            { "id": "Currency", "entries": [
                { "id": "exalted", "text": "Exalted Orb", "image": "/a.png" },
                { "id": "annul", "text": "Orb of Annulment" },
                { "id": "chaos", "text": "Chaos Orb" }
            ]},
            { "id": "Fragments", "entries": [{ "id": "sep", "text": "" }] }
        ]);
        let wanted = HashSet::from(["exalted", "annul", "mirror", "sep"]);
        let names = names_in(&statics, &wanted);
        assert_eq!(names.get("exalted").map(String::as_str), Some("Exalted Orb"));
        assert_eq!(names.get("annul").map(String::as_str), Some("Orb of Annulment"));
        assert!(!names.contains_key("chaos"), "só as moedas dos preços");
        assert!(!names.contains_key("mirror") && !names.contains_key("sep"), "sem nome, nada");
        assert!(names_in(&serde_json::json!({ "erro": 1 }), &wanted).is_empty(), "a lista estranha não derruba a busca");
    }

    #[test]
    fn o_exigido_e_o_proibido_viram_filtro_e_o_que_o_site_nao_tem_fica_de_fora() {
        let da_bota = |key: &str| {
            gde_core::pob::wanted::catalog("Boots", None).iter().find(|spec| spec.key == key).expect("o modificador")
        };
        let ms = Want { spec: da_bota("#% increased movement speed"), min: 30.0 };
        let raridade = Want { spec: da_bota("#% increased rarity of items found"), min: 11.0 };
        let (vida, regen) = (da_bota("# to maximum life"), da_bota("# life regeneration per second"));
        let lista = serde_json::json!([
            { "id": "pseudo", "entries": [{ "id": "pseudo.velocidade", "text": "#% increased Movement Speed" }] },
            { "id": "explicit", "entries": [
                { "id": "explicit.velocidade", "text": "#% increased Movement Speed" },
                { "id": "explicit.vida", "text": "# to maximum Life" }
            ] }
        ]);
        let mut filters = UpgradeFilters::default();
        let pedido = Asked {
            mods: vec![ms.clone(), raridade.clone()],
            at_least: Some(1),
            blocked: vec![vida, regen],
            sockets: 1,
            ..Asked::default()
        };
        let site = site_stats(&lista).expect("a lista");
        let asked = put_mods(&site, pedido, "armour.boots", &mut filters);
        assert_eq!(filters.required.len(), 1);
        assert_eq!((filters.required[0].id.as_str(), filters.required[0].min), ("pseudo.velocidade", Some(30.0)));
        assert_eq!((asked.mods, asked.left_out), (vec![ms], vec![raridade.spec]));
        assert_eq!((asked.at_least, filters.at_least), (None, None), "sobrou um só: ele é obrigatório");
        // O proibido que o site não tem continua no pedido: quem tira é o Guia, anúncio por anúncio.
        assert_eq!(filters.forbidden.iter().map(|f| (f.id.as_str(), f.min)).collect::<Vec<_>>(), [("explicit.vida", None)]);
        assert_eq!((asked.blocked.len(), asked.sockets), (2, 1));
        assert!(site_stats(&serde_json::json!({ "erro": 1 })).is_err(), "lista estranha");
    }

    /// O atributo que a build precisa vai pelo total do site; o proibido pelo jogador fica de fora, e o que ele já exigiu
    /// em "todos" fica com o maior mínimo.
    #[test]
    fn o_atributo_que_a_build_precisa_vai_pelo_total_do_site() {
        let lista = serde_json::json!([
            { "id": "pseudo", "entries": [
                { "id": "pseudo.int", "text": "+# total to Intelligence" },
                { "id": "pseudo.str", "text": "+# total to Strength" }
            ] },
            { "id": "explicit", "entries": [
                { "id": "explicit.int", "text": "# to Intelligence" },
                { "id": "explicit.str", "text": "# to Strength" }
            ] }
        ]);
        let site = site_stats(&lista).expect("a lista");
        let falta = |attr, min| AttrNeed { attr, min, have: 59.0, need: 93.0 };
        let mut filters = UpgradeFilters::default();
        let ficou = put_needs(&site, vec![falta(Attr::Int, 34.0), falta(Attr::Dex, 5.0)], "accessory.amulet", &mut filters);
        assert_eq!(ficou, vec![falta(Attr::Int, 34.0)], "a lista não tem a Destreza");
        assert_eq!(filters.needed.len(), 1);
        let int = &filters.needed[0];
        assert_eq!((int.id.as_str(), int.same.as_deref(), int.min), ("pseudo.int", Some("explicit.int"), Some(34.0)));

        // O jogador proibiu a Força: a escolha é dele.
        let mut filters = UpgradeFilters::default();
        filters.forbidden.push(gde_core::pob::wanted::off_site("# to strength", "accessory.amulet", &site).unwrap());
        assert!(put_needs(&site, vec![falta(Attr::Str, 10.0)], "accessory.amulet", &mut filters).is_empty());
        assert!(filters.needed.is_empty());

        // Já exigida em "todos", com 20: vale 34, num filtro só. No "pelo menos N", vai à parte.
        let mut filters = UpgradeFilters::default();
        filters.required.push(gde_core::pob::wanted::on_site("# to intelligence", 20.0, "accessory.amulet", &site).unwrap());
        put_needs(&site, vec![falta(Attr::Int, 34.0)], "accessory.amulet", &mut filters);
        assert_eq!((filters.required[0].min, filters.needed.len()), (Some(34.0), 0));
        filters.at_least = Some(1);
        put_needs(&site, vec![falta(Attr::Int, 40.0)], "accessory.amulet", &mut filters);
        assert_eq!((filters.required[0].min, filters.needed.len()), (Some(34.0), 1));
    }

    /// O site recusou por complexa: primeiro menos modificadores do PoB2, depois sem os proibidos, e então acabou.
    #[test]
    fn a_busca_complexa_demais_fica_mais_leve_em_dois_passos() {
        let mods: Vec<_> = (0..12).map(|i| serde_json::json!({ "id": format!("explicit.stat_{i}") })).collect();
        let corpo = serde_json::json!({ "query": { "stats": [
            { "type": "count", "value": { "min": 3 }, "filters": mods },
            { "type": "not", "filters": [{ "id": "explicit.vida" }] }
        ] } });
        let mut cortada = false;
        let menor = lighter(&corpo, &mut cortada).expect("corta");
        assert!(cortada);
        assert_eq!((pob_upgrade::weighted_count(&menor), menor["query"]["stats"].as_array().map(Vec::len)), (6, Some(2)));
        let sem = lighter(&menor, &mut cortada).expect("tira os proibidos");
        assert_eq!((pob_upgrade::weighted_count(&sem), sem["query"]["stats"].as_array().map(Vec::len)), (6, Some(1)));
        assert_eq!(lighter(&sem, &mut cortada), None);
    }

    #[test]
    fn as_etapas_contam_de_um_a_quatro() {
        assert_eq!(Step::ALL.map(Step::number), [1, 2, 3, 4]);
        let shared = Shared::default();
        shared.fetched(10, 30);
        shared.waiting(4);
        assert_eq!(shared.progress().wait, Some(4));
        shared.waiting(0);
        assert_eq!((shared.progress().got, shared.progress().to_get, shared.progress().wait), (10, 30, None));
        assert!(!shared.stopped());
        shared.stop();
        assert!(shared.stopped());
    }
}
