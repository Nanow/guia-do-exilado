//! O `update` da raiz: cada mensagem do app e o que a raiz faz com o `Action` de cada tela.

use super::*;

/// O que a aba Craft pede à raiz.
///
/// - Copiar: o item da bancada vai para a área de transferência.
/// - Colar (o botão Colar ou o Ctrl+V, na Bancada e no Planejador): **uma** leitura da área de transferência pela janela
///   do Guia, que está em foco porque o clique ou a tecla vieram dela (docs/POLITICAS_GGG.md). Não passa pela camada de sistema, que só
///   lê com o jogo em foco, para a consulta de preço.
/// - Uma conta do Planejador: roda numa thread fora da interface e volta como mensagem.
/// - O sorteio das Chances, se a escolha pediu um: o mesmo caminho.
pub(super) fn craft_action(app: &mut App, action: craft::Action) -> Task<Message> {
    // O sorteio das Chances que a última escolha pediu (Alchemy, Greater Exaltation): também fora da interface.
    let odds = match app.craft.take_odds_job() {
        Some(job) => {
            let lost = job.lost();
            crate::net_task::blocking(move || job.run(), move |done| Message::Craft(done.unwrap_or(lost)))
        }
        None => Task::none(),
    };
    let task = match action {
        craft::Action::None => Task::none(),
        craft::Action::Copy(text) => app.copy(text),
        craft::Action::Paste(sub) => iced::clipboard::read().map(move |text| Message::Craft(craft::Message::Pasted(sub, text))),
        craft::Action::Work(job) => {
            let lost = job.lost();
            crate::net_task::blocking(move || job.run(), move |done| Message::Craft(done.unwrap_or(lost)))
        }
    };
    Task::batch([task, odds])
}

pub(super) fn update(app: &mut App, message: Message) -> Task<Message> {
    match message {
        Message::Ready => {
            // No app em Electron a leitura do log começa quando a interface avisa que está pronta
            // (`log:restart`); aqui o aviso é a janela existir — ou, começando escondido, a
            // abertura ter terminado sem janela nenhuma.
            app.start_watching();
            // Os atalhos da config, no modo que a camada de sistema abriu (Configurações → Atalhos), e se o Guia tem
            // acesso ao teclado (só abre e fecha os dispositivos, sem ler nada).
            app.register_hotkeys();
            app.settings.set_access(gde_platform::access::probe());
            let follow = app.follow();
            let measured = app.main_window().map_or_else(Task::none, measure);
            // O atualizador olha a última Release 8 s depois de abrir (e a cada 6 h, pela assinatura).
            let check = if app.config.updates.auto_check && app.capture.dir.is_none() {
                crate::net_task::blocking(
                    || std::thread::sleep(updates::FIRST_CHECK),
                    |_| Message::Updates(updates::Message::Check),
                )
            } else {
                Task::none()
            };
            // As listas do site de trade, a liga e as moedas chegam antes da primeira checagem de preço (o `warmUp`
            // do app em Electron, 4 s depois de abrir). Quem joga em português já leva as listas do site br.
            let warm = if app.config.price.enabled && app.capture.dir.is_none() {
                let net = std::sync::Arc::clone(&app.net);
                let league = app.config.price.league.clone();
                let pt = app.config.ui.game_names == gde_core::config::GameNames::Pt;
                crate::net_task::blocking(
                    move || {
                        std::thread::sleep(Duration::from_secs(4));
                        net.warm_up(&league, pt);
                    },
                    |_| (),
                )
                .discard()
            } else {
                Task::none()
            };
            Task::batch([measured, follow, check, warm])
        }
        // Pedir para fechar uma janela que ainda está nascendo não faz nada, e ela apareceria depois, sem
        // dono: com dois cliques rápidos no ícone sobrava uma na tela. A que nasce indesejada fecha aqui.
        Message::Opened(id) => {
            let leave = app.born(id);
            if app.quitting {
                leave
            } else if app.window.ids.contains(&id) {
                // Nascida escondida, ela primeiro vai para o lugar da anterior e aparece.
                app.place_new(id).chain(Task::batch([window::gain_focus(id), measure(id)]))
            } else {
                window::close(id)
            }
        }
        Message::Resized(size) => {
            // Janela no meio de abrir ou de fechar pode dizer zero: não é um tamanho.
            if size.width >= 1.0 && size.height >= 1.0 {
                // A escala de texto acompanha a largura, como o `clamp()` do styles.scss.
                app.theme = Theme::for_width(size.width);
                // Ainda não é o tamanho de voltar: maximizar também muda o tamanho, e o sistema só diz depois
                // (o `Maximized`) se foi isso.
                app.window.seen = Some(size);
            }
            // Maximizar e voltar também mudam o tamanho, e o iced não tem aviso próprio para isso: pergunta-se aqui.
            match app.main_window() {
                Some(id) => window::is_maximized(id).map(Message::Maximized),
                None => Task::none(),
            }
        }
        // Fechada por fora (o compositor a derrubou): sai do mapa, ou a bandeja falaria com um id morto. A
        // que o próprio app fechou já saiu, e o aviso atrasado dela não mexe na que está à vista.
        Message::WindowClosed(id) => {
            if app.window.ids.remove(&id) {
                app.release_art();
                app.window.visible = false;
                app.window.focused = false;
                app.window.minimized = false;
                app.window.reopen_maximized = app.window.maximized;
                app.window.maximized = false;
            }
            app.born(id)
        }
        // Só a principal conta: o foco indo para um overlay é justamente o que para os enfeites.
        Message::Focus(id, focused) => {
            if app.window.ids.contains(&id) {
                app.window.focused = focused;
                // Em foco, não está minimizada: o jogador a trouxe de volta pela barra do sistema.
                app.window.minimized &= !focused;
            }
            Task::none()
        }
        Message::FocusField { back } => {
            if back {
                iced::widget::operation::focus_previous()
            } else {
                iced::widget::operation::focus_next()
            }
        }
        Message::Monitor(id, scale) => {
            if app.window.ids.contains(&id) && scale.is_finite() && scale > 0.0 {
                app.window.monitor = scale;
            }
            Task::none()
        }
        Message::Go(tab) => {
            // Entrando ou saindo do Comparar, o item que chegou pela tecla do jogo já foi visto (o ponto na subaba).
            if (app.tab == Tab::Pob || tab == Tab::Pob) && app.pob.sub() == pob::Sub::Compare {
                app.pob.compare.seen();
            }
            app.mine.close_popovers();
            if app.tab != tab {
                app.tab = tab;
                // A lista da rota nasce de novo, no topo: a etapa de agora volta a ser procurada.
                app.campaign.reopened();
            }
            // O "‹ Voltar para {aba}" só vale enquanto o jogador não sai das Configurações por outro caminho.
            if tab != Tab::Settings {
                app.settings.forget_origin();
            }
            // As capas dos guias e as imagens das builds abrem fora da interface, na primeira visita; a Economia pede
            // as ligas e os preços na primeira vez que abre (o `ngOnInit` do app em Electron).
            let opened = match tab {
                Tab::Guides => app.tab_art(),
                Tab::MyBuild | Tab::Pob => {
                    // A lista de builds do PoB2 (procurada de novo, pega a que o jogador acabou de salvar), a build
                    // seguida lida de novo se o arquivo dela mudou e a imagem do catálogo na faixa.
                    app.sync_basis();
                    app.pob.opened(&app.config);
                    app.my_build_opened();
                    app.tab_art()
                }
                Tab::Builds => app.tab_art(),
                Tab::Economy => update(app, Message::Economy(economy::Message::Opened)),
                Tab::Settings => {
                    app.scan_pob_for_settings();
                    Task::none()
                }
                // Como o `loadPrices()` do Craft de lá: na primeira vez que a bancada abre, as cotações do gasto; depois,
                // de novo quando elas passam de 30 min (o pulso também renova, com a aba aberta).
                Tab::Craft if app.craft.wants_prices(Instant::now(), true) => app.craft_prices(),
                _ => Task::none(),
            };
            Task::batch([app.follow(), opened])
        }
        Message::DragWindow => match app.main_window() {
            Some(id) => window::drag(id),
            None => Task::none(),
        },
        // O sistema muda o tamanho enquanto o botão estiver apertado; o tamanho novo chega pelo `Resized`.
        Message::ResizeWindow(direction) => match app.main_window() {
            Some(id) => window::drag_resize(id, direction),
            None => Task::none(),
        },
        Message::Maximized(maximized) => {
            app.window.maximized = maximized;
            // Só o tamanho de quando ela não está maximizada é o que o jogador escolheu: maximizada, a janela nova
            // nasceria do tamanho da tela sem estar maximizada, passando da borda.
            if !maximized {
                app.window.size = app.window.seen.or(app.window.size);
            }
            Task::none()
        }
        // Onde a janela estava ao fechar (só o Windows diz): a próxima nasce lá.
        Message::Placed(placement) => {
            if let Some(placement) = placement {
                app.window.placement = Some(placement);
            }
            Task::none()
        }
        // Só o pedido: o `maximized` muda quando o tamanho novo chega pelo `Resized`, que pergunta ao sistema. Se ele
        // recusar, o botão e as bordas de puxar continuam dizendo a verdade.
        Message::ToggleMaximize => match app.main_window() {
            Some(id) => window::maximize(id, !app.window.maximized),
            None => Task::none(),
        },
        Message::Minimize => match app.main_window() {
            Some(id) => {
                app.window.minimized = true;
                window::minimize(id, true)
            }
            None => Task::none(),
        },
        // Fechar no X fecha a janela e não o app, que segue na bandeja.
        Message::HideToTray => app.close_window(),
        // A tela resolve o que é dela e diz o que falta; quem grava e quem fala com a bandeja
        // é a raiz. É só isto que cada tela nova acrescenta aqui.
        // O cartão do atualizador nas Configurações é o mesmo atualizador da barra de estado.
        Message::Settings(settings::Message::Updates(message)) => update(app, Message::Updates(message)),
        // A pasta do PoB2 e os alarmes moram nas Configurações, mas o estado é das abas: o pedido segue para elas.
        Message::Settings(settings::Message::Pob(folder)) => {
            update(app, Message::Pob(pob::Message::Compare(folder.message())))
        }
        Message::Settings(settings::Message::Alarm(message)) => update(app, Message::Tools(tools::Message::Alarms(message))),
        Message::Settings(message) => {
            let action = app.settings.update(message, &mut app.config);
            app.scan_pob_for_settings();
            let task = app.settings_action(action);
            // O idioma do jogo muda os termos do jogo nos textos da própria janela.
            app.sync_dict();
            // Idioma, animações, tamanho, ligar e desligar: os overlays seguem o ajuste na hora; o HUD também (os
            // ajustes da Campanha e das buscas do vendedor moram aqui desde 09/12/2026).
            app.refresh_ingame();
            app.sync_hud();
            task
        }
        Message::Maps(message) => {
            match app.maps.update(message, &mut app.config, app.dict, app.map_log.search()) {
                maps::Action::None => {}
                maps::Action::Save => {
                    app.save();
                    // As notas aparecem no popup do waystone, que pode estar à vista.
                    app.refresh_ingame();
                }
                maps::Action::Copy(text) => return app.copy(text),
                maps::Action::Search(options) => app.map_log.set_search(options),
                maps::Action::ClearRuns => app.map_log.clear(),
                maps::Action::Trade => return app.map_trade(),
                maps::Action::Settings => return app.open_settings(settings::Origin::Maps),
            }
            Task::none()
        }
        Message::MapTrade(answer) => {
            app.map_trade_done(answer);
            Task::none()
        }
        Message::TabletTrade(answer) => {
            app.tablet_trade_done(answer);
            Task::none()
        }
        Message::Guides(message) => {
            match app.guides.update(message, &mut app.config) {
                guides::Action::None => {}
                guides::Action::Copy(text) => return app.copy(text),
                guides::Action::Open(url) => app.open_url(&url),
            }
            Task::none()
        }
        // O que veio de dentro das subabas do PoB2.
        Message::Mine(mine::Message::Pob(message)) => update(app, Message::Pob(message)),
        Message::Mine(message) => {
            let action = app.mine.update(message);
            app.mine_action(action)
        }
        Message::Builds(message) => {
            match app.builds.update(message, &mut app.config) {
                builds::Action::None => {}
                builds::Action::Open(url) => app.open_url(&url),
                builds::Action::Follow(url) => return app.follow_from_catalog(url),
            }
            Task::none()
        }
        Message::Economy(message) => {
            match app.economy.update(message, &mut app.config) {
                economy::Action::None => {}
                economy::Action::Load(loads) => return economy::load(&app.net, loads).map(Message::Economy),
                economy::Action::Settings => return app.open_settings(settings::Origin::Economy),
                economy::Action::Open(address) => {
                    if let Err(err) = system::open_url(&address) {
                        app.log.line(&format!("não deu para abrir a página do poe.ninja: {err}"));
                    }
                }
            }
            Task::none()
        }
        Message::Tools(message) => {
            let view = app.progress.view(&app.config);
            let ctx = tools::Ctx {
                config: &mut app.config,
                desk: &mut app.desk,
                view,
                now: now_ms() as f64,
                instant: Instant::now(),
            };
            match app.tools.update(message, ctx) {
                tools::Action::None => {}
                tools::Action::SaveConfig => app.save(),
                tools::Action::Settings => return app.open_settings(settings::Origin::Tools),
                tools::Action::Regex(tools::regex::Action::None) => {}
                tools::Action::Regex(tools::regex::Action::Save) => {
                    app.save();
                    // As favoritas aparecem na dica do vendedor do HUD.
                    app.sync_hud();
                }
                tools::Action::Regex(tools::regex::Action::Copy(text)) => return app.copy(text),
                tools::Action::Regex(tools::regex::Action::Trade(query)) => return app.tablet_trade(query),
                tools::Action::Regex(tools::regex::Action::Settings) => return app.open_settings(settings::Origin::Regex),
            }
            Task::none()
        }
        Message::Craft(message) => {
            let view = app.progress.view(&app.config);
            let action = app.craft.update(message, view, Instant::now());
            craft_action(app, action)
        }
        // Como o `@HostListener('window:keydown')` do Craft de lá: as teclas só valem com a aba aberta.
        // Com a busca aberta, as linhas da seção não estão na tela: o Esc, solto ou do campo, é da busca. Com a Ajuda
        // aberta, o Esc é dela.
        Message::CraftKey(craft::Key::Escape) | Message::FieldEscape
            if app.tab == Tab::Settings && !app.settings.query().is_empty() && !app.settings.help_open() =>
        {
            update(app, Message::Settings(settings::Message::Search(String::new())))
        }
        // No Craft, o Esc dado num campo limpa a pesquisa de materiais; o Esc solto continua soltando o material.
        Message::FieldEscape if app.tab == Tab::Craft && app.craft.searching_materials() => {
            update(app, Message::Craft(craft::Message::Search(String::new())))
        }
        Message::FieldEscape => Task::none(),
        Message::Find => {
            if app.tab == Tab::Settings {
                settings::focus_search()
            } else {
                Task::none()
            }
        }
        Message::CraftKey(key) => {
            if app.tab != Tab::Craft {
                return Task::none();
            }
            let view = app.progress.view(&app.config);
            let action = app.craft.key(key, view, Instant::now());
            craft_action(app, action)
        }
        Message::Updates(message) => {
            if let updates::Message::Checked(result) = &message {
                let found = match result {
                    Ok(Some(release)) => format!("versão nova {}", release.version),
                    Ok(None) => "em dia".to_owned(),
                    Err(err) => format!("erro ({})", err.key()),
                };
                app.log.line(&format!("atualização: v{} — {found}", system::version()));
            }
            let before = app.updates.newer().map(str::to_owned);
            let task = match app.updates.update(message) {
                updates::Action::None => Task::none(),
                updates::Action::Run(task) => task.map(Message::Updates),
                updates::Action::Quit => app.quit("atualização instalada: o AppImage novo abre em seguida"),
                // O "Depois" vale até sair outra versão, também entre uma abertura e outra do app.
                updates::Action::Remember(version) => {
                    app.config.updates.dismissed_version = version;
                    app.save();
                    Task::none()
                }
            };
            // A bandeja acompanha: o ponto no ícone, a dica e o item do menu. Só quando a versão muda, e não a cada
            // pedaço do download.
            if app.updates.newer() != before.as_deref() {
                app.tell_tray();
            }
            task
        }
        Message::Campaign(message) => {
            let agora = now_ms();
            match app.campaign.update(message) {
                campaign::Action::None => {}
                campaign::Action::Next => {
                    app.progress.next(&app.config, agora);
                }
                campaign::Action::Prev => {
                    app.progress.prev(&app.config, agora);
                }
                campaign::Action::Go(id) => {
                    app.progress.go_to(&id, &app.config, agora);
                }
                campaign::Action::Restart => {
                    app.progress.restart(&app.config, agora);
                }
                campaign::Action::Timer => {
                    let env = app.timer_env();
                    app.progress.toggle_timer(&app.config, &env, agora);
                }
                campaign::Action::OpenRegex => {
                    app.tools.show_regex_saved();
                    return update(app, Message::Go(Tab::Tools));
                }
                campaign::Action::TimerReset => app.progress.reset_timer(agora),
                campaign::Action::Export => {
                    let done = app.export_csv();
                    app.campaign.exported(done, app.dict, Instant::now());
                }
                campaign::Action::OpenFolder => {
                    if let Err(err) = system::open_folder(&app.exports) {
                        app.log.line(&format!("não deu para abrir a pasta das planilhas: {err}"));
                    }
                }
                campaign::Action::Settings => return app.open_settings(settings::Origin::Campaign),
            }
            app.sync_hud();
            app.follow()
        }
        Message::Outside(Outside::Show) => app.show(),
        Message::Outside(Outside::ShowUpdate) => {
            // A decisão continua do jogador: o item da bandeja só traz a faixa de volta, com o botão dela.
            let _ = app.updates.update(updates::Message::Reopen);
            app.show()
        }
        Message::Outside(Outside::Toggle) => {
            // Minimizada conta como escondida: quem clica no ícone quer vê-la.
            if app.window.visible && !app.window.minimized {
                app.hide()
            } else {
                app.show()
            }
        }
        Message::Outside(Outside::Quit) => app.quit("pela bandeja"),
        Message::Outside(Outside::ToggleHud) => {
            app.set_hud(!app.config.hud.enabled);
            app.sync_hud();
            Task::none()
        }
        Message::Outside(Outside::Omnikey) => {
            app.play(|ingame, platform, scene| ingame.omnikey(platform, scene));
            Task::none()
        }
        Message::Outside(Outside::Hideout) => {
            app.play(|ingame, platform, scene| ingame.hideout(platform, scene));
            Task::none()
        }
        // Sem quem desenhe o menu, abri-lo só tomaria o foco do jogo.
        Message::Outside(Outside::MacroMenu) => {
            if app.overlays.process.is_some() {
                app.play(|ingame, platform, scene| ingame.toggle_macros(platform, scene));
            }
            Task::none()
        }
        Message::Outside(Outside::RegexMenu) => {
            if app.overlays.process.is_some() {
                app.play(|ingame, platform, scene| ingame.toggle_regex(platform, scene));
            }
            Task::none()
        }
        Message::Outside(Outside::Macro(row)) => {
            app.play(|ingame, platform, scene| ingame.run_macro(row, platform, scene));
            Task::none()
        }
        Message::Outside(Outside::Item(link)) => {
            app.play(|ingame, _, _| ingame.open_link(link));
            Task::none()
        }
        Message::Outside(Outside::PriceCheck) => app.price_key(false),
        Message::Outside(Outside::PriceLocked) => app.price_key(true),
        Message::Outside(Outside::PobCompare) => app.pob_key(),
        Message::Outside(Outside::FollowBuild) => app.follow_key(),
        Message::Pob(message) => {
            let task = match app.pob.update(message, &mut app.config) {
                pob::Action::None => Task::none(),
                pob::Action::SaveConfig => {
                    app.save();
                    Task::none()
                }
                pob::Action::Compare(text) => app.pob_test(text),
                pob::Action::Upgrade(action) => app.upgrade_action(action),
                pob::Action::Open(url) => {
                    app.open_url(&url);
                    Task::none()
                }
                // O Colar do "Testar um item": **uma** leitura da área de transferência pela janela do Guia, que está em foco
                // porque o clique veio dela (como o Colar do Craft).
                pob::Action::Settings => app.open_settings(settings::Origin::Pob),
                pob::Action::Stage(slot) => {
                    let go = update(app, Message::Go(Tab::MyBuild));
                    app.mine.show_slot(&slot);
                    go
                }
                pob::Action::Paste => iced::clipboard::read()
                    .map(|text| Message::Pob(pob::Message::Compare(pob::compare::Message::Pasted(text)))),
            };
            // A habilidade escolhida, a lista aberta: o pedido ao PoB2 sai já, sem esperar o pulso.
            Task::batch([task, app.pob_tab_jobs()])
        }
        Message::UpgradeDone(outcome) => {
            app.upgrade_done(outcome);
            Task::none()
        }
        Message::PobAnswer { card, answer } => {
            app.pob_answer(card, answer);
            Task::none()
        }
        Message::PobClosed(closed) => {
            app.comparator.motor_closing = false;
            if closed || !app.comparator.motor.running() {
                if closed {
                    app.log.line("comparador: PoB2 fechado (parado)");
                }
                app.comparator.motor_used = None;
            }
            Task::none()
        }
        Message::Price(message) => {
            let effects = app.price.update(message, &app.config);
            app.price_effects(effects);
            app.sync_overlays();
            app.price_jobs()
        }
        Message::Outside(Outside::Overlay(event)) => app.overlay_event(event),
        // Só com o menu à vista: uma tecla atrasada de um menu que já fechou não vai a lugar nenhum.
        Message::Outside(Outside::MenuKey(key)) => {
            if let Some(overlays) = app.overlays.process.as_mut().filter(|_| app.overlays.menu_sent.is_some()) {
                overlays.menu_key(key);
            }
            Task::none()
        }
        Message::Quick => {
            app.quick();
            Task::batch([app.price_jobs(), app.pob_jobs()])
        }
        // Saindo, só falta a janela que está nascendo. Se ela não nascer, o prazo acaba aqui.
        Message::Pulse if app.quitting => app.leave(),
        Message::Pulse => {
            app.pulse();
            app.tools.tick(Instant::now());
            app.campaign.tick(Instant::now());
            app.maps.tick(Instant::now());
            app.guides.tick(Instant::now());
            app.craft.tick(Instant::now());
            app.desk.tick(now_ms() as f64);
            app.pob.upgrade.tick();
            // As cotações do Craft passam de 30 min com a aba aberta: renova. Só com a janela à vista, para o app
            // escondido na bandeja não ficar pedindo ao poe.ninja durante a partida.
            let craft_prices = if app.tab == Tab::Craft
                && app.main_window().is_some()
                && app.craft.wants_prices(Instant::now(), false)
            {
                app.craft_prices()
            } else {
                Task::none()
            };
            // As imagens da aba à vista acompanham o que muda com ela aberta: a build seguida (importada, trocada)
            // traz a imagem do cabeçalho dela, e a escala da tela crescendo (outro monitor, a "Escala da interface")
            // as abre de novo, maiores. Sem nada disso, não pede nada.
            let tab_art = if app.main_window().is_some() { app.tab_art() } else { Task::none() };
            Task::batch([
                app.follow(),
                app.price_jobs(),
                app.pob_jobs(),
                app.pob_tab_jobs(),
                app.pob_idle(),
                craft_prices,
                tab_art,
            ])
        }
        // Modo captura: espera a tela assentar (fontes e primeiro desenho) e salva o PNG.
        Message::Frame => {
            app.capture.frames += 1;
            // `GDE_SNAPSHOT_STEP`: em que quadro avançar uma etapa, para capturar a animação no meio.
            if app.capture.step == Some(app.capture.frames) {
                return update(app, Message::Campaign(campaign::Message::Next));
            }
            if app.capture.frames != app.capture.frame {
                return Task::none();
            }
            match app.main_window() {
                Some(id) => window::screenshot(id).map(Message::Captured),
                None => Task::none(),
            }
        }
        Message::Captured(shot) => {
            let Some(dir) = app.capture.dir.clone() else { return app.quit("captura sem pasta") };
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join(format!("{}.png", app.tab.label_key().replace('.', "-")));
            let (width, height) = (shot.size.width, shot.size.height);
            match image::RgbaImage::from_raw(width, height, shot.rgba.to_vec()) {
                Some(image) => match image.save(&file) {
                    Ok(()) => app.log.line(&format!("captura salva: {} ({width}x{height})", file.display())),
                    Err(err) => app.log.line(&format!("captura falhou: {err}")),
                },
                None => app.log.line("captura: os bytes não formaram imagem"),
            }
            app.quit("captura pronta")
        }
    }
}
