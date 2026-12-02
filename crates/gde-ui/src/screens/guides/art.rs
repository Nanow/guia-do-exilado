//! As imagens da aba Guias, embutidas no executável: as capas e a ilustração dos guias.
//!
//! As capas são WebP grandes e são abertas fora da interface ([`decode`]), como as ilustrações dos atos. Os ícones das
//! moedas ficam em [`crate::game_icons`], junto com os da Economia.

use iced::widget::image::Handle;

/// As capas e a ilustração dos guias, pelo caminho que os dados usam.
const PICTURES: &[(&str, &[u8])] = &[
    ("guias/craft-basico.webp", include_bytes!("../../../../../assets/guias/craft-basico.webp")),
    ("guias/defesas-capa.webp", include_bytes!("../../../../../assets/guias/defesas-capa.webp")),
    ("guias/equipamentos-capa.webp", include_bytes!("../../../../../assets/guias/equipamentos-capa.webp")),
    ("guias/regex-capa.webp", include_bytes!("../../../../../assets/guias/regex-capa.webp")),
];

/// Os caminhos de todas as capas e ilustrações.
pub fn pictures() -> impl Iterator<Item = &'static str> {
    PICTURES.iter().map(|(path, _)| *path)
}

/// A proporção (largura ÷ altura) das capas recortadas: a do cartão da biblioteca na janela padrão.
pub const COVER_ASPECT: f32 = 3.6;

/// Uma imagem aberta duas vezes: recortada na proporção da capa, e inteira.
#[derive(Debug, Clone)]
pub struct Picture {
    pub cover: Handle,
    pub full: Handle,
}

/// Abre uma capa (WebP). `None` quando o caminho não é de uma imagem embutida ou não decodifica.
pub fn decode(path: &str) -> Option<Picture> {
    let bytes = PICTURES.iter().find(|(known, _)| *known == path)?.1;
    open(bytes, 0.5)
}

/// Abre um WebP embutido e recorta a capa na proporção [`COVER_ASPECT`], com o corte vertical saindo de `top`
/// (0 = do alto, 0,5 = do meio).
///
/// O recorte é feito aqui, e não pelo `ContentFit::Cover` do iced: aquele desenha a imagem maior que a caixa e conta
/// com o renderizador para cortar a sobra, e o desenho sem placa de vídeo (tiny-skia) não corta — a capa saía por
/// cima do texto. Recortada antes e mostrada com `Contain`, ela nunca passa da caixa.
pub fn open(bytes: &[u8], top: f32) -> Option<Picture> {
    let picture = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (w, h) = picture.dimensions();
    let (fw, fh) = (w as f32, h as f32);
    let (x, y, cw, ch) = if fw / fh > COVER_ASPECT {
        let cut = (fh * COVER_ASPECT) as u32;
        ((w - cut) / 2, 0, cut, h)
    } else {
        let cut = (fw / COVER_ASPECT) as u32;
        (0, ((h - cut) as f32 * top.clamp(0.0, 1.0)) as u32, w, cut)
    };
    let cover = image::imageops::crop_imm(&picture, x, y, cw, ch).to_image();
    Some(Picture {
        cover: Handle::from_rgba(cw, ch, cover.into_raw()),
        full: Handle::from_rgba(w, h, picture.into_raw()),
    })
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_capa_abre() {
        for path in pictures() {
            assert!(decode(path).is_some(), "{path}");
        }
        assert!(decode("guias/nao-existe.webp").is_none());
    }
}
