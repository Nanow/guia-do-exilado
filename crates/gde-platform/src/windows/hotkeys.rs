//! Atalhos globais no Windows, pelo `RegisterHotKey` (no `gde-win32`): o mesmo caminho do `globalShortcut` do Electron na
//! 0.6.0 (`registerHotkeys()` e `syncShortcutsToFocus()` em `main.cjs`).
//!
//! # As regras, aqui no código
//!
//! - **O Guia não lê o teclado.** Ele registra no Windows só as combinações das Configurações, e o Windows avisa quando
//!   uma delas é apertada. Nenhuma tecla vai para arquivo nenhum, nem para o `debug.log`.
//! - **O registro acompanha o foco** (a cada volta do laço do app, 250 ms, como na 0.6.0). Com outro programa na frente,
//!   nenhuma combinação fica registrada e as teclas voltam a ser dele. As que valem fora do jogo (andar no guia, pausar,
//!   o HUD) ficam registradas também com uma janela do Guia na frente.
//! - **A tecla é consumida**: o jogo não recebe a combinação registrada (é a diferença para o evdev do Linux). Por isso o
//!   ESC fica registrado só com o jogo na frente, e o toque rápido volta ao jogo: o Guia solta o registro, manda o ESC e
//!   registra de novo (o `passEscToGame()` da 0.6.0). Segurado por [`ESC_HOLD`], ele é do Guia.
//! - A soltura (só o ESC a pede) é vista perguntando ao Windows, a cada 20 ms, se **aquela tecla** continua apertada
//!   (`GetAsyncKeyState`, como a 0.6.0), e só enquanto ela está apertada. Nenhuma outra tecla é olhada.
//! - Com o jogo como administrador e o Guia não, o Windows recusa a tecla que o Guia mandaria: o ESC tocado não voltaria
//!   ao jogo, e o menu do jogo pararia de abrir. Nesse caso o ESC não é registrado ([`Listener::set_escape_blocked`]).

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use gde_core::hotkeys::{ESC_HOLD, ESC_MENU};
use gde_win32::hotkeys::{Hotkey, HotkeyThread};

use crate::keys::Chord;
use crate::log::DebugLog;
use crate::platform::{Binding, HotkeyFired, HotkeyMode, HotkeyReport, Phase, RejectReason, Rejected};
use crate::vk;

/// De quanto em quanto tempo a tecla que pede soltura é conferida (o `ESC_WATCH_MS` da 0.6.0).
const RELEASE_POLL: Duration = Duration::from_millis(20);

/// Depois de mandar o ESC de volta ao jogo, quanto esperar para registrar de novo (o da 0.6.0).
const ESC_REARM: Duration = Duration::from_millis(60);

/// Uma tecla segurada por mais que isto não é mais vigiada: a vigia não fica viva para sempre se a soltura se perder.
const RELEASE_GIVE_UP: Duration = Duration::from_secs(30);

const VK_ESCAPE: u16 = 0x1B;

/// Quem está na frente, do ponto de vista dos atalhos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Focus {
    /// O PoE 2.
    pub game: bool,
    /// Uma janela do Guia (a principal ou um overlay).
    pub ours: bool,
    /// A janela da frente quando isto foi visto. Um aperto que chega com outra janela na frente é de antes de o
    /// registro acompanhar a troca: não vira ação.
    pub window: isize,
}

/// Um atalho das Configurações, pronto para o Windows. O número dele é o `id` do [`Hotkey`].
#[derive(Debug, Clone)]
struct Watched {
    id: String,
    accel: String,
    key: Hotkey,
    only_with_game: bool,
    watch_release: bool,
}

impl Watched {
    fn is_escape(&self) -> bool {
        self.id == ESC_MENU
    }
}

/// O que a thread dos atalhos, as vigias da soltura e o laço do app dividem.
struct Shared {
    /// A lista no ar. Quem lê copia o `Arc` e solta a trava na hora.
    watched: Mutex<Arc<Vec<Watched>>>,
    focus: Mutex<Focus>,
    /// O ESC está sendo devolvido ao jogo: fica fora do registro por um instante.
    passing_escape: AtomicBool,
    /// O ESC não teria como voltar ao jogo (ver o começo do arquivo).
    escape_blocked: AtomicBool,
    /// As teclas sendo vigiadas agora, para não abrir duas vigias para a mesma.
    watching: Mutex<HashSet<i32>>,
    /// Os números pedidos ao Windows da última vez. É também a trava de quem registra: só um registra por vez.
    applied: Mutex<Vec<i32>>,
    /// Fraco: a thread dos atalhos guarda isto, e o forte fica com o [`Listener`] — soltá-lo acaba com ela.
    thread: OnceLock<Weak<HotkeyThread>>,
    fired: Mutex<Sender<HotkeyFired>>,
    /// Já avisei que o ESC não voltou ao jogo?
    warned_escape: AtomicBool,
    log: DebugLog,
}

impl Shared {
    fn snapshot(&self) -> Arc<Vec<Watched>> {
        self.watched.lock().map(|lista| Arc::clone(&lista)).unwrap_or_default()
    }

    fn focus(&self) -> Focus {
        self.focus.lock().map(|foco| *foco).unwrap_or_default()
    }

    /// Este atalho fica registrado com este foco?
    fn wanted(&self, watched: &Watched, focus: Focus) -> bool {
        if watched.is_escape() {
            return focus.game
                && !self.passing_escape.load(Ordering::SeqCst)
                && !self.escape_blocked.load(Ordering::SeqCst);
        }
        if watched.only_with_game {
            focus.game
        } else {
            focus.game || focus.ours
        }
    }

    /// Leva ao Windows o conjunto que o foco pede, se ele mudou. **Nunca** roda na thread dos atalhos: ela é quem
    /// responde ao pedido, e esperaria por si mesma.
    fn apply(&self) {
        let Some(thread) = self.thread.get().and_then(Weak::upgrade) else { return };
        let Ok(mut applied) = self.applied.lock() else { return };
        let focus = self.focus();
        let keys: Vec<Hotkey> =
            self.snapshot().iter().filter(|watched| self.wanted(watched, focus)).map(|watched| watched.key).collect();
        let numbers: Vec<i32> = keys.iter().map(|key| key.id).collect();
        if numbers == *applied {
            return;
        }
        // O que não entrar aqui já foi avisado nas Configurações (a sondagem de `set_bindings`).
        thread.register(keys);
        *applied = numbers;
    }

    /// Solta tudo e esquece o que estava pedido (antes de sondar uma lista nova).
    fn clear(&self) {
        let Some(thread) = self.thread.get().and_then(Weak::upgrade) else { return };
        let Ok(mut applied) = self.applied.lock() else { return };
        thread.register(Vec::new());
        applied.clear();
    }

    fn send(&self, id: &str, phase: Phase) {
        if let Ok(saida) = self.fired.lock() {
            let _ = saida.send(HotkeyFired { id: id.to_owned(), phase });
        }
    }

    /// Uma combinação registrada foi apertada. Roda **na thread dos atalhos**: tem de voltar logo, e não pode registrar.
    fn pressed(self: &Arc<Self>, number: i32) {
        let lista = self.snapshot();
        let Some(watched) = lista.iter().find(|watched| watched.key.id == number) else { return };
        let focus = self.focus();
        // O registro acompanha o foco a cada 250 ms. Um aperto logo depois de trocar de janela chega com o registro
        // antigo: não vira ação (a tecla já foi consumida, como acontecia na 0.6.0). Só o `HWND`, sem o título: ler o
        // da janela principal daqui esperaria a interface, que pode estar esperando esta thread registrar os atalhos.
        let now = gde_win32::window::foreground_handle();
        if now != focus.window || !self.wanted(watched, focus) {
            return;
        }
        self.send(&watched.id, Phase::Press);
        if watched.watch_release {
            let fresh = self.watching.lock().is_ok_and(|mut vigiadas| vigiadas.insert(number));
            if fresh {
                let shared = Arc::clone(self);
                let vigiado = watched.clone();
                let started = thread::Builder::new()
                    .name("gde-atalho-soltura".into())
                    .spawn(move || shared.watch_release(&vigiado));
                if started.is_err() {
                    // Sem a vigia, a soltura nunca chega: manda agora, como um toque.
                    self.send(&watched.id, Phase::Release);
                    if let Ok(mut vigiadas) = self.watching.lock() {
                        vigiadas.remove(&number);
                    }
                }
            }
        }
    }

    /// Espera a tecla ser solta e avisa. O ESC tocado (menos que [`ESC_HOLD`]) volta ao jogo.
    fn watch_release(&self, watched: &Watched) {
        let since = Instant::now();
        while gde_win32::input::key_down(watched.key.vk) && since.elapsed() < RELEASE_GIVE_UP {
            thread::sleep(RELEASE_POLL);
        }
        let held = since.elapsed();
        self.send(&watched.id, Phase::Release);
        if watched.is_escape() && held < ESC_HOLD {
            self.pass_escape();
        }
        if let Ok(mut vigiadas) = self.watching.lock() {
            vigiadas.remove(&watched.key.id);
        }
    }

    /// Devolve ao jogo o ESC que o próprio jogador tocou e que o registro consumiu.
    fn pass_escape(&self) {
        self.passing_escape.store(true, Ordering::SeqCst);
        self.apply();
        let sent = gde_win32::input::send_key(VK_ESCAPE, false) && gde_win32::input::send_key(VK_ESCAPE, true);
        if !sent && !self.warned_escape.swap(true, Ordering::SeqCst) {
            self.log.line("o ESC não voltou ao jogo: o Windows recusou o envio (o jogo roda como administrador?)");
        }
        thread::sleep(ESC_REARM);
        self.passing_escape.store(false, Ordering::SeqCst);
        self.apply();
    }
}

/// Os atalhos do jogador no Windows.
pub struct Listener {
    /// `None` quando a thread dos atalhos não subiu: o app segue, sem atalho.
    thread: Option<Arc<HotkeyThread>>,
    shared: Arc<Shared>,
}

impl Listener {
    /// Sobe a thread dos atalhos. Nada é registrado antes de [`Listener::set_bindings`] e de o foco ser visto.
    pub fn start(log: DebugLog) -> (Self, Receiver<HotkeyFired>) {
        let (fired, recebedor) = mpsc::channel();
        let shared = Arc::new(Shared {
            watched: Mutex::new(Arc::new(Vec::new())),
            focus: Mutex::new(Focus::default()),
            passing_escape: AtomicBool::new(false),
            escape_blocked: AtomicBool::new(false),
            watching: Mutex::new(HashSet::new()),
            applied: Mutex::new(Vec::new()),
            thread: OnceLock::new(),
            fired: Mutex::new(fired),
            warned_escape: AtomicBool::new(false),
            log,
        });
        let ouvinte = Arc::clone(&shared);
        let thread = match HotkeyThread::spawn(move |number| ouvinte.pressed(number)) {
            Ok(thread) => {
                let thread = Arc::new(thread);
                let _ = shared.thread.set(Arc::downgrade(&thread));
                Some(thread)
            }
            Err(err) => {
                shared.log.line(&format!("sem atalhos: a thread dos atalhos não subiu ({err})"));
                None
            }
        };
        (Self { thread, shared }, recebedor)
    }

    pub fn mode(&self) -> HotkeyMode {
        HotkeyMode::Registered
    }

    /// Registra os atalhos das Configurações. Cada combinação é sondada antes: a que outro programa já usa volta como
    /// recusada ([`RejectReason::Taken`]), o `hotkeyConflicts` da 0.6.0.
    pub fn set_bindings(&self, bindings: &[Binding]) -> HotkeyReport {
        let mut report = HotkeyReport { mode: HotkeyMode::Registered, ..HotkeyReport::default() };
        let mut lista: Vec<Watched> = Vec::new();
        for binding in bindings {
            let recusa = |reason| Rejected { id: binding.id.clone(), accel: binding.accel.clone(), reason };
            if binding.accel.trim().is_empty() {
                report.rejected.push(recusa(RejectReason::Empty));
                continue;
            }
            let Some((chord, key)) = Chord::parse(&binding.accel).and_then(|chord| {
                let vk = vk::vk_of_chord(&chord)?;
                Some((chord, vk))
            }) else {
                report.rejected.push(recusa(RejectReason::Unsupported));
                continue;
            };
            let key = Hotkey {
                id: lista.len() as i32 + 1,
                ctrl: chord.ctrl,
                alt: chord.alt,
                shift: chord.shift,
                win: chord.meta,
                vk: key,
            };
            let mesma = |outro: &Watched| Hotkey { id: 0, ..outro.key } == Hotkey { id: 0, ..key };
            if lista.iter().any(mesma) {
                // Dois atalhos na mesma combinação: só o primeiro vale, como hoje.
                report.rejected.push(recusa(RejectReason::Duplicate));
                continue;
            }
            lista.push(Watched {
                id: binding.id.clone(),
                accel: binding.accel.clone(),
                key,
                only_with_game: binding.only_with_game,
                watch_release: binding.watch_release,
            });
        }

        if let Some(thread) = &self.thread {
            // As nossas combinações saem antes da sondagem, ou ela acharia o próprio Guia usando cada uma.
            self.shared.clear();
            let livres = thread.probe(lista.iter().map(|watched| watched.key).collect());
            let mut livres = livres.into_iter();
            lista.retain(|watched| {
                let livre = livres.next().unwrap_or(false);
                if !livre {
                    report.rejected.push(Rejected {
                        id: watched.id.clone(),
                        accel: watched.accel.clone(),
                        reason: RejectReason::Taken,
                    });
                }
                livre
            });
            report.accepted = lista.iter().map(|watched| watched.id.clone()).collect();
        }
        if let Ok(mut no_ar) = self.shared.watched.lock() {
            *no_ar = Arc::new(lista);
        }
        self.shared.apply();

        let log = &self.shared.log;
        log.line(&format!(
            "atalhos: {} no ar, {} recusado(s), modo registrado",
            report.accepted.len(),
            report.rejected.len()
        ));
        for recusado in &report.rejected {
            if recusado.reason != RejectReason::Empty {
                // Sai o nome do ajuste e o motivo. A tecla aparece porque **o jogador** a escolheu nas Configurações:
                // não é captura de teclado.
                log.line(&format!("atalho recusado: {} = {} ({:?})", recusado.id, recusado.accel, recusado.reason));
            }
        }
        report
    }

    /// O foco mudou (ou não: chamado a cada leitura do foco, e só registra quando o conjunto muda).
    pub fn set_focus(&self, focus: Focus) {
        if let Ok(mut atual) = self.shared.focus.lock() {
            *atual = focus;
        }
        self.shared.apply();
    }

    /// O jogo roda como administrador e o Guia não: o ESC sai do registro (ver o começo do arquivo).
    pub fn set_escape_blocked(&self, blocked: bool) {
        if self.shared.escape_blocked.swap(blocked, Ordering::SeqCst) != blocked {
            if blocked {
                self.shared.log.line(
                    "o jogo roda como administrador e o Guia não: o ESC fica com o jogo (segurar não abre o Guia)",
                );
            }
            self.shared.apply();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::log::PastaDeTeste;

    fn ouvinte(nome: &str) -> (PastaDeTeste, Listener, Receiver<HotkeyFired>) {
        let pasta = PastaDeTeste::nova(&format!("win-atalhos-{nome}"));
        let (ouvinte, atalhos) = Listener::start(pasta.log());
        (pasta, ouvinte, atalhos)
    }

    /// Combinações que ninguém usa (F21 a F24 com três modificadores), para o teste não brigar com os atalhos do jogador
    /// nem com outro programa. **Nenhum teste aperta tecla.**
    #[test]
    fn a_lista_sai_com_os_motivos_de_cada_recusa() {
        let (_pasta, ouvinte, _atalhos) = ouvinte("lista");
        let report = ouvinte.set_bindings(&[
            Binding::in_game("omnikey", "Ctrl+Alt+Shift+F24"),
            Binding::in_game("hideout", "Ctrl+Alt+Shift+F24"),
            Binding::in_game("macroMenu", "Ctrl+"),
            Binding::anywhere("prev", ""),
        ]);
        assert_eq!(report.mode, HotkeyMode::Registered);
        assert_eq!(report.accepted, vec!["omnikey".to_owned()]);
        let motivos: Vec<(&str, RejectReason)> =
            report.rejected.iter().map(|recusa| (recusa.id.as_str(), recusa.reason)).collect();
        assert_eq!(
            motivos,
            [("hideout", RejectReason::Duplicate), ("macroMenu", RejectReason::Unsupported), ("prev", RejectReason::Empty)]
        );
    }

    #[test]
    fn a_combinacao_de_outro_programa_volta_como_tomada() {
        let (_pasta, primeiro, _a) = ouvinte("tomada-1");
        let (_pasta2, segundo, _b) = ouvinte("tomada-2");
        // O primeiro registra de verdade (jogo "na frente"); o segundo, que faz o papel de outro programa, acha tomada.
        assert_eq!(primeiro.set_bindings(&[Binding::anywhere("pause", "Ctrl+Alt+Shift+F23")]).accepted, ["pause"]);
        primeiro.set_focus(Focus { game: false, ours: true, window: 0 });
        let report = segundo.set_bindings(&[Binding::anywhere("pause", "Ctrl+Alt+Shift+F23")]);
        assert_eq!(report.rejected.first().map(|recusa| recusa.reason), Some(RejectReason::Taken));
        // Fora do jogo e fora do Guia, nada fica registrado: a combinação volta a ser livre.
        primeiro.set_focus(Focus::default());
        assert_eq!(segundo.set_bindings(&[Binding::anywhere("pause", "Ctrl+Alt+Shift+F23")]).accepted, ["pause"]);
    }

    #[test]
    fn o_registro_acompanha_o_foco() {
        let (_pasta, ouvinte, _atalhos) = ouvinte("foco");
        ouvinte.set_bindings(&[
            Binding::in_game("omnikey", "Ctrl+Alt+Shift+F22"),
            Binding::anywhere("next", "Ctrl+Alt+Shift+F21"),
            Binding::in_game(ESC_MENU, "Ctrl+Alt+Shift+F20").watching_release(),
        ]);
        let pedidos = |foco: Focus| {
            ouvinte.set_focus(foco);
            ouvinte.shared.applied.lock().unwrap().clone()
        };
        assert!(pedidos(Focus::default()).is_empty(), "outro programa na frente: nada registrado");
        assert_eq!(pedidos(Focus { ours: true, ..Focus::default() }), [2], "o Guia na frente: só o que vale fora do jogo");
        assert_eq!(pedidos(Focus { game: true, ..Focus::default() }), [1, 2, 3], "o jogo na frente: todos");
        ouvinte.set_escape_blocked(true);
        assert_eq!(ouvinte.shared.applied.lock().unwrap().clone(), [1, 2], "o ESC sai com o jogo como administrador");
        ouvinte.set_escape_blocked(false);
        assert_eq!(pedidos(Focus::default()), Vec::<i32>::new());
    }
}
