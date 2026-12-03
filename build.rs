//! Grava o ícone do app no `.exe` do Windows (`empacotamento/windows/guia-do-exilado.rc`): é o que o Explorer, os
//! atalhos e o instalador mostram. A janela aberta usa o PNG embutido (`gde-ui/src/app.rs`, `window_icon`).
//!
//! Nos outros sistemas o `embed-resource` não faz nada. No Windows, sem compilador de recursos (o `rc.exe` do Windows SDK,
//! ou o `windres` do MinGW ao compilar daqui) a compilação para, em vez de sair um `.exe` sem ícone sem ninguém notar.

use std::env;
use std::path::PathBuf;

fn main() {
    let raiz = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("o cargo sempre passa CARGO_MANIFEST_DIR"));
    let recurso = raiz.join("empacotamento/windows/guia-do-exilado.rc");
    let pasta_do_icone = raiz.join("assets/icones/app");
    println!("cargo:rerun-if-changed={}", recurso.display());
    println!("cargo:rerun-if-changed={}", pasta_do_icone.join("app.ico").display());

    if let Err(erro) = embed_resource::compile(&recurso, embed_resource::ParamsIncludeDirs([&pasta_do_icone])).manifest_required() {
        panic!("o ícone não foi gravado no .exe: {erro}");
    }
}
