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
//! - **O menu de macros e o de regex não pegam o teclado** (o jogo fica na frente). Só enquanto um deles está à vista, as
//!   teclas dele também ficam registradas, sem modificador: 1 a 9 (da fileira de cima e do teclado numérico), as setas,
//!   o Enter e o Esc ([`Listener::set_menu_keys`]). Nesse tempo o jogo não as recebe, e com o menu fechado elas voltam a
//!   ser dele **antes** de o Guia mandar qualquer tecla (o Enter da macro de chat cairia no próprio registro).
//! - **O campo de número da janela de preço também não pega o teclado.** Só enquanto o jogador digita nele (clicou no
//!   número), as teclas de um número ficam registradas, sem modificador: 0 a 9 (das duas fileiras), a vírgula e o ponto,
//!   o menos, o Backspace, o Enter e o Esc ([`Listener::set_typing_keys`]). Com o campo fechado, voltam a ser do jogo.
//!   Com um menu à vista, as teclas são do menu.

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
use crate::platform::{
    Binding, HotkeyFired, HotkeyMode, HotkeyReport, MenuKey, Phase, RejectReason, Rejected, TypingKey,
};
use crate::vk;

/// De quanto em quanto tempo a tecla que pede soltura é conferida (o `ESC_WATCH_MS` da 0.6.0).
const RELEASE_POLL: Duration = Duration::from_millis(20);

/// Depois de mandar o ESC de volta ao jogo, quanto esperar para registrar de novo (o da 0.6.0).
const ESC_REARM: Duration = Duration::from_millis(60);

/// Uma tecla segurada por mais que isto não é mais vigiada: a vigia não fica viva para sempre se a soltura se perder.
const RELEASE_GIVE_UP: Duration = Duration::from_secs(30);

const VK_ESCAPE: u16 = 0x1B;
const VK_RETURN: u16 = 0x0D;
const VK_UP: u16 = 0x26;
const VK_DOWN: u16 = 0x28;
/// A tecla 1 da fileira de cima; a 9 é esta mais 8.
const VK_1: u16 = 0x31;
/// O 1 do teclado numérico; o 9 é este mais 8.
const VK_NUMPAD1: u16 = 0x61;
/// O 0 da fileira de cima e o do teclado numérico.
const VK_0: u16 = 0x30;
const VK_NUMPAD0: u16 = 0x60;
const VK_BACK: u16 = 0x08;
/// O separador do teclado numérico e o menos dele.
const VK_DECIMAL: u16 = 0x6E;
const VK_SUBTRACT: u16 = 0x6D;
/// A vírgula, o menos e o ponto da parte de letras.
const VK_OEM_COMMA: u16 = 0xBC;
const VK_OEM_MINUS: u16 = 0xBD;
const VK_OEM_PERIOD: u16 = 0xBE;
/// O separador do teclado numérico no ABNT2, conforme a configuração do Windows (um ou outro).
const VK_ABNT_C2: u16 = 0xC2;
const VK_SEPARATOR: u16 = 0x6C;

/// O número das teclas do menu no `RegisterHotKey` começa aqui. Os atalhos das Configurações vão de 1 em diante.
const MENU_FIRST: i32 = 0x1000;
/// E o das teclas do campo de número da janela de preço, aqui.
const TYPING_FIRST: i32 = 0x1100;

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

/// De onde vem uma combinação registrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    /// Um atalho das Configurações.
    Settings,
    /// Uma tecla do menu ([`menu_keys`]).
    Menu,
    /// Uma tecla do campo de número da janela de preço ([`typing_keys`]).
    Typing,
}

/// Um atalho das Configurações, ou uma tecla do menu ou do campo de número, pronto para o Windows. O número dele é o
/// `id` do [`Hotkey`].
#[derive(Debug, Clone)]
struct Watched {
    id: String,
    accel: String,
    key: Hotkey,
    only_with_game: bool,
    watch_release: bool,
    group: Group,
}

impl Watched {
    fn is_escape(&self) -> bool {
        self.id == ESC_MENU
    }
}

/// As teclas do menu, como o Windows as registra: sem modificador (com Shift, Ctrl ou Alt a tecla segue para o jogo), os
/// números da fileira de cima e do teclado numérico, as setas (que repetem segurando, para andar na lista), o Enter e o
/// Esc. O `id` de cada uma é o [`MenuKey::id`].
fn menu_keys() -> Vec<Watched> {
    let mut teclas: Vec<(MenuKey, u16)> = Vec::new();
    for digit in 1..=9u8 {
        teclas.push((MenuKey::Digit(digit), VK_1 + u16::from(digit - 1)));
        teclas.push((MenuKey::Digit(digit), VK_NUMPAD1 + u16::from(digit - 1)));
    }
    teclas.extend([
        (MenuKey::Up, VK_UP),
        (MenuKey::Down, VK_DOWN),
        (MenuKey::Enter, VK_RETURN),
        (MenuKey::Escape, VK_ESCAPE),
    ]);
    teclas
        .into_iter()
        .zip(MENU_FIRST..)
        .map(|((tecla, vk), id)| Watched {
            id: tecla.id(),
            accel: String::new(),
            key: Hotkey { id, vk, repeat: matches!(tecla, MenuKey::Up | MenuKey::Down), ..Hotkey::default() },
            only_with_game: true,
            watch_release: false,
            group: Group::Menu,
        })
        .collect()
}

/// As teclas do campo de número, como o Windows as registra: sem modificador, os números das duas fileiras, a vírgula e
/// o ponto (os dois são o separador decimal, de qualquer teclado), os dois menos, o Backspace (que repete segurando), o
/// Enter e o Esc. O `id` de cada uma é o [`TypingKey::id`].
fn typing_keys() -> Vec<Watched> {
    let mut teclas: Vec<(TypingKey, u16)> = Vec::new();
    for digit in 0..=9u8 {
        teclas.push((TypingKey::Digit(digit), VK_0 + u16::from(digit)));
        teclas.push((TypingKey::Digit(digit), VK_NUMPAD0 + u16::from(digit)));
    }
    teclas.extend([
        (TypingKey::Decimal, VK_OEM_COMMA),
        (TypingKey::Decimal, VK_OEM_PERIOD),
        (TypingKey::Decimal, VK_DECIMAL),
        (TypingKey::Decimal, VK_ABNT_C2),
        (TypingKey::Decimal, VK_SEPARATOR),
        (TypingKey::Minus, VK_OEM_MINUS),
        (TypingKey::Minus, VK_SUBTRACT),
        (TypingKey::Backspace, VK_BACK),
        (TypingKey::Enter, VK_RETURN),
        (TypingKey::Escape, VK_ESCAPE),
    ]);
    teclas
        .into_iter()
        .zip(TYPING_FIRST..)
        .map(|((tecla, vk), id)| Watched {
            id: tecla.id(),
            accel: String::new(),
            key: Hotkey { id, vk, repeat: tecla == TypingKey::Backspace, ..Hotkey::default() },
            only_with_game: true,
            watch_release: false,
            group: Group::Typing,
        })
        .collect()
}

/// A mesma combinação (a tecla e os modificadores), qualquer que seja o número.
fn same_combo(a: Hotkey, b: Hotkey) -> bool {
    Hotkey { id: 0, repeat: false, ..a } == Hotkey { id: 0, repeat: false, ..b }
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
    /// O menu de macros ou de regex está à vista: as teclas dele ficam registradas.
    menu: AtomicBool,
    /// As teclas do menu ([`menu_keys`]). Não mudam.
    menu_keys: Vec<Watched>,
    /// O jogador está digitando um número na janela de preço: as teclas do campo ficam registradas.
    typing: AtomicBool,
    /// As teclas do campo de número ([`typing_keys`]). Não mudam.
    typing_keys: Vec<Watched>,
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
    fn new(fired: Sender<HotkeyFired>, log: DebugLog) -> Self {
        Self {
            watched: Mutex::new(Arc::new(Vec::new())),
            focus: Mutex::new(Focus::default()),
            passing_escape: AtomicBool::new(false),
            escape_blocked: AtomicBool::new(false),
            menu: AtomicBool::new(false),
            menu_keys: menu_keys(),
            typing: AtomicBool::new(false),
            typing_keys: typing_keys(),
            watching: Mutex::new(HashSet::new()),
            applied: Mutex::new(Vec::new()),
            thread: OnceLock::new(),
            fired: Mutex::new(fired),
            warned_escape: AtomicBool::new(false),
            log,
        }
    }

    fn snapshot(&self) -> Arc<Vec<Watched>> {
        self.watched.lock().map(|lista| Arc::clone(&lista)).unwrap_or_default()
    }

    fn focus(&self) -> Focus {
        self.focus.lock().map(|foco| *foco).unwrap_or_default()
    }

    /// Este atalho fica registrado com este foco?
    fn wanted(&self, watched: &Watched, focus: Focus) -> bool {
        let menu = self.menu.load(Ordering::SeqCst);
        // Com um menu à vista, as teclas são dele: as do campo de número saem (são as mesmas, e o Windows não registra
        // a mesma combinação duas vezes).
        let typing = self.typing.load(Ordering::SeqCst) && !menu;
        match watched.group {
            Group::Menu => return menu && (focus.game || focus.ours),
            Group::Typing => return typing && (focus.game || focus.ours),
            Group::Settings => {}
        }
        // Com o menu à vista (ou o campo de número aberto) as teclas dele são dele: o ESC de abrir o Guia e o atalho do
        // jogador que for uma delas saem do ar até ele fechar.
        let taken = |teclas: &[Watched]| teclas.iter().any(|tecla| same_combo(tecla.key, watched.key));
        if (menu || typing) && watched.is_escape() {
            return false;
        }
        if (menu && taken(&self.menu_keys)) || (typing && taken(&self.typing_keys)) {
            return false;
        }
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
        let keys = self.wanted_keys(self.focus());
        let numbers: Vec<i32> = keys.iter().map(|key| key.id).collect();
        if numbers == *applied {
            return;
        }
        // O que não entrar aqui já foi avisado nas Configurações (a sondagem de `set_bindings`). A tecla do menu (ou do
        // campo de número) que outro programa já usa fica sem efeito ali (o mouse continua): vai para o `debug.log`,
        // que é tecla nossa, e não do jogador.
        let accepted = thread.register(keys.clone());
        let mut taken: Vec<&str> = keys
            .iter()
            .zip(&accepted)
            .filter(|(_, ok)| !**ok)
            .filter_map(|(key, _)| self.menu_keys.iter().chain(&self.typing_keys).find(|tecla| tecla.key.id == key.id))
            .map(|tecla| tecla.id.as_str())
            .collect();
        taken.dedup();
        if !taken.is_empty() {
            self.log.line(&format!(
                "menu ou campo de número: outro programa usa {}; ali, só pelo mouse",
                taken.join(", ")
            ));
        }
        *applied = numbers;
    }

    /// O que este foco pede registrado: os atalhos das Configurações e, com o menu à vista (ou o campo de número
    /// aberto), as teclas dele.
    fn wanted_keys(&self, focus: Focus) -> Vec<Hotkey> {
        let lista = self.snapshot();
        lista
            .iter()
            .chain(&self.menu_keys)
            .chain(&self.typing_keys)
            .filter(|watched| self.wanted(watched, focus))
            .map(|watched| watched.key)
            .collect()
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
        let Some(watched) =
            lista.iter().chain(&self.menu_keys).chain(&self.typing_keys).find(|watched| watched.key.id == number)
        else {
            return;
        };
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
        let shared = Arc::new(Shared::new(fired, log));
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
                repeat: false,
            };
            if lista.iter().any(|outro| same_combo(outro.key, key)) {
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
                group: Group::Settings,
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

    /// O menu de macros ou de regex está à vista: as teclas dele ficam registradas (ver o começo do arquivo). Só registra
    /// quando o valor muda, e volta depois de o Windows atender: com `false`, as teclas já são do jogo de novo.
    pub fn set_menu_keys(&self, on: bool) {
        if self.shared.menu.swap(on, Ordering::SeqCst) != on {
            self.shared.apply();
        }
    }

    /// O jogador está digitando um número na janela de preço: as teclas do campo ficam registradas (ver o começo do
    /// arquivo). Como no menu, só registra quando o valor muda, e com `false` as teclas já são do jogo de novo.
    pub fn set_typing_keys(&self, on: bool) {
        if self.shared.typing.swap(on, Ordering::SeqCst) != on {
            self.shared.apply();
        }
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

    /// Sem a thread dos atalhos: nada vai ao Windows, e o teste olha só o que seria pedido. As teclas do menu são de
    /// verdade (o 1, o Enter, o Esc): um teste que as registrasse as tiraria do teclado de quem roda os testes.
    fn so_as_contas(nome: &str, atalhos: Vec<Watched>) -> (PastaDeTeste, Shared) {
        let pasta = PastaDeTeste::nova(&format!("win-atalhos-{nome}"));
        let shared = Shared::new(mpsc::channel().0, pasta.log());
        *shared.watched.lock().unwrap() = Arc::new(atalhos);
        (pasta, shared)
    }

    fn atalho(id: &str, numero: i32, vk: u16, ctrl: bool, only_with_game: bool) -> Watched {
        Watched {
            id: id.to_owned(),
            accel: String::new(),
            key: Hotkey { id: numero, vk, ctrl, ..Hotkey::default() },
            only_with_game,
            watch_release: id == ESC_MENU,
            group: Group::Settings,
        }
    }

    #[test]
    fn com_o_menu_a_vista_as_teclas_dele_entram_e_o_esc_do_guia_sai() {
        let (_pasta, contas) = so_as_contas(
            "menu",
            vec![
                atalho(ESC_MENU, 1, VK_ESCAPE, false, true),
                atalho("macroMenu", 2, 0x72, false, true),
                // O jogador pôs o Enter num atalho, e Ctrl+1 noutro: só o Enter é tecla do menu.
                atalho("next", 3, VK_RETURN, false, false),
                atalho("omnikey", 4, VK_1, true, true),
            ],
        );
        let jogo = Focus { game: true, ..Focus::default() };
        let numeros = |foco| contas.wanted_keys(foco).iter().map(|key| key.id).collect::<Vec<i32>>();
        assert_eq!(numeros(jogo), [1, 2, 3, 4], "sem menu, só os do jogador");

        contas.menu.store(true, Ordering::SeqCst);
        let com_menu = numeros(jogo);
        let do_jogador: Vec<i32> = com_menu.iter().copied().filter(|numero| *numero < MENU_FIRST).collect();
        assert_eq!(do_jogador, [2, 4], "o ESC do Guia e o Enter do jogador saem; o F3 fica, para fechar o menu");
        assert_eq!(com_menu.len() - do_jogador.len(), 22, "9 números, 9 do teclado numérico, as setas, Enter e Esc");
        let menu_do_guia = numeros(Focus { ours: true, ..Focus::default() });
        assert_eq!(menu_do_guia.iter().filter(|numero| **numero >= MENU_FIRST).count(), 22, "o menu clicado na frente");
        assert!(numeros(Focus::default()).is_empty(), "outro programa na frente: nada");

        contas.menu.store(false, Ordering::SeqCst);
        assert_eq!(numeros(jogo), [1, 2, 3, 4], "fechado o menu, tudo volta");
    }

    #[test]
    fn as_teclas_do_menu_no_registro() {
        let teclas = menu_keys();
        let digito = |vk: u16| teclas.iter().find(|tecla| tecla.key.vk == vk).map(|tecla| MenuKey::from_id(&tecla.id));
        assert_eq!(digito(VK_1 + 2), Some(Some(MenuKey::Digit(3))));
        assert_eq!(digito(VK_NUMPAD1 + 2), Some(Some(MenuKey::Digit(3))), "o 3 do teclado numérico é o mesmo 3");
        assert_eq!(digito(VK_1 + 8), Some(Some(MenuKey::Digit(9))));
        assert_eq!(digito(VK_ESCAPE), Some(Some(MenuKey::Escape)));
        for tecla in &teclas {
            let k = tecla.key;
            assert!(!(k.ctrl || k.alt || k.shift || k.win), "sem modificador: {}", tecla.id);
            assert_eq!(k.repeat, matches!(k.vk, VK_UP | VK_DOWN), "só as setas repetem: {}", tecla.id);
            assert!(k.id >= MENU_FIRST && tecla.group == Group::Menu && tecla.only_with_game && !tecla.watch_release);
        }
        let mut numeros: Vec<i32> = teclas.iter().map(|tecla| tecla.key.id).collect();
        numeros.dedup();
        assert_eq!(numeros.len(), teclas.len(), "um número para cada tecla");
    }

    #[test]
    fn com_o_campo_de_numero_aberto_as_teclas_dele_entram_e_o_esc_do_guia_sai() {
        let (_pasta, contas) = so_as_contas(
            "digitacao",
            vec![
                atalho(ESC_MENU, 1, VK_ESCAPE, false, true),
                // O Ctrl+Alt+D de fechar a janela continua: não é tecla de número.
                atalho("priceLocked", 2, 0x44, true, true),
                // O jogador pôs o 5 num atalho, e o Backspace noutro: os dois saem enquanto ele digita.
                atalho("next", 3, VK_0 + 5, false, false),
                atalho("pause", 4, VK_BACK, false, false),
            ],
        );
        let jogo = Focus { game: true, ..Focus::default() };
        let numeros = |foco| contas.wanted_keys(foco).iter().map(|key| key.id).collect::<Vec<i32>>();
        assert_eq!(numeros(jogo), [1, 2, 3, 4], "sem o campo aberto, só os do jogador");

        contas.typing.store(true, Ordering::SeqCst);
        let digitando = numeros(jogo);
        let do_jogador: Vec<i32> = digitando.iter().copied().filter(|numero| *numero < MENU_FIRST).collect();
        assert_eq!(do_jogador, [2], "o ESC do Guia, o 5 e o Backspace do jogador saem; o Ctrl+Alt+D fica");
        assert_eq!(digitando.iter().filter(|numero| **numero >= TYPING_FIRST).count(), typing_keys().len());
        assert!(numeros(Focus::default()).is_empty(), "outro programa na frente: nada");

        // Um menu por cima: as teclas são dele, e nenhuma combinação vai duas vezes ao Windows.
        contas.menu.store(true, Ordering::SeqCst);
        let com_menu = numeros(jogo);
        assert!(com_menu.iter().all(|numero| *numero < TYPING_FIRST), "{com_menu:?}");
        assert!(com_menu.iter().any(|numero| (MENU_FIRST..TYPING_FIRST).contains(numero)));
        contas.menu.store(false, Ordering::SeqCst);

        contas.typing.store(false, Ordering::SeqCst);
        assert_eq!(numeros(jogo), [1, 2, 3, 4], "fechado o campo, tudo volta");
    }

    #[test]
    fn as_teclas_do_campo_de_numero_no_registro() {
        let teclas = typing_keys();
        let de = |vk: u16| teclas.iter().find(|tecla| tecla.key.vk == vk).and_then(|tecla| TypingKey::from_id(&tecla.id));
        assert_eq!(de(VK_0), Some(TypingKey::Digit(0)));
        assert_eq!(de(VK_NUMPAD0 + 7), Some(TypingKey::Digit(7)), "o 7 do teclado numérico é o mesmo 7");
        assert_eq!(de(VK_OEM_COMMA), Some(TypingKey::Decimal), "a vírgula");
        assert_eq!(de(VK_OEM_PERIOD), Some(TypingKey::Decimal), "o ponto");
        assert_eq!(de(VK_DECIMAL), Some(TypingKey::Decimal));
        assert_eq!(de(VK_SUBTRACT), Some(TypingKey::Minus));
        assert_eq!(de(VK_BACK), Some(TypingKey::Backspace));
        assert_eq!(de(VK_ESCAPE), Some(TypingKey::Escape));
        for tecla in &teclas {
            let k = tecla.key;
            assert!(!(k.ctrl || k.alt || k.shift || k.win), "sem modificador: {}", tecla.id);
            assert_eq!(k.repeat, k.vk == VK_BACK, "só o Backspace repete: {}", tecla.id);
            assert!(k.id >= TYPING_FIRST && tecla.group == Group::Typing && !tecla.watch_release);
        }
        let mut numeros: Vec<i32> = teclas.iter().map(|tecla| tecla.key.id).collect();
        numeros.sort_unstable();
        numeros.dedup();
        assert_eq!(numeros.len(), teclas.len(), "um número para cada tecla");
        assert!(menu_keys().iter().all(|tecla| tecla.key.id < TYPING_FIRST), "as duas listas não se cruzam");
    }
}
