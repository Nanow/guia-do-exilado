//! As duas portas do teclado no Linux: `/dev/input/event*` legível e `/dev/uinput` gravável.
//!
//! A conferência só **abre e fecha** os arquivos: não lê nenhum evento, então nada do que o jogador digita passa por
//! aqui. O que cada resposta quer dizer é de [`crate::access`].

use crate::access::{classify, classify_nodes, Access, Door};

/// Pergunta ao sistema, agora.
pub fn probe() -> Access {
    Access { input: input_door(), uinput: uinput_door() }
}

fn input_door() -> Door {
    let Ok(entries) = std::fs::read_dir("/dev/input") else { return Door::Missing };
    let nodes: Vec<std::path::PathBuf> = entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("event"))
        .map(|entry| entry.path())
        .collect();
    if nodes.is_empty() {
        return Door::Missing;
    }
    let mut failures = Vec::new();
    for node in &nodes {
        // Abrir e soltar na hora: nenhum evento é lido.
        match std::fs::File::open(node) {
            Ok(_) => return Door::Open,
            Err(err) => failures.push(err.kind()),
        }
    }
    classify_nodes(&failures)
}

fn uinput_door() -> Door {
    let opened = std::fs::OpenOptions::new().write(true).open("/dev/uinput");
    classify(opened.map(drop).map_err(|err| err.kind()))
}
