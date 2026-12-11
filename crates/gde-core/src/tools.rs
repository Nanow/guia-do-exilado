//! A aba Ferramentas: alarmes, cronômetro, notas e o diário de trocas — porte de `tools.service.ts`,
//! `trades.component.ts` e do retrato dos widgets (`widget-sync.service.ts`).
//!
//! Tudo é do jogador e fica só no computador dele: nada aqui toca no jogo. O relógio entra de fora
//! (`now`, em milissegundos desde 1970), então as contas se testam sem esperar o tempo passar.
//!
//! **O que muda do app em Electron:** lá isto morava no `localStorage` do navegador embutido (`gde.tools.v1` e
//! `gde.trades.v1`), que o porte não alcança. Aqui o formato é o mesmo, num arquivo próprio da pasta de dados
//! — quem grava é o `gde-ui`.

use serde::{Deserialize, Serialize};

use crate::config::alarm_preset_name;
use crate::hud::HudAlarm;
use crate::i18n::UiLang;

/// O alarme toca (e repete o aviso a cada [`RING_EVERY`]) por no máximo isto. Depois fica marcado como
/// "acabou" até o jogador dispensar.
pub const RING_MS: f64 = 12_000.0;
/// O intervalo entre um aviso e outro enquanto o alarme toca.
pub const RING_EVERY: f64 = 2_000.0;
/// O seletor de tempo vai até 999 minutos, como no app em Electron.
pub const MAX_MINUTES: u32 = 999;
/// O HUD mostra até três alarmes.
pub const HUD_ALARMS: usize = 3;

// ───────────────────────────── relógio ─────────────────────────────

/// `mm:ss`, ou `h:mm:ss` a partir de uma hora. `floor` arredonda para baixo (o cronômetro); sem ele, para
/// cima (a contagem regressiva mostra `00:01` até o último instante).
pub fn clock(ms: f64, floor: bool) -> String {
    let secs = if floor { (ms / 1000.0).floor() } else { (ms / 1000.0).ceil() };
    let secs = if secs.is_finite() { secs.max(0.0) as u64 } else { 0 };
    let (h, m, s) = (secs / 3600, (secs % 3600) / 60, secs % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// Duração curta para os alarmes salvos: `45 s`, `5 min`, `1 h`, `1 h 30`.
pub fn short(secs: f64) -> String {
    let secs = if secs.is_finite() { secs.max(0.0) } else { 0.0 };
    if secs < 60.0 {
        return format!("{} s", secs.round() as u64);
    }
    let minutes = (secs / 60.0).round() as u64;
    if minutes < 60 {
        return format!("{minutes} min");
    }
    let (h, rest) = (minutes / 60, minutes % 60);
    if rest > 0 {
        format!("{h} h {rest}")
    } else {
        format!("{h} h")
    }
}

/// Um identificador curto, como o `Math.random().toString(36).slice(2, 10)` de lá. `seed` vem de quem chama
/// (o relógio e um contador): aqui não há relógio nem sorteio.
pub fn uid(seed: u64) -> String {
    // splitmix64: espalha bem números vizinhos, que é o que o relógio dá.
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    const DIGITS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    (0..8)
        .map(|i| {
            let digit = (z >> (i * 6)) % 36;
            char::from(DIGITS[digit as usize])
        })
        .collect()
}

// ───────────────────────────── alarmes ─────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AlarmState {
    #[default]
    Running,
    Paused,
    Ringing,
}

/// Uma contagem regressiva.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Alarm {
    pub id: String,
    pub label: String,
    /// A duração inteira (ms), para reiniciar.
    pub total: f64,
    /// Quando toca (ms desde 1970), enquanto conta.
    pub ends_at: Option<f64>,
    /// O que faltava quando foi pausado (ms).
    pub left: f64,
    pub state: AlarmState,
}

/// Um alarme salvo, para começar com um clique.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AlarmPreset {
    pub id: String,
    pub label: String,
    /// Duração em segundos.
    pub secs: f64,
    pub icon: String,
}

/// Os desenhos que um alarme salvo pode ter, na ordem do app em Electron.
pub const PRESET_ICONS: [&str; 10] =
    ["coffee", "bag", "swords", "moon", "flame", "timer", "gem", "heart", "star", "map"];

fn default_presets() -> Vec<AlarmPreset> {
    let preset = |id: &str, label: &str, secs: f64, icon: &str| AlarmPreset {
        id: id.into(),
        label: label.into(),
        secs,
        icon: icon.into(),
    };
    // O nome gravado é o português, como no app em Electron; quem mostra traduz ([`Tools::preset_label`]).
    vec![
        preset("p1", "Pausa rápida", 300.0, "coffee"),
        preset("p2", "Verificar trade", 900.0, "bag"),
        preset("p3", "Sessão de farm", 3600.0, "swords"),
        preset("p4", "Hora de descansar", 7200.0, "moon"),
    ]
}

/// O cronômetro: o acumulado e, enquanto corre, desde quando.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stopwatch {
    pub acc: f64,
    pub since: Option<f64>,
}

// ───────────────────────────── notas ─────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteTask {
    pub id: String,
    pub text: String,
    pub done: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub title: String,
    pub text: String,
    pub updated: f64,
    /// Mostrada num widget por cima do jogo.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub tasks: Vec<NoteTask>,
}

impl Note {
    /// O título, ou o começo da primeira linha do texto (até 40 letras).
    pub fn title_of(&self) -> String {
        let title = self.title.trim();
        if !title.is_empty() {
            return title.to_owned();
        }
        self.text.trim().lines().next().unwrap_or_default().chars().take(40).collect()
    }

    pub fn icon_of(&self) -> &str {
        self.icon.as_deref().filter(|icon| !icon.is_empty()).unwrap_or("edit")
    }

    pub fn done(&self) -> usize {
        self.tasks.iter().filter(|task| task.done).count()
    }

    /// Quanto dos objetivos está feito, de 0 a 100.
    pub fn pct(&self) -> u32 {
        if self.tasks.is_empty() {
            return 0;
        }
        ((self.done() as f64 / self.tasks.len() as f64) * 100.0).round() as u32
    }
}

/// Os desenhos que uma nota pode ter, na ordem do app em Electron.
pub const NOTE_ICONS: [&str; 12] =
    ["target", "shield", "map", "hammer", "edit", "gem", "skull", "swords", "flame", "star", "book", "bag"];

/// Um modelo de nota. Os textos são chaves do dicionário (`tools.tpl.*`): o modelo sai no idioma da interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteTemplate {
    pub id: &'static str,
    pub icon: &'static str,
    /// Chave do título; vazia na nota em branco.
    pub title: &'static str,
    pub text: &'static str,
    pub tasks: &'static [&'static str],
}

/// Os modelos de nota pensados para o PoE, na ordem do app em Electron.
pub const NOTE_TEMPLATES: [NoteTemplate; 5] = [
    NoteTemplate {
        id: "league",
        icon: "target",
        title: "tools.tpl.league",
        text: "",
        tasks: &["tools.tpl.league.1", "tools.tpl.league.2", "tools.tpl.league.3", "tools.tpl.league.4"],
    },
    NoteTemplate {
        id: "build",
        icon: "shield",
        title: "tools.tpl.build",
        text: "",
        tasks: &["tools.tpl.build.1", "tools.tpl.build.2", "tools.tpl.build.3"],
    },
    NoteTemplate { id: "farm", icon: "map", title: "tools.tpl.farm", text: "tools.tpl.farm.text", tasks: &[] },
    NoteTemplate {
        id: "craft",
        icon: "hammer",
        title: "tools.tpl.craft",
        text: "",
        tasks: &["tools.tpl.craft.1", "tools.tpl.craft.2", "tools.tpl.craft.3"],
    },
    NoteTemplate { id: "blank", icon: "edit", title: "", text: "", tasks: &[] },
];

// ───────────────────────────── o estado inteiro ─────────────────────────────

/// Alarmes, cronômetro e notas. É o `Persisted` do app em Electron, com os mesmos nomes de campo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Tools {
    pub alarms: Vec<Alarm>,
    pub notes: Vec<Note>,
    pub sound: bool,
    pub volume: f64,
    /// Mostrar o widget dos alarmes por cima do jogo.
    pub overlay: bool,
    pub presets: Vec<AlarmPreset>,
    pub sw: Stopwatch,
    /// O jogador fechou o widget no X: volta no próximo alarme criado ou quando um tocar. Não vai para o arquivo.
    #[serde(skip)]
    pub overlay_closed: bool,
}

impl Default for Tools {
    fn default() -> Self {
        Self {
            alarms: Vec::new(),
            notes: Vec::new(),
            sound: true,
            volume: 0.6,
            overlay: true,
            presets: default_presets(),
            sw: Stopwatch::default(),
            overlay_closed: false,
        }
    }
}

impl Tools {
    /// Lê o que estava guardado. O que não se entende cai no padrão, campo por campo, e uma nota ou um alarme
    /// ilegível não leva os outros junto.
    pub fn from_value(value: &serde_json::Value) -> Self {
        let mut tools = Self::default();
        let Some(object) = value.as_object() else { return tools };
        let list = |key: &str| object.get(key).and_then(serde_json::Value::as_array).cloned().unwrap_or_default();
        tools.alarms = list("alarms").into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        tools.notes = list("notes").into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        if object.contains_key("presets") {
            tools.presets = list("presets").into_iter().filter_map(|v| serde_json::from_value(v).ok()).collect();
        }
        if let Some(sound) = object.get("sound").and_then(serde_json::Value::as_bool) {
            tools.sound = sound;
        }
        if let Some(volume) = object.get("volume").and_then(serde_json::Value::as_f64).filter(|v| v.is_finite()) {
            tools.volume = volume.clamp(0.0, 1.0);
        }
        if let Some(overlay) = object.get("overlay").and_then(serde_json::Value::as_bool) {
            tools.overlay = overlay;
        }
        if let Some(sw) = object.get("sw").and_then(|v| serde_json::from_value::<Stopwatch>(v.clone()).ok()) {
            tools.sw = sw;
        }
        tools
    }

    // ── alarmes ──

    /// Começa uma contagem. Menos de um segundo não é alarme.
    pub fn add_alarm(&mut self, total_ms: f64, label: &str, now: f64, id: String) -> bool {
        if total_ms.is_nan() || total_ms < 1000.0 {
            return false;
        }
        self.alarms.push(Alarm {
            id,
            label: label.trim().to_owned(),
            total: total_ms,
            ends_at: Some(now + total_ms),
            left: total_ms,
            state: AlarmState::Running,
        });
        self.overlay_closed = false;
        true
    }

    /// Quanto falta (ms).
    pub fn left_of(alarm: &Alarm, now: f64) -> f64 {
        match (alarm.state, alarm.ends_at) {
            (AlarmState::Running, Some(ends)) => (ends - now).max(0.0),
            _ => alarm.left,
        }
    }

    /// Quanto já correu, de 0 a 100.
    pub fn pct_of(alarm: &Alarm, now: f64) -> f64 {
        if alarm.state == AlarmState::Ringing {
            return 100.0;
        }
        if alarm.total > 0.0 {
            (100.0 - (Self::left_of(alarm, now) / alarm.total) * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        }
    }

    fn alarm_mut(&mut self, id: &str) -> Option<&mut Alarm> {
        self.alarms.iter_mut().find(|alarm| alarm.id == id)
    }

    pub fn pause_alarm(&mut self, id: &str, now: f64) {
        if let Some(alarm) = self.alarm_mut(id) {
            if let (AlarmState::Running, Some(ends)) = (alarm.state, alarm.ends_at) {
                alarm.state = AlarmState::Paused;
                alarm.left = (ends - now).max(0.0);
                alarm.ends_at = None;
            }
        }
    }

    pub fn resume_alarm(&mut self, id: &str, now: f64) {
        if let Some(alarm) = self.alarm_mut(id) {
            if alarm.state == AlarmState::Paused {
                alarm.state = AlarmState::Running;
                alarm.ends_at = Some(now + alarm.left);
            }
        }
    }

    /// Começa de novo com a duração inteira.
    pub fn restart_alarm(&mut self, id: &str, now: f64) {
        if let Some(alarm) = self.alarm_mut(id) {
            alarm.state = AlarmState::Running;
            alarm.ends_at = Some(now + alarm.total);
            alarm.left = alarm.total;
        }
    }

    pub fn remove_alarm(&mut self, id: &str) {
        self.alarms.retain(|alarm| alarm.id != id);
    }

    /// Silencia (e tira da lista) os alarmes que tocaram.
    pub fn dismiss_ringing(&mut self) {
        self.alarms.retain(|alarm| alarm.state != AlarmState::Ringing);
    }

    pub fn ringing(&self) -> bool {
        self.alarms.iter().any(|alarm| alarm.state == AlarmState::Ringing)
    }

    /// Há algo contando (o relógio da tela precisa andar).
    pub fn busy(&self) -> bool {
        self.alarms.iter().any(|alarm| alarm.state == AlarmState::Running) || self.sw.since.is_some()
    }

    /// Uma volta do relógio: os alarmes vencidos passam a tocar. `true` = algum começou a tocar agora (e o
    /// widget fechado no X volta). Vale também para os que venceram com o app fechado.
    pub fn tick(&mut self, now: f64) -> bool {
        let mut rang = false;
        for alarm in &mut self.alarms {
            if let (AlarmState::Running, Some(ends)) = (alarm.state, alarm.ends_at) {
                if ends <= now {
                    alarm.state = AlarmState::Ringing;
                    alarm.ends_at = None;
                    alarm.left = 0.0;
                    rang = true;
                }
            }
        }
        if rang {
            self.overlay_closed = false;
        }
        rang
    }

    /// O nome de um alarme: o dado pelo jogador ou a duração.
    pub fn label_of(alarm: &Alarm) -> String {
        if alarm.label.is_empty() {
            clock(alarm.total, false)
        } else {
            alarm.label.clone()
        }
    }

    /// O que o rodapé do HUD mostra: até três alarmes.
    pub fn hud_alarms(&self, now: f64) -> Vec<HudAlarm> {
        self.alarms
            .iter()
            .take(HUD_ALARMS)
            .map(|alarm| HudAlarm {
                label: alarm.label.clone(),
                time: if alarm.state == AlarmState::Ringing {
                    String::new()
                } else {
                    clock(Self::left_of(alarm, now), false)
                },
                ringing: alarm.state == AlarmState::Ringing,
                paused: alarm.state == AlarmState::Paused,
            })
            .collect()
    }

    // ── alarmes salvos ──

    /// Guarda um alarme salvo (novo, sem `id`, ou trocando um que existe). Sem nome, o nome é a duração.
    pub fn save_preset(&mut self, id: Option<&str>, label: &str, secs: f64, icon: &str, new_id: String) -> bool {
        if secs.is_nan() || secs < 1.0 {
            return false;
        }
        let label = match label.trim() {
            "" => clock(secs * 1000.0, false),
            name => name.to_owned(),
        };
        match id.and_then(|id| self.presets.iter_mut().find(|preset| preset.id == id)) {
            Some(preset) => {
                preset.label = label;
                preset.secs = secs;
                preset.icon = icon.to_owned();
            }
            None => self.presets.push(AlarmPreset { id: new_id, label, secs, icon: icon.to_owned() }),
        }
        true
    }

    pub fn remove_preset(&mut self, id: &str) {
        self.presets.retain(|preset| preset.id != id);
    }

    /// O nome do alarme pronto no idioma da interface, se o jogador não o renomeou.
    pub fn preset_label(preset: &AlarmPreset, lang: UiLang) -> String {
        let pt = alarm_preset_name(&preset.id, UiLang::PtBr);
        let en = alarm_preset_name(&preset.id, UiLang::En);
        match (pt, en) {
            (Some(pt), Some(en)) if preset.label == pt || preset.label == en => {
                alarm_preset_name(&preset.id, lang).unwrap_or(pt).to_owned()
            }
            _ => preset.label.clone(),
        }
    }

    pub fn start_preset(&mut self, id: &str, lang: UiLang, now: f64, new_id: String) -> bool {
        let Some(preset) = self.presets.iter().find(|preset| preset.id == id) else { return false };
        let label = Self::preset_label(preset, lang);
        self.add_alarm(preset.secs * 1000.0, &label, now, new_id)
    }

    // ── cronômetro ──

    pub fn sw_toggle(&mut self, now: f64) {
        self.sw = match self.sw.since {
            None => Stopwatch { acc: self.sw.acc, since: Some(now) },
            Some(since) => Stopwatch { acc: self.sw.acc + (now - since).max(0.0), since: None },
        };
    }

    pub fn sw_reset(&mut self) {
        self.sw = Stopwatch::default();
    }

    pub fn sw_elapsed(&self, now: f64) -> f64 {
        self.sw.acc + self.sw.since.map_or(0.0, |since| (now - since).max(0.0))
    }

    // ── notas ──

    /// Uma nota nova, no topo da lista. Devolve o id.
    pub fn add_note(&mut self, icon: &str, title: &str, text: &str, tasks: &[String], now: f64, ids: &mut impl FnMut() -> String) -> String {
        let id = ids();
        let tasks = tasks.iter().map(|task| NoteTask { id: ids(), text: task.clone(), done: false }).collect();
        self.notes.insert(
            0,
            Note {
                id: id.clone(),
                title: title.to_owned(),
                text: text.to_owned(),
                updated: now,
                pinned: false,
                icon: Some(icon.to_owned()),
                tasks,
            },
        );
        id
    }

    fn note_mut(&mut self, id: &str) -> Option<&mut Note> {
        self.notes.iter_mut().find(|note| note.id == id)
    }

    pub fn set_note_title(&mut self, id: &str, title: &str, now: f64) {
        if let Some(note) = self.note_mut(id) {
            note.title = title.chars().take(60).collect();
            note.updated = now;
        }
    }

    pub fn set_note_text(&mut self, id: &str, text: &str, now: f64) {
        if let Some(note) = self.note_mut(id) {
            note.text = text.to_owned();
            note.updated = now;
        }
    }

    pub fn set_note_icon(&mut self, id: &str, icon: &str, now: f64) {
        if let Some(note) = self.note_mut(id) {
            note.icon = Some(icon.to_owned());
            note.updated = now;
        }
    }

    /// Um objetivo novo no fim da lista. Texto vazio não vira objetivo.
    pub fn add_task(&mut self, note: &str, text: &str, now: f64, id: String) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        let Some(note) = self.note_mut(note) else { return false };
        note.tasks.push(NoteTask { id, text: text.chars().take(120).collect(), done: false });
        note.updated = now;
        true
    }

    pub fn toggle_task(&mut self, note: &str, task: &str, now: f64) {
        if let Some(note) = self.note_mut(note) {
            if let Some(task) = note.tasks.iter_mut().find(|t| t.id == task) {
                task.done = !task.done;
                note.updated = now;
            }
        }
    }

    pub fn remove_task(&mut self, note: &str, task: &str, now: f64) {
        if let Some(note) = self.note_mut(note) {
            note.tasks.retain(|t| t.id != task);
            note.updated = now;
        }
    }

    pub fn toggle_pin(&mut self, id: &str) {
        if let Some(note) = self.note_mut(id) {
            note.pinned = !note.pinned;
        }
    }

    pub fn unpin_all(&mut self) {
        for note in &mut self.notes {
            note.pinned = false;
        }
    }

    pub fn remove_note(&mut self, id: &str) {
        self.notes.retain(|note| note.id != id);
    }

    /// As notas que batem com a busca (no título ou no texto, sem diferença de maiúscula).
    pub fn search_notes<'a>(&'a self, query: &str) -> impl Iterator<Item = &'a Note> + 'a {
        let query = query.trim().to_lowercase();
        self.notes.iter().filter(move |note| {
            query.is_empty()
                || note.title_of().to_lowercase().contains(&query)
                || note.text.to_lowercase().contains(&query)
        })
    }

    // ── os widgets por cima do jogo ──

    /// O retrato que os widgets mostram. Porte do `snapshot` do `widget-sync.service.ts`.
    pub fn widgets(&self, now: f64) -> WidgetSnapshot {
        WidgetSnapshot {
            alarm_overlay: self.overlay && !self.overlay_closed,
            alarms: self
                .alarms
                .iter()
                .map(|alarm| WidgetAlarm {
                    id: alarm.id.clone(),
                    label: Self::label_of(alarm),
                    time: if alarm.state == AlarmState::Ringing {
                        String::new()
                    } else {
                        clock(Self::left_of(alarm, now), false)
                    },
                    state: alarm.state,
                    pct: Self::pct_of(alarm, now).round() as u32,
                })
                .collect(),
            notes: self
                .notes
                .iter()
                .filter(|note| note.pinned)
                .map(|note| WidgetNote {
                    id: note.id.clone(),
                    title: note.title_of(),
                    // Sem título o texto já virou o título: não sai duas vezes.
                    text: if note.title.trim().is_empty() { String::new() } else { note.text.clone() },
                    icon: note.icon_of().to_owned(),
                    tasks: note.tasks.clone(),
                })
                .collect(),
        }
    }

    /// Um botão de um widget. Devolve `true` se mudou alguma coisa.
    pub fn command(&mut self, command: &WidgetCommand, now: f64) -> bool {
        let before = self.clone();
        match command {
            WidgetCommand::AlarmPause(id) => self.pause_alarm(id, now),
            WidgetCommand::AlarmResume(id) => self.resume_alarm(id, now),
            WidgetCommand::AlarmRestart(id) => self.restart_alarm(id, now),
            WidgetCommand::AlarmRemove(id) => self.remove_alarm(id),
            WidgetCommand::AlarmSilence => self.dismiss_ringing(),
            WidgetCommand::AlarmClose => self.overlay_closed = true,
            WidgetCommand::NoteClose => self.unpin_all(),
            WidgetCommand::NoteUnpin(id) => self.toggle_pin(id),
            WidgetCommand::NoteTask { note, task } => self.toggle_task(note, task, now),
            // O card da "Minha build" não é das ferramentas: quem o atende é a janela principal.
            WidgetCommand::Build(_) => {}
        }
        *self != before
    }
}

// ───────────────────────────── o aviso sonoro ─────────────────────────────

/// Quando o aviso toca: ao começar a tocar e de novo a cada [`RING_EVERY`], por até [`RING_MS`], enquanto
/// houver alarme tocando. Porte do `startRinging` do app em Electron.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Ringer {
    /// Quando começou e quando foi o último aviso.
    since: Option<(f64, f64)>,
}

impl Ringer {
    /// Uma volta do relógio. `true` = toque agora.
    pub fn due(&mut self, rang_now: bool, ringing: bool, now: f64) -> bool {
        if !ringing {
            self.since = None;
            return false;
        }
        match self.since {
            None => {
                // Começou agora, ou o app abriu com alarme vencido: o primeiro aviso.
                self.since = Some((now, now));
                true
            }
            Some((began, last)) => {
                if rang_now && now - began > RING_MS {
                    // Outro alarme venceu depois de o primeiro parar de avisar: avisa de novo.
                    self.since = Some((now, now));
                    return true;
                }
                if now - began > RING_MS || now - last < RING_EVERY {
                    return false;
                }
                self.since = Some((began, now));
                true
            }
        }
    }
}

/// O aviso em WAV (mono, 16 bits, 22 050 Hz): três toques curtos subindo (mi, sol e si da quinta oitava),
/// como o do app em Electron, que era feito pelo navegador. `volume` de 0 a 1.
pub fn chime_wav(volume: f64) -> Vec<u8> {
    const RATE: u32 = 22_050;
    const NOTES: [f64; 3] = [659.25, 783.99, 987.77];
    let volume = if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.6 };
    let peak = 0.35 * volume;
    let start = 0.02;
    let length = start + 2.0 * 0.18 + 0.35;
    let count = (length * f64::from(RATE)).ceil() as usize;
    let mut samples = vec![0.0_f64; count];
    for (i, freq) in NOTES.iter().enumerate() {
        let t0 = start + i as f64 * 0.18;
        for (n, sample) in samples.iter_mut().enumerate() {
            let t = n as f64 / f64::from(RATE);
            let local = t - t0;
            if !(0.0..0.35).contains(&local) {
                continue;
            }
            // Sobe em 20 ms e cai exponencialmente até quase nada em 320 ms.
            let gain = if local < 0.02 {
                peak * local / 0.02
            } else {
                let fall = ((local - 0.02) / 0.30).min(1.0);
                peak * (0.0001_f64 / peak.max(0.0001)).powf(fall)
            };
            *sample += gain * (2.0 * std::f64::consts::PI * freq * local).sin();
        }
    }
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|s| ((s.clamp(-1.0, 1.0) * f64::from(i16::MAX)) as i16).to_le_bytes())
        .collect();
    let mut wav = Vec::with_capacity(44 + data.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16_u32.to_le_bytes());
    wav.extend_from_slice(&1_u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1_u16.to_le_bytes()); // mono
    wav.extend_from_slice(&RATE.to_le_bytes());
    wav.extend_from_slice(&(RATE * 2).to_le_bytes());
    wav.extend_from_slice(&2_u16.to_le_bytes());
    wav.extend_from_slice(&16_u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&(data.len() as u32).to_le_bytes());
    wav.extend_from_slice(&data);
    wav
}

// ───────────────────────────── os widgets ─────────────────────────────

/// Qual widget.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WidgetKind {
    Alarm,
    Note,
    /// O card da "Minha build" (Alt+B).
    Build,
    /// O aviso de etapa nova da "Minha build". Não se arrasta: o lugar dele nunca é gravado.
    Notice,
}

impl WidgetKind {
    /// O nome no `widgets.json` do app em Electron.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Alarm => "alarm",
            Self::Note => "note",
            // Chaves só deste app: o app em Electron não tem estes widgets.
            Self::Build => "build",
            Self::Notice => "notice",
        }
    }
}

/// Um alarme no widget.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetAlarm {
    pub id: String,
    pub label: String,
    /// O tempo que falta, pronto. Vazio enquanto toca.
    pub time: String,
    pub state: AlarmState,
    /// Quanto já correu, de 0 a 100.
    pub pct: u32,
}

/// Uma nota fixada no widget.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetNote {
    pub id: String,
    pub title: String,
    pub text: String,
    pub icon: String,
    pub tasks: Vec<NoteTask>,
}

/// O que os dois widgets mostram.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetSnapshot {
    /// O jogador quer o widget dos alarmes (e não o fechou no X).
    pub alarm_overlay: bool,
    pub alarms: Vec<WidgetAlarm>,
    pub notes: Vec<WidgetNote>,
}

impl WidgetSnapshot {
    /// Quais widgets aparecem. Porte do `evalWidgets` do `main.cjs`: só com o jogo (ou o Guia) em primeiro
    /// plano, e o alarme tocando aparece sempre.
    pub fn wanted(&self, in_game: bool) -> (bool, bool) {
        let ringing = self.alarms.iter().any(|alarm| alarm.state == AlarmState::Ringing);
        let alarm = self.alarm_overlay && !self.alarms.is_empty() && (in_game || ringing);
        let note = !self.notes.is_empty() && in_game;
        (alarm, note)
    }
}

/// O que o jogador pede por um widget. Quem age é a janela principal, como hoje.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WidgetCommand {
    AlarmPause(String),
    AlarmResume(String),
    AlarmRestart(String),
    AlarmRemove(String),
    /// Silencia e tira os que tocaram.
    AlarmSilence,
    /// Fecha o widget dos alarmes até o próximo alarme.
    AlarmClose,
    /// Solta todas as notas do jogo.
    NoteClose,
    NoteUnpin(String),
    NoteTask { note: String, task: String },
    /// Um clique no card ou no aviso da "Minha build".
    Build(crate::follow::card::CardCommand),
}

// ───────────────────────────── trocas ─────────────────────────────

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TradeKind {
    Buy,
    #[default]
    Sell,
}

/// Uma troca anotada pelo jogador.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trade {
    pub id: String,
    pub at: f64,
    pub kind: TradeKind,
    pub what: String,
    pub qty: f64,
    pub currency: String,
}

/// As moedas do diário, com o nome inteiro no jogo (em inglês; quem mostra traduz pelo idioma do jogo).
pub const CURRENCIES: [(&str, &str); 4] = [
    ("Divine", "Divine Orb"),
    ("Exalted", "Exalted Orb"),
    ("Chaos", "Chaos Orb"),
    ("Mirror", "Mirror of Kalandra"),
];

/// O nome inteiro de uma moeda do diário.
pub fn currency_name(short: &str) -> &str {
    CURRENCIES.iter().find(|(id, _)| *id == short).map_or(short, |(_, full)| full)
}

/// A razão de uma oferta: quanto recebo por 1 que dou, e quanto dou por 1 que recebo.
pub fn ratio(give: f64, get: f64) -> Option<(f64, f64)> {
    (give > 0.0 && get > 0.0).then(|| (get / give, give / get))
}

/// Quanto a oferta é melhor (+) ou pior (−) que a referência, em %, por unidade recebida, com uma casa.
pub fn ratio_diff(give: f64, get: f64, market_give: f64, market_get: f64) -> Option<f64> {
    let (mine, _) = ratio(give, get)?;
    let (market, _) = ratio(market_give, market_get)?;
    Some(((mine - market) / market * 1000.0).round() / 10.0)
}

/// Um número com duas casas, como o `toFixed(2)`.
pub fn fixed2(value: f64) -> String {
    format!("{value:.2}")
}

/// O saldo por moeda: vendas somam, compras subtraem. Na ordem em que a moeda apareceu, com duas casas.
pub fn balance(trades: &[Trade]) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = Vec::new();
    for trade in trades {
        let signed = if trade.kind == TradeKind::Sell { trade.qty } else { -trade.qty };
        match out.iter_mut().find(|(currency, _)| *currency == trade.currency) {
            Some((_, total)) => *total += signed,
            None => out.push((trade.currency.clone(), signed)),
        }
    }
    for (_, total) in &mut out {
        *total = (*total * 100.0).round() / 100.0;
    }
    out
}

/// Quanto entrou e quanto saiu de uma moeda no diário: as vendas trazem, as compras levam.
#[derive(Debug, Clone, PartialEq)]
pub struct Flow {
    pub currency: String,
    pub came_in: f64,
    pub went_out: f64,
}

impl Flow {
    /// O saldo: o que entrou menos o que saiu, com duas casas (o mesmo número do [`balance`]).
    pub fn net(&self) -> f64 {
        ((self.came_in - self.went_out) * 100.0).round() / 100.0
    }
}

/// O que entrou e saiu de cada moeda, na ordem em que ela apareceu (a mesma do [`balance`]): os cartões de saldo das
/// Trocas, desde 11/12/2026.
pub fn flows(trades: &[Trade]) -> Vec<Flow> {
    let mut out: Vec<Flow> = Vec::new();
    for trade in trades {
        let index = match out.iter().position(|flow| flow.currency == trade.currency) {
            Some(index) => index,
            None => {
                out.push(Flow { currency: trade.currency.clone(), came_in: 0.0, went_out: 0.0 });
                out.len() - 1
            }
        };
        let flow = &mut out[index];
        match trade.kind {
            TradeKind::Sell => flow.came_in += trade.qty,
            TradeKind::Buy => flow.went_out += trade.qty,
        }
    }
    out
}

/// Um número já escrito, na escrita do idioma da interface: vírgula em português (`2,5`), ponto em inglês (`2.5`).
pub fn in_lang(text: String, lang: UiLang) -> String {
    match lang {
        UiLang::PtBr => text.replace('.', ","),
        UiLang::En => text,
    }
}

/// Um número do diário sem zeros sobrando (`1`, `2.5`, `0.25`), como o JavaScript mostra.
pub fn plain(value: f64) -> String {
    let rounded = (value * 100.0).round() / 100.0;
    let text = format!("{rounded:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".to_owned() } else { text.to_owned() }
}

/// Lê o diário guardado: uma troca ilegível não leva as outras junto.
pub fn trades_from_value(value: &serde_json::Value) -> Vec<Trade> {
    value
        .as_array()
        .map(|list| list.iter().filter_map(|v| serde_json::from_value(v.clone()).ok()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod testes {
    use super::*;

    const T0: f64 = 1_764_547_200_000.0;

    fn ids() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            uid(n)
        }
    }

    #[test]
    fn o_relogio_escreve_como_o_app_atual() {
        assert_eq!(clock(0.0, false), "00:00");
        assert_eq!(clock(1.0, false), "00:01", "a contagem só mostra zero no fim");
        assert_eq!(clock(1.0, true), "00:00", "o cronômetro arredonda para baixo");
        assert_eq!(clock(65_000.0, false), "01:05");
        assert_eq!(clock(3_600_000.0, false), "1:00:00");
        assert_eq!(clock(-5.0, false), "00:00");
        assert_eq!(clock(f64::NAN, false), "00:00");
        assert_eq!(short(45.0), "45 s");
        assert_eq!(short(300.0), "5 min");
        assert_eq!(short(3600.0), "1 h");
        assert_eq!(short(5400.0), "1 h 30");
    }

    #[test]
    fn os_ids_nao_se_repetem() {
        let mut vistos = std::collections::HashSet::new();
        for n in 0..10_000 {
            let id = uid(n);
            assert_eq!(id.len(), 8);
            assert!(vistos.insert(id), "repetiu em {n}");
        }
    }

    #[test]
    fn o_alarme_conta_pausa_retoma_e_toca() {
        let mut tools = Tools::default();
        assert!(!tools.add_alarm(999.0, "curto", T0, "x".into()), "menos de 1 s não é alarme");
        assert!(tools.add_alarm(60_000.0, "  chá  ", T0, "a".into()));
        assert_eq!(tools.alarms[0].label, "chá");
        assert_eq!(Tools::left_of(&tools.alarms[0], T0 + 10_000.0), 50_000.0);
        tools.pause_alarm("a", T0 + 10_000.0);
        assert_eq!(tools.alarms[0].state, AlarmState::Paused);
        assert_eq!(Tools::left_of(&tools.alarms[0], T0 + 40_000.0), 50_000.0, "pausado não anda");
        tools.resume_alarm("a", T0 + 40_000.0);
        assert!(!tools.tick(T0 + 89_999.0));
        assert!(tools.tick(T0 + 90_000.0), "50 s depois de retomar, toca");
        assert!(tools.ringing());
        assert!(!tools.tick(T0 + 91_000.0), "já estava tocando: não conta de novo");
        assert_eq!(Tools::pct_of(&tools.alarms[0], T0), 100.0);
        tools.restart_alarm("a", T0 + 100_000.0);
        assert_eq!(tools.alarms[0].state, AlarmState::Running);
        assert_eq!(Tools::left_of(&tools.alarms[0], T0 + 100_000.0), 60_000.0);
        tools.tick(T0 + 200_000.0);
        tools.dismiss_ringing();
        assert!(tools.alarms.is_empty());
    }

    #[test]
    fn o_alarme_que_venceu_com_o_app_fechado_toca_ao_abrir() {
        let mut tools = Tools::default();
        tools.add_alarm(5_000.0, "", T0, "a".into());
        let guardado = serde_json::to_value(&tools).unwrap();
        let mut aberto = Tools::from_value(&guardado);
        assert!(aberto.tick(T0 + 3_600_000.0));
        assert_eq!(Tools::label_of(&aberto.alarms[0]), "00:05", "sem nome, o nome é a duração");
    }

    #[test]
    fn fechar_o_widget_dura_ate_o_proximo_alarme() {
        let mut tools = Tools::default();
        tools.add_alarm(5_000.0, "a", T0, "a".into());
        assert!(tools.command(&WidgetCommand::AlarmClose, T0));
        assert!(!tools.widgets(T0).alarm_overlay);
        tools.tick(T0 + 5_000.0);
        assert!(tools.widgets(T0).alarm_overlay, "tocou: volta");
        tools.command(&WidgetCommand::AlarmClose, T0);
        tools.add_alarm(5_000.0, "b", T0, "b".into());
        assert!(tools.widgets(T0).alarm_overlay, "alarme novo: volta");
        tools.overlay = false;
        assert!(!tools.widgets(T0).alarm_overlay, "o ajuste desligado vale mais");
    }

    #[test]
    fn o_hud_mostra_ate_tres_alarmes() {
        let mut tools = Tools::default();
        for (n, label) in ["um", "dois", "três", "quatro"].iter().enumerate() {
            tools.add_alarm(60_000.0, label, T0, uid(n as u64));
        }
        let id = tools.alarms[1].id.clone();
        tools.pause_alarm(&id, T0 + 1_000.0);
        let hud = tools.hud_alarms(T0 + 1_000.0);
        assert_eq!(hud.len(), 3);
        assert_eq!((hud[0].label.as_str(), hud[0].time.as_str()), ("um", "00:59"));
        assert!(hud[1].paused && !hud[1].ringing);
        tools.tick(T0 + 61_000.0);
        let hud = tools.hud_alarms(T0 + 61_000.0);
        assert!(hud[0].ringing && hud[0].time.is_empty(), "tocando, o HUD escreve \"acabou\"");
    }

    #[test]
    fn o_aviso_repete_a_cada_dois_segundos_por_doze() {
        let mut ringer = Ringer::default();
        assert!(!ringer.due(false, false, T0));
        let mut toques = Vec::new();
        for passo in 0..80 {
            let agora = T0 + f64::from(passo) * 250.0;
            if ringer.due(passo == 0, true, agora) {
                toques.push(passo * 250);
            }
        }
        assert_eq!(toques, vec![0, 2000, 4000, 6000, 8000, 10000, 12000]);
        assert!(!ringer.due(false, false, T0 + 30_000.0), "dispensado, para");
        assert!(ringer.due(true, true, T0 + 31_000.0), "e o próximo toca de novo");
    }

    #[test]
    fn os_alarmes_salvos_traduzem_so_o_nome_pronto() {
        let mut tools = Tools::default();
        let pronto = tools.presets[0].clone();
        assert_eq!(Tools::preset_label(&pronto, UiLang::En), "Quick break");
        assert_eq!(Tools::preset_label(&pronto, UiLang::PtBr), "Pausa rápida");
        tools.save_preset(Some("p1"), "Meu chá", 120.0, "gem", "nunca".into());
        assert_eq!(Tools::preset_label(&tools.presets[0], UiLang::En), "Meu chá", "renomeado fica");
        assert!(tools.save_preset(None, "  ", 90.0, "timer", "novo".into()));
        assert_eq!(tools.presets.last().unwrap().label, "01:30");
        assert!(!tools.save_preset(None, "zero", 0.0, "timer", "z".into()));
        assert!(tools.start_preset("p2", UiLang::En, T0, "al".into()));
        assert_eq!(tools.alarms[0].label, "Check trade");
        assert_eq!(tools.alarms[0].total, 900_000.0);
        tools.remove_preset("p2");
        assert!(!tools.start_preset("p2", UiLang::En, T0, "al2".into()));
    }

    #[test]
    fn o_cronometro_acumula_entre_pausas() {
        let mut tools = Tools::default();
        tools.sw_toggle(T0);
        assert_eq!(tools.sw_elapsed(T0 + 1_500.0), 1_500.0);
        tools.sw_toggle(T0 + 2_000.0);
        assert_eq!(tools.sw_elapsed(T0 + 9_000.0), 2_000.0, "parado não anda");
        tools.sw_toggle(T0 + 10_000.0);
        assert_eq!(clock(tools.sw_elapsed(T0 + 13_999.0), true), "00:05");
        assert!(tools.busy());
        tools.sw_reset();
        assert_eq!(tools.sw_elapsed(T0 + 20_000.0), 0.0);
        assert!(!tools.busy());
    }

    #[test]
    fn as_notas_tem_objetivos_progresso_e_busca() {
        let mut tools = Tools::default();
        let mut novo = ids();
        let tarefas = vec!["Comprar a base".to_owned(), "Primeiro passo".to_owned()];
        let id = tools.add_note("hammer", "Etapas", "", &tarefas, T0, &mut novo);
        let outra = tools.add_note("edit", "", "Linha um\nlinha dois", &[], T0, &mut novo);
        assert_eq!(tools.notes[0].id, outra, "a nova vai para o topo");
        assert_eq!(tools.notes[0].title_of(), "Linha um");
        let tarefa = tools.notes[1].tasks[0].id.clone();
        tools.toggle_task(&id, &tarefa, T0 + 1.0);
        assert_eq!((tools.notes[1].done(), tools.notes[1].pct()), (1, 50));
        assert!(!tools.add_task(&id, "   ", T0, "t".into()));
        assert!(tools.add_task(&id, " Segundo passo ", T0, "t".into()));
        assert_eq!(tools.notes[1].tasks.last().unwrap().text, "Segundo passo");
        assert_eq!(tools.notes[1].pct(), 33);
        tools.remove_task(&id, &tarefa, T0);
        assert_eq!(tools.notes[1].pct(), 0);
        assert_eq!(tools.search_notes("ETAPA").count(), 1);
        assert_eq!(tools.search_notes("dois").count(), 1, "acha no texto");
        assert_eq!(tools.search_notes("").count(), 2);
        tools.set_note_title(&id, &"x".repeat(80), T0);
        assert_eq!(tools.notes[1].title.chars().count(), 60);
        tools.remove_note(&outra);
        assert_eq!(tools.notes.len(), 1);
    }

    #[test]
    fn o_retrato_dos_widgets_e_os_botoes_deles() {
        let mut tools = Tools::default();
        let mut novo = ids();
        let nota = tools.add_note("map", "Farm", "Breach", &["Juntar".to_owned()], T0, &mut novo);
        tools.add_note("edit", "", "Sem título", &[], T0, &mut novo);
        assert!(tools.widgets(T0).notes.is_empty(), "só as fixadas aparecem");
        tools.toggle_pin(&nota);
        let sem_titulo = tools.notes[0].id.clone();
        tools.toggle_pin(&sem_titulo);
        let retrato = tools.widgets(T0);
        assert_eq!(retrato.notes.len(), 2);
        assert_eq!((retrato.notes[0].title.as_str(), retrato.notes[0].text.as_str()), ("Sem título", ""));
        assert_eq!(retrato.notes[1].text, "Breach");
        let tarefa = tools.notes[1].tasks[0].id.clone();
        assert!(tools.command(&WidgetCommand::NoteTask { note: nota.clone(), task: tarefa }, T0));
        assert!(tools.notes[1].tasks[0].done);
        assert!(tools.command(&WidgetCommand::NoteUnpin(nota.clone()), T0));
        assert_eq!(tools.widgets(T0).notes.len(), 1);
        assert!(tools.command(&WidgetCommand::NoteClose, T0));
        assert!(tools.widgets(T0).notes.is_empty());
        assert!(!tools.command(&WidgetCommand::NoteClose, T0), "nada a soltar: nada muda");

        tools.add_alarm(10_000.0, "a", T0, "a".into());
        assert!(tools.command(&WidgetCommand::AlarmPause("a".into()), T0 + 4_000.0));
        let alarme = &tools.widgets(T0 + 9_000.0).alarms[0];
        assert_eq!((alarme.time.as_str(), alarme.pct, alarme.state), ("00:06", 40, AlarmState::Paused));
        tools.command(&WidgetCommand::AlarmResume("a".into()), T0 + 9_000.0);
        tools.tick(T0 + 15_000.0);
        let alarme = &tools.widgets(T0 + 15_000.0).alarms[0];
        assert_eq!((alarme.time.as_str(), alarme.pct), ("", 100));
        tools.command(&WidgetCommand::AlarmSilence, T0);
        assert!(tools.alarms.is_empty());
    }

    #[test]
    fn os_widgets_aparecem_como_no_app_atual() {
        let mut retrato = WidgetSnapshot { alarm_overlay: true, ..Default::default() };
        assert_eq!(retrato.wanted(true), (false, false), "sem nada, nada");
        retrato.alarms.push(WidgetAlarm::default());
        retrato.notes.push(WidgetNote::default());
        assert_eq!(retrato.wanted(true), (true, true));
        assert_eq!(retrato.wanted(false), (false, false), "fora do jogo, somem");
        retrato.alarms[0].state = AlarmState::Ringing;
        assert_eq!(retrato.wanted(false), (true, false), "tocando, o alarme aparece em qualquer lugar");
        retrato.alarm_overlay = false;
        assert_eq!(retrato.wanted(true), (false, true));
    }

    #[test]
    fn arquivo_estranho_cai_no_padrao_campo_por_campo() {
        for texto in ["null", "[]", "3", "{}", r#"{"alarms": 1, "notes": "x", "sound": "sim", "volume": "alto"}"#] {
            let valor: serde_json::Value = serde_json::from_str(texto).unwrap();
            assert_eq!(Tools::from_value(&valor), Tools::default(), "{texto}");
        }
        let valor = serde_json::json!({
            "alarms": [{"id": "a", "total": 1000, "state": "paused", "left": 500}, 7, {"state": "quebrado"}],
            "notes": [{"id": "n", "title": "t", "tasks": [{"id": "1", "text": "x", "done": true}]}],
            "sound": false, "volume": 4, "overlay": false, "presets": [], "sw": {"acc": 5}
        });
        let tools = Tools::from_value(&valor);
        assert_eq!(tools.alarms.len(), 1, "só o legível");
        assert_eq!(tools.alarms[0].left, 500.0);
        assert_eq!(tools.notes[0].done(), 1);
        assert!(!tools.sound && !tools.overlay);
        assert_eq!(tools.volume, 1.0);
        assert!(tools.presets.is_empty(), "o jogador apagou os prontos: continuam apagados");
        assert_eq!(tools.sw.acc, 5.0);
        // Ida e volta com o mesmo formato do app em Electron.
        let gravado = serde_json::to_value(&tools).unwrap();
        assert_eq!(gravado["alarms"][0]["endsAt"], serde_json::Value::Null);
        assert_eq!(Tools::from_value(&gravado), tools);
    }

    #[test]
    fn a_calculadora_de_razao_bate_com_o_app_atual() {
        assert_eq!(ratio(0.0, 5.0), None);
        let (por_um, inverso) = ratio(2.0, 5.0).unwrap();
        assert_eq!((fixed2(por_um), fixed2(inverso)), ("2.50".to_owned(), "0.40".to_owned()));
        // Recebo 2,5 por 1; a referência dá 2: 25% melhor.
        assert_eq!(ratio_diff(2.0, 5.0, 1.0, 2.0), Some(25.0));
        assert_eq!(ratio_diff(3.0, 5.0, 1.0, 2.0), Some(-16.7));
        assert_eq!(ratio_diff(2.0, 5.0, 0.0, 2.0), None);
    }

    #[test]
    fn o_saldo_soma_vendas_e_tira_compras_por_moeda() {
        let troca = |kind, qty, currency: &str| Trade { kind, qty, currency: currency.into(), ..Default::default() };
        let diario = [
            troca(TradeKind::Sell, 1.5, "Divine"),
            troca(TradeKind::Buy, 10.0, "Exalted"),
            troca(TradeKind::Buy, 0.25, "Divine"),
            troca(TradeKind::Sell, 0.1, "Exalted"),
            troca(TradeKind::Sell, 0.2, "Exalted"),
        ];
        let saldo = balance(&diario);
        assert_eq!(saldo, vec![("Divine".to_owned(), 1.25), ("Exalted".to_owned(), -9.7)]);
        assert_eq!(plain(1.25), "1.25");
        assert_eq!(plain(-9.7), "-9.7");
        assert_eq!(plain(3.0), "3");
        assert_eq!(currency_name("Mirror"), "Mirror of Kalandra");
        assert_eq!(currency_name("Outra"), "Outra");
        let lido = trades_from_value(&serde_json::json!([{"id": "a", "kind": "buy", "qty": 2, "currency": "Chaos"}, "x"]));
        assert_eq!(lido.len(), 1);
        assert_eq!(lido[0].kind, TradeKind::Buy);
    }

    /// Os cartões de saldo dizem quanto entrou e quanto saiu, e o saldo deles é o mesmo do [`balance`].
    #[test]
    fn o_que_entrou_e_saiu_de_cada_moeda_bate_com_o_saldo() {
        let troca = |kind, qty, currency: &str| Trade { kind, qty, currency: currency.into(), ..Default::default() };
        let diario = [
            troca(TradeKind::Sell, 120.0, "Divine"),
            troca(TradeKind::Buy, 85.5, "Divine"),
            troca(TradeKind::Buy, 300.0, "Exalted"),
            troca(TradeKind::Sell, 0.1, "Exalted"),
            troca(TradeKind::Sell, 0.2, "Exalted"),
        ];
        let fluxo = flows(&diario);
        assert_eq!(fluxo[0], Flow { currency: "Divine".into(), came_in: 120.0, went_out: 85.5 });
        assert_eq!(fluxo[1].went_out, 300.0);
        let saldo: Vec<(String, f64)> = fluxo.iter().map(|flow| (flow.currency.clone(), flow.net())).collect();
        assert_eq!(saldo, balance(&diario), "o mesmo saldo, na mesma ordem");
        assert!(flows(&[]).is_empty());
    }

    #[test]
    fn os_numeros_seguem_a_escrita_do_idioma() {
        assert_eq!(in_lang(plain(85.5), UiLang::PtBr), "85,5");
        assert_eq!(in_lang(plain(85.5), UiLang::En), "85.5");
        assert_eq!(in_lang(fixed2(3.4), UiLang::PtBr), "3,40");
        assert_eq!(in_lang(plain(120.0), UiLang::PtBr), "120", "inteiro não ganha vírgula");
    }

    #[test]
    fn o_aviso_e_um_wav_de_verdade_e_segue_o_volume() {
        let alto = chime_wav(1.0);
        let baixo = chime_wav(0.1);
        assert_eq!(&alto[0..4], b"RIFF");
        assert_eq!(&alto[8..16], b"WAVEfmt ");
        assert_eq!(alto.len(), baixo.len());
        let pico = |wav: &[u8]| {
            let (pares, _) = wav[44..].as_chunks::<2>();
            pares.iter().map(|b| i16::from_le_bytes(*b).unsigned_abs()).max().unwrap()
        };
        assert!(pico(&alto) > 8 * pico(&baixo), "{} × {}", pico(&alto), pico(&baixo));
        assert!(pico(&alto) < i16::MAX.unsigned_abs(), "sem estourar");
        assert!(pico(&chime_wav(0.0)) == 0);
        let segundos = (alto.len() - 44) as f64 / 2.0 / 22_050.0;
        assert!((0.7..0.8).contains(&segundos), "{segundos}");
    }
}
