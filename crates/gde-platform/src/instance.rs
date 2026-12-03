//! Uma instância só, como o `app.requestSingleInstanceLock()` do app atual.
//!
//! Quem chegou depois manda `show` e sai; quem já estava rodando recebe o pedido e mostra a janela, em vez de abrir um
//! segundo app. O mesmo canal serve ao **modo em que os atalhos são do compositor** (Fase 3): o jogador registra a tecla
//! no COSMIC, o COSMIC chama `guia-do-exilado --acao omnikey`, e essa segunda abertura entrega a ação ao app que já está
//! rodando e sai. Nesse modo o app não lê o teclado.
//!
//! O canal é o `local_socket` do crate `interprocess`, o mesmo código nos dois sistemas: no Linux, um socket Unix do
//! **namespace abstrato**, que não existe no disco e que o núcleo solta sozinho quando o processo morre (nada de arquivo
//! de trava esquecido depois de um desligamento forçado); no Windows, um named pipe (`\\.\pipe\guia-do-exilado-…`),
//! que o sistema também solta com o processo. Até a revisão para o Windows (03/12/2026), o socket era escrito à mão no
//! `linux/`, e o Windows ficava sem instância única.

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

use interprocess::local_socket::prelude::*;
use interprocess::local_socket::{GenericNamespaced, ListenerOptions, Name};

/// Pedido que chegou de outra tentativa de abrir o app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Mostrar a janela principal.
    Show,
    /// Executar uma ação pelo nome do ajuste em `config.hotkeys` (`omnikey`, `hideout`…), vinda
    /// de um atalho que o jogador registrou no compositor.
    Action(String),
    /// Só a pergunta "ainda está aberto?", de quem espera a vez ([`wait_free`]). Não faz nada.
    Ping,
}

impl Request {
    /// Lê a linha que chegou pelo canal. Linha estranha vira `Show`, que é inofensivo.
    pub fn parse(line: &str) -> Self {
        let linha = line.trim();
        if linha == "ping" {
            return Self::Ping;
        }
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

/// Prova de que este processo é a instância única. Guarde-a enquanto o app viver.
pub struct Guard {
    /// O ouvinte, que segura o nome. A linha que aceita os recados tem a outra cópia, então o nome só é solto quando o
    /// processo morre.
    _held: Arc<LocalSocketListener>,
}

/// Nome do canal: estável entre sessões e diferente por pasta de dados (`GDE_USER_DATA` separa
/// perfis, e o namespace abstrato do Linux é compartilhado entre os usuários da máquina).
pub fn socket_name(data_dir: &Path) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325; // FNV-1a
    for byte in data_dir.to_string_lossy().as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("guia-do-exilado-{hash:016x}")
}

fn name(data_dir: &Path) -> io::Result<Name<'static>> {
    socket_name(data_dir).to_ns_name::<GenericNamespaced>()
}

/// Entrega uma linha ao Guia que já está rodando. `Ok(false)` = não tinha ninguém para receber.
fn deliver(data_dir: &Path, line: &str) -> io::Result<bool> {
    let Ok(mut stream) = LocalSocketStream::connect(name(data_dir)?) else { return Ok(false) };
    stream.write_all(line.as_bytes())?;
    Ok(true)
}

/// Tenta ser a instância única.
pub fn acquire(data_dir: &Path) -> io::Result<Outcome> {
    // Primeiro a pergunta: alguém já responde no nome? Então é outro Guia: ele aparece, e este sai. Perguntar antes de
    // criar não depende de o sistema recusar o segundo dono do nome: o Wine aceita dois named pipes com o mesmo nome,
    // mesmo com o pedido de primeira instância (visto em 03/12/2026).
    if deliver(data_dir, "show\n")? {
        return Ok(Outcome::AlreadyRunning);
    }
    let listener = match ListenerOptions::new().name(name(data_dir)?).create_sync() {
        Ok(listener) => Arc::new(listener),
        // Dois abrindo juntos, e o outro criou o nome entre a pergunta e aqui: no Linux o erro é `AddrInUse`; no
        // Windows, o pedido de primeira instância do pipe é recusado. Quem perdeu a corrida desiste.
        Err(err) if matches!(err.kind(), io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied) => {
            let _ = deliver(data_dir, "show\n");
            return Ok(Outcome::AlreadyRunning);
        }
        Err(err) => return Err(err),
    };

    let (sender, requests) = mpsc::channel();
    let accepting = Arc::clone(&listener);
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

/// Espera o Guia que está aberto soltar o nome, até `limit`. É o que o app faz quando reabre depois de se atualizar:
/// o antigo ainda está fechando. `true` = o nome ficou livre.
pub fn wait_free(data_dir: &Path, limit: std::time::Duration) -> bool {
    let start = std::time::Instant::now();
    while deliver(data_dir, "ping\n").unwrap_or(false) {
        if start.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    true
}

/// Entrega uma ação ao Guia que já está rodando (o modo de atalho pelo compositor).
///
/// `Ok(true)` = tinha um app rodando e o pedido foi entregue. `Ok(false)` = não tinha ninguém para
/// receber, e aí não há o que fazer: a ação só existe dentro do app aberto.
pub fn notify_action(data_dir: &Path, id: &str) -> io::Result<bool> {
    let id = id.trim();
    if id.is_empty() || id.len() > 48 || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        // Nome de ajuste é só letra e número (`priceLocked`, `macroMenu`): o que não for isso não
        // chega a sair daqui.
        return Ok(false);
    }
    deliver(data_dir, &format!("acao {id}\n"))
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

    #[test]
    fn a_linha_do_socket_vira_pedido() {
        assert_eq!(Request::parse("show\n"), Request::Show);
        assert_eq!(Request::parse("acao omnikey\n"), Request::Action("omnikey".into()));
        assert_eq!(Request::parse("acao  macroMenu \n"), Request::Action("macroMenu".into()));
        // Linha estranha cai no inofensivo: mostrar a janela.
        assert_eq!(Request::parse(""), Request::Show);
        assert_eq!(Request::parse("acao"), Request::Show);
        assert_eq!(Request::parse("acao   "), Request::Show);
        assert_eq!(Request::parse("ping\n"), Request::Ping);
    }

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

        // Quem espera a vez só pergunta: o aberto não aparece, e o nome segue ocupado.
        assert!(!wait_free(&dir, std::time::Duration::from_millis(250)));
        assert_eq!(requests.recv_timeout(std::time::Duration::from_secs(5)).unwrap(), Request::Ping);

        // Nome que não é de ajuste não sai do lugar.
        assert!(!notify_action(&dir, "rm -rf /").unwrap());
        assert!(!notify_action(&dir, "").unwrap());

        // O nome só é solto quando o processo morre (a linha que aceita conexões tem uma cópia do ouvinte), então
        // não dá para testar aqui o caso "não tinha ninguém": ele é o `Ok(false)` do `connect` que falha.
        drop(guard);
    }
}
