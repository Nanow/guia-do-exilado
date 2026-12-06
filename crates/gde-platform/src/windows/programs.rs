//! O que o Guia pede ao Windows para abrir e tocar: endereço e pasta pelo `ShellExecuteW` (no crate `open`, e não pelo
//! `cmd /c start`, que leria o caminho como comando) e o aviso sonoro pelo `PlaySoundW` (no `gde-win32`), sem programa
//! nenhum a mais. A regra do que pode ser aberto (só `https`, caminho inteiro) fica em [`crate::system`]; a do som, em
//! [`crate::sound`].

use std::ffi::OsStr;
use std::io;
use std::path::Path;

/// Entrega um endereço ou um caminho ao programa que o Windows escolher, sem esperar por ele.
pub fn launch(target: &OsStr) -> io::Result<()> {
    open::that_detached(target)
}

/// Toca um WAV numa linha própria, sem o app esperar. `done` roda quando o som acaba (ou quando o Windows não conseguiu
/// tocar), e só se a linha chegou a começar.
pub fn play_file(file: &Path, done: impl FnOnce() + Send + 'static) -> io::Result<()> {
    let file = file.to_path_buf();
    std::thread::Builder::new()
        .name("gde-som".into())
        .spawn(move || {
            gde_win32::system::play_wav(&file);
            done();
        })
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nenhum teste toca som: o arquivo não existe, o Windows não toca nada, e o depois roda do mesmo jeito.
    #[test]
    fn o_depois_roda_mesmo_sem_som() {
        let (avisa, acabou) = std::sync::mpsc::channel();
        play_file(Path::new(r"C:\nao-existe\guia-do-exilado.wav"), move || avisa.send(()).unwrap()).unwrap();
        acabou.recv_timeout(std::time::Duration::from_secs(5)).expect("o depois rodou");
    }
}
