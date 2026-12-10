//! Geometria dos overlays: tamanho, zoom e onde cada um aparece.
//!
//! Porte das funções de `electron/main.cjs` (`overlayZoom`, `hudSize`, `itemWidth`, `placeItemWindow`,
//! `placeMacroWindow`, `placeRegexWindow`, `placePriceWindow`, `widgetDefaultPosition`,
//! `defaultHudPosition`, `createHudWindow`). **Tudo aqui é conta** — nenhuma janela, nenhum sistema
//! operacional — então a regra "conferido em 1080p e 1440p", do aceite dos overlays, é um `cargo test`,
//! não um olhar na tela.
//!
//! Os overlays escalam com a **altura** da tela, como o Exile-UI: 1080p = 100%, 1440p ≈ 133%,
//! 4K ≈ 200%, e o jogador ainda ajusta em Configurações → HUD. Quanto vale "100%" está em
//! [`BASE_SCALE`], que na migração não é o mesmo número do app em Electron.

use crate::config::{Hud, Position};

/// Arredondamento do JavaScript (`Math.round`): meio sempre para cima, inclusive no negativo.
/// O `f64::round` do Rust manda o meio negativo para longe do zero (−0,5 → −1), e a diferença
/// apareceria em tela com origem negativa (monitor à esquerda do principal).
fn round(valor: f64) -> i32 {
    (valor + 0.5).floor() as i32
}

/// Quanto vale 100% numa tela de 1080p.
///
/// O app em Electron usa 0,8 aqui. Na migração o autor pediu 1,20 e, depois de ver o HUD dentro do jogo
/// num 1440p, **0,90** (as duas decisões de 01/12/2026). É 75% do tamanho anterior, e 12,5% maior que no
/// app publicado.
///
/// Abaixo de 1, o `iced_winit` 0.14 desenha o conteúdo menor que a janela (0,80 pinta 80%). **O motor dos
/// overlays no Linux não tem esse defeito** (medido a 0,84: pinta tudo). Vale lembrar quando o Windows entrar,
/// porque lá os overlays são do `iced_winit`, e num 1080p o zoom nasce em 0,90.
///
/// Os dois apps mostram tamanhos diferentes lendo o **mesmo** `hud.scale`: o arquivo continua compatível,
/// só a aparência diverge. O `hud.scale` do jogador segue multiplicando este valor.
pub const BASE_SCALE: f64 = 0.90;

/// Quantos pixels do desenho vale uma unidade de overlay. É a **régua** em que o HUD foi desenhado, e não o
/// tamanho dele na tela: mudar o [`BASE_SCALE`] encolhe o HUD por igual; mudar isto o deforma, porque os
/// espaços e os ícones mudariam e o texto não.
pub const DESIGN_SCALE: f64 = 1.20;

/// Altura de tela que vale 100%.
const BASE_HEIGHT: f64 = 1080.0;

/// Limites do zoom, como no app em Electron.
const ZOOM_MIN: f64 = 0.4;
const ZOOM_MAX: f64 = 3.0;

/// Uma tela do sistema, em pixels. A origem pode ser negativa (monitor à esquerda do principal).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Screen {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Screen {
    /// Uma tela começando na origem — o caso comum, e o que os testes usam.
    pub const fn new(width: i32, height: i32) -> Self {
        Self { x: 0, y: 0, width, height }
    }

    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }
}

/// Onde e com que tamanho um overlay vai aparecer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    pub const fn right(self) -> i32 {
        self.x + self.width
    }

    pub const fn bottom(self) -> i32 {
        self.y + self.height
    }
}

/// Um ponto da tela (o cursor, normalmente).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

/// O zoom dos overlays nesta tela, já com o ajuste do jogador.
///
/// `user` fora do intervalo ou estranho (0, negativo, NaN) vale 1, como o `Number(x) || 1` do app
/// atual: config esquisita não pode fazer o overlay desaparecer.
pub fn zoom(screen: Screen, user: f64) -> f64 {
    let user = if user.is_finite() && user > 0.0 { user } else { 1.0 };
    let bruto = (f64::from(screen.height) / BASE_HEIGHT) * BASE_SCALE * user;
    bruto.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// Os overlays. Cada um tem a sua largura, o seu zoom e a sua regra de posição.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Overlay {
    /// O HUD da campanha: tamanho fixo, posição guardada, arrastável.
    Hud,
    /// Popup de item e de waystone — 30% menor que os outros (pedido dos jogadores).
    Item,
    /// Menu de macros de chat.
    MacroMenu,
    /// Menu rápido de regex (teclas 1–9).
    RegexMenu,
    /// Janela de checagem de preço, com a prévia do anúncio.
    Price,
    /// Widget de alarme.
    AlarmWidget,
    /// Widget de nota fixa.
    NoteWidget,
    /// O card da "Minha build" (Alt+B): arrastável, nasce à esquerda do jogo, como no `upstream`.
    BuildCard,
    /// O aviso de etapa nova da "Minha build": no alto, no meio, e some sozinho.
    BuildNotice,
}

impl Overlay {
    /// Multiplicador em cima do zoom da tela.
    const fn own_scale(self) -> f64 {
        match self {
            // 30% menor.
            Self::Item => 0.7,
            // Os dois menus rápidos são um pouco menores (dimensões compactas).
            Self::MacroMenu | Self::RegexMenu => 0.95,
            Self::Hud | Self::Price | Self::AlarmWidget | Self::NoteWidget | Self::BuildCard | Self::BuildNotice => 1.0,
        }
    }

    /// Largura antes do zoom.
    const fn base_width(self) -> f64 {
        match self {
            Self::Hud => 440.0,
            Self::Item => 600.0,
            Self::MacroMenu | Self::RegexMenu => 400.0,
            Self::Price => 575.0,
            Self::AlarmWidget => 300.0,
            Self::NoteWidget => 330.0,
            // As medidas do `upstream` (`follow-window.cjs`, `notice-window.cjs`).
            Self::BuildCard => 420.0,
            Self::BuildNotice => 440.0,
        }
    }

    /// Altura antes do zoom, para quando o conteúdo ainda não falou (a janela nasce e depois se
    /// ajusta). O HUD é o único de altura fixa.
    pub const fn base_height(self) -> f64 {
        match self {
            Self::Hud => 300.0,
            Self::Item => 300.0,
            Self::MacroMenu => 300.0,
            Self::RegexMenu | Self::Price => 400.0,
            Self::AlarmWidget => 120.0,
            Self::NoteWidget => 140.0,
            Self::BuildCard => 520.0,
            Self::BuildNotice => 90.0,
        }
    }

    /// Quanto deste overlay cabe de folga na tela: a altura nunca passa disso.
    const fn vertical_margin(self) -> i32 {
        match self {
            // A janela de preço usa quase toda a altura.
            Self::Price => 12,
            _ => 20,
        }
    }

    /// O zoom deste overlay nesta tela.
    pub fn zoom(self, screen: Screen, user: f64) -> f64 {
        zoom(screen, user) * self.own_scale()
    }

    /// A largura deste overlay nesta tela.
    pub fn width(self, screen: Screen, user: f64) -> i32 {
        round(self.base_width() * self.zoom(screen, user))
    }

    /// A altura com que ele nasce, antes de o conteúdo dizer o tamanho de verdade.
    pub fn start_height(self, screen: Screen, user: f64) -> i32 {
        round(self.base_height() * self.zoom(screen, user))
    }

    /// A altura mais alta que este overlay pode ter nesta tela: ela menos a folga. Conteúdo mais alto que isso é cortado,
    /// então quem pode passar dela (o card da "Minha build" com tudo aberto) rola por dentro.
    pub const fn max_height(self, screen: Screen) -> i32 {
        screen.height - self.vertical_margin()
    }

    /// A altura final: o que o conteúdo pediu, sem passar da tela.
    pub fn fit_height(self, screen: Screen, content_height: i32) -> i32 {
        content_height.min(self.max_height(screen)).max(1)
    }

    /// Onde este overlay aparece, dado o cursor e a altura que o conteúdo pediu.
    ///
    /// Não vale para o [`Overlay::Hud`], que tem posição guardada — esse é o [`hud_rect`].
    pub fn place(self, screen: Screen, cursor: Point, content_height: i32, user: f64) -> Rect {
        let w = self.width(screen, user);
        let h = self.fit_height(screen, content_height);
        let z = zoom(screen, user);
        match self {
            // O HUD não é posicionado pelo cursor; cair aqui é usar a função errada, então vale a
            // posição padrão dele.
            Self::Hud => Rect { x: default_hud_x(screen, w), y: screen.bottom() - h, width: w, height: h },

            // À direita do cursor; se não couber, à esquerda. O eixo Y fica um terço acima dele.
            Self::Item => {
                let mut x = cursor.x + 28;
                if x + w > screen.right() {
                    x = cursor.x - w - 28;
                }
                let y = clamp(cursor.y - round(f64::from(h) / 3.0), screen.y + 10, screen.bottom() - h - 10);
                Rect { x, y, width: w, height: h }
            }

            // Centrado no cursor, nos dois eixos, sem sair da tela.
            Self::MacroMenu => {
                let x = clamp(cursor.x - round(f64::from(w) / 2.0), screen.x + 10, screen.right() - w - 10);
                let y = clamp(cursor.y - round(f64::from(h) / 2.0), screen.y + 10, screen.bottom() - h - 10);
                Rect { x, y, width: w, height: h }
            }

            // Sempre junto ao mouse: à direita, ou à esquerda se não couber — e depois preso à tela.
            Self::RegexMenu => {
                let mut x = cursor.x + 24;
                if x + w > screen.right() - 10 {
                    x = cursor.x - w - 24;
                }
                let x = clamp(x, screen.x + 10, screen.right() - w - 10);
                let y = clamp(cursor.y - round(f64::from(h) / 3.0), screen.y + 10, screen.bottom() - h - 10);
                Rect { x, y, width: w, height: h }
            }

            // Como no Exiled Exchange 2: ao lado do painel lateral do jogo, do lado oposto ao
            // cursor. O painel do jogo ocupa 986/1600 da altura da tela.
            Self::Price => {
                let panel = round(f64::from(screen.height) * (986.0 / 1600.0));
                let x = if cursor.x - screen.x > screen.width / 2 {
                    screen.right() - panel - w
                } else {
                    screen.x + panel
                };
                Rect { x: x.max(screen.x), y: screen.y + 6, width: w, height: h }
            }

            // Os widgets não seguem o cursor: nascem no canto e depois o jogador arrasta.
            //
            // O app em Electron não prende os widgets à tela — eles são cartões pequenos e sempre
            // cabem. Aqui eles são presos, sem margem, para o `nenhum_overlay_passa_da_borda`
            // valer para todos: com cartão de tamanho normal a conta dá exatamente o mesmo canto
            // de hoje, e só um conteúdo absurdo encosta no limite em vez de sair da tela.
            Self::AlarmWidget | Self::NoteWidget => {
                let (x, y) = if self == Self::AlarmWidget {
                    (screen.right() - round((self.base_width() + 24.0) * z), screen.y + round(90.0 * z))
                } else {
                    (screen.x + round(24.0 * z), screen.y + round(140.0 * z))
                };
                Rect {
                    x: clamp(x, screen.x, screen.right() - w),
                    y: clamp(y, screen.y, screen.bottom() - h),
                    width: w,
                    height: h,
                }
            }

            // Como no `upstream`: o card a 2% da largura e 10% da altura do jogo, o aviso centrado a 3% do alto.
            Self::BuildCard | Self::BuildNotice => {
                let (x, y) = if self == Self::BuildCard {
                    (screen.x + round(f64::from(screen.width) * 0.02), screen.y + round(f64::from(screen.height) * 0.1))
                } else {
                    (screen.x + (screen.width - w) / 2, screen.y + round(f64::from(screen.height) * 0.03))
                };
                Rect {
                    x: clamp(x, screen.x, screen.right() - w),
                    y: clamp(y, screen.y, screen.bottom() - h),
                    width: w,
                    height: h,
                }
            }
        }
    }
}

// ─────────────────────────────── o HUD ───────────────────────────────

/// Versão do formato da posição guardada. Posição gravada com um HUD de outro tamanho é
/// descartada, como no app em Electron (`posV`).
pub const HUD_POS_VERSION: u32 = 3;

/// Altura suposta quando `posH` não foi gravado, igual ao app em Electron.
const HUD_POS_FALLBACK_HEIGHT: i32 = 134;

/// Tamanho do HUD nesta tela.
pub fn hud_size(screen: Screen, user: f64) -> (i32, i32) {
    (Overlay::Hud.width(screen, user), Overlay::Hud.start_height(screen, user))
}

fn default_hud_x(screen: Screen, width: i32) -> i32 {
    screen.x + round(f64::from(screen.width - width) / 2.0)
}

/// Posição inicial: embaixo, no meio da tela — o jogo costuma rodar em tela cheia sem bordas.
pub fn default_hud_position(screen: Screen, user: f64) -> Position {
    let (w, h) = hud_size(screen, user);
    Position { x: default_hud_x(screen, w), y: screen.bottom() - h }
}

/// Onde o HUD vai aparecer: a posição guardada, se ela servir, ou a padrão.
///
/// Duas regras herdadas do app em Electron:
/// - posição gravada com outra versão do formato (`posV` ≠ 3) é descartada;
/// - se a altura do HUD mudou desde que a posição foi gravada, a borda **de baixo** fica onde
///   estava — o jogador deixou o HUD "encostado embaixo", e é isso que ele espera de volta.
pub fn hud_rect(screen: Screen, hud: &Hud, user: f64) -> Rect {
    let (w, h) = hud_size(screen, user);
    let guardada = hud.pos.filter(|_| hud.pos_v == Some(HUD_POS_VERSION));
    let Some(pos) = guardada else {
        let padrao = default_hud_position(screen, user);
        return Rect { x: padrao.x, y: padrao.y, width: w, height: h };
    };
    let altura_antiga = hud.pos_h.unwrap_or(HUD_POS_FALLBACK_HEIGHT);
    let y = if altura_antiga == h { pos.y } else { pos.y - (h - altura_antiga) };
    Rect { x: pos.x, y, width: w, height: h }
}

/// O que gravar na config depois de o jogador arrastar o HUD.
pub fn hud_saved_position(rect: Rect) -> (Position, i32, u32) {
    (Position { x: rect.x, y: rect.y }, rect.height, HUD_POS_VERSION)
}

/// O HUD como ele vai para a tela: com a altura que o conteúdo pediu.
///
/// O [`hud_rect`] tem altura fixa, que é a que vai para o arquivo. Quem manda na tela é o conteúdo, e a
/// borda **de baixo** é a que não se mexe — a mesma regra do `posH`. Presa à tela: com o HUD encostado
/// em cima, um passo comprido empurra para baixo em vez de sair do monitor.
pub fn hud_fit(screen: Screen, place: Rect, content_height: i32) -> Rect {
    let height = content_height.min(screen.height).max(1);
    Rect {
        x: clamp(place.x, screen.x, screen.right() - place.width),
        y: clamp(place.bottom() - height, screen.y, screen.bottom() - height),
        width: place.width,
        height,
    }
}

/// O contrário do [`hud_fit`]: de onde o HUD está na tela para o retângulo de altura fixa do arquivo.
pub fn hud_unfit(screen: Screen, shown: Rect, user: f64) -> Rect {
    let (width, height) = hud_size(screen, user);
    Rect { x: shown.x, y: shown.bottom() - height, width, height }
}

fn clamp(valor: i32, minimo: i32, maximo: i32) -> i32 {
    // O app em Electron escreve `max(min_, min(v, max_))`: com a tela menor que o overlay, o mínimo
    // ganha. Invertido (`clamp`) o Rust entraria em pânico, então a ordem importa.
    valor.min(maximo).max(minimo)
}

#[cfg(test)]
mod testes {
    use super::*;

    const FHD: Screen = Screen::new(1920, 1080);
    const QHD: Screen = Screen::new(2560, 1440);
    const UHD: Screen = Screen::new(3840, 2160);

    /// A escala acompanha a altura da tela. O `BASE_SCALE` da migração é 0,90, não o 0,8 do app
    /// em Electron — a proporção entre as resoluções é que tem de bater.
    #[test]
    fn o_zoom_segue_a_altura_da_tela() {
        assert!((zoom(FHD, 1.0) - 0.90).abs() < 1e-9, "1080p = 100% = BASE_SCALE");
        // 1440/1080 × 0,90 = 1,2
        assert!((zoom(QHD, 1.0) - 1.2).abs() < 1e-9);
        // 2160/1080 × 0,90 = 1,8
        assert!((zoom(UHD, 1.0) - 1.8).abs() < 1e-9);
        // O que importa para o aceite dos overlays: 1440p é 4/3 de 1080p, em qualquer BASE_SCALE.
        assert!((zoom(QHD, 1.0) / zoom(FHD, 1.0) - 4.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn o_ajuste_do_jogador_multiplica_e_os_limites_valem() {
        assert!((zoom(FHD, 1.25) - 1.125).abs() < 1e-9);
        assert!((zoom(FHD, 0.5) - 0.45).abs() < 1e-9);
        // O teto corta: 4K com ajuste 2,5 daria 4,5.
        assert!((zoom(UHD, 2.5) - ZOOM_MAX).abs() < 1e-9);
        // Uma tela minúscula não some: o piso vale.
        assert!((zoom(Screen::new(800, 240), 1.0) - ZOOM_MIN).abs() < 1e-9);
    }

    /// Config estranha não pode fazer o overlay desaparecer (o `Number(x) || 1` do app em Electron).
    #[test]
    fn ajuste_estranho_vale_um() {
        for esquisito in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(
                (zoom(FHD, esquisito) - BASE_SCALE).abs() < 1e-9,
                "ajuste {esquisito} devia valer 1"
            );
        }
    }

    /// O aceite dos overlays: a escala pela altura funcionando em 1080p **e** em 1440p.
    #[test]
    fn o_hud_cresce_de_1080p_para_1440p() {
        let (w_fhd, h_fhd) = hud_size(FHD, 1.0);
        let (w_qhd, h_qhd) = hud_size(QHD, 1.0);
        assert_eq!((w_fhd, h_fhd), (396, 270), "440×300 com zoom 0,90");
        assert_eq!((w_qhd, h_qhd), (528, 360), "440×300 com zoom 1,20");
        assert!(w_qhd > w_fhd && h_qhd > h_fhd, "1440p tem de dar overlay maior");
        // A proporção do HUD não muda com a resolução.
        let proporcao = |w: i32, h: i32| f64::from(w) / f64::from(h);
        assert!((proporcao(w_fhd, h_fhd) - proporcao(w_qhd, h_qhd)).abs() < 0.01);
    }

    /// O pedido do autor: 75% do tamanho que o HUD tinha (base 1,20), em toda tela, sem mexer no `hud.scale`
    /// que o app em Electron também lê.
    #[test]
    fn o_hud_tem_75_por_cento_do_tamanho_anterior() {
        for (tela, antes) in [(FHD, (528, 360)), (QHD, (704, 480)), (UHD, (1056, 720))] {
            let (largura, altura) = hud_size(tela, 1.0);
            assert_eq!((largura, altura), (antes.0 * 3 / 4, antes.1 * 3 / 4));
        }
    }

    /// Quem já tinha arrastado o HUD grande: a borda de baixo fica onde estava.
    #[test]
    fn a_posicao_gravada_com_o_hud_grande_continua_valendo() {
        let grande = Hud {
            pos: Some(Position { x: 969, y: 960 }),
            pos_h: Some(480),
            pos_v: Some(HUD_POS_VERSION),
            ..Hud::default()
        };
        let agora = hud_rect(QHD, &grande, 1.0);
        assert_eq!((agora.x, agora.bottom()), (969, 1440));
        assert_eq!((agora.width, agora.height), (528, 360));
    }

    /// O conteúdo muda de altura a cada passo: a borda de baixo fica onde o jogador deixou.
    #[test]
    fn a_altura_do_conteudo_cresce_para_cima() {
        for tela in [FHD, QHD, UHD] {
            let lugar = hud_rect(tela, &Hud::default(), 1.0);
            let baixo = hud_fit(tela, lugar, 200);
            let alto = hud_fit(tela, lugar, 520);
            assert_eq!(baixo.bottom(), lugar.bottom());
            assert_eq!(alto.bottom(), lugar.bottom());
            assert_eq!((baixo.height, alto.height), (200, 520));
            assert_eq!((baixo.x, baixo.width), (lugar.x, lugar.width));
        }
    }

    #[test]
    fn o_hud_nunca_sai_da_tela() {
        let esquerda = Screen { x: -1920, y: 0, width: 1920, height: 1080 };
        for tela in [FHD, QHD, esquerda] {
            let (w, h) = hud_size(tela, 1.0);
            for (x, y) in [(-9999, -9999), (9999, 9999), (tela.x, tela.y - h), (tela.right(), tela.bottom())] {
                for altura in [1, 250, 560, 9999] {
                    let r = hud_fit(tela, Rect { x, y, width: w, height: h }, altura);
                    assert!(r.x >= tela.x && r.right() <= tela.right(), "{r:?} em {tela:?}");
                    assert!(r.y >= tela.y && r.bottom() <= tela.bottom(), "{r:?} em {tela:?}");
                }
            }
        }
    }

    /// Arrastar e abrir de novo dá no mesmo lugar, qualquer que seja a altura do passo.
    #[test]
    fn a_posicao_arrastada_vai_para_o_arquivo_e_volta() {
        for altura in [180, 411, 561] {
            let (w, _) = hud_size(QHD, 1.0);
            let na_tela = Rect { x: 300, y: 40, width: w, height: altura };
            let (pos, pos_h, pos_v) = hud_saved_position(hud_unfit(QHD, na_tela, 1.0));
            let hud = Hud { pos: Some(pos), pos_h: Some(pos_h), pos_v: Some(pos_v), ..Hud::default() };
            assert_eq!(hud_fit(QHD, hud_rect(QHD, &hud, 1.0), altura), na_tela);
        }
    }

    #[test]
    fn o_popup_de_item_e_30_porcento_menor() {
        let item = Overlay::Item.zoom(FHD, 1.0);
        let hud = Overlay::Hud.zoom(FHD, 1.0);
        assert!((item / hud - 0.7).abs() < 1e-9, "item = {item}, hud = {hud}");
        assert_eq!(Overlay::Item.width(FHD, 1.0), 378, "600 × 0,90 × 0,7");
    }

    #[test]
    fn os_dois_menus_rapidos_tem_a_mesma_largura() {
        for tela in [FHD, QHD, UHD] {
            assert_eq!(
                Overlay::MacroMenu.width(tela, 1.0),
                Overlay::RegexMenu.width(tela, 1.0),
                "em {}x{}",
                tela.width,
                tela.height
            );
        }
        assert_eq!(Overlay::RegexMenu.width(FHD, 1.0), 342, "400 × 0,90 × 0,95");
    }

    #[test]
    fn a_posicao_padrao_do_hud_e_embaixo_no_meio() {
        let pos = default_hud_position(FHD, 1.0);
        let (w, h) = hud_size(FHD, 1.0);
        assert_eq!(pos.x, (1920 - w) / 2);
        assert_eq!(pos.y, 1080 - h);
    }

    #[test]
    fn posicao_guardada_com_o_formato_velho_e_descartada() {
        let hud = Hud { pos: Some(Position { x: 10, y: 20 }), pos_v: Some(2), ..Hud::default() };
        let rect = hud_rect(FHD, &hud, 1.0);
        let padrao = default_hud_position(FHD, 1.0);
        assert_eq!((rect.x, rect.y), (padrao.x, padrao.y));
    }

    #[test]
    fn posicao_guardada_e_aproveitada() {
        let (_, h) = hud_size(FHD, 1.0);
        let hud = Hud {
            pos: Some(Position { x: 100, y: 700 }),
            pos_h: Some(h),
            pos_v: Some(HUD_POS_VERSION),
            ..Hud::default()
        };
        let rect = hud_rect(FHD, &hud, 1.0);
        assert_eq!((rect.x, rect.y), (100, 700));
    }

    /// O HUD ficou mais alto desde que a posição foi gravada: a borda de baixo não se move.
    #[test]
    fn hud_mais_alto_mantem_a_borda_de_baixo() {
        let (_, h) = hud_size(FHD, 1.0);
        let antiga = h - 40;
        let hud = Hud {
            pos: Some(Position { x: 100, y: 700 }),
            pos_h: Some(antiga),
            pos_v: Some(HUD_POS_VERSION),
            ..Hud::default()
        };
        let rect = hud_rect(FHD, &hud, 1.0);
        assert_eq!(rect.y, 700 - 40);
        assert_eq!(rect.y + rect.height, 700 + antiga, "a base fica onde estava");
    }

    /// Sem `posH` o app em Electron supõe 134; a conta tem de ser a mesma.
    #[test]
    fn sem_pos_h_a_altura_suposta_e_134() {
        let (_, h) = hud_size(FHD, 1.0);
        let hud = Hud {
            pos: Some(Position { x: 0, y: 900 }),
            pos_h: None,
            pos_v: Some(HUD_POS_VERSION),
            ..Hud::default()
        };
        assert_eq!(hud_rect(FHD, &hud, 1.0).y, 900 - (h - HUD_POS_FALLBACK_HEIGHT));
    }

    #[test]
    fn o_que_e_gravado_volta_igual() {
        let (w, h) = hud_size(QHD, 1.0);
        let rect = Rect { x: 300, y: 1000, width: w, height: h };
        let (pos, pos_h, pos_v) = hud_saved_position(rect);
        let hud = Hud { pos: Some(pos), pos_h: Some(pos_h), pos_v: Some(pos_v), ..Hud::default() };
        assert_eq!(hud_rect(QHD, &hud, 1.0), rect);
    }

    #[test]
    fn o_popup_de_item_vai_para_a_direita_do_cursor() {
        let r = Overlay::Item.place(FHD, Point { x: 500, y: 500 }, 300, 1.0);
        assert_eq!(r.x, 528, "cursor + 28");
    }

    #[test]
    fn sem_espaco_a_direita_o_popup_de_item_vira_para_a_esquerda() {
        let w = Overlay::Item.width(FHD, 1.0);
        let r = Overlay::Item.place(FHD, Point { x: 1900, y: 500 }, 300, 1.0);
        assert_eq!(r.x, 1900 - w - 28);
    }

    #[test]
    fn nenhum_overlay_passa_da_borda_de_baixo() {
        let cantos = [
            Point { x: 0, y: 0 },
            Point { x: 1919, y: 1079 },
            Point { x: 960, y: 1079 },
            Point { x: 0, y: 1079 },
        ];
        let tipos = [
            Overlay::Item,
            Overlay::MacroMenu,
            Overlay::RegexMenu,
            Overlay::Price,
            Overlay::AlarmWidget,
            Overlay::NoteWidget,
            Overlay::BuildCard,
            Overlay::BuildNotice,
        ];
        for tela in [FHD, QHD, UHD] {
            for tipo in tipos {
                for cursor in cantos {
                    let alto = tela.height * 2; // conteúdo pedindo mais do que a tela tem
                    let r = tipo.place(tela, cursor, alto, 1.0);
                    assert!(
                        r.y >= tela.y && r.y + r.height <= tela.bottom(),
                        "{tipo:?} saiu da tela {}x{} com o cursor em {cursor:?}: {r:?}",
                        tela.width,
                        tela.height
                    );
                }
            }
        }
    }

    /// Os menus rápidos e os widgets também não passam das bordas laterais.
    #[test]
    fn os_menus_nao_passam_das_bordas_laterais() {
        for tela in [FHD, QHD, UHD] {
            for tipo in [Overlay::MacroMenu, Overlay::RegexMenu] {
                for x in [0, 10, tela.width / 2, tela.width - 1] {
                    let r = tipo.place(tela, Point { x, y: 540 }, 300, 1.0);
                    assert!(
                        r.x >= tela.x && r.x + r.width <= tela.right(),
                        "{tipo:?} saiu pela lateral com o cursor em x={x}: {r:?}"
                    );
                }
            }
        }
    }

    /// A janela de preço fica ao lado do painel lateral do jogo, do lado oposto ao cursor, como no
    /// Exiled Exchange 2. A conta é a do app em Electron; o que mudou é o tamanho.
    ///
    /// Com `BASE_SCALE` 0,90 ela tem 518 px num 1080p e cabe ao lado do painel do jogo (666 px), mas os
    /// dois lados ainda caem perto do meio da tela: `2 × painel + largura` quase enche a largura dela. Por
    /// isso o teste confere a fórmula, e não a relação "um à esquerda do outro", que depende do tamanho.
    #[test]
    fn a_janela_de_preco_foge_do_cursor() {
        let esquerda = Overlay::Price.place(FHD, Point { x: 100, y: 500 }, 400, 1.0);
        let direita = Overlay::Price.place(FHD, Point { x: 1800, y: 500 }, 400, 1.0);
        let painel = round(1080.0 * (986.0 / 1600.0));
        let largura = Overlay::Price.width(FHD, 1.0);

        assert_eq!(esquerda.x, painel, "cursor à esquerda → logo depois do painel do jogo");
        assert_eq!(direita.x, (1920 - painel - largura).max(0), "cursor à direita → do outro lado");
        assert_ne!(esquerda.x, direita.x, "o lado tem de mudar com o cursor");
        assert_eq!(esquerda.y, 6, "sempre colada no topo");
    }

    /// Numa tela com origem negativa (monitor à esquerda do principal) nada vaza para o vizinho.
    #[test]
    fn tela_com_origem_negativa_tambem_prende_tudo() {
        let tela = Screen { x: -1920, y: 0, width: 1920, height: 1080 };
        for tipo in [Overlay::Item, Overlay::MacroMenu, Overlay::RegexMenu, Overlay::Price] {
            let r = tipo.place(tela, Point { x: -960, y: 540 }, 400, 1.0);
            assert!(r.y >= tela.y && r.y + r.height <= tela.bottom(), "{tipo:?}: {r:?}");
            assert!(r.x >= tela.x, "{tipo:?} vazou para o monitor vizinho: {r:?}");
        }
    }

    /// Com o conteúdo pequeno, a altura é a do conteúdo; com o conteúdo grande, a da tela.
    #[test]
    fn a_altura_vem_do_conteudo_ate_a_tela_encher() {
        assert_eq!(Overlay::RegexMenu.fit_height(FHD, 180), 180);
        assert_eq!(Overlay::RegexMenu.fit_height(FHD, 5000), 1080 - 20);
        assert_eq!(Overlay::Price.fit_height(FHD, 5000), 1080 - 12, "a de preço usa quase tudo");
    }

    /// O widget de alarme nasce no canto de cima à direita; o de nota, à esquerda.
    #[test]
    fn os_widgets_nascem_em_cantos_opostos() {
        let alarme = Overlay::AlarmWidget.place(FHD, Point::default(), 120, 1.0);
        let nota = Overlay::NoteWidget.place(FHD, Point::default(), 140, 1.0);
        assert!(alarme.x > FHD.width / 2, "alarme à direita: {alarme:?}");
        assert!(nota.x < FHD.width / 2, "nota à esquerda: {nota:?}");
        assert_eq!(alarme.x, 1920 - round((300.0 + 24.0) * BASE_SCALE));
        assert_eq!(nota.y, round(140.0 * BASE_SCALE));
    }

    /// O arredondamento é o do JavaScript: meio para cima, inclusive no negativo.
    #[test]
    fn o_arredondamento_e_o_do_javascript() {
        assert_eq!(round(0.5), 1);
        assert_eq!(round(1.5), 2);
        assert_eq!(round(-0.5), 0, "o Rust puro daria -1");
        assert_eq!(round(-1.5), -1);
        assert_eq!(round(2.4), 2);
    }
}
