//! O `view` da raiz e o que o `iced::daemon` pergunta a cada janela: o título, o tema e o zoom.

use super::*;

/// Toda janela deste motor é a principal: os overlays são de outro motor, em outro processo ([`crate::overlays`]).
/// Id que o app não conhece (uma janela fechando) também desenha o app: é melhor do que uma janela em branco.
pub(super) fn view(app: &App, _window: window::Id) -> Element<'_, Message> {
    main_view(app)
}

/// A janela principal: cabeçalho, aba escolhida e barra de estado — e, por cima de tudo, o
/// estandarte pendurado na borda.
pub(super) fn main_view(app: &App) -> Element<'_, Message> {
    let theme = app.drawn_theme();
    let (dict, pace) = (app.dict, app.pace());
    let content: Element<'_, Message> = match app.tab {
        Tab::Settings => {
            let facts = settings::Facts {
                version: system::version(),
                log_status: app.game.state.status,
                log_file: app.game.watcher.file(),
                game_open: app.game.open,
                updates: Some(&app.updates),
                data: Some(app.progress.data()),
                focus_detection: app.timer_env().focus_detection,
                pob: Some(&app.pob.compare),
                tools: Some(&app.desk.tools),
            };
            app.settings.view(theme, dict, pace, &app.config, facts).map(Message::Settings)
        }
        Tab::Maps => {
            let view = app.progress.view(&app.config);
            let scene = maps::Scene { theme, dict, pace, config: &app.config, view, log: &app.map_log };
            app.maps.view(scene).map(Message::Maps)
        }
        Tab::Campaign => {
            let env = app.timer_env();
            let scene = campaign::Scene {
                theme,
                dict,
                pace,
                config: &app.config,
                progress: &app.progress,
                game: &app.game.state,
                env: &env,
            };
            app.campaign.view(scene).map(Message::Campaign)
        }
        Tab::Guides => {
            let view = app.progress.view(&app.config);
            let scene = guides::Scene { theme, dict, pace, config: &app.config, view };
            app.guides.view(scene).map(Message::Guides)
        }
        // As três subabas da Minha build: as Etapas e, por dentro dela, as duas do PoB2.
        Tab::MyBuild | Tab::Pob => {
            let active = app.my_build.active(&app.config);
            let art = active.and_then(|build| app.builds.art_for(&build.class_name, &build.ascendancy));
            let scene = mine::Scene {
                theme,
                dict,
                pace,
                config: &app.config,
                desk: &app.my_build,
                pob: &app.pob,
                sub: (app.tab == Tab::Pob).then(|| app.pob.sub()),
                closes_in: app.pob_closes_in(),
                level: app.char_level(),
                art,
                data: app.progress.view(&app.config).data,
                catalog: Tab::catalog_shown(),
            };
            app.mine.view(scene).map(Message::Mine)
        }
        Tab::Builds => {
            let following = app.my_build.active(&app.config).map_or("", |build| build.source.url.as_str());
            let scene = builds::Scene { theme, dict, pace, config: &app.config, following };
            app.builds.view(scene).map(Message::Builds)
        }
        Tab::Economy => {
            let game = app.progress.view(&app.config);
            let scene = economy::Scene { theme, dict, pace, config: &app.config, game };
            app.economy.view(scene).map(Message::Economy)
        }
        Tab::Craft => {
            let view = app.progress.view(&app.config);
            let scene = craft::Scene { theme, dict, pace, view };
            app.craft.view(scene).map(Message::Craft)
        }
        Tab::Tools => {
            let view = app.progress.view(&app.config);
            let scene = tools::Scene { theme, dict, pace, config: &app.config, view, desk: &app.desk, now: now_ms() as f64 };
            app.tools.view(scene).map(Message::Tools)
        }
    };

    // O cabeçalho é uma camada por cima do conteúdo, e não a primeira linha dele: o losango da aba
    // aberta passa da borda, e o fundo das telas o cobriria pela metade.
    // Versão nova: a faixa de aviso entra entre o cabeçalho e o conteúdo, em todas as abas, e o conteúdo desce. Quando
    // o jogador a recolhe ("Depois"), ela vira o selo do cabeçalho.
    let mut layout = Column::new().push(shell::topbar_space(theme));
    if let Some(strip) = app.updates.banner(theme, dict, pace) {
        layout = layout.push(strip.map(Message::Updates));
    }
    let layout = layout
        .push(container(content).height(Length::Fill))
        .push(shell::statusbar(theme, dict, pace, system::version(), system_status(app)));

    let mut layers = stack![
        container(layout).height(Length::Fill),
        shell::topbar(
            theme,
            dict,
            pace,
            app.tab.header(),
            app.settings.help_open(),
            app.settings.problem(&app.config, app.game.open).map(|key| dict.t(key)),
            app.updates.seal(theme, dict, pace, shell::seal_compact(theme)).map(|seal| seal.map(Message::Updates)),
            app.window.maximized,
        ),
        shell::banner_layer(theme, pace),
    ];
    // A Ajuda é um painel por cima de tudo, como o diálogo do app em Electron.
    if app.settings.help_open() {
        layers = layers.push(help::view(
            theme,
            dict,
            &app.config,
            system::version(),
            Message::Settings(settings::Message::Help(false)),
            Message::Settings(settings::Message::HelpCustomize),
            Message::Settings(settings::Message::HelpProject),
        ));
    }
    // As bordas de puxar ficam por cima até da Ajuda. Maximizada, a janela não tem borda.
    if !app.window.maximized {
        layers = layers.push(shell::resize_grips(theme));
    }
    layers.into()
}

/// O que a barra de estado mostra, montado do que a camada de sistema contou no último pulso.
pub(super) fn system_status(app: &App) -> shell::SystemStatus<'_> {
    shell::SystemStatus {
        log: app.game.state.status,
        character: &app.game.state.character,
        class_name: &app.game.state.class_name,
        level: app.game.state.level,
        focus_available: app.game.foreground.available,
        poe_focused: app.game.foreground.available && app.game.foreground.poe_focused,
        game_open: app.game.open,
    }
}

/// Título da janela (acompanha o idioma). Cada overlay ganha o seu quando a janela dele nascer.
pub(super) fn title(app: &App, _window: window::Id) -> String {
    app.dict.t("app.name")
}

pub(super) fn app_theme(_app: &App, _window: window::Id) -> iced::Theme {
    tk::iced_theme()
}

pub(super) fn app_style(_app: &App, _theme: &iced::Theme) -> iced::theme::Style {
    iced::theme::Style { background_color: tk::BG, text_color: tk::TEXT }
}

/// O zoom da janela principal: a "Escala da interface" que o jogador escolhe (o equivalente do `setZoomFactor()` do
/// app em Electron). Os overlays têm o deles, no processo deles (a conta da altura da tela, do `gde-core`).
pub(super) fn app_scale(app: &App, _window: window::Id) -> f32 {
    app.config.app_scale() as f32
}
