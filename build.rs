//! Grava no `.exe` do Windows o ícone, a versão e o manifesto (`empacotamento/windows/guia-do-exilado.rc`). O ícone e a
//! versão são o que o Explorer, os atalhos, o instalador e as Propriedades do arquivo mostram (a janela aberta usa o PNG
//! embutido, `gde-ui/src/app.rs`, `window_icon`); o manifesto liga o segment heap do Windows, que devolve ao sistema a
//! memória solta (`guia-do-exilado.manifest`, que conta o porquê).
//!
//! A versão sai do `Cargo.toml` (a do workspace), escrita num cabeçalho (`versao.h`) na pasta de saída da compilação, que
//! o `.rc` inclui: mudar a versão do app muda a do `.exe`, sem segunda cópia para esquecer.
//!
//! Nos outros sistemas o `embed-resource` não faz nada. No Windows, sem compilador de recursos (o `rc.exe` do Windows SDK,
//! ou o `windres` do MinGW ao compilar daqui) a compilação para, em vez de sair um `.exe` sem ícone sem ninguém notar.

use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("o cargo sempre passa CARGO_MANIFEST_DIR"));
    let saida = PathBuf::from(env::var("OUT_DIR").expect("o cargo sempre passa OUT_DIR"));
    let recurso = raiz.join("empacotamento/windows/guia-do-exilado.rc");
    let pasta_do_recurso = raiz.join("empacotamento/windows");
    let pasta_do_icone = raiz.join("assets/icones/app");
    println!("cargo:rerun-if-changed={}", recurso.display());
    println!("cargo:rerun-if-changed={}", pasta_do_recurso.join("guia-do-exilado.manifest").display());
    println!("cargo:rerun-if-changed={}", pasta_do_icone.join("app.ico").display());

    let versao = |parte: &str| env::var(format!("CARGO_PKG_VERSION_{parte}")).expect("o cargo sempre passa a versão");
    let cabecalho = versao_h(&versao("MAJOR"), &versao("MINOR"), &versao("PATCH"));
    fs::write(saida.join("versao.h"), cabecalho).expect("a pasta de saída da compilação aceita arquivo");

    let pastas = [pasta_do_recurso, pasta_do_icone, saida];
    if let Err(erro) = embed_resource::compile(&recurso, embed_resource::ParamsIncludeDirs(&pastas)).manifest_required() {
        panic!("o ícone, a versão e o manifesto não foram gravados no .exe: {erro}");
    }
}

/// O cabeçalho que o `.rc` inclui: a versão em números (`0,8,0,0`, o formato do `VERSIONINFO`) e em texto (`"0.8.0"`).
fn versao_h(major: &str, minor: &str, patch: &str) -> String {
    format!(
        "#define GDE_VERSAO_NUM {major},{minor},{patch},0\n#define GDE_VERSAO_TEXTO \"{major}.{minor}.{patch}\"\n"
    )
}
