//! A ligação com o jogo: o pulso, a leitura do `Client.txt`, o ritmo do movimento e o que o jogador faz dentro do
//! jogo (copiar um item, abrir um menu, mandar uma macro).

use super::*;

/// O que o app sabe do jogo, pela camada de sistema e pelo `Client.txt`.
pub(super) struct GameLink {
    /// A leitura do `Client.txt`.
    pub(super) watcher: LogWatcher,
    /// O que a leitura conta sobre o personagem.
    pub(super) state: LogState,
    /// Quem está em foco, pela última consulta.
    pub(super) foreground: gde_platform::Foreground,
    /// Janela do jogo aberta, mesmo sem foco. `None` = não deu para consultar.
    pub(super) open: Option<bool>,
    /// Onde o jogo está, pela última consulta.
    pub(super) place: Option<GamePlace>,
    /// Segundos sem teclado nem mouse, pelo último pulso.
    pub(super) idle: f64,
    /// Pulsos já dados (decide o que é lido em qual volta).
    pub(super) pulses: u64,
}

impl GameLink {
    pub(super) fn new() -> Self {
        Self {
            watcher: LogWatcher::new(),
            state: LogState::new(),
            foreground: gde_platform::Foreground::default(),
            open: None,
            place: None,
            idle: 0.0,
            pulses: 0,
        }
    }
}

impl App {
    /// Começa a acompanhar o `Client.txt`: o escolhido nas Configurações, ou o mais recente que a
    /// busca achar (bibliotecas Steam e, como reserva, prefixo Proton).
    pub(super) fn start_watching(&mut self) {
        let escolhido = self.config.log.file.clone();
        let arquivo = poe_paths::pick_client_log(escolhido.as_deref());
        match &arquivo {
            Some(caminho) => self.log.line(&format!("acompanhando o log: {}", caminho.display())),
            None => self.log.line("nenhum Client.txt encontrado; defina o arquivo nas Configurações"),
        }
        self.game.watcher.set_character(&self.config.log.character);
        let eventos = self.game.watcher.start(arquivo);
        self.apply_log(eventos);
    }

    /// Repassa os eventos do log para o estado do jogo e para o progresso.
    ///
    /// O guia, o cronômetro e o contador de mapas agem sobre eles.
    pub(super) fn apply_log(&mut self, eventos: Vec<gde_platform::LogEvent>) {
        let personagem = self.config.log.character.clone();
        let agora = now_ms();
        for evento in eventos {
            let Some(sinal) = self.game.state.handle(&evento, &personagem) else { continue };
            self.map_log.signal(&sinal, &self.progress.data().atlas_maps, agora);
            if sinal == gde_platform::Signal::StatusChanged {
                self.log.line(&format!("leitura do log: {:?}", self.game.state.status));
            }
            if self.progress.signal(&sinal, &self.game.state, &self.config, agora) {
                self.log.line("o log mexeu no progresso (guia ou cronômetro)");
            }
            // Virou o ato ou acabou a campanha: a planilha acompanha, como no app em Electron.
            if self.progress.take_export() {
                let _ = self.export_csv();
            }
        }
        // A "Minha build" acompanha o nível: subir para outra etapa põe o aviso no ar.
        let level = self.char_level();
        self.my_build.level(level, &self.config, Instant::now());
    }

    /// O que o cronômetro precisa saber: foco, inatividade e onde o personagem está.
    pub(super) fn timer_env(&self) -> gde_core::timer::TimerEnv {
        self.game.state.timer_env(&self.game.foreground, self.game.idle)
    }

    /// O guia pode ter andado: traz a etapa à vista e abre a ilustração do ato, se for preciso.
    ///
    /// Só com a Campanha aberta: rolar uma lista que não está na tela não faz efeito, e ela ficaria
    /// fora do lugar quando aparecesse. E só com a janela aberta: na bandeja a ilustração seria memória à toa.
    pub(super) fn follow(&mut self) -> Task<Message> {
        if self.tab != Tab::Campaign || self.main_window().is_none() {
            return Task::none();
        }
        let follow = self.campaign.follow(self.theme, &self.progress.pages(&self.config));
        let mut tasks = Vec::new();
        if let Some(y) = follow.scroll {
            let offset = iced::widget::scrollable::AbsoluteOffset { x: 0.0, y };
            tasks.push(iced::widget::operation::scroll_to(campaign::list_id(), offset));
        }
        if let Some(scene) = follow.art {
            tasks.push(Task::perform(async move { art::decode(scene) }, move |handle| {
                Message::Campaign(campaign::Message::Art(scene, handle))
            }));
        }
        Task::batch(tasks)
    }

    /// Quanto a janela principal pode se mexer agora.
    pub(super) fn pace(&self) -> Pace {
        if let Some(forced) = self.capture.forced_pace {
            return forced;
        }
        // A captura tem de sair igual toda vez: os enfeites aparecem parados e nada toca.
        if self.capture.dir.is_some() {
            return Pace::POSED;
        }
        Pace::main(Conditions {
            choice: self.config.motion(),
            focused: self.window.focused,
            game_focused: self.game.foreground.available && self.game.foreground.poe_focused,
        })
    }

    /// Uma volta da camada de sistema.
    pub(super) fn pulse(&mut self) {
        if let Some(plataforma) = &mut self.platform {
            // O foco em todo pulso: é ele que abre e fecha o filtro dos atalhos, e quem registra a
            // estratégia no `debug.log` (só quando muda) é a própria camada.
            self.game.foreground = plataforma.foreground();
            // Com o menu de macros à vista o teclado é dele: para o sistema, a janela da frente é a do Guia (no
            // Windows) ou nenhuma (no Linux). O jogador continua no jogo, e o HUD e o cronômetro não podem achar que
            // ele saiu. O mesmo com o campo de número da janela de preço aberto (no Linux ele pega o teclado), e
            // logo depois de ele fechar, enquanto o compositor devolve o foco: sem isto, a janela de preço fecharia.
            // Com outro programa na frente, o jogador saiu de verdade. No Windows o menu continua à vista: as teclas
            // dele já voltaram ao outro programa.
            let now = Instant::now();
            let price_holds = self.price.typing() || self.price_return.is_some_and(|until| now < until);
            if (self.ingame.holds_focus() || price_holds) && !self.game.foreground.poe_focused {
                if self.game.foreground.someone_else() {
                    self.ingame.other_window(plataforma.menu_keys_follow_focus());
                } else {
                    self.game.foreground.poe_focused = true;
                }
            }
            if self.game.pulses.is_multiple_of(4) {
                self.game.open = plataforma.game_window_exists();
                // Sem resposta do sistema vale 0: o cronômetro nunca pausa por inatividade.
                self.game.idle = plataforma.idle_seconds().unwrap_or(0.0);
            }
            // Sem resposta, a pergunta se repete em todo pulso: o HUD está esperando por ela.
            if self.game.pulses.is_multiple_of(4) || self.game.place.is_none() {
                self.game.place = plataforma.game_place();
                self.overlays.screen = self.game.place.as_ref().map_or(DEFAULT_SCREEN, |place| place.screen);
            }
        }

        if self.game.pulses.is_multiple_of(2) {
            let eventos = self.game.watcher.poll();
            if !eventos.is_empty() {
                self.apply_log(eventos);
            }
        }
        if self.game.pulses.is_multiple_of(4) {
            let env = self.timer_env();
            self.progress.pass(&self.config, &env, now_ms());
        }
        self.game.pulses = self.game.pulses.wrapping_add(1);
        self.quick();
        if let Some(overlays) = &mut self.overlays.process {
            overlays.watch();
        }
        self.rest_overlays(Instant::now());
    }

    /// Com o jogo fechado há [`GAME_GONE`] e nada por cima dele, o processo dos overlays é dispensado: parado,
    /// ele segura memória e placa de vídeo à toa. Sem saber se o jogo está aberto, ele fica.
    pub(super) fn rest_overlays(&mut self, now: Instant) {
        let showing = self.overlays.hud_sent.is_some()
            || self.overlays.item_sent.is_some()
            || self.overlays.menu_sent.is_some()
            || self.overlays.price_sent.is_some()
            || self.desk.sent.is_some();
        if showing || self.game.open != Some(false) {
            self.overlays.idle_since = None;
            return;
        }
        let since = *self.overlays.idle_since.get_or_insert(now);
        if now.saturating_duration_since(since) >= GAME_GONE {
            self.overlays.idle_since = None;
            if let Some(overlays) = &mut self.overlays.process {
                overlays.rest();
            }
        }
    }

    // ── por cima do jogo ──

    /// Faz alguma coisa por cima do jogo, cumpre o que ela pedir e manda o que mudou aos overlays. Sem a
    /// camada de sistema não há o que fazer.
    pub(super) fn play(&mut self, act: impl FnOnce(&mut InGame, &mut dyn Platform, &Scene<'_>)) {
        if self.act(act) {
            self.sync_overlays();
        }
    }

    /// O `play` sem mandar nada aos overlays, para quem ainda vai mexer em mais coisa antes. `false` sem a camada de
    /// sistema.
    fn act(&mut self, act: impl FnOnce(&mut InGame, &mut dyn Platform, &Scene<'_>)) -> bool {
        // Sem overlays não há onde mostrar, e o app nem olha a área de transferência; as macros, que não
        // mostram nada, seguem valendo.
        let Some(platform) = &mut self.platform else { return false };
        let scene = Scene {
            now: Instant::now(),
            config: &self.config,
            view: self.progress.view(&self.config),
            screen: self.overlays.screen,
            monitor: self.game.place.as_ref().map_or("", |place| place.monitor.as_str()),
            clicks_blocked: self.game.place.as_ref().is_some_and(|place| place.clicks_blocked),
            focused: self.game.foreground.poe_focused,
        };
        act(&mut self.ingame, platform.as_mut(), &scene);
        for effect in self.ingame.take_effects() {
            self.carry_out(effect);
        }
        true
    }

    /// Uma volta do relógio rápido. Os overlays recebem o que mudou uma vez só, no fim: até 10/12/2026 o quadro de
    /// cada um era montado duas vezes por volta (uma no `play`, outra aqui).
    pub(super) fn quick(&mut self) {
        self.act(|ingame, platform, scene| ingame.tick(platform, scene));
        self.price_tick();
        self.card_tick();
        self.my_build.tick(Instant::now());
        self.sync_overlays();
    }

    pub(super) fn carry_out(&mut self, effect: Effect) {
        match effect {
            Effect::Open(address) => {
                if let Err(err) = system::open_url(&address) {
                    self.log.line(&format!("não deu para abrir a página do item: {err}"));
                }
            }
            // O item copiado é de um cliente em português, e o jogador nunca escolheu o idioma do jogo.
            Effect::Portuguese => {
                self.config.ui.game_names = gde_core::config::GameNames::Pt;
                self.sync_dict();
                self.log.line("idioma do jogo detectado: português");
                self.save();
                // O popup que acabou de abrir já sai com os nomes em português.
                self.refresh_ingame();
            }
            Effect::LastRegex(id) => {
                self.config.regex.quick.last_id = Some(id);
                self.save();
            }
            Effect::Log(line) => self.log.line(line),
            Effect::Price { text, locked, spot, blocked } => {
                // A checagem de preço e o card do PoB2 dividem a janela: um nunca aparece junto com o outro.
                self.comparator.card.close();
                let names = self.progress.view(&self.config).data.names_reverse.clone();
                let ask = crate::price::Ask { text, locked, spot, blocked };
                let effects = self.price.start(ask, &self.config, &names, Instant::now());
                self.log.line(if locked { "checagem de preço aberta (sem fechar sozinha)" } else { "checagem de preço aberta" });
                self.price_effects(effects);
            }
            Effect::Pob { text, spot, blocked } => {
                self.price.close();
                self.pob.ensure_scanned(&self.config);
                let setup = self.pob.compare.setup();
                let warm = self.comparator.motor_used.is_some() && self.comparator.motor.running();
                self.comparator.card.start(&text, spot, blocked, setup, warm, Instant::now());
                self.log.line("comparador: card do PoB2 aberto");
            }
            Effect::Upgrade { text, class } => {
                self.comparator.card.close();
                self.tab = Tab::Pob;
                self.mine.close_popovers();
                self.pob.ensure_scanned(&self.config);
                self.pob.upgrade_item(text, &class);
                self.log.line("comparador: busca de upgrade pedida pelo popup");
            }
        }
    }
}

impl App {
    /// O nível do personagem, pelo `Client.txt`.
    pub(super) fn char_level(&self) -> Option<u32> {
        self.game.state.level.and_then(|level| u32::try_from(level).ok())
    }

    /// O Alt+B: abre ou fecha o card da "Minha build". Ao abrir, a build ligada a um arquivo do PoB2 é lida de novo se
    /// o jogador a salvou depois (o `pob-follow.cjs` do `upstream` vigia o arquivo; aqui ele é conferido ao abrir).
    pub(super) fn follow_key(&mut self) -> Task<Message> {
        if !self.my_build.open {
            let id = self.config.follow.active_id.clone();
            if self.my_build.refresh(&id) {
                self.log.line("minha build: o arquivo do PoB2 mudou, build lida de novo");
            }
        }
        if !self.my_build.toggle(&self.config) {
            self.log.line("minha build: Alt+B sem build seguida");
        }
        self.sync_overlays();
        Task::none()
    }
}
