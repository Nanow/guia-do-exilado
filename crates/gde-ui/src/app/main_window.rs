//! A janela principal: abrir, mostrar, esconder, fechar e sair, e os ajustes com que ela nasce.

use super::*;

/// A janela principal: se existe, como está e o que o sistema deixa fazer com ela.
pub(super) struct MainWindow {
    /// As janelas deste motor que existem agora: a principal e, por um instante, a velha que está fechando ou a nova que
    /// está nascendo. Começando escondido o app nasce com a lista **vazia**, porque o `daemon` não abre janela nenhuma
    /// sozinho. Os overlays não entram: são de outro motor, em outro processo ([`crate::overlays`]).
    pub(super) ids: HashSet<window::Id>,
    pub(super) visible: bool,
    /// A janela principal está em foco. Fora de foco, nada se mexe sozinho nela.
    pub(super) focused: bool,
    /// O jogador minimizou a janela pelo botão dela.
    pub(super) minimized: bool,
    /// A janela principal está maximizada (Win+↑, ou arrastada até o alto da tela): as faixas de puxar somem.
    pub(super) maximized: bool,
    /// O tamanho em que o jogador deixou a janela, sem maximizar: ela é fechada e aberta de novo, e volta igual.
    pub(super) size: Option<Size>,
    /// O último tamanho que o sistema disse. Só passa a ser o [`MainWindow::size`] quando o sistema confirma que a
    /// janela não está maximizada: o tamanho da tela inteira não é o tamanho em que o jogador a deixou.
    pub(super) seen: Option<Size>,
    /// A janela estava maximizada quando fechou: a próxima nasce maximizada.
    pub(super) reopen_maximized: bool,
    /// Onde a janela estava quando fechou, sem maximizar. Só o Windows diz ([`machine::placement_of`]).
    pub(super) placement: Option<machine::Placement>,
    /// A janela que nasceu escondida e espera ir para o lugar da anterior para aparecer ([`App::place_new`]).
    pub(super) placing: Option<(window::Id, machine::Placement)>,
    /// O sistema deixa o app trazer uma janela para a frente. Ver [`system::can_raise_windows`].
    pub(super) can_raise: bool,
    /// A escala do monitor da janela principal (1 enquanto o sistema não disser).
    pub(super) monitor: f32,
    /// A janela que foi pedida e ainda não nasceu, e quando. Enquanto isso não se pode sair ([`App::leave`]).
    pub(super) opening: Option<(window::Id, Instant)>,
}

impl MainWindow {
    pub(super) fn new(visible: bool, can_raise: bool) -> Self {
        Self {
            ids: HashSet::new(),
            visible,
            focused: false,
            minimized: false,
            maximized: false,
            size: None,
            seen: None,
            reopen_maximized: false,
            placement: None,
            placing: None,
            can_raise,
            monitor: 1.0,
            opening: None,
        }
    }
}

impl App {
    /// A janela principal, se ela existir agora.
    pub(super) fn main_window(&self) -> Option<window::Id> {
        self.window.ids.iter().next().copied()
    }

    /// Abre a janela principal e registra o id no mapa.
    ///
    /// O id vem **na hora** — `window::open` devolve `(Id, Task<Id>)` —, então o `App` já sabe qual
    /// é a janela principal antes de ela existir; o `Task` só avisa quando ela abriu de fato.
    pub(super) fn open_main(&mut self) -> Task<window::Id> {
        let (id, opened) = window::open(self.main_settings());
        self.window.ids.insert(id);
        self.window.opening = Some((id, Instant::now()));
        self.window.placing = self.window.placement.map(|placement| (id, placement));
        opened
    }

    /// Os ajustes da próxima janela principal: o tamanho em que o jogador deixou a anterior e, se ela estava
    /// maximizada, maximizada.
    ///
    /// Com o lugar da anterior guardado (no Windows), a nova nasce **escondida** e só aparece depois de ir para lá
    /// ([`App::place_new`]): nascendo à vista, o jogador a veria pular do canto onde o Windows põe toda janela nova.
    /// Aí ela também maximiza só depois, para maximizar no monitor onde a anterior estava.
    pub(super) fn main_settings(&self) -> window::Settings {
        let mut settings = main_window_settings(&self.config, self.window.size);
        if self.window.placement.is_some() {
            settings.visible = false;
        } else {
            settings.maximized = self.window.reopen_maximized;
        }
        settings
    }

    /// A janela que nasceu escondida vai para o lugar onde a anterior estava, maximiza se a anterior estava maximizada e
    /// só então aparece. As duas últimas pelo iced, para a biblioteca de janelas continuar sabendo como ela está.
    pub(super) fn place_new(&mut self, id: window::Id) -> Task<Message> {
        let Some((_, placement)) = self.window.placing.take_if(|(placing, _)| *placing == id) else {
            return Task::none();
        };
        let maximize = if self.window.reopen_maximized { window::maximize(id, true) } else { Task::none() };
        machine::place_main(id, placement).chain(maximize).chain(window::set_mode(id, window::Mode::Windowed))
    }

    /// Abre uma janela principal nova. Quem a deixa pronta é o [`Message::Opened`].
    pub(super) fn open_new(&mut self) -> Task<Message> {
        // Janela nova, lista nova: ela nasce no topo.
        self.campaign.reopened();
        let opened = self.open_main().map(Message::Opened);
        // As capas soltas ao fechar voltam, se a janela reabrir na aba delas.
        let art = self.tab_art();
        Task::batch([opened, self.follow(), art])
    }

    /// O tema com que a janela é desenhada agora. Quanto vale um pixel muda sem a janela mudar de tamanho (a
    /// "Escala da interface", outro monitor): a escala entra na hora.
    pub(super) fn drawn_theme(&self) -> Theme {
        self.theme.at(self.config.app_scale() as f32 * self.window.monitor)
    }

    /// As imagens da aba à vista (as capas dos Guias, as imagens das Builds, a do cabeçalho da "Minha build"), abertas
    /// fora da interface se ainda não estão, no tamanho da escala de agora; abertas de novo se a escala cresceu.
    pub(super) fn tab_art(&mut self) -> Task<Message> {
        let theme = self.drawn_theme();
        match self.tab {
            Tab::Guides => self.guides.load_art(theme).map(Message::Guides),
            Tab::Builds => self.builds.load_art(theme).map(Message::Builds),
            Tab::MyBuild | Tab::Pob => self.my_build_art(),
            _ => Task::none(),
        }
    }

    /// A janela principal fechou: o que só serve para a tela sai da memória (a ilustração do ato, as capas dos
    /// Guias e das Builds, a prévia das Configurações). Tudo volta a ser aberto quando a tela aparecer de novo.
    pub(super) fn release_art(&mut self) {
        self.campaign.release_art();
        self.guides.release_art();
        self.builds.release_art();
        self.settings.release_art();
    }

    /// Tira a janela principal do mapa, para ninguém mais falar com ela, e devolve o id para fechar. Se ela estava
    /// maximizada, a próxima nasce maximizada.
    pub(super) fn forget_main(&mut self) -> Option<window::Id> {
        let id = self.main_window()?;
        self.window.ids.remove(&id);
        self.window.focused = false;
        self.window.minimized = false;
        self.window.reopen_maximized = self.window.maximized;
        self.window.maximized = false;
        Some(id)
    }

    /// A única saída do app.
    ///
    /// Com o `daemon` o processo não morre quando a última janela fecha: um caminho de saída que
    /// esqueça o `exit()` deixa o Guia rodando invisível depois de o jogador fechar tudo.
    pub(super) fn quit(&mut self, reason: &str) -> Task<Message> {
        self.quitting = true;
        self.window.visible = false;
        // Os últimos segundos do cronômetro e da passada aberta ainda podem estar só na memória.
        self.progress.flush(now_ms());
        // O texto de uma nota digitado há menos de meio segundo.
        self.desk.flush();
        self.map_log.leave(now_ms());
        // O que era do jogador na área de transferência volta para lá antes de o app acabar.
        if let Some(platform) = &mut self.platform {
            self.ingame.finish(platform.as_mut());
        }
        // O HUD some antes de o app acabar.
        if let Some(mut overlays) = self.overlays.process.take() {
            overlays.close();
        }
        self.log.line(&format!("saindo: {reason}"));
        self.leave()
    }

    /// Encerra o laço do iced, quando pode. É o único `iced::exit()` do app, e só o [`App::quit`] (agora
    /// ou quando a janela que o segurava nascer) chega aqui.
    ///
    /// **Com uma janela nascendo não se sai.** O iced 0.14 cria a janela no meio de uma volta do laço e, se a
    /// ordem de sair chega nessa mesma volta, ele usa um laço já terminado: o app entraria em pânico em vez de
    /// encerrar (visto com cliques seguidos na bandeja e o "Sair" logo depois).
    pub(super) fn leave(&mut self) -> Task<Message> {
        if self.window.opening.is_some_and(|(_, since)| since.elapsed() < BIRTH) {
            return Task::none();
        }
        self.window.opening = None;
        machine::before_exit();
        iced::exit()
    }

    /// Uma janela nasceu ou deixou de existir. Se era ela que segurava a saída, o app sai agora.
    pub(super) fn born(&mut self, id: window::Id) -> Task<Message> {
        self.window.opening.take_if(|(opening, _)| *opening == id);
        if self.quitting { self.leave() } else { Task::none() }
    }

    pub(super) fn show(&mut self) -> Task<Message> {
        // Depois do "Sair" não se abre mais janela: ela nasceria num app que está encerrando.
        if self.quitting {
            return Task::none();
        }
        self.window.visible = true;
        match self.main_window() {
            // Já está na frente do jogador.
            Some(_) if self.window.focused => Task::none(),
            Some(id) if self.window.can_raise => {
                self.window.minimized = false;
                Task::batch([window::minimize(id, false), window::gain_focus(id)])
            }
            // Minimizada ou atrás do jogo, e o sistema não deixa trazê-la: abre outra e fecha esta. Nessa
            // ordem, para a conexão gráfica não ser desfeita e refeita no caminho.
            Some(_) => {
                let old = self.forget_main();
                let open = self.open_new();
                open.chain(old.map_or_else(Task::none, window::close))
            }
            // Com o `daemon`, "mostrar" às vezes quer dizer **criar**: escondido não existe janela
            // nenhuma até o jogador pedir pela bandeja.
            None => self.open_new(),
        }
    }

    /// Fecha a janela e continua em segundo plano, na bandeja — como um programa de torrent.
    ///
    /// A janela é **fechada de verdade**, não escondida: no Wayland esconder não existe (a função da
    /// biblioteca é vazia, e a janela ficava na tela). De quebra, a placa de vídeo fica livre para o jogo.
    /// Só o "Sair" da bandeja encerra o app ([`App::quit`]).
    pub(super) fn hide(&mut self) -> Task<Message> {
        self.window.visible = false;
        match self.forget_main() {
            Some(id) => {
                self.release_art();
                self.log.line("janela fechada; o Guia segue na bandeja");
                // Onde ela estava se pergunta antes de fechar: depois não há mais a quem perguntar.
                machine::placement_of(id).map(Message::Placed).chain(window::close(id))
            }
            None => Task::none(),
        }
    }

    /// O X da janela. Sem ícone na bandeja não haveria como voltar nem como sair: aí ele encerra.
    pub(super) fn close_window(&mut self) -> Task<Message> {
        if self.tray.is_none() {
            return self.quit("janela fechada, e não há bandeja para onde ir");
        }
        self.hide()
    }
}

/// Pergunta o tamanho e a escala de uma janela que acabou de abrir.
pub(super) fn measure(id: window::Id) -> Task<Message> {
    Task::batch([
        window::size(id).map(Message::Resized),
        window::scale_factor(id).map(move |scale| Message::Monitor(id, scale)),
    ])
}

/// Os ajustes da janela principal, montados da config na hora de abrir.
///
/// O iced cria a janela em unidades de interface, que a escala do app multiplica para virar pixel
/// na tela. Dividindo aqui, a janela nasce com os mesmos 1320x820 do app em Electron, e a área de desenho
/// fica igual à da janela em Electron com zoom de 110%.
///
/// `size` é o tamanho em que o jogador deixou a janela da última vez, já nessas unidades.
///
/// `exit_on_close_request: false` porque quem decide o que o X faz é o app ([`App::close_window`]), e não
/// a biblioteca. Quem encerra é o [`App::quit`].
pub(super) fn main_window_settings(config: &AppConfig, size: Option<Size>) -> window::Settings {
    let scale = config.app_scale() as f32;
    let min = MIN_WINDOW_SIZE * (1.0 / scale);
    let size = size.unwrap_or(WINDOW_SIZE * (1.0 / scale));
    window::Settings {
        size: Size::new(size.width.max(min.width), size.height.max(min.height)),
        min_size: Some(min),
        decorations: false,
        exit_on_close_request: false,
        icon: window_icon(),
        platform_specific: machine::window_specific(),
        ..Default::default()
    }
}

/// O ícone da janela: o que a barra de tarefas do Windows e os painéis do X11 mostram. No Wayland o painel ignora
/// este e acha o ícone pelo `.desktop` instalado, cujo nome é o `application_id` da janela (`machine::DESKTOP_ID`).
pub(super) fn window_icon() -> Option<window::Icon> {
    const PNG: &[u8] = include_bytes!("../../../../assets/icones/app/256.png");
    let rgba = image::load_from_memory_with_format(PNG, image::ImageFormat::Png).ok()?.to_rgba8();
    let (width, height) = rgba.dimensions();
    window::icon::from_rgba(rgba.into_raw(), width, height).ok()
}
