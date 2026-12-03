//! O aviso sonoro dos alarmes. Porte do `beep()` do `tools.service.ts`, que tocava pelo navegador embutido.
//!
//! O som é um WAV pronto (`gde_core::tools::chime_wav`), entregue ao sistema ([`crate::os`]): no Linux, ao programa de
//! som que ele tiver — `pw-play` (PipeWire), `paplay` (PulseAudio) ou `aplay` (ALSA), nessa ordem. Assim o app não leva
//! biblioteca de áudio nenhuma, e quem fala com a placa de som é o sistema. Nunca espera o som acabar.

use std::io;
use std::path::PathBuf;

/// Onde o WAV fica enquanto toca. Um por processo: dois Guias abertos não pisam um no outro.
fn wav_path() -> PathBuf {
    std::env::temp_dir().join(format!("guia-do-exilado-aviso-{}.wav", std::process::id()))
}

/// Toca o som. `Err` quando nenhum programa de som existe ou o arquivo não pôde ser escrito.
pub fn play_wav(bytes: &[u8]) -> io::Result<()> {
    let file = wav_path();
    std::fs::write(&file, bytes)?;
    crate::os::programs::play_file(&file)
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
    }
}
