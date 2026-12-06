//! Os pacotes do Windows: o `.exe` portátil (um arquivo só: os dados, as fontes e o ícone vão dentro dele) e o
//! instalador, feito pelo NSIS (`makensis`, que existe no Linux e no Windows) com `empacotamento/windows/instalador.nsi`.
//!
//! Os nomes terminam como os da 0.6.0 (`portatil.exe`, `instalador.exe`), e são os que o atualizador procura na Release
//! (`gde-net/src/updater.rs`): os dois tipos de instalação se atualizam baixando o portátil.

use std::process::Command;

use crate::{run, which, Context, Result};

pub const FORMATS: &[&str] = &["portatil", "instalador"];

/// O começo do nome dos dois arquivos na Release.
const PREFIX: &str = "Guia-do-Exilado";

/// Gera os formatos pedidos. Devolve os nomes em `dist/`.
pub fn packages(context: &Context) -> Result<Vec<String>> {
    let mut made = Vec::new();
    if context.wants("portatil") {
        let name = format!("{PREFIX}-{}-portatil.exe", context.version);
        std::fs::copy(&context.binary, context.dist.join(&name)).map_err(|err| format!("não copiei o .exe: {err}"))?;
        made.push(name);
    }
    if context.wants("instalador") {
        let tool = std::env::var_os("MAKENSIS").map(std::path::PathBuf::from).or_else(|| which("makensis")).or_else(nsis_folder);
        match tool.filter(|tool| tool.is_file()) {
            Some(tool) => made.push(installer(context, &tool)?),
            None => eprintln!(
                "pulando o instalador: makensis não está no PATH (nem em MAKENSIS); no Ubuntu, o pacote 'nsis'; no Windows, \
                 o NSIS (winget install NSIS.NSIS)"
            ),
        }
    }
    Ok(made)
}

/// O `makensis.exe` onde o instalador do NSIS o põe no Windows, que não mexe no `PATH`.
fn nsis_folder() -> Option<std::path::PathBuf> {
    ["ProgramFiles(x86)", "ProgramFiles"]
        .into_iter()
        .filter_map(std::env::var_os)
        .map(|programs| std::path::PathBuf::from(programs).join("NSIS").join("makensis.exe"))
        .find(|tool| tool.is_file())
}

fn installer(context: &Context, tool: &std::path::Path) -> Result<String> {
    let name = format!("{PREFIX}-{}-instalador.exe", context.version);
    let define = |key: &str, value: &std::path::Path| format!("-D{key}={}", value.display());
    run(Command::new(tool)
        .arg("-V2")
        .arg(format!("-DVERSAO={}", context.version))
        .arg(define("EXE", &context.binary))
        .arg(define("RAIZ", &context.root))
        .arg(define("SAIDA", &context.dist.join(&name)))
        .arg(context.root.join("empacotamento/windows/instalador.nsi")))?;
    Ok(name)
}
