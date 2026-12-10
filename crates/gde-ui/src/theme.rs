//! Tema do app: as mesmas cores, a mesma escala de texto e as mesmas fontes do `styles.scss`.
//!
//! Um token do CSS = uma constante aqui. Nada de cor escrita solta no meio de uma tela: se não
//! existe token, é porque o visual não previu aquele caso.

use iced::{Background, Color, Font};

/// Converte `#rrggbb` em `Color`, para a constante ficar igual ao token do CSS.
const fn hex(r: u8, g: u8, b: u8) -> Color {
    Color { r: r as f32 / 255.0, g: g as f32 / 255.0, b: b as f32 / 255.0, a: 1.0 }
}

/// O mesmo tom com outra opacidade (o `rgba(...)` do CSS).
pub const fn with_alpha(color: Color, alpha: f32) -> Color {
    Color { a: alpha, ..color }
}

/// O mesmo tom apagado, para o estado desabilitado (o `opacity: 0.4` do CSS). Diferente do
/// `with_alpha`: aqui a opacidade que já existia é reduzida, não trocada.
pub const fn faded(color: Color) -> Color {
    Color { a: color.a * DISABLED, ..color }
}

/// O mesmo tom mais escuro, sem mexer na opacidade.
pub fn darker(color: Color, amount: f32) -> Color {
    let k = 1.0 - amount.clamp(0.0, 1.0);
    Color { r: color.r * k, g: color.g * k, b: color.b * k, ..color }
}

// ── cores (`:root` do styles.scss) ──
pub const BG: Color = hex(0x0c, 0x0b, 0x0a);
pub const BG_2: Color = hex(0x11, 0x0f, 0x0d);
pub const PANEL: Color = hex(0x15, 0x12, 0x0f);
pub const PANEL_2: Color = hex(0x1b, 0x17, 0x13);
pub const LINE: Color = hex(0x2b, 0x24, 0x1d);
pub const LINE_2: Color = hex(0x3a, 0x2f, 0x25);
pub const COPPER: Color = hex(0xc2, 0x7a, 0x43);
pub const COPPER_2: Color = hex(0xe3, 0x9a, 0x5b);
pub const COPPER_DIM: Color = hex(0x7d, 0x4e, 0x2c);
/// Brilho do `.btn.primary` (o `box-shadow` com `rgba(227, 120, 50, …)`).
pub const COPPER_GLOW: Color = hex(0xe3, 0x78, 0x32);
pub const EMBER: Color = hex(0xff, 0x9b, 0x4a);
pub const TEXT: Color = hex(0xef, 0xe5, 0xd5);
pub const TEXT_2: Color = hex(0xd6, 0xc8, 0xb2);
pub const MUTED: Color = hex(0xa9, 0x9b, 0x87);
pub const TITLE: Color = hex(0xf1, 0xe6, 0xd6);
pub const BLUE: Color = hex(0x9c, 0xc0, 0xf0);
pub const BLUE_2: Color = hex(0x6f, 0x9a, 0xd6);
pub const OK: Color = hex(0x7f, 0xd1, 0x8b);
pub const EDGE: Color = hex(0xe8, 0xd3, 0x6a);
pub const WARN: Color = hex(0xf0, 0xa0, 0x4b);
pub const DANGER: Color = hex(0xec, 0x6a, 0x5a);

// ── tags dos modificadores (Craft) ──
// Uma cor por tag, como no Craft of Exile: os elementos pela cor de sempre no jogo (fogo vermelho-alaranjado, frio azul
// gelo, raio amarelo, caos roxo, físico cor de osso), as defesas e os recursos (vida carmim, mana azul, escudo de
// energia ciano, armadura cinza, evasão verde, resistência areia), o elemental verde-água, o crítico magenta e o
// conjurador lilás. As que aparecem juntas no mesmo modificador (ataque, elemental, fogo, crítico) ficam bem diferentes.
// As outras usam os tokens de cima (`tag_color`, na tela do Craft). Claras o bastante para texto pequeno no painel.
pub const TAG_FIRE: Color = hex(0xf0, 0x7a, 0x4a);
pub const TAG_COLD: Color = hex(0x7c, 0xb8, 0xec);
pub const TAG_LIGHTNING: Color = hex(0xec, 0xd8, 0x5c);
pub const TAG_CHAOS: Color = hex(0xbc, 0x8e, 0xe8);
pub const TAG_PHYSICAL: Color = hex(0xd2, 0xbe, 0x9a);
pub const TAG_ELEMENTAL: Color = hex(0x62, 0xc9, 0xb4);
pub const TAG_LIFE: Color = hex(0xe4, 0x5e, 0x80);
pub const TAG_MANA: Color = hex(0x74, 0x90, 0xe8);
pub const TAG_ENERGY_SHIELD: Color = hex(0x84, 0xd6, 0xe0);
pub const TAG_ARMOUR: Color = hex(0xb6, 0xae, 0xa4);
pub const TAG_EVASION: Color = hex(0x8e, 0xce, 0x7c);
pub const TAG_RESISTANCE: Color = hex(0xd9, 0xc0, 0x86);
pub const TAG_CASTER: Color = hex(0xb0, 0xaa, 0xf2);
pub const TAG_CRITICAL: Color = hex(0xe2, 0x8e, 0xd2);

/// O escurecido do clique. No CSS o `:active` empurrava o botão 1px para baixo; o iced não mexe na
/// posição do conteúdo pelo estilo, então o botão afunda escurecendo o fundo.
pub const SINK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.22 };

/// `opacity: 0.4` — quanto um controle desabilitado apaga, no CSS.
pub const DISABLED: f32 = 0.4;
/// Quanto apaga o ícone de uma opção que não é a escolhida (a moeda dos valores do Craft): menos que o desabilitado,
/// porque ela continua clicável.
pub const UNCHOSEN: f32 = 0.55;

/// Cor da marca no cabeçalho (`.brand .name`).
pub const BRAND_TEXT: Color = hex(0xec, 0xe0, 0xcf);
/// Cor da aba ativa (`.nav-item.active`).
pub const NAV_ACTIVE: Color = hex(0xff, 0xf3, 0xe2);

// ── os tons do botão (o `.btn` e o `.btn.primary` do design system) ──
/// Alto e baixo do botão comum: um degradê quase apagado.
pub const BTN_TOP: Color = hex(0x1c, 0x18, 0x14);
pub const BTN_BOTTOM: Color = hex(0x14, 0x11, 0x10);
/// Alto e baixo do que está quente: botão primário, opção escolhida, losango aceso.
pub const FORGE_TOP: Color = hex(0x3a, 0x24, 0x16);
pub const FORGE_BOTTOM: Color = hex(0x22, 0x15, 0x0d);
/// Texto sobre o que está quente.
pub const FORGE_TEXT: Color = hex(0xf6, 0xe2, 0xcc);

// ── o estandarte da marca (as mesmas cores de `assets/marca/estandarte.svg`) ──
pub const CLOTH_TOP: Color = hex(0x5b, 0x17, 0x17);
pub const CLOTH_MID: Color = hex(0x3d, 0x0f, 0x10);
pub const CLOTH_END: Color = hex(0x24, 0x09, 0x09);
pub const CLOTH_EDGE: Color = hex(0x6e, 0x2a, 0x22);
pub const ROD_DARK: Color = hex(0x6b, 0x4a, 0x30);
pub const ROD_LIGHT: Color = hex(0xd3, 0x9b, 0x67);
pub const ROD_KNOB: Color = hex(0xa8, 0x77, 0x4c);
pub const ROSE: Color = hex(0xd4, 0x9a, 0x66);

/// `--radius: 10px` — painéis e cartões.
pub const RADIUS: f32 = 10.0;
/// Botões, campos e botão de ícone.
pub const RADIUS_SM: f32 = 8.0;
/// Pílulas: chips, selos, filtros e a bolinha das opções.
pub const RADIUS_PILL: f32 = 999.0;

// ── fontes ──
/// `--font-title: 'Cinzel'` — títulos, abas, rótulos em versal.
pub fn title_font() -> Font {
    Font::with_name("Cinzel")
}

/// `--font-body: 'EB Garamond'` — texto corrido e números.
pub fn body_font() -> Font {
    Font::with_name("EB Garamond")
}

/// Letra de largura fixa, para as buscas: nela `|`, `l` e `I` não se confundem. É a do sistema: uma busca é
/// feita de letras comuns, que qualquer fonte tem.
///
/// No Windows, a Consolas pelo nome. Com a família genérica (`Font::MONOSPACE`) o cosmic-text abre **todas** as fontes
/// de largura fixa que cobrem a escrita do texto, para contar quantos caracteres cada uma tem, e no Windows isso inclui
/// as chinesas e a japonesa (SimSun, SimSun-ExtB e ExtG, MS Gothic): ~50 MB mapeados para sempre na primeira busca
/// (medido em 10/12/2026, `docs/OTIMIZACAO.md`). A Consolas vem com o Windows desde o Vista; sem ela, o texto cai no
/// fallback comum (Segoe UI). No Linux continua a genérica: lá isso não foi medido.
pub fn code_font() -> Font {
    if cfg!(windows) {
        Font::with_name("Consolas")
    } else {
        Font::MONOSPACE
    }
}

pub const CINZEL: &[u8] = include_bytes!("../../../assets/fontes/Cinzel.ttf");
pub const EB_GARAMOND: &[u8] = include_bytes!("../../../assets/fontes/EBGaramond.ttf");

// ── escala de texto ──

/// Os tokens `--fs-*`, em `rem`. Use só estes: etiqueta miúda, legenda, secundário, corpo, destaque, subtítulo,
/// título de seção, título de página, números grandes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fs {
    /// A etiqueta miúda, que acompanha um texto sem disputar com ele: as tags embaixo de cada modificador no Craft (na
    /// pool, no Planejador e no item; desde 09/12/2026).
    Xxs,
    Xs,
    Sm,
    Md,
    Lg,
    Xl,
    X2l,
    X3l,
    Display,
}

impl Fs {
    const fn rem(self) -> f32 {
        match self {
            Self::Xxs => 0.72,
            Self::Xs => 0.85,
            Self::Sm => 0.95,
            Self::Md => 1.05,
            Self::Lg => 1.20,
            Self::Xl => 1.50,
            Self::X2l => 2.00,
            Self::X3l => 2.60,
            Self::Display => 3.60,
        }
    }
}

/// A base da escala no design system, em pixels da janela padrão (1320×820). Toda medida do
/// desenho é escrita nesta régua e convertida por [`Theme::px`].
pub const DESIGN_ROOT: f32 = 17.0;

/// A escala da interface com que o desenho foi feito (a "Escala da interface" padrão, 110%).
const DESIGN_SCALE: f32 = 1.1;

/// Tamanho do `rem` para uma largura de janela: a mesma reta do `clamp()` do `styles.scss`
/// (`0.68vw` de inclinação, de 15 a 24), só que passando pelos **17 px** do design system na janela
/// padrão. O app em Electron passa por 17,8 nesse ponto; o desenho aprovado em 01/12/2026 foi
/// feito na base 17, e o pedido do autor é que os tamanhos fiquem como no desenho.
pub fn root_size(window_width: f32) -> f32 {
    const BASE: f32 = DESIGN_ROOT / DESIGN_SCALE - 0.68 * 12.0;
    (BASE + 0.68 * window_width / 100.0).clamp(15.0, ROOT_MAX)
}

/// O maior `rem` que a reta do [`root_size`] alcança (a janela bem larga).
const ROOT_MAX: f32 = 24.0;

/// Degradê de cima para baixo. O iced só tem degradê reto, e é o que o desenho usa.
pub fn vertical(top: Color, bottom: Color) -> Background {
    ramp(180.0, &[(0.0, top), (1.0, bottom)])
}

/// Degradê da esquerda para a direita.
pub fn horizontal(stops: &[(f32, Color)]) -> Background {
    ramp(90.0, stops)
}

/// Degradê em qualquer ângulo, medido como no CSS (90 = para a direita, 180 = para baixo).
pub fn ramp(degrees: f32, stops: &[(f32, Color)]) -> Background {
    let base = iced::gradient::Linear::new(iced::Degrees(degrees));
    let linear = stops.iter().fold(base, |g, (at, color)| g.add_stop(*at, *color));
    Background::Gradient(linear.into())
}

/// O fundo de "você está aqui": a etapa atual, o item do menu, a opção destacada.
pub fn here() -> Background {
    horizontal(&[(0.0, with_alpha(COPPER_DIM, 0.55)), (1.0, with_alpha(COPPER_DIM, 0.05))])
}

/// Largura da janela padrão, em pixels do desenho.
const DESIGN_WIDTH: f32 = 1320.0;

/// O tema em uso: guarda só o que muda com a janela e com os ajustes do jogador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    root: f32,
    width: f32,
    /// Quantos pixels da tela vale uma unidade de interface: a escala do app × a do monitor.
    pixel: f32,
}

impl Theme {
    /// Tema para a largura atual da janela (em pontos de interface, já com a escala do app).
    pub fn for_width(window_width: f32) -> Self {
        Self { root: root_size(window_width), width: window_width, pixel: DESIGN_SCALE }
    }

    /// O mesmo tema, sabendo quantos pixels da tela vale uma unidade.
    pub fn at(self, pixel: f32) -> Self {
        Self { pixel: if pixel.is_finite() && pixel > 0.0 { pixel } else { self.pixel }, ..self }
    }

    /// Quanto da largura do desenho cabe na janela: 1 na janela padrão, menos quando a escala da
    /// interface ou uma janela estreita deixam menos lugar. É por aqui que as telas se adaptam.
    pub fn room(self) -> f32 {
        self.width / self.px(DESIGN_WIDTH)
    }

    /// O mesmo tema para o que sobra da janela depois de `taken` pontos de interface (um menu lateral): quem se adapta
    /// pelo [`Theme::room`] passa a se medir pelo lugar que tem ao lado dele. O texto e as medidas não mudam.
    pub fn without(self, taken: f32) -> Self {
        Self { width: (self.width - taken.max(0.0)).max(0.0), ..self }
    }

    /// Quantos pixels da tela vale uma unidade de interface. Só o desenho dos ícones precisa saber.
    pub fn pixel(self) -> f32 {
        self.pixel
    }

    /// Tamanho de um token de texto, em pontos.
    pub fn fs(self, token: Fs) -> f32 {
        self.root * token.rem()
    }

    /// Base da escala, para quem precisa de uma medida relativa (espaçamentos de bloco).
    pub fn root(self) -> f32 {
        self.root
    }

    /// Uma medida do desenho (pixels da janela padrão) em unidades de interface.
    ///
    /// É por aqui que altura, largura e espaço entram nas telas: na janela padrão o resultado é o
    /// pixel do desenho, e numa janela mais larga tudo cresce junto com o texto, como o `rem`.
    pub fn px(self, design: f32) -> f32 {
        design * self.root / DESIGN_ROOT
    }

    /// Quantos pixels da tela uma medida do desenho chega a ocupar com a escala de agora (a do app × a do monitor), na
    /// janela mais larga, com o `rem` no máximo. Uma imagem aberta com essa altura fica nítida em qualquer tamanho de
    /// janela, e não fica mais pesada que isso.
    pub fn most_pixels(self, design: f32) -> u32 {
        (design * ROOT_MAX / DESIGN_ROOT * self.pixel).ceil() as u32
    }
}

impl Default for Theme {
    fn default() -> Self {
        // 1320 pontos de janela ÷ 1,1 de escala = a janela padrão do app.
        Self::for_width(1200.0)
    }
}

/// Paleta base do iced, para os estilos prontos dos widgets caírem perto do tema.
pub fn palette() -> iced::theme::Palette {
    iced::theme::Palette {
        background: BG,
        text: TEXT,
        primary: COPPER,
        success: OK,
        warning: WARN,
        danger: DANGER,
    }
}

/// O tema do iced usado pela aplicação.
pub fn iced_theme() -> iced::Theme {
    iced::Theme::custom("Guia do Exilado".to_owned(), palette())
}

/// `letter-spacing` não existe no iced: para rótulos curtos em versal, espaçar à mão chega perto.
///
/// O espaço tem de ser **fino e sem quebra** (U+202F): com o espaço fino comum (U+2009) o texto
/// quebra uma letra por linha quando falta largura, e o menu virou uma coluna de letras.
pub fn spaced(text: &str) -> String {
    text.chars().map(|c| c.to_string()).collect::<Vec<_>>().join("\u{202F}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_escala_de_texto_segue_a_largura_da_janela() {
        // 1200 unidades × 1,1 = a janela padrão de 1320 px, onde a base tem de dar os 17 do desenho.
        assert!((root_size(1200.0) * DESIGN_SCALE - DESIGN_ROOT).abs() < 0.01, "janela padrão");
        assert_eq!(root_size(300.0), 15.0, "janela estreita prende no mínimo");
        assert_eq!(root_size(4000.0), 24.0, "janela larga prende no máximo");
    }

    #[test]
    fn os_tokens_de_texto_estao_na_ordem() {
        let theme = Theme::for_width(1200.0);
        let sizes = [Fs::Xs, Fs::Sm, Fs::Md, Fs::Lg, Fs::Xl, Fs::X2l, Fs::X3l, Fs::Display]
            .map(|token| theme.fs(token));
        assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]), "{sizes:?}");
        // Na janela padrão cada token cai no tamanho do design system (14, 16, 18, 20, 26, 34, 44, 61).
        let desenho = [14.0, 16.0, 18.0, 20.0, 26.0, 34.0, 44.0, 61.0];
        for (unidades, px) in sizes.iter().zip(desenho) {
            assert!((unidades * DESIGN_SCALE - px).abs() < 0.6, "{unidades} não dá {px} px");
        }
    }

    #[test]
    fn a_medida_do_desenho_vira_o_mesmo_pixel_na_janela_padrao() {
        let theme = Theme::for_width(1200.0);
        for px in [33.0, 44.0, 64.0, 300.0, 720.0] {
            assert!((theme.px(px) * DESIGN_SCALE - px).abs() < 0.05, "{px}");
        }
        // Janela mais larga, tudo maior: as medidas crescem junto com o texto.
        assert!(Theme::for_width(1800.0).px(64.0) > theme.px(64.0));
    }

    #[test]
    fn a_folga_da_janela_e_um_na_janela_padrao() {
        assert!((Theme::for_width(1200.0).room() - 1.0).abs() < 0.01);
        assert!(Theme::for_width(880.0).room() < 0.8, "em 150% cabe bem menos");
    }

    /// Ao lado de um menu, a subtela tem menos lugar, mas o texto e as medidas continuam os da janela.
    #[test]
    fn ao_lado_de_um_menu_sobra_menos_lugar_e_o_texto_e_o_mesmo() {
        let janela = Theme::for_width(1200.0);
        let resto = janela.without(janela.px(260.0));
        assert!((resto.room() - (1320.0 - 260.0) / 1320.0).abs() < 0.01, "{}", resto.room());
        assert_eq!((resto.fs(Fs::Md), resto.px(64.0)), (janela.fs(Fs::Md), janela.px(64.0)));
        assert_eq!(janela.without(-5.0), janela, "não ganha lugar");
        assert_eq!(janela.without(5000.0).room(), 0.0, "nem fica com menos que nada");
    }

    #[test]
    fn espacar_usa_espaco_fino_sem_quebra() {
        assert_eq!(spaced("ABC"), "A\u{202F}B\u{202F}C");
        assert!(!spaced("ABC").contains('\u{2009}'), "U+2009 quebra o rótulo por letra");
    }
}
