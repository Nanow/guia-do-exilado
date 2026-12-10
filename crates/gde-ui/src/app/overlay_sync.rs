//! O que vai para o processo dos overlays: os retratos do HUD, do popup, do menu, da janela de preço e dos widgets
//! (só o que mudou atravessa), e o que o jogador clica lá.

use super::*;

/// O processo dos overlays e o último retrato mandado a cada um.
pub(super) struct OverlaySync {
    /// O processo dos overlays, pelo contrato. `None` onde o compositor não tem como mostrá-los.
    pub(super) process: Option<Box<dyn Overlays>>,
    /// Tamanho da tela, de onde sai o zoom dos overlays. Ver [`DEFAULT_SCREEN`].
    pub(super) screen: overlay::Screen,
    /// O último retrato mandado ao HUD: só o que muda atravessa, e HUD parado não redesenha.
    pub(super) hud_sent: Option<HudFrame>,
    /// O do popup de item, pela mesma regra.
    pub(super) item_sent: Option<ItemFrame>,
    /// O do menu de macros ou de regex.
    pub(super) menu_sent: Option<MenuFrame>,
    /// O da janela de preço (ou do card do comparador, que mora nela).
    pub(super) price_sent: Option<overlays::price::PriceFrame>,
    /// Desde quando o jogo está fechado **e** não há nada por cima dele. Ver [`App::rest_overlays`].
    pub(super) idle_since: Option<Instant>,
}

impl OverlaySync {
    pub(super) fn new(process: Option<Box<dyn Overlays>>) -> Self {
        Self {
            process,
            screen: DEFAULT_SCREEN,
            hud_sent: None,
            item_sent: None,
            menu_sent: None,
            price_sent: None,
            idle_since: None,
        }
    }
}

impl App {
    /// Um ajuste mudou: o que está à vista por cima do jogo acompanha na hora.
    pub(super) fn refresh_ingame(&mut self) {
        self.play(|ingame, _, scene| ingame.refresh(scene));
        self.sync_overlays();
    }

    /// Manda aos overlays o que mudou.
    pub(super) fn sync_overlays(&mut self) {
        self.sync_hud();
        self.sync_widgets();
        let Some(overlays) = &mut self.overlays.process else { return };
        // Saindo, nada novo aparece. Não entregue fica por mandar: a próxima volta tenta de novo.
        let item = self.ingame.item_frame().filter(|_| !self.quitting);
        if item != self.overlays.item_sent.as_ref() && overlays.item(item.cloned()) {
            self.overlays.item_sent = item.cloned();
        }
        let menu = self.ingame.menu_frame().filter(|_| !self.quitting);
        if menu != self.overlays.menu_sent.as_ref() && overlays.menu(menu.cloned()) {
            self.overlays.menu_sent = menu.cloned();
        }
        // No Windows o menu não pega o teclado: as teclas dele ficam registradas como atalhos enquanto ele está à vista.
        // Fechado, elas saem do registro aqui mesmo, antes de qualquer tecla ir ao jogo (o Enter da macro de chat).
        let menu_keys = menu.is_some() && self.overlays.menu_sent.is_some();
        if let Some(platform) = &mut self.platform {
            platform.set_menu_keys(menu_keys);
        }
        // O card do PoB2 mora na janela de preço: aberto, é ele que vai.
        let price = self
            .comparator
            .card
            .frame(&self.config)
            .or_else(|| self.price.frame(&self.config, self.progress.data(), now_ms()))
            .filter(|_| !self.quitting);
        if price != self.overlays.price_sent && overlays.price(price.clone()) {
            self.overlays.price_sent = price;
        }
        // O campo de número aberto: no Windows as teclas dele ficam registradas como atalhos enquanto ele está aberto, e
        // saem na hora em que ele fecha. Com um menu à vista, as teclas são do menu.
        let typing = self.price.typing() && self.overlays.price_sent.is_some() && !menu_keys;
        if self.price_typing && !typing {
            self.price_return = Some(Instant::now() + PRICE_RETURN);
        }
        self.price_typing = typing;
        if let Some(platform) = &mut self.platform {
            platform.set_typing_keys(typing);
        }
    }

    /// Manda aos widgets (o alarme, a nota, o card da "Minha build" e o aviso de etapa nova) o que mudou.
    pub(super) fn sync_widgets(&mut self) {
        // Sem o processo dos overlays não há a quem mandar: o card da build nem é montado (até 10/12/2026 era, a cada
        // volta do relógio rápido).
        if self.overlays.process.is_none() {
            return;
        }
        let build = crate::tools_desk::BuildParts {
            card: self.my_build.card(&self.config, self.char_level(), self.progress.view(&self.config).data),
            notice: self.my_build.notice(&self.config),
        };
        let Some(overlays) = &mut self.overlays.process else { return };
        // Porte do `evalWidgets`: com o jogo ou o Guia em primeiro plano (sem saber, aparecem).
        let in_game = !self.game.foreground.available || self.game.foreground.poe_focused || self.window.focused;
        let monitor = self.game.place.as_ref().map_or("", |place| place.monitor.as_str());
        let frame = self
            .desk
            .frame(&self.config, monitor, self.overlays.screen, in_game, now_ms() as f64, build)
            .filter(|_| !self.quitting && !waiting_for_place(self.platform.is_some(), self.game.place.is_some(), self.game.pulses));
        if frame != self.desk.sent && overlays.widgets(frame.clone()) {
            self.desk.sent = frame;
        }
    }

    // ── o HUD ──

    /// O HUD deve estar à vista agora?
    pub(super) fn hud_gate(&self) -> HudGate<'_> {
        HudGate {
            enabled: self.config.hud.enabled,
            only_with_game: self.config.hud.only_with_game,
            hide_outside_campaign: self.config.hud.hide_outside_campaign,
            // Sem conseguir ler o log o app não sabe onde o personagem está: área velha não vale.
            area_id: self.game.state.area_id.as_deref().filter(|_| self.game.state.status == LogStatus::Ok),
            at_login: self.game.state.on_login_screen,
            focus_available: self.game.foreground.available,
            game_focused: self.game.foreground.poe_focused,
        }
    }

    /// O que o HUD deve mostrar. `None` = nada.
    pub(super) fn hud_frame(&self) -> Option<HudFrame> {
        let waiting = waiting_for_place(self.platform.is_some(), self.game.place.is_some(), self.game.pulses);
        if self.quitting || waiting || !self.hud_gate().visible() {
            return None;
        }
        let pages = self.progress.pages(&self.config);
        let env = self.timer_env();
        let mut snap = hud::snapshot(hud::HudInput {
            view: self.progress.view(&self.config),
            dict: self.dict,
            cfg: &self.config,
            pages: &pages,
            timer: self.progress.timer(),
            timer_env: &env,
            level: self.progress.level(&self.game.state),
            area_id: self.game.state.area_id.as_deref(),
            // Os alarmes da aba Ferramentas: até três, no rodapé.
            alarms: self.desk.hud_alarms(now_ms() as f64),
        });
        snap.clicks_blocked = self.game.place.as_ref().is_some_and(|place| place.clicks_blocked);
        Some(HudFrame {
            snap,
            lang: self.config.ui.lang,
            names: self.config.ui.game_names,
            motion: self.config.motion(),
            monitor: self.game.place.as_ref().map_or_else(String::new, |place| place.monitor.clone()),
            screen: self.overlays.screen,
            scale: self.config.hud.scale,
            place: HudFrame::place_for(self.overlays.screen, &self.config.hud),
        })
    }

    /// Manda o retrato do HUD, se ele mudou.
    pub(super) fn sync_hud(&mut self) {
        if self.overlays.process.is_none() {
            return;
        }
        let frame = self.hud_frame();
        if frame == self.overlays.hud_sent {
            return;
        }
        // Não entregue (o processo caiu vezes demais) fica por mandar: o próximo pulso tenta de novo.
        let delivered = self.overlays.process.as_mut().is_some_and(|overlays| overlays.hud(frame.clone()));
        if delivered {
            self.overlays.hud_sent = frame;
        }
    }

    /// Devolve o HUD ao lugar de fábrica. O lugar depende do monitor, e vai gravado, e não apagado: é o que o
    /// app em Electron faz, e os dois leem o mesmo arquivo.
    pub(super) fn reset_hud(&mut self) {
        let size = overlay::hud_size(self.overlays.screen, self.config.hud.scale);
        let home = overlay::default_hud_position(self.overlays.screen, self.config.hud.scale);
        self.place_hud(overlay::Rect { x: home.x, y: home.y, width: size.0, height: size.1 });
    }

    /// Grava onde o HUD mora.
    pub(super) fn place_hud(&mut self, rect: overlay::Rect) {
        let (pos, height, version) = overlay::hud_saved_position(rect);
        self.config.hud.pos = Some(pos);
        self.config.hud.pos_h = Some(height);
        self.config.hud.pos_v = Some(version);
        self.save();
    }

    /// Liga ou desliga o HUD, como a chave das Configurações.
    pub(super) fn set_hud(&mut self, on: bool) {
        self.config.hud.enabled = on;
        self.log.line(if on { "HUD ligado" } else { "HUD desligado" });
        self.save();
    }

    /// O que o jogador pediu num overlay (ou por um atalho, que faz o mesmo que o botão).
    pub(super) fn overlay_event(&mut self, event: overlays::Event) -> Task<Message> {
        let agora = now_ms();
        let task = match event {
            overlays::Event::Command(HudCommand::Prev) => {
                self.progress.prev(&self.config, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::Next) => {
                self.progress.next(&self.config, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::Pause) => {
                let env = self.timer_env();
                self.progress.toggle_timer(&self.config, &env, agora);
                Task::none()
            }
            overlays::Event::Command(HudCommand::OpenRoute) => {
                let open = self.show();
                Task::batch([open, update(self, Message::Go(Tab::Campaign))])
            }
            overlays::Event::Command(HudCommand::Close) => {
                self.set_hud(false);
                Task::none()
            }
            overlays::Event::Moved(rect) => {
                self.place_hud(rect);
                Task::none()
            }
            overlays::Event::Item(command) => {
                if let ItemCommand::Rank(id) = &command {
                    item_card::cycle_rank(&mut self.config, id);
                    self.save();
                }
                self.play(|ingame, _, scene| ingame.item_command(&command, scene));
                // "Comparar no PoB2" deixa o pedido do card; "Buscar upgrade" pede a janela do Guia.
                let reveal = if self.pob.take_reveal() { self.show() } else { Task::none() };
                return Task::batch([self.pob_jobs(), reveal]);
            }
            overlays::Event::ItemPlaced(rect) => {
                self.ingame.item_placed(rect);
                return Task::none();
            }
            overlays::Event::Macro(row) => {
                self.play(|ingame, _, scene| ingame.choose(row, scene));
                return Task::none();
            }
            overlays::Event::Regex { id, variant } => {
                self.play(|ingame, platform, scene| ingame.choose_regex(&id, variant, platform, scene));
                return Task::none();
            }
            overlays::Event::MenuClose => {
                self.play(|ingame, _, scene| ingame.close_menu(scene.now));
                return Task::none();
            }
            overlays::Event::Price(command) if self.comparator.card.is_open() => return self.card_command(command),
            overlays::Event::Price(command) => {
                return update(self, Message::Price(crate::price::Message::Command(command)));
            }
            overlays::Event::PricePlaced(rect) => {
                if self.comparator.card.is_open() {
                    self.comparator.card.placed(rect);
                } else {
                    self.price.placed(rect);
                }
                return Task::none();
            }
            overlays::Event::Lost => {
                // Esquecer o que foi mandado faz o próximo pulso abrir o HUD de novo. O popup e o menu não
                // voltam: eram uma resposta a algo que o jogador fez agora.
                self.overlays.hud_sent = None;
                self.overlays.item_sent = None;
                self.overlays.menu_sent = None;
                self.overlays.price_sent = None;
                self.price.close();
                self.comparator.card.close();
                self.desk.sent = None;
                self.ingame.lost(Instant::now());
                return Task::none();
            }
            overlays::Event::Widget(gde_core::tools::WidgetCommand::Build(command)) => {
                let level = self.char_level();
                let copy = self.my_build.command(command, &self.config, level);
                self.sync_overlays();
                // O nome da gema vai para a área de transferência, para colar na busca do vendedor ou do baú.
                return match copy {
                    Some(text) => match self.platform.as_mut().map(|platform| platform.set_clipboard_text(&text)) {
                        Some(_) => Task::none(),
                        None => iced::clipboard::write(text),
                    },
                    None => Task::none(),
                };
            }
            overlays::Event::Widget(command) => {
                self.desk.command(&command, agora as f64);
                self.sync_overlays();
                return Task::none();
            }
            overlays::Event::WidgetMoved(kind, at) => {
                self.desk.moved(kind, at);
                return Task::none();
            }
        };
        self.sync_hud();
        Task::batch([task, self.follow()])
    }
}
