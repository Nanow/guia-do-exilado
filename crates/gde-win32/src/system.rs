//! O resto do sistema: monitores, o contador de cópias da área de transferência, tocar um WAV e ler um texto do registro
//! do usuário (a pasta da Steam) e o tamanho do ícone da bandeja.

use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, HMONITOR, MONITORINFO, MONITORINFOEXW,
    MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY,
};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_FILENAME, SND_NODEFAULT, SND_SYNC};
use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
use windows_sys::Win32::System::DataExchange::{GetClipboardOwner, GetClipboardSequenceNumber};
use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForSystem, GetSystemMetricsForDpi, SetThreadDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, MDT_EFFECTIVE_DPI,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SM_CXSMICON;

use crate::window::Bounds;

/// Um monitor: o nome que o Windows dá (`\\.\DISPLAY1`) e o retângulo, em pixels da área de trabalho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Monitor {
    pub name: String,
    pub bounds: Bounds,
}

fn monitor_info(monitor: HMONITOR) -> Option<Monitor> {
    if monitor.is_null() {
        return None;
    }
    let empty = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut info = MONITORINFOEXW {
        monitorInfo: MONITORINFO {
            cbSize: size_of::<MONITORINFOEXW>() as u32,
            rcMonitor: empty,
            rcWork: empty,
            dwFlags: 0,
        },
        szDevice: [0; 32],
    };
    // SAFETY: `info` é local, do tipo estendido, com o `cbSize` dele: é o que diz ao Windows que cabe o nome do monitor.
    let ok = unsafe { GetMonitorInfoW(monitor, (&mut info as *mut MONITORINFOEXW).cast()) } != 0;
    if !ok {
        return None;
    }
    let len = info.szDevice.iter().position(|&c| c == 0).unwrap_or(info.szDevice.len());
    Some(Monitor { name: crate::from_wide(&info.szDevice, len), bounds: Bounds::from_rect(&info.monitorInfo.rcMonitor) })
}

/// O monitor onde a janela está (o mais perto, se ela estiver entre dois).
pub fn monitor_of(window: isize) -> Option<Monitor> {
    // SAFETY: só consulta; uma janela inválida devolve o monitor mais próximo da origem, que também é um monitor.
    let monitor = unsafe { MonitorFromWindow(window as windows_sys::Win32::Foundation::HWND, MONITOR_DEFAULTTONEAREST) };
    monitor_info(monitor)
}

/// A escala de tela que o jogador escolheu no Windows para o monitor deste ponto (1,0 = 100%, 1,5 = 150%). Só vale num
/// processo que enxerga os pixels de verdade (o da biblioteca de janelas enxerga): nos outros, o Windows responde 1,0.
pub fn scale_at(x: i32, y: i32) -> f32 {
    // SAFETY: só consulta, sem ponteiro; um ponto fora de qualquer monitor dá o mais próximo.
    let monitor = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dpi_x, mut dpi_y) = (0u32, 0u32);
    // SAFETY: as duas saídas são variáveis locais que vivem durante a chamada; a função só escreve nelas.
    let ok = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } == 0;
    if !ok || dpi_x == 0 {
        return 1.0;
    }
    dpi_x as f32 / 96.0
}

/// O monitor principal.
pub fn primary_monitor() -> Option<Monitor> {
    // SAFETY: só consulta, sem ponteiro; a origem está sempre no monitor principal.
    let monitor = unsafe { MonitorFromPoint(POINT { x: 0, y: 0 }, MONITOR_DEFAULTTOPRIMARY) };
    monitor_info(monitor)
}

/// O número que o Windows soma a cada cópia, em qualquer programa (`GetClipboardSequenceNumber`). Só conta: nada do que
/// foi copiado vem junto.
pub fn clipboard_sequence() -> u32 {
    // SAFETY: sem argumentos.
    unsafe { GetClipboardSequenceNumber() }
}

/// O processo de quem copiou por último (o dono da área de transferência). Só o número do processo, tirado da janela
/// dona: nada do que foi copiado, e nenhum processo é aberto. `None` quando ninguém é dono (área vazia, ou quem copiou
/// já fechou).
pub fn clipboard_owner_pid() -> Option<u32> {
    // SAFETY: sem argumentos; devolve a janela dona ou nulo.
    let owner = unsafe { GetClipboardOwner() };
    if owner.is_null() {
        return None;
    }
    Some(crate::window::pid_of(owner)).filter(|&pid| pid != 0)
}

/// Faz esta thread enxergar os pixels de verdade de cada monitor (`PER_MONITOR_AWARE_V2`). A bandeja nasce antes da janela
/// principal, que é quem liga isso para o processo: sem esta linha, o ícone e o menu dela sairiam borrados numa tela com
/// escala acima de 100%. `false` quando o Windows recusou (versão antiga): fica como estava.
pub fn make_thread_dpi_aware() -> bool {
    // SAFETY: muda só o contexto de DPI desta thread; o contexto antigo volta e não é usado.
    !unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null()
}

/// O lado, em pixels, do ícone pequeno (o da bandeja) na escala do sistema: 16 a 100%, 24 a 150%, 32 a 200%.
pub fn small_icon_size() -> u32 {
    // SAFETY: sem argumentos.
    let dpi = unsafe { GetDpiForSystem() };
    // SAFETY: só consulta uma medida do sistema.
    let size = unsafe { GetSystemMetricsForDpi(SM_CXSMICON, dpi) };
    u32::try_from(size).ok().filter(|&lado| lado > 0).unwrap_or(16)
}

/// Toca um WAV e **espera acabar** (quem chama faz isso numa thread). `false` quando o Windows não conseguiu tocar.
pub fn play_wav(file: &Path) -> bool {
    let Some(text) = file.to_str() else { return false };
    let file = crate::wide(text);
    // SAFETY: o caminho termina em zero e vive durante a chamada, que é síncrona; sem módulo, porque é um arquivo. O
    // `SND_NODEFAULT` impede o som padrão do Windows quando o arquivo falha.
    unsafe { PlaySoundW(file.as_ptr(), ptr::null_mut(), SND_FILENAME | SND_NODEFAULT | SND_SYNC) != 0 }
}

/// Os tipos de unidade que o `GetDriveTypeW` devolve (os valores da documentação): pendrive e disco.
const DRIVE_REMOVABLE: u32 = 2;
const DRIVE_FIXED: u32 = 3;

/// As unidades locais (`C:\`, `D:\`...): discos e pendrives, sem as de rede nem as de CD. Uma unidade de rede
/// desconectada podia travar a busca do `Client.txt` da 0.6.0 por vários segundos.
pub fn local_drives() -> Vec<String> {
    // SAFETY: sem argumentos; devolve um bit por letra de unidade.
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|bit| mask & (1 << bit) != 0)
        .map(|bit| format!("{}:\\", char::from(b'A' + bit)))
        .filter(|root| {
            let wide = crate::wide(root);
            // SAFETY: o nome termina em zero e vive durante a chamada; só consulta o tipo da unidade.
            let kind = unsafe { GetDriveTypeW(wide.as_ptr()) };
            kind == DRIVE_FIXED || kind == DRIVE_REMOVABLE
        })
        .collect()
}

/// Um texto do registro do usuário (`HKEY_CURRENT_USER`). `None` quando a chave ou o valor não existem.
pub fn user_registry_text(key: &str, value: &str) -> Option<String> {
    let key = crate::wide(key);
    let value = crate::wide(value);
    let mut buffer = vec![0u16; 1024];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: os dois nomes terminam em zero; o destino tem `bytes` bytes, informados na chamada, e o Windows devolve em
    // `bytes` quantos usou. O tipo do valor não é pedido.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (bytes as usize / 2).saturating_sub(1);
    Some(crate::from_wide(&buffer, len)).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_monitor_principal_tem_tamanho_e_nome() {
        // Sem área de trabalho (serviço da CI) não há monitor: aí não há o que cobrar.
        if let Some(monitor) = primary_monitor() {
            assert!(monitor.bounds.width > 0 && monitor.bounds.height > 0, "{monitor:?}");
            assert!(monitor.name.starts_with("\\\\.\\"), "{monitor:?}");
        }
    }

    #[test]
    fn chave_que_nao_existe_no_registro_nao_tem_texto() {
        assert_eq!(user_registry_text("Software\\GuiaDoExiladoChaveQueNaoExiste", "x"), None);
        let _ = clipboard_sequence();
        // Só o número do processo de quem copiou: o teste não lê a área de transferência do jogador.
        assert_ne!(clipboard_owner_pid(), Some(0));
        assert!((16..=256).contains(&small_icon_size()));
        assert!(scale_at(0, 0) >= 1.0, "a escala do Windows vai de 100% para cima");
        assert!(local_drives().iter().any(|unidade| unidade == "C:\\"), "o disco do sistema é local");
    }

    #[test]
    fn arquivo_que_nao_existe_nao_toca_nada() {
        assert!(!play_wav(Path::new("C:\\nao-existe\\guia-do-exilado.wav")));
    }
}
