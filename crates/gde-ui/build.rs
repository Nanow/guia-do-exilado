//! Monta a lista dos ícones dos itens do jogo (`assets/icons/`), embutidos por `include_bytes!` em `game_icons.rs`.
//!
//! Gerada aqui, e não escrita à mão, para que um ícone novo baixado para `assets/icons/` entre no executável sem
//! mexer no código. A chave é o caminho que o `icons.json` usa (`icons/ninja/currency-chaos.webp`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("o cargo sempre passa CARGO_MANIFEST_DIR"));
    let assets = manifest.join("../../assets");
    let icons = assets.join("icons");
    println!("cargo:rerun-if-changed={}", icons.display());

    let mut files = Vec::new();
    walk(&icons, &mut files);
    files.sort();

    let mut out = String::from("/// Gerado pelo `build.rs` a partir de `assets/icons/`: (caminho do `icons.json`, bytes do arquivo).\n");
    out.push_str("const FILES: &[(&str, &[u8])] = &[\n");
    for file in &files {
        let key = file
            .strip_prefix(&assets)
            .expect("o arquivo está dentro de assets/")
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let path = fs::canonicalize(file).expect("o arquivo acabou de ser listado");
        writeln!(out, "    ({key:?}, include_bytes!({:?})),", path.display().to_string()).expect("escrever numa String");
    }
    out.push_str("];\n");

    let target = PathBuf::from(env::var("OUT_DIR").expect("o cargo sempre passa OUT_DIR")).join("game_icons.rs");
    fs::write(target, out).expect("gravar a lista dos ícones");
}

/// Os arquivos de imagem de uma pasta e das pastas dentro dela.
fn walk(dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else if path.extension().is_some_and(|ext| ext == "png" || ext == "webp") {
            files.push(path);
        }
    }
}
