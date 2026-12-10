//! As imagens da aba Guias, embutidas no executável: as capas e a ilustração dos guias.
//!
//! As capas são WebP grandes e são abertas fora da interface ([`decode`]), como as ilustrações dos atos. Os ícones das
//! moedas ficam em [`crate::game_icons`], junto com os da Economia.

use iced::widget::image::Handle;

use crate::theme::Theme;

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

/// Com que altura, em pixels, uma imagem é aberta: a capa recortada e a inteira. Sai da escala da tela
/// ([`Fit::of`]): a imagem tem os pixels que a tela vai mostrar, nem menos (borrada) nem mais (memória à toa).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    pub cover: u32,
    pub full: u32,
}

impl Fit {
    /// Para uma capa mostrada com até `cover` de altura e uma inteira com até `full` (medidas do desenho), na escala do
    /// tema: o tanto que elas chegam a ocupar na janela mais larga ([`Theme::most_pixels`]).
    pub fn of(theme: Theme, cover: f32, full: f32) -> Self {
        Self { cover: theme.most_pixels(cover), full: theme.most_pixels(full) }
    }

    /// Estas imagens servem para mostrar as de `other` sem esticar.
    pub fn covers(self, other: Self) -> bool {
        self.cover >= other.cover && self.full >= other.full
    }
}

/// A altura da capa no cartão maior da biblioteca (o do guia em destaque).
pub const COVER_TALL: f32 = 160.0;

/// A altura da ilustração inteira num bloco de guia.
pub const FULL_TALL: f32 = 320.0;

/// As alturas das capas e ilustrações dos Guias, na escala do tema.
pub fn guide_fit(theme: Theme) -> Fit {
    Fit::of(theme, COVER_TALL, FULL_TALL)
}

/// Abre uma capa (WebP). `None` quando o caminho não é de uma imagem embutida ou não decodifica.
pub fn decode(path: &str, fit: Fit) -> Option<Picture> {
    let bytes = PICTURES.iter().find(|(known, _)| *known == path)?.1;
    open(bytes, 0.5, fit)
}

/// Abre um WebP embutido e recorta a capa na proporção [`COVER_ASPECT`], com o corte vertical saindo de `top`
/// (0 = do alto, 0,5 = do meio).
///
/// O recorte é feito aqui, e não pelo `ContentFit::Cover` do iced: aquele desenha a imagem maior que a caixa e conta
/// com o renderizador para cortar a sobra, e o desenho sem placa de vídeo (tiny-skia) não corta — a capa saía por
/// cima do texto. Recortada antes e mostrada com `Contain`, ela nunca passa da caixa.
///
/// As duas saem já no tamanho de uso, o do [`Fit`]: a capa com até `fit.cover` de altura, a inteira com até
/// `fit.full`. As das Builds tinham 1500×1500 (hoje, 1000×1000) e eram guardadas assim, 11,5 MB cada (a inteira e o
/// recorte) para um cartão de 150 de altura e uma página de 280: a aba somava 133 MB (medido no Windows em 10/12/2026,
/// `docs/OTIMIZACAO.md`). Encolhidas, ~1,5 MB na escala padrão.
pub fn open(bytes: &[u8], top: f32, fit: Fit) -> Option<Picture> {
    let picture = image::DynamicImage::ImageRgba8(image::load_from_memory(bytes).ok()?.into_rgba8());
    let (w, h) = (picture.width(), picture.height());
    let (fw, fh) = (w as f32, h as f32);
    let (x, y, cw, ch) = if fw / fh > COVER_ASPECT {
        let cut = (fh * COVER_ASPECT) as u32;
        ((w - cut) / 2, 0, cut, h)
    } else {
        let cut = (fw / COVER_ASPECT) as u32;
        (0, ((h - cut) as f32 * top.clamp(0.0, 1.0)) as u32, w, cut)
    };
    // O recorte sai numa cópia (o da capa de uma imagem das Builds, ~1 MB), solta logo depois de encolhido.
    let cover = fit_height(&picture.crop_imm(x, y, cw, ch), fit.cover);
    let full = fit_height(&picture, fit.full);
    drop(picture);
    Some(Picture {
        cover: Handle::from_rgba(cover.width(), cover.height(), cover.into_raw()),
        full: Handle::from_rgba(full.width(), full.height(), full.into_raw()),
    })
}

/// A imagem com no máximo `max_h` de altura, na mesma proporção. Menor que isso, vai como está.
///
/// Pelos métodos do `DynamicImage`, e não pelo `imageops::resize` genérico, que é compilado dentro do `gde-ui`: no
/// perfil de teste (sem otimização), só encolher as imagens das Builds levava ~5 s. Os do `DynamicImage` vêm prontos do
/// `image`, que o `Cargo.toml` otimiza também ali. O resultado é o mesmo: por dentro, é o mesmo `imageops::resize`.
fn fit_height(source: &image::DynamicImage, max_h: u32) -> image::RgbaImage {
    let (w, h) = (source.width(), source.height());
    if h <= max_h.max(1) {
        return source.to_rgba8();
    }
    let width = ((u64::from(w) * u64::from(max_h)) / u64::from(h)).max(1) as u32;
    source.resize_exact(width, max_h, image::imageops::FilterType::CatmullRom).into_rgba8()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn toda_capa_abre() {
        for path in pictures() {
            assert!(decode(path, guide_fit(Theme::default())).is_some(), "{path}");
        }
        assert!(decode("guias/nao-existe.webp", guide_fit(Theme::default())).is_none());
    }

    /// As capas saem no tamanho de uso, na proporção certa; a imagem menor que o limite não cresce.
    #[test]
    fn as_capas_saem_no_tamanho_de_uso() {
        let fit = guide_fit(Theme::default());
        for path in pictures() {
            let picture = decode(path, fit).expect(path);
            let (cover, full) = (dims(&picture.cover), dims(&picture.full));
            assert!(cover.1 <= fit.cover && full.1 <= fit.full, "{path}: {cover:?} {full:?}");
            let aspect = cover.0 as f32 / cover.1 as f32;
            assert!((aspect - COVER_ASPECT).abs() < 0.05, "{path}: {aspect}");
        }
        let small = image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(40, 20, image::Rgba([1, 2, 3, 255])));
        assert_eq!(fit_height(&small, 320).dimensions(), (40, 20));
        assert_eq!(fit_height(&small, 10).dimensions(), (20, 10));
    }

    /// A altura acompanha a escala da tela: com o Windows a 200%, a imagem tem o dobro de pixels, e não fica esticada
    /// (até 10/12/2026 o limite era fixo, pensado só para a escala do app em 2).
    #[test]
    fn a_altura_acompanha_a_escala_da_tela() {
        let normal = Theme::default();
        let dobro = normal.at(normal.pixel() * 2.0);
        let (fit, maior) = (guide_fit(normal), guide_fit(dobro));
        assert!(maior.full >= fit.full * 2 - 1 && maior.cover >= fit.cover * 2 - 1, "{fit:?} {maior:?}");
        assert!(maior.covers(fit) && !fit.covers(maior));
        // Na janela mais larga possível, a ilustração do bloco ocupa no máximo a altura aberta.
        let larga = Theme::for_width(10_000.0).at(dobro.pixel());
        assert!(larga.px(FULL_TALL) * larga.pixel() <= maior.full as f32);
    }

    fn dims(handle: &Handle) -> (u32, u32) {
        match handle {
            Handle::Rgba { width, height, .. } => (*width, *height),
            other => panic!("esperava uma imagem aberta: {other:?}"),
        }
    }
}
