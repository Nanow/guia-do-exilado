//! A porta do teclado no Windows: o Guia consegue mandar tecla ao jogo? É o "aviso de administrador" da 0.6.0.
//!
//! O Windows recusa a tecla mandada a uma janela com mais permissão (o jogo aberto como administrador, com o Guia sem).
//! A pergunta usa a exceção do `OpenProcess` (`docs/POLITICAS_GGG.md`): o processo do jogo é aberto só para consulta, e
//! só o bit de elevação é lido. Não existe o `/dev/input` do Linux: os atalhos chegam pelo `RegisterHotKey`, que o Windows
//! entrega mesmo com o jogo como administrador.

use gde_win32::process::Elevation;

use crate::access::{Access, Door};
use crate::game_window::WINDOWS_CLASS;

/// Pergunta ao sistema, agora. Sem o jogo aberto não há o que conferir.
pub fn probe() -> Access {
    let uinput = match gde_win32::window::find_by_class(WINDOWS_CLASS) {
        Some(jogo) => send_door(gde_win32::process::elevation(jogo.pid), gde_win32::process::self_elevated()),
        None => Door::Unknown,
    };
    Access { input: Door::Unknown, uinput }
}

/// O jogo tem mais permissão que o Guia? A regra da 0.6.0: o token do jogo recusado também conta como "mais permissão".
pub fn game_above_us(game: Elevation, us: Option<bool>) -> bool {
    matches!(game, Elevation::Elevated | Elevation::TokenDenied) && us != Some(true)
}

fn send_door(game: Elevation, us: Option<bool>) -> Door {
    match game {
        Elevation::Unknown => Door::Unknown,
        _ if game_above_us(game, us) => Door::Denied,
        _ => Door::Open,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_jogo_como_administrador_fecha_a_porta_so_com_o_guia_sem() {
        assert_eq!(send_door(Elevation::Elevated, Some(false)), Door::Denied);
        assert_eq!(send_door(Elevation::TokenDenied, Some(false)), Door::Denied);
        assert_eq!(send_door(Elevation::Elevated, Some(true)), Door::Open, "os dois como administrador");
        assert_eq!(send_door(Elevation::Normal, Some(false)), Door::Open);
        assert_eq!(send_door(Elevation::Unknown, Some(false)), Door::Unknown);
    }

    #[test]
    fn a_pergunta_tem_resposta_com_ou_sem_o_jogo() {
        let acesso = probe();
        assert_eq!(acesso.input, Door::Unknown, "o Windows não tem o /dev/input");
    }
}
