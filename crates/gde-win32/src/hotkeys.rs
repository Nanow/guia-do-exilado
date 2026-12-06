//! Atalhos globais pelo `RegisterHotKey`, o mesmo caminho do `globalShortcut` do Electron na 0.6.0.
//!
//! O Windows avisa quando a combinação registrada é apertada; o Guia **não lê o teclado**. Os atalhos vivem numa thread
//! só deles (o Windows entrega o `WM_HOTKEY` à fila da thread que registrou), e os pedidos chegam a ela por um canal,
//! com um [`Waker`] para acordá-la.

use std::io;
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};

use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN,
};

use crate::messages::{self, Event, Waker};

/// Uma combinação a registrar. O `id` volta no aviso de que ela foi apertada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Hotkey {
    pub id: i32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    /// O código virtual da tecla (`VK_*`).
    pub vk: u16,
    /// Segurada, a tecla avisa de novo a cada repetição do teclado. Só as setas do menu pedem isto: andar na lista.
    pub repeat: bool,
}

impl Hotkey {
    /// Os modificadores no formato do Windows. O `MOD_NOREPEAT` faz a tecla segurada avisar uma vez só: uma tecla do
    /// jogador, uma ação. Sai só com o [`Hotkey::repeat`].
    fn modifiers(&self) -> u32 {
        let mut mods = if self.repeat { 0 } else { MOD_NOREPEAT };
        if self.ctrl {
            mods |= MOD_CONTROL;
        }
        if self.alt {
            mods |= MOD_ALT;
        }
        if self.shift {
            mods |= MOD_SHIFT;
        }
        if self.win {
            mods |= MOD_WIN;
        }
        mods
    }
}

enum Command {
    /// Troca o conjunto registrado por este (vazio = nenhum). Responde quais entraram.
    Register(Vec<Hotkey>, Sender<Vec<bool>>),
    /// Registra e solta na hora cada um, para saber se outro programa já usa a combinação. Responde quais estão livres.
    Probe(Vec<Hotkey>, Sender<Vec<bool>>),
}

fn register(key: &Hotkey) -> bool {
    // SAFETY: registra na fila desta thread (janela nula), sem ponteiros; uma combinação já usada só faz a função falhar.
    unsafe { RegisterHotKey(ptr::null_mut(), key.id, key.modifiers(), u32::from(key.vk)) != 0 }
}

fn unregister(id: i32) {
    // SAFETY: solta um registro desta thread pelo número; um número que não está registrado só faz a função falhar.
    unsafe { UnregisterHotKey(ptr::null_mut(), id) };
}

/// A thread dos atalhos. Soltar isto solta todos os atalhos e acaba com a thread.
pub struct HotkeyThread {
    commands: Sender<Command>,
    waker: Waker,
}

impl HotkeyThread {
    /// Sobe a thread. `on_press` recebe o `id` de cada combinação apertada, na thread dos atalhos: tem de voltar logo.
    pub fn spawn(on_press: impl Fn(i32) + Send + 'static) -> io::Result<Self> {
        let (commands, inbox) = mpsc::channel::<Command>();
        let (ready, waker) = mpsc::channel();
        std::thread::Builder::new().name("gde-atalhos-windows".into()).spawn(move || {
            let _ = ready.send(messages::prepare());
            serve(&inbox, &on_press);
        })?;
        let waker = waker.recv().map_err(|_| io::Error::other("a thread dos atalhos não subiu"))?;
        Ok(Self { commands, waker })
    }

    fn ask(&self, command: impl FnOnce(Sender<Vec<bool>>) -> Command) -> Option<Vec<bool>> {
        let (reply, answer) = mpsc::channel();
        self.commands.send(command(reply)).ok()?;
        self.waker.wake();
        answer.recv().ok()
    }

    /// Troca o conjunto registrado. Devolve, na ordem, quais combinações o Windows aceitou.
    pub fn register(&self, keys: Vec<Hotkey>) -> Vec<bool> {
        let count = keys.len();
        self.ask(|reply| Command::Register(keys, reply)).unwrap_or_else(|| vec![false; count])
    }

    /// Quais combinações estão livres (nenhum outro programa as registrou). Solta todas logo depois.
    pub fn probe(&self, keys: Vec<Hotkey>) -> Vec<bool> {
        let count = keys.len();
        self.ask(|reply| Command::Probe(keys, reply)).unwrap_or_else(|| vec![false; count])
    }
}

impl Drop for HotkeyThread {
    fn drop(&mut self) {
        self.waker.quit();
    }
}

/// O laço da thread dos atalhos.
fn serve(inbox: &Receiver<Command>, on_press: &dyn Fn(i32)) {
    let mut registered: Vec<i32> = Vec::new();
    messages::run(|event| match event {
        Event::Hotkey(id) => on_press(id),
        Event::Wake => {
            while let Ok(command) = inbox.try_recv() {
                match command {
                    Command::Register(keys, reply) => {
                        for id in registered.drain(..) {
                            unregister(id);
                        }
                        let accepted: Vec<bool> = keys.iter().map(register).collect();
                        registered = keys.iter().zip(&accepted).filter(|(_, ok)| **ok).map(|(key, _)| key.id).collect();
                        let _ = reply.send(accepted);
                    }
                    Command::Probe(keys, reply) => {
                        let free = keys
                            .iter()
                            .map(|key| {
                                let ok = register(key);
                                if ok {
                                    unregister(key.id);
                                }
                                ok
                            })
                            .collect();
                        let _ = reply.send(free);
                    }
                }
            }
        }
    });
    for id in registered {
        unregister(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uma combinação que ninguém usa, para o teste não brigar com os atalhos do jogador.
    const RARA: Hotkey = Hotkey { id: 7, ctrl: true, alt: true, shift: true, win: false, vk: 0x87, repeat: false };

    #[test]
    fn registra_solta_e_a_segunda_vez_na_mesma_combinacao_e_recusada() {
        let primeira = HotkeyThread::spawn(|_| {}).unwrap();
        let segunda = HotkeyThread::spawn(|_| {}).unwrap();
        assert_eq!(primeira.probe(vec![RARA]), vec![true], "F24 com Ctrl+Alt+Shift está livre");
        assert_eq!(primeira.register(vec![RARA]), vec![true]);
        // Outra thread não registra o que a primeira já tem: é assim que se acha o atalho de outro programa.
        assert_eq!(segunda.probe(vec![Hotkey { id: 8, ..RARA }]), vec![false]);
        assert_eq!(primeira.register(Vec::new()), Vec::<bool>::new());
        assert_eq!(segunda.probe(vec![Hotkey { id: 8, ..RARA }]), vec![true], "soltou");
    }

    #[test]
    fn os_modificadores_levam_o_sem_repeticao_a_nao_ser_que_a_tecla_repita() {
        assert_eq!(Hotkey::default().modifiers(), MOD_NOREPEAT);
        assert_eq!(RARA.modifiers(), MOD_NOREPEAT | MOD_CONTROL | MOD_ALT | MOD_SHIFT);
        assert_eq!(Hotkey { repeat: true, ..RARA }.modifiers(), MOD_CONTROL | MOD_ALT | MOD_SHIFT, "a seta do menu");
    }
}
