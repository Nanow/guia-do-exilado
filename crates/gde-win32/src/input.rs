//! Teclado e mouse: mandar uma tecla (`SendInput`), saber se uma tecla está apertada agora (`GetAsyncKeyState`), onde
//! está o mouse e há quanto tempo o jogador não mexe em nada.
//!
//! Nenhuma tecla é lida aqui: o estado de uma tecla é uma pergunta pontual ("o ESC continua apertado?"), feita só por quem
//! precisa, e nada é guardado.

use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetLastInputInfo, MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, LASTINPUTINFO, MAPVK_VK_TO_VSC, VK_LBUTTON, VK_RBUTTON,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SM_SWAPBUTTON};

/// As teclas que o Windows marca como "estendidas" (as setas e o bloco de navegação, fora do teclado numérico): sem a
/// marca, o jogo as leria como as do teclado numérico.
fn extended(vk: u16) -> bool {
    matches!(vk, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0x6F | 0x90 | 0xA3 | 0xA5)
}

/// Aperta (`up = false`) ou solta uma tecla, com o código virtual **e** o scancode, como um teclado de verdade (o `kb()`
/// da 0.6.0). O scancode é pedido ao Windows na hora, porque depende do layout do teclado do jogador.
pub fn send_key(vk: u16, up: bool) -> bool {
    // SAFETY: só traduz um número em outro, sem ponteiro.
    let scan = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_VSC) } & 0xff;
    let mut flags = if up { KEYEVENTF_KEYUP } else { 0 };
    if extended(vk) {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: scan as u16, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    // SAFETY: um `INPUT` local, com o tamanho exato da estrutura; o Windows só lê dele.
    let sent = unsafe { SendInput(1, &input, size_of::<INPUT>() as i32) };
    sent == 1
}

/// A tecla está apertada agora? Só pergunta: a tecla não é capturada nem bloqueada, o jogo a recebe normalmente.
pub fn key_down(vk: u16) -> bool {
    // SAFETY: só lê o estado de uma tecla, sem ponteiro.
    let state = unsafe { GetAsyncKeyState(i32::from(vk)) };
    state as u16 & 0x8000 != 0
}

/// O botão principal do mouse está apertado agora? É o esquerdo, ou o direito para quem trocou os dois nas configurações
/// do Windows (o [`key_down`] olha o botão físico). Só pergunta, como o [`key_down`]: o clique segue para quem ele ia.
pub fn primary_button_down() -> bool {
    // SAFETY: só lê um número do sistema, sem ponteiro.
    let swapped = unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0;
    key_down(if swapped { VK_RBUTTON } else { VK_LBUTTON })
}

/// Onde o mouse está, em pixels da área de trabalho.
pub fn cursor() -> Option<(i32, i32)> {
    let mut point = POINT { x: 0, y: 0 };
    // SAFETY: `point` é local; a função só escreve nele.
    let ok = unsafe { GetCursorPos(&mut point) } != 0;
    ok.then_some((point.x, point.y))
}

/// Milissegundos desde a última tecla ou o último movimento do mouse, em qualquer programa. Só o tempo: nada diz qual tecla.
pub fn idle_millis() -> Option<u32> {
    let mut info = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: `info` é local, com o `cbSize` preenchido como a função pede.
    let ok = unsafe { GetLastInputInfo(&mut info) } != 0;
    if !ok {
        return None;
    }
    // SAFETY: sem argumentos; o contador dá a volta a cada ~49 dias, por isso a subtração com volta.
    let now = unsafe { GetTickCount() };
    Some(now.wrapping_sub(info.dwTime))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Nenhum teste manda tecla**: `cargo test` roda na sessão do jogador, e a tecla iria para a janela da frente.
    #[test]
    fn as_perguntas_respondem_sem_mandar_tecla() {
        let _ = key_down(0x1B);
        let _ = primary_button_down();
        if let Some(parado) = idle_millis() {
            assert!(parado < u32::MAX);
        }
        let _ = cursor();
    }

    #[test]
    fn as_setas_sao_estendidas_e_as_letras_nao() {
        assert!(extended(0x25) && extended(0x28) && extended(0x2E));
        assert!(!extended(0x43) && !extended(0x11) && !extended(0x0D));
    }
}
