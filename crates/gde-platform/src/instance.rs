//! Uma instância só, como o `app.requestSingleInstanceLock()` do app atual.
//!
//! No Linux o aviso vai por um socket Unix do **namespace abstrato**: ele não existe no disco e o
//! núcleo o solta sozinho quando o processo morre — nada de arquivo de trava esquecido depois de um
//! desligamento forçado. Quem chegou depois manda `show` e sai; quem já estava rodando recebe o
//! pedido e mostra a janela, em vez de abrir um segundo app.
//!
//! O mesmo socket serve ao **modo em que os atalhos são do compositor** (Fase 3): o jogador
//! registra a tecla no COSMIC, o COSMIC chama `guia-do-exilado --acao omnikey`, e essa segunda
//! abertura entrega a ação ao app que já está rodando e sai. Nesse modo o app não lê o teclado.

use std::io;
use std::path::Path;
use std::sync::mpsc::{self, Receiver};

/// Pedido que chegou de outra tentativa de abrir o app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Mostrar a janela principal.
    Show,
    /// Executar uma ação pelo nome do ajuste em `config.hotkeys` (`omnikey`, `hideout`…), vinda
    /// de um atalho que o jogador registrou no compositor.
    Action(String),
}

impl Request {
    /// Lê a linha que chegou pelo socket. Linha estranha vira `Show`, que é inofensivo.
    fn parse(line: &str) -> Self {
        let linha = line.trim();
        match linha.split_once(' ') {
            Some(("acao", id)) if !id.trim().is_empty() => Self::Action(id.trim().to_string()),
            _ => Self::Show,
        }
    }
}

/// O que aconteceu ao tentar ser a instância única.
pub enum Outcome {
    /// Este processo é o primeiro. Guarde o `guard` enquanto o app viver.
    First { guard: Guard, requests: Receiver<Request> },
    /// Já tem um app rodando; ele foi avisado para aparecer. Este processo deve sair.
    AlreadyRunning,
}

/// Prova de que este processo é a instância única. Soltar isto libera o nome.
pub struct Guard {
    #[cfg(target_os = "linux")]
    _listener: std::os::unix::net::UnixListener,
}

/// Nome do socket: estável entre sessões e diferente por pasta de dados (`GDE_USER_DATA` separa
/// perfis, e o namespace abstrato é compartilhado entre os usuários da máquina).
fn socket_name(data_dir: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
    for byte in data_dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("guia-do-exilado-{hash:016x}")
}

#[cfg(target_os = "linux")]
pub fn acquire(data_dir: &Path) -> io::Result<Outcome> {
    use std::io::{Read, Write};
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};

    let name = socket_name(data_dir);
    let address = SocketAddr::from_abstract_name(name.as_bytes())?;

    let listener = match UnixListener::bind_addr(&address) {
        Ok(listener) => listener,
        Err(err) if err.kind() == io::ErrorKind::AddrInUse => {
            // Já tem um rodando: pede para ele aparecer e sai.
            if let Ok(mut stream) = UnixStream::connect_addr(&address) {
                let _ = stream.write_all(b"show\n");
            }
            return Ok(Outcome::AlreadyRunning);
        }
        Err(err) => return Err(err),
    };

    let (sender, requests) = mpsc::channel();
    let accepting = listener.try_clone()?;
    std::thread::Builder::new().name("gde-instancia".into()).spawn(move || {
        for stream in accepting.incoming() {
            let Ok(mut stream) = stream else { break };
            // 64 bytes dão para `acao <nome do ajuste>`; o resto é cortado de propósito.
            let mut buffer = [0u8; 64];
            let lidos = stream.read(&mut buffer).unwrap_or(0);
            let pedido = Request::parse(&String::from_utf8_lossy(&buffer[..lidos]));
            if sender.send(pedido).is_err() {
                break; // o app fechou
            }
        }
    })?;

    Ok(Outcome::First { guard: Guard { _listener: listener }, requests })
}

/// Entrega uma ação ao Guia que já está rodando (o modo de atalho pelo compositor).
///
/// `Ok(true)` = tinha um app rodando e o pedido foi entregue. `Ok(false)` = não tinha ninguém para
/// receber, e aí não há o que fazer: a ação só existe dentro do app aberto.
#[cfg(target_os = "linux")]
pub fn notify_action(data_dir: &Path, id: &str) -> io::Result<bool> {
    use std::io::Write;
    use std::os::linux::net::SocketAddrExt;
    use std::os::unix::net::{SocketAddr, UnixStream};

    let id = id.trim();
    if id.is_empty() || id.len() > 48 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        // Nome de ajuste é só letra e número (`priceLocked`, `macroMenu`): o que não for isso não
        // chega a sair daqui.
        return Ok(false);
    }
    let address = SocketAddr::from_abstract_name(socket_name(data_dir).as_bytes())?;
    let Ok(mut stream) = UnixStream::connect_addr(&address) else { return Ok(false) };
    stream.write_all(format!("acao {id}\n").as_bytes())?;
    Ok(true)
}

#[cfg(not(target_os = "linux"))]
pub fn notify_action(_data_dir: &Path, _id: &str) -> io::Result<bool> {
    Ok(false)
}

/// Fora do Linux ainda não há porte (Fase 8): o app segue como primeira instância.
#[cfg(not(target_os = "linux"))]
pub fn acquire(_data_dir: &Path) -> io::Result<Outcome> {
    let (_sender, requests) = mpsc::channel();
    Ok(Outcome::First { guard: Guard {}, requests })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_nome_depende_da_pasta_e_nao_muda() {
        let a = socket_name(Path::new("/home/x/.config/guia-do-exilado"));
        let b = socket_name(Path::new("/home/x/.config/guia-do-exilado"));
        let c = socket_name(Path::new("/tmp/outro-perfil"));
        assert_eq!(a, b, "o mesmo caminho tem de dar o mesmo nome");
        assert_ne!(a, c, "perfis diferentes não podem brigar pelo mesmo nome");
        assert!(a.starts_with("guia-do-exilado-"), "{a}");
        assert!(a.len() <= 100, "o namespace abstrato aceita até 107 bytes: {}", a.len());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_segunda_abertura_avisa_a_primeira_e_desiste() {
        let dir = std::env::temp_dir().join(format!("gde-teste-inst-{}", std::process::id()));
        let primeira = acquire(&dir).unwrap();
        let Outcome::First { guard, requests } = primeira else {
            panic!("a 1ª abertura tinha de ser a instância única");
        };

        match acquire(&dir).unwrap() {
            Outcome::AlreadyRunning => {}
            Outcome::First { .. } => panic!("a 2ª abertura não pode virar outra instância"),
        }

        let pedido = requests.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(pedido, Request::Show);

        // Modo de atalho pelo compositor: a ação chega pelo mesmo socket.
        assert!(notify_action(&dir, "omnikey").unwrap(), "tinha um app rodando");
        let pedido = requests.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert_eq!(pedido, Request::Action("omnikey".into()));

        // Nome que não é de ajuste não sai do lugar.
        assert!(!notify_action(&dir, "rm -rf /").unwrap());
        assert!(!notify_action(&dir, "").unwrap());

        // O nome do socket só é solto quando o processo morre (a linha que aceita conexões tem
        // uma cópia do ouvinte), então não dá para testar aqui o caso "não tinha ninguém" —
        // ele é o `Ok(false)` do `connect_addr` que falha, coberto pelo código.
        drop(guard);
    }

    #[test]
    fn a_linha_do_socket_vira_pedido() {
        assert_eq!(Request::parse("show\n"), Request::Show);
        assert_eq!(Request::parse("acao omnikey\n"), Request::Action("omnikey".into()));
        assert_eq!(Request::parse("acao  macroMenu \n"), Request::Action("macroMenu".into()));
        // Linha estranha cai no inofensivo: mostrar a janela.
        assert_eq!(Request::parse(""), Request::Show);
        assert_eq!(Request::parse("acao"), Request::Show);
        assert_eq!(Request::parse("acao   "), Request::Show);
    }
}
