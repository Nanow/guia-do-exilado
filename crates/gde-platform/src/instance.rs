//! Uma instância só, como o `app.requestSingleInstanceLock()` do app atual.
//!
//! Quem chegou depois manda `show` e sai; quem já estava rodando recebe o pedido e mostra a janela, em vez de abrir um
//! segundo app. O mesmo canal serve ao **modo em que os atalhos são do compositor** (Fase 3): o jogador registra a tecla
//! no COSMIC, o COSMIC chama `guia-do-exilado --acao omnikey`, e essa segunda abertura entrega a ação ao app que já está
//! rodando e sai. Nesse modo o app não lê o teclado.
//!
//! Aqui fica a regra: o nome do canal, o que é um recado válido, o que cada linha quer dizer. O canal em si é do sistema
//! ([`crate::os`]): no Linux, um socket Unix do namespace abstrato (`linux::instance`).

use std::io;
use std::path::Path;
use std::sync::mpsc::Receiver;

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
    /// Lê a linha que chegou pelo canal. Linha estranha vira `Show`, que é inofensivo.
    pub fn parse(line: &str) -> Self {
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
    /// O que segura o nome no sistema (no Linux, o ouvinte do socket).
    pub(crate) _held: crate::os::instance::Held,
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

/// Tenta ser a instância única. Onde o sistema ainda não tem canal (o Windows, até ele entrar), o app segue como primeira instância.
pub fn acquire(data_dir: &Path) -> io::Result<Outcome> {
    crate::os::instance::acquire(data_dir)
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
    crate::os::instance::send(data_dir, &format!("acao {id}\n"))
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
    }
}
