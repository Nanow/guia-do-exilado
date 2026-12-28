//! O ponto que o ícone da bandeja ganha enquanto há versão nova, igual no Linux e no Windows.
//!
//! É só conta de pixel, sem sistema nenhum: o ícone entra em RGBA e sai com um disco no canto de cima, à direita, e um
//! vão transparente em volta dele, para o ponto não grudar no desenho. A cor vem de quem chama (o tema da interface).

use image::RgbaImage;

/// O raio do ponto e a largura do vão em volta dele, para um ícone deste lado. O ponto tem perto de dois quintos do
/// lado: nos 16 pixels da bandeja ainda se vê de longe (6 pixels) e deixa a maior parte do desenho à mostra. Com um
/// quarto do lado de raio, conferido na bandeja do Windows em 28/12/2026, ele cobria meio ícone.
fn measures(side: f32) -> (f32, f32) {
    ((side * 0.19).max(3.0), (side / 16.0).max(1.0))
}

/// Pinta o ponto de aviso no ícone, na cor dada (vermelho, verde, azul).
pub fn paint(icon: &mut RgbaImage, [red, green, blue]: [u8; 3]) {
    let (width, height) = icon.dimensions();
    let (radius, gap) = measures(width.min(height) as f32);
    let (center_x, center_y) = (width as f32 - radius, radius);
    for (x, y, pixel) in icon.enumerate_pixels_mut() {
        let far = ((x as f32 + 0.5 - center_x).powi(2) + (y as f32 + 0.5 - center_y).powi(2)).sqrt();
        // Quanto deste pixel o vão e o disco cobrem: a borda dos dois sai suave.
        let cleared = (radius + gap + 0.5 - far).clamp(0.0, 1.0);
        let covered = (radius + 0.5 - far).clamp(0.0, 1.0);
        if cleared > 0.0 {
            pixel.0[3] = (f32::from(pixel.0[3]) * (1.0 - cleared)).round() as u8;
        }
        if covered > 0.0 {
            // Onde o disco chega o vão já limpou tudo: a cor entra sozinha, com a cobertura como opacidade.
            pixel.0 = [red, green, blue, (covered * 255.0).round() as u8];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOT: [u8; 3] = [0xff, 0x9b, 0x4a];

    #[test]
    fn o_ponto_fica_no_canto_e_o_resto_do_icone_nao_muda() {
        for side in [16_u32, 24, 32, 48, 64] {
            let mut icon = RgbaImage::from_pixel(side, side, image::Rgba([10, 20, 30, 255]));
            paint(&mut icon, DOT);
            assert_eq!(icon.dimensions(), (side, side));
            let (radius, gap) = measures(side as f32);
            let middle = icon.get_pixel((side as f32 - radius) as u32, radius as u32);
            assert_eq!(middle.0, [0xff, 0x9b, 0x4a, 255], "{side}: o meio do ponto é da cor, inteiro");
            assert_eq!(icon.get_pixel(0, side - 1).0, [10, 20, 30, 255], "{side}: o canto oposto fica como estava");
            assert_eq!(icon.get_pixel(0, 0).0, [10, 20, 30, 255], "{side}: o canto de cima à esquerda também");
            // Entre o ponto e o desenho há um vão: nenhum pixel inteiro do desenho encosta no disco.
            for (x, y, pixel) in icon.enumerate_pixels() {
                let far = ((x as f32 + 0.5 - (side as f32 - radius)).powi(2) + (y as f32 + 0.5 - radius).powi(2)).sqrt();
                if pixel.0 == [10, 20, 30, 255] {
                    assert!(far >= radius + gap, "{side}: o desenho encosta no ponto em {x},{y}");
                }
            }
        }
    }
}
