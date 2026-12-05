//! As ilustrações dos atos, embutidas no executável e abertas fora da interface.
//!
//! Decodificar uma delas leva dezenas de milissegundos; feito na hora de desenhar, a troca de ato
//! travaria a tela. Quem precisa pede a tarefa e mostra o fundo liso até ela chegar.

use iced::widget::image::Handle;

const ACT_1: &[u8] = include_bytes!("../../../assets/arte/ato-1.webp");
const ACT_2: &[u8] = include_bytes!("../../../assets/arte/ato-2.webp");
const ACT_3: &[u8] = include_bytes!("../../../assets/arte/ato-3.webp");
const ACT_4: &[u8] = include_bytes!("../../../assets/arte/ato-4.webp");
/// Os três interlúdios usam a mesma ilustração, como no app em Electron (lá são três cópias do arquivo).
const INTERLUDE: &[u8] = include_bytes!("../../../assets/arte/interludio.webp");

/// Qual ilustração vale para um ato. Dois atos com a mesma não abrem o arquivo de novo.
pub const fn scene(act: u32) -> u8 {
    match act {
        0 | 1 => 1,
        2..=4 => act as u8,
        _ => 5,
    }
}

const fn bytes(scene: u8) -> &'static [u8] {
    match scene {
        2 => ACT_2,
        3 => ACT_3,
        4 => ACT_4,
        5 => INTERLUDE,
        _ => ACT_1,
    }
}

/// Abre uma ilustração. `None` quando o arquivo não decodifica: a tela fica com o fundo liso.
pub fn decode(scene: u8) -> Option<Handle> {
    from_bytes(bytes(scene))
}

/// Abre um WebP embutido qualquer.
pub fn from_bytes(bytes: &[u8]) -> Option<Handle> {
    let art = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = art.dimensions();
    Some(Handle::from_rgba(width, height, art.into_raw()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn todo_ato_tem_ilustracao_que_abre() {
        for act in 1..=8 {
            assert!(decode(scene(act)).is_some(), "ato {act}");
        }
    }

    #[test]
    fn os_interludios_dividem_a_mesma() {
        assert_eq!([5, 6, 7].map(scene), [5, 5, 5]);
        assert_eq!([1, 2, 3, 4].map(scene), [1, 2, 3, 4]);
        assert_eq!(scene(8), 5, "a cidade do endgame usa a do último interlúdio");
    }
}
