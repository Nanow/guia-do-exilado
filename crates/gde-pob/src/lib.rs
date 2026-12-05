//! O motor do Path of Building 2 dentro do Guia (Fase C2 do comparador, `docs/PLANO_COMPARADOR_POB2.md`).
//!
//! O Guia não traz o PoB2: usa o código Lua da instalação do jogador (o Rusty PoB, o oficial, o código-fonte) num LuaJIT
//! embutido pelo `mlua`, no modo seguro. Três peças:
//!
//! - [`engine`]: o motor em si. Sobe o PoB2 sem janela, carrega uma build e compara um item pela mesma conta do tooltip do
//!   PoB2. Uma **cerca** decide o que o Lua pode abrir: só arquivos da pasta do PoB2, nunca a `userdata/` (onde fica o
//!   `Settings.xml`, com o login do jogador na GGG) e nunca gravar nada.
//! - [`server`]: o laço do processo `--pob`, que conversa por JSON, uma linha por mensagem ([`protocol`]). Processo à parte
//!   porque o PoB2 ocupa uns 350 MB, que voltam todos ao sistema quando ele fecha, e uma queda do LuaJIT não derruba o app.
//! - [`client`]: o lado do app. Abre o processo na primeira chamada, espera cada resposta com prazo, abre de novo depois de
//!   uma queda (refazendo a abertura do PoB2 e a carga da build) e fecha depois de um tempo parado.
//!
//! Os tipos do resultado ([`gde_core::pob::Comparison`], [`gde_core::pob::BuildSummary`]) ficam no `gde-core`, onde a regra
//! do veredito vai poder ser testada sem PoB2.

pub mod client;
pub mod engine;
pub mod protocol;
pub mod server;

pub use client::{Client, Timeouts};
pub use engine::Engine;
pub use protocol::{Code, Failure, Status};
