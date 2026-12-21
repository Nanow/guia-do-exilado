//! A janela de um overlay que abre junto ao mouse: o popup de item e os menus rápidos.
//!
//! Como a do HUD, ela não fala com o compositor: devolve uma lista de [`Step`] e se testa sem Wayland. O
//! que muda é o lugar, que sai do mouse e da altura do conteúdo ([`Overlay::place`]). Como a altura só se
//! sabe depois de medir, **o conteúdo fica escondido até a janela assentar**.
//!
//! **A janela é reaproveitada.** Um menu que vira outro, ou um item copiado atrás do outro, troca o conteúdo
//! e o lugar da mesma superfície. Destruir uma e criar outra em seguida faz a placa de vídeo esperar até um
//! segundo (medido, com o Vulkan): duas trocas rápidas e o processo parecia congelado, com o teclado na mão.
//!
//! [`Overlay::place`]: gde_core::overlay::Overlay::place

use iced::window;

use gde_core::overlay::Rect;

use super::measure::Report;
use super::stage::{size_of, Margins, Step};
use super::PopupFrame;

/// Um overlay à vista (ou assentando).
#[derive(Debug)]
pub struct Shown<F> {
    pub id: window::Id,
    pub frame: F,
    /// Onde ele está.
    pub rect: Rect,
    regions: Vec<(i32, i32, i32, i32)>,
    /// A janela chegou ao tamanho do conteúdo: pode desenhar.
    pub settled: bool,
    /// A linha destacada, nos menus.
    pub selected: usize,
}

impl<F: PopupFrame> Shown<F> {
    /// Ancorado embaixo à esquerda, como o HUD.
    fn margins(&self) -> Margins {
        Margins::of(self.frame.spot().screen, self.rect)
    }

    fn place(&self, height: i32) -> Rect {
        let spot = self.frame.spot();
        self.frame.kind().place(spot.screen, spot.cursor, height, spot.scale)
    }

    /// Esta janela serve para mostrar isto? Ela não troca de monitor, de largura nem de dono do teclado.
    fn suits(&self, frame: &F) -> bool {
        let (here, there) = (self.frame.spot(), frame.spot());
        here.monitor == there.monitor
            && here.screen == there.screen
            && here.scale == there.scale
            && self.frame.kind().width(here.screen, here.scale) == frame.kind().width(there.screen, there.scale)
            && self.frame.keyboard() == frame.keyboard()
    }
}

/// A janela de um overlay que segue o mouse.
#[derive(Debug)]
pub struct Popup<F> {
    pub shown: Option<Shown<F>>,
}

impl<F> Default for Popup<F> {
    fn default() -> Self {
        Self { shown: None }
    }
}

impl<F: PopupFrame> Popup<F> {
    /// O overlay desta janela, se for este.
    pub fn at(&self, id: window::Id) -> Option<&Shown<F>> {
        self.shown.as_ref().filter(|shown| shown.id == id)
    }

    /// Aberto, e ainda escondido à espera do tamanho.
    pub fn settling(&self) -> bool {
        self.shown.as_ref().is_some_and(|shown| !shown.settled)
    }

    /// O app mandou mostrar, trocar o conteúdo ou esconder.
    pub(super) fn update(&mut self, frame: Option<F>) -> Vec<Step> {
        let Some(frame) = frame else { return self.hide() };
        match &mut self.shown {
            // O mesmo overlay com outro conteúdo (a lista abriu, uma nota mudou): fica onde está, e a
            // próxima medida acerta a altura.
            Some(shown)
                if shown.frame.serial() == frame.serial()
                    && shown.frame.spot() == frame.spot() =>
            {
                shown.frame = frame;
                Vec::new()
            }
            // Outro item, ou outro menu: a mesma janela, escondida até a medida nova dizer onde e de que
            // tamanho ela fica.
            Some(shown) if shown.suits(&frame) => {
                shown.selected = frame.first_row();
                shown.frame = frame;
                shown.settled = false;
                Vec::new()
            }
            _ => {
                let mut steps = self.hide();
                steps.push(self.open(frame));
                steps
            }
        }
    }

    fn open(&mut self, frame: F) -> Step {
        let spot = frame.spot();
        let kind = frame.kind();
        let height = kind.start_height(spot.screen, spot.scale);
        let rect = kind.place(spot.screen, spot.cursor, height, spot.scale);
        let frame_first = frame.first_row();
        let shown = Shown {
            id: window::Id::unique(),
            frame,
            rect,
            regions: Vec::new(),
            settled: false,
            selected: frame_first,
        };
        let step = Step::Open {
            id: shown.id,
            size: size_of(rect),
            margins: shown.margins(),
            monitor: shown.frame.spot().monitor.clone(),
            keyboard: shown.frame.keyboard(),
        };
        self.shown = Some(shown);
        step
    }

    pub(super) fn hide(&mut self) -> Vec<Step> {
        self.shown.take().map(|shown| Step::Close(shown.id)).into_iter().collect()
    }

    /// O layout mudou: a altura, a janela e as partes clicáveis são estas.
    pub(super) fn measured(&mut self, id: window::Id, report: &Report) -> Vec<Step> {
        let Some(shown) = self.shown.as_mut().filter(|shown| shown.id == id) else { return Vec::new() };
        // A medida do conteúdo de antes não diz nada sobre este.
        if report.key != shown.frame.serial() {
            return Vec::new();
        }
        let zoom = shown.frame.zoom();
        let before = (shown.rect, shown.margins());
        shown.rect = shown.place(report.pixels(zoom));

        let mut steps = Vec::new();
        // O lugar vai antes do tamanho: quando a janela chega ao tamanho novo, já está onde devia.
        if before.1 != shown.margins() {
            steps.push(Step::Move(shown.id, shown.margins()));
        }
        if size_of(before.0) != size_of(shown.rect) {
            steps.push(Step::Size(shown.id, size_of(shown.rect)));
        }
        let regions = report.regions(zoom);
        if regions != shown.regions || !steps.is_empty() {
            shown.regions = regions;
            steps.push(Step::Region(shown.id, shown.regions.clone()));
        }
        // Um pixel de folga: a altura da janela vem em unidades e volta arredondada.
        let window = (f64::from(report.window) * zoom).round() as i32;
        if (window - shown.rect.height).abs() <= 1 {
            shown.settled = true;
        }
        steps
    }

    /// Esperou demais pelo tamanho: aparece como está. Melhor fora do lugar por um instante do que nunca.
    pub fn give_up_settling(&mut self) {
        if let Some(shown) = &mut self.shown {
            shown.settled = true;
        }
    }

    /// A superfície deixou de existir. `true` = era esta, e ninguém pediu.
    pub fn closed(&mut self, id: window::Id) -> bool {
        let lost = self.at(id).is_some();
        if lost {
            self.shown = None;
        }
        lost
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::Motion;
    use gde_core::item::card::{ItemCard, ItemLink};
    use gde_core::overlay::{Overlay, Point, Screen};
    use gde_core::UiLang;

    use crate::overlays::{ItemFrame, MacroFrame, MenuFrame, RegexFrame, Spot};

    const QHD: Screen = Screen::new(2560, 1440);

    fn spot(x: i32, y: i32) -> Spot {
        Spot { monitor: "DP-1".into(), screen: QHD, scale: 1.0, cursor: Point { x, y } }
    }

    fn item(serial: u64, x: i32, y: i32) -> ItemFrame {
        ItemFrame {
            serial,
            card: ItemCard::Links(ItemLink::ALL.to_vec()),
            lang: UiLang::PtBr,
            names: Default::default(),
            motion: Motion::Full,
            spot: spot(x, y),
            clicks_blocked: false,
            build: None,
        }
    }

    fn menu(x: i32, y: i32) -> MenuFrame {
        MenuFrame::Macros(MacroFrame {
            serial: 1,
            rows: gde_core::macros::menu_rows(&Default::default()),
            key: "F3".into(),
            lang: UiLang::PtBr,
            motion: Motion::Full,
            spot: spot(x, y),
        })
    }

    fn buscas(serial: u64, x: i32, y: i32) -> MenuFrame {
        MenuFrame::Regex(RegexFrame {
            serial,
            items: Vec::new(),
            first: 2,
            key: "F6".into(),
            lang: UiLang::PtBr,
            motion: Motion::Full,
            spot: spot(x, y),
        })
    }

    fn medida(height: f32, window: f32) -> Report {
        medida_de(1, height, window)
    }

    fn medida_de(key: u64, height: f32, window: f32) -> Report {
        Report {
            height,
            window,
            key,
            hits: vec![iced::Rectangle { x: 10.0, y: 5.0, width: 20.0, height: 20.0 }],
            hidden: false,
        }
    }

    /// O popup aberto, medido e já no tamanho.
    fn assentado(height: f32) -> (Popup<ItemFrame>, window::Id) {
        let mut popup = Popup::default();
        popup.update(Some(item(1, 1000, 700)));
        let id = popup.shown.as_ref().unwrap().id;
        popup.measured(id, &medida(height, 300.0));
        let zoom = popup.shown.as_ref().unwrap().frame.zoom() as f32;
        let pixels = popup.shown.as_ref().unwrap().rect.height as f32;
        popup.measured(id, &medida(height, pixels / zoom));
        (popup, id)
    }

    /// Só o menu pede o teclado: o popup de item abre no meio da luta, e a tecla é do jogo.
    #[test]
    fn so_o_menu_pede_o_teclado() {
        let abre = |passos: Vec<Step>| match passos.as_slice() {
            [Step::Open { keyboard, .. }] => *keyboard,
            outro => panic!("{outro:?}"),
        };
        assert!(!abre(Popup::default().update(Some(item(1, 10, 10)))));
        assert!(abre(Popup::default().update(Some(menu(10, 10)))));
    }

    #[test]
    fn abre_ao_lado_do_mouse_no_monitor_do_jogo() {
        let mut popup = Popup::default();
        let passos = popup.update(Some(item(1, 1000, 700)));
        let [Step::Open { size, margins, monitor, .. }] = passos.as_slice() else { panic!("{passos:?}") };
        // 600 × 1,2 × 0,7 de largura, à direita do mouse.
        assert_eq!(size.0, 504);
        assert_eq!(margins.left, 1028);
        assert_eq!(monitor, "DP-1");
    }

    /// Nada aparece até a janela ter o tamanho do conteúdo: senão o jogador veria o salto.
    #[test]
    fn fica_escondido_ate_a_janela_assentar() {
        let mut popup = Popup::default();
        popup.update(Some(item(1, 1000, 700)));
        let id = popup.shown.as_ref().unwrap().id;
        assert!(popup.settling());

        let passos = popup.measured(id, &medida(150.0, 300.0));
        assert!(popup.settling(), "pediu o tamanho, mas ele ainda não chegou");
        // 150 × 0,84 = 126
        assert!(passos.contains(&Step::Size(id, (504, 126))), "{passos:?}");
        let tamanho = passos.iter().position(|p| matches!(p, Step::Size(..))).unwrap();
        let lugar = passos.iter().position(|p| matches!(p, Step::Move(..))).unwrap();
        assert!(lugar < tamanho, "o lugar vai antes: {passos:?}");
        assert!(matches!(passos.last(), Some(Step::Region(..))), "{passos:?}");

        assert!(popup.measured(id, &medida(150.0, 150.0)).is_empty(), "nada muda quando ele chega");
        assert!(!popup.settling());
    }

    /// O compositor não deu o tamanho pedido: aparece assim mesmo.
    #[test]
    fn quem_espera_demais_aparece() {
        let mut popup = Popup::default();
        popup.update(Some(item(1, 1000, 700)));
        popup.give_up_settling();
        assert!(!popup.settling());
    }

    /// Abrir a lista de modificadores não fecha e reabre o popup.
    #[test]
    fn conteudo_novo_do_mesmo_popup_nao_abre_outra_janela() {
        let (mut popup, id) = assentado(150.0);
        let outro = ItemFrame { card: ItemCard::Links(vec![ItemLink::Wiki]), ..item(1, 1000, 700) };
        assert!(popup.update(Some(outro)).is_empty());
        let passos = popup.measured(id, &medida(400.0, 150.0));
        assert!(passos.iter().any(|p| matches!(p, Step::Size(_, (504, 336)))), "{passos:?}");
        assert!(!popup.settling(), "já estava à vista: não pisca");
    }

    /// Outro item copiado: a mesma janela, escondida, até a medida dele dizer para onde ela vai.
    #[test]
    fn outro_item_reaproveita_a_janela() {
        let (mut popup, id) = assentado(150.0);
        assert!(popup.update(Some(item(2, 300, 300))).is_empty(), "nada é destruído nem criado");
        assert!(popup.settling(), "e nada aparece no lugar do outro");
        assert!(popup.measured(id, &medida(150.0, 150.0)).is_empty(), "a medida do item anterior não conta");
        assert!(popup.settling());

        let passos = popup.measured(id, &medida_de(2, 150.0, 150.0));
        assert!(matches!(passos[0], Step::Move(_, Margins { left: 328, .. })), "{passos:?}");
        assert!(!passos.iter().any(|p| matches!(p, Step::Size(..))), "o tamanho é o mesmo: {passos:?}");
        assert!(!popup.settling(), "do mesmo tamanho, aparece já");
    }

    /// Um menu vira o outro na mesma janela, com o teclado junto: entre os dois, nenhuma tecla vai para o jogo.
    #[test]
    fn um_menu_vira_o_outro_na_mesma_janela() {
        let mut popup = Popup::default();
        popup.update(Some(menu(900, 700)));
        let id = popup.shown.as_ref().unwrap().id;
        popup.measured(id, &medida(300.0, 300.0));
        assert!(popup.update(Some(buscas(2, 900, 700))).is_empty());
        let shown = popup.shown.as_ref().unwrap();
        assert_eq!((shown.id, shown.selected, shown.settled), (id, 2, false));
        // Cada um com a sua regra de lugar: o de macros é centrado no mouse, o de regex fica ao lado.
        popup.measured(id, &medida_de(2, 200.0, 300.0));
        assert_eq!(popup.shown.as_ref().unwrap().rect.x, 924);
    }

    /// O que a superfície não sabe trocar (monitor, largura) abre outra.
    #[test]
    fn outro_monitor_ou_outro_tamanho_abre_outra_janela() {
        let (mut popup, id) = assentado(150.0);
        let outro = ItemFrame { spot: Spot { monitor: "HDMI-A-1".into(), ..spot(1, 1) }, ..item(2, 1, 1) };
        let passos = popup.update(Some(outro));
        assert!(matches!(passos.as_slice(), [Step::Close(velho), Step::Open { .. }] if *velho == id), "{passos:?}");
        let id = popup.shown.as_ref().unwrap().id;
        let maior = ItemFrame { spot: Spot { scale: 1.5, monitor: "HDMI-A-1".into(), ..spot(1, 1) }, ..item(3, 1, 1) };
        let passos = popup.update(Some(maior));
        assert!(matches!(passos.as_slice(), [Step::Close(velho), Step::Open { .. }] if *velho == id), "{passos:?}");
    }

    /// O pacote guarda para sempre o pedido feito a uma superfície morta: nenhum pode sair.
    #[test]
    fn superficie_fechada_nao_recebe_pedido_nenhum() {
        let (mut popup, id) = assentado(150.0);
        assert_eq!(popup.update(None), vec![Step::Close(id)]);
        assert!(popup.update(None).is_empty(), "esconder duas vezes é uma só");
        assert!(popup.measured(id, &medida(300.0, 300.0)).is_empty(), "medida atrasada");
        assert!(!popup.closed(id), "o fechamento que nós pedimos não é perda");
    }

    #[test]
    fn o_compositor_fechar_e_contado() {
        let (mut popup, id) = assentado(150.0);
        assert!(popup.closed(id));
        assert!(matches!(popup.update(Some(item(1, 10, 10))).as_slice(), [Step::Open { .. }]));
    }

    /// Nunca sai da tela, em nenhum canto, por mais alto que o conteúdo seja.
    #[test]
    fn nunca_sai_da_tela() {
        for (x, y) in [(0, 0), (2559, 0), (0, 1439), (2559, 1439), (1280, 720)] {
            for height in [40.0, 300.0, 9000.0] {
                let mut popup = Popup::default();
                popup.update(Some(menu(x, y)));
                let id = popup.shown.as_ref().unwrap().id;
                popup.measured(id, &medida(height, 300.0));
                let shown = popup.shown.as_ref().unwrap();
                let (rect, margins) = (shown.rect, shown.margins());
                assert!(rect.x >= 0 && rect.right() <= 2560, "{rect:?}");
                assert!(rect.y >= 0 && rect.bottom() <= 1440, "{rect:?}");
                assert!(margins.left >= 0 && margins.bottom >= 0, "{margins:?}");
                assert_eq!(rect.width, Overlay::MacroMenu.width(QHD, 1.0));
            }
        }
    }

    /// Num segundo monitor as margens são dele, e não da área de trabalho.
    #[test]
    fn as_margens_sao_do_monitor_do_jogo() {
        let tela = Screen { x: 2560, y: 200, width: 1920, height: 1080 };
        let lugar = Spot { monitor: "HDMI-A-1".into(), screen: tela, scale: 1.0, cursor: Point { x: 3000, y: 700 } };
        let mut popup = Popup::default();
        let passos = popup.update(Some(ItemFrame { spot: lugar, ..item(1, 0, 0) }));
        let [Step::Open { margins, .. }] = passos.as_slice() else { panic!("{passos:?}") };
        let rect = popup.shown.as_ref().unwrap().rect;
        assert_eq!((margins.left, margins.bottom), (rect.x - 2560, 1280 - rect.bottom()));
    }
}
