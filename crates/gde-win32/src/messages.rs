//! A fila de mensagens de uma thread: o laço que o Windows pede para entregar atalhos (`WM_HOTKEY`) e os cliques no ícone
//! da bandeja, e o jeito de acordar esse laço de outra thread.

use std::ptr;

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetMessageW, PeekMessageW, PostThreadMessageW, TranslateMessage, MSG, PM_NOREMOVE, WM_APP,
    WM_HOTKEY, WM_QUIT,
};

/// A mensagem que acorda o laço para ele olhar os pedidos novos.
const WAKE: u32 = WM_APP + 1;

/// Acorda o laço de uma thread, de qualquer outra. Copiável: é só o número da thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Waker {
    thread: u32,
}

impl Waker {
    /// Avisa o laço que há pedido novo. `false` quando a thread não existe mais.
    pub fn wake(&self) -> bool {
        // SAFETY: só põe uma mensagem sem ponteiros na fila de outra thread; uma thread que acabou faz a função falhar.
        unsafe { PostThreadMessageW(self.thread, WAKE, 0, 0) != 0 }
    }

    /// Pede para o laço acabar.
    pub fn quit(&self) -> bool {
        // SAFETY: como em `wake`, com a mensagem de saída.
        unsafe { PostThreadMessageW(self.thread, WM_QUIT, 0, 0) != 0 }
    }
}

fn empty_message() -> MSG {
    MSG {
        hwnd: ptr::null_mut(),
        message: 0,
        wParam: 0,
        lParam: 0,
        time: 0,
        pt: windows_sys::Win32::Foundation::POINT { x: 0, y: 0 },
    }
}

/// Cria a fila desta thread (o Windows só a cria no primeiro pedido) e devolve quem a acorda. Tem de ser chamada na
/// própria thread do laço, antes de entregar o [`Waker`] a outra.
pub fn prepare() -> Waker {
    let mut message = empty_message();
    // SAFETY: `message` é local; olhar a fila sem tirar nada só obriga o Windows a criá-la.
    unsafe { PeekMessageW(&mut message, ptr::null_mut::<core::ffi::c_void>() as HWND, 0, 0, PM_NOREMOVE) };
    // SAFETY: sem argumentos.
    let thread = unsafe { GetCurrentThreadId() };
    Waker { thread }
}

/// O que chegou à fila.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Um [`Waker::wake`]: há pedido novo.
    Wake,
    /// Um atalho registrado nesta thread disparou (o `id` dele).
    Hotkey(i32),
}

/// O laço da fila: entrega cada mensagem às janelas desta thread (o ícone da bandeja tem uma) e chama `on_event` com as que
/// são para quem chamou. Volta com o [`Waker::quit`].
pub fn run(mut on_event: impl FnMut(Event)) {
    let mut message = empty_message();
    loop {
        // SAFETY: `message` é local; o filtro nulo pega as mensagens da thread e as das janelas dela.
        let got = unsafe { GetMessageW(&mut message, ptr::null_mut(), 0, 0) };
        // 0 é o `WM_QUIT`; -1, erro (fila que não existe mais).
        if got == 0 || got == -1 {
            return;
        }
        match message.message {
            WAKE if message.hwnd.is_null() => on_event(Event::Wake),
            WM_HOTKEY if message.hwnd.is_null() => on_event(Event::Hotkey(message.wParam as i32)),
            _ => {
                // SAFETY: a mensagem acabou de vir do `GetMessageW` e é passada como está.
                unsafe { TranslateMessage(&message) };
                // SAFETY: idem; quem trata é a janela dona dela, desta thread.
                unsafe { DispatchMessageW(&message) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_laco_acorda_com_o_pedido_e_acaba_com_a_saida() {
        let (tx, rx) = std::sync::mpsc::channel();
        let linha = std::thread::spawn(move || {
            let waker = prepare();
            tx.send(waker).unwrap();
            let mut acordou = 0;
            run(|evento| {
                if evento == Event::Wake {
                    acordou += 1;
                }
            });
            acordou
        });
        let waker = rx.recv().unwrap();
        assert!(waker.wake());
        assert!(waker.wake());
        assert!(waker.quit());
        assert_eq!(linha.join().unwrap(), 2);
    }
}
