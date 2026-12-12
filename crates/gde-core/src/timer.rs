//! Cronômetro da campanha: um tempo por ato, com pausa automática.
//!
//! Porte de `timer.service.ts`. O que é do sistema fica fora: quem lê o log, quem conta o tempo e
//! quem grava o arquivo é o chamador. Aqui só entram as regras — quando pausa, quando troca de ato,
//! quando termina — e elas são testáveis sem abrir janela.
//!
//! **Personagem novo** (a regra veio do `upstream`, `timer-reset.ts`, MIT, reescrita aqui): a campanha guarda o dono, o
//! personagem que a começou. Subir ao nível 1 ou 2 no Ato 1 com a campanha já velha é um personagem recriado, e ela
//! recomeça; nome novo numa campanha recém-começada só troca o dono. Antes, a campanha em andamento ganhava o tempo do
//! personagem novo.

use crate::config;
use crate::data::{GameData, ENDGAME_ACT};
use crate::i18n::Dictionary;
use crate::state::{PersistedState, TimerRun, TimerState};

/// Posições de tempo que cada campanha guarda no `state.json`. São sete porque o app em Electron grava sete (até a 0.5,
/// os Atos 1–4 e os Interlúdios 1–3), e o arquivo continua igual para os dois apps lerem.
pub const TIMER_ACTS: usize = 7;
/// Os atos da campanha desde a 1.0 do jogo: Atos 1 a 6. A sétima posição só tem tempo em campanha de antes dela.
pub const CAMPAIGN_ACTS: usize = 6;
/// A posição do Interlúdio 1 numa campanha de antes da 1.0: os quatro atos vêm antes.
const INTERLUDE_SLOT: usize = 4;
/// Área onde a campanha começa (a praia do Ato 1).
const FIRST_AREA: &str = "g1_1";

/// A campanha é de antes da 1.0 do jogo (Atos 1–4 e Interlúdios 1–3)? Vale o que o arquivo diz: só ela tem tempo na
/// sétima posição, a do Interlúdio 3. A campanha antiga que parou antes dele passa por campanha de agora (os tempos dos
/// Interlúdios 1 e 2 aparecem como Atos 5 e 6): ela não terminou, então não vira recorde.
pub fn is_legacy(run: &TimerRun) -> bool {
    run.acts.get(CAMPAIGN_ACTS).is_some_and(|segundos| *segundos > 0.0)
}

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
    /// O personagem que o log está seguindo. Vazio = ainda não se sabe.
    pub character: String,
}

/// Identificação de uma campanha nova. Vem de fora porque `gde-core` não sorteia id nem olha o
/// relógio — assim o teste manda o valor que quiser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NewRun {
    pub id: String,
    /// ISO-8601, como o `toISOString()` do app em Electron.
    pub started_at: String,
    /// O mesmo momento, em milissegundos (o relógio também vem de fora).
    pub now_ms: i64,
    /// O personagem de agora, que vira o dono da campanha nova. Vazio = não se sabe.
    pub character: String,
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
    /// Personagem novo: a campanha velha foi para o histórico e outra começou no Ato 1.
    Restarted,
    /// A campanha recém-começada passou a ser do personagem que subiu de nível.
    Adopted,
}

/// Quantas campanhas ficam no histórico.
const HISTORY_LIMIT: usize = 50;

/// Campanha "nova": começou há menos de 20 minutos e contou menos de 20 minutos.
const YOUNG_RUN_MS: i64 = 20 * 60_000;
const YOUNG_RUN_S: f64 = 1200.0;
/// A primeira área, entrada mais de um minuto depois do começo da campanha, é de outro personagem.
const REENTRY_MS: i64 = 60_000;
/// O nível 2 chega nos primeiros minutos: chegar a ele de novo depois de tanto jogo é personagem recriado.
pub const LEVEL2_LATE_S: f64 = 600.0;
/// O personagem novo aproveita no máximo isto do tempo que já jogou antes de a campanha recomeçar.
const MAX_SEED_S: f64 = 600.0;

/// O que o cronômetro sabe quando o personagem sobe de nível.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestartInput<'a> {
    /// O dono da campanha. `None` = campanha de antes desta regra, ou começada sem saber o personagem.
    pub owner: Option<&'a str>,
    /// Quem subiu de nível.
    pub character: &'a str,
    pub level: i64,
    /// O personagem está no Ato 1 (ou numa área sem ato, como o hideout).
    pub in_first_act: bool,
    pub started_at_ms: i64,
    pub now_ms: i64,
    pub total_seconds: f64,
    pub current_act: u32,
    /// A última entrada na primeira área vinda de fora do Ato 1 (0 = não se sabe).
    pub first_area_at: i64,
}

/// O que fazer com a campanha quando o personagem sobe de nível.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    /// Personagem novo: a campanha recomeça.
    Restart,
    /// A campanha passa a ser deste personagem, sem perder o tempo.
    Adopt,
    /// Nada muda.
    Keep,
}

/// A regra do personagem novo (a do `upstream`, com os mesmos números e os mesmos casos de teste).
///
/// - **O dono** só recomeça no nível 1 ou 2, no Ato 1, e com sinal de recriação: a campanha já não é nova, ou ele voltou
///   à primeira área vindo de fora, ou o nível 2 veio depois de 10 minutos, ou a campanha já passou do Ato 1.
/// - **Campanha sem dono** com alguém acima do nível 2: passa a ser dele.
/// - **Outro nome** acima do nível 2, ou fora do Ato 1 (um companheiro de grupo): nada muda.
/// - **Outro nome** no nível 1 ou 2 no Ato 1: numa campanha recém-começada, só troca o dono; senão, recomeça.
pub fn restart_decision(input: &RestartInput<'_>) -> Restart {
    let young = input.now_ms - input.started_at_ms < YOUNG_RUN_MS && input.total_seconds < YOUNG_RUN_S;
    let came_back = input.first_area_at > input.started_at_ms + REENTRY_MS;
    if input.owner == Some(input.character) {
        let late = input.total_seconds >= LEVEL2_LATE_S;
        let recreated = !young || came_back || late || input.current_act > 1;
        return if input.level <= 2 && input.in_first_act && recreated { Restart::Restart } else { Restart::Keep };
    }
    if input.owner.is_none() && input.level > 2 {
        return Restart::Adopt;
    }
    if input.level > 2 || !input.in_first_act {
        return Restart::Keep;
    }
    if young && !came_back {
        Restart::Adopt
    } else {
        Restart::Restart
    }
}

/// O tempo que o personagem novo já jogou, contado só desde uma entrada na primeira área feita depois do começo da
/// campanha velha, e no máximo 10 minutos.
pub fn seed_seconds(first_area_at: i64, started_at_ms: i64, now_ms: i64) -> f64 {
    if first_area_at > started_at_ms {
        ((now_ms - first_area_at) as f64 / 1000.0).clamp(0.0, MAX_SEED_S)
    } else {
        0.0
    }
}

/// O cronômetro. É o estado de `state.json` mais as regras.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Timer {
    pub run: Option<TimerRun>,
    pub current_act: u32,
    pub manual_pause: bool,
    pub history: Vec<TimerRun>,
    /// Da sessão, não vão para o arquivo: a última entrada na primeira área vinda de fora do Ato 1 (em ms; 0 = não se
    /// sabe) e a área anterior.
    pub(crate) first_area_at: i64,
    pub(crate) last_area: String,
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
            ..Self::default()
        }
    }

    /// Passa a valer o estado gravado por fora, sem esquecer o que só esta sessão viu (as áreas).
    pub fn adopt_saved(&mut self, state: &PersistedState) {
        let first_area_at = self.first_area_at;
        let last_area = std::mem::take(&mut self.last_area);
        *self = Self { first_area_at, last_area, ..Self::from_state(state) };
    }

    /// A área em que o personagem já estava quando o app abriu (do histórico do log): não é entrada agora, mas diz de
    /// onde vem a próxima.
    pub fn already_in(&mut self, area_id: &str) {
        area_id.clone_into(&mut self.last_area);
    }

    /// Guarda a entrada na primeira área vinda de fora do Ato 1: voltar da cidade, de uma morte ou do hideout não conta.
    fn note_area(&mut self, area_id: &str, data: &GameData, now_ms: i64) {
        let from_act_1 = data.act_of(&self.last_area) == Some(1) || data.is_hideout(&self.last_area);
        if area_id == FIRST_AREA && !from_act_1 {
            self.first_area_at = now_ms;
        }
        area_id.clone_into(&mut self.last_area);
    }

    /// O personagem subiu de nível (só ao vivo): a campanha pode recomeçar ou trocar de dono ([`restart_decision`]).
    /// `area_id` é onde ele está agora.
    pub fn on_level(&mut self, character: &str, level: i64, area_id: &str, data: &GameData, novo: NewRun) -> TimerEvent {
        if character.is_empty() {
            return TimerEvent::Nothing;
        }
        let Some(run) = self.run.as_ref().filter(|run| !run.finished) else {
            return TimerEvent::Nothing;
        };
        // Data ilegível: a campanha conta como recém-começada, o lado que não joga tempo fora.
        let started_at_ms = crate::price::check::iso_ms(&run.started_at).unwrap_or(novo.now_ms);
        let input = RestartInput {
            owner: run.character.as_deref(),
            character,
            level,
            in_first_act: data.act_of(area_id).unwrap_or(1) <= 1,
            started_at_ms,
            now_ms: novo.now_ms,
            total_seconds: self.total_seconds(),
            current_act: self.current_act,
            first_area_at: self.first_area_at,
        };
        match restart_decision(&input) {
            Restart::Keep => TimerEvent::Nothing,
            Restart::Adopt => {
                if let Some(run) = &mut self.run {
                    run.character = Some(character.to_owned());
                }
                TimerEvent::Adopted
            }
            Restart::Restart => {
                let total = self.total_seconds();
                if let Some(velha) = self.run.take().filter(|_| total > 0.0) {
                    self.history.retain(|antiga| antiga.id != velha.id);
                    self.history.insert(0, velha);
                    self.history.truncate(HISTORY_LIMIT);
                }
                let mut acts = vec![0.0; TIMER_ACTS];
                acts[0] = seed_seconds(self.first_area_at, started_at_ms, novo.now_ms);
                self.run = Some(TimerRun {
                    id: novo.id,
                    started_at: novo.started_at,
                    acts,
                    finished: false,
                    character: Some(character.to_owned()),
                });
                self.current_act = 1;
                self.manual_pause = false;
                TimerEvent::Restarted
            }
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
            if is_legacy(run) { TIMER_ACTS - 1 } else { CAMPAIGN_ACTS - 1 }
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
            .clamp(1, CAMPAIGN_ACTS as u32);
        self.run = Some(TimerRun {
            id: novo.id,
            started_at: novo.started_at,
            acts: vec![0.0; TIMER_ACTS],
            finished: false,
            character: (!novo.character.is_empty()).then_some(novo.character),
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
        self.note_area(area_id, data, novo.now_ms);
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
            if self.current_act < CAMPAIGN_ACTS as u32 {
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
        let mut campanhas = self.history.clone();
        if let Some(atual) = &self.run {
            if !campanhas.iter().any(|antiga| antiga.id == atual.id) {
                campanhas.insert(0, atual.clone());
            }
        }
        // As colunas dos Interlúdios só existem quando há campanha de antes da 1.0: nela os Atos 5 e 6 ficam vazios,
        // e na de agora, os Interlúdios.
        let antigas = campanhas.iter().any(is_legacy);
        let interludios = if antigas { TIMER_ACTS - INTERLUDE_SLOT } else { 0 };

        let mut cabecalho = vec![dict.t("timer.csv.date")];
        for ato in 1..=CAMPAIGN_ACTS {
            cabecalho.push(dict.act_label(ato as u8));
        }
        for n in 1..=interludios {
            cabecalho.push(dict.tp("act.interlude", &[("n", &n.to_string())]));
        }
        cabecalho.push(dict.t("timer.total"));
        cabecalho.push(dict.t("timer.csv.done"));

        let celula = |segundos: Option<&f64>| match segundos {
            Some(segundos) if *segundos > 0.0 => format_seconds(*segundos),
            _ => String::new(),
        };
        let mut linhas = vec![cabecalho];
        for campanha in &campanhas {
            let mut linha = vec![format_date(&campanha.started_at)];
            let antiga = is_legacy(campanha);
            for posicao in 0..CAMPAIGN_ACTS {
                let dela = !antiga || posicao < INTERLUDE_SLOT;
                linha.push(celula(campanha.acts.get(posicao).filter(|_| dela)));
            }
            for n in 0..interludios {
                linha.push(celula(campanha.acts.get(INTERLUDE_SLOT + n).filter(|_| antiga)));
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
            now_ms: 0,
            character: String::new(),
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

    /// Os 18 casos do teste do `upstream` (`test-timer-reset.mjs`), com os mesmos números.
    #[test]
    fn a_regra_do_personagem_novo_segue_os_casos_do_upstream() {
        const MIN: i64 = 60_000;
        const T0: i64 = 1_000_000_000_000;
        let base = RestartInput {
            owner: Some("Zed"),
            character: "Zed",
            level: 2,
            in_first_act: true,
            started_at_ms: T0,
            now_ms: T0 + 2 * MIN,
            total_seconds: 100.0,
            current_act: 1,
            first_area_at: T0,
        };
        type Mexe = dyn Fn(&mut RestartInput<'static>);
        let d = |mexe: &Mexe| {
            let mut input = base;
            mexe(&mut input);
            restart_decision(&input)
        };
        use Restart::{Adopt, Keep, Restart as Recomeca};
        let casos: [(&str, Restart, &Mexe); 14] = [
            ("dono chega ao nível 2 no começo da campanha", Keep, &|_| {}),
            ("jogador lento (até 10 min) não perde a campanha", Keep, &|i| {
                i.total_seconds = LEVEL2_LATE_S - 1.0;
                i.now_ms = T0 + 9 * MIN;
            }),
            ("mesmo nome, nível 2 depois de 10 min de jogo", Recomeca, &|i| {
                i.total_seconds = LEVEL2_LATE_S;
                i.now_ms = T0 + 11 * MIN;
            }),
            ("mesmo nome voltou à primeira área vindo de fora", Recomeca, &|i| {
                i.first_area_at = T0 + 5 * MIN;
                i.now_ms = T0 + 6 * MIN;
                i.total_seconds = 300.0;
            }),
            ("mesmo nome no Ato 1 com a campanha já no Ato 2", Recomeca, &|i| i.current_act = 2),
            ("campanha antiga (não é mais nova)", Recomeca, &|i| {
                i.now_ms = T0 + 30 * MIN;
                i.total_seconds = 1500.0;
            }),
            ("fora do Ato 1 nunca recomeça", Keep, &|i| {
                i.in_first_act = false;
                i.current_act = 2;
            }),
            ("dono subindo de nível", Keep, &|i| i.level = 5),
            ("companheiro de grupo em outro ato", Keep, &|i| {
                i.character = "Amigo";
                i.in_first_act = false;
            }),
            ("nome novo numa campanha recém-começada só troca o dono", Adopt, &|i| i.character = "Novo"),
            ("nome novo que entrou de novo na primeira área", Recomeca, &|i| {
                i.character = "Novo";
                i.first_area_at = T0 + 5 * MIN;
                i.now_ms = T0 + 6 * MIN;
            }),
            ("nome novo com a campanha antiga", Recomeca, &|i| {
                i.character = "Novo";
                i.now_ms = T0 + 30 * MIN;
                i.total_seconds = 1500.0;
            }),
            ("campanha sem dono pega o personagem", Adopt, &|i| {
                i.owner = None;
                i.level = 7;
            }),
            ("outro personagem de nível alto", Keep, &|i| {
                i.character = "Outro";
                i.level = 9;
            }),
        ];
        for (nome, esperado, mexe) in casos {
            assert_eq!(d(mexe), esperado, "{nome}");
        }

        assert_eq!(seed_seconds(T0 - MIN, T0, T0 + 5 * MIN), 0.0, "entrada antiga na primeira área não conta");
        assert_eq!(seed_seconds(0, T0, T0 + 5 * MIN), 0.0, "sem entrada conhecida");
        assert_eq!(seed_seconds(T0 + MIN, T0, T0 + 3 * MIN), 120.0, "conta desde a entrada do personagem novo");
        assert_eq!(seed_seconds(T0 + MIN, T0, T0 + 60 * MIN), 600.0, "no máximo 10 min");
    }

    /// Do log ao cronômetro: o personagem recriado leva a campanha velha para o histórico e começa outra no Ato 1,
    /// com o tempo que já jogou; o personagem de grupo não mexe em nada.
    #[test]
    fn personagem_recriado_recomeca_a_campanha() {
        let dados = dados();
        let cfg = config::Timer { enabled: true, auto_start: true, ..config::Timer::default() };
        let t0 = crate::price::check::iso_ms("2026-11-30T12:00:00.000Z").expect("a data do teste");
        let agora = |ms: i64, personagem: &str| NewRun {
            id: format!("run-{ms}"),
            started_at: format!("2026-11-30T{:02}:{:02}:00.000Z", 12 + ms / 3_600_000, ms / 60_000 % 60),
            now_ms: t0 + ms,
            character: personagem.into(),
        };
        let mut timer = Timer::default();
        timer.already_in("g1_town");
        assert_eq!(timer.on_area(FIRST_AREA, &cfg, &dados, agora(0, "Zed")), TimerEvent::Started);
        assert_eq!(timer.run.as_ref().and_then(|run| run.character.as_deref()), Some("Zed"), "começa com dono");
        // Joga meia hora e chega ao Ato 2.
        timer.run.as_mut().expect("começou").acts[0] = 1500.0;
        timer.on_area("g2_1", &cfg, &dados, agora(30 * 60_000, "Zed"));
        assert_eq!(timer.current_act, 2);

        // Um companheiro de grupo sobe de nível em outro ato: nada muda.
        let amigo = timer.on_level("Amigo", 2, "g2_1", &dados, agora(31 * 60_000, "Zed"));
        assert_eq!(amigo, TimerEvent::Nothing);

        // O jogador cria outro personagem: entra na primeira área vindo da tela de login e sobe ao nível 2.
        timer.already_in("");
        timer.on_area(FIRST_AREA, &cfg, &dados, agora(40 * 60_000, "Novo"));
        let evento = timer.on_level("Novo", 2, FIRST_AREA, &dados, agora(42 * 60_000, "Novo"));
        assert_eq!(evento, TimerEvent::Restarted);
        let run = timer.run.as_ref().expect("a campanha nova");
        assert_eq!(run.character.as_deref(), Some("Novo"));
        assert_eq!(run.acts[0], 120.0, "os 2 minutos desde a primeira área");
        assert_eq!(timer.current_act, 1);
        assert_eq!(timer.history.len(), 1, "a velha foi para o histórico");
        assert!(!timer.history[0].finished, "sem virar recorde");

        // Voltar à primeira área pela cidade do Ato 1 é o mesmo personagem.
        timer.on_area("g1_town", &cfg, &dados, agora(43 * 60_000, "Novo"));
        timer.on_area(FIRST_AREA, &cfg, &dados, agora(44 * 60_000, "Novo"));
        assert_eq!(timer.on_level("Novo", 2, FIRST_AREA, &dados, agora(45 * 60_000, "Novo")), TimerEvent::Nothing);
    }

    /// A campanha de antes desta regra (sem dono) passa a ser do personagem que sobe de nível, sem perder tempo.
    #[test]
    fn campanha_sem_dono_ganha_o_personagem() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g2_1"), &dados, novo("velha"));
        assert_eq!(timer.run.as_ref().and_then(|run| run.character.clone()), None);
        timer.run.as_mut().expect("começou").acts[1] = 300.0;
        let mut quando = novo("outra");
        quando.now_ms = crate::price::check::iso_ms("2026-11-30T13:00:00.000Z").expect("a data");
        assert_eq!(timer.on_level("Zed", 20, "g2_1", &dados, quando), TimerEvent::Adopted);
        let run = timer.run.as_ref().expect("a mesma campanha");
        assert_eq!((run.id.as_str(), run.character.as_deref(), run.acts[1]), ("velha", Some("Zed"), 300.0));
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

    /// O endgame (ato 8) não pode virar um ato do cronômetro: a campanha tem seis atos.
    #[test]
    fn comecar_no_endgame_cai_no_ultimo_ato() {
        let dados = dados();
        let mut timer = Timer::default();
        timer.start(&em("g6_1"), &dados, novo("a"));
        assert_eq!(timer.current_act, 6);
        let mut no_endgame = Timer::default();
        no_endgame.start(&em("G_Endgame_Town"), &dados, novo("b"));
        assert_eq!(no_endgame.current_act, CAMPAIGN_ACTS as u32, "o que passa de 6 é o endgame, que o app limita a 6");
        // O arquivo continua com as sete posições do app em Electron.
        assert_eq!(no_endgame.run.as_ref().unwrap().acts.len(), TIMER_ACTS);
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
        assert_eq!(timer.on_area("g6_1", &cfg, &dados, novo("x")), TimerEvent::ActAdvanced(6));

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
        for ato in ["g1_1", "g2_1", "g3_1", "g4_1", "g5_1"] {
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
            let salvo = |t: &Timer| (t.run.clone(), t.current_act, t.history.clone());
            assert_eq!(salvo(&timer), salvo(&antes), "a campanha do {ato} fica como estava");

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
        // Data + 6 atos + total + concluída.
        assert_eq!(linhas[0].split(';').count(), 9);
        assert!(linhas[0].contains("\"Ato 6\";\"Total\""), "{}", linhas[0]);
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
                character: None,
            }),
            ..Timer::default()
        };
        let csv = com_campanha.csv(&dict, |_| String::from("a\"b"));
        assert!(csv.contains("\"a\"\"b\""), "{csv}");
    }

    /// A campanha de antes da 1.0 do jogo tem tempo na sétima posição (o Interlúdio 3). No CSV ela ganha as colunas dos
    /// Interlúdios, com os Atos 5 e 6 vazios; a de agora fica com os seis atos e os Interlúdios vazios.
    #[test]
    fn a_campanha_de_antes_da_1_0_tem_as_colunas_dos_interludios() {
        let dict = Dictionary::new(crate::i18n::UiLang::PtBr);
        let campanha = |id: &str, acts: [f64; TIMER_ACTS]| TimerRun {
            id: id.into(),
            started_at: id.into(),
            acts: acts.to_vec(),
            finished: true,
            character: None,
        };
        let antiga = campanha("antiga", [60.0, 61.0, 62.0, 63.0, 64.0, 65.0, 66.0]);
        let nova = campanha("nova", [60.0, 61.0, 62.0, 63.0, 124.0, 125.0, 0.0]);
        assert!(is_legacy(&antiga) && !is_legacy(&nova));
        assert!(!is_legacy(&TimerRun::default()), "sem a lista de tempos não é antiga");

        let timer = Timer { history: vec![nova.clone(), antiga], ..Timer::default() };
        let csv = timer.csv(&dict, str::to_owned);
        let linhas: Vec<Vec<&str>> = csv.split("\r\n").map(|linha| linha.split(';').collect()).collect();
        // Data + 6 atos + 3 interlúdios + total + concluída.
        assert_eq!(linhas[0].len(), 12, "{csv}");
        assert_eq!(linhas[0][5..10], ["\"Ato 5\"", "\"Ato 6\"", "\"Interlúdio 1\"", "\"Interlúdio 2\"", "\"Interlúdio 3\""]);
        assert_eq!(linhas[1][0], "\"nova\"");
        assert_eq!(linhas[1][5..10], ["\"02:04\"", "\"02:05\"", "\"\"", "\"\"", "\"\""]);
        assert_eq!(linhas[2][0], "\"antiga\"");
        assert_eq!(linhas[2][4..10], ["\"01:03\"", "\"\"", "\"\"", "\"01:04\"", "\"01:05\"", "\"01:06\""]);
        assert_eq!(linhas[2][10], "\"07:21\"", "o total soma tudo");
        // Sem campanha antiga, as colunas dos Interlúdios não aparecem.
        let so_nova = Timer { history: vec![nova], ..Timer::default() };
        assert_eq!(so_nova.csv(&dict, str::to_owned).split("\r\n").next().unwrap().split(';').count(), 9);

        // Terminada, o "tempo do ato" é o do último ato de cada uma.
        let fim = |acts: [f64; TIMER_ACTS]| Timer { run: Some(campanha("x", acts)), ..Timer::default() }.act_seconds();
        assert_eq!(fim([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 0.0]), 6.0);
        assert_eq!(fim([1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]), 7.0);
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
