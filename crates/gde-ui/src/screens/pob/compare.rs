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
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::{self, GameNames};
use gde_core::data::GameData;
use gde_core::pob::{self, BuildError, BuildSummary, RESISTANCES};
use gde_core::pob::upgrade::menu_slot;
use gde_core::{Dictionary, UiLang};
use gde_platform::pob_paths::{self, BuildFile, PickError, Places, PobInstall, PobKind, ReadError};

use super::look;
use crate::comparator::{self, Outcome, Setup};
use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::pob_card::{self, PobCommand, SlotLine, VerdictView};
use crate::overlays::price;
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
    /// "Usar outra pasta…": a pasta do PoB2 se escolhe nas Configurações › PoB2 (desde 09/12/2026).
    Settings,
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
    /// Abre ou fecha a lista de builds ("Trocar build").
    Picker,
    /// O filtro da lista de builds.
    Filter(String),
    /// O botão Colar: pede a área de transferência.
    Paste,
    /// O que a área de transferência tinha.
    Pasted(Option<String>),
    /// Esvazia o campo do item.
    Clear,
    /// Mostra de novo um item do histórico ("Últimos comparados").
    Recall(usize),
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
    /// Leia a área de transferência e devolva como [`Message::Pasted`] (uma leitura, pelo clique na janela do Guia).
    Paste,
    /// Abra as Configurações › PoB2, onde se escolhe a pasta.
    Settings,
}

/// O que as Configurações (seção PoB2) mostram da pasta: o PoB2 em uso, a pasta gravada e o campo.
#[derive(Debug, Clone, Copy)]
pub struct FolderView<'a> {
    /// Já procurou alguma vez (antes disso a seção não diz "não achado").
    pub scanned: bool,
    /// O PoB2 em uso.
    pub install: Option<&'a PobInstall>,
    /// A pasta gravada (vazia: procura sozinho).
    pub saved: &'a str,
    /// O que está no campo, se o jogador mexeu nele.
    pub draft: Option<&'a str>,
    /// Por que a pasta digitada não foi gravada.
    pub error: Option<PickError>,
    /// A pasta gravada deixou de ter o PoB2.
    pub broken: bool,
}

/// Quantos itens o "Últimos comparados" guarda (só na memória: somem quando o Guia fecha).
const HISTORY: usize = 5;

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
    /// Quando chegou, em milissegundos desde a época.
    at: i64,
    /// O número da comparação, que liga o resultado à linha dele no histórico.
    serial: u64,
}

/// Um item do "Últimos comparados".
#[derive(Debug, Clone)]
struct Recent {
    outcome: Outcome,
    from_game: bool,
    at: i64,
    serial: u64,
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
    /// A build escolhida na config (`pob.buildPath`).
    wanted: String,
    /// O item colado.
    test: text_editor::Content,
    /// Comparando o item colado.
    testing: bool,
    tested: Option<Tested>,
    /// Os últimos itens comparados, o mais novo primeiro.
    history: Vec<Recent>,
    /// O número da última comparação que chegou.
    serial: u64,
    /// A lista de builds aberta ("Trocar build").
    picker: bool,
    /// O filtro da lista de builds.
    filter: String,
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

    /// A pasta e o PoB2 em uso, para as Configurações › PoB2.
    pub fn folder_view(&self) -> FolderView<'_> {
        FolderView {
            scanned: self.scanned,
            install: self.installs.get(self.install),
            saved: &self.saved,
            draft: self.draft.as_deref(),
            error: self.draft_error,
            broken: self.saved_broken.is_some(),
        }
    }

    /// A comparação que chegou (do item colado ou do card no jogo, com a hora). A que tem veredito entra no
    /// "Últimos comparados"; o mesmo item de novo sobe para o topo, sem repetir.
    pub fn show(&mut self, result: Result<Outcome, comparator::Problem>, from_game: Option<i64>) {
        self.testing = false;
        self.serial += 1;
        let at = from_game.unwrap_or_else(crate::progress::now_ms);
        if let Ok(outcome) = &result {
            if !outcome.verdict.slots.is_empty() {
                let item = &outcome.comparison.item;
                self.history.retain(|recent| {
                    let old = &recent.outcome.comparison.item;
                    (old.name.as_str(), old.base.as_str()) != (item.name.as_str(), item.base.as_str())
                });
                self.history.insert(
                    0,
                    Recent { outcome: outcome.clone(), from_game: from_game.is_some(), at, serial: self.serial },
                );
                self.history.truncate(HISTORY);
            }
        }
        self.tested = Some(Tested { result, from_game, slot: None, all: false, at, serial: self.serial });
    }

    /// O resumo da build escolhida, quando ela foi lida.
    pub fn summary(&self) -> Option<&BuildSummary> {
        self.summary.as_ref().and_then(|summary| summary.as_ref().ok())
    }

    /// O nome da build escolhida (o do arquivo, sem o `.xml`).
    pub fn build_name(&self) -> Option<String> {
        let chosen = self.chosen.as_ref()?;
        self.builds.iter().find(|build| &build.path == chosen).map(|build| build.name.clone())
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
                    self.picker = false;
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
            Message::Settings => return Action::Settings,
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
            Message::Picker => {
                self.picker = !self.picker;
                self.filter.clear();
                false
            }
            Message::Filter(text) => {
                self.filter = text;
                false
            }
            Message::Paste => return Action::Paste,
            Message::Pasted(text) => {
                if let Some(text) = text.filter(|text| !text.trim().is_empty()) {
                    self.test = text_editor::Content::with_text(&text);
                }
                false
            }
            Message::Clear => {
                self.test = text_editor::Content::new();
                false
            }
            Message::Recall(index) => {
                if let Some(recent) = self.history.get(index) {
                    self.tested = Some(Tested {
                        result: Ok(recent.outcome.clone()),
                        from_game: recent.from_game.then_some(recent.at),
                        slot: None,
                        all: false,
                        at: recent.at,
                        serial: recent.serial,
                    });
                }
                false
            }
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

    /// As duas subabas têm por onde andar: o PoB2 achado e uma build escolhida. Sem isso, a aba mostra o "Antes de
    /// começar" ([`State::welcome`]).
    pub fn ready(&self) -> bool {
        self.installs.get(self.install).is_some() && self.chosen.is_some()
    }

    // ───────────────────────── a faixa da build ─────────────────────────

    /// A faixa do topo, a mesma nas duas subabas: a build em uso e os números que o PoB2 gravou nela, as resistências,
    /// o estado do PoB2 e o "Trocar build", que abre a lista ali mesmo.
    pub fn strip<'a>(&'a self, theme: Theme, dict: Dictionary, closes_in: Option<u64>) -> Element<'a, Message> {
        let lang = dict.lang();
        let name = self.build_name().unwrap_or_default();
        let mut who = Column::new()
            .spacing(theme.px(2.0))
            .push(look::caption(theme, &dict.t("pob.strip.eyebrow"), tk::COPPER))
            .push(look::heading(theme, widgets::ellipsis(&name, 40), Fs::Xl));
        let mut numbers: Element<'a, Message> = Space::new().width(Length::Fill).into();
        let mut lower = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center).width(Length::Fill);
        match &self.summary {
            Some(Ok(build)) => {
                who = who.push(look::say(theme, self.who(build, dict), Fs::Sm, tk::MUTED));
                numbers = container(stat_numbers(theme, dict, lang, build)).width(Length::Fill).into();
                lower = lower.push(look::caption(theme, &dict.t("pob.res.title"), tk::MUTED));
                for chip in resist_chips(theme, dict, lang, build) {
                    lower = lower.push(chip);
                }
            }
            Some(Err(problem)) => who = who.push(look::say(theme, dict.t(problem_key(*problem)), Fs::Sm, tk::DANGER)),
            None => {}
        }
        let change = widgets::action_btn(
            theme,
            if self.picker { Icon::ChevronUp } else { Icon::ChevronDown },
            Some(dict.t("pob.strip.change")),
            Some(Message::Picker),
        );
        let top = row![who, numbers, change].spacing(theme.px(32.0)).align_y(Alignment::Center);
        let lower = row![lower.wrap().vertical_spacing(theme.px(8.0)), self.pob_status(theme, dict, closes_in)]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center);
        let mut body = Column::new()
            .spacing(theme.px(12.0))
            .push(top)
            .push(widgets::hairline(tk::LINE))
            .push(lower);
        if let Some(broken) = self.saved_broken.is_some().then(|| home_short(Path::new(&self.saved))) {
            body = body.push(look::say(theme, dict.tp("pob.folder.broken", &[("path", &broken)]), Fs::Sm, tk::WARN));
        }
        if self.picker {
            if let Some(install) = self.installs.get(self.install) {
                body = body.push(self.picker_view(theme, dict, lang, install));
            }
        }
        container(body)
            .padding(Padding::from([theme.px(16.0), theme.px(20.0)]))
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
                border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS) },
                ..Default::default()
            })
            .into()
    }

    /// `Druid · Oracle · nível 92 · salva hoje, 21:40`.
    fn who(&self, build: &BuildSummary, dict: Dictionary) -> String {
        let mut parts: Vec<String> = [build.class.clone(), build.ascendancy.clone()].into_iter().filter(|p| !p.is_empty()).collect();
        if build.level > 0 {
            parts.push(dict.tp("pob.summary.level", &[("level", &build.level.to_string())]));
        }
        let file = self.chosen.as_ref().and_then(|path| self.builds.iter().find(|b| &b.path == path));
        if let Some(file) = file {
            parts.push(dict.tp("pob.strip.saved", &[("when", &when(file.modified_ms(), dict))]));
        }
        parts.join(" · ")
    }

    /// O PoB2 da faixa: a versão (com o aviso quando não é a testada) e se ele está aberto.
    fn pob_status<'a>(&self, theme: Theme, dict: Dictionary, closes_in: Option<u64>) -> Element<'a, Message> {
        let version = self.installs.get(self.install).and_then(|install| install.version.clone());
        let tested = version.as_deref() == Some(comparator::TESTED);
        let mut parts = vec![match &version {
            Some(version) => dict.tp("pob.strip.pob", &[("version", version)]),
            None => dict.t("pob.strip.pobBare"),
        }];
        if !tested {
            parts.push(dict.t("pob.install.untested"));
        }
        parts.push(match closes_in {
            Some(min) => dict.tp("pob.strip.open", &[("min", &min.max(1).to_string())]),
            None => dict.t("pob.strip.closed"),
        });
        let color = if !tested {
            tk::WARN
        } else if closes_in.is_some() {
            tk::OK
        } else {
            tk::MUTED
        };
        row![look::dot(theme, color), look::say(theme, parts.join(" · "), Fs::Sm, if tested { tk::MUTED } else { tk::WARN })]
            .spacing(theme.px(8.0))
            .align_y(Alignment::Center)
            .into()
    }

    /// A lista de builds, aberta pelo "Trocar build": o filtro, as builds da mais recente para a mais antiga, a pasta
    /// e o "Procurar de novo". Com mais de um PoB2 achado, a escolha entre eles vem antes.
    fn picker_view<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, install: &'a PobInstall) -> Element<'a, Message> {
        let mut body = Column::new().spacing(theme.px(10.0)).push(
            row![
                look::heading(theme, dict.t("pob.builds.title"), Fs::Lg).width(Length::Fill),
                look::say(theme, counted(dict, "pob.picker.count", self.builds.len()), Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        );
        if self.installs.len() > 1 {
            for (index, found) in self.installs.iter().enumerate() {
                body = body.push(look::choice(theme, install_line(theme, dict, found), index == self.install, Message::PickInstall(index)));
            }
        }
        if self.builds.is_empty() {
            body = body.push(small(theme, dict.tp("pob.builds.none", &[("path", &home_short(&install.builds))])));
        } else {
            body = body.push(widgets::search_field(theme, &dict.t("pob.picker.filter"), &self.filter, Message::Filter));
            let needle = self.filter.trim().to_lowercase();
            let matches: Vec<&BuildFile> = self
                .builds
                .iter()
                .filter(|b| needle.is_empty() || b.name.to_lowercase().contains(&needle) || b.folder.to_lowercase().contains(&needle))
                .collect();
            let shown = if self.show_all || !needle.is_empty() { matches.len() } else { matches.len().min(SHORT_LIST) };
            for build in matches.iter().take(shown) {
                body = body.push(self.build_line(theme, dict, lang, build));
            }
            if matches.is_empty() {
                body = body.push(small(theme, dict.t("pob.picker.nothing")));
            }
            if needle.is_empty() && self.builds.len() > SHORT_LIST {
                let (label, on) = if self.show_all {
                    (dict.t("pob.builds.fewer"), false)
                } else {
                    (dict.tp("pob.builds.all", &[("n", &self.builds.len().to_string())]), true)
                };
                body = body.push(widgets::accent_link(theme, label, Message::ShowAll(on)));
            }
        }
        body = body
            .push(widgets::hairline(tk::LINE))
            .push(small(theme, dict.t("pob.build.note")))
            .push(small(theme, dict.tp("pob.install.builds", &[("path", &home_short(&install.builds))])))
            .push(
                row![
                    widgets::accent_link(theme, dict.t("pob.folder.other"), Message::Settings),
                    Space::new().width(Length::Fill),
                    widgets::small_btn(theme, dict.t("pob.install.rescan"), Message::Rescan, false),
                ]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center),
            );
        look::inset(theme, body).padding(Padding::from([theme.px(16.0), theme.px(16.0)])).into()
    }

    /// Uma build da lista: a data, o nome, a pasta dentro de Builds e o "usando".
    fn build_line<'a>(&'a self, theme: Theme, dict: Dictionary, lang: UiLang, build: &'a BuildFile) -> Element<'a, Message> {
        let chosen = self.chosen.as_ref() == Some(&build.path);
        let mut line = Row::new()
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center)
            .push(look::say(theme, day(build.modified_ms(), dict, lang), Fs::Sm, tk::MUTED).width(Length::Fixed(theme.px(52.0))))
            .push(container(look::say(theme, widgets::ellipsis(&build.name, 60), Fs::Md, tk::TEXT)).width(Length::Fill));
        if !build.folder.is_empty() {
            line = line.push(widgets::chip(theme, widgets::ellipsis(&build.folder, 24)));
        }
        if chosen {
            line = line.push(widgets::state_pill(theme, dict.t("pob.build.using"), Fs::Xs, tk::COPPER_2));
        }
        look::choice(theme, line, chosen, Message::PickBuild(build.path.clone()))
    }

    // ───────────────────────── antes de começar ─────────────────────────

    /// A primeira vez (sem o PoB2, ou sem build salva nele): os três passos, cada um no seu estado, o campo da pasta e,
    /// ao lado, o que a aba faz.
    pub fn welcome<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let install = self.installs.get(self.install);
        let headline = if install.is_some() { "pob.start.noBuild" } else { "pob.start.noPob" };
        let download = if cfg!(windows) { "pob.install.download.windows" } else { "pob.install.download" };
        let rescan = || -> Element<'a, Message> { widgets::btn(theme, dict.t("pob.install.rescan"), Message::Rescan, false).into() };
        let steps = match install {
            None => {
                let detail = if cfg!(windows) { "pob.start.install.d.windows" } else { "pob.start.install.d" };
                column![
                    step(
                        theme,
                        dict,
                        Stage::Now,
                        "1",
                        dict.t("pob.start.install"),
                        dict.t(detail),
                        Some(widgets::btn(theme, format!("{} ↗", dict.t(download)), Message::Download, true).into()),
                    ),
                    step(theme, dict, Stage::Later, "2", dict.t("pob.start.save"), dict.t("pob.start.save.d"), None),
                    step(theme, dict, Stage::Later, "3", dict.t("pob.start.back"), dict.t("pob.start.back.d"), Some(rescan())),
                ]
            }
            Some(found) => {
                let mut detail = vec![dict.t(kind_key(found.kind)), version_text(dict, found)];
                detail.push(dict.tp("pob.install.builds", &[("path", &home_short(&found.builds))]));
                let choices: Option<Element<'a, Message>> = (self.installs.len() > 1).then(|| {
                    let mut list = Column::new().spacing(theme.px(6.0));
                    for (index, other) in self.installs.iter().enumerate() {
                        list = list.push(look::choice(theme, install_line(theme, dict, other), index == self.install, Message::PickInstall(index)));
                    }
                    list.into()
                });
                column![
                    step(theme, dict, Stage::Done, "✓", dict.t("pob.start.found"), detail.join(" · "), choices),
                    step(theme, dict, Stage::Now, "2", dict.t("pob.start.save"), dict.t("pob.start.save.empty"), None),
                    step(theme, dict, Stage::Later, "3", dict.t("pob.start.back"), dict.t("pob.start.back.again"), Some(rescan())),
                ]
            }
        }
        .spacing(theme.px(10.0));
        // A pasta escolhida à mão mora nas Configurações › PoB2; aqui fica o caminho até lá (e o aviso, se a escolhida
        // deixou de ter o PoB2).
        let mut elsewhere = Column::new().spacing(theme.px(6.0)).push(
            row![
                look::say(theme, dict.t("pob.folder.elsewhere"), Fs::Sm, tk::TEXT_2),
                widgets::accent_link(theme, dict.t("pob.folder.other"), Message::Settings),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center),
        );
        if self.saved_broken.is_some() {
            let path = home_short(Path::new(&self.saved));
            elsewhere = elsewhere.push(look::say(theme, dict.tp("pob.folder.broken", &[("path", &path)]), Fs::Sm, tk::WARN));
        }
        let main = column![
            column![
                look::caption(theme, &dict.t("pob.start.eyebrow"), tk::COPPER),
                look::heading(theme, dict.t(headline), Fs::Xl),
                look::say(theme, dict.t("pob.start.intro"), Fs::Md, tk::TEXT_2),
            ]
            .spacing(theme.px(4.0)),
            steps,
            widgets::hairline(tk::LINE),
            elsewhere,
        ]
        .spacing(theme.px(18.0));
        let about = |title: &str, body: &str| -> Element<'a, Message> {
            column![look::say(theme, dict.t(title), Fs::Md, tk::COPPER_2), look::say(theme, dict.t(body), Fs::Sm, tk::TEXT_2)]
                .spacing(theme.px(2.0))
                .into()
        };
        let aside = column![
            look::heading(theme, dict.t("pob.about.title"), Fs::Lg),
            about("pob.tab.compare", "pob.about.compare"),
            about("pob.tab.upgrade", "pob.about.upgrade"),
            small(theme, dict.t("pob.about.note")),
        ]
        .spacing(theme.px(14.0));
        row![
            container(look::block(theme, main, false)).width(Length::FillPortion(5)),
            container(look::block(theme, aside, false)).width(Length::FillPortion(3)),
        ]
        .spacing(theme.px(16.0))
        .align_y(Alignment::Start)
        .into()
    }

    // ───────────────────────── o Comparar ─────────────────────────

    /// A subaba Comparar: o "Testar um item" à esquerda (a tecla, o campo, o histórico) e o resultado à direita.
    pub fn view<'a>(&'a self, scene: View<'a>) -> Element<'a, Message> {
        row![
            container(self.test_block(&scene)).width(Length::FillPortion(1)),
            container(self.result_block(&scene)).width(Length::FillPortion(1)),
        ]
        .spacing(scene.theme.px(16.0))
        .align_y(Alignment::Start)
        .into()
    }

    /// O "Testar um item": a tecla do jogo, o campo para colar, os botões e os últimos comparados.
    fn test_block<'a>(&'a self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, game, key, data, .. } = *scene;
        let tip: Element<'a, Message> = if key.is_empty() {
            row![
                widgets::glyph(theme, Icon::Info, theme.px(16.0), tk::MUTED),
                look::say(theme, dict.t("pob.test.tip.nokey"), Fs::Sm, tk::TEXT_2).width(Length::Fill),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                widgets::keycap(theme, key.to_owned(), Fs::Sm, true),
                look::say(theme, dict.t("pob.test.tip"), Fs::Sm, tk::TEXT_2).width(Length::Fill),
            ]
            .spacing(theme.px(14.0))
            .align_y(Alignment::Center)
            .into()
        };
        let field = column![
            look::say(theme, dict.t("pob.test.paste"), Fs::Sm, tk::MUTED),
            widgets::area(theme, &self.test, 230.0, Message::Test),
        ]
        .spacing(theme.px(6.0));
        let ready = !self.testing && !self.test.text().trim().is_empty();
        let mut run = widgets::btn(theme, dict.t("pob.test.run"), Message::Run, true);
        if !ready {
            run = run.on_press_maybe(None);
        }
        let buttons = row![
            widgets::btn(theme, dict.t("pob.test.pasteBtn"), Message::Paste, false),
            widgets::link(theme, dict.t("pob.test.clear"), Message::Clear),
            Space::new().width(Length::Fill),
            run,
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        let mut body = column![look::heading(theme, dict.t("pob.test.title"), Fs::Xl), look::inset(theme, tip), field, buttons]
            .spacing(theme.px(14.0));
        if !self.history.is_empty() {
            let mut list = Column::new()
                .spacing(theme.px(6.0))
                .push(look::caption(theme, &dict.t("pob.recent.title"), tk::MUTED));
            let current = self.tested.as_ref().map(|tested| tested.serial);
            for (index, recent) in self.history.iter().enumerate() {
                list = list.push(recent_line(theme, dict, game, key, data, recent, current == Some(recent.serial), index));
            }
            body = body
                .push(widgets::hairline(tk::LINE))
                .push(list.push(look::say(theme, dict.t("pob.recent.note"), Fs::Xs, tk::MUTED)));
        }
        look::block(theme, body, false)
    }

    /// O resultado: calculando, vazio, o problema ou o veredito.
    fn result_block<'a>(&'a self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, pace, key, closes_in, .. } = *scene;
        let mut head = Row::new()
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center)
            .push(look::heading(theme, dict.t("pob.result.title"), Fs::Xl).width(Length::Fill));
        if let (Some(tested), false) = (&self.tested, self.testing) {
            let origin = if tested.from_game.is_some() { game_origin(dict, key) } else { dict.t("pob.result.pasted") };
            let when = dict.tp("pob.result.when", &[("time", &comparator::clock(tested.at)), ("origin", &origin)]);
            head = head.push(look::say(theme, when, Fs::Sm, tk::MUTED));
        }
        let body: Element<'a, Message> = if self.testing {
            let detail = match closes_in {
                Some(_) => dict.t("pob.card.loading"),
                None => dict.tp("pob.card.opening", &[("s", &comparator::OPENING_SECONDS.to_string())]),
            };
            container(
                column![
                    look::caption(theme, &dict.t("pob.result.calc"), tk::COPPER),
                    look::say(theme, detail, Fs::Md, tk::TEXT),
                    ornaments::sweep(pace, motion::key(self.serial ^ 0x5a17), theme.px(3.0)),
                ]
                .spacing(theme.px(12.0)),
            )
            .padding(Padding::from([theme.px(22.0), theme.px(20.0)]))
            .width(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(tk::PANEL_2)),
                border: Border { color: tk::COPPER_DIM, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                ..Default::default()
            })
            .into()
        } else {
            match &self.tested {
                None => empty_result(theme, dict, key),
                Some(tested) => match &tested.result {
                    Ok(outcome) if !outcome.verdict.slots.is_empty() => self.verdict_block(scene, outcome, tested),
                    Ok(_) => pob_card::state_view(
                        theme,
                        pace,
                        0,
                        &pob_card::StateView {
                            title: dict.t("pob.card.noSlot"),
                            detail: Vec::new(),
                            tone: pob_card::Tone::Warn,
                            busy: false,
                            open_window: None,
                        },
                        Message::Card,
                    ),
                    Err(problem) => {
                        pob_card::state_view(theme, pace, 0, &comparator::problem_view(problem, dict, false), Message::Card)
                    }
                },
            }
        };
        look::block(theme, column![head, body].spacing(theme.px(14.0)), false)
    }

    /// O veredito na aba: a faixa, o item com a figura e o que ele substitui, os slots, os alertas, o DPS e o EHP em
    /// destaque, o que mais muda e o "Buscar upgrade".
    fn verdict_block<'a>(&'a self, scene: &View<'a>, outcome: &'a Outcome, tested: &Tested) -> Element<'a, Message> {
        let View { theme, dict, game, data, .. } = *scene;
        let lang = dict.lang();
        let shown = tested.slot.or(outcome.verdict.best).unwrap_or(0).min(outcome.verdict.slots.len() - 1);
        let current = &outcome.verdict.slots[shown];
        let v = comparator::tab_verdict_view(outcome, shown, tested.all, dict, game, lang);
        let tone = pob_card::color(v.tone);
        let mut out = Column::new().spacing(theme.px(14.0));
        out = out.push(pob_card::tinted(
            column![
                look::caption(theme, &v.heading, tone),
                row![
                    text(v.band.clone()).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tone),
                    look::say(theme, v.reason.clone(), Fs::Md, tk::TEXT_2).width(Length::Fill),
                ]
                .spacing(theme.px(14.0))
                .align_y(Alignment::Center),
            ]
            .spacing(theme.px(2.0)),
            tone,
            1.0,
        ));

        let item = &outcome.comparison.item;
        let icon = look::item_icon(data, &item.name, &item.base, &item.rarity);
        let title = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
        let mut info = Column::new().spacing(theme.px(2.0)).width(Length::Fill).push(
            text(title)
                .font(tk::title_font())
                .size(theme.fs(Fs::Xl))
                .color(price::rarity_color(&look::rarity_word(&item.rarity))),
        );
        if !item.base.is_empty() && item.base != item.name {
            info = info.push(look::say(theme, item.base.clone(), Fs::Sm, tk::MUTED));
        }
        info = info.push(match current.replacing.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => {
                let worn = self
                    .summary()
                    .and_then(|build| build.item(&current.slot).or_else(|| build.item(menu_slot(&current.slot))))
                    .filter(|worn| worn.name == name);
                let mut line = Row::new()
                    .spacing(theme.px(6.0))
                    .align_y(Alignment::Center)
                    .push(look::say(theme, dict.t("pob.result.replaces"), Fs::Sm, tk::MUTED));
                if let Some(handle) = worn.and_then(|worn| look::item_icon(data, &worn.name, &worn.base, &worn.rarity)) {
                    line = line.push(look::picture(theme, Some(handle), 24.0));
                }
                Element::from(line.push(look::say(theme, name.to_owned(), Fs::Sm, tk::TEXT_2)))
            }
            None => look::say(theme, dict.t("pob.card.emptySlot"), Fs::Sm, tk::MUTED).into(),
        });
        out = out.push(row![look::framed(theme, icon, 92.0, 76.0), info].spacing(theme.px(16.0)).align_y(Alignment::Center));

        if !v.slots.is_empty() {
            let mut pills = Row::new()
                .spacing(theme.px(8.0))
                .align_y(Alignment::Center)
                .push(look::say(theme, v.where_title.clone(), Fs::Sm, tk::MUTED));
            for slot in &v.slots {
                pills = pills.push(slot_pill(theme, slot));
            }
            out = out.push(pills.wrap().vertical_spacing(theme.px(8.0)));
        }
        for (alert, line) in &v.alerts {
            let color = pob_card::color(*alert);
            let icon = if *alert == pob_card::Tone::Danger { Icon::Danger } else { Icon::Info };
            out = out.push(pob_card::tinted(
                row![
                    widgets::glyph(theme, icon, theme.px(15.0), color),
                    look::say(theme, line.clone(), Fs::Sm, tk::TEXT).width(Length::Fill),
                ]
                .spacing(theme.px(8.0))
                .align_y(Alignment::Center),
                color,
                0.8,
            ));
        }
        let heads = comparator::headlines(outcome, shown, dict, lang);
        if !heads.is_empty() {
            let mut tiles = Row::new().spacing(theme.px(10.0));
            for head in heads {
                let color = pob_card::color(head.tone);
                let mut value = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
                if let Some(up) = head.up {
                    value = value.push(widgets::delta_mark(theme, up, color));
                }
                value = value.push(text(head.delta).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(color));
                tiles = tiles.push(
                    look::inset(
                        theme,
                        column![
                            look::say(theme, head.label, Fs::Sm, tk::MUTED),
                            value,
                            look::say(theme, head.span, Fs::Sm, tk::MUTED),
                        ]
                        .spacing(theme.px(2.0)),
                    )
                    .width(Length::FillPortion(1)),
                );
            }
            out = out.push(tiles);
        }
        if !v.rows.is_empty() {
            out = out.push(changes_table(theme, dict, &v));
        }
        if let Some(more) = &v.more {
            out = out.push(widgets::accent_link(theme, more.clone(), Message::Card(PobCommand::More)));
        }
        for note in &v.notes {
            out = out.push(look::say(theme, note.clone(), Fs::Xs, tk::MUTED));
        }
        out.push(widgets::hairline(tk::LINE))
            .push(
                row![
                    widgets::btn(
                        theme,
                        dict.tp("pob.test.upgrade", &[("slot", &pob::slot_name(&current.slot, game))]),
                        Message::Upgrade(current.slot.clone()),
                        false,
                    ),
                    look::say(theme, comparator::tab_stamp(outcome, dict), Fs::Sm, tk::MUTED).width(Length::Fill),
                ]
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center),
            )
            .into()
    }
}

/// O que a subaba Comparar precisa para se desenhar.
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub game: GameNames,
    /// A tecla do comparador no jogo (vazia: nenhuma escolhida).
    pub key: &'a str,
    /// Quantos minutos faltam para o PoB2 fechar sozinho (`None`: fechado; a primeira conta o abre).
    pub closes_in: Option<u64>,
    /// Os dados do jogo, para a figura dos itens.
    pub data: &'a GameData,
}

/// Em que pé está um passo do "Antes de começar".
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Done,
    Now,
    Later,
}

/// Um passo do "Antes de começar": o número (ou o ✓), o título com o estado, o que fazer e o botão, quando há.
fn step<'a>(
    theme: Theme,
    dict: Dictionary,
    stage: Stage,
    mark: &str,
    title: String,
    detail: String,
    extra: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let (ring, state) = match stage {
        Stage::Done => (tk::OK, Some(dict.t("pob.start.done"))),
        Stage::Now => (tk::COPPER_2, Some(dict.t("pob.start.now"))),
        Stage::Later => (tk::MUTED, None),
    };
    let mut head = Row::new()
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center)
        .push(look::say(theme, title, Fs::Md, if stage == Stage::Now { tk::TEXT } else { tk::TEXT_2 }));
    if let Some(state) = state {
        head = head.push(look::say(theme, state, Fs::Xs, tk::MUTED));
    }
    let mut text_side = Column::new().spacing(theme.px(2.0)).width(Length::Fill).push(head).push(look::say(theme, detail, Fs::Sm, tk::MUTED));
    if let Some(extra) = extra {
        text_side = text_side.push(container(extra).padding(Padding { top: theme.px(8.0), ..Padding::ZERO }));
    }
    let now = stage == Stage::Now;
    container(row![look::ring(theme, mark.to_owned(), ring), text_side].spacing(theme.px(14.0)).align_y(Alignment::Start))
        .padding(Padding::from([theme.px(14.0), theme.px(16.0)]))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: now.then(|| Background::Color(tk::with_alpha(tk::COPPER, 0.08))),
            border: Border { color: if now { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// Um PoB2 achado, numa linha: o tipo, a versão, o selo de testada e onde ficam as builds.
fn install_line<'a>(theme: Theme, dict: Dictionary, install: &PobInstall) -> Element<'a, Message> {
    let tested = install.version.as_deref() == Some(comparator::TESTED);
    let badge = if tested {
        widgets::state_pill(theme, dict.t("pob.install.tested"), Fs::Xs, tk::OK)
    } else {
        widgets::state_pill(theme, dict.t("pob.install.untested"), Fs::Xs, tk::WARN)
    };
    column![
        row![
            look::say(theme, dict.t(kind_key(install.kind)), Fs::Md, tk::TITLE),
            look::say(theme, version_text(dict, install), Fs::Sm, tk::TEXT_2),
            badge,
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center),
        small(theme, dict.tp("pob.install.builds", &[("path", &home_short(&install.builds))])),
    ]
    .spacing(theme.px(2.0))
    .into()
}

pub(crate) fn version_text(dict: Dictionary, install: &PobInstall) -> String {
    match &install.version {
        Some(version) => dict.tp("pob.install.version", &[("version", version)]),
        None => dict.t("pob.install.noVersion"),
    }
}

/// Os números que o PoB2 gravou na build: o dano e o EHP no cobre, o resto na cor dos títulos.
fn stat_numbers<'a>(theme: Theme, dict: Dictionary, lang: UiLang, build: &BuildSummary) -> Element<'a, Message> {
    let stat = |label: String, value: f64, color: Color| -> Element<'a, Message> {
        column![look::say(theme, label, Fs::Sm, tk::MUTED), look::say(theme, pob::whole(value, lang), Fs::Lg, color)].into()
    };
    let mut line = Row::new().spacing(theme.px(24.0));
    for dps in build.dps() {
        line = line.push(stat(dict.t(if dps.minion { "pob.stat.minionDps" } else { "pob.stat.dps" }), dps.value, tk::COPPER_2));
    }
    if let Some(ehp) = build.player("TotalEHP") {
        line = line.push(stat(dict.t("pob.stat.ehp"), ehp, tk::COPPER_2));
    }
    for (key, label) in [("Life", "pob.stat.life"), ("EnergyShield", "pob.stat.es"), ("Mana", "pob.stat.mana"), ("Spirit", "pob.stat.spirit")] {
        if let Some(value) = build.player(key) {
            line = line.push(stat(dict.t(label), value, tk::TITLE));
        }
    }
    line.wrap().vertical_spacing(theme.px(10.0)).into()
}

/// As resistências da faixa: no máximo, em verde com o "máx."; abaixo, em amarelo com quanto falta. O caos, que a
/// build não costuma levar ao máximo, só diz o valor.
fn resist_chips<'a>(theme: Theme, dict: Dictionary, lang: UiLang, build: &BuildSummary) -> Vec<Element<'a, Message>> {
    let names = ["pob.res.fire", "pob.res.cold", "pob.res.lightning", "pob.res.chaos"];
    RESISTANCES
        .iter()
        .zip(names)
        .filter_map(|(stat, name)| {
            let res = build.resist(stat)?;
            let chaos = *stat == "ChaosResist";
            let (color, note) = if res.missing <= 0.0 {
                (tk::OK, Some((dict.t("pob.res.max"), tk::OK)))
            } else if chaos {
                (tk::TEXT, None)
            } else {
                (tk::EDGE, Some((dict.tp("pob.res.missing", &[("n", &pob::whole(res.missing, lang))]), tk::MUTED)))
            };
            let mut face = Row::new()
                .spacing(theme.px(6.0))
                .align_y(Alignment::Center)
                .push(look::say(theme, dict.t(name), Fs::Sm, tk::TEXT_2))
                .push(look::say(theme, format!("{}%", pob::whole(res.value, lang)), Fs::Sm, color));
            if let Some((note, tone)) = note {
                face = face.push(look::say(theme, note, Fs::Xs, tone));
            }
            Some(look::pill(theme, face))
        })
        .collect()
}

/// Um item do "Últimos comparados": a hora, a figura, o nome, o slot recomendado, de onde veio e o veredito.
#[allow(clippy::too_many_arguments)]
fn recent_line<'a>(
    theme: Theme,
    dict: Dictionary,
    game: GameNames,
    key: &str,
    data: &GameData,
    recent: &Recent,
    on: bool,
    index: usize,
) -> Element<'a, Message> {
    let item = &recent.outcome.comparison.item;
    let verdict = &recent.outcome.verdict;
    let best = verdict.best().or_else(|| verdict.slots.first());
    let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
    let origin = if recent.from_game { game_origin(dict, key) } else { dict.t("pob.recent.pasted") };
    let mut detail = Vec::new();
    if let Some(best) = best {
        detail.push(pob::slot_name(&best.slot, game));
    }
    detail.push(origin);
    let mut line = Row::new()
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center)
        .push(look::say(theme, comparator::clock(recent.at), Fs::Xs, tk::MUTED).width(Length::Fixed(theme.px(44.0))))
        .push(look::picture(theme, look::item_icon(data, &item.name, &item.base, &item.rarity), 32.0))
        .push(
            row![
                look::say(theme, widgets::ellipsis(&name, 32), Fs::Md, tk::TEXT),
                look::say(theme, format!("· {}", detail.join(" · ")), Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
            .width(Length::Fill),
        );
    if let Some(best) = best {
        let (band, tone) = comparator::band_key(best.band);
        line = line.push(widgets::state_pill(theme, dict.t(band), Fs::Xs, pob_card::color(tone)));
    }
    look::choice(theme, line, on, Message::Recall(index))
}

/// "do jogo (F7)", ou só "do jogo" sem tecla escolhida.
fn game_origin(dict: Dictionary, key: &str) -> String {
    if key.is_empty() {
        dict.t("pob.recent.game")
    } else {
        dict.tp("pob.recent.gameKey", &[("key", key)])
    }
}

/// O resultado antes da primeira comparação: o que fazer para ver um veredito aqui.
fn empty_result<'a>(theme: Theme, dict: Dictionary, key: &str) -> Element<'a, Message> {
    let detail = if key.is_empty() {
        dict.t("pob.result.empty.nokey")
    } else {
        dict.tp("pob.result.empty.d", &[("key", key)])
    };
    container(
        column![
            widgets::emblem(theme, Icon::Gem, theme.px(36.0), tk::COPPER_DIM),
            look::heading(theme, dict.t("pob.result.empty"), Fs::Lg),
            look::say(theme, detail, Fs::Md, tk::TEXT_2).align_x(iced::alignment::Horizontal::Center),
        ]
        .spacing(theme.px(10.0))
        .align_x(Alignment::Center)
        .max_width(theme.px(400.0)),
    )
    .padding(Padding::from([theme.px(64.0), theme.px(24.0)]))
    .width(Length::Fill)
    .center_x(Length::Fill)
    .style(|_| container::Style {
        border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    })
    .into()
}

/// Um slot onde o item cabe, como pílula que se clica: o nome, a faixa na cor dela e o "recomendado".
fn slot_pill<'a>(theme: Theme, slot: &SlotLine) -> Element<'a, Message> {
    let tone = pob_card::color(slot.tone);
    let current = slot.current;
    let mut face = Row::new()
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center)
        .push(look::say(theme, slot.name.clone(), Fs::Md, if current { tk::TEXT } else { tk::TEXT_2 }))
        .push(look::say(theme, "·", Fs::Md, tk::MUTED))
        .push(look::say(theme, slot.band.clone(), Fs::Md, tone));
    if let Some(tag) = &slot.tag {
        face = face.push(look::say(theme, tag.clone(), Fs::Sm, tk::COPPER_2));
    }
    button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(14.0)]))
        .on_press(Message::Card(PobCommand::Slot(slot.index)))
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(Background::Color(if current {
                    tk::with_alpha(tk::COPPER, 0.16)
                } else {
                    widgets::veil(touch, 0.04)
                })),
                text_color: tk::TEXT,
                border: Border {
                    color: if current || touch.lit() { tk::COPPER } else { tk::LINE_2 },
                    width: 1.0,
                    radius: Radius::new(999.0),
                },
                ..Default::default()
            }
        })
        .into()
}

/// O que muda, numa tabela de três colunas: o número, o antes → depois e a diferença na cor dela.
fn changes_table<'a>(theme: Theme, dict: Dictionary, v: &VerdictView) -> Element<'a, Message> {
    let cols = |a: Element<'a, Message>, b: Element<'a, Message>, c: Element<'a, Message>| {
        row![
            container(a).width(Length::FillPortion(46)),
            container(b).width(Length::FillPortion(30)).align_x(iced::alignment::Horizontal::Right),
            container(c).width(Length::FillPortion(24)).align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center)
    };
    let cell = Padding::from([theme.px(7.0), theme.px(10.0)]);
    let mut table = Column::new()
        .push(
            container(cols(
                look::caption(theme, &v.changes_title, tk::MUTED),
                look::say(theme, dict.t("pob.result.beforeAfter"), Fs::Sm, tk::MUTED).into(),
                look::say(theme, dict.t("pob.result.diff"), Fs::Sm, tk::MUTED).into(),
            ))
            .padding(cell),
        )
        .push(widgets::hairline(tk::LINE));
    for (index, change) in v.rows.iter().enumerate() {
        let mut label = Row::new()
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
            .push(look::say(theme, change.label.clone(), Fs::Md, tk::TEXT_2));
        if let Some(note) = &change.note {
            label = label.push(look::say(theme, note.clone(), Fs::Xs, tk::MUTED));
        }
        table = table.push(
            container(cols(
                label.into(),
                look::say(theme, format!("{} → {}", change.before, change.after), Fs::Md, tk::TEXT).into(),
                look::say(theme, change.delta.clone(), Fs::Md, pob_card::color(change.tone)).into(),
            ))
            .padding(cell),
        );
        if index + 1 < v.rows.len() {
            table = table.push(widgets::hairline(tk::LINE));
        }
    }
    table.into()
}

/// "hoje, 21:40" ou "08/12, 21:40".
fn when(ms: i64, dict: Dictionary) -> String {
    let time = comparator::clock(ms);
    if same_day(ms) {
        dict.tp("pob.when.today", &[("time", &time)])
    } else {
        let day = gde_platform::local_time::local(ms).short(dict.lang());
        dict.tp("pob.when.day", &[("day", &day), ("time", &time)])
    }
}

/// A data curta da lista de builds: "hoje" ou "08/12".
fn day(ms: i64, dict: Dictionary, lang: UiLang) -> String {
    if same_day(ms) {
        dict.t("pob.when.todayShort")
    } else {
        gde_platform::local_time::local(ms).short(lang)
    }
}

/// O instante é de hoje, no fuso do sistema.
fn same_day(ms: i64) -> bool {
    let then = gde_platform::local_time::local(ms);
    let now = gde_platform::local_time::local(crate::progress::now_ms());
    (then.year, then.month, then.day) == (now.year, now.month, now.day)
}

/// O texto no singular ou no plural (`chave.1` e `chave.n`).
fn counted(dict: Dictionary, key: &str, n: usize) -> String {
    if n == 1 {
        dict.t(&format!("{key}.1"))
    } else {
        dict.tp(&format!("{key}.n"), &[("n", &n.to_string())])
    }
}

/// Texto pequeno e apagado (dicas, caminhos, notas).
fn small<'a>(theme: Theme, label: String) -> Element<'a, Message> {
    text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED).into()
}

pub(crate) fn kind_key(kind: PobKind) -> &'static str {
    match kind {
        PobKind::Flatpak => "pob.kind.flatpak",
        PobKind::Rusty => "pob.kind.rusty",
        PobKind::Official => "pob.kind.official",
        PobKind::Chosen => "pob.kind.chosen",
    }
}

pub(crate) fn pick_key(err: PickError) -> &'static str {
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
pub(crate) fn home_short(path: &Path) -> String {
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

    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use gde_core::pob::{Comparison, ItemInfo, SlotChange, Stats};
    use gde_core::pob::verdict::{self as pob_verdict, Verdict};
    use gde_platform::pob_paths::Candidate;

    use crate::screens::tools::testes::Mesa;

    fn numeros(pares: &[(&str, f64)]) -> Stats {
        Stats { player: pares.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(), minion: BTreeMap::new() }
    }

    /// Um anel comparado nos dois slots de anel, como o PoB2 devolve.
    fn resultado(nome: &str) -> Outcome {
        let anel = |slot: &str, dps: f64| SlotChange {
            slot: slot.into(),
            replacing: Some("Woe Coil".into()),
            after: numeros(&[("CombinedDPS", dps), ("TotalEHP", 9000.0), ("FireResist", 75.0), ("Life", 1900.0)]),
        };
        let comparison = Comparison {
            item: ItemInfo { name: nome.into(), base: "Ruby Ring".into(), rarity: "RARE".into(), unread: 0 },
            before: numeros(&[("CombinedDPS", 1000.0), ("TotalEHP", 9000.0), ("FireResist", 75.0), ("Life", 1850.0)]),
            slots: vec![anel("Ring 1", 1100.0), anel("Ring 2", 990.0)],
        };
        let verdict = pob_verdict::judge(&comparison);
        Outcome {
            comparison,
            verdict,
            version: Some("0.23.1".into()),
            class: "Witch".into(),
            saved_ms: Some(0),
            build: PathBuf::from("/b/x.xml"),
        }
    }

    #[test]
    fn o_historico_guarda_os_cinco_ultimos_sem_repetir_o_item() {
        let mut state = State::default();
        for nome in ["A", "B", "C", "D", "E", "F"] {
            state.show(Ok(resultado(nome)), None);
        }
        let nomes = |s: &State| s.history.iter().map(|r| r.outcome.comparison.item.name.clone()).collect::<Vec<_>>();
        assert_eq!(nomes(&state), ["F", "E", "D", "C", "B"], "o mais novo primeiro, só cinco");
        state.show(Ok(resultado("C")), Some(1_700_000_000_000));
        assert_eq!(nomes(&state), ["C", "F", "E", "D", "B"], "o mesmo item de novo sobe, sem repetir");
        assert!(state.history[0].from_game);
        // Voltar a um anterior mostra o veredito dele, e a linha dele fica marcada.
        state.update(Message::Recall(3), &mut config::Pob::default());
        let tested = state.tested.as_ref().expect("o veredito volta");
        assert_eq!(tested.serial, state.history[3].serial);
        assert!(matches!(&tested.result, Ok(o) if o.comparison.item.name == "D"));
        // Um item sem slot (o PoB2 não achou onde ele cabe) não entra no histórico.
        state.show(Ok(Outcome { verdict: Verdict { slots: Vec::new(), best: None }, ..resultado("G") }), None);
        assert_eq!(state.history.len(), 5);
        assert_eq!(state.history[0].outcome.comparison.item.name, "C");
    }

    #[test]
    fn colar_e_limpar_o_campo() {
        let mut state = State::default();
        let mut config = config::Pob::default();
        assert!(matches!(state.update(Message::Paste, &mut config), Action::Paste), "o Colar pede a área de transferência");
        state.update(Message::Pasted(Some("Rarity: Rare\nGloom Band\nRuby Ring".into())), &mut config);
        assert!(state.test.text().starts_with("Rarity: Rare"));
        state.update(Message::Pasted(Some("   ".into())), &mut config);
        state.update(Message::Pasted(None), &mut config);
        assert!(state.test.text().starts_with("Rarity: Rare"), "área vazia não apaga o que estava");
        state.update(Message::Clear, &mut config);
        assert!(state.test.text().trim().is_empty());
    }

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
        // O resultado: um veredito do jogo e um colado, para o histórico e as duas origens.
        let mut comparada = State::default();
        comparada.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        comparada.show(Ok(resultado("Gloom Band")), Some(1_700_000_000_000));
        comparada.show(Ok(resultado("Woe Coil")), None);
        comparada.update(Message::Picker, &mut config::Pob::default());
        comparada.update(Message::Filter("infer".into()), &mut config::Pob::default());
        assert_eq!(comparada.history.len(), 2);
        assert!(comparada.ready() && comparada.picker);
        let mut sem_slot = State::default();
        sem_slot.show(Ok(Outcome { verdict: Verdict { slots: Vec::new(), best: None }, ..resultado("Nada") }), None);
        let mut calculando = State::default();
        calculando.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        calculando.show(Ok(resultado("Gloom Band")), None);
        calculando.testing = true;
        let data = GameData::load().expect("os dados embutidos abrem");
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let states =
                [&State::default(), &nada, &estragada, &cheia, &com_erro, &sumiu, &escolhida, &comparada, &sem_slot, &calculando];
            for state in states {
                for (key, closes_in) in [("F7", Some(4)), ("", None)] {
                    let view = View { theme: Theme::default(), dict, pace: Pace::STILL, game: GameNames::En, key, closes_in, data: &data };
                    let _ = state.view(view);
                    let _ = state.strip(Theme::default(), dict, closes_in);
                    let _ = state.welcome(Theme::default(), dict);
                }
            }
        }
        // Uma build que não abre continua escolhida: a faixa mostra o problema dela e o "Trocar build".
        assert!(!nada.ready() && estragada.ready() && cheia.ready());
        assert!(matches!(estragada.summary, Some(Err(_))));
        let chaves = [
            "nav.pob", "pob.title", "pob.intro", "pob.install.tested", "pob.install.untested", "pob.folder.other",
            "pob.build.using", "pob.build.note", "pob.test.title", "pob.test.run", "pob.test.upgrade", "pob.install.rescan",
            "pob.install.download", "pob.install.download.windows", "pob.install.version", "pob.install.noVersion",
            "pob.install.builds", "pob.kind.flatpak", "pob.kind.rusty", "pob.kind.official", "pob.builds.title",
            "pob.builds.none", "pob.builds.all", "pob.builds.fewer", "pob.summary.level", "pob.summary.unreadable",
            "pob.summary.notPob", "pob.summary.tooBig", "pob.stat.life", "pob.stat.es", "pob.stat.mana", "pob.stat.spirit",
            "pob.stat.ehp", "pob.stat.dps", "pob.stat.minionDps", "pob.res.title", "pob.res.fire", "pob.res.cold",
            "pob.res.lightning", "pob.res.chaos", "pob.res.max", "pob.res.missing", "pob.kind.chosen", "pob.folder.title",
            "pob.folder.ph", "pob.folder.auto", "pob.folder.hint", "pob.folder.relative", "pob.folder.notFound",
            "pob.folder.notPob", "pob.folder.broken", "tools.save", "pob.strip.eyebrow", "pob.strip.saved",
            "pob.strip.change", "pob.strip.pob", "pob.strip.pobBare", "pob.strip.open", "pob.strip.closed",
            "pob.when.today", "pob.when.day", "pob.when.todayShort", "pob.picker.count.1", "pob.picker.count.n",
            "pob.picker.filter", "pob.picker.nothing", "pob.start.eyebrow", "pob.start.noPob", "pob.start.noBuild",
            "pob.start.intro", "pob.start.done", "pob.start.now", "pob.start.install", "pob.start.install.d",
            "pob.start.install.d.windows", "pob.start.found", "pob.start.save", "pob.start.save.d", "pob.start.save.empty",
            "pob.start.back", "pob.start.back.d", "pob.start.back.again", "pob.start.folder", "pob.about.title",
            "pob.about.compare", "pob.about.upgrade", "pob.about.note", "pob.tab.compare", "pob.tab.upgrade",
            "pob.test.tip", "pob.test.tip.nokey", "pob.test.paste", "pob.test.pasteBtn", "pob.test.clear",
            "pob.recent.title", "pob.recent.note", "pob.recent.pasted", "pob.recent.game", "pob.recent.gameKey",
            "pob.result.title", "pob.result.when", "pob.result.pasted", "pob.result.calc", "pob.result.empty",
            "pob.result.empty.d", "pob.result.empty.nokey", "pob.result.replaces", "pob.result.beforeAfter",
            "pob.result.diff", "pob.result.stamp", "pob.card.loading", "pob.card.opening", "pob.card.emptySlot",
            "pob.card.noSlot",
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
