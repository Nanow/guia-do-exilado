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

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use iced::border::Radius;
use iced::widget::{button, column, container, row, text, text_editor, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::{self, GameNames};
use gde_core::data::{GameData, NameKind};
use gde_core::pob::{self, BuildError, BuildSummary, RESISTANCES};
use gde_core::pob::skills::SkillDps;

use gde_core::{Dictionary, UiLang};
use gde_platform::pob_paths::{self, BuildFile, PickError, Places, PobInstall, PobKind, ReadError};
use gde_pob::Failure;

use super::look;
use crate::comparator::{self, Outcome, Setup};
use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::pob_card::{self, PobCommand, SlotLine, VerdictView};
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
    /// "Ver {slot} em Etapas": o item da build seguida no slot mostrado.
    Stage(String),
    /// Esquece o slot pedido pelas Etapas: o próximo item volta a abrir no recomendado.
    Unaim,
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
    /// "Colar e comparar": lê a área de transferência e compara o que vier.
    PasteRun,
    /// Abre ou fecha o campo do texto do item ("Ver ou escrever o texto").
    ShowText,
    /// A aba da coluna do veredito: o veredito ou todas as diferenças.
    Pane(Pane),
    /// Abre ou fecha a lista das habilidades ("Habilidade principal").
    SkillMenu,
    /// Escolhe a habilidade principal (o grupo de gemas); `None` volta à que o PoB2 gravou.
    PickSkill(Option<u32>),
    /// Fecha o quadro aberto por cima da bancada (o clique fora dele).
    ClosePopover,
    /// O PoB2 respondeu as habilidades da build, com o DPS de cada uma.
    SkillsLoaded(PathBuf, Result<Vec<SkillDps>, Failure>),
    /// O PoB2 respondeu os números da build com a habilidade escolhida (a build e o grupo do pedido).
    NumbersLoaded(PathBuf, u32, Result<BuildSummary, Failure>),
}

/// A aba aberta na coluna do veredito.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
    #[default]
    Verdict,
    Changes,
}

/// Um pedido da aba ao PoB2, que o app leva ao motor numa thread (e devolve como [`Message::SkillsLoaded`] ou
/// [`Message::NumbersLoaded`]).
#[derive(Debug, Clone, PartialEq)]
pub enum EngineJob {
    /// As habilidades da build com o DPS de cada uma.
    Skills { program: PathBuf, build: PathBuf, main: Option<u32> },
    /// Os números da build com a habilidade `main`.
    Numbers { program: PathBuf, build: PathBuf, main: u32 },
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
    /// Mostre este slot nas Etapas.
    Stage(String),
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
    pane: Pane,
    /// Quando chegou, em milissegundos desde a época.
    at: i64,
    /// O número da comparação, que liga o resultado à linha dele no histórico.
    serial: u64,
    /// O texto do item: o colado, ou o copiado no jogo (que vem com a comparação).
    text: Option<String>,
}

/// Um item do "Últimos comparados".
#[derive(Debug, Clone)]
struct Recent {
    outcome: Outcome,
    from_game: bool,
    at: i64,
    serial: u64,
    text: Option<String>,
}

/// As habilidades da build pela conta do PoB2: a build do pedido e a resposta (`None`: calculando).
#[derive(Debug, Clone)]
struct SkillsLoad {
    build: PathBuf,
    /// Quando a build foi salva (milissegundos): salva de novo no PoB2, a conta é refeita.
    saved: i64,
    result: Option<Result<Vec<SkillDps>, Failure>>,
}

/// O DPS da habilidade escolhida no Guia, pela conta do PoB2: a build e o grupo do pedido e a resposta (`None`:
/// calculando).
#[derive(Debug, Clone)]
struct Live {
    build: PathBuf,
    saved: i64,
    group: u32,
    numbers: Option<Result<BuildSummary, Failure>>,
}

/// De que build são as contas. Com uma build seguida, é ela (uma build só para as etapas, o card e as contas); quem decide
/// é o app, pela "Minha build".
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Basis {
    /// Nenhuma build seguida: a escolhida na config ou a mais recente. O card do jogo compara mesmo assim.
    #[default]
    Any,
    /// A build seguida tem arquivo do PoB2: o da pasta dele, ou o da colada, que o Guia guarda. Se o arquivo sumiu, vale
    /// como [`Basis::Picked`].
    Own { path: PathBuf, name: String },
    /// A build seguida não é do PoB2 (o planner do Maxroll): só a que o jogador escolheu para as contas, nunca outra.
    Picked,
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
    /// De que arquivo, e de quando, é o resumo: abrir a aba de novo com a mesma build sem mudança não relê nem
    /// reinterpreta o XML (até 10/12/2026 relia, na linha da interface, a cada abertura da aba PoB2 e da Minha build).
    summary_of: Option<(PathBuf, std::time::SystemTime)>,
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
    /// De que build são as contas.
    basis: Basis,
    /// A build seguida que não está na lista do PoB2 (a colada; a de outra pasta).
    outside: Option<BuildFile>,
    /// O slot (o nome do PoB2) em que o próximo item testado abre: o "Testar outro item aqui" das Etapas.
    aim: Option<String>,
    /// Chegou item pela tecla do jogo, e o Comparar ainda não foi aberto.
    news: bool,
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
    /// O campo do texto do item aberto ("Ver ou escrever o texto").
    text_open: bool,
    /// O "Colar e comparar" pediu a área de transferência: o que vier é comparado.
    run_pasted: bool,
    /// O texto do item que está no PoB2 agora (o colado), para o "Item testado" enquanto calcula.
    running_text: Option<String>,
    /// A lista das habilidades aberta ("Habilidade principal").
    skill_menu: bool,
    skills: Option<SkillsLoad>,
    live: Option<Live>,
    /// A habilidade escolhida no Guia para cada build (a cópia do `pob.mainSkills` da config).
    main_skills: BTreeMap<String, i64>,
}

impl State {
    /// Procura o PoB2 e recarrega a lista e o resumo, mantendo a build escolhida se ela ainda existir. `saved` é a pasta
    /// da config: com ela, só o PoB2 de lá; vazia ou sem o PoB2, a procura automática.
    pub fn scan_config(&mut self, config: &config::Pob) {
        self.wanted.clone_from(&config.build_path);
        self.main_skills.clone_from(&config.main_skills);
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
        let wanted = (!self.wanted.is_empty())
            .then(|| self.builds.iter().find(|b| b.path.as_os_str() == self.wanted.as_str()).map(|b| b.path.clone()))
            .flatten();
        self.outside = None;
        self.chosen = match &self.basis {
            // A escolhida na config vale primeiro; sem ela, a mais recente, que é a que o jogador acabou de salvar no PoB2.
            Basis::Any => wanted.or(kept).or_else(|| self.builds.first().map(|b| b.path.clone())),
            Basis::Own { path, name } => match std::fs::metadata(path) {
                Ok(meta) if meta.is_file() => {
                    if !self.builds.iter().any(|b| &b.path == path) {
                        let modified = meta.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH);
                        self.outside = Some(BuildFile { path: path.clone(), name: name.clone(), folder: String::new(), modified });
                    }
                    Some(path.clone())
                }
                _ => wanted,
            },
            Basis::Picked => wanted,
        };
        self.load_summary();
    }

    /// De que build são as contas daqui em diante. Outra build larga o que era da anterior (a escolhida à mão).
    pub fn set_basis(&mut self, basis: Basis, config: &config::Pob) {
        if self.basis == basis && self.wanted == config.build_path {
            return;
        }
        self.basis = basis;
        self.wanted.clone_from(&config.build_path);
        self.chosen = None;
        if self.scanned {
            self.load_builds();
        }
    }

    /// As contas são da própria build seguida (e não de uma escolhida à parte, nem da mais recente)?
    pub fn own_build(&self) -> bool {
        matches!(&self.basis, Basis::Own { path, .. } if self.chosen.as_ref() == Some(path))
    }

    /// A build das contas: da lista do PoB2 ou a seguida de fora dela.
    fn chosen_file(&self) -> Option<&BuildFile> {
        let chosen = self.chosen.as_ref()?;
        self.builds.iter().chain(&self.outside).find(|build| &build.path == chosen)
    }

    fn load_summary(&mut self) {
        // A data é a do arquivo agora, e não a da lista: escolher de novo a mesma build depois de salvá-la no PoB2 não
        // passa por uma procura nova, e a lista teria a data de antes. Sem data (a leitura dela falhou), lê de novo.
        let stamp = self.chosen.as_ref().and_then(|path| {
            let modified = std::fs::metadata(path).and_then(|meta| meta.modified()).ok()?;
            Some((path.clone(), modified))
        });
        // Só o resumo que deu certo é reaproveitado: um erro (o arquivo preso pelo antivírus, lido no meio da gravação)
        // é tentado de novo na próxima vez, mesmo com a data igual.
        if stamp.is_some() && stamp == self.summary_of && matches!(self.summary, Some(Ok(_))) {
            return;
        }
        self.summary = self.chosen.as_deref().map(|path| match pob_paths::read_build(path) {
            Ok(xml) => BuildSummary::parse(&xml).map_err(Problem::Parse),
            Err(err) => Err(Problem::Read(err)),
        });
        self.summary_of = stamp;
    }

    /// Por onde o card compara: o PoB2 achado e a build escolhida, ou o que falta.
    pub fn setup(&self) -> Setup {
        let Some(install) = self.installs.get(self.install) else { return Setup::NoPob };
        match &self.chosen {
            Some(build) => Setup::Ready { program: install.program.clone(), build: build.clone() },
            None => Setup::NoBuild(self.builds.len()),
        }
    }

    /// As builds salvas no PoB2 achado (a "Minha build" escolhe entre elas).
    pub fn builds(&self) -> &[BuildFile] {
        &self.builds
    }

    /// A pasta do programa do PoB2 achado (a "Minha build" lê a tabela de gemas dele).
    pub fn program(&self) -> Option<&std::path::Path> {
        self.installs.get(self.install).map(|install| install.program.as_path())
    }

    /// O PoB2 foi achado neste computador.
    pub fn installed(&self) -> bool {
        self.installs.get(self.install).is_some()
    }

    /// Põe um item no "Testar um item" (o "Abrir em Comparar" da busca de upgrades).
    pub fn load_test(&mut self, text: &str) {
        self.test = text_editor::Content::with_text(text);
        self.aim = None;
    }

    /// O "Testar outro item aqui" das Etapas: o próximo item testado já abre neste slot (o nome do PoB2).
    pub fn aim_at(&mut self, slot: &str) {
        self.aim = Some(slot.to_owned());
    }

    /// Chegou item pela tecla do jogo desde a última vez que o Comparar foi visto (o ponto na subaba).
    pub fn has_news(&self) -> bool {
        self.news
    }

    /// O Comparar está (ou estava) à vista: o ponto sai.
    pub fn seen(&mut self) {
        self.news = false;
    }

    /// Já procurou o PoB2 alguma vez.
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
        // O colado é o que foi ao PoB2; o do jogo (e o que veio da busca de upgrade) vem com a comparação.
        let running = if from_game.is_none() { self.running_text.take() } else { None };
        let copied = result.as_ref().ok().map(|outcome| outcome.text.clone()).filter(|text| !text.trim().is_empty());
        let text = running.or(copied);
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
                    Recent { outcome: outcome.clone(), from_game: from_game.is_some(), at, serial: self.serial, text: text.clone() },
                );
                self.history.truncate(HISTORY);
            }
        }
        // O item testado para um slot (vindo das Etapas) abre nele, se couber; o do jogo, no recomendado.
        let slot = match (&result, from_game) {
            (Ok(outcome), None) => self.aim.take().and_then(|aim| outcome.verdict.slots.iter().position(|slot| slot.slot == aim)),
            _ => None,
        };
        self.news |= from_game.is_some() && result.is_ok();
        self.tested = Some(Tested { result, from_game, slot, pane: Pane::Verdict, at, serial: self.serial, text });
    }

    /// O resumo da build escolhida, quando ela foi lida.
    pub fn summary(&self) -> Option<&BuildSummary> {
        self.summary.as_ref().and_then(|summary| summary.as_ref().ok())
    }

    /// O nome da build escolhida (o do arquivo, sem o `.xml`).
    pub fn build_name(&self) -> Option<String> {
        self.chosen_file().map(|build| build.name.clone())
    }

    /// O arquivo da build das contas.
    pub fn build_path(&self) -> Option<&Path> {
        self.chosen.as_deref()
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
                    self.skill_menu = false;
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
                self.running_text = Some(text.clone());
                return Action::Compare(text);
            }
            Message::Card(command) => {
                if let Some(tested) = &mut self.tested {
                    match command {
                        PobCommand::Slot(index) => tested.slot = Some(index),
                        PobCommand::More => tested.pane = Pane::Changes,
                        PobCommand::OpenWindow => {}
                    }
                }
                false
            }
            Message::Upgrade(slot) => return Action::Upgrade(slot),
            Message::Stage(slot) => return Action::Stage(slot),
            Message::Unaim => {
                self.aim = None;
                false
            }
            Message::Download => return Action::Open(download_url()),
            Message::Picker => {
                self.picker = !self.picker;
                self.skill_menu = false;
                self.filter.clear();
                false
            }
            Message::Filter(text) => {
                self.filter = text;
                false
            }
            Message::Paste => return Action::Paste,
            Message::Pasted(text) => {
                let run = std::mem::take(&mut self.run_pasted);
                let Some(text) = text.filter(|text| !text.trim().is_empty()) else { return Action::None };
                self.test = text_editor::Content::with_text(&text);
                if run && !self.testing {
                    self.testing = true;
                    self.running_text = Some(text.clone());
                    return Action::Compare(text);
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
                        pane: Pane::Verdict,
                        at: recent.at,
                        serial: recent.serial,
                        text: recent.text.clone(),
                    });
                }
                false
            }
            Message::PasteRun => {
                if self.testing {
                    return Action::None;
                }
                self.run_pasted = true;
                return Action::Paste;
            }
            Message::ShowText => {
                self.text_open = !self.text_open;
                false
            }
            Message::Pane(pane) => {
                if let Some(tested) = &mut self.tested {
                    tested.pane = pane;
                }
                false
            }
            Message::SkillMenu => {
                self.toggle_skills();
                false
            }
            Message::ClosePopover => {
                self.skill_menu = false;
                self.picker = false;
                false
            }
            Message::PickSkill(group) => self.pick_skill(group, config),
            Message::SkillsLoaded(build, result) => {
                if let Some(load) = self.skills.as_mut().filter(|load| load.build == build && load.result.is_none()) {
                    load.result = Some(result);
                }
                false
            }
            Message::NumbersLoaded(build, group, result) => {
                if let Some(live) = self.live.as_mut().filter(|live| live.build == build && live.group == group) {
                    live.numbers = Some(result);
                }
                false
            }
        };
        if changed { Action::SaveConfig } else { Action::None }
    }

    /// Escolhe a habilidade principal da build em uso. A que o PoB2 gravou não fica guardada: escolhê-la é o mesmo que
    /// "Usar a do PoB2". `true` se a config mudou.
    fn pick_skill(&mut self, group: Option<u32>, config: &mut config::Pob) -> bool {
        self.skill_menu = false;
        // A conta que falhou sai de novo quando o jogador escolhe outra vez.
        if self.live.as_ref().is_some_and(|live| matches!(live.numbers, Some(Err(_)))) {
            self.live = None;
        }
        let Some(path) = self.chosen.clone() else { return false };
        let saved = self.summary().map(|build| build.skills.main);
        let group = group.filter(|group| Some(*group) != saved);
        let changed = config.set_main_skill(&path.to_string_lossy(), group);
        self.main_skills.clone_from(&config.main_skills);
        changed
    }

    /// Abre a lista das habilidades (o "Trocar a habilidade" da busca de upgrades).
    pub fn open_skills(&mut self) {
        if !self.skill_menu {
            self.toggle_skills();
        }
    }

    fn toggle_skills(&mut self) {
        self.skill_menu = !self.skill_menu;
        // A lista que falhou pede de novo ao abrir.
        if self.skills.as_ref().is_some_and(|load| matches!(load.result, Some(Err(_)))) {
            self.skills = None;
        }
        self.picker = false;
    }

    /// Quando a build escolhida foi salva (milissegundos desde a época).
    pub fn chosen_saved(&self) -> Option<i64> {
        self.chosen_file().map(BuildFile::modified_ms)
    }

    /// A habilidade escolhida no Guia para a build em uso, quando ela é outra que a do PoB2 e a build tem esse grupo
    /// ligado (senão, vale a do PoB2, como no motor).
    pub fn main_skill(&self) -> Option<u32> {
        let path = self.chosen.as_ref()?;
        let group = config::main_skill_in(&self.main_skills, &path.to_string_lossy())?;
        let skills = &self.summary()?.skills;
        (group != skills.main && skills.group(group).is_some_and(|g| g.usable())).then_some(group)
    }

    /// O grupo de gemas que está valendo: o escolhido no Guia ou o que o PoB2 gravou.
    fn current_skill(&self) -> Option<u32> {
        self.main_skill().or_else(|| self.summary().map(|build| build.skills.main))
    }

    /// Os pedidos ao PoB2 que a aba precisa e o app ainda não levou: o DPS da habilidade escolhida no Guia (para a
    /// faixa) e, com a lista aberta, o DPS de cada habilidade. Cada pedido sai uma vez por build salva; o app só chama
    /// com a aba à vista, para o PoB2 não abrir à toa.
    pub fn take_engine_jobs(&mut self) -> Vec<EngineJob> {
        let Setup::Ready { program, build } = self.setup() else { return Vec::new() };
        let saved = self.chosen_saved().unwrap_or_default();
        let main = self.main_skill();
        let mut jobs = Vec::new();
        if let Some(group) = main {
            if !self.live.as_ref().is_some_and(|live| live.build == build && live.group == group && live.saved == saved) {
                self.live = Some(Live { build: build.clone(), saved, group, numbers: None });
                jobs.push(EngineJob::Numbers { program: program.clone(), build: build.clone(), main: group });
            }
        }
        if self.skill_menu && !self.skills.as_ref().is_some_and(|load| load.build == build && load.saved == saved) {
            self.skills = Some(SkillsLoad { build: build.clone(), saved, result: None });
            jobs.push(EngineJob::Skills { program, build, main });
        }
        jobs
    }

    /// O resumo que a faixa mostra: o da build salva e, com outra habilidade escolhida no Guia, o DPS dela pela conta do
    /// PoB2, com o estado dessa conta (enquanto ela não volta, a faixa não mostra o DPS da build salva, que é de outra
    /// habilidade).
    fn shown_summary(&self) -> Option<(BuildSummary, LiveDps)> {
        let saved = self.summary()?;
        let Some(group) = self.main_skill() else { return Some((saved.clone(), LiveDps::Known)) };
        let live = self.live.as_ref().filter(|live| Some(&live.build) == self.chosen.as_ref() && live.group == group);
        match live.and_then(|live| live.numbers.as_ref()) {
            Some(Ok(numbers)) => Some((saved.with_dps(numbers), LiveDps::Known)),
            Some(Err(_)) => Some((saved.clone(), LiveDps::Failed)),
            None => Some((saved.clone(), LiveDps::Pending)),
        }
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

    /// As contas são de uma build escolhida à parte (a seguida não é do PoB2): a faixa diz qual e deixa trocar.
    fn apart(&self) -> bool {
        self.basis != Basis::Any && !self.own_build() && self.chosen.is_some()
    }

    /// O lado direito da faixa da build no Comparar e na Buscar upgrade: a build das contas, quando não é a seguida, o
    /// botão da habilidade principal e os números do PoB2, tantos quantos couberem em `room` (pixels do desenho). A
    /// lista das habilidades e a de builds abrem por cima da bancada ([`State::popover`]).
    pub fn figures<'a>(&'a self, theme: Theme, dict: Dictionary, game: GameNames, data: &GameData, room: f32) -> Element<'a, Message> {
        let mut left = room;
        let mut line = Row::new().spacing(theme.px(FIGURE_GAP)).align_y(Alignment::Center);
        if self.apart() {
            left -= APART + FIGURE_GAP;
            let name = self.build_name().unwrap_or_default();
            let who = column![
                look::say(theme, dict.t("pob.apart.with"), Fs::Xs, tk::MUTED).wrapping(text::Wrapping::None),
                look::say(theme, widgets::ellipsis(&name, 18), Fs::Md, tk::TITLE).wrapping(text::Wrapping::None),
            ]
            .width(Length::Fill);
            let change = widgets::small_btn(theme, dict.t("pob.apart.change"), Message::Picker, false);
            line = line.push(container(row![who, change].spacing(theme.px(8.0)).align_y(Alignment::Center)).width(Length::Fixed(theme.px(APART))));
        }
        match &self.summary {
            Some(Ok(build)) => {
                if let Some(skill) = self.skill_button(theme, dict, game, data, build) {
                    left -= SKILL_WIDTH + FIGURE_GAP;
                    line = line.push(skill);
                }
                if let Some((shown, known)) = self.shown_summary() {
                    line = line.push(stat_numbers(theme, dict, dict.lang(), &shown, known, theme.px(left)));
                }
            }
            Some(Err(problem)) => line = line.push(look::say(theme, dict.t(problem_key(*problem)), Fs::Sm, tk::DANGER)),
            None => {}
        }
        line.into()
    }

    /// O botão da habilidade principal: o nome da que está valendo, com o ponto quando ela foi escolhida no Guia. `None`
    /// na build sem grupo de gemas (a antiga, a vazia).
    fn skill_button<'a>(
        &self,
        theme: Theme,
        dict: Dictionary,
        game: GameNames,
        data: &GameData,
        build: &BuildSummary,
    ) -> Option<Element<'a, Message>> {
        let current = self.current_skill()?;
        let group = build.skills.group(current).or_else(|| build.skills.usable().next())?;
        let name = skill_name(data, game, dict, group.name(), group.index);
        let mut label = Row::new()
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
            .push(look::say(theme, dict.t("pob.skill.title"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
        if self.main_skill().is_some() {
            label = label.push(look::dot(theme, tk::COPPER_2));
        }
        let open = self.skill_menu;
        let face = row![
            column![label, look::say(theme, widgets::ellipsis(&name, 18), Fs::Lg, tk::TEXT).wrapping(text::Wrapping::None)]
                .spacing(theme.px(1.0))
                .width(Length::Fill),
            widgets::glyph(theme, if open { Icon::ChevronUp } else { Icon::ChevronDown }, theme.px(14.0), tk::COPPER),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
        Some(
            button(face)
                .width(Length::Fixed(theme.px(SKILL_WIDTH)))
                .height(Length::Fixed(theme.px(52.0)))
                .padding(Padding { top: 0.0, right: theme.px(12.0), bottom: 0.0, left: theme.px(14.0) })
                .on_press(Message::SkillMenu)
                .style(move |_, status| {
                    let touch = Touch::of(status);
                    button::Style {
                        background: Some(Background::Color(if open { tk::PANEL_2 } else { widgets::veil(touch, 0.04) })),
                        text_color: tk::TEXT,
                        border: Border {
                            color: if open {
                                tk::COPPER
                            } else if touch.lit() {
                                tk::COPPER_DIM
                            } else {
                                tk::LINE_2
                            },
                            width: 1.0,
                            radius: Radius::new(tk::RADIUS_SM),
                        },
                        ..Default::default()
                    }
                })
                .into(),
        )
    }

    /// A faixa de baixo da bancada: as resistências da build e o estado do PoB2 (e o aviso da pasta que sumiu).
    pub fn foot<'a>(&'a self, theme: Theme, dict: Dictionary, closes_in: Option<u64>) -> Element<'a, Message> {
        let lang = dict.lang();
        let mut line = Row::new().spacing(theme.px(10.0)).align_y(Alignment::Center);
        if let Some(Ok(build)) = &self.summary {
            line = line.push(look::caption(theme, &dict.t("pob.res.title"), tk::MUTED));
            for chip in resist_chips(theme, dict, lang, build) {
                line = line.push(chip);
            }
        }
        line = line.push(Space::new().width(Length::Fill)).push(self.pob_status(theme, dict, closes_in));
        let mut body = Column::new().spacing(theme.px(6.0)).push(line);
        if let Some(broken) = self.saved_broken.is_some().then(|| home_short(Path::new(&self.saved))) {
            body = body.push(look::say(theme, dict.tp("pob.folder.broken", &[("path", &broken)]), Fs::Sm, tk::WARN));
        }
        look::band(theme, body)
    }

    /// O quadro aberto por cima da bancada, se houver, e onde ele começa, em pixels do desenho a partir do lado direito
    /// da faixa: a lista de builds para as contas (embaixo do "Trocar" dela) ou a das habilidades (embaixo do botão).
    /// Quem desenha põe por cima de tudo, com o clique fora fechando ([`Message::ClosePopover`]).
    pub fn popover<'a>(&'a self, theme: Theme, dict: Dictionary, game: GameNames, data: &GameData) -> Option<(Element<'a, Message>, f32)> {
        if self.picker && self.apart() {
            let install = self.installs.get(self.install)?;
            return Some((look::popover(theme, self.picker_view(theme, dict, dict.lang(), install), 460.0), 0.0));
        }
        if self.skill_menu {
            let from = if self.apart() { APART + FIGURE_GAP } else { 0.0 };
            return Some((self.skills_popover(theme, dict, game, data)?, from));
        }
        None
    }

    /// Qual PoB2 usar, com mais de um neste computador.
    pub fn installs_choice<'a>(&'a self, theme: Theme, dict: Dictionary) -> Option<Element<'a, Message>> {
        (self.installs.len() > 1).then(|| {
            let mut list = Column::new().spacing(theme.px(6.0));
            for (index, found) in self.installs.iter().enumerate() {
                list = list.push(look::choice(theme, install_line(theme, dict, found), index == self.install, Message::PickInstall(index)));
            }
            list.into()
        })
    }

    /// A pasta das builds do PoB2 em uso, curta para caber na linha.
    pub fn builds_folder(&self) -> Option<String> {
        self.installs.get(self.install).map(|install| home_short(&install.builds))
    }

    /// As builds do PoB2 para as contas, quando a seguida não é do PoB2 e nenhuma foi escolhida: as mais recentes, cada
    /// uma a um clique, com o filtro quando são muitas.
    pub fn choices<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let mut list = Column::new().spacing(theme.px(6.0));
        if self.builds.len() > SHORT_LIST {
            list = list.push(widgets::search_field(theme, &dict.t("pob.picker.filter"), &self.filter, Message::Filter));
        }
        let needle = self.filter.trim().to_lowercase();
        let matches: Vec<&BuildFile> =
            self.builds.iter().filter(|b| needle.is_empty() || b.name.to_lowercase().contains(&needle)).collect();
        for build in matches.iter().take(CHOICES) {
            let mut line = Row::new()
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center)
                .push(look::say(theme, day(build.modified_ms(), dict, dict.lang()), Fs::Sm, tk::MUTED).width(Length::Fixed(theme.px(52.0))))
                .push(container(look::say(theme, widgets::ellipsis(&build.name, 60), Fs::Md, tk::TEXT)).width(Length::Fill));
            if !build.folder.is_empty() {
                line = line.push(widgets::chip(theme, widgets::ellipsis(&build.folder, 24)));
            }
            line = line.push(look::say(theme, dict.t("pob.apart.use"), Fs::Sm, tk::COPPER_2));
            list = list.push(look::choice(theme, line, false, Message::PickBuild(build.path.clone())));
        }
        if matches.is_empty() {
            list = list.push(small(theme, dict.t("pob.picker.nothing")));
        } else if matches.len() > CHOICES {
            list = list.push(small(theme, dict.tp("follow.pick.more", &[("n", &(matches.len() - CHOICES).to_string())])));
        }
        list.into()
    }

    /// A lista das habilidades: cada grupo de gemas da build, com o DPS que o PoB2 calcula com ele como principal, a
    /// que está valendo marcada, e o "Usar a do PoB2".
    fn skills_popover<'a>(&'a self, theme: Theme, dict: Dictionary, game: GameNames, data: &GameData) -> Option<Element<'a, Message>> {
        let build = self.summary()?;
        let skills = &build.skills;
        let lang = dict.lang();
        let current = self.current_skill();
        let load = self.skills.as_ref().filter(|load| Some(&load.build) == self.chosen.as_ref());
        let answer = load.and_then(|load| load.result.as_ref());
        let engine = answer.and_then(|result| result.as_ref().ok());
        let calculating = answer.is_none();
        let mut list = Column::new().spacing(theme.px(6.0));
        for group in &skills.groups {
            let from_engine = engine.and_then(|list| list.iter().find(|skill| skill.index == group.index));
            let english = from_engine.map(|skill| skill.name.as_str()).filter(|name| !name.is_empty()).unwrap_or(group.name());
            let usable = from_engine.map_or(group.usable(), |skill| skill.dps.is_some());
            let on = current == Some(group.index);
            let mut detail = Vec::new();
            if !group.enabled {
                detail.push(dict.t("pob.skill.off"));
            } else if !usable {
                detail.push(dict.t("pob.skill.none"));
            }
            if group.granted {
                detail.push(dict.t("pob.skill.granted"));
            }
            // A habilidade presa a um conjunto de armas diz qual: a busca de armas só olha o conjunto que ela usa.
            let sets = set_numerals(build, group);
            if sets.len() < build.weapon_sets().count() {
                detail.push(dict.tp("pob.skill.sets", &[("sets", &sets.join(", "))]));
            }
            let (value, color) = match from_engine.map(|skill| (skill.dps, skill.minion)) {
                Some((Some(dps), minion)) if dps > 0.0 => {
                    let key = if minion { "pob.skill.minionDps" } else { "pob.skill.dps" };
                    (dict.tp(key, &[("n", &pob::whole(dps, lang))]), tk::COPPER_2)
                }
                Some((Some(_), _)) => (dict.t("pob.skill.noDamage"), tk::MUTED),
                Some((None, _)) => ("—".to_owned(), tk::MUTED),
                None if calculating && usable => ("…".to_owned(), tk::MUTED),
                None => (String::new(), tk::MUTED),
            };
            let mut who = Column::new().width(Length::Fill).push(look::say(
                theme,
                skill_name(data, game, dict, english, group.index),
                Fs::Md,
                if usable { tk::TEXT } else { tk::MUTED },
            ));
            if !detail.is_empty() {
                who = who.push(look::say(theme, detail.join(" · "), Fs::Xs, tk::MUTED));
            }
            let mut face = Row::new()
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center)
                .push(who)
                .push(look::say(theme, value, Fs::Md, color));
            if on {
                face = face.push(widgets::state_pill(theme, dict.t("pob.skill.inUse"), Fs::Xs, tk::COPPER_2));
            }
            list = list.push(if usable {
                look::choice(theme, face, on, Message::PickSkill(Some(group.index)))
            } else {
                container(face).padding(Padding::from([theme.px(6.0), theme.px(10.0)])).width(Length::Fill).into()
            });
        }
        let saved = skills
            .saved_main()
            .map(|group| skill_name(data, game, dict, group.name(), group.index))
            .unwrap_or_else(|| "—".to_owned());
        let status = match answer {
            None => dict.t("pob.skill.calc"),
            Some(Err(_)) => dict.t("pob.skill.failed"),
            Some(Ok(_)) => dict.t("pob.skill.note"),
        };
        let reset = widgets::small_btn_maybe(theme, dict.t("pob.skill.reset"), self.main_skill().is_some().then_some(Message::PickSkill(None)), false);
        let body = column![
            row![
                look::heading(theme, dict.t("pob.skill.title"), Fs::Lg).width(Length::Fill),
                look::say(theme, counted(dict, "pob.skill.count", skills.groups.len()), Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
            look::say(theme, dict.t("pob.skill.intro"), Fs::Sm, tk::TEXT_2),
            container(
                iced::widget::scrollable(list)
                    .direction(widgets::slim_bar())
                    .style(widgets::slim_rail),
            )
            .max_height(theme.px(380.0)),
            widgets::hairline(tk::LINE),
            row![
                look::say(theme, format!("{} {status}", dict.tp("pob.skill.saved", &[("skill", &saved)])), Fs::Xs, tk::MUTED)
                    .width(Length::Fill),
                reset,
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        ]
        .spacing(theme.px(10.0));
        Some(look::popover(theme, body, 540.0))
    }

    /// O PoB2 da faixa: a versão (com o aviso quando não é a testada) e se ele está aberto.
    fn pob_status<'a>(&self, theme: Theme, dict: Dictionary, closes_in: Option<u64>) -> Element<'a, Message> {
        let version = self.installs.get(self.install).and_then(|install| install.version.clone());
        let tested = comparator::is_tested(version.as_deref());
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
                look::heading(theme, dict.t("pob.apart.title"), Fs::Lg).width(Length::Fill),
                look::say(theme, counted(dict, "pob.picker.count", self.builds.len()), Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        );
        body = body.push(self.installs_choice(theme, dict));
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
        body.into()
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
                let choices = self.installs_choice(theme, dict);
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

    /// A subaba Comparar em três colunas, como a bancada do Craft: o "Testar um item" à esquerda, o item testado no
    /// meio (com o que sai da build e onde equipar) e o veredito à direita, com as diferenças numa aba ao lado.
    pub fn view<'a>(&'a self, scene: View<'a>) -> Element<'a, Message> {
        let theme = scene.theme;
        row![
            container(self.test_column(&scene)).width(Length::Fixed(theme.px(look::LEFT_COLUMN))).height(Length::Fill),
            container(self.item_column(&scene)).width(Length::Fill).height(Length::Fill),
            container(self.verdict_column(&scene)).width(Length::Fixed(theme.px(look::RIGHT_COLUMN))).height(Length::Fill),
        ]
        .spacing(theme.px(16.0))
        .height(Length::Fill)
        .into()
    }

    /// O "Testar um item": a tecla do jogo, o "Colar e comparar", o campo do texto (fechado até pedirem) e os últimos
    /// comparados.
    fn test_column<'a>(&'a self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, game, key, data, .. } = *scene;
        let mut head = Row::new()
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center)
            .push(look::column_title(theme, &dict.t("pob.test.title")))
            .push(Space::new().width(Length::Fill));
        if !key.is_empty() {
            head = head.push(widgets::keycap(theme, key.to_owned(), Fs::Sm, true));
        }
        let how = if key.is_empty() { dict.t("pob.test.how.nokey") } else { dict.tp("pob.test.how", &[("key", key)]) };
        let go = widgets::wide_btn(theme, Icon::Copy, dict.t("pob.test.pasteRun"), (!self.testing).then_some(Message::PasteRun), true);
        // Vindo do "Testar outro item aqui" das Etapas: em que slot o próximo item abre.
        let aimed = self.aim.as_deref().map(|slot| {
            row![
                look::say(theme, dict.tp("pob.test.aim", &[("slot", &pob::slot_name(slot, game))]), Fs::Sm, tk::COPPER_2).width(Length::Fill),
                widgets::link(theme, dict.t("pob.test.unaim"), Message::Unaim),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center)
        });
        let toggle = button(
            row![
                look::say(theme, dict.t("pob.test.showText"), Fs::Sm, tk::TEXT_2),
                widgets::glyph(theme, if self.text_open { Icon::ChevronUp } else { Icon::ChevronDown }, theme.px(12.0), tk::MUTED),
            ]
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center),
        )
        .padding(0)
        .on_press(Message::ShowText)
        .style(|_, _| button::Style { background: None, text_color: tk::TEXT_2, ..Default::default() });
        let mut body = Column::new()
            .spacing(theme.px(12.0))
            .push(look::say(theme, how, Fs::Md, tk::TEXT_2))
            .push(go)
            .push(aimed)
            .push(toggle);
        if self.text_open {
            let ready = !self.testing && !self.test.text().trim().is_empty();
            body = body.push(
                column![
                    look::say(theme, dict.t("pob.test.paste"), Fs::Sm, tk::MUTED),
                    widgets::area(theme, &self.test, 190.0, Message::Test),
                    row![
                        widgets::link(theme, dict.t("pob.test.clear"), Message::Clear),
                        Space::new().width(Length::Fill),
                        widgets::small_btn_maybe(theme, dict.t("pob.test.run"), ready.then_some(Message::Run), false),
                    ]
                    .spacing(theme.px(10.0))
                    .align_y(Alignment::Center),
                ]
                .spacing(theme.px(6.0)),
            );
        }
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
        } else {
            body = body.push(widgets::hairline(tk::LINE)).push(
                column![
                    look::caption(theme, &dict.t("pob.recent.title"), tk::MUTED),
                    look::say(theme, dict.t("pob.recent.empty"), Fs::Sm, tk::MUTED),
                ]
                .spacing(theme.px(6.0)),
            );
        }
        look::frame(theme, head, look::scroll(theme, body), None)
    }

    /// O item testado: o texto colado como item (ou a figura e o nome, quando veio do jogo), o que sai da build e,
    /// embaixo, onde equipar.
    fn item_column<'a>(&'a self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, game, key, data, pace, .. } = *scene;
        let lang = dict.lang();
        let mut head = Row::new()
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center)
            .push(look::column_title(theme, &dict.t("pob.item.title")))
            .push(Space::new().width(Length::Fill));
        if let (Some(tested), false) = (&self.tested, self.testing) {
            let origin = if tested.from_game.is_some() { game_origin(dict, key) } else { dict.t("pob.result.pasted") };
            let when = dict.tp("pob.result.when", &[("time", &when(tested.at, dict)), ("origin", &origin)]);
            head = head.push(look::say(theme, when, Fs::Sm, tk::MUTED));
        }
        // Enquanto o PoB2 calcula, o item que está indo para ele.
        if self.testing {
            let body: Element<'a, Message> = match self.running_text.as_deref() {
                Some(text) => look::item_box(theme, text, pasted_art(data, text)),
                None => Space::new().into(),
            };
            return look::frame(theme, head, look::scroll(theme, body), None);
        }
        let Some(tested) = &self.tested else {
            return look::frame(theme, head, look::scroll(theme, self.empty_result(scene)), None);
        };
        let outcome = match &tested.result {
            Ok(outcome) if !outcome.verdict.slots.is_empty() => outcome,
            Ok(_) => {
                let state = pob_card::StateView {
                    title: dict.t("pob.card.noSlot"),
                    detail: Vec::new(),
                    tone: pob_card::Tone::Warn,
                    busy: false,
                    open_window: None,
                };
                return look::frame(theme, head, look::scroll(theme, pob_card::state_view(theme, pace, 0, &state, Message::Card)), None);
            }
            Err(problem) => {
                let state = comparator::problem_view(problem, dict, false);
                return look::frame(theme, head, look::scroll(theme, pob_card::state_view(theme, pace, 0, &state, Message::Card)), None);
            }
        };
        let shown = tested.slot.or(outcome.verdict.best).unwrap_or(0).min(outcome.verdict.slots.len() - 1);
        let current = &outcome.verdict.slots[shown];
        // Entra: o item testado, pelo texto dele (o colado ou o copiado no jogo); sem o texto, o nome e a figura.
        let item = &outcome.comparison.item;
        let icon = look::item_icon(data, &item.name, &item.base, &item.rarity);
        let incoming = match tested.text.as_deref() {
            Some(text) => look::item_box(theme, text, icon),
            None => {
                let name = if item.name.is_empty() { item.base.clone() } else { item.name.clone() };
                let bare = pob::Equipped { name, base: item.base.clone(), rarity: item.rarity.clone(), ..Default::default() };
                let note = tested.from_game.is_some().then(|| dict.t("pob.item.fromGame"));
                look::equipped_box(theme, &bare, icon, note)
            }
        };

        // Sai: o item que a build usa hoje no slot mostrado, com as linhas da build salva. O PoB2 chama o raro e o único
        // de "Título, Base" (`Equipped::is_pob_item`). Se a build mudou desde a conta (outro item no slot), só o nome
        // que o PoB2 deu.
        let slot = pob::slot_name(&current.slot, game);
        let outgoing = match current.replacing.as_deref().filter(|name| !name.is_empty()) {
            Some(name) => {
                let worn = self
                    .summary()
                    .and_then(|build| build.item(&current.slot))
                    .filter(|worn| worn.is_pob_item(name))
                    .cloned()
                    .unwrap_or_else(|| pob::Equipped { name: name.to_owned(), ..Default::default() });
                let art = look::item_icon(data, &worn.name, &worn.base, &worn.rarity);
                look::equipped_box(theme, &worn, art, Some(dict.t("pob.item.wornNote")))
            }
            None => look::inset(
                theme,
                look::say(theme, dict.t("pob.item.emptyOut"), Fs::Md, tk::MUTED)
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center),
            )
            .into(),
        };

        // Lado a lado, para ler valor contra valor sem rolar.
        let side = |label: String, color: Color, content: Element<'a, Message>| {
            column![look::caption(theme, &label, color), content].spacing(theme.px(6.0)).width(Length::Fill)
        };
        let body = row![
            side(dict.t("pob.item.in"), tk::COPPER, incoming),
            side(dict.tp("pob.item.outSlot", &[("slot", &slot)]), tk::MUTED, outgoing),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Start);

        let v = comparator::tab_verdict_view(outcome, shown, false, dict, game, lang);
        let foot = (!v.slots.is_empty()).then(|| {
            let mut pills = Row::new()
                .spacing(theme.px(8.0))
                .align_y(Alignment::Center)
                .push(look::say(theme, v.where_title.clone(), Fs::Sm, tk::MUTED));
            for slot in &v.slots {
                pills = pills.push(slot_pill(theme, slot));
            }
            Element::from(pills.wrap().vertical_spacing(theme.px(8.0)))
        });
        look::frame(theme, head, look::scroll(theme, body), foot)
    }

    /// A coluna do veredito: as abas Veredito e Diferenças, o veredito (a faixa, os alertas, o DPS e o EHP, o que mais
    /// muda) ou a tabela inteira, e o "Buscar upgrade" embaixo.
    fn verdict_column<'a>(&'a self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, pace, game, closes_in, followed, .. } = *scene;
        let lang = dict.lang();
        let ready = self
            .tested
            .as_ref()
            .filter(|_| !self.testing)
            .and_then(|tested| match &tested.result {
                Ok(outcome) if !outcome.verdict.slots.is_empty() => Some((tested, outcome)),
                _ => None,
            });
        let Some((tested, outcome)) = ready else {
            let head = look::column_title(theme, &dict.t("pob.verdict.title"));
            let body: Element<'a, Message> = if self.testing {
                let detail = match closes_in {
                    Some(_) => dict.t("pob.card.loading"),
                    None => dict.tp("pob.card.opening", &[("s", &comparator::OPENING_SECONDS.to_string())]),
                };
                column![
                    look::caption(theme, &dict.t("pob.result.calc"), tk::COPPER),
                    look::say(theme, detail, Fs::Md, tk::TEXT),
                    ornaments::sweep(pace, motion::key(self.serial ^ 0x5a17), theme.px(3.0)),
                ]
                .spacing(theme.px(12.0))
                .into()
            } else {
                look::say(theme, dict.t("pob.verdict.empty"), Fs::Md, tk::MUTED).into()
            };
            return look::frame(theme, head, look::scroll(theme, body), None);
        };
        let shown = tested.slot.or(outcome.verdict.best).unwrap_or(0).min(outcome.verdict.slots.len() - 1);
        let current = &outcome.verdict.slots[shown];
        let all = comparator::tab_verdict_view(outcome, shown, true, dict, game, lang);
        let tabs = vec![
            (dict.t("pob.verdict.title"), Message::Pane(Pane::Verdict)),
            (dict.tp("pob.verdict.changes", &[("n", &all.rows.len().to_string())]), Message::Pane(Pane::Changes)),
        ];
        let head = look::column_tabs(theme, pace, tabs, usize::from(tested.pane == Pane::Changes));
        let body: Element<'a, Message> = match tested.pane {
            Pane::Changes => {
                if all.rows.is_empty() {
                    look::say(theme, dict.t("pob.verdict.noChanges"), Fs::Md, tk::MUTED).into()
                } else {
                    changes_table(theme, dict, &all)
                }
            }
            Pane::Verdict => {
                let v = comparator::tab_verdict_view(outcome, shown, false, dict, game, lang);
                verdict_pane(theme, dict, outcome, shown, &v)
            }
        };
        let foot = column![
            widgets::wide_btn(
                theme,
                Icon::Search,
                dict.tp("pob.test.upgrade", &[("slot", &pob::slot_name(&current.slot, game))]),
                Some(Message::Upgrade(current.slot.clone())),
                false,
            ),
        ]
        .spacing(theme.px(8.0));
        // O item da build seguida neste slot, na etapa dela.
        let foot = foot.push(followed.then(|| {
            let label = dict.tp("pob.verdict.toStage", &[("slot", &pob::slot_name(&current.slot, game))]);
            widgets::accent_link(theme, label, Message::Stage(current.slot.clone()))
        }));
        let foot = foot.push(look::say(theme, comparator::tab_stamp(outcome, dict), Fs::Xs, tk::MUTED));
        look::frame(theme, head, look::scroll(theme, body), Some(foot.into()))
    }

    /// O meio antes da primeira comparação: o que o Comparar faz com a build e os caminhos de um item até aqui.
    fn empty_result<'a>(&self, scene: &View<'a>) -> Element<'a, Message> {
        let View { theme, dict, game, key, data, followed, .. } = *scene;
        let build = self.build_name().unwrap_or_default();
        let way = |mark: Element<'a, Message>, title: String, body: String| -> Element<'a, Message> {
            let words = column![look::say(theme, title, Fs::Md, tk::TITLE), look::say(theme, body, Fs::Sm, tk::TEXT_2)]
                .spacing(theme.px(2.0))
                .width(Length::Fill);
            look::inset(theme, row![container(mark).width(Length::Fixed(theme.px(64.0))), words].spacing(theme.px(12.0)).align_y(Alignment::Center)).into()
        };
        let cap = |label: &str| Element::from(widgets::keycap(theme, label.to_owned(), Fs::Sm, true));
        let arrow = || widgets::glyph(theme, Icon::ChevronRight, theme.px(16.0), tk::COPPER);
        let mut ways = Column::new().spacing(theme.px(8.0));
        ways = ways.push(if key.is_empty() {
            way(arrow(), dict.t("pob.ways.game"), dict.t("pob.ways.game.nokey"))
        } else {
            way(cap(key), dict.t("pob.ways.game"), dict.t("pob.ways.game.d"))
        });
        ways = ways.push(way(cap("Ctrl+C"), dict.t("pob.ways.paste"), dict.t("pob.ways.paste.d")));
        if followed {
            ways = ways.push(way(arrow(), dict.t("pob.ways.stages"), dict.t("pob.ways.stages.d")));
        }
        ways = ways.push(way(arrow(), dict.t("pob.ways.search"), dict.t("pob.ways.search.d")));
        let mut page = column![
            look::heading(theme, dict.t("pob.result.empty"), Fs::Lg),
            look::say(theme, dict.tp("pob.ways.intro", &[("build", &build)]), Fs::Md, tk::TEXT_2),
            ways,
        ]
        .spacing(theme.px(12.0))
        .max_width(theme.px(560.0));
        let skill = self.current_skill().zip(self.summary()).and_then(|(main, build)| build.skills.group(main));
        if let Some(group) = skill {
            let name = skill_name(data, game, dict, group.name(), group.index);
            page = page.push(look::say(theme, dict.tp("pob.ways.skill", &[("skill", &name)]), Fs::Sm, tk::MUTED));
        }
        container(page).width(Length::Fill).center_x(Length::Fill).into()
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
    /// Há build seguida: o veredito leva ao slot dela nas Etapas.
    pub followed: bool,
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
    let tested = comparator::is_tested(install.version.as_deref());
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

/// Os números da build: o dano e o EHP no cobre, o resto na cor dos títulos. O DPS da habilidade escolhida no Guia vem
/// com reticências enquanto o PoB2 calcula, e com um traço se a conta falhou. Entram os que couberem em `width`, do mais
/// importante para o menos (pelo menos um).
fn stat_numbers<'a>(theme: Theme, dict: Dictionary, lang: UiLang, build: &BuildSummary, dps: LiveDps, width: f32) -> Element<'a, Message> {
    let stat = |label: String, value: String, color: Color| (label, value, color);
    let mut stats: Vec<(String, String, Color)> = Vec::new();
    match dps {
        LiveDps::Known => {
            for dps in build.dps() {
                let label = dict.t(if dps.minion { "pob.stat.minionDps" } else { "pob.stat.dps" });
                stats.push(stat(label, pob::whole(dps.value, lang), tk::COPPER_2));
            }
        }
        LiveDps::Pending => stats.push(stat(dict.t("pob.stat.dps"), "…".to_owned(), tk::MUTED)),
        LiveDps::Failed => stats.push(stat(dict.t("pob.stat.dps"), "—".to_owned(), tk::MUTED)),
    }
    if let Some(ehp) = build.player("TotalEHP") {
        stats.push(stat(dict.t("pob.stat.ehp"), pob::whole(ehp, lang), tk::COPPER_2));
    }
    // A Mana por último: é a primeira a sair quando a faixa aperta.
    for (key, label) in [("Life", "pob.stat.life"), ("EnergyShield", "pob.stat.es"), ("Spirit", "pob.stat.spirit"), ("Mana", "pob.stat.mana")] {
        if let Some(value) = build.player(key) {
            stats.push(stat(dict.t(label), pob::whole(value, lang), tk::TITLE));
        }
    }
    let wide = |text: &str, size: Fs| text.chars().count() as f32 * theme.fs(size) * LETTER_EM;
    let mut left = width;
    let mut line = Row::new().spacing(theme.px(STAT_GAP));
    for (index, (label, value, color)) in stats.into_iter().enumerate() {
        left -= wide(&label, Fs::Sm).max(wide(&value, Fs::Lg));
        if index > 0 && left < 0.0 {
            break;
        }
        left -= theme.px(STAT_GAP);
        line = line.push(column![
            look::say(theme, label, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
            look::say(theme, value, Fs::Lg, color).wrapping(text::Wrapping::None),
        ]);
    }
    line.into()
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
    detail.push(comparator::clock(recent.at));
    let mut line = Row::new()
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center)
        .push(look::picture(theme, look::item_icon(data, &item.name, &item.base, &item.rarity), 32.0))
        .push(
            column![
                look::say(theme, widgets::ellipsis(&name, 22), Fs::Md, tk::TEXT).wrapping(text::Wrapping::None),
                look::say(theme, detail.join(" · "), Fs::Xs, tk::MUTED),
            ]
            .spacing(theme.px(1.0))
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
            container(a).width(Length::Fill),
            container(b).align_x(iced::alignment::Horizontal::Right),
            container(c).width(Length::Fixed(theme.px(58.0))).align_x(iced::alignment::Horizontal::Right),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center)
    };
    let cell = Padding::from([theme.px(7.0), theme.px(4.0)]);
    let mut table = Column::new()
        .push(
            container(cols(
                look::caption(theme, &v.changes_title, tk::MUTED),
                look::say(theme, dict.t("pob.result.beforeAfter"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None).into(),
                look::say(theme, dict.t("pob.result.diff"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None).into(),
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
                look::say(theme, format!("{} → {}", change.before, change.after), Fs::Md, tk::TEXT)
                    .wrapping(text::Wrapping::None)
                    .into(),
                look::say(theme, change.delta.clone(), Fs::Md, pob_card::color(change.tone)).wrapping(text::Wrapping::None).into(),
            ))
            .padding(cell),
        );
        if index + 1 < v.rows.len() {
            table = table.push(widgets::hairline(tk::LINE));
        }
    }
    table.into()
}

/// O DPS da faixa com a habilidade escolhida no Guia: já calculado (ou o da build salva), calculando, ou a conta falhou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LiveDps {
    Known,
    Pending,
    Failed,
}

/// O lado direito da faixa da build, em pixels do desenho: a build das contas com o "Trocar", o botão da habilidade
/// principal e o espaço entre eles.
const APART: f32 = 232.0;
const SKILL_WIDTH: f32 = 214.0;
const FIGURE_GAP: f32 = 24.0;
/// O espaço entre dois números.
const STAT_GAP: f32 = 22.0;
/// A largura média de uma letra da EB Garamond, em fração da altura: a conta de quantos números cabem na faixa.
const LETTER_EM: f32 = 0.5;

/// Quantas builds o painel "As contas pedem uma build do PoB2" mostra; as outras, pelo filtro.
const CHOICES: usize = 6;

/// O nome de uma habilidade no idioma do jogo: o PoB2 grava em inglês, o PoE2DB dá o português. O grupo sem nome
/// (sem gema ativa e sem rótulo) vira "Grupo N".
pub(super) fn skill_name(data: &GameData, game: GameNames, dict: Dictionary, english: &str, index: u32) -> String {
    if english.is_empty() {
        return dict.tp("pob.skill.group", &[("n", &index.to_string())]);
    }
    match game {
        GameNames::Pt => data.pt_name(english, Some(NameKind::Bases)).unwrap_or(english).to_owned(),
        GameNames::En => english.to_owned(),
    }
}

/// Os conjuntos de armas da build em que o grupo é usado: `I`, `II`.
pub(super) fn set_numerals(build: &BuildSummary, group: &pob::skills::SkillGroup) -> Vec<&'static str> {
    build.weapon_sets().filter(|set| group.uses_set(*set)).map(pob::set_numeral).collect()
}

/// A figura do item colado, pelo cabeçalho do texto (em inglês; o colado em português fica sem figura).
fn pasted_art(data: &GameData, item_text: &str) -> Option<iced::widget::image::Handle> {
    let head = gde_core::pob::upgrade::ItemHead::read(item_text);
    look::item_icon(data, &head.name, head.base.as_deref().unwrap_or_default(), &head.rarity)
}

/// O veredito na coluna da direita: a faixa na cor dele, os alertas, o DPS e o EHP em destaque, o que mais muda e o
/// "Todas as diferenças", que abre a outra aba.
fn verdict_pane<'a>(theme: Theme, dict: Dictionary, outcome: &Outcome, shown: usize, v: &VerdictView) -> Element<'a, Message> {
    let lang = dict.lang();
    let tone = pob_card::color(v.tone);
    let mut out = Column::new().spacing(theme.px(14.0)).push(pob_card::tinted(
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
            let mut value = Row::new().spacing(theme.px(6.0)).align_y(Alignment::Center);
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
                        look::say(theme, head.span, Fs::Xs, tk::MUTED),
                    ]
                    .spacing(theme.px(2.0)),
                )
                .width(Length::FillPortion(1)),
            );
        }
        out = out.push(tiles);
    }
    if !v.rows.is_empty() {
        out = out.push(changes_table(theme, dict, v));
    }
    if let Some(more) = &v.more {
        out = out.push(widgets::accent_link(theme, more.clone(), Message::Pane(Pane::Changes)));
    }
    for note in &v.notes {
        out = out.push(look::say(theme, note.clone(), Fs::Xs, tk::MUTED));
    }
    out.into()
}

/// "hoje, 21:40" ou "08/12, 21:40".
pub(crate) fn when(ms: i64, dict: Dictionary) -> String {
    let time = comparator::clock(ms);
    if same_day(ms) {
        dict.tp("pob.when.today", &[("time", &time)])
    } else {
        let day = gde_platform::local_time::local(ms).short(dict.lang());
        dict.tp("pob.when.day", &[("day", &day), ("time", &time)])
    }
}

/// A data curta da lista de builds: "hoje" ou "08/12".
pub(crate) fn day(ms: i64, dict: Dictionary, lang: UiLang) -> String {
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
            text: String::new(),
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

    const LACAIOS: &str = r#"<PathOfBuilding2><Build level="96" className="Witch" ascendClassName="Infernalist" mainSocketGroup="1">
        <PlayerStat stat="Life" value="1854"/><PlayerStat stat="CombinedDPS" value="0"/>
        <MinionStat stat="CombinedDPS" value="19326.6"/></Build>
        <Skills activeSkillSet="1"><SkillSet id="1">
          <Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Raise Zombie" gemId="Metadata/Items/Gems/SkillGemRaiseZombie"/></Skill>
          <Skill mainActiveSkill="1" enabled="true"><Gem nameSpec="Fireball" gemId="Metadata/Items/Gems/SkillGemFireball"/></Skill>
          <Skill enabled="false"><Gem nameSpec="Flame Wall" gemId="Metadata/Items/Gems/SkillGemFlameWall"/></Skill>
        </SkillSet></Skills></PathOfBuilding2>"#;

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

    /// Abrir a aba de novo com a mesma build, sem mudança, não relê o XML; salva de novo no PoB2 (outra data), relê.
    #[test]
    fn procurar_de_novo_sem_mudanca_nao_rele_a_build() {
        let (_mesa, onde) = pob_falso("rele");
        let mut state = State::default();
        let achados = pob_paths::find_installs_in(std::slice::from_ref(&onde));
        state.scan_with(achados.clone());
        assert!(matches!(state.summary, Some(Ok(_))));
        let escolhida = state.chosen.clone().unwrap();
        let data = fs::metadata(&escolhida).unwrap().modified().unwrap();
        // O texto muda por baixo, com a mesma data: o resumo é o guardado.
        fs::write(&escolhida, "<PathOfBuilding2><Build").unwrap();
        fs::File::options().write(true).open(&escolhida).unwrap().set_modified(data).unwrap();
        state.scan_with(achados.clone());
        assert!(matches!(state.summary, Some(Ok(_))), "mesma data: não releu");
        // Salva de novo (outra data): relê.
        fs::File::options().write(true).open(&escolhida).unwrap().set_modified(data + Duration::from_secs(5)).unwrap();
        state.scan_with(achados.clone());
        assert_eq!(state.summary, Some(Err(Problem::Parse(BuildError::NotXml))));
        // O erro não fica guardado: o arquivo consertado com a mesma data é lido de novo na próxima procura.
        fs::write(&escolhida, LACAIOS).unwrap();
        fs::File::options().write(true).open(&escolhida).unwrap().set_modified(data + Duration::from_secs(5)).unwrap();
        state.scan_with(achados);
        assert!(matches!(state.summary, Some(Ok(_))), "o erro foi tentado de novo");
    }

    /// Escolher de novo a mesma build, salva no PoB2 depois da última procura, relê: a data é a do arquivo, e não a da
    /// lista (que ainda tem a de antes).
    #[test]
    fn escolher_de_novo_a_mesma_build_salva_no_pob2_rele() {
        let (_mesa, onde) = pob_falso("mesma-de-novo");
        let mut state = State::default();
        state.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        assert!(matches!(state.summary, Some(Ok(_))));
        let escolhida = state.chosen.clone().unwrap();
        let data = fs::metadata(&escolhida).unwrap().modified().unwrap();
        fs::write(&escolhida, "<PathOfBuilding2><Build").unwrap();
        fs::File::options().write(true).open(&escolhida).unwrap().set_modified(data + Duration::from_secs(5)).unwrap();
        state.update(Message::PickBuild(escolhida), &mut config::Pob::default());
        assert_eq!(state.summary, Some(Err(Problem::Parse(BuildError::NotXml))));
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
                    let view = View { theme: Theme::default(), dict, pace: Pace::STILL, game: GameNames::En, key, closes_in, data: &data, followed: closes_in.is_some() };
                    let _ = state.view(view);
                    let _ = state.figures(Theme::default(), dict, GameNames::Pt, &data, 700.0);
                    let _ = state.choices(Theme::default(), dict);
                    let _ = state.installs_choice(Theme::default(), dict);
                    let _ = state.foot(Theme::default(), dict, closes_in);
                    let _ = state.popover(Theme::default(), dict, GameNames::Pt, &data);
                    let _ = state.welcome(Theme::default(), dict);
                }
            }
        }
        // Uma build que não abre continua escolhida: a faixa mostra o problema dela e o "Trocar build".
        assert!(!nada.ready() && estragada.ready() && cheia.ready());
        assert!(matches!(estragada.summary, Some(Err(_))));
        let chaves = [
            "nav.pob", "pob.title", "pob.install.tested", "pob.install.untested", "pob.folder.other",
            "pob.build.using", "pob.build.note", "pob.test.title", "pob.test.run", "pob.test.upgrade", "pob.install.rescan",
            "pob.install.download", "pob.install.download.windows", "pob.install.version", "pob.install.noVersion",
            "pob.install.builds", "pob.kind.flatpak", "pob.kind.rusty", "pob.kind.official",
            "pob.builds.none", "pob.builds.all", "pob.builds.fewer", "pob.summary.level", "pob.summary.unreadable",
            "pob.summary.notPob", "pob.summary.tooBig", "pob.stat.life", "pob.stat.es", "pob.stat.mana", "pob.stat.spirit",
            "pob.stat.ehp", "pob.stat.dps", "pob.stat.minionDps", "pob.res.title", "pob.res.fire", "pob.res.cold",
            "pob.res.lightning", "pob.res.chaos", "pob.res.max", "pob.res.missing", "pob.kind.chosen", "pob.folder.title",
            "pob.folder.ph", "pob.folder.auto", "pob.folder.hint", "pob.folder.relative", "pob.folder.notFound",
            "pob.folder.notPob", "pob.folder.broken", "tools.save", "pob.strip.pob", "pob.strip.pobBare", "pob.strip.open", "pob.strip.closed",
            "pob.when.today", "pob.when.day", "pob.when.todayShort", "pob.picker.count.1", "pob.picker.count.n",
            "pob.picker.filter", "pob.picker.nothing", "pob.start.eyebrow", "pob.start.noPob", "pob.start.noBuild",
            "pob.start.intro", "pob.start.done", "pob.start.now", "pob.start.install", "pob.start.install.d",
            "pob.start.install.d.windows", "pob.start.found", "pob.start.save", "pob.start.save.d", "pob.start.save.empty",
            "pob.start.back", "pob.start.back.d", "pob.start.back.again", "pob.start.folder", "pob.about.title",
            "pob.about.compare", "pob.about.upgrade", "pob.about.note", "pob.tab.compare", "pob.tab.upgrade",
            "pob.test.how", "pob.test.how.nokey", "pob.test.paste", "pob.test.pasteRun", "pob.test.showText", "pob.test.clear",
            "pob.recent.title", "pob.recent.note", "pob.recent.pasted", "pob.recent.game", "pob.recent.gameKey",
            "pob.result.when", "pob.result.pasted", "pob.result.calc", "pob.result.empty",
            "pob.apart.with", "pob.apart.change", "pob.apart.title", "pob.apart.use", "pob.test.aim", "pob.test.unaim", "pob.recent.empty",
            "pob.ways.intro", "pob.ways.game", "pob.ways.game.d", "pob.ways.game.nokey", "pob.ways.paste", "pob.ways.paste.d",
            "pob.ways.stages", "pob.ways.stages.d", "pob.ways.search", "pob.ways.search.d", "pob.ways.skill", "pob.verdict.toStage",
            "pob.result.beforeAfter",
            "pob.result.diff", "pob.result.stamp", "pob.card.loading", "pob.card.opening", "pob.card.emptySlot",
            "pob.card.noSlot", "pob.item.title", "pob.item.fromGame", "pob.item.in", "pob.item.outSlot", "pob.item.wornNote", "pob.item.emptyOut",
            "pob.verdict.title",
            "pob.verdict.changes", "pob.verdict.noChanges", "pob.verdict.empty", "pob.skill.title", "pob.skill.count.1",
            "pob.skill.count.n", "pob.skill.group", "pob.skill.intro", "pob.skill.saved", "pob.skill.note", "pob.skill.calc",
            "pob.skill.failed", "pob.skill.reset", "pob.skill.inUse", "pob.skill.dps", "pob.skill.minionDps",
            "pob.skill.noDamage", "pob.skill.off", "pob.skill.none", "pob.skill.granted",
        ];
        for lang in UiLang::ALL {
            for chave in chaves {
                assert!(Dictionary::new(lang).has(chave), "{lang:?}: {chave}");
            }
        }
    }

    #[test]
    fn a_habilidade_escolhida_fica_por_build_e_pede_o_dps_ao_pob2_uma_vez() {
        let (_mesa, onde) = pob_falso("habilidade");
        let mut config = config::Pob::default();
        let mut state = State::default();
        state.scan_with(pob_paths::find_installs_in(std::slice::from_ref(&onde)));
        // O caminho como a lista de builds o escreve (com a barra do sistema): é a chave da escolha na config.
        let build = state.chosen.clone().expect("a mais recente");
        assert_eq!(build, onde.builds.join("minions/infernalista.xml"));
        assert_eq!((state.main_skill(), state.current_skill()), (None, Some(1)), "a que o PoB2 gravou");
        assert!(state.take_engine_jobs().is_empty(), "nada a pedir com a lista fechada e sem escolha");

        // A lista aberta pede o DPS de cada habilidade, uma vez só.
        state.update(Message::SkillMenu, &mut config);
        let jobs = state.take_engine_jobs();
        assert!(matches!(jobs.as_slice(), [EngineJob::Skills { main: None, .. }]), "{jobs:?}");
        assert!(state.take_engine_jobs().is_empty(), "o pedido não se repete");
        let data = GameData::load().expect("os dados embutidos abrem");
        let dict = Dictionary::new(UiLang::PtBr);
        assert!(state.popover(Theme::default(), dict, GameNames::Pt, &data).is_some(), "calculando");
        let resposta = vec![
            SkillDps { index: 1, name: "Raise Zombie".into(), dps: Some(19_326.6), minion: true },
            SkillDps { index: 2, name: "Fireball".into(), dps: Some(8_000.0), minion: false },
            SkillDps { index: 3, name: "Flame Wall".into(), dps: None, minion: false },
        ];
        // A resposta de outra build não entra.
        state.update(Message::SkillsLoaded(onde.builds.join("antiga.xml"), Ok(resposta.clone())), &mut config);
        assert!(state.skills.as_ref().is_some_and(|load| load.result.is_none()));
        state.update(Message::SkillsLoaded(build.clone(), Ok(resposta)), &mut config);
        assert!(state.skills.as_ref().is_some_and(|load| load.result.is_some()));
        assert!(state.popover(Theme::default(), dict, GameNames::Pt, &data).is_some(), "com os números");

        // Escolher a outra grava na config (por build) e pede o DPS dela para a faixa.
        let Action::SaveConfig = state.update(Message::PickSkill(Some(2)), &mut config) else { panic!("grava") };
        assert!(!state.skill_menu, "a lista fecha");
        assert_eq!(config.main_skill(&build.to_string_lossy()), Some(2));
        assert_eq!(state.main_skill(), Some(2));
        let jobs = state.take_engine_jobs();
        assert!(matches!(jobs.as_slice(), [EngineJob::Numbers { main: 2, .. }]), "{jobs:?}");
        assert!(state.take_engine_jobs().is_empty());
        let (_, dps) = state.shown_summary().expect("resumo");
        assert_eq!(dps, LiveDps::Pending, "o DPS da faixa espera o PoB2");
        let numeros = BuildSummary::from_stats("Witch", "Infernalist", 96, &numeros(&[("CombinedDPS", 8_000.0)]));
        state.update(Message::NumbersLoaded(build.clone(), 2, Ok(numeros)), &mut config);
        let (shown, dps) = state.shown_summary().expect("resumo");
        assert_eq!(dps, LiveDps::Known);
        assert_eq!(shown.dps().first().map(|dps| (dps.value, dps.minion)), Some((8_000.0, false)));
        assert_eq!(shown.player("Life"), Some(1854.0), "o resto continua o da build salva");

        // O grupo desligado no PoB2 não vale; escolher a gravada no PoB2 tira a escolha da config.
        state.update(Message::PickSkill(Some(3)), &mut config);
        assert_eq!(state.main_skill(), None, "desligada no PoB2");
        state.update(Message::PickSkill(Some(2)), &mut config);
        let Action::SaveConfig = state.update(Message::PickSkill(None), &mut config) else { panic!("grava") };
        assert!(config.main_skills.is_empty());
        assert_eq!(state.current_skill(), Some(1));
        let (shown, dps) = state.shown_summary().expect("resumo");
        assert!(dps == LiveDps::Known && shown.dps()[0].minion);

        // Voltar à mesma escolha usa a conta já feita (a build salva é a mesma).
        state.update(Message::PickSkill(Some(2)), &mut config);
        assert!(state.take_engine_jobs().is_empty());
        // A conta que falhou vira um traço na faixa e sai de novo quando o jogador escolhe outra vez.
        state.live = None;
        assert_eq!(state.take_engine_jobs().len(), 1);
        let falhou = gde_pob::Failure::new(gde_pob::Code::WorkerDied, "teste");
        state.update(Message::NumbersLoaded(build.clone(), 2, Err(falhou)), &mut config);
        assert_eq!(state.shown_summary().map(|(_, dps)| dps), Some(LiveDps::Failed));
        assert!(state.take_engine_jobs().is_empty(), "sem repetir sozinho a cada pulso");
        state.update(Message::PickSkill(Some(2)), &mut config);
        assert_eq!(state.take_engine_jobs().len(), 1, "de novo, pela escolha");
    }

    #[test]
    fn colar_e_comparar_le_e_compara_de_uma_vez() {
        let mut config = config::Pob::default();
        let mut state = State::default();
        assert_eq!(state.update(Message::PasteRun, &mut config), Action::Paste);
        let texto = "Item Class: Rings\nRarity: Rare\nGloom Band\nRuby Ring\n--------\nItem Level: 81";
        assert_eq!(state.update(Message::Pasted(Some(texto.into())), &mut config), Action::Compare(texto.into()));
        assert!(state.testing && state.running_text.as_deref() == Some(texto));
        // O Colar do campo de texto só cola.
        let mut state = State::default();
        assert_eq!(state.update(Message::Pasted(Some(texto.into())), &mut config), Action::None);
        assert!(!state.testing && state.test.text().contains("Gloom Band"));
        // A área de transferência vazia não compara nada.
        state.update(Message::PasteRun, &mut config);
        assert_eq!(state.update(Message::Pasted(Some("  ".into())), &mut config), Action::None);
    }

    #[test]
    fn o_item_do_jogo_aparece_com_o_texto_copiado() {
        let mut config = config::Pob::default();
        let mut state = State::default();
        let copiado = "Item Class: Rings\nRarity: Rare\nGloom Band\nRuby Ring\n--------\nItem Level: 81\n--------\n+40 to maximum Life";
        let do_jogo = Outcome { text: copiado.into(), ..resultado("Gloom Band") };
        state.show(Ok(do_jogo), Some(1_700_000_000_000));
        assert_eq!(state.tested.as_ref().and_then(|t| t.text.as_deref()), Some(copiado), "o card manda o texto junto");
        assert_eq!(state.history[0].text.as_deref(), Some(copiado), "e o histórico o guarda, para voltar a ele");
        // O colado continua sendo o que foi ao PoB2, mesmo que a resposta traga outro texto.
        let colado = "Item Class: Rings\nRarity: Rare\nVile Loop\nSapphire Ring";
        state.update(Message::PasteRun, &mut config);
        state.update(Message::Pasted(Some(colado.into())), &mut config);
        state.show(Ok(Outcome { text: "outro".into(), ..resultado("Vile Loop") }), None);
        assert_eq!(state.tested.as_ref().and_then(|t| t.text.as_deref()), Some(colado));
        // Sem texto nenhum (um motor antigo), fica o nome e a figura.
        state.show(Ok(resultado("Sem Texto")), Some(1_700_000_000_000));
        assert_eq!(state.tested.as_ref().and_then(|t| t.text.as_deref()), None);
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
