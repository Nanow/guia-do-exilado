//! Envio de tecla ao jogo, por `/dev/uinput`.
//!
//! Porte de `sendAdvancedCopy()`, `copyItemForPrice()`, `sendChatPaste()`, `sendKeyTap()` e
//! `sendCtrlTap()` do `electron/win32.cjs`. Lá as teclas saem por `keybd_event`; aqui o app cria um
//! **teclado virtual** no kernel e aperta nele — a cadeia inteira (uinput → kernel → libinput →
//! compositor → jogo) foi medida na Fase 0: o PoE 2 sob Proton copiou o item (§2 do plano).
//!
//! Regras que não mudam: **uma tecla do jogador = uma ação**, sempre com o PoE 2 em foco, e nada
//! que o jogador não pediu. O que sai daqui é o que ele faria à mão.
//!
//! `zwp_virtual_keyboard_v1` existe neste compositor e serve de alternativa (§2), mas o uinput é o
//! caminho medido de ponta a ponta e não exige `sudo` nem regra de udev nesta máquina.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, EventType, InputEvent, KeyCode};

use crate::keys::Chord;
use crate::linux::keymap;
use crate::log::DebugLog;

/// Nome do dispositivo virtual. Aparece em `/proc/bus/input/devices`: o jogador consegue ver
/// exatamente o que o app criou.
pub(crate) const DEVICE_NAME: &str = "Guia do Exilado (teclado virtual)";

/// As esperas da busca do vendedor, as do app atual (testadas pelo autor no jogo em 30/11/2026): a primeira
/// deixa a tecla da escolha soltar, a segunda dá tempo ao jogo de focar o campo antes de colar.
const BEFORE_FIND: Duration = Duration::from_millis(15);
const BEFORE_PASTE: Duration = Duration::from_millis(45);

/// Um passo da sequência de teclas.
#[derive(Debug, Clone, Copy)]
enum Step {
    Press(KeyCode),
    Release(KeyCode),
    Wait(Duration),
    /// Libera a trava da omnikey (a tecla segurada repete o atalho).
    ClearBusy,
}

/// O teclado virtual do app.
pub struct Keyboard {
    steps: Sender<Vec<Step>>,
    busy: Arc<AtomicBool>,
    log: DebugLog,
}

impl Keyboard {
    /// Cria o teclado virtual e a linha que o opera.
    ///
    /// O dispositivo nasce na abertura do app, não no primeiro uso: o compositor leva um instante
    /// para enxergar um teclado novo (medido na Fase 0), e a primeira tecla do jogador não pode
    /// ser a que se perde nesse instante.
    pub fn start(log: DebugLog) -> std::io::Result<Self> {
        let mut teclas = AttributeSet::<KeyCode>::new();
        for tecla in keymap::all_keys() {
            teclas.insert(tecla);
        }
        let mut device = VirtualDevice::builder()?.name(DEVICE_NAME).with_keys(&teclas)?.build()?;

        let busy = Arc::new(AtomicBool::new(false));
        let (steps, fila) = mpsc::channel::<Vec<Step>>();
        let trava = Arc::clone(&busy);
        let registro = log.clone();
        thread::Builder::new().name("gde-teclado".into()).spawn(move || {
            let mut avisou_erro = false;
            while let Ok(sequencia) = fila.recv() {
                for passo in sequencia {
                    match passo {
                        Step::Wait(tempo) => thread::sleep(tempo),
                        Step::ClearBusy => trava.store(false, Ordering::SeqCst),
                        Step::Press(tecla) | Step::Release(tecla) => {
                            let valor = i32::from(matches!(passo, Step::Press(_)));
                            let evento = InputEvent::new(EventType::KEY.0, tecla.code(), valor);
                            if let Err(err) = device.emit(&[evento]) {
                                if !avisou_erro {
                                    // Uma linha só: se o teclado virtual morreu, vai falhar sempre.
                                    registro.line(&format!("envio de tecla falhou: {err}"));
                                    avisou_erro = true;
                                }
                                trava.store(false, Ordering::SeqCst);
                                break;
                            }
                        }
                    }
                }
            }
        })?;

        log.line("teclado virtual criado (uinput)");
        Ok(Self { steps, busy, log })
    }

    fn send(&self, sequencia: Vec<Step>) -> bool {
        if self.steps.send(sequencia).is_err() {
            self.log.line("envio de tecla recusado: a linha do teclado virtual não está mais no ar");
            return false;
        }
        true
    }

    /// OMNIKEY: um `Ctrl+Alt+C` para copiar o item sob o cursor — exatamente o que o jogador
    /// faria à mão. Ação local do cliente (copiar texto), uma vez por tecla apertada.
    ///
    /// As esperas são as mesmas do app atual (8/16/28/48/58/110 ms), inclusive a soltura de trás
    /// para frente e a repetição de segurança: o jogo às vezes ignora soltura imediata.
    pub fn copy_item(&self) -> bool {
        // Tecla segurada repete o atalho: ignora enquanto a cópia anterior não terminou, senão
        // sequências sobrepostas prendem o Alt.
        if self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        let (ctrl, alt, c) = (keymap::CTRL.0, keymap::ALT.0, KeyCode::KEY_C);
        self.send(vec![
            Step::Press(ctrl),
            Step::Wait(Duration::from_millis(8)),
            Step::Press(alt),
            Step::Wait(Duration::from_millis(8)),
            Step::Press(c),
            Step::Wait(Duration::from_millis(12)),
            Step::Release(c),
            Step::Wait(Duration::from_millis(20)),
            Step::Release(alt),
            Step::Wait(Duration::from_millis(10)),
            Step::Release(ctrl),
            // Repetição de segurança. No Windows isto é condicionado ao `GetAsyncKeyState`; aqui
            // não precisa: o estado é por dispositivo, e soltar o que este teclado virtual já
            // soltou não faz nada.
            Step::Wait(Duration::from_millis(52)),
            Step::Release(alt),
            Step::Release(ctrl),
            Step::Wait(Duration::from_millis(150)),
            Step::ClearBusy,
        ])
    }

    /// Copia o item para a checagem de preço (como o Exiled Exchange 2):
    ///
    /// 1. solta as teclas do atalho que o jogador usou (o jogo não fica com tecla presa);
    /// 2. aperta `Ctrl+Alt` e toca `C`;
    /// 3. solta com um instante de atraso.
    ///
    /// `keep` mantém os modificadores que o jogador continua segurando (o modo "fecha sozinho").
    pub fn copy_item_for_price(&self, accel: &str, keep: bool) -> bool {
        let chord = Chord::parse(accel);
        let mut passos = Vec::new();

        // 1) solta as teclas do atalho: a de letra sempre, os modificadores só se não for para mantê-los.
        if let Some(chord) = &chord {
            if let Some(tecla) = keymap::code_of_chord(chord) {
                passos.push(Step::Release(tecla));
            }
            if !keep {
                if chord.meta {
                    passos.push(Step::Release(keymap::META.0));
                }
                if chord.shift {
                    passos.push(Step::Release(keymap::SHIFT.0));
                }
                if chord.alt {
                    passos.push(Step::Release(keymap::ALT.0));
                }
                if chord.ctrl {
                    passos.push(Step::Release(keymap::CTRL.0));
                }
            }
        }

        // 2) os modificadores do texto detalhado (Ctrl+Alt), sem reapertar o que o jogador segura.
        let segura = |qual: fn(&Chord) -> bool| keep && chord.as_ref().is_some_and(qual);
        let mut apertados = Vec::new();
        if !segura(|c| c.ctrl) {
            apertados.push(keymap::CTRL.0);
        }
        if !segura(|c| c.alt) {
            apertados.push(keymap::ALT.0);
        }
        for tecla in &apertados {
            passos.push(Step::Press(*tecla));
        }
        passos.push(Step::Press(KeyCode::KEY_C));
        passos.push(Step::Release(KeyCode::KEY_C));

        // 3) soltura com pequeno atraso, na ordem inversa.
        passos.push(Step::Wait(Duration::from_millis(10)));
        for tecla in apertados.iter().rev() {
            passos.push(Step::Release(*tecla));
        }
        self.send(passos)
    }

    /// MACRO DE CHAT: `Enter`, `Ctrl+V`, `Enter` — abre o chat, cola o comando que o app pôs na
    /// área de transferência e envia. Uma tecla do jogador = uma mensagem.
    ///
    /// Diferença do app atual: lá as chamadas saem uma atrás da outra, sem espera; aqui vai 5 ms
    /// entre os eventos, porque o uinput entrega tudo no mesmo instante se ninguém pedir pausa.
    pub fn chat_paste(&self) -> bool {
        let passo = Duration::from_millis(5);
        let (enter, ctrl, v) = (KeyCode::KEY_ENTER, keymap::CTRL.0, KeyCode::KEY_V);
        self.send(vec![
            Step::Press(enter),
            Step::Release(enter),
            Step::Wait(passo),
            Step::Press(ctrl),
            Step::Wait(passo),
            Step::Press(v),
            Step::Release(v),
            Step::Wait(passo),
            Step::Release(ctrl),
            Step::Wait(passo),
            Step::Press(enter),
            Step::Release(enter),
        ])
    }

    /// BUSCA DO VENDEDOR: `Ctrl+F` (foca o campo de busca) e `Ctrl+V` (cola a busca que o app pôs na área de
    /// transferência). Uma escolha do jogador = as duas teclas, uma vez.
    ///
    /// Sai numa sequência só: as esperas são de dezenas de milissegundos, e quem as conta é esta linha.
    pub fn search_paste(&self) -> bool {
        let passo = Duration::from_millis(5);
        let ctrl = keymap::CTRL.0;
        let ctrl_com = |tecla| {
            [
                Step::Press(ctrl),
                Step::Wait(passo),
                Step::Press(tecla),
                Step::Release(tecla),
                Step::Wait(passo),
                Step::Release(ctrl),
            ]
        };
        let mut passos = vec![Step::Wait(BEFORE_FIND)];
        passos.extend(ctrl_com(KeyCode::KEY_F));
        passos.push(Step::Wait(BEFORE_PASTE));
        passos.extend(ctrl_com(KeyCode::KEY_V));
        self.send(passos)
    }

    /// Devolve ao jogo **uma** tecla que o próprio jogador apertou (o ESC de hoje: toque rápido
    /// passa para o jogo, segurar abre o Guia). Não cria ação nova no jogo.
    pub fn key_tap(&self, chord: &Chord) -> bool {
        let Some(tecla) = keymap::code_of_chord(chord) else {
            self.log.line(&format!("tecla sem equivalente no kernel: {}", chord.label()));
            return false;
        };
        self.send(vec![Step::Press(tecla), Step::Release(tecla)])
    }

    /// `Ctrl` + uma tecla (o `Ctrl+F`/`Ctrl+V` da busca do vendedor), com as esperas do menu
    /// rápido de regex.
    pub fn ctrl_tap(&self, chord: &Chord) -> bool {
        let Some(tecla) = keymap::code_of_chord(chord) else {
            self.log.line(&format!("tecla sem equivalente no kernel: {}", chord.label()));
            return false;
        };
        let ctrl = keymap::CTRL.0;
        self.send(vec![
            Step::Press(ctrl),
            Step::Wait(Duration::from_millis(5)),
            Step::Press(tecla),
            Step::Release(tecla),
            Step::Wait(Duration::from_millis(5)),
            Step::Release(ctrl),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O teclado virtual precisa de `/dev/uinput` gravável; onde não há (CI, contêiner), o teste
    /// só confere que a recusa é limpa em vez de pular silenciosamente.
    #[test]
    fn criar_o_teclado_virtual_funciona_ou_recusa_sem_derrubar() {
        let dir = std::env::temp_dir().join(format!("gde-teste-kb-{}", std::process::id()));
        let log = DebugLog::new(&dir);
        match Keyboard::start(log) {
            Ok(teclado) => {
                // **Nenhuma tecla é enviada neste teste**: `cargo test` roda na sessão do jogador,
                // e injetar tecla aqui mexeria na janela que estiver na frente. Só se confere que
                // uma tecla fora da tabela é recusada (esse caminho não emite nada).
                assert!(!teclado.key_tap(&Chord { key: "mouse3".into(), ..Chord::default() }));
            }
            Err(err) => {
                assert!(
                    err.kind() == std::io::ErrorKind::PermissionDenied
                        || err.kind() == std::io::ErrorKind::NotFound,
                    "erro inesperado ao criar o teclado virtual: {err:?}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
