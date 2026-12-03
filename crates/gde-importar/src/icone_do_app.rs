//! O ícone do app: os dois desenhos de `assets/icones/app/` viram os PNG de cada tamanho e o `.ico` do Windows.
//!
//! `app.svg` é o desenho completo; `pequeno.svg` é o mesmo estandarte sem os detalhes que somem ou viram borrão em
//! tamanho pequeno. Até [`LIMITE_DO_PEQUENO`] sai o pequeno; acima, o completo.
//!
//! Quem usa cada arquivo:
//! - os PNG vão para `/usr/share/icons/hicolor/<lado>x<lado>/apps/` (`cargo xtask pacotes`, em `xtask/src/linux.rs`), e o `app.svg`
//!   para `scalable/`: é por eles que o menu de aplicativos e o dock acham o ícone, pelo `Icon=` do `.desktop`;
//! - de 16 a 64 vão embutidos na bandeja, e o painel escolhe o lado que lhe serve;
//! - o de 256 é o ícone da janela (o que a barra de tarefas do Windows e o X11 mostram);
//! - o `app.ico` vai gravado no `.exe` (`build.rs` da raiz): é o ícone do arquivo e dos atalhos no Windows.
//!
//! Sem rede. Rodar de novo depois de mexer em qualquer um dos dois SVG.

use std::fs;

use resvg::{tiny_skia, usvg};

use crate::base::{Pastas, Resultado};

/// Os lados que viram PNG: os tamanhos de `hicolor` que os painéis do Linux mais pedem.
const LADOS: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];
/// Os lados dentro do `.ico`: os do Windows em 100%, 125%, 150% e 200% de escala, e o de 256 do Explorer.
const LADOS_DO_ICO: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];
/// Até este lado sai o `pequeno.svg`.
const LIMITE_DO_PEQUENO: u32 = 32;

pub fn gerar(pastas: &Pastas) -> Resultado<()> {
    let completo = carregar(pastas, "icones/app/app.svg")?;
    let pequeno = carregar(pastas, "icones/app/pequeno.svg")?;
    let desenho = |lado: u32| if lado <= LIMITE_DO_PEQUENO { &pequeno } else { &completo };

    fs::create_dir_all(pastas.gravar("icones/app"))?;
    for lado in LADOS {
        let caminho = pastas.gravar(&format!("icones/app/{lado}.png"));
        fs::write(&caminho, desenhar(desenho(lado), lado)?)?;
        println!("{}", caminho.display());
    }

    let imagens = LADOS_DO_ICO
        .iter()
        .map(|&lado| Ok((lado, desenhar(desenho(lado), lado)?)))
        .collect::<Resultado<Vec<_>>>()?;
    let caminho = pastas.gravar("icones/app/app.ico");
    fs::write(&caminho, ico(&imagens)?)?;
    println!("{}", caminho.display());
    Ok(())
}

fn carregar(pastas: &Pastas, relativo: &str) -> Resultado<usvg::Tree> {
    let caminho = pastas.ler(relativo);
    let dados = fs::read(&caminho).map_err(|erro| format!("{}: {erro}", caminho.display()))?;
    usvg::Tree::from_data(&dados, &usvg::Options::default())
        .map_err(|erro| format!("{}: {erro}", caminho.display()).into())
}

/// O desenho num quadrado de `lado` pixels, em PNG.
fn desenhar(arvore: &usvg::Tree, lado: u32) -> Resultado<Vec<u8>> {
    let mut quadro = tiny_skia::Pixmap::new(lado, lado).ok_or("lado do ícone inválido")?;
    let tamanho = arvore.size();
    let escala = lado as f32 / tamanho.width().max(tamanho.height());
    resvg::render(arvore, tiny_skia::Transform::from_scale(escala, escala), &mut quadro.as_mut());
    Ok(quadro.encode_png()?)
}

/// Um `.ico` com uma imagem PNG por lado (o formato que o Windows lê desde o Vista).
fn ico(imagens: &[(u32, Vec<u8>)]) -> Resultado<Vec<u8>> {
    const CABECALHO: usize = 6;
    const ENTRADA: usize = 16;
    let quantas = u16::try_from(imagens.len())?;
    let mut saida = Vec::new();
    saida.extend_from_slice(&0u16.to_le_bytes()); // reservado
    saida.extend_from_slice(&1u16.to_le_bytes()); // 1 = ícone (2 seria cursor)
    saida.extend_from_slice(&quantas.to_le_bytes());
    let mut onde = CABECALHO + ENTRADA * imagens.len();
    for (lado, png) in imagens {
        // O byte do lado vai de 1 a 255; 0 quer dizer 256.
        let byte = match *lado {
            256 => 0,
            1..=255 => *lado as u8,
            _ => return Err(format!("um .ico não guarda lado {lado}").into()),
        };
        saida.extend_from_slice(&[byte, byte, 0, 0]); // largura, altura, sem paleta, reservado
        saida.extend_from_slice(&1u16.to_le_bytes()); // planos
        saida.extend_from_slice(&32u16.to_le_bytes()); // bits por pixel
        saida.extend_from_slice(&u32::try_from(png.len())?.to_le_bytes());
        saida.extend_from_slice(&u32::try_from(onde)?.to_le_bytes());
        onde += png.len();
    }
    for (_, png) in imagens {
        saida.extend_from_slice(png);
    }
    Ok(saida)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_em(dados: &[u8], i: usize) -> u16 {
        u16::from_le_bytes([dados[i], dados[i + 1]])
    }

    fn u32_em(dados: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([dados[i], dados[i + 1], dados[i + 2], dados[i + 3]])
    }

    #[test]
    fn o_ico_aponta_cada_lado_para_o_seu_png() {
        let imagens = vec![(16, vec![1, 2, 3]), (256, vec![4, 5, 6, 7])];
        let dados = ico(&imagens).unwrap();
        assert_eq!((u16_em(&dados, 0), u16_em(&dados, 2), u16_em(&dados, 4)), (0, 1, 2));
        // primeira entrada: 16 px, 3 bytes, logo depois das duas entradas
        assert_eq!(&dados[6..10], &[16, 16, 0, 0]);
        assert_eq!((u32_em(&dados, 14), u32_em(&dados, 18)), (3, 38));
        // segunda: 256 vira 0
        assert_eq!(&dados[22..26], &[0, 0, 0, 0]);
        assert_eq!((u32_em(&dados, 30), u32_em(&dados, 34)), (4, 41));
        assert_eq!(&dados[38..], &[1, 2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn o_ico_recusa_lado_que_nao_cabe() {
        assert!(ico(&[(300, vec![0])]).is_err());
    }

    #[test]
    fn os_dois_desenhos_do_repositorio_viram_png_do_lado_pedido() {
        let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let pastas = Pastas::em(assets.clone(), assets);
        for (arquivo, lado) in [("icones/app/app.svg", 48), ("icones/app/pequeno.svg", 16)] {
            let png = desenhar(&carregar(&pastas, arquivo).unwrap(), lado).unwrap();
            let figura = image::load_from_memory(&png).unwrap();
            assert_eq!((figura.width(), figura.height()), (lado, lado), "{arquivo}");
        }
    }
}
