//! Envio de tecla ao jogo pelo `SendInput` (no `gde-win32`), com o código virtual e o scancode.
//!
//! Porte de `sendAdvancedCopy()`, `copyItemForPrice()`, `sendChatPaste()` e `sendCtrlTap()` do `electron/win32.cjs`, com
//! as mesmas sequências e esperas do teclado virtual do Linux (`linux::keyboard`). As regras não mudam: **uma tecla do
//! jogador = uma ação**, sempre com o PoE 2 em foco (quem confere é o [`super::WindowsPlatform`]), e nada que o jogador
//! não pediu.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::keys::Chord;
use crate::log::DebugLog;
use crate::vk;

/// As esperas da busca do vendedor, as do app em Electron (testadas pelo autor no jogo em 30/11/2026).
const BEFORE_FIND: Duration = Duration::from_millis(15);
const BEFORE_PASTE: Duration = Duration::from_millis(45);

const VK_C: u16 = 0x43;
const VK_F: u16 = 0x46;
const VK_V: u16 = 0x56;
const VK_RETURN: u16 = 0x0D;

/// Um passo da sequência de teclas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    Press(u16),
    Release(u16),
    /// Solta só se o jogador não estiver segurando a tecla (a repetição de segurança da 0.6.0).
    ReleaseIfUp(u16),
    Wait(Duration),
    /// Libera a trava da omnikey (a tecla segurada repete o atalho).
    ClearBusy,
}

/// A linha que manda as teclas, uma sequência por vez.
pub struct Keyboard {
    steps: Sender<Vec<Step>>,
    busy: Arc<AtomicBool>,
    log: DebugLog,
}

impl Keyboard {
    pub fn start(log: DebugLog) -> std::io::Result<Self> {
        let busy = Arc::new(AtomicBool::new(false));
        let (steps, fila) = mpsc::channel::<Vec<Step>>();
        let trava = Arc::clone(&busy);
        let registro = log.clone();
        thread::Builder::new().name("gde-teclado".into()).spawn(move || {
            let mut avisou_erro = false;
            while let Ok(sequencia) = fila.recv() {
                for passo in sequencia {
                    let enviado = match passo {
                        Step::Wait(tempo) => {
                            thread::sleep(tempo);
                            true
                        }
                        Step::ClearBusy => {
                            trava.store(false, Ordering::SeqCst);
                            true
                        }
                        Step::Press(tecla) => gde_win32::input::send_key(tecla, false),
                        Step::Release(tecla) => gde_win32::input::send_key(tecla, true),
                        Step::ReleaseIfUp(tecla) => {
                            gde_win32::input::key_down(tecla) || gde_win32::input::send_key(tecla, true)
                        }
                    };
                    if !enviado && !avisou_erro {
                        // O Windows recusa o envio para uma janela com mais permissão (o jogo como administrador).
                        registro.line("envio de tecla recusado pelo Windows (o jogo roda como administrador?)");
                        avisou_erro = true;
                    }
                }
            }
        })?;
        Ok(Self { steps, busy, log })
    }

    fn send(&self, sequencia: Vec<Step>) -> bool {
        if self.steps.send(sequencia).is_err() {
            self.log.line("envio de tecla recusado: a linha do teclado não está mais no ar");
            return false;
        }
        true
    }

    /// OMNIKEY: um `Ctrl+Alt+C`, com as esperas da 0.6.0 (8/16/28/48/58/110 ms) e a repetição de segurança, que só
    /// solta o que o jogador não estiver segurando.
    pub fn copy_item(&self) -> bool {
        if self.busy.swap(true, Ordering::SeqCst) {
            return false;
        }
        self.send(copy_item_steps())
    }

    /// Copia o item para a checagem de preço, soltando antes as teclas do atalho que o jogador usou.
    pub fn copy_item_for_price(&self, accel: &str, keep: bool) -> bool {
        self.send(price_steps(Chord::parse(accel).as_ref(), keep))
    }

    /// MACRO DE CHAT: `Enter`, `Ctrl+V`, `Enter`.
    pub fn chat_paste(&self) -> bool {
        self.send(chat_steps())
    }

    /// BUSCA DO VENDEDOR: `Ctrl+F` e `Ctrl+V`.
    pub fn search_paste(&self) -> bool {
        self.send(search_steps())
    }
}

pub(crate) fn copy_item_steps() -> Vec<Step> {
    let ms = Duration::from_millis;
    vec![
        Step::Press(vk::CTRL),
        Step::Wait(ms(8)),
        Step::Press(vk::ALT),
        Step::Wait(ms(8)),
        Step::Press(VK_C),
        Step::Wait(ms(12)),
        Step::Release(VK_C),
        Step::Wait(ms(20)),
        Step::Release(vk::ALT),
        Step::Wait(ms(10)),
        Step::Release(vk::CTRL),
        Step::Wait(ms(52)),
        Step::ReleaseIfUp(vk::ALT),
        Step::ReleaseIfUp(vk::CTRL),
        Step::Wait(ms(150)),
        Step::ClearBusy,
    ]
}
/// Primeiro solta as teclas do atalho (a de letra sempre, os modificadores só sem `keep`); depois aperta `Ctrl+Alt` (sem
/// reapertar o que o jogador segura) e toca `C`; por fim solta, com 10 ms de atraso, na ordem inversa.
pub(crate) fn price_steps(chord: Option<&Chord>, keep: bool) -> Vec<Step> {
    let mut passos = Vec::new();
    if let Some(chord) = chord {
        if let Some(tecla) = vk::vk_of_chord(chord) {
            passos.push(Step::Release(tecla));
        }
        if !keep {
            for (on, tecla) in [(chord.meta, vk::META), (chord.shift, vk::SHIFT), (chord.alt, vk::ALT), (chord.ctrl, vk::CTRL)]
            {
                if on {
                    passos.push(Step::Release(tecla));
                }
            }
        }
    }
    let segura = |qual: fn(&Chord) -> bool| keep && chord.is_some_and(qual);
    let mut apertados = Vec::new();
    if !segura(|c| c.ctrl) {
        apertados.push(vk::CTRL);
    }
    if !segura(|c| c.alt) {
        apertados.push(vk::ALT);
    }
    passos.extend(apertados.iter().map(|&tecla| Step::Press(tecla)));
    passos.push(Step::Press(VK_C));
    passos.push(Step::Release(VK_C));
    passos.push(Step::Wait(Duration::from_millis(10)));
    passos.extend(apertados.iter().rev().map(|&tecla| Step::Release(tecla)));
    passos
}

pub(crate) fn chat_steps() -> Vec<Step> {
    let passo = Duration::from_millis(5);
    vec![
        Step::Press(VK_RETURN),
        Step::Release(VK_RETURN),
        Step::Wait(passo),
        Step::Press(vk::CTRL),
        Step::Wait(passo),
        Step::Press(VK_V),
        Step::Release(VK_V),
        Step::Wait(passo),
        Step::Release(vk::CTRL),
        Step::Wait(passo),
        Step::Press(VK_RETURN),
        Step::Release(VK_RETURN),
    ]
}

pub(crate) fn search_steps() -> Vec<Step> {
    let passo = Duration::from_millis(5);
    let ctrl_com = |tecla| {
        [
            Step::Press(vk::CTRL),
            Step::Wait(passo),
            Step::Press(tecla),
            Step::Release(tecla),
            Step::Wait(passo),
            Step::Release(vk::CTRL),
        ]
    };
    let mut passos = vec![Step::Wait(BEFORE_FIND)];
    passos.extend(ctrl_com(VK_F));
    passos.push(Step::Wait(BEFORE_PASTE));
    passos.extend(ctrl_com(VK_V));
    passos
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Só se confere a sequência: **nenhum teste manda tecla** (iria para a janela da frente).
    #[test]
    fn a_copia_do_preco_solta_o_atalho_e_nao_reaperta_o_que_o_jogador_segura() {
        let atalho = Chord::parse("Ctrl+D").unwrap();
        let passos = price_steps(Some(&atalho), true);
        assert_eq!(passos[0], Step::Release(0x44), "solta o D do atalho");
        assert!(!passos.contains(&Step::Press(vk::CTRL)), "o Ctrl o jogador continua segurando");
        assert!(passos.contains(&Step::Press(vk::ALT)));
        let sem_manter = price_steps(Some(&atalho), false);
        assert!(sem_manter.contains(&Step::Release(vk::CTRL)) && sem_manter.contains(&Step::Press(vk::CTRL)));
    }

    #[test]
    fn a_omnikey_solta_tudo_o_que_apertou_e_libera_a_trava() {
        let passos = copy_item_steps();
        for tecla in [vk::CTRL, vk::ALT, VK_C] {
            assert!(passos.contains(&Step::Press(tecla)) && passos.contains(&Step::Release(tecla)), "{tecla:#x}");
        }
        assert_eq!(passos.last(), Some(&Step::ClearBusy));
    }

    #[test]
    fn a_macro_e_a_busca_terminam_com_o_ctrl_solto() {
        for passos in [chat_steps(), search_steps()] {
            let apertos = passos.iter().filter(|p| **p == Step::Press(vk::CTRL)).count();
            let solturas = passos.iter().filter(|p| **p == Step::Release(vk::CTRL)).count();
            assert_eq!(apertos, solturas);
        }
    }
}
