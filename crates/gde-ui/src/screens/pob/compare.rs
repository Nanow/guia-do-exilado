//! PoB2 → Comparar: o Path of Building 2 instalado, a build que o card compara e o "Testar um item".
//!
//! Nasceu na Fase C2 como Ferramentas → PoB2 upgrades (Alpha), a ponte com o PoB2 ([`docs/PLANO_COMPARADOR_POB2.md`]):
//! o Guia acha o PoB2 instalado, lista as builds salvas nele e mostra o resumo que o próprio PoB2 gravou em cada uma. Na
//! C4 virou a subaba Comparar da aba PoB2: a build escolhida fica na config (`pob.buildPath`) e é a que o card no jogo
//! compara; o item colado aqui passa pelo mesmo motor e aparece com o mesmo desenho do card, e a última comparação feita
//! no jogo também aparece aqui ("Abrir na janela do Guia").
//!
//! Quem procura e lê os arquivos é o `gde_platform::pob_paths`, que nunca abre o `Settings.xml` do PoB2 (o login do
//! jogador). A procura roda ao abrir o item e no "Procurar de novo": é rápida (poucas pastas) e pega a build que o
//! jogador acabou de salvar no PoB2.
//!
//! O PoB2 fora das pastas conhecidas (outra instalação, um Wine, o código-fonte) entra pelo campo da pasta, que fica na
//! config (`pob.pobPath`, a mesma chave da PR do `upstream`) e vale no lugar da procura. Só se grava pasta que tem o PoB2;
//! se ela some depois, a tela avisa e volta a procurar sozinha, sem apagar a escolha.
//!
//! [`docs/PLANO_COMPARADOR_POB2.md`]: ../../../../../docs/PLANO_COMPARADOR_POB2.md

use std::path::{Path, PathBuf};

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, text_editor, Column, Row, Space};
use iced::{Background, Border, Element, Length, Padding};

use gde_core::config::{self, GameNames};
use gde_core::pob::{self, BuildError, BuildSummary, RESISTANCES};
use gde_core::{Dictionary, UiLang};
use gde_platform::pob_paths::{self, BuildFile, PickError, Places, PobInstall, PobKind, ReadError};

use crate::comparator::{self, Outcome, Setup};
use crate::motion::Pace;
use crate::overlays::pob_card::{self, PobCommand};
use crate::screens::tools::{card, card_head, tile_style};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quantas builds a lista mostra antes do "mostrar todas".
const SHORT_LIST: usize = 12;

#[derive(Debug, Clone)]
pub enum Message {
    /// Procura o PoB2 e as builds de novo.
    Rescan,
    /// Escolhe entre os PoB2 achados (quando há mais de um).
    PickInstall(usize),
    PickBuild(PathBuf),
    ShowAll(bool),
    /// O texto do campo da pasta.
    Folder(String),
    /// Grava a pasta digitada (vazia: volta a procurar sozinho).
    SaveFolder,
    /// Esquece a pasta escolhida: o Guia volta a procurar sozinho.
    ClearFolder,
    /// Mostra o campo da pasta (escondido enquanto o PoB2 é achado sozinho).
    OtherFolder,
    /// O texto do item colado.
    Test(text_editor::Action),
    /// Compara o item colado.
    Run,
    /// Um clique no resultado (o slot, todas as diferenças).
    Card(PobCommand),
    /// Buscar upgrade para o slot mostrado (abre a subaba Buscar upgrade).
    Upgrade(String),
    /// Abre no navegador a página de onde baixar o PoB2 (só aparece quando ele não foi achado).
    Download,
}

/// O que a subaba não resolve sozinha.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    /// A config mudou (a pasta, a build): grave.
    SaveConfig,
    /// Compare este item no motor.
    Compare(String),
    /// Buscar upgrade para este slot (o nome do PoB2).
    Upgrade(String),
    /// Abra este endereço no navegador.
    Open(String),
}

/// De onde baixar o PoB2 que o Guia acha sozinho neste sistema: no Linux, o Rusty PoB na página do Flathub (o
/// "Path of Building" de lá); no Windows, as Releases do PoB2 oficial no GitHub, que trazem o instalador e o portátil.
fn download_url() -> String {
    if cfg!(windows) {
        "https://github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/releases/latest".to_owned()
    } else {
        format!("https://flathub.org/apps/{}", pob_paths::FLATPAK_ID)
    }
}

/// O resultado mostrado no "Testar um item".
#[derive(Debug, Clone)]
struct Tested {
    result: Result<Outcome, comparator::Problem>,
    /// Veio do jogo (o card): a hora, em milissegundos desde a época.
    from_game: Option<i64>,
    slot: Option<usize>,
    all: bool,
}

/// Por que o resumo não saiu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Problem {
    Read(ReadError),
    Parse(BuildError),
}

#[derive(Debug, Default)]
pub struct State {
    /// Já procurou alguma vez (antes disso a tela não diz "não encontrado").
    scanned: bool,
    installs: Vec<PobInstall>,
    install: usize,
    builds: Vec<BuildFile>,
    chosen: Option<PathBuf>,
    summary: Option<Result<BuildSummary, Problem>>,
    show_all: bool,
    /// As pastas de partida; `None` (o normal) são as desta máquina. Os testes põem as de uma pasta de teste.
    places: Option<Places>,
    /// A pasta escolhida que está na config (vazia: procura sozinho).
    saved: String,
    /// O que está sendo digitado no campo da pasta (`None`: o campo mostra a salva).
    draft: Option<String>,
    /// Por que a pasta digitada não foi gravada.
    draft_error: Option<PickError>,
    /// A pasta gravada deixou de ter o PoB2 (desinstalado, movido): a procura voltou a ser a automática.
    saved_broken: Option<PickError>,
    /// O campo da pasta à vista.
    folder_open: bool,
    /// A build escolhida na config (`pob.buildPath`).
    wanted: String,
    /// O item colado.
    test: text_editor::Content,
    /// Comparando o item colado.
    testing: bool,
    tested: Option<Tested>,
}

impl State {
    /// Procura o PoB2 e recarrega a lista e o resumo, mantendo a build escolhida se ela ainda existir. `saved` é a pasta
    /// da config: com ela, só o PoB2 de lá; vazia ou sem o PoB2, a procura automática.
    pub fn scan_config(&mut self, config: &config::Pob) {
        self.wanted.clone_from(&config.build_path);
        self.scan(&config.pob_path);
    }

    pub fn scan(&mut self, saved: &str) {
        self.saved = saved.trim().to_owned();
        self.saved_broken = None;
        let places = self.places();
        let installs = if self.saved.is_empty() {
            pob_paths::find_installs_at(&places)
        } else {
            match pob_paths::install_at(&self.saved, &places) {
                Ok(install) => vec![install],
                Err(err) => {
                    self.saved_broken = Some(err);
                    pob_paths::find_installs_at(&places)
                }
            }
        };
        self.scan_with(installs);
    }

    fn places(&self) -> Places {
        self.places.clone().or_else(Places::here).unwrap_or_default()
    }

    /// O mesmo, com os PoB2 já achados (os testes passam pastas próprias).
    fn scan_with(&mut self, installs: Vec<PobInstall>) {
        self.scanned = true;
        self.installs = installs;
        if self.install >= self.installs.len() {
            self.install = 0;
        }
        self.load_builds();
    }

    fn load_builds(&mut self) {
        self.builds = self.installs.get(self.install).map(|i| pob_paths::list_builds(&i.builds)).unwrap_or_default();
        let kept = self.chosen.take().filter(|path| self.builds.iter().any(|b| &b.path == path));
        // A escolhida na config vale primeiro; sem ela, a mais recente, que é a que o jogador acabou de salvar no PoB2.
        let wanted = (!self.wanted.is_empty())
            .then(|| self.builds.iter().find(|b| b.path.as_os_str() == self.wanted.as_str()).map(|b| b.path.clone()))
            .flatten();
        self.chosen = kept.or(wanted).or_else(|| self.builds.first().map(|b| b.path.clone()));
        self.load_summary();
    }

    fn load_summary(&mut self) {
        self.summary = self.chosen.as_deref().map(|path| match pob_paths::read_build(path) {
            Ok(xml) => BuildSummary::parse(&xml).map_err(Problem::Parse),
            Err(err) => Err(Problem::Read(err)),
        });
    }

    /// Por onde o card compara: o PoB2 achado e a build escolhida, ou o que falta.
    pub fn setup(&self) -> Setup {
        let Some(install) = self.installs.get(self.install) else { return Setup::NoPob };
        match &self.chosen {
            Some(build) => Setup::Ready { program: install.program.clone(), build: build.clone() },
            None => Setup::NoBuild(self.builds.len()),
        }
    }

    /// Já procurou o PoB2 alguma vez.
    /// Põe um item no "Testar um item" (o "Abrir em Comparar" da busca de upgrades).
    pub fn load_test(&mut self, text: &str) {
        self.test = text_editor::Content::with_text(text);
    }

    pub fn scanned(&self) -> bool {
        self.scanned
    }

    /// A comparação que chegou (do item colado ou do card no jogo, com a hora).
    pub fn show(&mut self, result: Result<Outcome, comparator::Problem>, from_game: Option<i64>) {
        self.testing = false;
        self.tested = Some(Tested { result, from_game, slot: None, all: false });
    }

    pub fn update(&mut self, message: Message, config: &mut config::Pob) -> Action {
        let changed = match message {
            Message::Rescan => {
                self.scan_config(config);
                false
            }
            Message::PickInstall(index) => {
                if index < self.installs.len() && index != self.install {
                    self.install = index;
                    self.chosen = None;
                    self.load_builds();
                }
                false
            }
            Message::PickBuild(path) => {
                if self.builds.iter().any(|b| b.path == path) {
                    let text = path.to_string_lossy().into_owned();
                    self.chosen = Some(path);
                    self.load_summary();
                    self.wanted.clone_from(&text);
                    let changed = config.build_path != text;
                    config.build_path = text;
                    changed
                } else {
                    false
                }
            }
            Message::ShowAll(on) => {
                self.show_all = on;
                false
            }
            Message::Folder(text) => {
                self.draft = Some(text);
                self.draft_error = None;
                false
            }
            Message::SaveFolder => self.save_folder(config),
            Message::ClearFolder => self.forget_folder(config),
            Message::OtherFolder => {
                self.folder_open = !self.folder_open;
                false
            }
            Message::Test(action) => {
                self.test.perform(action);
                false
            }
            Message::Run => {
                let text = self.test.text();
                if text.trim().is_empty() || self.testing {
                    return Action::None;
                }
                self.testing = true;
                return Action::Compare(text);
            }
            Message::Card(command) => {
                if let Some(tested) = &mut self.tested {
                    match command {
                        PobCommand::Slot(index) => tested.slot = Some(index),
                        PobCommand::More => tested.all = !tested.all,
                        PobCommand::OpenWindow => {}
                    }
                }
                false
            }
            Message::Upgrade(slot) => return Action::Upgrade(slot),
            Message::Download => return Action::Open(download_url()),
        };
        if changed { Action::SaveConfig } else { Action::None }
    }

    /// Grava a pasta digitada, se ela tiver o PoB2.
    fn save_folder(&mut self, config: &mut config::Pob) -> bool {
        let Some(draft) = self.draft.clone() else { return false };
        let typed = draft.trim();
        if typed.is_empty() {
            return self.forget_folder(config);
        }
        match pob_paths::install_at(typed, &self.places()) {
            Ok(install) => {
                // Grava a pasta do programa já limpa (sem aspas nem `file://`, o `~` aberto); a que não vira texto fica
                // como foi digitada.
                let folder = install.program.to_str().map_or_else(|| typed.to_owned(), str::to_owned);
                let changed = config.pob_path != folder;
                config.pob_path.clone_from(&folder);
                self.saved = folder;
                self.draft = None;
                self.draft_error = None;
                self.saved_broken = None;
                self.install = 0;
                self.scan_with(vec![install]);
                changed
            }
            Err(err) => {
                self.draft_error = Some(err);
                false
            }
        }
    }

    fn forget_folder(&mut self, config: &mut config::Pob) -> bool {
        self.draft = None;
        self.draft_error = None;
        let changed = !config.pob_path.is_empty();
        config.pob_path.clear();
        self.install = 0;
        self.scan("");
        changed
    }

    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, game: GameNames, key: &str) -> Element<'a, Message> {
        let lang = dict.lang();
        let mut page = Column::new().spacing(theme.px(16.0)).push(self.install_card(theme, dict));
        if let Some(install) = self.installs.get(self.install) {
            page = page.push(self.builds_card(theme, dict, lang, install));
            if self.chosen.is_some() {
                page = page.push(self.summary_card(theme, dict, lang));
                page = page.push(self.test_card(theme, dict, pace, game, key));
            }
        }
        page.into()
    }

    /// O "Testar um item": o campo, o Comparar e o resultado com o desenho do card.
    fn test_card<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, game: GameNames, key: &str) -> Element<'a, Message> {
        let lang = dict.lang();
        let last = self.tested.as_ref().and_then(|tested| tested.from_game).map(|ms| {
            let moment = gde_platform::local_time::local(ms);
            let time = format!("{:02}:{:02}", moment.hour, moment.minute);
            let key = if key.is_empty() { "—".to_owned() } else { key.to_owned() };
            small(theme, dict.tp("pob.test.last", &[("time", &time), ("key", &key)]))
        });
        let mut body = Column::new().spacing(theme.px(10.0)).push(card_head(theme, Icon::Gem, dict.t("pob.test.title"), last));
        body = body.push(
            container(
                text_editor(&self.test)
                    .placeholder(dict.t("pob.test.ph"))
                    .on_action(Message::Test)
                    .font(tk::code_font())
                    .size(theme.fs(Fs::Sm))
                    .height(Length::Fixed(theme.px(120.0)))
                    .padding(Padding::from([theme.px(9.0), theme.px(14.0)])),
            )
            .width(Length::Fill),
        );
        let run = (!self.testing && !self.test.text().trim().is_empty()).then_some(Message::Run);
        body = body.push(widgets::small_btn_maybe(theme, dict.t("pob.test.run"), run, true));
        if self.testing {
            body = body.push(small(theme, dict.t("pob.card.loading")));
        }
        if let Some(tested) = &self.tested {
            let block: Element<'a, Message> = match &tested.result {
                Ok(outcome) if !outcome.verdict.slots.is_empty() => {
                    let shown = tested.slot.or(outcome.verdict.best).unwrap_or(0);
                    let view = comparator::verdict_view(outcome, shown, tested.all, true, dict, game, lang);
                    let slot = outcome.verdict.slots.get(shown).map(|s| s.slot.clone()).unwrap_or_default();
                    let mut col = Column::new().spacing(theme.px(10.0));
                    let mut name = Column::new().spacing(theme.px(1.0));
                    if !outcome.comparison.item.name.is_empty() {
                        name = name.push(
                            text(outcome.comparison.item.name.clone()).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
                        );
                    }
                    if !outcome.comparison.item.base.is_empty() && outcome.comparison.item.base != outcome.comparison.item.name {
                        name = name.push(small(theme, outcome.comparison.item.base.clone()));
                    }
                    col = col.push(name);
                    col = col.push(pob_card::verdict_view(theme, &view, Message::Card));
                    col = col.push(widgets::small_btn(
                        theme,
                        dict.tp("pob.test.upgrade", &[("slot", &pob::slot_name(&slot, game))]),
                        Message::Upgrade(slot),
                        false,
                    ));
                    col.into()
                }
                Ok(_) => small(theme, dict.t("pob.card.noSlot")),
                Err(problem) => pob_card::state_view(theme, pace, 0, &comparator::problem_view(problem, dict, false), Message::Card),
            };
            body = body.push(block);
        }
        card(theme, body)
    }

    /// O PoB2 achado (ou o aviso de que não achou) e o "Procurar de novo".
    fn install_card<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let rescan = widgets::small_btn(theme, dict.t("pob.install.rescan"), Message::Rescan, false);
        let mut body = Column::new()
            .spacing(theme.px(10.0))
            .push(card_head(theme, Icon::Search, dict.t("pob.install.title"), Some(rescan)));
        if self.installs.is_empty() && self.scanned {
            body = body.push(text(dict.t("pob.install.none")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::WARN));
            let hint = if cfg!(windows) { "pob.install.hint.windows" } else { "pob.install.hint" };
            body = body.push(small(theme, dict.t(hint)));
            let download = if cfg!(windows) { "pob.install.download.windows" } else { "pob.install.download" };
            body = body.push(widgets::small_btn(theme, format!("{} ↗", dict.t(download)), Message::Download, true));
        }
        for (index, install) in self.installs.iter().enumerate() {
            let version = match &install.version {
                Some(version) => dict.tp("pob.install.version", &[("version", version)]),
                None => dict.t("pob.install.noVersion"),
            };
            let tested = install.version.as_deref() == Some(comparator::TESTED);
            let badge = if tested {
                widgets::state_pill(theme, dict.t("pob.install.tested"), Fs::Xs, tk::OK)
            } else {
                widgets::state_pill(theme, dict.t("pob.install.untested"), Fs::Xs, tk::WARN)
            };
            let line = column![
                row![
                    text(dict.t(kind_key(install.kind))).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
                    text(version).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
                    badge,
                ]
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center),
                small(theme, dict.tp("pob.install.builds", &[("path", &home_short(&install.builds))])),
            ]
            .spacing(theme.px(2.0));
            body = body.push(if self.installs.len() > 1 {
                choice(theme, line.into(), index == self.install, Message::PickInstall(index))
            } else {
                container(line).padding(Padding::from([theme.px(6.0), theme.px(10.0)])).width(Length::Fill).style(tile_style).into()
            });
        }
        // O campo da pasta só aparece quando é preciso: o PoB2 não foi achado, há uma pasta escolhida, ou o jogador
        // pediu ("Usar outra pasta…").
        let folder = self.folder_open || self.installs.is_empty() || !self.saved.is_empty() || self.draft_error.is_some();
        if folder {
            card(theme, body.push(Space::new().height(theme.px(2.0))).push(self.folder_block(theme, dict)))
        } else {
            card(theme, body.push(widgets::link(theme, dict.t("pob.folder.other"), Message::OtherFolder)))
        }
    }

    /// A pasta escolhida à mão: o campo, o Salvar, o "procurar sozinho" e o porquê de não ter gravado.
    fn folder_block<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let value = self.draft.as_deref().unwrap_or(&self.saved);
        let changed = self.draft.as_ref().is_some_and(|draft| draft.trim() != self.saved);
        let mut line = Row::new()
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center)
            .push(
                widgets::field(theme, &dict.t("pob.folder.ph"), value, Message::Folder)
                    .on_submit(Message::SaveFolder)
                    .width(Length::Fill),
            )
            .push(widgets::small_btn_maybe(theme, dict.t("tools.save"), changed.then_some(Message::SaveFolder), true));
        if !self.saved.is_empty() {
            line = line.push(widgets::small_btn(theme, dict.t("pob.folder.auto"), Message::ClearFolder, false));
        }
        let note: Element<'a, Message> = match (self.draft_error, self.saved_broken) {
            (Some(err), _) => text(dict.t(pick_key(err))).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::DANGER).into(),
            (None, Some(_)) => text(dict.tp("pob.folder.broken", &[("path", &home_short(Path::new(&self.saved)))]))
                .font(tk::body_font())
                .size(theme.fs(Fs::Sm))
                .color(tk::WARN)
                .into(),
            (None, None) => small(theme, dict.t("pob.folder.hint")),
        };
        column![text(dict.t("pob.folder.title")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT), line, note]
            .spacing(theme.px(6.0))
            .into()
    }

    /// As builds salvas, da mais recente para a mais antiga.
    fn builds_card<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, install: &PobInstall) -> Element<'a, Message> {
        let count = (!self.builds.is_empty()).then(|| small(theme, counted(dict, "pob.build.saved", self.builds.len())));
        let mut body =
            Column::new().spacing(theme.px(8.0)).push(card_head(theme, Icon::Folder, dict.t("pob.build.title"), count));
        if self.builds.is_empty() {
            body = body.push(small(theme, dict.tp("pob.builds.none", &[("path", &home_short(&install.builds))])));
            return card(theme, body);
        }
        let shown = if self.show_all { self.builds.len() } else { self.builds.len().min(SHORT_LIST) };
        for build in &self.builds[..shown] {
            let mut line = Row::new()
                .spacing(theme.px(10.0))
                .align_y(iced::Alignment::Center)
                .push(
                    text(gde_platform::local_time::local(build.modified_ms()).short(lang))
                        .font(tk::body_font())
                        .size(theme.fs(Fs::Sm))
                        .color(tk::MUTED)
                        .width(Length::Fixed(theme.px(48.0))),
                )
                .push(
                    container(text(widgets::ellipsis(&build.name, 60)).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT))
                        .width(Length::Fill),
                );
            if !build.folder.is_empty() {
                line = line.push(widgets::chip(theme, widgets::ellipsis(&build.folder, 24)));
            }
            let chosen = self.chosen.as_ref() == Some(&build.path);
            if chosen {
                line = line.push(widgets::state_pill(theme, dict.t("pob.build.using"), Fs::Xs, tk::COPPER_2));
            }
            body = body.push(choice(theme, line.into(), chosen, Message::PickBuild(build.path.clone())));
        }
        if self.builds.len() > SHORT_LIST {
            let (label, on) = if self.show_all {
                (dict.t("pob.builds.fewer"), false)
            } else {
                (dict.tp("pob.builds.all", &[("n", &self.builds.len().to_string())]), true)
            };
            body = body.push(widgets::link(theme, label, Message::ShowAll(on)));
        }
        card(theme, body.push(small(theme, dict.t("pob.build.note"))))
    }

    /// O resumo da build escolhida: os números que o PoB2 gravou ao salvar.
    fn summary_card<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang) -> Element<'a, Message> {
        let name = self
            .chosen
            .as_ref()
            .and_then(|path| self.builds.iter().find(|b| &b.path == path))
            .map(|b| b.name.clone())
            .unwrap_or_default();
        let mut body = Column::new().spacing(theme.px(12.0)).push(card_head(theme, Icon::Shield, dict.t("pob.summary.title"), None));
        let build = match &self.summary {
            Some(Ok(build)) => build,
            Some(Err(problem)) => {
                body = body.push(text(dict.t(problem_key(*problem))).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::DANGER));
                return card(theme, body);
            }
            None => return card(theme, body),
        };
        let mut who = vec![build.class.clone()];
        if !build.ascendancy.is_empty() {
            who.push(build.ascendancy.clone());
        }
        if build.level > 0 {
            who.push(dict.tp("pob.summary.level", &[("level", &build.level.to_string())]));
        }
        body = body.push(
            column![
                text(widgets::ellipsis(&name, 60)).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
                text(who.join(" · ")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT_2),
            ]
            .spacing(theme.px(2.0)),
        );

        let number = |value: Option<f64>| value.map_or_else(|| "—".to_owned(), |v| pob::whole(v, lang));
        let mut main = Row::new().spacing(theme.px(10.0));
        for (stat, key) in [
            ("Life", "pob.stat.life"),
            ("EnergyShield", "pob.stat.es"),
            ("Mana", "pob.stat.mana"),
            ("Spirit", "pob.stat.spirit"),
            ("TotalEHP", "pob.stat.ehp"),
        ] {
            main = main.push(stat_box(theme, dict.t(key), number(build.player(stat)), tk::TITLE));
        }
        for dps in build.dps() {
            let key = if dps.minion { "pob.stat.minionDps" } else { "pob.stat.dps" };
            main = main.push(stat_box(theme, dict.t(key), pob::whole(dps.value, lang), tk::COPPER_2));
        }
        body = body.push(main.wrap().vertical_spacing(theme.px(10.0)));

        let mut res = Row::new()
            .spacing(theme.px(10.0))
            .align_y(iced::Alignment::Center)
            .push(text(dict.t("pob.res.title")).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED));
        for (stat, key) in RESISTANCES.iter().zip(["pob.res.fire", "pob.res.cold", "pob.res.lightning", "pob.res.chaos"]) {
            let value = build.player(stat).map_or_else(|| "—".to_owned(), |v| format!("{}%", pob::whole(v, lang)));
            res = res.push(
                row![
                    text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
                    text(value).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
                ]
                .spacing(theme.px(6.0))
                .align_y(iced::Alignment::Center),
            );
        }
        body = body.push(res.wrap().vertical_spacing(theme.px(6.0)));
        card(theme, body)
    }
}

/// O texto no singular ou no plural (`chave.1` e `chave.n`).
fn counted(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.1"))
    } else {
        dict.tp(&format!("{key}.n"), &[("n", &n.to_string())])
    }
}

/// Uma linha escolhível (o PoB2 achado, a build): a escolhida leva o degradê de "você está aqui", como o menu.
fn choice<'a>(theme: Theme, content: Element<'a, Message>, chosen: bool, message: Message) -> Element<'a, Message> {
    button(content)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(if chosen { tk::here() } else { Background::Color(widgets::veil(touch, 0.03)) }),
                text_color: tk::TEXT,
                border: Border {
                    color: if chosen { tk::COPPER_DIM } else { tk::LINE },
                    width: 1.0,
                    radius: Radius::new(tk::RADIUS_SM),
                },
                ..Default::default()
            }
        })
        .into()
}

/// Um número do resumo: o rótulo pequeno em cima, o valor grande embaixo.
fn stat_box<'a>(theme: Theme, label: String, value: String, color: iced::Color) -> Element<'a, Message> {
    container(
        column![
            text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
            text(value).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(color),
        ]
        .spacing(theme.px(2.0)),
    )
    .padding(Padding::from([theme.px(8.0), theme.px(12.0)]))
    .width(Length::Fixed(theme.px(150.0)))
    .style(tile_style)
    .into()
}

/// Texto pequeno e apagado (dicas, caminhos, notas).
fn small<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED).into()
}

fn kind_key(kind: PobKind) -> &'static str {
    match kind {
        PobKind::Flatpak => "pob.kind.flatpak",
        PobKind::Rusty => "pob.kind.rusty",
        PobKind::Official => "pob.kind.official",
        PobKind::Chosen => "pob.kind.chosen",
    }
}

fn pick_key(err: PickError) -> &'static str {
    match err {
        PickError::Relative => "pob.folder.relative",
        PickError::NotFound => "pob.folder.notFound",
        PickError::NotPob => "pob.folder.notPob",
    }
}

fn problem_key(problem: Problem) -> &'static str {
    match problem {
        Problem::Read(ReadError::TooBig) | Problem::Parse(BuildError::TooBig) => "pob.summary.tooBig",
        Problem::Read(ReadError::Unreadable) => "pob.summary.unreadable",
        Problem::Parse(BuildError::NotXml | BuildError::NotPob) => "pob.summary.notPob",
    }
}

/// O caminho com a pasta pessoal trocada por `~`, para caber na linha, com a barra do sistema (`~\OneDrive\...` no
/// Windows, `~/.local/...` no Linux).
fn home_short(path: &Path) -> String {
    match dirs_home().and_then(|home| path.strip_prefix(home).ok().map(Path::to_path_buf)) {
        Some(rest) => format!("~{}{}", std::path::MAIN_SEPARATOR, rest.display()),
        None => path.display().to_string(),
    }
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|h| !h.is_empty()).map(PathBuf::from)
}

#[cfg(test)]
mod testes {
    use super::*;

    use std::fs;
    use std::time::{Duration, SystemTime};

    use gde_platform::pob_paths::Candidate;

    use crate::screens::tools::testes::Mesa;

    const LACAIOS: &str = r#"<PathOfBuilding2><Build level="96" className="Witch" ascendClassName="Infernalist">
        <PlayerStat stat="Life" value="1854"/><PlayerStat stat="CombinedDPS" value="0"/>
        <MinionStat stat="CombinedDPS" value="19326.6"/></Build></PathOfBuilding2>"#;

    fn escrever(path: &Path, texto: &str, idade: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, texto).unwrap();
        let quando = SystemTime::now() - Duration::from_secs(idade);
        fs::File::options().write(true).open(path).unwrap().set_modified(quando).unwrap();
    }

    /// Um PoB2 de mentira numa pasta de teste, com duas builds e um `Settings.xml` que a tela não pode ler.
    fn pob_falso(nome: &str) -> (Mesa, Candidate) {
        let dir = std::env::temp_dir().join(format!("gde-tela-pob-{nome}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let program = dir.join("RustyPathOfBuilding2");
        let builds = program.join("userdata/Path of Building (PoE2)/Builds");
        escrever(&program.join("Launch.lua"), "-- PoB2", 0);
        escrever(&program.join("manifest.xml"), "<PoBVersion><Version number=\"0.23.1\"/>", 0);
        escrever(&program.join("userdata/Path of Building (PoE2)/Settings.xml"), "<Accounts lastToken=\"segredo\"/>", 0);
        escrever(&builds.join("antiga.xml"), "<PathOfBuilding2><Build className=\"Monk\" level=\"10\"/></PathOfBuilding2>", 600);
        escrever(&builds.join("minions/infernalista.xml"), LACAIOS, 60);
        (Mesa(dir), Candidate { kind: PobKind::Flatpak, program, builds })
    }

    #[test]
    fn acha_o_pob2_e_abre_na_build_mais_recente() {
        let (_mesa, onde) = pob_falso("abre");
        let mut state = State::default();
        state.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        assert_eq!(state.installs.len(), 1);
        assert_eq!(state.installs[0].version.as_deref(), Some("0.23.1"));
        let nomes: Vec<&str> = state.builds.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(nomes, vec!["infernalista", "antiga"], "o Settings.xml não entra na lista");
        assert_eq!(state.chosen.as_deref(), Some(onde.builds.join("minions/infernalista.xml").as_path()));
        let Some(Ok(build)) = &state.summary else { panic!("o resumo: {:?}", state.summary) };
        assert_eq!((build.ascendancy.as_str(), build.level), ("Infernalist", 96));
        assert!(build.dps()[0].minion);
    }

    #[test]
    fn escolher_outra_build_e_procurar_de_novo_mantem_a_escolha() {
        let (_mesa, onde) = pob_falso("escolhe");
        let mut state = State::default();
        let achados = pob_paths::find_installs_in(std::slice::from_ref(&onde));
        state.scan_with(achados.clone());
        let antiga = onde.builds.join("antiga.xml");
        state.update(Message::PickBuild(antiga.clone()), &mut config::Pob::default());
        let Some(Ok(build)) = &state.summary else { panic!() };
        assert_eq!(build.class, "Monk");
        // Uma build nova salva no PoB2 depois: a escolha continua a do jogador.
        escrever(&onde.builds.join("nova.xml"), LACAIOS, 0);
        state.scan_with(achados.clone());
        assert_eq!(state.builds.len(), 3);
        assert_eq!(state.chosen.as_ref(), Some(&antiga));
        // A escolhida some do disco: volta para a mais recente.
        fs::remove_file(&antiga).unwrap();
        state.scan_with(achados);
        assert_eq!(state.chosen.as_deref(), Some(onde.builds.join("nova.xml").as_path()));
        // Caminho que não está na lista é ignorado.
        state.update(Message::PickBuild(onde.program.join("userdata/Path of Building (PoE2)/Settings.xml")), &mut config::Pob::default());
        assert_eq!(state.chosen.as_deref(), Some(onde.builds.join("nova.xml").as_path()));
    }

    #[test]
    fn build_estragada_vira_aviso_e_nao_derruba() {
        let (_mesa, onde) = pob_falso("estragada");
        escrever(&onde.builds.join("quebrada.xml"), "<PathOfBuilding2><Build", 0);
        let mut state = State::default();
        state.scan_with(pob_paths::find_installs_in(&[onde]));
        assert_eq!(state.summary, Some(Err(Problem::Parse(BuildError::NotXml))));
        assert_eq!(problem_key(Problem::Parse(BuildError::NotXml)), "pob.summary.notPob");
    }

    #[test]
    fn sem_pob2_e_sem_builds() {
        let mut state = State::default();
        state.scan_with(Vec::new());
        assert!(state.scanned && state.builds.is_empty() && state.chosen.is_none() && state.summary.is_none());
        state.update(Message::PickInstall(3), &mut config::Pob::default());
        assert_eq!(state.install, 0, "índice que não existe é ignorado");
        // PoB2 instalado, nenhuma build salva ainda.
        let (_mesa, onde) = pob_falso("vazio");
        fs::remove_dir_all(&onde.builds).unwrap();
        state.scan_with(pob_paths::find_installs_in(&[onde]));
        assert_eq!(state.installs.len(), 1);
        assert!(state.builds.is_empty() && state.summary.is_none());
    }

    /// O botão de baixar pede a página certa do sistema, e ela passa no filtro do `open_url` (só `https`, só ASCII).
    #[test]
    fn baixar_o_pob2_abre_a_pagina_do_sistema() {
        let mut state = State::default();
        state.scan_with(Vec::new());
        let Action::Open(url) = state.update(Message::Download, &mut config::Pob::default()) else { panic!("abre a página") };
        let esperado = if cfg!(windows) { "github.com/PathOfBuildingCommunity/PathOfBuilding-PoE2/" } else { "flathub.org/apps/" };
        assert!(url.starts_with("https://") && url.contains(esperado), "{url}");
        assert!(url.chars().all(|c| c.is_ascii_graphic()), "{url}");
    }

    /// Um estado que procura nas pastas de teste, com a pasta pessoal em `casa`.
    fn com_casa(casa: &Path) -> State {
        State {
            places: Some(Places { home: casa.to_path_buf(), data: casa.join("data"), documents: casa.join("Docs"), windows: false }),
            ..State::default()
        }
    }

    #[test]
    fn a_pasta_escolhida_vai_para_a_config_e_vale_no_lugar_da_procura() {
        let (mesa, onde) = pob_falso("pasta");
        let mut config = config::Pob::default();
        let mut state = com_casa(&mesa.0);
        state.scan(&config.pob_path);
        assert!(state.installs.is_empty(), "nada nas pastas conhecidas da casa de teste");

        // Caminho pela metade: não grava, diz por quê, e o campo continua com o que foi digitado.
        assert_eq!(state.update(Message::Folder("RustyPathOfBuilding2".into()), &mut config), Action::None);
        assert_eq!(state.update(Message::SaveFolder, &mut config), Action::None);
        assert_eq!((state.draft_error, config.pob_path.as_str()), (Some(PickError::Relative), ""));
        assert_eq!(state.draft.as_deref(), Some("RustyPathOfBuilding2"));
        // Digitar de novo apaga o aviso.
        state.update(Message::Folder(format!("\"{}\"", onde.program.display())), &mut config);
        assert_eq!(state.draft_error, None);

        // A pasta certa (com aspas, como sai do "copiar caminho"): grava limpa, e a lista é a de lá.
        assert_eq!(state.update(Message::SaveFolder, &mut config), Action::SaveConfig, "a config mudou: grave");
        assert_eq!(config.pob_path, onde.program.to_str().unwrap());
        assert_eq!((state.draft.as_deref(), state.saved.as_str()), (None, config.pob_path.as_str()));
        assert_eq!(state.installs.len(), 1);
        assert_eq!(state.installs[0].kind, PobKind::Chosen);
        assert_eq!(state.builds.len(), 2);
        assert!(matches!(state.summary, Some(Ok(_))));
        // Salvar a mesma pasta de novo não pede gravação.
        state.update(Message::Folder(config.pob_path.clone()), &mut config);
        assert_eq!(state.update(Message::SaveFolder, &mut config), Action::None);

        // "Procurar sozinho": esquece a pasta e volta à procura automática.
        assert_eq!(state.update(Message::ClearFolder, &mut config), Action::SaveConfig);
        assert_eq!((config.pob_path.as_str(), state.saved.as_str()), ("", ""));
        assert!(state.installs.is_empty() && state.builds.is_empty());
        assert_eq!(state.update(Message::ClearFolder, &mut config), Action::None, "já estava no automático");
        // Campo apagado e salvo é o mesmo que procurar sozinho.
        config.pob_path = onde.program.display().to_string();
        state.update(Message::Folder("   ".into()), &mut config);
        assert_eq!(state.update(Message::SaveFolder, &mut config), Action::SaveConfig);
        assert_eq!(config.pob_path, "");
    }

    #[test]
    fn a_pasta_gravada_que_sumiu_volta_a_procurar_sozinho() {
        let (mesa, _onde) = pob_falso("sumiu");
        // Um Flatpak de mentira na casa de teste, para a procura automática ter o que achar.
        let flatpak = mesa.0.join(".var/app").join(pob_paths::FLATPAK_ID).join("data/RustyPathOfBuilding2");
        escrever(&flatpak.join("Launch.lua"), "-- PoB2", 0);
        escrever(&flatpak.join("userdata/Path of Building (PoE2)/Builds/b.xml"), LACAIOS, 0);
        let mut config = config::Pob { pob_path: mesa.0.join("desinstalado").display().to_string(), ..Default::default() };
        let mut state = com_casa(&mesa.0);
        state.scan(&config.pob_path);
        assert_eq!(state.saved_broken, Some(PickError::NotFound));
        assert_eq!(state.installs.iter().map(|i| i.kind).collect::<Vec<_>>(), vec![PobKind::Flatpak]);
        assert_eq!(state.builds.len(), 1);
        assert_eq!(config.pob_path, mesa.0.join("desinstalado").display().to_string(), "a escolha não é apagada sozinha");
        // O "Procurar de novo" confere de novo: a pasta voltou, vale ela.
        let (_outra, onde) = pob_falso("voltou");
        config.pob_path = onde.program.display().to_string();
        state.update(Message::Rescan, &mut config);
        assert_eq!(state.saved_broken, None);
        assert_eq!(state.installs[0].kind, PobKind::Chosen);
    }

    /// Todos os estados desenham, nos dois idiomas, e todo texto usado existe nos dois.
    #[test]
    fn desenha_todos_os_estados_nos_dois_idiomas() {
        let (_mesa, onde) = pob_falso("desenho");
        let estragada = {
            let mut s = State::default();
            escrever(&onde.builds.join("z.xml"), "x", 0);
            s.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
            s
        };
        let mut cheia = State::default();
        cheia.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        cheia.update(Message::PickBuild(onde.builds.join("minions/infernalista.xml")), &mut config::Pob::default());
        let mut nada = State::default();
        nada.scan_with(Vec::new());
        let mut com_erro = com_casa(&onde.program);
        com_erro.scan(&onde.program.join("sumiu").display().to_string());
        com_erro.update(Message::Folder("relativo".into()), &mut config::Pob::default());
        com_erro.update(Message::SaveFolder, &mut config::Pob::default());
        let mut sumiu = com_casa(&onde.program);
        sumiu.scan(&onde.program.join("sumiu").display().to_string());
        let mut escolhida = com_casa(&onde.program);
        escolhida.scan(&onde.program.display().to_string());
        assert!(com_erro.draft_error.is_some() && sumiu.saved_broken.is_some() && escolhida.installs[0].kind == PobKind::Chosen);
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for state in [&State::default(), &nada, &estragada, &cheia, &com_erro, &sumiu, &escolhida] {
                let _ = state.view(Theme::default(), dict, Pace::STILL, GameNames::En, "F7");
            }
        }
        let chaves = [
            "nav.pob", "pob.title", "pob.intro", "pob.install.tested", "pob.install.untested", "pob.folder.other",
            "pob.build.title", "pob.build.saved.1", "pob.build.saved.n", "pob.build.using", "pob.build.note",
            "pob.test.title", "pob.test.last", "pob.test.ph", "pob.test.run", "pob.test.upgrade", "pob.install.title", "pob.install.rescan",
            "pob.install.none", "pob.install.hint", "pob.install.hint.windows", "pob.install.download",
            "pob.install.download.windows", "pob.install.version",
            "pob.install.noVersion", "pob.install.builds", "pob.kind.flatpak", "pob.kind.rusty", "pob.kind.official",
            "pob.builds.title", "pob.builds.none", "pob.builds.all", "pob.builds.fewer", "pob.summary.title",
            "pob.summary.level", "pob.summary.unreadable", "pob.summary.notPob", "pob.summary.tooBig",
            "pob.stat.life", "pob.stat.es", "pob.stat.mana", "pob.stat.spirit", "pob.stat.ehp", "pob.stat.dps",
            "pob.stat.minionDps", "pob.res.title", "pob.res.fire", "pob.res.cold", "pob.res.lightning", "pob.res.chaos",
            "pob.kind.chosen", "pob.folder.title", "pob.folder.ph",
            "pob.folder.auto", "pob.folder.hint", "pob.folder.relative", "pob.folder.notFound", "pob.folder.notPob",
            "pob.folder.broken", "tools.save",
        ];
        for lang in UiLang::ALL {
            for chave in chaves {
                assert!(Dictionary::new(lang).has(chave), "{lang:?}: {chave}");
            }
        }
    }

    #[test]
    fn os_numeros_e_os_termos_do_jogo_seguem_os_idiomas() {
        let pt = Dictionary::new(UiLang::PtBr).with_game(GameNames::Pt);
        let en = Dictionary::new(UiLang::PtBr).with_game(GameNames::En);
        assert_eq!(pt.t("pob.stat.es"), "Escudo de energia");
        assert_eq!(en.t("pob.stat.es"), "Energy shield");
        assert_eq!(pt.t("pob.res.lightning"), "Elétrico");
        assert_eq!(pt.t("pob.stat.minionDps"), "DPS dos lacaios");
        assert_eq!(en.t("pob.stat.minionDps"), "DPS dos minions");
        assert_eq!(home_short(Path::new("/outro/lugar")), "/outro/lugar");
        if let Some(casa) = dirs_home() {
            // Uma barra só, a do sistema: nada de `~/OneDrive\Documentos` no Windows.
            let curto = home_short(&casa.join("pasta").join("Builds"));
            assert_eq!(curto, format!("~{0}pasta{0}Builds", std::path::MAIN_SEPARATOR));
        }
    }
}
