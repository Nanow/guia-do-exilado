//! O progresso do jogador: o guia, o cronômetro e o `state.json`.
//!
//! As regras são do `gde-core`; aqui fica o que as junta com o mundo: o que o log contou, o relógio e
//! o arquivo. É o papel de `guide-engine.service.ts` + `timer.service.ts` + `state.service.ts`.
//!
//! **O `state.json` é dividido com o app em Electron**, e os dois podem estar abertos ao mesmo tempo
//! (este mora na bandeja). Daí as quatro regras da gravação:
//!
//! 1. Abrir o app não grava nada. Só grava quem mudou alguma coisa.
//! 2. Antes de gravar, olha se o arquivo mudou por fora. Se mudou, vale o que está lá, **menos** o que o
//!    jogador acabou de fazer aqui.
//! 3. Chave que este app não conhece volta intacta.
//! 4. Arquivo ilegível é guardado ao lado antes de ser substituído: progresso perdido não volta.

use std::path::PathBuf;
use std::time::SystemTime;

use serde_json::{json, Value};

use gde_core::config::AppConfig;
use gde_core::guide_engine::{GuideEngine, Pages};
use gde_core::level::LevelCheck;
use gde_core::state::PersistedState;
use gde_core::timer::{NewRun, Timer, TimerEnv, TimerEvent, TimerStatus};
use gde_core::{Dictionary, GameData, GameView};
use gde_platform::{local_time, JsonStore, LogState, Signal};

/// O cronômetro não soma mais que isto de uma vez, para não contar o tempo em que o computador dormiu.
const MAX_TICK_MS: i64 = 2_000;
/// Enquanto o cronômetro anda, no máximo uma gravação a cada tanto (como o `state.service.ts`).
const SAVE_EVERY_MS: i64 = 5_000;
/// De quanto em quanto tempo olha se o arquivo mudou por fora.
const WATCH_EVERY_MS: i64 = 2_000;

/// O que mudou aqui e ainda não foi para o arquivo.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Dirty {
    /// O passo do guia.
    guide: bool,
    /// O cronômetro, por decisão: começou, pausou, virou o ato, terminou.
    timer: bool,
    /// O cronômetro, só porque o tempo passou.
    ticked: bool,
}

impl Dirty {
    fn any(self) -> bool {
        self.guide || self.timer || self.ticked
    }
}

/// O arquivo como este app o viu pela última vez.
#[derive(Debug, Clone, Default, PartialEq)]
struct Seen {
    text: Option<String>,
    modified: Option<SystemTime>,
}

pub struct Progress {
    data: GameData,
    guide: GuideEngine,
    timer: Timer,
    store: JsonStore,
    seen: Seen,
    dirty: Dirty,
    last_tick: Option<i64>,
    last_save: i64,
    last_watch: i64,
    /// Virou o ato ou terminou a campanha, e a planilha ainda não foi gravada.
    export_due: bool,
}

impl Progress {
    /// Abre com o progresso guardado. Não grava nada.
    pub fn open(data: GameData, store: JsonStore) -> Self {
        let state = parse(read_text(&store).as_deref()).unwrap_or_default();
        let mut progress = Self {
            data,
            guide: GuideEngine::from_state(&state),
            timer: Timer::from_state(&state),
            store,
            seen: Seen::default(),
            dirty: Dirty::default(),
            last_tick: None,
            last_save: 0,
            last_watch: 0,
            export_due: false,
        };
        progress.seen = progress.look();
        progress
    }

    pub fn data(&self) -> &GameData {
        &self.data
    }

    /// Os dados do jogo nos dois idiomas escolhidos: o da interface e o do jogo.
    pub fn view(&self, cfg: &AppConfig) -> GameView<'_> {
        self.data.view(cfg.ui.lang, cfg.ui.game_names)
    }

    /// O guia com os filtros das configurações, e onde o jogador está nele.
    pub fn pages(&self, cfg: &AppConfig) -> Pages<'_> {
        self.guide.pages(self.view(cfg), &cfg.guide)
    }

    pub fn timer(&self) -> &Timer {
        &self.timer
    }

    pub fn timer_status(&self, cfg: &AppConfig, env: &TimerEnv) -> TimerStatus {
        self.timer.status(&cfg.timer, env, &self.data)
    }

    /// O personagem comparado com a área. Em cidade e hideout não há o que comparar.
    pub fn level(&self, game: &LogState) -> LevelCheck {
        let area = game.area_id.as_deref().unwrap_or_default();
        let number = |level: Option<i64>| level.and_then(|level| u32::try_from(level).ok());
        LevelCheck {
            char_level: number(game.level),
            area_level: if self.data.is_town(area) { None } else { number(game.area_level) },
        }
    }

    // ── o que o log conta ──

    /// Um sinal do log. Devolve `true` quando o progresso mudou (e já foi gravado). `game` é o que o log já contou
    /// (o personagem e a área de agora), com este sinal incluído.
    pub fn signal(&mut self, signal: &Signal, game: &LogState, cfg: &AppConfig, now: i64) -> bool {
        match signal {
            Signal::Area { area_id, initial, .. } => {
                let view = self.data.view(cfg.ui.lang, cfg.ui.game_names);
                let moved = self.guide.on_area(area_id, *initial, view, &cfg.guide, now);
                self.dirty.guide |= moved;
                // A área recuperada do histórico do log não é entrada agora: o cronômetro não a conta, só guarda de onde
                // vem a próxima.
                let event = if *initial {
                    self.timer.already_in(area_id);
                    TimerEvent::Nothing
                } else {
                    self.timer.on_area(area_id, &cfg.timer, &self.data, new_run(now, &game.character))
                };
                let timed = event != TimerEvent::Nothing;
                self.export_due |= matches!(event, TimerEvent::ActAdvanced(_) | TimerEvent::Finished | TimerEvent::Restarted);
                self.dirty.timer |= timed;
                if moved || timed {
                    self.save(now);
                }
                moved || timed
            }
            Signal::Login => {
                self.guide.on_login();
                false
            }
            Signal::Death => {
                self.guide.on_death(now);
                false
            }
            // Personagem novo: a campanha recomeça (e a velha vai para a planilha) ou só troca de dono.
            Signal::LevelUp { character, level, .. } => {
                let area = game.area_id.as_deref().unwrap_or_default();
                let event = self.timer.on_level(character, *level, area, &self.data, new_run(now, character));
                if event == TimerEvent::Nothing {
                    return false;
                }
                self.export_due |= event == TimerEvent::Restarted;
                self.dirty.timer = true;
                self.save(now);
                true
            }
            Signal::StatusChanged => false,
        }
    }

    /// O tempo passou: soma no cronômetro, grava de vez em quando e vê se o arquivo mudou por fora.
    pub fn pass(&mut self, cfg: &AppConfig, env: &TimerEnv, now: i64) {
        let before = self.last_tick.replace(now).unwrap_or(now);
        let delta = (now - before).clamp(0, MAX_TICK_MS) as f64 / 1000.0;
        if delta > 0.0 {
            self.dirty.ticked |= self.timer.tick(delta, &cfg.timer, env, &self.data);
        }
        if self.dirty.any() && now - self.last_save >= SAVE_EVERY_MS {
            self.save(now);
        } else if !self.dirty.any() && now - self.last_watch >= WATCH_EVERY_MS {
            self.last_watch = now;
            self.adopt_if_changed();
        }
    }

    // ── o que o jogador faz ──

    /// Faz um movimento do guia à mão. Devolve se saiu do lugar.
    fn by_hand(
        &mut self,
        cfg: &AppConfig,
        now: i64,
        step: impl FnOnce(&mut GuideEngine, &Pages<'_>) -> bool,
    ) -> bool {
        let pages = self.guide.pages(self.data.view(cfg.ui.lang, cfg.ui.game_names), &cfg.guide);
        let moved = step(&mut self.guide, &pages);
        if moved {
            self.dirty.guide = true;
            self.save(now);
        }
        moved
    }

    pub fn next(&mut self, cfg: &AppConfig, now: i64) -> bool {
        self.by_hand(cfg, now, |guide, pages| guide.next(pages, true, now))
    }

    pub fn prev(&mut self, cfg: &AppConfig, now: i64) -> bool {
        self.by_hand(cfg, now, |guide, pages| guide.prev(pages, now))
    }

    pub fn go_to(&mut self, id: &str, cfg: &AppConfig, now: i64) -> bool {
        self.by_hand(cfg, now, |guide, pages| guide.go_to(pages, id, now))
    }

    /// Volta o guia ao começo. Quem pede confirmação é a tela.
    pub fn restart(&mut self, cfg: &AppConfig, now: i64) -> bool {
        self.by_hand(cfg, now, |guide, pages| guide.reset(pages, now))
    }

    /// O botão do cronômetro: começa quando não há campanha andando, senão pausa ou retoma.
    pub fn toggle_timer(&mut self, cfg: &AppConfig, env: &TimerEnv, now: i64) {
        match self.timer_status(cfg, env) {
            TimerStatus::Idle | TimerStatus::Finished => {
                self.timer.start(env, &self.data, new_run(now, &env.character));
            }
            TimerStatus::Running | TimerStatus::Paused => {
                self.timer.toggle_pause(env, &self.data, new_run(now, &env.character));
            }
        }
        self.dirty.timer = true;
        self.save(now);
    }

    /// Zera o cronômetro da campanha de agora. Quem pede confirmação é a tela; as concluídas ficam.
    pub fn reset_timer(&mut self, now: i64) {
        self.timer.reset();
        self.dirty.timer = true;
        self.save(now);
    }

    // ── a planilha ──

    /// A planilha está por gravar? Pergunta uma vez só.
    pub fn take_export(&mut self) -> bool {
        std::mem::take(&mut self.export_due)
    }

    /// As campanhas em CSV, com a data de cada uma na hora do jogador.
    pub fn csv(&self, cfg: &AppConfig) -> String {
        let lang = cfg.ui.lang;
        self.timer.csv(&Dictionary::new(lang), |started| {
            local_time::millis_of_iso(started)
                .map_or_else(|| started.to_owned(), |millis| local_time::local(millis).full(lang))
        })
    }

    // ── o arquivo ──

    /// Grava o que falta gravar, se faltar. É o que a saída do app chama.
    pub fn flush(&mut self, now: i64) {
        if self.dirty.any() {
            self.save(now);
        }
    }

    fn look(&self) -> Seen {
        Seen {
            text: read_text(&self.store),
            modified: std::fs::metadata(self.store.path()).and_then(|meta| meta.modified()).ok(),
        }
    }

    /// O arquivo mudou por fora e aqui não há nada pendente: passa a valer o que está lá.
    fn adopt_if_changed(&mut self) -> bool {
        let modified = std::fs::metadata(self.store.path()).and_then(|meta| meta.modified()).ok();
        if modified == self.seen.modified {
            return false;
        }
        let now = self.look();
        let changed = now.text != self.seen.text;
        if changed {
            if let Some(theirs) = parse(now.text.as_deref()) {
                self.guide.adopt(&theirs);
                self.timer.adopt_saved(&theirs);
            }
        }
        self.seen = now;
        changed
    }

    fn save(&mut self, now: i64) {
        self.last_save = now;
        // Sempre lido antes de gravar, mesmo com a data do arquivo igual à da última vez: ela anda em passos de até
        // 15 ms no Windows, e uma gravação do app em Electron logo depois desta passaria por não mudada.
        let disk = read_text(&self.store);
        let external = disk != self.seen.text;
        let parsed = parse(disk.as_deref());

        // Mudou por fora: vale o que está no arquivo, menos o que o jogador acabou de fazer aqui. O
        // tempo que só passou não é decisão de ninguém, e perde para o cronômetro de lá.
        if let Some(theirs) = parsed.as_ref().filter(|_| external) {
            if !self.dirty.guide {
                self.guide.adopt(theirs);
            }
            if self.dirty.timer {
                let ours = &mut self.timer.history;
                let missing = theirs.history.iter().filter(|run| ours.iter().all(|r| r.id != run.id));
                let missing: Vec<_> = missing.cloned().collect();
                ours.extend(missing);
            } else {
                self.timer.adopt_saved(theirs);
            }
        }
        if parsed.is_none() && self.store.path().exists() {
            self.set_aside();
        }

        let mut state = PersistedState::default();
        self.guide.write_into(&mut state);
        self.timer.write_into(&mut state);

        // Por cima do que já estava no arquivo: chave que este app não conhece volta intacta.
        let mut file = parsed
            .is_some()
            .then(|| serde_json::from_str::<Value>(disk.as_deref().unwrap_or_default()).ok())
            .flatten()
            .unwrap_or_else(|| json!({}));
        if let Ok(Value::Object(ours)) = serde_json::to_value(&state) {
            for (key, value) in ours {
                file[key] = value;
            }
        }
        // O que foi gravado é o que este app viu: não precisa ler de volta (até 10/12/2026, com o cronômetro andando,
        // cada gravação a cada 5 s lia o arquivo de novo logo depois).
        match self.store.write_text(&file) {
            Ok(text) => {
                self.dirty = Dirty::default();
                let modified = std::fs::metadata(self.store.path()).and_then(|meta| meta.modified()).ok();
                self.seen = Seen { text: Some(text), modified };
            }
            Err(_) => self.seen = self.look(),
        }
    }

    /// Guarda ao lado um arquivo que não deu para ler, sem apagar um que já tenha sido guardado.
    fn set_aside(&self) {
        let aside: PathBuf = self.store.path().with_extension("ilegivel.json");
        if !aside.exists() {
            let _ = std::fs::copy(self.store.path(), aside);
        }
    }
}

fn read_text(store: &JsonStore) -> Option<String> {
    std::fs::read_to_string(store.path()).ok()
}

/// O estado do arquivo. `None` quando não existe ou não é o que este app espera.
fn parse(text: Option<&str>) -> Option<PersistedState> {
    let value: Value = serde_json::from_str(text?).ok()?;
    value.is_object().then(|| serde_json::from_value(value).ok()).flatten()
}

/// Agora, em milissegundos. O `gde-core` nunca olha o relógio: quem chama informa.
pub fn now_ms() -> i64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |since| since.as_millis() as i64)
}

/// A identidade de uma campanha nova, no formato do app em Electron (`crypto.randomUUID()` e
/// `toISOString()`), com o momento e o personagem de agora (o dono, se ela começar).
fn new_run(now: i64, character: &str) -> NewRun {
    use std::hash::{BuildHasher, Hasher};
    // O `RandomState` é semeado pelo sistema a cada processo e a cada instância: para um id que só
    // precisa ser diferente dos outros cinquenta do histórico, sobra.
    let random = || {
        let mut hasher = std::hash::RandomState::new().build_hasher();
        hasher.write_i64(now);
        hasher.finish()
    };
    let (high, low) = (random(), random());
    NewRun {
        id: format!(
            "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
            high >> 32,
            (high >> 16) & 0xffff,
            high & 0x0fff,
            (low >> 48) & 0x3fff | 0x8000,
            low & 0xffff_ffff_ffff,
        ),
        started_at: gde_platform::log::iso_from_millis(now),
        now_ms: now,
        character: character.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::UiLang;

    const T0: i64 = 1_764_547_200_000;

    struct Mesa {
        dir: PathBuf,
        cfg: AppConfig,
    }

    impl Mesa {
        fn nova(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-progresso-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self { dir, cfg: gde_core::config::prepare(None, UiLang::PtBr).config }
        }

        fn abre(&self) -> Progress {
            Progress::open(crate::game_data_once().clone(), JsonStore::new(&self.dir, "state"))
        }

        fn arquivo(&self) -> PathBuf {
            self.dir.join("state.json")
        }

        fn gravado(&self) -> Value {
            serde_json::from_str(&std::fs::read_to_string(self.arquivo()).unwrap()).unwrap()
        }

        /// Grava como o app em Electron gravaria, por fora deste.
        fn grava_por_fora(&self, value: &Value) {
            std::fs::create_dir_all(&self.dir).unwrap();
            std::fs::write(self.arquivo(), serde_json::to_string_pretty(value).unwrap()).unwrap();
        }

        fn passo(&self, progress: &Progress) -> String {
            progress.pages(&self.cfg).current().unwrap().step.id.clone()
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn area(id: &str, initial: bool) -> Signal {
        Signal::Area { area_id: id.into(), area_level: 2, seed: None, initial }
    }

    fn jogando() -> TimerEnv {
        TimerEnv { focus_detection: true, poe_focused: true, area_id: "g1_1".into(), ..Default::default() }
    }

    #[test]
    fn abrir_o_app_nao_grava_nada() {
        let mesa = Mesa::nova("abrir");
        let mut progress = mesa.abre();
        progress.pass(&mesa.cfg, &TimerEnv::default(), T0);
        progress.pass(&mesa.cfg, &TimerEnv::default(), T0 + 60_000);
        progress.flush(T0 + 60_000);
        assert!(!mesa.arquivo().exists(), "sem mudança não há o que gravar");
    }

    #[test]
    fn o_passo_vai_para_o_arquivo_e_volta() {
        let mesa = Mesa::nova("passo");
        let mut progress = mesa.abre();
        assert_eq!(mesa.passo(&progress), "a1-01");
        assert!(progress.next(&mesa.cfg, T0));
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a1-02");
        assert_eq!(mesa.passo(&mesa.abre()), "a1-02", "abrir de novo continua de onde parou");
        assert!(progress.prev(&mesa.cfg, T0));
        assert!(!progress.prev(&mesa.cfg, T0), "no começo não há para onde voltar");
    }

    #[test]
    fn o_log_anda_com_o_guia() {
        let mesa = Mesa::nova("log");
        let mut progress = mesa.abre();
        assert!(progress.signal(&area("g1_town", false), &LogState::default(), &mesa.cfg, T0));
        assert_eq!(mesa.passo(&progress), "a1-02");
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a1-02");
    }

    /// Morreu e renasceu na cidade: entrar nela não é chegar ao destino.
    #[test]
    fn renascer_nao_avanca() {
        let mesa = Mesa::nova("morte");
        let mut progress = mesa.abre();
        progress.signal(&area("g1_1", false), &LogState::default(), &mesa.cfg, T0);
        progress.signal(&Signal::Death, &LogState::default(), &mesa.cfg, T0 + 1_000);
        progress.signal(&area("g1_town", false), &LogState::default(), &mesa.cfg, T0 + 2_000);
        assert_eq!(mesa.passo(&progress), "a1-01");
    }

    #[test]
    fn entrar_na_praia_comeca_o_cronometro_so_ao_vivo() {
        let mesa = Mesa::nova("praia");
        let mut progress = mesa.abre();
        progress.signal(&area("g1_1", true), &LogState::default(), &mesa.cfg, T0);
        assert!(progress.timer().run.is_none(), "a área do histórico não começa campanha");
        progress.signal(&area("g1_town", false), &LogState::default(), &mesa.cfg, T0);
        progress.signal(&area("g1_1", false), &LogState::default(), &mesa.cfg, T0 + 5_000);
        let run = progress.timer().run.clone().expect("a campanha começou");
        assert_eq!(run.started_at, gde_platform::log::iso_from_millis(T0 + 5_000));
        assert_eq!(mesa.gravado()["timer"]["run"]["id"], run.id.as_str());
    }

    /// Do log ao arquivo: a campanha começa com o dono, o personagem recriado a recomeça e a velha vai para o
    /// histórico gravado, com a planilha pedida.
    #[test]
    fn personagem_recriado_recomeca_a_campanha_gravada() {
        let mesa = Mesa::nova("recriado");
        let mut progress = mesa.abre();
        let mut game = LogState { character: "Zed".into(), area_id: Some("g1_1".into()), ..LogState::default() };
        progress.signal(&area("g1_town", true), &game, &mesa.cfg, T0);
        progress.signal(&area("g1_1", false), &game, &mesa.cfg, T0);
        assert_eq!(mesa.gravado()["timer"]["run"]["character"], "Zed");
        let env = TimerEnv { character: "Zed".into(), ..jogando() };
        // Meia hora de jogo, de segundo em segundo.
        for s in 1..=1_800 {
            progress.pass(&mesa.cfg, &env, T0 + s * 1_000);
        }
        progress.signal(&area("g2_1", false), &game, &mesa.cfg, T0 + 1_900_000);
        let velha = progress.timer().run.clone().expect("a campanha");

        // O personagem estava no Ato 2. O mesmo nome, recriado: entra na primeira área e chega ao nível 2.
        game.area_id = Some("g1_1".into());
        progress.signal(&Signal::Login, &game, &mesa.cfg, T0 + 2_000_000);
        progress.signal(&area("g1_1", false), &game, &mesa.cfg, T0 + 2_000_000);
        let subiu = Signal::LevelUp { character: "Zed".into(), class_name: "Witch".into(), level: 2 };
        assert!(progress.signal(&subiu, &game, &mesa.cfg, T0 + 2_060_000), "o cronômetro mudou");
        let nova = progress.timer().run.clone().expect("a campanha nova");
        assert_ne!(nova.id, velha.id);
        assert_eq!(nova.acts[0], 60.0, "o minuto desde a primeira área");
        assert!(progress.take_export(), "a velha vai para a planilha");
        let gravado = mesa.gravado();
        assert_eq!(gravado["timer"]["run"]["id"], nova.id.as_str());
        assert_eq!(gravado["history"][0]["id"], velha.id.as_str());

        // Subir de nível de novo, como dono, não mexe em nada.
        let de_novo = Signal::LevelUp { character: "Zed".into(), class_name: "Witch".into(), level: 3 };
        assert!(!progress.signal(&de_novo, &game, &mesa.cfg, T0 + 2_100_000));
    }

    #[test]
    fn o_tempo_soma_limitado_e_grava_de_tempos_em_tempos() {
        let mesa = Mesa::nova("tempo");
        let mut progress = mesa.abre();
        let env = jogando();
        progress.toggle_timer(&mesa.cfg, &env, T0);
        assert_eq!(progress.timer_status(&mesa.cfg, &env), TimerStatus::Running);
        progress.pass(&mesa.cfg, &env, T0);
        for i in 1..=4 {
            progress.pass(&mesa.cfg, &env, T0 + i * 1_000);
        }
        assert!((progress.timer().total_seconds() - 4.0).abs() < 1e-9);
        assert_eq!(mesa.gravado()["timer"]["run"]["acts"][0], 0.0, "ainda não deu 5 s");
        progress.pass(&mesa.cfg, &env, T0 + 5_000);
        assert_eq!(mesa.gravado()["timer"]["run"]["acts"][0], 5.0);
        // O computador dormiu uma hora: soma 2 segundos, não uma hora.
        progress.pass(&mesa.cfg, &env, T0 + 3_605_000);
        assert!((progress.timer().total_seconds() - 7.0).abs() < 1e-9);
    }

    #[test]
    fn com_o_jogo_fora_de_foco_o_tempo_nao_anda() {
        let mesa = Mesa::nova("foco");
        let mut progress = mesa.abre();
        let fora = TimerEnv { poe_focused: false, ..jogando() };
        progress.toggle_timer(&mesa.cfg, &fora, T0);
        assert_eq!(progress.timer_status(&mesa.cfg, &fora), TimerStatus::Paused);
        progress.pass(&mesa.cfg, &fora, T0);
        progress.pass(&mesa.cfg, &fora, T0 + 1_000);
        assert_eq!(progress.timer().total_seconds(), 0.0);
    }

    #[test]
    fn sair_grava_o_que_faltava() {
        let mesa = Mesa::nova("sair");
        let mut progress = mesa.abre();
        let env = jogando();
        progress.toggle_timer(&mesa.cfg, &env, T0);
        progress.pass(&mesa.cfg, &env, T0);
        progress.pass(&mesa.cfg, &env, T0 + 1_500);
        assert_eq!(mesa.gravado()["timer"]["run"]["acts"][0], 0.0);
        progress.flush(T0 + 1_500);
        assert_eq!(mesa.gravado()["timer"]["run"]["acts"][0], 1.5);
    }

    // ── os dois apps no mesmo arquivo ──

    #[test]
    fn chave_desconhecida_volta_intacta() {
        let mesa = Mesa::nova("chave");
        mesa.grava_por_fora(&json!({ "guide": { "stepId": "a1-02" }, "mapas": { "contados": 7 } }));
        let mut progress = mesa.abre();
        assert_eq!(mesa.passo(&progress), "a1-02");
        progress.next(&mesa.cfg, T0);
        assert_eq!(mesa.gravado()["mapas"]["contados"], 7);
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a1-05");
    }

    #[test]
    fn o_que_o_outro_app_gravou_aparece_aqui() {
        let mesa = Mesa::nova("fora");
        let mut progress = mesa.abre();
        progress.next(&mesa.cfg, T0);
        mesa.grava_por_fora(&json!({ "guide": { "stepId": "a2-01" } }));
        // O relógio do arquivo pode ter a mesma marca do que acabou de ser gravado: força a releitura.
        progress.seen.modified = None;
        progress.pass(&mesa.cfg, &TimerEnv::default(), T0 + 3_000);
        assert_eq!(mesa.passo(&progress), "a2-01");
    }

    /// O outro app andou com o guia e aqui só o tempo passou: gravar não pode desfazer o que ele fez.
    #[test]
    fn o_tempo_daqui_nao_desfaz_o_passo_de_la() {
        let mesa = Mesa::nova("desfaz");
        let mut progress = mesa.abre();
        let env = jogando();
        progress.toggle_timer(&mesa.cfg, &env, T0);
        progress.pass(&mesa.cfg, &env, T0);
        let de_la = json!({
            "guide": { "stepId": "a3-02" },
            "timer": { "run": { "id": "la", "startedAt": "x", "acts": [100, 0, 0, 0, 0, 0, 0], "finished": false }, "currentAct": 1, "manualPause": false },
            "history": [{ "id": "velha", "startedAt": "y", "acts": [1, 2, 3, 4, 5, 6, 7], "finished": true }],
        });
        mesa.grava_por_fora(&de_la);
        for i in 1..=6 {
            progress.pass(&mesa.cfg, &env, T0 + i * 1_000);
        }
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a3-02");
        assert_eq!(mesa.gravado()["timer"]["run"]["id"], "la");
        assert_eq!(mesa.gravado()["history"][0]["id"], "velha");
        assert_eq!(mesa.passo(&progress), "a3-02");
    }

    /// E o contrário: o clique daqui vale, sem levar embora o cronômetro de lá.
    #[test]
    fn o_clique_daqui_vale_e_o_cronometro_de_la_fica() {
        let mesa = Mesa::nova("clique");
        let mut progress = mesa.abre();
        mesa.grava_por_fora(&json!({
            "guide": { "stepId": "a3-02" },
            "timer": { "run": { "id": "la", "startedAt": "x", "acts": [100, 0, 0, 0, 0, 0, 0], "finished": false }, "currentAct": 1, "manualPause": true },
        }));
        progress.go_to("a1-07", &mesa.cfg, T0);
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a1-07");
        assert_eq!(mesa.gravado()["timer"]["run"]["id"], "la");
    }

    /// Começou uma campanha aqui com o histórico de lá no arquivo: as duas coisas ficam.
    #[test]
    fn o_historico_de_la_nao_some() {
        let mesa = Mesa::nova("historico");
        let mut progress = mesa.abre();
        mesa.grava_por_fora(&json!({
            "history": [{ "id": "velha", "startedAt": "y", "acts": [1, 2, 3, 4, 5, 6, 7], "finished": true }],
        }));
        progress.toggle_timer(&mesa.cfg, &jogando(), T0);
        assert_eq!(mesa.gravado()["history"][0]["id"], "velha");
        assert!(mesa.gravado()["timer"]["run"]["id"].is_string());
    }

    #[test]
    fn arquivo_ilegivel_e_guardado_antes_de_ser_substituido() {
        let mesa = Mesa::nova("ilegivel");
        std::fs::create_dir_all(&mesa.dir).unwrap();
        std::fs::write(mesa.arquivo(), "{ isto nao e json").unwrap();
        let mut progress = mesa.abre();
        assert_eq!(mesa.passo(&progress), "a1-01");
        assert_eq!(std::fs::read_to_string(mesa.arquivo()).unwrap(), "{ isto nao e json");
        progress.next(&mesa.cfg, T0);
        let guardado = std::fs::read_to_string(mesa.dir.join("state.ilegivel.json")).unwrap();
        assert_eq!(guardado, "{ isto nao e json");
        assert_eq!(mesa.gravado()["guide"]["stepId"], "a1-02");
    }

    #[test]
    fn o_id_da_campanha_e_um_uuid_e_nao_repete() {
        let a = new_run(T0, "Zed");
        let b = new_run(T0, "Zed");
        assert_eq!((a.now_ms, a.character.as_str()), (T0, "Zed"));
        assert_ne!(a.id, b.id);
        for id in [&a.id, &b.id] {
            let partes: Vec<_> = id.split('-').map(str::len).collect();
            assert_eq!(partes, [8, 4, 4, 4, 12], "{id}");
            assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()), "{id}");
        }
    }

    #[test]
    fn em_cidade_nao_ha_nivel_para_comparar() {
        let mesa = Mesa::nova("nivel");
        let progress = mesa.abre();
        let mut game = LogState::new();
        game.level = Some(12);
        game.area_level = Some(10);
        game.area_id = Some("g1_2".into());
        assert_eq!(progress.level(&game).diff_label(), "+2");
        game.area_id = Some("g1_town".into());
        assert_eq!(progress.level(&game).area_level, None);
    }
}
