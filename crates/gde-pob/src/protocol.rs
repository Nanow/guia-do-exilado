//! A conversa entre o app e o processo `--pob`: JSON compacto, **uma linha por mensagem**, como a PR do `upstream` fazia
//! com o sidecar dela (`docs/PLANO_COMPARADOR_POB2.md`, seção 1.3), mas com os métodos e as respostas do Guia.
//!
//! Pedido: `{"id":1,"method":"evaluate","params":{"item":"...","build":"/.../b.xml"}}`. Resposta:
//! `{"id":1,"ok":true,"result":{"kind":"comparison",...}}` ou `{"id":1,"ok":false,"error":{"code":"ITEM_PARSE_FAILED",
//! "message":"..."}}`. O processo responde um pedido por vez, na ordem.

use std::fmt;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use gde_core::pob::skills::SkillDps;
use gde_core::pob::{BuildSummary, Comparison};
use gde_core::pob::trade::{StatWeight, TradeWeights, WeightOptions};

/// O que o app pede.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum Call {
    /// O estado do processo; não sobe nada.
    Ping,
    /// Sobe o PoB2 da pasta (a da `Launch.lua`). A mesma pasta reaproveita o motor aberto; outra fecha o antigo.
    Open { program: PathBuf },
    /// Carrega a build `.xml`. Com `main`, o grupo de gemas que vira a habilidade principal (veja `Evaluate`).
    LoadBuild {
        path: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main: Option<u32>,
    },
    /// Compara um item copiado (o texto do Ctrl+C do jogo, em inglês). Com `build`, recarrega antes se o arquivo mudou ou
    /// se o processo ainda não a tem (depois de uma queda, por exemplo).
    ///
    /// `main` é a habilidade principal escolhida no Guia (o grupo de gemas, a partir de 1), posta só na memória antes da
    /// conta; `None`, a que a build trouxe. Vai em todo pedido com a build, para valer também depois de o processo fechar e
    /// abrir de novo.
    ///
    /// Com `slot` (`Ring 1`), o item só é comparado nesse slot (a busca de upgrades); sem ele, em todos onde cabe.
    ///
    /// `weapon_set` é o conjunto de armas escolhido na busca de upgrades (1, 2 ou 3), aberto só na memória; `None`, o que a
    /// build trouxe. Como o `main`, vai em todo pedido da busca.
    Evaluate {
        item: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        slot: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weapon_set: Option<u32>,
    },
    /// Os pesos da busca de upgrades para um slot da build (`Helmet`, `Ring 1`), pela conta do gerador de busca do PoB2.
    /// Com `item` (o texto do Ctrl+C do jogo, em inglês), o item fica no slot só na memória, durante a conta. `weights`
    /// vazio: os de fábrica (`FullDPS` 1,0 e `TotalEHP` 0,5). `build`, `main` e `weapon_set` como no `Evaluate`.
    TradeQuery {
        slot: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        item: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main: Option<u32>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        weights: Vec<StatWeight>,
        #[serde(default)]
        options: WeightOptions,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        weapon_set: Option<u32>,
    },
    /// O resumo da build carregada com a habilidade principal do pedido. `build` e `main` como no `Evaluate`.
    Summary {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main: Option<u32>,
    },
    /// As habilidades da build carregada: o DPS de cada grupo de gemas como principal. `build` e `main` como no
    /// `Evaluate` (no fim, a principal volta a ser a de `main`).
    Skills {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        build: Option<PathBuf>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        main: Option<u32>,
    },
    /// Responde e fecha.
    Shutdown,
}

impl Call {
    /// O nome do método, para as mensagens de erro.
    pub fn method(&self) -> &'static str {
        match self {
            Self::Ping => "ping",
            Self::Open { .. } => "open",
            Self::LoadBuild { .. } => "load_build",
            Self::Evaluate { .. } => "evaluate",
            Self::TradeQuery { .. } => "trade_query",
            Self::Summary { .. } => "summary",
            Self::Skills { .. } => "skills",
            Self::Shutdown => "shutdown",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Request {
    pub id: u64,
    #[serde(flatten)]
    pub call: Call,
}

/// O que o processo responde.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Reply {
    Status(Status),
    Build(BuildSummary),
    Comparison(Comparison),
    TradeWeights(TradeWeights),
    /// As habilidades da build, na ordem dos grupos de gemas.
    Skills { skills: Vec<SkillDps> },
    Bye,
}

/// O que o processo tem aberto.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// A pasta do PoB2 aberta.
    pub program: Option<PathBuf>,
    /// A versão do PoB2, do `manifest.xml`.
    pub version: Option<String>,
    /// A build carregada.
    pub build: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Response {
    pub id: u64,
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<Reply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<Failure>,
}

impl Response {
    pub fn new(id: u64, outcome: Result<Reply, Failure>) -> Self {
        match outcome {
            Ok(reply) => Self { id, ok: true, result: Some(reply), error: None },
            Err(failure) => Self { id, ok: false, result: None, error: Some(failure) },
        }
    }

    pub fn into_result(self) -> Result<Reply, Failure> {
        match (self.ok, self.result, self.error) {
            (true, Some(reply), _) => Ok(reply),
            (_, _, Some(failure)) => Err(failure),
            _ => Err(Failure::new(Code::WorkerFailed, "resposta do motor sem resultado nem erro")),
        }
    }
}

/// Por que um pedido não deu certo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    pub code: Code,
    /// Para o log e para quem depura; a tela mostra o texto do código, nos dois idiomas.
    pub message: String,
}

impl Failure {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

/// Os motivos, com os nomes da PR onde há equivalente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Code {
    /// A pasta não tem a `Launch.lua` do PoB2.
    PobPathInvalid,
    /// O PoB2 parou ao subir (versão que o Guia não conhece, arquivo faltando).
    PobBootFailed,
    /// Pedido de build ou item antes de abrir o PoB2.
    NotOpen,
    BuildNotFound,
    /// Maior que [`gde_core::pob::MAX_BUILD_BYTES`].
    BuildTooBig,
    BuildParseFailed,
    NoBuildLoaded,
    /// O PoB2 não reconheceu o item (texto que não é item, base que ele não conhece).
    ItemParseFailed,
    /// Item que a comparação ainda não trata (frascos e talismãs: o PoB2 os compara de outro jeito).
    ItemUnsupported,
    /// A busca pediu um slot que a build não tem.
    SlotInvalid,
    /// O PoB2 não monta busca para o slot (charm, o item do slot sem categoria no site).
    SlotUnsupported,
    /// A busca pediu uma mão sem arma e sem item copiado: a categoria da busca sai do item da mão.
    SlotEmpty,
    /// A busca pediu um conjunto de armas que a habilidade principal não usa: a arma dele não muda número nenhum.
    WeaponSetUnused,
    /// O item copiado não cabe no slot da busca.
    BaselineInvalid,
    /// O PoB2 não tem o `Data/QueryMods.lua`, a lista de modificadores do site de trade (o Guia não deixa o PoB2 baixar).
    QueryModsMissing,
    CalcFailed,
    InvalidInput,
    UnknownMethod,
    /// O processo não respondeu no prazo (e foi fechado).
    WorkerTimeout,
    /// O processo fechou no meio (ou não abriu).
    WorkerDied,
    /// Resposta que não se entende.
    WorkerFailed,
    /// Código que este app não conhece (de um processo mais novo).
    #[serde(other)]
    Unknown,
}

#[cfg(test)]
mod tests {
    use super::*;

    use serde_json::json;

    #[test]
    fn o_pedido_e_uma_linha_com_id_metodo_e_parametros() {
        let pedido = Request {
            id: 7,
            call: Call::Evaluate { item: "Rarity: Rare".into(), build: Some("/b.xml".into()), main: None, slot: None, weapon_set: None },
        };
        let texto = serde_json::to_string(&pedido).unwrap();
        assert!(!texto.contains('\n'), "uma linha só");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&texto).unwrap(),
            json!({ "id": 7, "method": "evaluate", "params": { "item": "Rarity: Rare", "build": "/b.xml" } })
        );
        assert_eq!(serde_json::from_str::<Request>(&texto).unwrap(), pedido);
        let ping = serde_json::from_str::<Request>(r#"{"id":1,"method":"ping"}"#).unwrap();
        assert_eq!(ping.call, Call::Ping, "sem parâmetros");
        let sem_build = serde_json::from_str::<Request>(r#"{"id":2,"method":"evaluate","params":{"item":"x"}}"#).unwrap();
        assert_eq!(sem_build.call, Call::Evaluate { item: "x".into(), build: None, main: None, slot: None, weapon_set: None });
        let num_slot =
            serde_json::from_str::<Request>(r#"{"id":3,"method":"evaluate","params":{"item":"x","slot":"Ring 1"}}"#).unwrap();
        assert_eq!(
            num_slot.call,
            Call::Evaluate { item: "x".into(), build: None, main: None, slot: Some("Ring 1".into()), weapon_set: None },
            "a busca de upgrades pede um slot só"
        );
        let busca = Request {
            id: 8,
            call: Call::TradeQuery {
                slot: "Ring 1".into(),
                item: None,
                build: Some("/b.xml".into()),
                main: Some(3),
                weights: vec![StatWeight::new("Life", 2.0)],
                options: WeightOptions::default(),
                weapon_set: None,
            },
        };
        assert_eq!(
            serde_json::to_value(&busca).unwrap(),
            json!({ "id": 8, "method": "trade_query", "params": {
                "slot": "Ring 1",
                "build": "/b.xml",
                "main": 3,
                "weights": [{ "stat": "Life", "weight": 2.0 }],
                "options": { "include_corrupted": true, "include_runes": false }
            } })
        );
        assert_eq!(busca.call.method(), "trade_query");
        let minima = serde_json::from_str::<Request>(r#"{"id":9,"method":"trade_query","params":{"slot":"Helmet"}}"#).unwrap();
        assert_eq!(
            minima.call,
            Call::TradeQuery {
                slot: "Helmet".into(),
                item: None,
                build: None,
                main: None,
                weights: Vec::new(),
                options: WeightOptions::default(),
                weapon_set: None,
            },
            "só o slot: o resto cai no padrão"
        );
        assert!(serde_json::from_str::<Request>(r#"{"id":3,"method":"apagar_tudo"}"#).is_err(), "método desconhecido");
    }

    #[test]
    fn a_resposta_tem_resultado_ou_erro() {
        let ok = Response::new(1, Ok(Reply::Status(Status { version: Some("0.23.1".into()), ..Status::default() })));
        let texto = serde_json::to_string(&ok).unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&texto).unwrap(),
            json!({ "id": 1, "ok": true, "result": { "kind": "status", "program": null, "version": "0.23.1", "build": null } })
        );
        assert_eq!(serde_json::from_str::<Response>(&texto).unwrap().into_result(), ok.into_result());
        let erro = Response::new(2, Err(Failure::new(Code::ItemParseFailed, "sem base")));
        let texto = serde_json::to_string(&erro).unwrap();
        assert!(texto.contains(r#""code":"ITEM_PARSE_FAILED""#), "{texto}");
        assert_eq!(serde_json::from_str::<Response>(&texto).unwrap().into_result().unwrap_err().code, Code::ItemParseFailed);
        let futuro = r#"{"id":3,"ok":false,"error":{"code":"CODIGO_NOVO","message":"x"}}"#;
        assert_eq!(serde_json::from_str::<Response>(futuro).unwrap().into_result().unwrap_err().code, Code::Unknown);
        let vazia = Response { id: 4, ok: true, result: None, error: None };
        assert_eq!(vazia.into_result().unwrap_err().code, Code::WorkerFailed);
    }
}
