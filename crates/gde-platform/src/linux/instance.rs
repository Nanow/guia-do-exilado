//! A instância única no Linux: um socket Unix do **namespace abstrato**.
//!
//! Ele não existe no disco e o núcleo o solta sozinho quando o processo morre — nada de arquivo de trava esquecido
//! depois de um desligamento forçado. A regra (o nome por pasta de dados, o que é um recado válido) fica em
//! [`crate::instance`]; aqui só se fala com o socket.

use std::io::{self, Read, Write};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::Path;
use std::sync::mpsc;

use crate::instance::{socket_name, Guard, Outcome, Request};

/// O que segura o nome enquanto o app vive: o ouvinte do socket.
pub type Held = UnixListener;

fn address(data_dir: &Path) -> io::Result<SocketAddr> {
    SocketAddr::from_abstract_name(socket_name(data_dir).as_bytes())
}

pub fn acquire(data_dir: &Path) -> io::Result<Outcome> {
    let address = address(data_dir)?;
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

    Ok(Outcome::First { guard: Guard { _held: listener }, requests })
}

/// Entrega uma linha ao app que já está rodando. `Ok(false)` = não tinha ninguém para receber.
pub fn send(data_dir: &Path, line: &str) -> io::Result<bool> {
    let Ok(mut stream) = UnixStream::connect_addr(&address(data_dir)?) else { return Ok(false) };
    stream.write_all(line.as_bytes())?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::instance::{acquire, notify_action, Outcome, Request};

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
}
