//! A exceção documentada do `OpenProcess` (`docs/POLITICAS_GGG.md`, "A exceção do `OpenProcess`"): o nome do executável
//! dono de uma janela, como último recurso para reconhecer o jogo, e o bit de elevação do token, para avisar quando o jogo
//! roda como administrador e o Guia não.
//!
//! As duas abrem o processo com o direito mínimo (`PROCESS_QUERY_LIMITED_INFORMATION`, o do Gerenciador de Tarefas), não
//! leem nem escrevem memória, e fecham o handle na hora. Quem chama guarda o resultado (uma consulta por processo).

use std::ptr;

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION,
};

/// Um handle que fecha sozinho.
struct Owned(HANDLE);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: o handle foi aberto por este módulo, não foi fechado antes e não é usado depois daqui.
            unsafe { CloseHandle(self.0) };
        }
    }
}

/// Abre o processo só para consulta. `None` quando o Windows recusa (processo protegido, ou mais privilegiado).
fn open_limited(pid: u32) -> Option<Owned> {
    if pid == 0 {
        return None;
    }
    // SAFETY: pede só o direito de consulta limitada, sem herança; o resultado nulo é tratado.
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    (!handle.is_null()).then_some(Owned(handle))
}

/// O caminho inteiro do executável de um processo (`C:\...\PathOfExileSteam.exe`).
pub fn image_path(pid: u32) -> Option<String> {
    let process = open_limited(pid)?;
    let mut buffer = vec![0u16; 1024];
    let mut size = buffer.len() as u32;
    // SAFETY: o buffer tem `size` posições, informadas na chamada; o Windows devolve em `size` quantas usou.
    let ok = unsafe { QueryFullProcessImageNameW(process.0, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size) } != 0;
    ok.then(|| crate::from_wide(&buffer, size as usize))
}

/// O que se sabe da elevação de um processo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elevation {
    /// Roda como administrador.
    Elevated,
    /// Roda como usuário comum.
    Normal,
    /// O processo abriu, mas o token foi recusado: sinal de processo mais privilegiado que o Guia (a regra da 0.6.0).
    TokenDenied,
    /// Nem o processo abriu (ele fechou, ou é protegido): não dá para dizer.
    Unknown,
}

fn token_elevation(process: HANDLE) -> Option<bool> {
    let mut token: HANDLE = ptr::null_mut();
    // SAFETY: `token` é local; pede só `TOKEN_QUERY`. O handle do processo vale durante a chamada.
    let opened = unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) } != 0;
    if !opened || token.is_null() {
        return None;
    }
    let token = Owned(token);
    let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
    let mut returned = 0u32;
    // SAFETY: o destino é uma `TOKEN_ELEVATION` local, com o tamanho exato informado; `returned` também é local.
    let ok = unsafe {
        GetTokenInformation(
            token.0,
            TokenElevation,
            (&mut elevation as *mut TOKEN_ELEVATION).cast(),
            size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        )
    } != 0;
    ok.then_some(elevation.TokenIsElevated != 0)
}

/// O Guia roda como administrador? `None` quando não deu para ler.
pub fn self_elevated() -> Option<bool> {
    // SAFETY: devolve o pseudo-handle do próprio processo, que não precisa ser fechado.
    let me = unsafe { GetCurrentProcess() };
    token_elevation(me)
}

/// A elevação de outro processo (o do jogo, achado pela janela).
pub fn elevation(pid: u32) -> Elevation {
    let Some(process) = open_limited(pid) else { return Elevation::Unknown };
    match token_elevation(process.0) {
        Some(true) => Elevation::Elevated,
        Some(false) => Elevation::Normal,
        None => Elevation::TokenDenied,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_proprio_processo_tem_executavel_e_elevacao() {
        let eu = std::process::id();
        let caminho = image_path(eu).expect("o próprio executável sempre abre");
        assert!(caminho.to_ascii_lowercase().ends_with(".exe"), "{caminho}");
        assert!(self_elevated().is_some());
        assert!(matches!(elevation(eu), Elevation::Elevated | Elevation::Normal));
    }

    #[test]
    fn processo_que_nao_existe_nao_abre() {
        assert_eq!(image_path(0), None);
        assert_eq!(elevation(0), Elevation::Unknown);
    }
}
