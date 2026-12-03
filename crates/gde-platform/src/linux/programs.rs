//! Os programas do sistema que o Guia chama no Linux: o que abre endereço e pasta (o `xdg-open` e, na falta dele, os
//! parecidos que o crate `open` conhece: `gio`, `gnome-open`, `kde-open`) e o que toca o aviso sonoro (`pw-play`, `paplay`
//! ou `aplay`).
//!
//! Os dois nascem sem os ajustes de vídeo e de memória do Guia ([`super::environment::scrub`]), e alguém recolhe cada
//! processo quando ele acaba, sem o app esperar por ele. A regra do que pode ser aberto (só `https`, caminho inteiro)
//! fica em [`crate::system`]; a do som, em [`crate::sound`].

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Child, Command, Stdio};

/// Os programas que tocam um WAV, na ordem de preferência, com os argumentos de antes do arquivo.
const PLAYERS: [(&str, &[&str]); 3] = [("pw-play", &[]), ("paplay", &[]), ("aplay", &["-q"])];

/// Alguém tem de recolher o processo quando ele acabar, ou sobraria um zumbi por clique ou por aviso; e ninguém pode
/// esperar por ele.
fn reap(mut child: Child, name: &str) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            let _ = child.wait();
        })
        .map(|_| ())
}

/// Entrega um endereço ou um caminho ao programa que o sistema escolher: o primeiro da lista do crate `open` que existir.
/// Os comandos vêm prontos dele (com o cuidado do caminho que começa com `-`), e quem os roda é o Guia, para tirar os
/// ajustes dele do ambiente e não esperar.
pub fn launch(target: &OsStr) -> io::Result<()> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "nenhum programa que abra endereço");
    for mut command in open::commands(target) {
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // Os ajustes de vídeo e de memória são do Guia, e não do programa que abre.
        super::environment::scrub(&mut command);
        // O `xdg-open` volta quando o programa recebeu o pedido.
        match command.spawn() {
            Ok(child) => return reap(child, "gde-navegador"),
            Err(err) => last = err,
        }
    }
    Err(last)
}

/// Toca um WAV pelo primeiro programa de som que existir. Nunca espera o som acabar.
pub fn play_file(file: &Path) -> io::Result<()> {
    let mut last = io::Error::new(io::ErrorKind::NotFound, "nenhum programa de som");
    for (program, args) in PLAYERS {
        let mut command = Command::new(program);
        command.args(args).arg(file).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        // Os ajustes de vídeo e de memória são do Guia, e não do programa de som.
        super::environment::scrub(&mut command);
        match command.spawn() {
            Ok(child) => return reap(child, "gde-som"),
            Err(err) => last = err,
        }
    }
    Err(last)
}
