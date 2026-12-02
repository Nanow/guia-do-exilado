//! O aviso sonoro dos alarmes. Porte do `beep()` do `tools.service.ts`, que tocava pelo navegador embutido.
//!
//! O som é um WAV pronto (`gde_core::tools::chime_wav`), entregue ao programa de som que o sistema tiver:
//! `pw-play` (PipeWire), `paplay` (PulseAudio) ou `aplay` (ALSA), nessa ordem. Assim o app não leva
//! biblioteca de áudio nenhuma, e quem fala com a placa de som é o sistema. Nunca espera o som acabar.

use std::io;
use std::path::PathBuf;

/// Os programas que tocam um WAV, na ordem de preferência, com os argumentos de antes do arquivo.
#[cfg(target_os = "linux")]
const PLAYERS: [(&str, &[&str]); 3] = [("pw-play", &[]), ("paplay", &[]), ("aplay", &["-q"])];

/// Onde o WAV fica enquanto toca. Um por processo: dois Guias abertos não pisam um no outro.
fn wav_path() -> PathBuf {
    std::env::temp_dir().join(format!("guia-do-exilado-aviso-{}.wav", std::process::id()))
}

/// Toca o som. `Err` quando nenhum programa de som existe ou o arquivo não pôde ser escrito.
pub fn play_wav(bytes: &[u8]) -> io::Result<()> {
    let file = wav_path();
    std::fs::write(&file, bytes)?;
    play_file(&file)
}

#[cfg(target_os = "linux")]
fn play_file(file: &std::path::Path) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let mut last = io::Error::new(io::ErrorKind::NotFound, "nenhum programa de som");
    for (program, args) in PLAYERS {
        let mut command = Command::new(program);
        command.args(args).arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // Os ajustes de vídeo e de memória são do Guia, e não do programa de som.
        crate::linux::environment::scrub(&mut command);
        match command.spawn() {
            Ok(mut child) => {
                // Alguém tem de recolher o processo quando o som acabar, ou sobraria um zumbi por aviso.
                std::thread::Builder::new()
                    .name("gde-som".into())
                    .spawn(move || {
                        let _ = child.wait();
                    })
                    .map(|_| ())?;
                return Ok(());
            }
            Err(err) => last = err,
        }
    }
    Err(last)
}

#[cfg(not(target_os = "linux"))]
fn play_file(_file: &std::path::Path) -> io::Result<()> {
    // A Fase 8 toca pelo `PlaySound` do Windows.
    Err(io::Error::new(io::ErrorKind::Unsupported, "som ainda não portado para este sistema"))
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
