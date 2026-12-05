//! Cronômetro da campanha: um tempo por ato, com pausa automática.
//!
//! Porte de `timer.service.ts`. O que é do sistema fica fora: quem lê o log, quem conta o tempo e
//! quem grava o arquivo é o chamador. Aqui só entram as regras — quando pausa, quando troca de ato,
//! quando termina — e elas são testáveis sem abrir janela.

use crate::config;
use crate::data::{GameData, ENDGAME_ACT};
use crate::i18n::Dictionary;
use crate::state::{PersistedState, TimerRun, TimerState};

/// Atos cronometrados: Atos 1–4 e Interlúdios 1–3.
pub const TIMER_ACTS: usize = 7;
/// Área onde a campanha começa (a praia do Ato 1).
const FIRST_AREA: &str = "g1_1";

/// `mm:ss`, ou `h:mm:ss` quando passa de uma hora.
pub fn format_seconds(total: f64) -> String {
    let segundos = total.max(0.0).floor() as u64;
    let (horas, minutos, resto) = (segundos / 3600, (segundos % 3600) / 60, segundos % 60);
    if horas > 0 {
        format!("{horas}:{minutos:02}:{resto:02}")
    } else {
        format!("{minutos:02}:{resto:02}")
    }
}

/// Por que o cronômetro não está contando.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TimerReason {
    /// Está contando.
    #[default]
    Running,
    /// O jogador pausou à mão.
    Manual,
    /// O jogo não está em foco.
    Focus,
    /// Ninguém mexeu no computador.
    Afk,
    /// O jogador está no hideout.
    Hideout,
    /// Tela de login do jogo.
    Login,
    /// Está no endgame: a campanha de agora não é desse personagem, ou já acabou.
    Endgame,
}

impl TimerReason {
    /// Chave do dicionário que explica a pausa; vazio quando está contando.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Running => "",
            Self::Manual => "timer.reason.manual",
            Self::Focus => "timer.reason.focus",
            Self::Afk => "timer.reason.afk",
            Self::Hideout => "timer.reason.hideout",
            Self::Login => "timer.reason.login",
            Self::Endgame => "timer.reason.endgame",
        }
    }
}

/// Em que pé está o cronômetro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum TimerStatus {
    /// Nenhuma campanha começada.
    #[default]
    Idle,
    Running,
    Paused,
    Finished,
}

/// O que o sistema sabe agora: foco do jogo, inatividade, onde o personagem está.
///
/// Vem do observador de log e da camada do sistema (`gde-platform`); aqui é só entrada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TimerEnv {
    /// O app consegue saber se o jogo está em foco nesta máquina.
    pub focus_detection: bool,
    pub poe_focused: bool,
    /// Segundos sem teclado nem mouse.
    pub idle_sec: f64,
    /// O log mostrou a tela de login (o jogador saiu do personagem).
    pub on_login_screen: bool,
    /// Área onde o personagem está, como vem do log.
    pub area_id: String,
    /// O nível dela. `None` = o log não disse.
    pub area_level: Option<i64>,
}

/// Identificação de uma campanha nova. Vem de fora porque `gde-core` não sorteia id nem olha o
/// relógio — assim o teste manda o valor que quiser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewRun {
    pub id: String,
    /// ISO-8601, como o `toISOString()` do app em Electron.
    pub started_at: String,
}

/// O que mudou depois de uma entrada de área: o chamador grava o estado e exporta o CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerEvent {
    /// Nada a fazer.
    Nothing,
    /// A campanha começou agora (entrou na primeira área com início automático ligado).
    Started,
    /// Virou o ato: fecha o tempo do anterior e exporta o CSV.
    ActAdvanced(u32),
    /// Chegou ao endgame: a campanha está terminada.
    Finished,
}

/// Quantas campanhas ficam no histórico.
const HISTORY_LIMIT: usize = 50;

/// O cronômetro. É o estado de `state.json` mais as regras.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timer {
    pub run: Option<TimerRun>,
    pub current_act: u32,
    pub manual_pause: bool,
    pub history: Vec<TimerRun>,
}

impl Timer {
    /// Lê o estado guardado. `currentAct` zerado volta para 1, como no app em Electron.
    pub fn from_state(state: &PersistedState) -> Self {
        Self {
            run: state.timer.run.clone(),
            current_act: if state.timer.current_act == 0 {
                1
            } else {
                state.timer.current_act
            },
            manual_pause: state.timer.manual_pause,
            history: state.history.clone(),
        }
    }

    /// Escreve de volta no estado que vai para o arquivo.
    pub fn write_into(&self, state: &mut PersistedState) {
        state.timer = TimerState {
            run: self.run.clone(),
            current_act: self.current_act,
            manual_pause: self.manual_pause,
        };
        state.history = self.history.clone();
    }

    /// Por que não está contando. A ordem é a do app em Electron: a pausa à mão vence todas.
    ///
    /// **O endgame é a diferença de propósito:** lá o cronômetro continua contando dentro de um mapa, e uma
    /// campanha em andamento ganha o tempo jogado com outro personagem (visto em 01/12/2026).
    pub fn pause_reason(
        &self,
        cfg: &config::Timer,
        env: &TimerEnv,
        data: &GameData,
    ) -> TimerReason {
        if self.manual_pause {
            return TimerReason::Manual;
        }
        if env.on_login_screen {
            return TimerReason::Login;
        }
        if cfg.pause_in_hideout && data.is_hideout(&env.area_id) {
            return TimerReason::Hideout;
        }
        if data.is_endgame(&env.area_id, env.area_level) {
            return TimerReason::Endgame;
        }
        if cfg.pause_on_focus_loss && env.focus_detection && !env.poe_focused {
            return TimerReason::Focus;
        }
        if cfg.pause_afk && env.idle_sec >= f64::from(cfg.afk_seconds) {
            return TimerReason::Afk;
        }
        TimerReason::Running
    }

    /// Em que pé está.
    pub fn status(&self, cfg: &config::Timer, env: &TimerEnv, data: &GameData) -> TimerStatus {
        match &self.run {
            None => TimerStatus::Idle,
            Some(run) if run.finished => TimerStatus::Finished,
            Some(_) if self.pause_reason(cfg, env, data) == TimerReason::Running => {
                TimerStatus::Running
            }
            Some(_) => TimerStatus::Paused,
        }
    }

    /// Segundos do ato que está sendo contado (do último ato, quando a campanha terminou).
    pub fn act_seconds(&self) -> f64 {
        let Some(run) = &self.run else { return 0.0 };
        let posicao = if run.finished {
            TIMER_ACTS - 1
        } else {
            (self.current_act as usize).saturating_sub(1)
        };
        run.acts.get(posicao).copied().unwrap_or(0.0)
    }

    /// Segundos somados de todos os atos.
    pub fn total_seconds(&self) -> f64 {
        self.run
            .as_ref()
            .map_or(0.0, |run| run.acts.iter().sum())
    }

    /// Soma o tempo passado no ato atual. Devolve `true` quando o tempo andou.
    ///
    /// O `delta` chega limitado pelo chamador para não somar o tempo em que o computador dormiu — no
    /// app em Electron o limite é 2 segundos.
    pub fn tick(&mut self, delta: f64, cfg: &config::Timer, env: &TimerEnv, data: &GameData) -> bool {
        if !cfg.enabled || self.pause_reason(cfg, env, data) != TimerReason::Running {
            return false;
        }
        let Some(run) = &mut self.run else {
            return false;
        };
        if run.finished {
            return false;
        }
        let posicao = (self.current_act as usize).saturating_sub(1);
        if let Some(ato) = run.acts.get_mut(posicao) {
            *ato += delta;
            return true;
        }
        false
    }

    /// Começa (ou retoma) a contagem. Retomar só tira a pausa à mão, sem zerar nada.
    pub fn start(&mut self, env: &TimerEnv, data: &GameData, novo: NewRun) {
        if self.run.as_ref().is_some_and(|run| !run.finished) {
            self.manual_pause = false;
            return;
        }
        let ato = data
            .act_of(&env.area_id)
            .unwrap_or(1)
            .clamp(1, TIMER_ACTS as u32);
        self.run = Some(TimerRun {
            id: novo.id,
            started_at: novo.started_at,
            acts: vec![0.0; TIMER_ACTS],
            finished: false,
        });
        self.current_act = ato;
        self.manual_pause = false;
    }

    /// Pausa ou retoma à mão. Sem campanha começada, começa uma.
    pub fn toggle_pause(&mut self, env: &TimerEnv, data: &GameData, novo: NewRun) {
        if self.run.is_none() {
            self.start(env, data, novo);
            return;
        }
        self.manual_pause = !self.manual_pause;
    }

    /// Joga a campanha fora e volta ao começo.
    pub fn reset(&mut self) {
        self.run = None;
        self.current_act = 1;
        self.manual_pause = false;
    }

    /// Fecha a campanha e guarda no histórico.
    pub fn finish(&mut self) {
        let Some(run) = &self.run else { return };
        let mut terminada = run.clone();
        terminada.finished = true;
        self.run = Some(terminada.clone());
        self.history.retain(|antiga| antiga.id != terminada.id);
        self.history.insert(0, terminada);
        self.history.truncate(HISTORY_LIMIT);
    }

    /// O personagem entrou numa área: decide começar, virar o ato ou terminar.
    pub fn on_area(
        &mut self,
        area_id: &str,
        cfg: &config::Timer,
        data: &GameData,
        novo: NewRun,
    ) -> TimerEvent {
        let parada = self.run.as_ref().is_none_or(|run| run.finished);
        if cfg.enabled && cfg.auto_start && area_id == FIRST_AREA && parada {
            let env = TimerEnv {
                area_id: area_id.to_string(),
                ..TimerEnv::default()
            };
            self.start(&env, data, novo);
            return TimerEvent::Started;
        }
        if parada {
            return TimerEvent::Nothing;
        }
        let Some(ato) = data.act_of(area_id) else {
            return TimerEvent::Nothing;
        };
        if ato >= ENDGAME_ACT {
            // Só termina quem chegou ao último ato. A cidade do endgame com outro personagem encerrava a campanha
            // no meio e a guardava como concluída, e ela virava recorde.
            if self.current_act < TIMER_ACTS as u32 {
                return TimerEvent::Nothing;
            }
            self.finish();
            return TimerEvent::Finished;
        }
        if ato > self.current_act {
            self.current_act = ato;
            return TimerEvent::ActAdvanced(ato);
        }
        TimerEvent::Nothing
    }

    /// CSV com uma linha por campanha (a atual incluída), separado por `;` para o Excel em pt-BR.
    ///
    /// A data de cada linha é formatada por quem chama: `toLocaleString` depende do sistema, e
    /// `gde-core` não olha para o sistema.
    pub fn csv(&self, dict: &Dictionary, format_date: impl Fn(&str) -> String) -> String {
        let mut cabecalho = vec![dict.t("timer.csv.date")];
        for ato in 1..=TIMER_ACTS {
            cabecalho.push(dict.act_label(ato as u8, false));
        }
        cabecalho.push(dict.t("timer.total"));
        cabecalho.push(dict.t("timer.csv.done"));

        let mut campanhas = self.history.clone();
        if let Some(atual) = &self.run {
            if !campanhas.iter().any(|antiga| antiga.id == atual.id) {
                campanhas.insert(0, atual.clone());
            }
        }

        let mut linhas = vec![cabecalho];
        for campanha in &campanhas {
            let mut linha = vec![format_date(&campanha.started_at)];
            for segundos in &campanha.acts {
                linha.push(if *segundos > 0.0 {
                    format_seconds(*segundos)
                } else {
                    String::new()
                });
            }
            linha.push(format_seconds(campanha.acts.iter().sum()));
            linha.push(dict.t(if campanha.finished {
                "timer.csv.yes"
            } else {
                "timer.csv.no"
            }));
            linhas.push(linha);
        }

        linhas
            .iter()
            .map(|linha| {
                linha
                    .iter()
                    .map(|celula| format!("\"{}\"", celula.replace('"', "\"\"")))
                    .collect::<Vec<_>>()
                    .join(";")
            })
            .collect::<Vec<_>>()
            .join("\r\n")
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn dados() -> GameData {
        GameData::load().expect("dados embutidos")
    }

    fn novo(id: &str) -> NewRun {
        NewRun {
            id: id.into(),
            started_at: "2026-11-30T12:00:00.000Z".into(),
        }
    }

    fn em(area: &str) -> TimerEnv {
        TimerEnv {
            area_id: area.into(),
            ..TimerEnv::default()
        }
    }

    #[test]
    fn o_tempo_e_escrito_como_no_app_atual() {
        assert_eq!(format_seconds(0.0), "00:00");
        assert_eq!(format_seconds(9.9), "00:09");
        assert_eq!(format_seconds(59.0), "00:59");
        assert_eq!(format_seconds(60.0), "01:00");
        assert_eq!(format_seconds(3599.0), "59:59");
        assert_eq!(format_seconds(3600.0), "1:00:00");
        assert_eq!(format_seconds(7325.0), "2:02:05");
        // Tempo negativo não existe: vira zero.
        assert_eq!(format_seconds(-5.0), "00:00");
    }

    #[test]
    fn comeca_no_ato_da_area_atual() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g3_1"), &dados, novo("a"));
        assert_eq!(timer.current_act, 3);
        assert_eq!(timer.run.as_ref().unwrap().acts.len(), TIMER_ACTS);
        assert!(!timer.manual_pause);
        // Área desconhecida: Ato 1.
        let mut outro = Timer::default();
        outro.start(&em("???"), &dados, novo("b"));
        assert_eq!(outro.current_act, 1);
    }

    /// O endgame (ato 8) não pode virar um ato do cronômetro, que só tem 7 posições.
    #[test]
    fn comecar_no_endgame_cai_no_ultimo_ato() {
        let dados = dados();
        let mut timer = Timer::default();
        // `g4_` existe; o que passa de 7 é o endgame, que o app limita a 7.
        timer.start(&em("p3_1"), &dados, novo("a"));
        assert_eq!(timer.current_act, 7);
    }

    #[test]
    fn retomar_nao_zera_a_campanha() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("primeira"));
        timer.tick(10.0, &config::Timer::default(), &em("g1_1"), &dados);
        timer.manual_pause = true;
        timer.start(&em("g1_1"), &dados, novo("segunda"));
        assert_eq!(timer.run.as_ref().unwrap().id, "primeira");
        assert_eq!(timer.act_seconds(), 10.0);
        assert!(!timer.manual_pause);
    }

    #[test]
    fn a_pausa_a_mao_vence_as_outras() {
        let dados = dados();
        let cfg = config::Timer::default();
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("a"));
        timer.manual_pause = true;
        let env = TimerEnv {
            on_login_screen: true,
            area_id: "hideout_x".into(),
            ..TimerEnv::default()
        };
        assert_eq!(timer.pause_reason(&cfg, &env, &dados), TimerReason::Manual);
    }

    #[test]
    fn cada_motivo_de_pausa_na_sua_vez() {
        let dados = dados();
        let cfg = config::Timer::default();
        let timer = Timer::default();
        let login = TimerEnv {
            on_login_screen: true,
            ..TimerEnv::default()
        };
        assert_eq!(timer.pause_reason(&cfg, &login, &dados), TimerReason::Login);

        let hideout = em("hideout_luxurious");
        assert_eq!(
            timer.pause_reason(&cfg, &hideout, &dados),
            TimerReason::Hideout
        );

        let sem_foco = TimerEnv {
            focus_detection: true,
            poe_focused: false,
            ..TimerEnv::default()
        };
        assert_eq!(
            timer.pause_reason(&cfg, &sem_foco, &dados),
            TimerReason::Focus
        );

        let parado = TimerEnv {
            focus_detection: true,
            poe_focused: true,
            idle_sec: 10.0,
            ..TimerEnv::default()
        };
        assert_eq!(timer.pause_reason(&cfg, &parado, &dados), TimerReason::Afk);

        let jogando = TimerEnv {
            focus_detection: true,
            poe_focused: true,
            idle_sec: 1.0,
            ..TimerEnv::default()
        };
        assert_eq!(
            timer.pause_reason(&cfg, &jogando, &dados),
            TimerReason::Running
        );
        assert_eq!(TimerReason::Running.key(), "");
    }

    #[test]
    fn sem_deteccao_de_foco_nao_pausa_por_foco() {
        let dados = dados();
        let cfg = config::Timer::default();
        let timer = Timer::default();
        let env = TimerEnv {
            focus_detection: false,
            poe_focused: false,
            ..TimerEnv::default()
        };
        assert_eq!(timer.pause_reason(&cfg, &env, &dados), TimerReason::Running);
    }

    #[test]
    fn a_pausa_no_hideout_pode_ser_desligada() {
        let dados = dados();
        let cfg = config::Timer {
            pause_in_hideout: false,
            ..config::Timer::default()
        };
        let timer = Timer::default();
        assert_eq!(
            timer.pause_reason(&cfg, &em("hideout_x"), &dados),
            TimerReason::Running
        );
    }

    #[test]
    fn o_tempo_so_anda_quando_esta_contando() {
        let dados = dados();
        let cfg = config::Timer::default();
        let jogando = TimerEnv {
            area_id: "g1_1".into(),
            ..TimerEnv::default()
        };
        let mut timer = Timer::default();
        // Sem campanha, não anda.
        assert!(!timer.tick(1.0, &cfg, &jogando, &dados));

        timer.start(&jogando, &dados, novo("a"));
        assert!(timer.tick(2.0, &cfg, &jogando, &dados));
        assert_eq!(timer.total_seconds(), 2.0);

        // Pausado: não anda.
        timer.manual_pause = true;
        assert!(!timer.tick(2.0, &cfg, &jogando, &dados));
        assert_eq!(timer.total_seconds(), 2.0);

        // Cronômetro desligado nas configurações: não anda.
        timer.manual_pause = false;
        let desligado = config::Timer {
            enabled: false,
            ..config::Timer::default()
        };
        assert!(!timer.tick(2.0, &desligado, &jogando, &dados));
        assert_eq!(timer.total_seconds(), 2.0);
    }

    #[test]
    fn entrar_na_praia_comeca_a_campanha() {
        let dados = dados();
        let cfg = config::Timer::default();
        let mut timer = Timer::default();
        assert_eq!(
            timer.on_area("g1_1", &cfg, &dados, novo("a")),
            TimerEvent::Started
        );
        assert_eq!(timer.current_act, 1);

        // Com início automático desligado, não começa.
        let mut outro = Timer::default();
        let sem_auto = config::Timer {
            auto_start: false,
            ..config::Timer::default()
        };
        assert_eq!(
            outro.on_area("g1_1", &sem_auto, &dados, novo("b")),
            TimerEvent::Nothing
        );
        assert_eq!(outro.run, None);
    }

    #[test]
    fn virar_de_ato_fecha_o_anterior() {
        let dados = dados();
        let cfg = config::Timer::default();
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("a"));
        timer.tick(30.0, &cfg, &em("g1_1"), &dados);

        assert_eq!(
            timer.on_area("g2_1", &cfg, &dados, novo("x")),
            TimerEvent::ActAdvanced(2)
        );
        assert_eq!(timer.current_act, 2);
        // O tempo do Ato 1 fica guardado; o Ato 2 começa em zero.
        assert_eq!(timer.run.as_ref().unwrap().acts[0], 30.0);
        assert_eq!(timer.act_seconds(), 0.0);
        assert_eq!(timer.total_seconds(), 30.0);

        // Voltar para o Ato 1 não desconta nada.
        assert_eq!(
            timer.on_area("g1_2", &cfg, &dados, novo("x")),
            TimerEvent::Nothing
        );
        assert_eq!(timer.current_act, 2);
    }

    #[test]
    fn chegar_ao_endgame_termina_a_campanha() {
        let dados = dados();
        let cfg = config::Timer::default();
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("a"));
        timer.tick(12.0, &cfg, &em("g1_1"), &dados);
        assert_eq!(timer.on_area("p3_1", &cfg, &dados, novo("x")), TimerEvent::ActAdvanced(7));

        // Uma área de ato 8 na lista de áreas.
        let endgame = dados
            .areas
            .iter()
            .find(|area| area.act >= ENDGAME_ACT)
            .expect("o arquivo precisa ter área de endgame");
        assert_eq!(
            timer.on_area(&endgame.id, &cfg, &dados, novo("x")),
            TimerEvent::Finished
        );
        assert!(timer.run.as_ref().unwrap().finished);
        assert_eq!(timer.history.len(), 1);
        assert_eq!(timer.history[0].id, "a");
        assert_eq!(
            timer.status(&cfg, &em("g1_1"), &dados),
            TimerStatus::Finished
        );
        // Terminada, o "tempo do ato" é o do último ato.
        assert_eq!(timer.act_seconds(), 0.0);
        assert_eq!(timer.total_seconds(), 12.0);
    }

    /// O endgame com outro personagem não encerra nem conta. Com o app em Electron, as duas coisas aconteciam.
    #[test]
    fn o_endgame_de_outro_personagem_nao_mexe_na_campanha() {
        let dados = dados();
        let cfg = config::Timer::default();
        for ato in ["g1_1", "g2_1", "g3_1", "g4_1", "p1_1", "p2_1"] {
            let mut timer = Timer::default();
            timer.start(&em(ato), &dados, novo("a"));
            timer.tick(12.0, &cfg, &em(ato), &dados);
            let antes = timer.clone();

            for (area, nivel) in [("G_Endgame_Town", 65), ("MapAugury", 79), ("IncursionTemple", 80)] {
                let env = TimerEnv { area_level: Some(nivel), ..em(area) };
                assert_eq!(timer.on_area(area, &cfg, &dados, novo("x")), TimerEvent::Nothing, "{area}");
                assert!(!timer.tick(300.0, &cfg, &env, &dados), "{area} não conta");
                assert_eq!(timer.pause_reason(&cfg, &env, &dados), TimerReason::Endgame);
                assert_eq!(timer.status(&cfg, &env, &dados), TimerStatus::Paused);
            }
            assert_eq!(timer, antes, "a campanha do {ato} fica como estava");

            // De volta ao personagem dela, retoma sozinha.
            assert!(timer.tick(3.0, &cfg, &em(ato), &dados));
            assert_eq!(timer.total_seconds(), 15.0);
        }
    }

    /// As provas de ascendência não têm ato e são campanha: o tempo nelas conta.
    #[test]
    fn a_prova_de_ascendencia_continua_contando() {
        let dados = dados();
        let cfg = config::Timer::default();
        let mut timer = Timer::default();
        timer.start(&em("g2_1"), &dados, novo("a"));
        let prova = TimerEnv { area_level: Some(22), ..em("Sanctum_1_Foyer") };
        assert!(timer.tick(60.0, &cfg, &prova, &dados));
        assert_eq!(timer.act_seconds(), 60.0);
    }

    /// No hideout quem manda é o ajuste dele, como sempre.
    #[test]
    fn o_hideout_segue_o_ajuste_dele() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g2_1"), &dados, novo("a"));
        let hideout = TimerEnv { area_level: Some(65), ..em("HideoutCanal") };
        let mut cfg = config::Timer::default();
        assert_eq!(timer.pause_reason(&cfg, &hideout, &dados), TimerReason::Hideout);
        cfg.pause_in_hideout = false;
        assert_eq!(timer.pause_reason(&cfg, &hideout, &dados), TimerReason::Running);
    }

    #[test]
    fn terminar_duas_vezes_nao_duplica_no_historico() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("a"));
        timer.finish();
        timer.finish();
        assert_eq!(timer.history.len(), 1);
    }

    #[test]
    fn o_estado_vai_e_volta_do_arquivo() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g2_1"), &dados, novo("a"));
        timer.tick(5.0, &config::Timer::default(), &em("g2_1"), &dados);

        let mut estado = PersistedState::default();
        timer.write_into(&mut estado);
        assert_eq!(Timer::from_state(&estado), timer);

        // `currentAct` zerado por um arquivo antigo volta para 1.
        estado.timer.current_act = 0;
        assert_eq!(Timer::from_state(&estado).current_act, 1);
    }

    #[test]
    fn o_csv_tem_cabecalho_e_uma_linha_por_campanha() {
        let dados = dados();
        let dict = Dictionary::new(crate::i18n::UiLang::PtBr);
        let mut timer = Timer::default();
        timer.start(&em("g1_1"), &dados, novo("a"));
        timer.tick(65.0, &config::Timer::default(), &em("g1_1"), &dados);

        let csv = timer.csv(&dict, |iso| format!("[{iso}]"));
        let linhas: Vec<&str> = csv.split("\r\n").collect();
        assert_eq!(linhas.len(), 2, "cabeçalho + a campanha atual");
        // Data + 7 atos + total + concluída.
        assert_eq!(linhas[0].split(';').count(), 10);
        assert!(linhas[0].starts_with("\"Data\""), "{}", linhas[0]);
        assert!(
            linhas[1].starts_with("\"[2026-11-30T12:00:00.000Z]\""),
            "{}",
            linhas[1]
        );
        // Ato 1 com tempo, os outros vazios, total igual, não concluída.
        assert!(linhas[1].contains("\"01:05\""), "{}", linhas[1]);
        assert!(linhas[1].ends_with("\"não\""), "{}", linhas[1]);
    }

    #[test]
    fn o_csv_escapa_aspas() {
        let dict = Dictionary::new(crate::i18n::UiLang::PtBr);
        let timer = Timer::default();
        let csv = timer.csv(&dict, |_| String::from("a\"b"));
        // Sem campanha, só o cabeçalho.
        assert_eq!(csv.split("\r\n").count(), 1);
        assert!(csv.starts_with("\"Data\";"));
        let com_campanha = Timer {
            run: Some(TimerRun {
                id: "x".into(),
                started_at: "qualquer".into(),
                acts: vec![0.0; TIMER_ACTS],
                finished: true,
            }),
            ..Timer::default()
        };
        let csv = com_campanha.csv(&dict, |_| String::from("a\"b"));
        assert!(csv.contains("\"a\"\"b\""), "{csv}");
    }

    #[test]
    fn pausar_sem_campanha_comeca_uma() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.toggle_pause(&em("g1_1"), &dados, novo("a"));
        assert!(timer.run.is_some());
        assert!(!timer.manual_pause);
        // Agora pausa e retoma.
        timer.toggle_pause(&em("g1_1"), &dados, novo("b"));
        assert!(timer.manual_pause);
        timer.toggle_pause(&em("g1_1"), &dados, novo("c"));
        assert!(!timer.manual_pause);
        assert_eq!(timer.run.as_ref().unwrap().id, "a");
    }

    #[test]
    fn zerar_volta_tudo_ao_comeco() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g3_1"), &dados, novo("a"));
        timer.manual_pause = true;
        timer.reset();
        assert_eq!(timer.run, None);
        assert_eq!(timer.current_act, 1);
        assert!(!timer.manual_pause);
        assert_eq!(
            timer.status(&config::Timer::default(), &em("g3_1"), &dados),
            TimerStatus::Idle
        );
    }
}
