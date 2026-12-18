//! O comparador com o PoB2: o atalho, o motor (o processo `--pob`), o card por cima do jogo e a busca de upgrades.

use super::*;

/// O comparador com o PoB2: o card por cima do jogo e o motor.
#[derive(Default)]
pub(super) struct ComparatorLink {
    /// O card do comparador por cima do jogo (mora na janela de preço).
    pub(super) card: crate::comparator::Card,
    /// O motor do PoB2 (o processo `--pob`), dividido entre as threads dos pedidos.
    pub(super) motor: crate::comparator::Motor,
    /// A última vez que o motor foi usado; `None` = fechado.
    pub(super) motor_used: Option<Instant>,
    /// Um pedido para fechar o motor parado está a caminho.
    pub(super) motor_closing: bool,
}

impl App {
    /// O atalho do comparador: copia o item debaixo do mouse; o card abre quando a cópia chegar (`Effect::Pob`).
    pub(super) fn pob_key(&mut self) -> Task<Message> {
        if self.overlays.process.is_none() || self.comparator.card.just_opened(Instant::now()) {
            return Task::none();
        }
        self.play(|ingame, platform, scene| ingame.pob_compare(platform, scene));
        Task::none()
    }

    /// O pedido ao motor, com o que ele precisa para traduzir o item em português.
    pub(super) fn pob_ask(&self, program: std::path::PathBuf, build: std::path::PathBuf, text: String) -> crate::comparator::Ask {
        let names = if gde_core::item::lang::is_pt_item_text(&text) {
            self.progress.view(&self.config).data.names_reverse.clone()
        } else {
            gde_core::data::ReverseNames::default()
        };
        let main = self.config.pob.main_skill(&build.to_string_lossy());
        crate::comparator::Ask {
            program,
            build,
            main,
            text,
            pt: self.price.pt_dicts(),
            api: self.net.clone(),
            names: std::sync::Arc::new(names),
        }
    }

    /// O pedido que o card deixou, numa thread. A resposta volta como mensagem.
    pub(super) fn pob_jobs(&mut self) -> Task<Message> {
        let Some(job) = self.comparator.card.take_job() else { return Task::none() };
        let (program, build) = job.setup;
        let ask = self.pob_ask(program, build, job.text);
        let motor = self.comparator.motor.clone();
        let token = job.token;
        self.comparator.motor_used = Some(Instant::now());
        crate::net_task::blocking(move || motor.compare(ask), move |answer| Message::PobAnswer { card: Some(token), answer })
    }

    /// O item colado na aba PoB2: o mesmo motor, a resposta vai para a aba.
    pub(super) fn pob_test(&mut self, text: String) -> Task<Message> {
        use crate::comparator::{Problem, Setup};
        match self.pob.compare.setup() {
            Setup::NoPob => {
                self.pob.compare.show(Err(Problem::NoPob), None);
                Task::none()
            }
            Setup::NoBuild(count) => {
                self.pob.compare.show(Err(Problem::NoBuild(count)), None);
                Task::none()
            }
            Setup::Ready { program, build } => {
                let ask = self.pob_ask(program, build, text);
                let motor = self.comparator.motor.clone();
                self.comparator.motor_used = Some(Instant::now());
                crate::net_task::blocking(move || motor.compare(ask), |answer| Message::PobAnswer { card: None, answer })
            }
        }
    }

    /// Os pedidos da aba PoB2 ao motor (o DPS da habilidade escolhida, a lista das habilidades), cada um numa thread. Só
    /// com a aba à vista: o PoB2 não abre à toa com o Guia escondido.
    pub(super) fn pob_tab_jobs(&mut self) -> Task<Message> {
        use pob::compare::{EngineJob, Message as Compare};
        if self.tab != Tab::Pob || self.main_window().is_none() {
            return Task::none();
        }
        let jobs = self.pob.compare.take_engine_jobs();
        if jobs.is_empty() {
            return Task::none();
        }
        self.comparator.motor_used = Some(Instant::now());
        let died = || gde_pob::Failure::new(gde_pob::Code::WorkerDied, "a thread do pedido caiu");
        let tasks = jobs.into_iter().map(|job| {
            let motor = self.comparator.motor.clone();
            match job {
                EngineJob::Skills { program, build, main } => {
                    let back = build.clone();
                    crate::net_task::blocking(
                        move || motor.skills(&program, &build, main),
                        move |result| Message::Pob(pob::Message::Compare(Compare::SkillsLoaded(back, result.unwrap_or_else(|| Err(died()))))),
                    )
                }
                EngineJob::Numbers { program, build, main } => {
                    let back = build.clone();
                    crate::net_task::blocking(
                        move || motor.numbers(&program, &build, Some(main)),
                        move |result| {
                            Message::Pob(pob::Message::Compare(Compare::NumbersLoaded(back, main, result.unwrap_or_else(|| Err(died())))))
                        },
                    )
                }
            }
        });
        Task::batch(tasks.collect::<Vec<_>>())
    }

    /// A resposta do PoB2.
    pub(super) fn pob_answer(&mut self, card: Option<u64>, answer: Option<crate::comparator::Answer>) {
        use crate::comparator::{Answer, Problem};
        self.comparator.motor_used = Some(Instant::now());
        let answer = answer.unwrap_or_else(|| Answer {
            result: Err(Problem::Failed(gde_pob::Failure::new(gde_pob::Code::WorkerDied, "a thread do pedido caiu"))),
            pt: None,
        });
        if let Some(pt) = answer.pt {
            self.price.keep_pt(pt);
        }
        // Só o código vai para o registro: a mensagem do motor pode trazer caminhos da máquina.
        if let Err(Problem::Failed(failure)) = &answer.result {
            self.log.line(&format!("comparador: o PoB2 não comparou ({:?})", failure.code));
        }
        match card {
            Some(token) => {
                if self.comparator.card.done(token, answer.result.clone()) {
                    self.pob.compare.show(answer.result, Some(now_ms()));
                }
                self.sync_overlays();
            }
            None => self.pob.compare.show(answer.result, None),
        }
    }

    /// Um pedido da busca de upgrades.
    pub(super) fn upgrade_action(&mut self, action: pob::upgrade::Action) -> Task<Message> {
        use pob::upgrade::Action;
        match action {
            Action::None | Action::Stop | Action::PickSkill => Task::none(),
            Action::SaveConfig => {
                self.save();
                Task::none()
            }
            Action::Start(ask) => self.upgrade_start(*ask),
            Action::Relaxed(ask) => {
                self.save();
                self.upgrade_start(*ask)
            }
            Action::Open(url) => {
                self.open_url(&url);
                Task::none()
            }
            Action::Copy(text) => {
                let task = self.copy(text);
                self.pob.upgrade.notice(self.dict.t("pob.trade.copied"));
                task
            }
            Action::Compare(text) => self.pob_test(text),
        }
    }

    /// Abre a thread da busca de upgrades (o PoB2, o site e o PoB2 de novo); o progresso vai pelo `Shared`.
    pub(super) fn upgrade_start(&mut self, ask: pob::upgrade::Ask) -> Task<Message> {
        use crate::comparator::{Problem, Setup};
        use crate::upgrade_search::SearchProblem;
        let (program, build) = match self.pob.compare.setup() {
            Setup::Ready { program, build } => (program, build),
            Setup::NoPob => {
                self.pob.upgrade.finished(Err(SearchProblem::Motor(Problem::NoPob)));
                return Task::none();
            }
            Setup::NoBuild(count) => {
                self.pob.upgrade.finished(Err(SearchProblem::Motor(Problem::NoBuild(count))));
                return Task::none();
            }
        };
        let names = match &ask.item {
            Some(text) if gde_core::item::lang::is_pt_item_text(text) => {
                self.progress.view(&self.config).data.names_reverse.clone()
            }
            _ => gde_core::data::ReverseNames::default(),
        };
        let main = self.config.pob.main_skill(&build.to_string_lossy());
        let request = crate::upgrade_search::Request {
            program,
            build,
            using: crate::comparator::Using { main, weapon_set: ask.weapon_set },
            slot: ask.slot,
            item: ask.item,
            weights: ask.weights,
            options: ask.options,
            filters: ask.filters,
            asked: ask.asked,
            wearable: ask.wearable,
            league: self.config.price.league.clone(),
            pt: self.price.pt_dicts(),
            api: self.net.clone(),
            names: std::sync::Arc::new(names),
        };
        let shared = std::sync::Arc::new(crate::upgrade_search::Shared::default());
        self.pob.upgrade.started(shared.clone());
        self.comparator.motor_used = Some(Instant::now());
        self.log.line("comparador: busca de upgrades começou");
        let motor = self.comparator.motor.clone();
        crate::net_task::blocking(
            move || Box::new(crate::upgrade_search::run(&motor, request, &shared, &std::thread::sleep)),
            Message::UpgradeDone,
        )
    }

    /// A busca de upgrades voltou. Só os números e os códigos vão para o registro.
    pub(super) fn upgrade_done(&mut self, outcome: Option<Box<crate::upgrade_search::Outcome>>) {
        use crate::comparator::Problem;
        use crate::upgrade_search::SearchProblem;
        self.comparator.motor_used = Some(Instant::now());
        let outcome = outcome.map(|outcome| *outcome).unwrap_or_else(|| crate::upgrade_search::Outcome {
            result: Err(SearchProblem::Motor(Problem::Failed(gde_pob::Failure::new(
                gde_pob::Code::WorkerDied,
                "a thread da busca caiu",
            )))),
            pt: None,
        });
        if let Some(pt) = outcome.pt {
            self.price.keep_pt(pt);
        }
        match &outcome.result {
            Ok(found) => self.log.line(&format!(
                "comparador: busca de upgrades com {} anúncios simulados de {} achados (parou: {}, cortada: {}, ajustes: {}, exigidos: {}, proibidos: {}, tirados: {})",
                found.candidates.len(),
                found.total,
                found.stopped,
                found.shrunk,
                found.adjusted,
                found.asked.mods.len(),
                found.asked.blocked.len(),
                found.dropped.total()
            )),
            Err(SearchProblem::Motor(Problem::Failed(failure))) => {
                self.log.line(&format!("comparador: a busca de upgrades não saiu ({:?})", failure.code));
            }
            Err(SearchProblem::Net(err)) => self.log.line(&format!("comparador: a busca de upgrades não saiu ({err})")),
            Err(other) => self.log.line(&format!("comparador: a busca de upgrades não saiu ({other:?})")),
        }
        self.pob.upgrade.finished(outcome.result);
    }

    /// O PoB2 parado há [`crate::comparator::IDLE`] fecha sozinho, numa thread (o fechamento espera o processo sair).
    pub(super) fn pob_idle(&mut self) -> Task<Message> {
        let Some(used) = self.comparator.motor_used else { return Task::none() };
        if self.comparator.motor_closing
            || used.elapsed() < crate::comparator::IDLE
            || self.comparator.card.busy()
            || self.pob.upgrade.running()
        {
            return Task::none();
        }
        self.comparator.motor_closing = true;
        let motor = self.comparator.motor.clone();
        crate::net_task::blocking(
            move || motor.close_if_idle(crate::comparator::IDLE),
            |closed| Message::PobClosed(closed.unwrap_or(false)),
        )
    }

    /// Em quantos minutos o PoB2 fecha sozinho (`None`: fechado).
    pub(super) fn pob_closes_in(&self) -> Option<u64> {
        let used = self.comparator.motor_used?;
        let left = crate::comparator::IDLE.saturating_sub(used.elapsed());
        Some(left.as_secs().div_ceil(60))
    }

    /// Um clique no card (o ×, um slot, todas as diferenças, abrir a janela).
    pub(super) fn card_command(&mut self, command: overlays::price::PriceCommand) -> Task<Message> {
        use overlays::price::PriceCommand;
        let task = match command {
            PriceCommand::Close => {
                self.comparator.card.close();
                Task::none()
            }
            PriceCommand::Pob(command) => match self.comparator.card.command(command) {
                Some(crate::comparator::CardEffect::OpenWindow) => {
                    if let Some(outcome) = self.comparator.card.outcome() {
                        self.pob.compare.show(Ok(outcome.clone()), Some(now_ms()));
                    }
                    self.comparator.card.close();
                    self.tab = Tab::Pob;
                    self.mine.close_popovers();
                    self.pob.show(pob::Sub::Compare);
                    self.pob.opened(&self.config);
                    self.show()
                }
                None => Task::none(),
            },
            _ => Task::none(),
        };
        self.sync_overlays();
        task
    }

    /// O card some sozinho? O mesmo da janela de preço que fecha sozinha.
    pub(super) fn card_tick(&mut self) {
        if !self.comparator.card.is_open() {
            return;
        }
        let cursor = self.platform.as_mut().and_then(|platform| platform.cursor());
        let focused = !self.game.foreground.available || self.game.foreground.poe_focused;
        let accel = &self.config.hotkeys.pob_compare;
        let holding = self.platform.as_mut().is_some_and(|platform| platform.holding(accel));
        if self.comparator.card.tick(Instant::now(), cursor, focused, holding) {
            self.log.line("comparador: card fechado (mouse longe ou outra janela na frente)");
        }
    }
}
