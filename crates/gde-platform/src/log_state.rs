//! O que o app sabe sobre o personagem a partir do log.
//!
//! Porte de `src/app/core/log-watcher.service.ts`: os mesmos campos de estado (área, nível,
//! personagem, tela de login) e as mesmas regras de "este evento é do nosso personagem?", que são
//! a parte com miolo — é o que faz o app não seguir o nível de um companheiro de grupo.
//!
//! Aqui não há `Subject`: o `handle()` devolve o que aconteceu ao vivo, e quem chama repassa para
//! o `gde-core` (`guide_engine`, `maps`, `timer`). A marca `initial` substitui a diferença entre
//! `area$` e `areaEntered$` do app em Electron — mesma informação, um caminho só.

use std::path::PathBuf;

use gde_core::timer::TimerEnv;

use crate::log_watcher::{LogError, LogEvent, LogEventKind};
use crate::platform::Foreground;

/// Em que pé está a leitura do log (o `status` das Configurações).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogStatus {
    /// Ainda não começou.
    #[default]
    Waiting,
    Ok,
    NotFound,
    Error,
}

impl LogStatus {
    /// Chave do dicionário, para a interface dizer isto nos dois idiomas.
    pub fn i18n_key(self) -> &'static str {
        match self {
            Self::Waiting => "log.status.waiting",
            Self::Ok => "log.status.ok",
            Self::NotFound => "log.status.notfound",
            Self::Error => "log.status.error",
        }
    }
}

/// O que aconteceu **agora** e interessa ao resto do app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    /// Entrou numa área. `initial = true` quando veio do histórico lido na abertura.
    Area { area_id: String, area_level: i64, seed: Option<String>, initial: bool },
    /// Subiu de nível (só ao vivo).
    LevelUp { character: String, class_name: String, level: i64 },
    /// Está na tela de login/seleção de personagem.
    Login,
    /// O personagem morreu: a próxima área é o renascimento, não um avanço na rota.
    Death,
    /// Mudou o arquivo lido ou o estado da leitura (a interface mostra isso nas Configurações).
    StatusChanged,
}

/// O estado que a interface lê e que o núcleo consome.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LogState {
    pub area_id: Option<String>,
    pub area_level: Option<i64>,
    pub character: String,
    pub class_name: String,
    pub level: Option<i64>,
    pub on_login_screen: bool,
    pub file: Option<PathBuf>,
    pub status: LogStatus,
}

impl LogState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Guarda o evento e diz o que aconteceu ao vivo.
    ///
    /// `configured_character` é o `log.character` das Configurações: com ele preenchido, o jogador
    /// disse quem é o personagem dele e o app não adivinha.
    pub fn handle(&mut self, event: &LogEvent, configured_character: &str) -> Option<Signal> {
        match &event.kind {
            LogEventKind::Status { file, ok, error } => {
                self.file = file.clone();
                self.status = if *ok {
                    LogStatus::Ok
                } else if matches!(error, Some(LogError::NotFound)) {
                    LogStatus::NotFound
                } else {
                    LogStatus::Error
                };
                Some(Signal::StatusChanged)
            }
            LogEventKind::Area { area_id, area_level, seed } => {
                self.area_id = Some(area_id.clone());
                self.area_level = Some(*area_level);
                self.on_login_screen = false;
                Some(Signal::Area {
                    area_id: area_id.clone(),
                    area_level: *area_level,
                    seed: seed.clone(),
                    initial: event.initial,
                })
            }
            LogEventKind::Level { character, class_name, level } => {
                // Sem personagem escolhido nas Configurações: o app segue o primeiro que vê e
                // ignora os companheiros de grupo. Um personagem novo (nível ≤ 2) assume o lugar,
                // que é como o jogador recomeça sem precisar mexer em ajuste nenhum.
                if configured_character.is_empty()
                    && !self.character.is_empty()
                    && *character != self.character
                    && *level > 2
                    && !event.initial
                {
                    return None;
                }
                self.character = character.clone();
                self.class_name = class_name.clone();
                self.level = Some(*level);
                (!event.initial).then(|| Signal::LevelUp {
                    character: character.clone(),
                    class_name: class_name.clone(),
                    level: *level,
                })
            }
            LogEventKind::Death { character } => {
                // Morte de outro personagem (grupo) não conta, quando já sabemos quem é o nosso.
                let nosso = self.character.is_empty() || *character == self.character;
                (!event.initial && nosso).then_some(Signal::Death)
            }
            LogEventKind::Login => {
                self.on_login_screen = true;
                Some(Signal::Login)
            }
        }
    }

    /// O ambiente que o cronômetro do `gde-core` espera, montado do log + do foco do jogo.
    ///
    /// `idle_sec` é o tempo sem teclado nem mouse; `0.0` quando esta máquina não sabe dizer (aí o
    /// cronômetro nunca pausa por inatividade, que é o lado seguro).
    pub fn timer_env(&self, foreground: &Foreground, idle_sec: f64) -> TimerEnv {
        TimerEnv {
            focus_detection: foreground.available,
            poe_focused: foreground.poe_focused,
            idle_sec,
            on_login_screen: self.on_login_screen,
            area_id: self.area_id.clone().unwrap_or_default(),
            area_level: self.area_level,
            character: self.character.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(id: &str, nivel: i64, initial: bool) -> LogEvent {
        LogEvent {
            kind: LogEventKind::Area { area_id: id.into(), area_level: nivel, seed: None },
            time: None,
            initial,
        }
    }

    fn nivel(personagem: &str, nivel: i64, initial: bool) -> LogEvent {
        LogEvent {
            kind: LogEventKind::Level {
                character: personagem.into(),
                class_name: "Infernalist".into(),
                level: nivel,
            },
            time: None,
            initial,
        }
    }

    fn morte(personagem: &str, initial: bool) -> LogEvent {
        LogEvent { kind: LogEventKind::Death { character: personagem.into() }, time: None, initial }
    }

    fn login(initial: bool) -> LogEvent {
        LogEvent { kind: LogEventKind::Login, time: None, initial }
    }

    #[test]
    fn a_area_do_historico_nao_conta_como_entrada_ao_vivo() {
        let mut estado = LogState::new();
        let sinal = estado.handle(&area("g1_2", 3, true), "");
        assert_eq!(
            sinal,
            Some(Signal::Area { area_id: "g1_2".into(), area_level: 3, seed: None, initial: true })
        );
        assert_eq!(estado.area_id.as_deref(), Some("g1_2"));
    }

    #[test]
    fn entrar_numa_area_tira_o_jogador_da_tela_de_login() {
        let mut estado = LogState::new();
        estado.handle(&login(false), "");
        assert!(estado.on_login_screen);
        estado.handle(&area("g1_2", 3, false), "");
        assert!(!estado.on_login_screen);
    }

    #[test]
    fn sem_personagem_configurado_o_primeiro_visto_e_o_nosso() {
        let mut estado = LogState::new();
        estado.handle(&nivel("Exilado", 10, false), "");
        assert_eq!(estado.character, "Exilado");

        // Companheiro de grupo subindo de nível não rouba o lugar.
        assert_eq!(estado.handle(&nivel("Companheiro", 30, false), ""), None);
        assert_eq!(estado.character, "Exilado");
        assert_eq!(estado.level, Some(10));

        // Personagem novo (nível ≤ 2) assume.
        assert!(estado.handle(&nivel("Recem", 2, false), "").is_some());
        assert_eq!(estado.character, "Recem");
    }

    #[test]
    fn com_personagem_configurado_o_app_nao_adivinha() {
        let mut estado = LogState::new();
        estado.handle(&nivel("Exilado", 10, false), "Exilado");
        // Com o campo preenchido, quem filtra é o observador do log; o estado aceita o que chega.
        assert!(estado.handle(&nivel("Exilado", 11, false), "Exilado").is_some());
        assert_eq!(estado.level, Some(11));
    }

    #[test]
    fn o_nivel_do_historico_nao_vira_aviso_de_subida() {
        let mut estado = LogState::new();
        assert_eq!(estado.handle(&nivel("Exilado", 94, true), ""), None);
        assert_eq!(estado.level, Some(94), "mas o nível fica guardado");
    }

    #[test]
    fn morte_de_outro_personagem_nao_conta() {
        let mut estado = LogState::new();
        estado.handle(&nivel("Exilado", 10, false), "");
        assert_eq!(estado.handle(&morte("Companheiro", false), ""), None);
        assert_eq!(estado.handle(&morte("Exilado", false), ""), Some(Signal::Death));
        // Morte lida do histórico também não conta: já passou.
        assert_eq!(estado.handle(&morte("Exilado", true), ""), None);
    }

    #[test]
    fn o_estado_da_leitura_vira_aviso_das_configuracoes() {
        let mut estado = LogState::new();
        assert_eq!(estado.status, LogStatus::Waiting);

        let evento = LogEvent {
            kind: LogEventKind::Status { file: None, ok: false, error: Some(LogError::NotFound) },
            time: None,
            initial: false,
        };
        assert_eq!(estado.handle(&evento, ""), Some(Signal::StatusChanged));
        assert_eq!(estado.status, LogStatus::NotFound);

        let evento = LogEvent {
            kind: LogEventKind::Status {
                file: Some(PathBuf::from("/tmp/Client.txt")),
                ok: true,
                error: None,
            },
            time: None,
            initial: false,
        };
        estado.handle(&evento, "");
        assert_eq!(estado.status, LogStatus::Ok);
        assert_eq!(estado.file.as_deref(), Some(std::path::Path::new("/tmp/Client.txt")));
    }

    #[test]
    fn o_ambiente_do_cronometro_vem_do_log_e_do_foco() {
        let mut estado = LogState::new();
        estado.handle(&area("g1_2", 3, false), "");
        let foco = Foreground { available: true, poe_focused: true, ..Foreground::default() };
        let env = estado.timer_env(&foco, 12.5);
        assert_eq!(env.area_id, "g1_2");
        assert!(env.focus_detection && env.poe_focused);
        assert!(!env.on_login_screen);
        assert_eq!(env.idle_sec, 12.5);
    }
}
