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

/// A altura máxima da capa recortada, em pixels: o cartão a mostra com até 160 de altura, e a imagem leva o dobro, para
/// continuar nítida com a escala do app em 2.
pub const COVER_MAX_H: u32 = 320;

/// A altura máxima da ilustração inteira de um guia: o bloco a mostra com 320 de altura (o dobro, pela escala).
const GUIDE_FULL_H: u32 = 640;

/// Abre uma capa (WebP). `None` quando o caminho não é de uma imagem embutida ou não decodifica.
pub fn decode(path: &str) -> Option<Picture> {
    let bytes = PICTURES.iter().find(|(known, _)| *known == path)?.1;
    open(bytes, 0.5, GUIDE_FULL_H)
}

/// Abre um WebP embutido e recorta a capa na proporção [`COVER_ASPECT`], com o corte vertical saindo de `top`
/// (0 = do alto, 0,5 = do meio).
///
/// O recorte é feito aqui, e não pelo `ContentFit::Cover` do iced: aquele desenha a imagem maior que a caixa e conta
/// com o renderizador para cortar a sobra, e o desenho sem placa de vídeo (tiny-skia) não corta — a capa saía por
/// cima do texto. Recortada antes e mostrada com `Contain`, ela nunca passa da caixa.
///
/// As duas saem já no tamanho de uso: a capa com até [`COVER_MAX_H`] de altura, a inteira com até `full_max_h`. As das
/// Builds têm 1500×1500 e eram guardadas assim, 11,5 MB cada (a inteira e o recorte) para um cartão de 150 de altura e
/// uma página de 280: a aba somava 133 MB (medido no Windows em 10/12/2026, `docs/OTIMIZACAO.md`). Encolhidas, ~2,7 MB.
pub fn open(bytes: &[u8], top: f32, full_max_h: u32) -> Option<Picture> {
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
    let cover = fit_height(&*image::imageops::crop_imm(&picture, x, y, cw, ch), COVER_MAX_H);
    let full = fit_height(&picture, full_max_h);
    drop(picture);
    Some(Picture {
        cover: Handle::from_rgba(cover.width(), cover.height(), cover.into_raw()),
        full: Handle::from_rgba(full.width(), full.height(), full.into_raw()),
    })
}

/// A imagem com no máximo `max_h` de altura, na mesma proporção. Menor que isso, vai como está.
fn fit_height<I>(source: &I, max_h: u32) -> image::RgbaImage
where
    I: image::GenericImageView<Pixel = image::Rgba<u8>>,
{
    let (w, h) = source.dimensions();
    if h <= max_h.max(1) {
        let mut copy = image::RgbaImage::new(w, h);
        // A cópia de uma imagem do mesmo tamanho não falha.
        let _ = image::GenericImage::copy_from(&mut copy, source, 0, 0);
        return copy;
    }
    let width = ((u64::from(w) * u64::from(max_h)) / u64::from(h)).max(1) as u32;
    image::imageops::resize(source, width, max_h, image::imageops::FilterType::CatmullRom)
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

    /// As capas saem no tamanho de uso, na proporção certa; a imagem menor que o limite não cresce.
    #[test]
    fn as_capas_saem_no_tamanho_de_uso() {
        for path in pictures() {
            let picture = decode(path).expect(path);
            let (cover, full) = (dims(&picture.cover), dims(&picture.full));
            assert!(cover.1 <= COVER_MAX_H && full.1 <= GUIDE_FULL_H, "{path}: {cover:?} {full:?}");
            let aspect = cover.0 as f32 / cover.1 as f32;
            assert!((aspect - COVER_ASPECT).abs() < 0.05, "{path}: {aspect}");
        }
        let small = image::RgbaImage::from_pixel(40, 20, image::Rgba([1, 2, 3, 255]));
        assert_eq!(fit_height(&small, 320).dimensions(), (40, 20));
        assert_eq!(fit_height(&small, 10).dimensions(), (20, 10));
    }

    fn dims(handle: &Handle) -> (u32, u32) {
        match handle {
            Handle::Rgba { width, height, .. } => (*width, *height),
            other => panic!("esperava uma imagem aberta: {other:?}"),
        }
    }
}
