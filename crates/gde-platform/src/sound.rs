//! O aviso sonoro dos alarmes. Porte do `beep()` do `tools.service.ts`, que tocava pelo navegador embutido.
//!
//! O som é um WAV pronto (`gde_core::tools::chime_wav`), entregue ao sistema ([`crate::os`]): no Linux, ao programa de
//! som que ele tiver — `pw-play` (PipeWire), `paplay` (PulseAudio) ou `aplay` (ALSA), nessa ordem. Assim o app não leva
//! biblioteca de áudio nenhuma, e quem fala com a placa de som é o sistema. Nunca espera o som acabar.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

/// A pasta do WAV: a do usuário, que só ele lê (`$XDG_RUNTIME_DIR`), ou a temporária do sistema onde não houver uma.
/// No `/tmp`, que todos os usuários veem, outro usuário poderia preparar o nome antes do app.
fn wav_dir(runtime: Option<OsString>) -> PathBuf {
    runtime
        .map(PathBuf::from)
        .filter(|pasta| pasta.is_absolute() && pasta.is_dir())
        .unwrap_or_else(std::env::temp_dir)
}

/// Onde o WAV fica enquanto toca: um arquivo por toque, com o número do processo e a conta dos toques. Dois Guias
/// abertos não pisam um no outro, e um toque não regrava o arquivo que o anterior ainda está tocando.
fn wav_path() -> PathBuf {
    static TOQUES: AtomicU32 = AtomicU32::new(0);
    let toque = TOQUES.fetch_add(1, Ordering::Relaxed);
    wav_dir(std::env::var_os("XDG_RUNTIME_DIR"))
        .join(format!("guia-do-exilado-aviso-{}-{toque}.wav", std::process::id()))
}

/// Toca o som. `Err` quando nenhum programa de som existe ou o arquivo não pôde ser escrito. O arquivo é apagado quando
/// o programa de som acaba, ou na hora, se ele nem começou (antes, ficava um por Guia aberto no `/tmp`).
pub fn play_wav(bytes: &[u8]) -> io::Result<()> {
    let file = wav_path();
    let tocado = file.clone();
    let played = std::fs::write(&file, bytes).and_then(|()| {
        crate::os::programs::play_file(&file, move || {
            let _ = std::fs::remove_file(tocado);
        })
    });
    if played.is_err() {
        let _ = std::fs::remove_file(&file);
    }
    played
}

#[cfg(test)]
mod tests {
    use super::*;

    /// O arquivo é do processo: o nome leva o número dele. Nenhum teste toca som de verdade.
    #[test]
    fn o_arquivo_do_aviso_e_deste_processo() {
        let file = wav_path();
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.contains(&std::process::id().to_string()), "{name}");
        assert!(name.ends_with(".wav"));
        assert_ne!(wav_path(), file, "cada toque tem o seu arquivo");
    }

    /// A pasta do usuário quando ela existe; a temporária quando falta, é relativa ou não existe.
    #[test]
    fn o_aviso_vai_para_a_pasta_do_usuario() {
        let do_usuario = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(wav_dir(Some(do_usuario.clone().into_os_string())), do_usuario);
        let temporaria = std::env::temp_dir();
        assert_eq!(wav_dir(None), temporaria);
        assert_eq!(wav_dir(Some("relativa".into())), temporaria);
        assert_eq!(wav_dir(Some(do_usuario.join("nao-existe").into_os_string())), temporaria);
    }
}
