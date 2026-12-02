//! O Guia tem acesso ao teclado do sistema? É o equivalente Linux do "aviso de administrador" do app atual.
//!
//! No Windows o problema era o jogo rodar como administrador e o Guia não: o sistema deixava de entregar os atalhos.
//! No Linux as duas portas são arquivos de dispositivo, e a pergunta é se o jogador tem permissão neles:
//!
//! - **`/dev/input/event*` legível** — sem isso o modo que lê o teclado (evdev) não recebe tecla nenhuma;
//! - **`/dev/uinput` gravável** — sem isso o Guia não consegue mandar a tecla ao jogo (omnikey, macros, colar a busca).
//!
//! A conferência só **abre e fecha** os arquivos: não lê nenhum evento, então nada do que o jogador digita passa por
//! aqui. Ela roda quando as Configurações pedem, nunca em laço.

/// O que se sabe de um dos dois dispositivos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Door {
    /// Abriu: está tudo certo.
    Open,
    /// Existe, mas o sistema recusou a permissão (o jogador não está no grupo `input`, ou falta a regra do udev).
    Denied,
    /// Não existe nesta máquina (sem o módulo `uinput` carregado, por exemplo).
    Missing,
    /// Este sistema não tem essa porta, ou não foi possível perguntar.
    #[default]
    Unknown,
}

impl Door {
    /// Algo a corrigir: a tela avisa.
    pub fn blocked(self) -> bool {
        matches!(self, Self::Denied | Self::Missing)
    }
}

/// As duas portas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Access {
    /// `/dev/input/event*`: o modo evdev lê os atalhos daqui.
    pub input: Door,
    /// `/dev/uinput`: o teclado virtual que manda a tecla ao jogo.
    pub uinput: Door,
}

/// Pergunta ao sistema, agora.
pub fn probe() -> Access {
    #[cfg(target_os = "linux")]
    {
        Access { input: input_door(), uinput: uinput_door() }
    }
    #[cfg(not(target_os = "linux"))]
    {
        Access::default()
    }
}

/// O resultado de tentar abrir **todos** os nós: basta um abrir para o evdev ter o que ler.
pub fn classify_nodes(results: &[std::io::ErrorKind]) -> Door {
    // `results` traz só as falhas; quem abriu não aparece. Lista vazia com nós existentes = abriu algum.
    if results.is_empty() {
        return Door::Open;
    }
    if results.iter().all(|kind| *kind == std::io::ErrorKind::NotFound) {
        Door::Missing
    } else {
        Door::Denied
    }
}

/// A porta de um arquivo, pelo erro que a abertura deu.
pub fn classify(result: Result<(), std::io::ErrorKind>) -> Door {
    match result {
        Ok(()) => Door::Open,
        Err(std::io::ErrorKind::NotFound) => Door::Missing,
        Err(std::io::ErrorKind::PermissionDenied) => Door::Denied,
        Err(_) => Door::Denied,
    }
}

#[cfg(target_os = "linux")]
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

#[cfg(target_os = "linux")]
fn uinput_door() -> Door {
    let opened = std::fs::OpenOptions::new().write(true).open("/dev/uinput");
    classify(opened.map(drop).map_err(|err| err.kind()))
}

#[cfg(test)]
mod testes {
    use super::*;
    use std::io::ErrorKind;

    #[test]
    fn a_porta_sai_do_erro_da_abertura() {
        assert_eq!(classify(Ok(())), Door::Open);
        assert_eq!(classify(Err(ErrorKind::PermissionDenied)), Door::Denied);
        assert_eq!(classify(Err(ErrorKind::NotFound)), Door::Missing);
        assert!(Door::Denied.blocked() && Door::Missing.blocked());
        assert!(!Door::Open.blocked() && !Door::Unknown.blocked());
    }

    #[test]
    fn basta_um_no_abrir() {
        assert_eq!(classify_nodes(&[]), Door::Open);
        assert_eq!(classify_nodes(&[ErrorKind::PermissionDenied, ErrorKind::PermissionDenied]), Door::Denied);
        assert_eq!(classify_nodes(&[ErrorKind::NotFound]), Door::Missing);
        assert_eq!(classify_nodes(&[ErrorKind::NotFound, ErrorKind::PermissionDenied]), Door::Denied);
    }

    /// Nesta máquina a Fase 0 mediu as duas abertas; em outra pode não estar. O que se confere é que a pergunta
    /// responde sem travar nem derrubar o teste.
    #[test]
    fn a_pergunta_responde() {
        let access = probe();
        let _ = (access.input.blocked(), access.uinput.blocked());
    }
}
