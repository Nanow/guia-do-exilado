//! Os widgets por cima do jogo: o dos alarmes e o das notas fixadas — porte de `src/app/widgets/` e da
//! parte de widgets do `main.cjs` (`evalWidgets`, `createWidgetWindow`, o arrasto e o `widgets.json`).
//!
//! Como o HUD, o widget não tem regra: a janela principal manda o retrato pronto ([`WidgetsFrame`], montado
//! de `gde_core::tools::Tools::widgets`) e recebe de volta o botão apertado (`WidgetCommand`) ou o lugar
//! novo depois de um arrasto. Os desenhos estão em [`super::widget_alarm`] e [`super::widget_note`]; a janela
//! (onde fica, altura do conteúdo, arrasto) é a `widget_window`, só no Linux.

use serde::{Deserialize, Serialize};

use gde_core::config::{GameNames, Motion};
use gde_core::follow::card::{BuildCard, BuildNotice};
use gde_core::overlay::{self, Overlay, Point, Rect, Screen};
use gde_core::tools::{WidgetCommand, WidgetKind, WidgetSnapshot};
use gde_core::{Dictionary, UiLang};

/// O que os widgets mostram, e onde: o alarme, a nota, o card da "Minha build" e o aviso de etapa nova.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WidgetsFrame {
    /// O retrato, já sem o que não aparece: o tempo que corre num widget escondido não faz o retrato mudar.
    pub snap: WidgetSnapshot,
    /// O widget dos alarmes está à vista.
    pub alarm: bool,
    /// O widget das notas está à vista.
    pub note: bool,
    pub lang: UiLang,
    /// O idioma do jogo, para os termos do jogo nos textos.
    #[serde(default)]
    pub names: GameNames,
    pub motion: Motion,
    /// O nome do monitor do jogo. Vazio = o compositor escolhe.
    pub monitor: String,
    pub screen: Screen,
    /// O ajuste de tamanho dos overlays (`hud.scale`).
    pub scale: f64,
    /// Onde o jogador deixou cada um (o canto de cima à esquerda). `None` = o canto de fábrica.
    pub alarm_at: Option<Point>,
    pub note_at: Option<Point>,
    /// O card da "Minha build" (Alt+B), quando aberto.
    #[serde(default)]
    pub build: Option<BuildCard>,
    /// O aviso de etapa nova, enquanto está no ar.
    #[serde(default)]
    pub notice: Option<BuildNotice>,
    /// Onde o jogador deixou o card. `None` = o canto de fábrica.
    #[serde(default)]
    pub build_at: Option<Point>,
}

impl WidgetsFrame {
    pub fn dict(&self) -> Dictionary {
        Dictionary::new(self.lang).with_game(self.names)
    }

    /// O overlay de cada widget, de onde saem a largura e o zoom.
    pub const fn overlay(kind: WidgetKind) -> Overlay {
        match kind {
            WidgetKind::Alarm => Overlay::AlarmWidget,
            WidgetKind::Note => Overlay::NoteWidget,
            WidgetKind::Build => Overlay::BuildCard,
            WidgetKind::Notice => Overlay::BuildNotice,
        }
    }

    pub const fn shows(&self, kind: WidgetKind) -> bool {
        match kind {
            WidgetKind::Alarm => self.alarm,
            WidgetKind::Note => self.note,
            WidgetKind::Build => self.build.is_some(),
            WidgetKind::Notice => self.notice.is_some(),
        }
    }

    pub const fn at(&self, kind: WidgetKind) -> Option<Point> {
        match kind {
            WidgetKind::Alarm => self.alarm_at,
            WidgetKind::Note => self.note_at,
            WidgetKind::Build => self.build_at,
            WidgetKind::Notice => None,
        }
    }

    /// Quantos pixels da tela vale uma unidade deste widget.
    pub fn zoom(&self, kind: WidgetKind) -> f64 {
        Self::overlay(kind).zoom(self.screen, self.scale)
    }

    /// Onde o widget fica, com esta altura de conteúdo e o canto pedido (`None` = o de fábrica). Preso à tela:
    /// um lugar guardado com outro monitor não pode deixá-lo fora dela.
    pub fn place(&self, kind: WidgetKind, at: Option<Point>, content_height: i32) -> Rect {
        let overlay = Self::overlay(kind);
        let width = overlay.width(self.screen, self.scale);
        let height = overlay.fit_height(self.screen, content_height);
        match at {
            Some(at) => Rect {
                x: at.x.min(self.screen.right() - width).max(self.screen.x),
                y: at.y.min(self.screen.bottom() - height).max(self.screen.y),
                width,
                height,
            },
            None => overlay.place(self.screen, Point::default(), height, self.scale),
        }
    }
}

/// Pixels do desenho (tela de 1080p) em unidades do widget: a mesma régua fixa do HUD.
pub(crate) fn u(px: f32) -> f32 {
    px / overlay::DESIGN_SCALE as f32
}

/// O que o jogador faz num widget.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Pegou a alça: a janela começa a seguir o mouse.
    Grab,
    /// Um botão: quem age é a janela principal.
    Do(WidgetCommand),
}

#[cfg(test)]
mod testes {
    use super::*;

    pub(crate) fn quadro() -> WidgetsFrame {
        WidgetsFrame {
            snap: WidgetSnapshot::default(),
            alarm: true,
            note: true,
            lang: UiLang::PtBr,
            names: GameNames::En,
            motion: Motion::Full,
            monitor: "DP-1".into(),
            screen: Screen::new(2560, 1440),
            scale: 1.0,
            alarm_at: None,
            note_at: None,
            build: None,
            notice: None,
            build_at: None,
        }
    }

    /// Sem lugar guardado, cada um nasce no seu canto; com lugar, ele vale, preso à tela.
    #[test]
    fn o_lugar_guardado_vale_e_fica_na_tela() {
        let mut frame = quadro();
        let alarme = frame.place(WidgetKind::Alarm, None, 160);
        let nota = frame.place(WidgetKind::Note, None, 160);
        assert!(alarme.x > 1280 && nota.x < 1280, "cantos opostos: {alarme:?} {nota:?}");
        frame.alarm_at = Some(Point { x: 100, y: 200 });
        let guardado = frame.place(WidgetKind::Alarm, frame.at(WidgetKind::Alarm), 160);
        assert_eq!((guardado.x, guardado.y, guardado.height), (100, 200, 160));
        let fora = frame.place(WidgetKind::Note, Some(Point { x: 9000, y: -50 }), 160);
        assert_eq!((fora.right(), fora.y), (2560, 0));
        let comprido = frame.place(WidgetKind::Note, Some(Point { x: 0, y: 1000 }), 5000);
        assert!(comprido.y >= 0 && comprido.bottom() <= 1440, "{comprido:?}");
    }
}
