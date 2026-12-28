//! A checagem de preço e a busca de pedras-guia da aba Mapas no site de trade.

use super::*;

impl App {
    /// O atalho da checagem de preço. O de "sem fechar sozinha" com ela aberta assim fecha; senão, o item
    /// debaixo do mouse é copiado e a janela abre quando a cópia chegar (`Effect::Price`).
    pub(super) fn price_key(&mut self, locked: bool) -> Task<Message> {
        if !self.config.price.enabled || self.overlays.process.is_none() {
            return Task::none();
        }
        // A tecla segurada se repete: logo depois de abrir, o atalho não conta.
        if self.price.just_opened(Instant::now()) {
            return Task::none();
        }
        if locked && self.price.is_locked() {
            self.price.close();
            self.sync_overlays();
            return Task::none();
        }
        self.play(|ingame, platform, scene| ingame.price_check(locked, platform, scene));
        Task::none()
    }

    /// O que a checagem de preço pediu ao app.
    pub(super) fn price_effects(&mut self, effects: Vec<crate::price::Effect>) {
        for effect in effects {
            match effect {
                // O pedido já está guardado no estado; sai pelo `price_jobs`.
                crate::price::Effect::Run(_) => {}
                crate::price::Effect::Open(address) => {
                    if let Err(err) = system::open_url(&address) {
                        self.log.line(&format!("não deu para abrir o site de trade: {err}"));
                    }
                }
                crate::price::Effect::Log(line) => self.log.line(line),
            }
        }
    }

    /// Os pedidos à rede que a checagem de preço deixou, cada um numa thread. A resposta volta como mensagem.
    pub(super) fn price_jobs(&mut self) -> Task<Message> {
        let jobs = self.price.take_jobs();
        Task::batch(jobs.into_iter().map(|job| {
            let api = self.net.clone();
            let token = crate::price::token_of(&job);
            crate::net_task::blocking(
                move || crate::price::run(job, api.as_ref()),
                move |answer| Message::Price(answer.unwrap_or(crate::price::Message::Lost(token))),
            )
        }))
    }

    /// A janela de preço some sozinha? O mouse longe (no modo comum) ou outra janela na frente do jogo.
    pub(super) fn price_tick(&mut self) {
        if !self.price.is_open() {
            return;
        }
        let cursor = self.platform.as_mut().and_then(|platform| platform.cursor());
        let focused = !self.game.foreground.available || self.game.foreground.poe_focused;
        // Segurar um modificador do atalho (o Ctrl ou o Alt do Ctrl+Alt+D) mantém aberta a que fecha sozinha.
        let accel = &self.config.hotkeys.price_check;
        let holding =
            !self.price.is_locked() && self.platform.as_mut().is_some_and(|platform| platform.holding(accel));
        if self.price.tick(Instant::now(), cursor, focused, holding) {
            self.log.line("checagem de preço fechada (mouse longe ou outra janela na frente)");
        }
    }

    // ── a busca de pedras-guia no site de trade (aba Mapas) ──

    /// Manda ao site a busca com os critérios da regex, numa thread, e a resposta volta como `MapTrade`. Liga e tipo de
    /// anúncio são os dos ajustes da checagem de preço (liga vazia: a sugerida pelo site, como lá).
    pub(super) fn map_trade(&mut self) -> Task<Message> {
        let trade = gde_core::maps::trade_search_by(
            &self.progress.data().map_mods,
            &self.config.map_info,
            self.map_log.search(),
            self.config.price.listing,
        );
        if trade.is_empty() {
            return Task::none();
        }
        // A regex da aba vai junto para a área de transferência: no vendedor, o jogador cola na busca e acha de uma vez
        // as pedras-guia que comprou (ideia do `upstream`). O aviso de "copiado" é o mesmo do botão Copiar.
        let copy = match self.map_trade_regex() {
            Some(regex) => self.copy(regex),
            None => Task::none(),
        };
        self.maps.trade_sent();
        Task::batch([copy, self.site_search(trade.query, Message::MapTrade)])
    }

    /// Manda uma busca pronta ao site de trade, numa thread; o endereço do resultado (ou o erro) volta em `done`.
    fn site_search(
        &self,
        query: serde_json::Value,
        done: fn(Result<String, gde_net::NetError>) -> Message,
    ) -> Task<Message> {
        let league = self.config.price.league.trim().to_owned();
        let api = std::sync::Arc::clone(&self.net);
        crate::net_task::blocking(
            move || {
                let league = if league.is_empty() { api.leagues()?.suggested } else { league };
                let found = api.search(&league, &query)?;
                let url = gde_core::price::check::trade_url(&league, &found.id);
                if url.is_empty() {
                    return Err(gde_net::NetError::new(gde_net::NetErrorKind::Parse));
                }
                Ok(url)
            },
            move |answer| done(answer.unwrap_or_else(|| Err(gde_net::NetError::new(gde_net::NetErrorKind::Parse)))),
        )
    }

    /// A resposta do site: abre o navegador. Devolve o que a tela mostra quando não deu: a frase do erro e, se o site
    /// disse, em quantos segundos dá para tentar de novo. `what` é o nome da busca no registro.
    fn site_open(&self, answer: Result<String, gde_net::NetError>, what: &str) -> Result<(), (String, Option<u64>)> {
        match answer {
            Ok(url) => match system::open_url(&url) {
                Ok(()) => {
                    self.log.line(&format!("{what} aberta no site de trade"));
                    Ok(())
                }
                Err(err) => {
                    self.log.line(&format!("não deu para abrir o site de trade: {err}"));
                    Err((self.dict.t("mp.trade.noBrowser"), None))
                }
            },
            Err(err) => {
                self.log.line(&format!("{what} no site de trade falhou: {:?}", err.kind));
                Err((crate::net_text::error_text(self.dict, &err), err.retry))
            }
        }
    }

    // ── a busca de tábuas no site de trade (Ferramentas › Regex) ──

    /// Manda ao site a busca que a tela das tábuas montou; a resposta volta como `TabletTrade`.
    pub(super) fn tablet_trade(&mut self, query: serde_json::Value) -> Task<Message> {
        self.tools.regex_trade().sent();
        self.site_search(query, Message::TabletTrade)
    }

    pub(super) fn tablet_trade_done(&mut self, answer: Result<String, gde_net::NetError>) {
        let outcome = self.site_open(answer, "busca de tábuas");
        self.tools.regex_trade().done(outcome, Instant::now());
    }

    /// A busca da aba Mapas (a mesma da subaba Busca), quando há uma e ela cabe no campo do jogo.
    pub(super) fn map_trade_regex(&self) -> Option<String> {
        let data = self.progress.data();
        // No idioma em que o jogo está: é lá que a busca vai ser colada.
        let names = self.config.ui.game_names;
        let text = gde_core::maps::search_by(
            &data.map_mods,
            data.map_tokens(names),
            &self.config.map_info,
            self.map_log.search(),
            names,
        )
        .text;
        (!text.is_empty() && text.chars().count() <= gde_core::regex_tools::SEARCH_LIMIT).then_some(text)
    }

    /// A resposta do site: abre o navegador e conta à aba Mapas como foi.
    pub(super) fn map_trade_done(&mut self, answer: Result<String, gde_net::NetError>) {
        let outcome = self.site_open(answer, "busca de pedras-guia");
        self.maps.trade_done(outcome, Instant::now());
    }
}
