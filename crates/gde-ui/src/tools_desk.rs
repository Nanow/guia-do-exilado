//! Os alarmes, o cronômetro, as notas e o diário de trocas da aba Ferramentas, no arquivo `ferramentas.json`,
//! e onde o jogador deixou cada widget, no `widgets.json`.
//!
//! O app em Electron guardava os dois primeiros dentro do navegador embutido (`gde.tools.v1` e
//! `gde.trades.v1` no `localStorage`), onde o porte não alcança: aqui eles ganham um arquivo próprio, com o
//! mesmo formato, ao lado do `config.json`. Só este app o lê. O `widgets.json` é **o mesmo** do app em Electron
//! (`{"alarm": {"x", "y"}, "note": {...}}`), lido e gravado pelos dois: chave desconhecida volta intacta.
//!
//! A janela principal é dona disto mesmo com a aba fechada: os alarmes tocam com o jogo em foco, o HUD
//! mostra os que estão correndo e os widgets mostram o resto.

use std::path::Path;

use serde_json::{json, Value};

use gde_core::config::AppConfig;
use gde_core::hud::HudAlarm;
use gde_core::overlay::{Point, Screen};
use gde_core::tools::{self, Ringer, Tools, Trade, WidgetCommand, WidgetKind};
use gde_platform::{DebugLog, JsonStore};

use crate::overlays::widget::WidgetsFrame;

/// Quem toca o aviso. Nos testes, ninguém: um alarme que vence num teste não pode sair nas caixas de som do jogador
/// (saía, e cada rodada deixava um `.wav` no `/tmp`).
#[cfg(not(test))]
const PLAY: fn(&[u8]) -> std::io::Result<()> = gde_platform::sound::play_wav;
#[cfg(test)]
const PLAY: fn(&[u8]) -> std::io::Result<()> = |_| Ok(());

pub struct Desk {
    pub tools: Tools,
    pub trades: Vec<Trade>,
    store: JsonStore,
    places: JsonStore,
    ringer: Ringer,
    /// Quantos ids este app já deu, para dois ids no mesmo milissegundo saírem diferentes.
    issued: u64,
    /// O último retrato mandado aos widgets: só o que muda atravessa.
    pub sent: Option<WidgetsFrame>,
    log: Option<DebugLog>,
    /// Quando veio a última tecla ainda não gravada no título ou no texto de uma nota (ms, o relógio do [`Desk::tick`]).
    typed: Option<f64>,
}

/// Quanto tempo depois da última tecla o texto de uma nota vai para o arquivo. Até 10/12/2026 cada tecla regravava o
/// `ferramentas.json` inteiro (lido e escrito de novo).
const TYPED_SAVE_MS: f64 = 500.0;

impl Desk {
    /// Abre com o que está guardado. Não grava nada no arquivo.
    ///
    /// Um arquivo que existe e não se lê (cortado, editado à mão) não se perde: antes de a primeira gravação
    /// passar por cima dele, ele é copiado para `ferramentas.json.ilegivel`, onde o jogador ainda o acha.
    pub fn open(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref();
        let store = JsonStore::new(dir, "ferramentas");
        let file = store.read().unwrap_or(Value::Null);
        if file.is_null() && store.path().exists() {
            let _ = std::fs::copy(store.path(), store.path().with_extension("json.ilegivel"));
        }
        Self {
            tools: Tools::from_value(&file["tools"]),
            trades: tools::trades_from_value(&file["trades"]),
            store,
            places: JsonStore::new(dir, "widgets"),
            ringer: Ringer::default(),
            issued: 0,
            sent: None,
            log: None,
            typed: None,
        }
    }

    /// Onde contar o que deu errado (o som que não tocou, o arquivo que não gravou).
    pub fn with_log(mut self, log: DebugLog) -> Self {
        self.log = Some(log);
        self
    }

    fn note(&self, line: &str) {
        if let Some(log) = &self.log {
            log.line(line);
        }
    }

    /// Um id novo, diferente de todos os que este app já deu.
    pub fn id(&mut self, now: f64) -> String {
        self.issued += 1;
        tools::uid((now.max(0.0) as u64).wrapping_mul(1_000).wrapping_add(self.issued))
    }

    /// Grava tudo. Por cima do que já estava: chave que este app não conhece volta intacta.
    pub fn save(&self) {
        let mut file = self.store.read().filter(Value::is_object).unwrap_or_else(|| json!({}));
        file["tools"] = json!(self.tools);
        file["trades"] = json!(self.trades);
        if let Err(err) = self.store.write(&file) {
            self.note(&format!("ferramentas: não deu para gravar ({err})"));
        }
    }

    /// Muda os alarmes ou as notas e grava.
    pub fn change<T>(&mut self, act: impl FnOnce(&mut Tools) -> T) -> T {
        let out = act(&mut self.tools);
        self.write();
        out
    }

    /// Muda o título ou o texto de uma nota enquanto o jogador digita: grava [`TYPED_SAVE_MS`] depois da última tecla
    /// (no [`Desk::tick`]) ou ao sair ([`Desk::flush`]), e não a cada tecla. Os widgets já mostram o texto novo.
    pub fn change_typing<T>(&mut self, now: f64, act: impl FnOnce(&mut Tools) -> T) -> T {
        let out = act(&mut self.tools);
        self.typed = Some(now);
        out
    }

    /// Grava a digitação que ainda não foi para o arquivo, se houver (o app vai sair).
    pub fn flush(&mut self) {
        if self.typed.is_some() {
            self.write();
        }
    }

    /// Muda o diário de trocas e grava.
    pub fn change_trades(&mut self, act: impl FnOnce(&mut Vec<Trade>)) {
        act(&mut self.trades);
        self.write();
    }

    /// Grava, levando junto a digitação que esperava.
    fn write(&mut self) {
        self.typed = None;
        self.save();
    }

    /// Uma volta do relógio (o pulso de 250 ms): alarme vencido passa a tocar, e o aviso sonoro repete. A digitação
    /// parada há [`TYPED_SAVE_MS`] vai para o arquivo.
    pub fn tick(&mut self, now: f64) {
        let rang = self.tools.tick(now);
        let typed = self.typed.is_some_and(|at| now - at >= TYPED_SAVE_MS || now < at);
        if rang || typed {
            self.write();
        }
        if self.ringer.due(rang, self.tools.ringing(), now) {
            self.chime();
        }
    }

    /// Toca o aviso uma vez, se o som estiver ligado (o botão "Testar" também usa).
    pub fn chime(&self) {
        if !self.tools.sound {
            return;
        }
        if let Err(err) = PLAY(&tools::chime_wav(self.tools.volume)) {
            self.note(&format!("alarme: o som não tocou ({err})"));
        }
    }

    /// O que o rodapé do HUD mostra.
    pub fn hud_alarms(&self, now: f64) -> Vec<HudAlarm> {
        self.tools.hud_alarms(now)
    }

    /// O botão de um widget.
    pub fn command(&mut self, command: &WidgetCommand, now: f64) {
        if self.tools.command(command, now) {
            self.write();
        }
    }

    /// O canto de cima de cada widget, no `widgets.json` do app em Electron.
    fn place_of(&self, kind: WidgetKind) -> Option<Point> {
        let file = self.places.read()?;
        let place = &file[kind.key()];
        let coord = |key: &str| place[key].as_f64().filter(|v| v.is_finite()).map(|v| v.round() as i32);
        Some(Point { x: coord("x")?, y: coord("y")? })
    }

    /// O jogador arrastou um widget.
    pub fn moved(&mut self, kind: WidgetKind, at: Point) {
        let mut file = self.places.read().filter(Value::is_object).unwrap_or_else(|| json!({}));
        file[kind.key()] = json!({ "x": at.x, "y": at.y });
        if let Err(err) = self.places.write(&file) {
            self.note(&format!("widgets: não deu para gravar o lugar ({err})"));
        }
        // O retrato a caminho leva o lugar novo; esquecer o mandado faz ele atravessar.
        self.sent = None;
    }

    /// O que os widgets mostram agora. `None` = nenhum à vista. `in_game`: o jogo ou o Guia em primeiro plano. O card e
    /// o aviso da "Minha build" (`build`) vêm prontos da janela principal e, como as notas, só aparecem no jogo.
    pub fn frame(
        &self,
        config: &AppConfig,
        monitor: &str,
        screen: Screen,
        in_game: bool,
        now: f64,
        build: BuildParts,
    ) -> Option<WidgetsFrame> {
        let mut snap = self.tools.widgets(now);
        let (alarm, note) = snap.wanted(in_game);
        let BuildParts { card, notice } = if in_game { build } else { BuildParts::default() };
        if !alarm && !note && card.is_none() && notice.is_none() {
            return None;
        }
        // O que não aparece não vai: o tempo correndo num widget escondido faria o retrato mudar à toa.
        if !alarm {
            snap.alarms.clear();
        }
        if !note {
            snap.notes.clear();
        }
        Some(WidgetsFrame {
            snap,
            alarm,
            note,
            lang: config.ui.lang,
            names: config.ui.game_names,
            motion: config.motion(),
            monitor: monitor.to_owned(),
            screen,
            scale: config.hud.scale,
            alarm_at: self.place_of(WidgetKind::Alarm),
            note_at: self.place_of(WidgetKind::Note),
            build: card,
            notice,
            build_at: self.place_of(WidgetKind::Build),
        })
    }
}

/// O card e o aviso da "Minha build", que atravessam no mesmo retrato dos widgets.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BuildParts {
    pub card: Option<gde_core::follow::card::BuildCard>,
    pub notice: Option<gde_core::follow::card::BuildNotice>,
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::tools::AlarmState;

    const T0: f64 = 1_764_547_200_000.0;

    struct Mesa(std::path::PathBuf);

    impl Mesa {
        fn nova(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-ferramentas-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }

        fn arquivo(&self, nome: &str) -> std::path::PathBuf {
            self.0.join(nome)
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn abrir_nao_grava_nada_e_tudo_volta_igual() {
        let mesa = Mesa::nova("ida");
        let mut desk = Desk::open(&mesa.0);
        assert!(!mesa.arquivo("ferramentas.json").exists());
        assert_eq!(desk.tools, Tools::default());
        let id = desk.id(T0);
        desk.change(|t| t.add_alarm(60_000.0, "chá", T0, id));
        let mut ids = { let mut n = 0; move || { n += 1; tools::uid(n) } };
        desk.change(|t| t.add_note("map", "Farm", "", &["a".to_owned()], T0, &mut ids));
        desk.change_trades(|t| t.push(Trade { id: "x".into(), qty: 2.0, currency: "Divine".into(), ..Default::default() }));
        let de_novo = Desk::open(&mesa.0);
        assert_eq!(de_novo.tools, desk.tools);
        assert_eq!(de_novo.trades, desk.trades);
    }

    /// O texto de uma nota vai para o arquivo meio segundo depois da última tecla, e não a cada uma; saindo antes disso,
    /// vai na hora.
    #[test]
    fn a_digitacao_grava_depois_da_ultima_tecla() {
        let mesa = Mesa::nova("digitando");
        let mut desk = Desk::open(&mesa.0);
        let mut ids = { let mut n = 0; move || { n += 1; tools::uid(n) } };
        let id = desk.change(|t| t.add_note("map", "Farm", "", &[], T0, &mut ids));
        let gravado = || Desk::open(&mesa.0).tools.notes[0].text.clone();
        desk.change_typing(T0 + 100.0, |t| t.set_note_text(&id, "a", T0 + 100.0));
        desk.change_typing(T0 + 300.0, |t| t.set_note_text(&id, "ab", T0 + 300.0));
        assert_eq!(desk.tools.notes[0].text, "ab", "a memória já tem o texto novo");
        desk.tick(T0 + 700.0);
        assert_eq!(gravado(), "", "400 ms depois da última tecla, ainda não");
        desk.tick(T0 + 800.0);
        assert_eq!(gravado(), "ab");
        desk.change_typing(T0 + 900.0, |t| t.set_note_title(&id, "Liga", T0 + 900.0));
        desk.flush();
        assert_eq!(Desk::open(&mesa.0).tools.notes[0].title, "Liga", "sair grava na hora");
        desk.change_typing(T0 + 1_000.0, |t| t.set_note_text(&id, "abc", T0 + 1_000.0));
        desk.change(|t| t.toggle_pin(&id));
        assert_eq!(gravado(), "abc", "outra mudança grava junto o que esperava");
    }

    #[test]
    fn arquivo_estranho_nao_derruba_e_chave_desconhecida_volta() {
        let mesa = Mesa::nova("estranho");
        std::fs::create_dir_all(&mesa.0).unwrap();
        for texto in ["", "[]", "{", r#"{"tools": 3, "trades": {"a": 1}}"#] {
            std::fs::write(mesa.arquivo("ferramentas.json"), texto).unwrap();
            let desk = Desk::open(&mesa.0);
            assert_eq!(desk.tools, Tools::default(), "{texto}");
            assert!(desk.trades.is_empty(), "{texto}");
        }
        let guardado = std::fs::read_to_string(mesa.arquivo("ferramentas.json.ilegivel")).unwrap();
        assert_eq!(guardado, "{", "o último ilegível fica guardado ao lado");
        std::fs::write(mesa.arquivo("ferramentas.json"), r#"{"futuro": 7, "trades": [{"qty": 1}, 5]}"#).unwrap();
        let mut desk = Desk::open(&mesa.0);
        assert_eq!(desk.trades.len(), 1, "só a legível");
        desk.change(|t| t.sound = false);
        let gravado: Value = serde_json::from_str(&std::fs::read_to_string(mesa.arquivo("ferramentas.json")).unwrap()).unwrap();
        assert_eq!(gravado["futuro"], 7);
        assert_eq!(gravado["tools"]["sound"], false);
    }

    #[test]
    fn o_lugar_dos_widgets_e_o_do_app_atual() {
        let mesa = Mesa::nova("widgets");
        std::fs::create_dir_all(&mesa.0).unwrap();
        // Como o `main.cjs` grava, com uma chave que este app não conhece.
        std::fs::write(mesa.arquivo("widgets.json"), r#"{"alarm": {"x": 1500.4, "y": 90}, "outro": 1}"#).unwrap();
        let mut desk = Desk::open(&mesa.0);
        assert_eq!(desk.place_of(WidgetKind::Alarm), Some(Point { x: 1500, y: 90 }));
        assert_eq!(desk.place_of(WidgetKind::Note), None);
        desk.moved(WidgetKind::Note, Point { x: -20, y: 300 });
        let gravado: Value = serde_json::from_str(&std::fs::read_to_string(mesa.arquivo("widgets.json")).unwrap()).unwrap();
        assert_eq!(gravado["note"], json!({"x": -20, "y": 300}));
        assert_eq!(gravado["outro"], 1, "chave desconhecida volta intacta");
        assert_eq!(gravado["alarm"]["x"], 1500.4);
    }

    #[test]
    fn o_retrato_dos_widgets_so_leva_o_que_aparece() {
        let mesa = Mesa::nova("retrato");
        let mut desk = Desk::open(&mesa.0);
        let config = AppConfig::default();
        let tela = Screen::new(1920, 1080);
        assert!(desk.frame(&config, "", tela, true, T0, BuildParts::default()).is_none(), "sem alarme e sem nota, nada");
        let id = desk.id(T0);
        desk.change(|t| t.add_alarm(5_000.0, "chá", T0, id));
        let mut ids = { let mut n = 0; move || { n += 1; tools::uid(n) } };
        let nota = desk.change(|t| t.add_note("map", "Farm", "", &[], T0, &mut ids));
        desk.change(|t| t.toggle_pin(&nota));
        let frame = desk.frame(&config, "DP-1", tela, true, T0, BuildParts::default()).unwrap();
        assert!(frame.alarm && frame.note);
        assert!(desk.frame(&config, "DP-1", tela, false, T0, BuildParts::default()).is_none(), "fora do jogo, somem");
        desk.tick(T0 + 5_000.0);
        assert_eq!(desk.tools.alarms[0].state, AlarmState::Ringing);
        let frame = desk.frame(&config, "DP-1", tela, false, T0 + 5_000.0, BuildParts::default()).unwrap();
        assert!(frame.alarm && !frame.note, "tocando, o alarme aparece fora do jogo");
        assert!(frame.snap.notes.is_empty(), "o que não aparece não atravessa");
        assert_eq!(Desk::open(&mesa.0).tools.alarms[0].state, AlarmState::Ringing, "tocar vai para o arquivo");
        desk.command(&WidgetCommand::AlarmSilence, T0);
        assert!(Desk::open(&mesa.0).tools.alarms.is_empty());
    }

    #[test]
    fn os_ids_nao_se_repetem_no_mesmo_instante() {
        let mut desk = Desk::open(Mesa::nova("ids").0.clone());
        let (a, b) = (desk.id(T0), desk.id(T0));
        assert_ne!(a, b);
    }
}
