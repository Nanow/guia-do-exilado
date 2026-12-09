//! Progresso guardado em `state.json`, no **mesmo formato do app em Electron** (`PersistedState` de
//! `models.ts` e os padrões de `state.service.ts`).
//!
//! Os dois apps leem o mesmo arquivo (o app em Electron continua no Windows), então os nomes dos campos são
//! os de hoje.

use serde::{Deserialize, Serialize};

/// Onde o jogador parou no guia.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideState {
    pub step_id: Option<String>,
}

/// Uma campanha cronometrada: um tempo por ato.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TimerRun {
    pub id: String,
    /// Quando começou, em ISO-8601 (`toISOString()` no app em Electron).
    pub started_at: String,
    /// Segundos de cada ato, sempre com [`crate::timer::TIMER_ACTS`] posições.
    pub acts: Vec<f64>,
    pub finished: bool,
    /// O personagem dono da campanha (a regra do personagem novo, em `timer.rs`). O app em Electron não conhece: se
    /// ele regravar o arquivo sem o campo, a campanha só volta a não ter dono. O nome é o do `upstream`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character: Option<String>,
}

/// Estado do cronômetro.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TimerState {
    pub run: Option<TimerRun>,
    pub current_act: u32,
    pub manual_pause: bool,
}

impl Default for TimerState {
    fn default() -> Self {
        Self {
            run: None,
            // Começa no Ato 1, como o `EMPTY` do app em Electron.
            current_act: 1,
            manual_pause: false,
        }
    }
}

/// O `state.json` inteiro.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PersistedState {
    pub guide: GuideState,
    pub timer: TimerState,
    /// Campanhas anteriores, da mais nova para a mais velha.
    pub history: Vec<TimerRun>,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn arquivo_vazio_comeca_no_ato_1() {
        let estado: PersistedState = serde_json::from_str("{}").unwrap();
        assert_eq!(estado.timer.current_act, 1);
        assert_eq!(estado.timer.run, None);
        assert!(!estado.timer.manual_pause);
        assert_eq!(estado.guide.step_id, None);
        assert!(estado.history.is_empty());
    }

    #[test]
    fn grava_com_os_nomes_de_hoje() {
        let estado = PersistedState {
            guide: GuideState {
                step_id: Some("a1-02".into()),
            },
            timer: TimerState {
                run: Some(TimerRun {
                    id: "x".into(),
                    started_at: "2026-11-30T12:00:00.000Z".into(),
                    acts: vec![1.5, 0.0],
                    finished: false,
                    character: Some("Exilado".into()),
                }),
                current_act: 2,
                manual_pause: true,
            },
            history: Vec::new(),
        };
        let texto = serde_json::to_string(&estado).unwrap();
        assert!(texto.contains("\"stepId\":\"a1-02\""), "{texto}");
        assert!(texto.contains("\"startedAt\""), "{texto}");
        assert!(texto.contains("\"currentAct\":2"), "{texto}");
        assert!(texto.contains("\"manualPause\":true"), "{texto}");
        assert!(texto.contains("\"character\":\"Exilado\""), "{texto}");
        // Sem dono, a chave nem aparece: o arquivo continua igual ao do app em Electron.
        let sem_dono = TimerRun { id: "y".into(), ..TimerRun::default() };
        assert!(!serde_json::to_string(&sem_dono).unwrap().contains("character"));
        // Ida e volta sem perder nada.
        assert_eq!(
            serde_json::from_str::<PersistedState>(&texto).unwrap(),
            estado
        );
    }

    /// O app em Electron junta o guardado com o padrão num nível só (`{...EMPTY.timer, ...s.timer}`), então
    /// uma seção pela metade não apaga o resto.
    #[test]
    fn secao_pela_metade_mantem_o_padrao() {
        let estado: PersistedState =
            serde_json::from_str(r#"{"timer":{"manualPause":true}}"#).unwrap();
        assert!(estado.timer.manual_pause);
        assert_eq!(estado.timer.current_act, 1);
    }
}
