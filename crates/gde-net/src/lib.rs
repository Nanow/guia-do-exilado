//! A rede do Guia do Exilado. Porte de `electron/trade.cjs` (site de trade e poe.ninja) e de
//! `electron/updater.cjs` (GitHub Releases).
//!
//! **Contrato fixado em 02/12/2026, antes da implementação**, para a checagem de preço e a Economia serem escritas
//! ao mesmo tempo que o cliente: a interface conversa com o [`TradeApi`] e não com o [`TradeClient`] concreto, então
//! cada tela se testa com um cliente de mentira, sem rede.
//!
//! Regras que valem para o crate inteiro (as mesmas do app em Electron):
//! - **lista fechada de hosts** — nada sai para um endereço fora dela;
//! - **`User-Agent` só com o nome e a versão do app**, nada pessoal;
//! - um pedido por ação do jogador, limites lidos dos cabeçalhos `X-Rate-Limit-*`, espera longa vira aviso (não fila);
//! - tudo é **bloqueante** (sem tokio): quem chama roda numa thread e devolve o resultado à interface;
//! - nenhuma mensagem de erro em texto fixo: o erro é um [`NetError`] e a interface escolhe o texto no dicionário.
//!
//! | Módulo | O quê |
//! | --- | --- |
//! | [`trade`] | o [`TradeApi`] e o [`TradeClient`]: site de trade, poe.ninja, cache em memória e as listas em disco |
//! | [`batch`] | o lote da busca de upgrades: uma busca e algumas páginas, esperando o que o site manda, com botão de parar |
//! | [`gate`] | os limites de uma família de pedidos ([`RateGate`]), pelos cabeçalhos `X-Rate-Limit-*` |
//! | [`http`] | o transporte (`ureq` 3, rustls), a lista de hosts e o [`NoNetwork`] dos testes |
//! | [`pob_code`] | o código do PoB2 num site de código, para a "Minha build" (um GET, mesmo host, 5 MB) |
//! | [`updater`] | a última Release do GitHub e a troca do AppImage no lugar, com tamanho e SHA-256 |

pub mod batch;
pub mod error;
pub mod gate;
pub mod http;
pub mod pob_code;
pub mod trade;
pub mod updater;

pub use error::{NetError, NetErrorKind};
pub use trade::{
    ExchangeResult, League, Leagues, NinjaLine, NinjaPrices, NinjaUnique, NinjaUniques, SearchResult, TradeApi,
    TradeClient, TradeData, NINJA_TYPES, NINJA_UNIQUE_TYPES,
};
pub use gate::RateGate;
pub use http::{NoNetwork, Reply, Request, Transport};
