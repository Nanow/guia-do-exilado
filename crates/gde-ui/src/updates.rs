//! O atualizador na interface: o estado, as mensagens, a faixa de aviso debaixo do cabeçalho, o selo do cabeçalho e o
//! cartão de Configurações → Sobre.
//!
//! O trabalho é do `gde_net::updater`; aqui fica a ordem das coisas (parado → verificando → disponível → baixando →
//! pronto, ou erro) e o desenho. A raiz guarda um [`State`], embrulha as [`Message`] e atende o [`Action`]: rodar a
//! tarefa, guardar na config a versão que o jogador deixou para depois e, no fim, sair para o app novo (o AppImage ou o
//! `.exe`) abrir no lugar.
//!
//! Como no app em Electron: verifica ao abrir (8 s depois) e a cada 6 horas, quando `updates.autoCheck` está ligado.
//!
//! **O aviso** (desde 28/12/2026; até ali era um texto pequeno na barra de estado): a versão nova abre a faixa
//! ([`State::banner`]) entre o cabeçalho e o conteúdo, em todas as abas. O "Depois" a recolhe no selo
//! ([`State::seal`]) do cabeçalho, e ela só abre sozinha de novo quando sair outra versão. Por cima do jogo, nada.

use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{column, container, row, text, tooltip, Column, Row, Space};
use iced::{Alignment, Element, Length, Padding, Task};

use gde_core::{Dictionary, UiLang};
use gde_net::updater::{Install, PackageKind, Release, UpdateError, Updater};

use crate::motion::{self, Pace};
use crate::net_text;
use crate::ornaments;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, DotState, Icon};

/// Quanto esperar depois de abrir para a primeira verificação.
pub const FIRST_CHECK: Duration = Duration::from_secs(8);
/// De quanto em quanto tempo verificar de novo.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

/// O recuo do texto da faixa, em pixels do desenho: depois do estandarte, na linha do nome do app no cabeçalho.
const BANNER_LEFT: f32 = crate::shell::PAGE_LEFT + 66.0;
/// Quantas letras das novidades a faixa e o cartão mostram.
const NEWS: usize = 480;

/// Onde o atualizador está.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    /// Verificado: esta é a mais nova.
    UpToDate,
    /// Há versão nova.
    Available(Release),
    /// Baixando (fração de 0 a 1).
    Downloading(Release, f32),
    /// O app novo já está no lugar: falta reabrir.
    Ready(Release),
    Failed(UpdateError),
}

/// O que a faixa e o selo têm a dizer agora.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Notice<'a> {
    /// Há versão nova, esperando o jogador.
    Available(&'a Release),
    /// Baixando (fração de 0 a 1).
    Downloading(&'a Release, f32),
    /// Instalada: falta reabrir.
    Ready(&'a Release),
    /// A instalação falhou.
    Failed(&'a Release, &'a UpdateError),
}

impl<'a> Notice<'a> {
    /// A versão de que o aviso fala.
    pub fn release(self) -> &'a Release {
        match self {
            Self::Available(release) | Self::Downloading(release, _) | Self::Ready(release) | Self::Failed(release, _) => {
                release
            }
        }
    }

    /// A etapa, para a entrada da faixa tocar de novo quando ela muda (e não a cada pedaço do download).
    fn stage(self) -> u8 {
        match self {
            Self::Available(_) => 0,
            Self::Downloading(..) => 1,
            Self::Ready(_) => 2,
            Self::Failed(..) => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Verificar agora (botão, a partida e o relógio de 6 h).
    Check,
    Checked(Result<Option<Release>, UpdateError>),
    /// Baixar e trocar o AppImage ou o `.exe`: o "Atualizar agora" e o "Tentar de novo".
    Install,
    Progress(f32),
    Installed(Result<std::path::PathBuf, UpdateError>),
    /// Fechar e abrir o app novo.
    Restart,
    /// "Depois": recolhe a faixa no selo do cabeçalho.
    Later,
    /// O selo, ou o item da bandeja: a faixa volta.
    Reopen,
    /// Abre e fecha as novidades na faixa.
    Notes,
}

/// O que o atualizador não resolve sozinho.
pub enum Action {
    None,
    /// Rodar esta tarefa (o pedido à rede ou o download).
    Run(Task<Message>),
    /// O app novo vai abrir quando este processo acabar: a raiz sai.
    Quit,
    /// O jogador deixou esta versão para depois: a raiz guarda na config (`updates.dismissedVersion`).
    Remember(String),
}

pub struct State {
    phase: Phase,
    updater: Arc<Updater>,
    /// Onde o app novo ficou, para reabrir.
    installed: Option<std::path::PathBuf>,
    /// Quando chegou o último pedaço de progresso (a tela não precisa de mais que 4 por segundo).
    last_progress: Option<Instant>,
    /// O erro foi ao instalar (e não ao verificar): muda a frase.
    failed_install: bool,
    /// A última versão nova que a verificação achou. Fica enquanto outra verificação corre ou falha: sem isto o aviso
    /// sumiria e voltaria a cada 6 horas, empurrando a tela.
    offer: Option<Release>,
    /// A faixa está recolhida no selo do cabeçalho (o "Depois").
    later: bool,
    /// A versão que o jogador deixou para depois, nesta abertura ou numa anterior. Vazio = nenhuma.
    dismissed: String,
    /// As novidades estão abertas na faixa.
    notes_open: bool,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").field("phase", &self.phase).field("later", &self.later).finish_non_exhaustive()
    }
}

impl State {
    pub fn new(updater: Updater) -> Self {
        Self {
            phase: Phase::Idle,
            updater: Arc::new(updater),
            installed: None,
            last_progress: None,
            failed_install: false,
            offer: None,
            later: false,
            dismissed: String::new(),
            notes_open: false,
        }
    }

    /// Com a versão que o jogador deixou para depois numa abertura anterior (a `updates.dismissedVersion` da config):
    /// essa já chega recolhida no selo.
    #[must_use]
    pub fn remembering(mut self, dismissed: &str) -> Self {
        dismissed.clone_into(&mut self.dismissed);
        self
    }

    /// O atualizador de mentira do modo captura, sem rede. `GDE_UPDATE=<versão>` põe essa versão como nova;
    /// `GDE_UPDATE_PHASE` escolhe a fase (`available`, o padrão; `notes`, com as novidades abertas; `downloading`;
    /// `ready`; `failed`), `GDE_UPDATE_LATER=1` recolhe a faixa no selo, `GDE_UPDATE_NOTES=<arquivo>` dá as notas e
    /// `GDE_UPDATE_INSTALL=package` (ou `loose`) desenha o aviso de quem não se atualiza sozinho. `None` sem a
    /// `GDE_UPDATE`. Só servem ao modo captura, como a `GDE_TAB`.
    pub fn posed(current: &str) -> Option<Self> {
        let var = |name: &str| std::env::var(name).unwrap_or_default();
        let version = Some(var("GDE_UPDATE")).filter(|version| !version.is_empty())?;
        let notes = std::env::var_os("GDE_UPDATE_NOTES")
            .and_then(|file| std::fs::read_to_string(file).ok())
            .unwrap_or_default();
        let install = match var("GDE_UPDATE_INSTALL").as_str() {
            "package" => Install::Package(PackageKind::Deb),
            "loose" => Install::Loose,
            _ if cfg!(windows) => Install::Portable(std::path::PathBuf::new()),
            _ => Install::AppImage(std::path::PathBuf::new()),
        };
        let release = Release { version, notes, assets: vec![] };
        let mut state = Self::new(Updater::with_transport(Box::new(gde_net::NoNetwork), current, install));
        let phase = var("GDE_UPDATE_PHASE");
        state.offer = Some(release.clone());
        state.notes_open = phase == "notes";
        state.later = var("GDE_UPDATE_LATER") == "1";
        state.failed_install = phase == "failed";
        state.phase = match phase.as_str() {
            "downloading" => Phase::Downloading(release, 0.42),
            "ready" => Phase::Ready(release),
            "failed" => Phase::Failed(UpdateError::Disk),
            _ => Phase::Available(release),
        };
        Some(state)
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn install(&self) -> &Install {
        self.updater.install()
    }

    /// O que há para avisar. Enquanto uma verificação nova corre (ou falha), a versão já achada continua valendo.
    pub fn notice(&self) -> Option<Notice<'_>> {
        match &self.phase {
            Phase::Downloading(release, done) => Some(Notice::Downloading(release, *done)),
            Phase::Ready(release) => Some(Notice::Ready(release)),
            Phase::Failed(err) if self.failed_install => self.offer.as_ref().map(|release| Notice::Failed(release, err)),
            Phase::Available(_) | Phase::Checking | Phase::Failed(_) => self.offer.as_ref().map(Notice::Available),
            Phase::Idle | Phase::UpToDate => None,
        }
    }

    /// A versão nova, quando há (para o ícone da bandeja).
    pub fn newer(&self) -> Option<&str> {
        self.notice().map(|notice| notice.release().version.as_str())
    }

    /// A faixa está recolhida no selo.
    pub fn later(&self) -> bool {
        self.later
    }

    fn busy(&self) -> bool {
        matches!(self.phase, Phase::Checking | Phase::Downloading(..))
    }

    pub fn update(&mut self, message: Message) -> Action {
        match message {
            Message::Check => {
                // Baixando ou já pronto: verificar de novo não ajuda.
                if self.busy() || matches!(self.phase, Phase::Ready(_)) {
                    return Action::None;
                }
                self.phase = Phase::Checking;
                let updater = Arc::clone(&self.updater);
                Action::Run(crate::net_task::blocking(move || updater.check(), |result| {
                    Message::Checked(result.unwrap_or_else(|| Err(UpdateError::Net(lost()))))
                }))
            }
            Message::Checked(result) => {
                self.failed_install = false;
                self.phase = match result {
                    Ok(Some(release)) => {
                        // Versão que ainda não tinha aparecido: a faixa abre, a não ser que o jogador já a tenha deixado
                        // para depois. A mesma de antes fica como ele deixou.
                        if self.offer.as_ref().is_none_or(|known| known.version != release.version) {
                            self.later = self.dismissed == release.version;
                            self.notes_open = false;
                        }
                        self.offer = Some(release.clone());
                        Phase::Available(release)
                    }
                    Ok(None) => {
                        self.offer = None;
                        Phase::UpToDate
                    }
                    Err(err) => Phase::Failed(err),
                };
                Action::None
            }
            Message::Install => {
                if self.busy() || matches!(self.phase, Phase::Ready(_)) {
                    return Action::None;
                }
                // A versão oferecida, e não a fase: assim o "Tentar de novo" sai de uma instalação que falhou.
                let Some(release) = self.offer.clone() else { return Action::None };
                // Confere antes de começar: pacote, binário solto, Release sem o arquivo deste sistema ou sem SHA-256.
                if let Err(err) = self.updater.asset(&release) {
                    self.failed_install = true;
                    self.phase = Phase::Failed(err);
                    return Action::None;
                }
                self.failed_install = false;
                self.phase = Phase::Downloading(release.clone(), 0.0);
                Action::Run(download(Arc::clone(&self.updater), release))
            }
            Message::Progress(fraction) => {
                if let Phase::Downloading(_, done) = &mut self.phase {
                    *done = fraction.clamp(0.0, 1.0);
                }
                self.last_progress = Some(Instant::now());
                Action::None
            }
            Message::Installed(result) => {
                let Phase::Downloading(release, _) = &self.phase else { return Action::None };
                self.phase = match result {
                    Ok(path) => {
                        self.installed = Some(path);
                        Phase::Ready(release.clone())
                    }
                    Err(err) => {
                        self.failed_install = true;
                        self.offer = Some(release.clone());
                        Phase::Failed(err)
                    }
                };
                Action::None
            }
            Message::Restart => {
                let Some(path) = &self.installed else { return Action::None };
                match gde_net::updater::relaunch(path) {
                    Ok(()) => Action::Quit,
                    Err(_) => {
                        self.failed_install = true;
                        self.phase = Phase::Failed(UpdateError::Disk);
                        Action::None
                    }
                }
            }
            Message::Later => {
                let Some(version) = self.newer().map(str::to_owned) else { return Action::None };
                self.later = true;
                self.notes_open = false;
                if self.dismissed == version {
                    return Action::None;
                }
                self.dismissed.clone_from(&version);
                Action::Remember(version)
            }
            Message::Reopen => {
                self.later = false;
                Action::None
            }
            Message::Notes => {
                self.notes_open = !self.notes_open;
                Action::None
            }
        }
    }

    /// A faixa de aviso: fica entre o cabeçalho e o conteúdo, em todas as abas, enquanto há versão nova e o jogador não
    /// a recolheu. Diz a versão, mostra as novidades e traz o botão que cabe agora; quem instalou por pacote lê por
    /// onde a versão chega, sem botão de atualizar. `None` = nada a mostrar.
    pub fn banner<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace) -> Option<Element<'a, Message>> {
        if self.later {
            return None;
        }
        let notice = self.notice()?;
        let release = notice.release();
        let install = self.updater.install();
        let version = [("v", release.version.as_str())];
        let news = digest(&release.notes, dict.lang());
        // A marca da frente guarda a altura de um botão: baixando, a fila não tem botão nenhum, e sem isso a faixa
        // encolheria e empurraria a tela ao começar e ao terminar o download.
        let tall = widgets::small_btn_height(theme);
        let lead = move |mark: Element<'a, Message>| -> Element<'a, Message> {
            row![Space::new().height(tall), mark].align_y(Alignment::Center).into()
        };
        let gem = || lead(ornaments::gem(theme, pace, tk::COPPER_2, 6.0));
        let mut line = Row::new().spacing(theme.px(14.0)).align_y(Alignment::Center);
        let mut notes = None;
        match notice {
            Notice::Available(_) => {
                // Quem se atualiza sozinho vê de que versão sai; pacote e binário solto, por onde a nova chega. No
                // aperto, o primeiro some: o botão já diz o que fazer.
                let detail = if !install.self_updating() {
                    dict.t(install.how())
                } else if theme.room() >= 0.8 {
                    format!("{} {}", dict.t("update.current"), self.updater.current())
                } else {
                    String::new()
                };
                line = line
                    .push(gem())
                    .push(headline(theme, dict.tp("update.available", &version)).wrapping(text::Wrapping::None))
                    .push(say(theme, detail, Fs::Sm, tk::MUTED).width(Length::Fill));
                if !news.is_empty() {
                    line = line.push(widgets::fold_link(theme, dict.t("update.notes"), self.notes_open, Message::Notes));
                    notes = self.notes_open.then_some(news);
                }
                if install.self_updating() {
                    let go = (!self.busy()).then_some(Message::Install);
                    line = line.push(widgets::small_btn_maybe(theme, dict.t("update.install"), go, true));
                }
            }
            Notice::Downloading(_, done) => {
                let percent = format!("{:.0}", done * 100.0);
                line = line
                    .push(gem())
                    .push(
                        headline(theme, dict.tp("update.downloading", &[("p", &percent)]))
                            .wrapping(text::Wrapping::None),
                    )
                    // A fila dá à barra o resto da largura, e quem estica na fila não aceita teto: o teto vai num
                    // recipiente de dentro, e o de fora ocupa o resto.
                    .push(
                        container(container(ornaments::ingot(theme, pace, done, true)).max_width(theme.px(380.0)))
                            .width(Length::Fill),
                    )
                    .push(say(theme, dict.tp("set.upd.version", &version), Fs::Sm, tk::MUTED));
            }
            Notice::Ready(_) => {
                line = line
                    .push(lead(widgets::status_dot(theme, pace, DotState::On)))
                    .push(headline(theme, dict.tp("update.ready", &version)).width(Length::Fill))
                    .push(widgets::small_btn(theme, dict.t("update.restart"), Message::Restart, true));
            }
            Notice::Failed(_, err) => {
                let reason = error_text(dict, err);
                line = line
                    .push(lead(widgets::glyph(theme, Icon::Danger, theme.px(20.0), tk::DANGER)))
                    .push(
                        say(theme, dict.tp("update.installError", &[("e", &reason)]), Fs::Md, tk::DANGER)
                            .width(Length::Fill),
                    );
                if install.self_updating() {
                    line = line.push(widgets::small_btn(theme, dict.t("update.retry"), Message::Install, true));
                }
            }
        }
        // O download não se cancela: enquanto ele corre, a faixa fica.
        if !matches!(notice, Notice::Downloading(..)) {
            line = line.push(widgets::small_btn(theme, dict.t("update.later"), Message::Later, false));
        }
        let mut body = Column::new().spacing(theme.px(12.0)).push(line);
        if let Some(news) = notes {
            body = body.push(news_block(theme, dict, news).max_width(theme.px(860.0)));
        }
        // A entrada: o conteúdo desce um pouco e o título esfria da brasa. Toca quando a faixa aparece e quando a
        // etapa muda; com as animações desligadas, nada se mexe.
        let key = motion::key(("faixa", &release.version, notice.stage()));
        let entering = motion::reveal(pace, key, body).rise(-theme.px(8.0)).cool(tk::TITLE);
        let edge = theme.px(13.0);
        let strip = container(entering)
            .width(Length::Fill)
            .padding(Padding { top: edge, right: theme.px(crate::shell::PAGE_LEFT), bottom: edge, left: theme.px(BANNER_LEFT) })
            .style(|_| container::Style { background: Some(tk::here()), ..Default::default() });
        // O degradê de "você está aqui" é quase transparente na ponta: o painel fica por baixo dele.
        let ground = container(strip).width(Length::Fill).style(|_| container::Style {
            background: Some(iced::Background::Color(tk::PANEL)),
            ..Default::default()
        });
        Some(column![ground, widgets::hairline(tk::COPPER_DIM)].into())
    }

    /// O selo do cabeçalho: a faixa recolhida. Curto, para caber ao lado das abas; a dica diz a versão. Clicar reabre a
    /// faixa (ou reinicia, quando a versão já está instalada). `compact` deixa só a marca, para o cabeçalho apertado.
    /// `None` com a faixa aberta ou sem versão nova.
    pub fn seal<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, compact: bool) -> Option<Element<'a, Message>> {
        if !self.later {
            return None;
        }
        let notice = self.notice()?;
        let version = [("v", notice.release().version.as_str())];
        let words = |content: String| -> Element<'a, Message> {
            text(content).font(tk::body_font()).size(theme.fs(Fs::Sm)).wrapping(text::Wrapping::None).into()
        };
        let gem = || ornaments::gem(theme, pace, tk::EMBER, 5.0);
        let (mark, label, message, tip): (Element<'a, Message>, String, Message, String) = match notice {
            Notice::Available(_) => (gem(), dict.t("update.seal"), Message::Reopen, dict.tp("update.available", &version)),
            Notice::Downloading(_, done) => {
                let percent = format!("{:.0}", done * 100.0);
                let label = dict.tp("update.downloading", &[("p", &percent)]);
                (gem(), label, Message::Reopen, dict.tp("update.available", &version))
            }
            Notice::Ready(_) => (
                widgets::status_dot(theme, pace, DotState::On),
                dict.t("update.restart"),
                Message::Restart,
                dict.tp("update.ready", &version),
            ),
            Notice::Failed(_, err) => (
                widgets::status_dot(theme, pace, DotState::Bad),
                dict.t("update.seal"),
                Message::Reopen,
                dict.tp("update.installError", &[("e", &error_text(dict, err))]),
            ),
        };
        let face: Element<'a, Message> = if compact {
            mark
        } else {
            row![mark, words(label)].spacing(theme.px(8.0)).align_y(Alignment::Center).into()
        };
        let pill = widgets::seal_btn(theme, face, message, compact);
        // Baixando, a barrinha corre na borda de baixo da pílula. É desenho: o clique chega ao botão.
        let pill: Element<'a, Message> = match notice {
            Notice::Downloading(_, done) => {
                let bar = container(widgets::meter(theme, done))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding(Padding { top: 0.0, right: theme.px(14.0), bottom: theme.px(4.0), left: theme.px(14.0) });
                iced::widget::stack![pill, bar].into()
            }
            _ => pill,
        };
        Some(widgets::hint(theme, pill, tip, tooltip::Position::Bottom))
    }

    /// O cartão do atualizador: versão atual, tipo de instalação, o estado e o botão que cabe agora. Feito para
    /// Configurações → Sobre; quem o põe lá embrulha as mensagens (`.map(...)`).
    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace) -> Element<'a, Message> {
        let install = self.updater.install();
        let current = format!(
            "{} {} · {}",
            dict.t("update.current"),
            self.updater.current(),
            dict.t(install.key())
        );
        let hint = dict.t(install.how());
        let check = (!self.busy() && !matches!(self.phase, Phase::Ready(_))).then_some(Message::Check);
        let mut card = Column::new().spacing(theme.px(12.0));
        card = card.push(
            row![
                column![
                    text(dict.t("update.title")).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE),
                    say(theme, current, Fs::Sm, tk::MUTED),
                ]
                .spacing(theme.px(2.0))
                .width(Length::Fill),
                widgets::action_btn(theme, Icon::Reset, Some(dict.t("update.checkNow")), check),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center),
        );
        // A linha da verificação: o que ela está fazendo ou o que deu.
        let checked: Option<text::Text<'a>> = match &self.phase {
            Phase::Checking => Some(say(theme, dict.t("update.checking"), Fs::Md, tk::TEXT_2)),
            Phase::UpToDate => Some(say(theme, dict.t("update.upToDate"), Fs::Md, tk::OK)),
            Phase::Failed(err) if !self.failed_install => {
                Some(say(theme, dict.tp("update.error", &[("e", &error_text(dict, err))]), Fs::Md, tk::DANGER))
            }
            _ => None,
        };
        if let Some(checked) = checked {
            card = card.push(checked);
        }
        // A versão nova, no mesmo desenho da faixa.
        if let Some(notice) = self.notice() {
            card = card.push(self.offer_block(theme, dict, pace, notice));
        }
        card = card.push(say(theme, hint, Fs::Sm, tk::MUTED));
        container(card)
            .width(Length::Fill)
            .padding(Padding::from([theme.px(14.0), theme.px(18.0)]))
            .style(|_| container::Style {
                background: Some(iced::Background::Color(tk::PANEL)),
                border: iced::Border { color: tk::LINE, width: 1.0, radius: iced::border::Radius::new(tk::RADIUS) },
                ..Default::default()
            })
            .into()
    }

    /// O bloco da versão nova dentro do cartão: o título com o losango, as novidades e o botão.
    fn offer_block<'a>(&'a self, theme: Theme, dict: Dictionary, pace: Pace, notice: Notice<'a>) -> Element<'a, Message> {
        let install = self.updater.install();
        let version = [("v", notice.release().version.as_str())];
        let titled = |mark: Element<'a, Message>, title: String| {
            row![mark, headline(theme, title).color(tk::TITLE)].spacing(theme.px(12.0)).align_y(Alignment::Center)
        };
        let gem = || ornaments::gem(theme, pace, tk::COPPER_2, 6.0);
        let mut block = Column::new().spacing(theme.px(12.0));
        match notice {
            Notice::Available(release) => {
                block = block.push(titled(gem(), dict.tp("update.available", &version)));
                let news = digest(&release.notes, dict.lang());
                if !news.is_empty() {
                    block = block.push(news_block(theme, dict, news));
                }
                if install.self_updating() {
                    let go = (!self.busy()).then_some(Message::Install);
                    block = block.push(widgets::btn_maybe(theme, dict.t("update.install"), go, true));
                }
            }
            Notice::Downloading(_, done) => {
                let percent = format!("{:.0}", done * 100.0);
                block = block
                    .push(titled(gem(), dict.tp("update.downloading", &[("p", &percent)])))
                    .push(container(ornaments::ingot(theme, pace, done, true)).max_width(theme.px(380.0)));
            }
            Notice::Ready(_) => {
                block = block
                    .push(titled(widgets::status_dot(theme, pace, DotState::On), dict.tp("update.ready", &version)))
                    .push(widgets::btn(theme, dict.t("update.restart"), Message::Restart, true));
            }
            Notice::Failed(_, err) => {
                let reason = error_text(dict, err);
                block = block.push(say(theme, dict.tp("update.installError", &[("e", &reason)]), Fs::Md, tk::DANGER));
                if install.self_updating() {
                    block = block.push(widgets::small_btn(theme, dict.t("update.retry"), Message::Install, true));
                }
            }
        }
        block.into()
    }
}

/// A frase de um erro do atualizador.
pub fn error_text(dict: Dictionary, err: &UpdateError) -> String {
    match err {
        UpdateError::Net(err) => net_text::error_text(dict, err),
        other => dict.t(other.key()),
    }
}

/// O começo das notas de uma versão, pronto para ler: um parágrafo, sem as marcas do Markdown.
///
/// As notas são o corpo da Release (`docs/releases/vX.Y.Z.md`): um parágrafo em português e, logo depois, o mesmo em
/// inglês, todo em itálico. Vale o parágrafo do idioma da interface; sem ele, o primeiro. Título (`#`) não conta.
pub fn digest(notes: &str, lang: UiLang) -> String {
    let paragraphs = paragraphs(notes);
    let italic = |paragraph: &&String| is_italic(paragraph);
    let chosen = match lang {
        UiLang::En => paragraphs.iter().find(italic),
        UiLang::PtBr => paragraphs.iter().find(|paragraph| !is_italic(paragraph)),
    };
    let Some(paragraph) = chosen.or(paragraphs.first()) else { return String::new() };
    widgets::ellipsis(plain(paragraph).trim(), NEWS)
}

/// Os parágrafos das notas, com as linhas de cada um juntas. Item de lista fica na linha dele.
fn paragraphs(notes: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut open = false;
    for line in notes.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') || line.chars().all(|c| c == '-') {
            open = false;
            continue;
        }
        let bullet = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        let line = bullet.map_or_else(|| line.to_owned(), |item| format!("· {}", item.trim_start()));
        match out.last_mut().filter(|_| open) {
            Some(paragraph) => {
                paragraph.push(if bullet.is_some() { '\n' } else { ' ' });
                paragraph.push_str(&line);
            }
            None => out.push(line),
        }
        open = true;
    }
    out
}

/// O parágrafo inteiro em itálico (`*assim*` ou `_assim_`), e não só começando por um trecho em negrito.
fn is_italic(paragraph: &str) -> bool {
    let wrapped = |mark: char| {
        paragraph.len() > 2
            && paragraph.starts_with(mark)
            && paragraph.ends_with(mark)
            && !paragraph[mark.len_utf8()..].starts_with(mark)
    };
    wrapped('*') || wrapped('_')
}

/// O texto sem as marcas: `[nome](endereço)` vira o nome, e o negrito, o itálico e o código perdem os sinais.
fn plain(paragraph: &str) -> String {
    let mut out = String::with_capacity(paragraph.len());
    let mut rest = paragraph;
    while let Some(open) = rest.find('[') {
        let after = &rest[open + 1..];
        let link = after
            .split_once("](")
            .filter(|(label, _)| !label.contains('['))
            .and_then(|(label, tail)| Some((label, tail.split_once(')')?.1)));
        out.push_str(&rest[..open]);
        match link {
            Some((label, tail)) => {
                out.push_str(label);
                rest = tail;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    let bare: String = out.chars().filter(|c| !matches!(c, '*' | '`')).collect();
    // O itálico de sublinhado só marca o parágrafo inteiro: no meio do texto o `_` é de um nome (`GDE_USER_DATA`).
    let bare = bare.trim();
    bare.strip_prefix('_').and_then(|inner| inner.strip_suffix('_')).unwrap_or(bare).to_owned()
}

fn lost() -> gde_net::NetError {
    gde_net::NetError::new(gde_net::NetErrorKind::Offline)
}

fn say<'a>(theme: Theme, content: String, size: Fs, color: iced::Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// O título do aviso. Sem cor própria: na faixa é ele que esfria quando ela entra; no cartão, quem chama dá a cor.
fn headline<'a>(theme: Theme, content: String) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(Fs::Lg))
}

/// As novidades: o rótulo em versal de cobre e o parágrafo.
fn news_block<'a>(theme: Theme, dict: Dictionary, news: String) -> Column<'a, Message> {
    column![
        text(tk::spaced(&dict.t("update.notes").to_uppercase()))
            .font(tk::title_font())
            .size(theme.fs(Fs::Xs))
            .color(tk::COPPER),
        say(theme, news, Fs::Md, tk::TEXT_2),
    ]
    .spacing(theme.px(6.0))
}

/// O download numa thread, com o progresso chegando como mensagem (no máximo 4 por segundo).
fn download(updater: Arc<Updater>, release: Release) -> Task<Message> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded::<Message>();
    let progress = sender.clone();
    let spawned = std::thread::Builder::new().name("gde-atualizador".into()).spawn(move || {
        let mut last: Option<Instant> = None;
        let result = updater.download_and_replace(&release, |fraction| {
            if last.is_none_or(|at| at.elapsed() >= Duration::from_millis(250)) {
                last = Some(Instant::now());
                let _ = progress.unbounded_send(Message::Progress(fraction));
            }
        });
        let _ = sender.unbounded_send(Message::Installed(result));
    });
    match spawned {
        Ok(_) => Task::stream(receiver),
        Err(_) => Task::done(Message::Installed(Err(UpdateError::Disk))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gde_net::updater::Asset;
    use gde_net::{NetError, NetErrorKind, NoNetwork};

    fn state(install: Install) -> State {
        State::new(Updater::with_transport(Box::new(NoNetwork), "0.6.0", install))
    }

    fn release(with_appimage: bool) -> Release {
        let mut assets = vec![];
        if with_appimage {
            assets.push(Asset {
                name: format!("Guia-{}.AppImage", std::env::consts::ARCH),
                size: 5,
                sha256: Some("2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into()),
                url: "https://github.com/x".into(),
            });
        }
        Release { version: "0.7.0".into(), notes: "Novidades".into(), assets }
    }

    fn found(version: &str) -> Message {
        Message::Checked(Ok(Some(Release { version: version.into(), ..release(false) })))
    }

    fn offline() -> Message {
        Message::Checked(Err(UpdateError::Net(NetError::new(NetErrorKind::Offline))))
    }

    #[test]
    fn verificar_mostra_a_versao_nova_e_o_aviso() {
        let mut updates = state(Install::Loose);
        assert!(matches!(updates.update(Message::Check), Action::Run(_)));
        assert_eq!(updates.phase(), &Phase::Checking);
        assert!(matches!(updates.update(Message::Check), Action::None), "não verifica duas vezes ao mesmo tempo");
        updates.update(Message::Checked(Ok(Some(release(true)))));
        assert_eq!(updates.newer(), Some("0.7.0"));
        assert!(matches!(updates.notice(), Some(Notice::Available(_))));
        assert!(!updates.later(), "a versão nova abre a faixa");
        updates.update(Message::Checked(Ok(None)));
        assert_eq!(updates.phase(), &Phase::UpToDate);
        assert_eq!(updates.newer(), None);
    }

    /// O "Depois" recolhe a faixa no selo e pede à raiz para guardar a versão. A mesma versão, achada de novo, fica
    /// no selo; só outra versão reabre a faixa.
    #[test]
    fn o_depois_recolhe_a_faixa_ate_sair_outra_versao() {
        let mut updates = state(Install::Loose);
        assert!(matches!(updates.update(Message::Later), Action::None), "sem versão nova não há o que recolher");
        updates.update(found("0.7.0"));
        let Action::Remember(version) = updates.update(Message::Later) else { panic!("o Depois guarda a versão") };
        assert_eq!(version, "0.7.0");
        assert!(updates.later());
        assert_eq!(updates.newer(), Some("0.7.0"), "recolhida, a versão nova continua lá (o selo e a bandeja)");
        updates.update(found("0.7.0"));
        assert!(updates.later(), "a verificação de 6 h não reabre a faixa da mesma versão");
        updates.update(Message::Reopen);
        assert!(!updates.later(), "o selo reabre");
        assert!(matches!(updates.update(Message::Later), Action::None), "a mesma versão não é gravada duas vezes");
        updates.update(found("0.8.0"));
        assert!(!updates.later(), "versão nova de novo: a faixa abre sozinha");
    }

    /// A versão deixada para depois numa abertura anterior chega recolhida; outra, não.
    #[test]
    fn a_versao_guardada_na_config_abre_no_selo() {
        let mut updates = state(Install::Loose).remembering("0.7.0");
        updates.update(found("0.7.0"));
        assert!(updates.later());
        let mut updates = state(Install::Loose).remembering("0.7.0");
        updates.update(found("0.8.0"));
        assert!(!updates.later());
    }

    /// Outra verificação correndo, ou falhando, não tira o aviso da versão que já foi achada: a faixa empurra a tela,
    /// e sumir e voltar a cada 6 horas faria tudo pular.
    #[test]
    fn o_aviso_fica_enquanto_verifica_de_novo() {
        let mut updates = state(Install::Loose);
        updates.update(found("0.7.0"));
        updates.update(Message::Check);
        assert_eq!(updates.phase(), &Phase::Checking);
        assert_eq!(updates.newer(), Some("0.7.0"));
        updates.update(offline());
        assert!(matches!(updates.notice(), Some(Notice::Available(_))), "a verificação falhou; a versão achada vale");
        updates.update(Message::Checked(Ok(None)));
        assert_eq!(updates.notice(), None, "em dia: o aviso sai");
    }

    #[test]
    fn pacote_e_binario_solto_nao_baixam() {
        for install in [Install::Loose, Install::Package(gde_net::updater::PackageKind::Deb)] {
            let mut updates = state(install);
            updates.update(Message::Checked(Ok(Some(release(true)))));
            assert!(matches!(updates.update(Message::Install), Action::None));
            assert_eq!(updates.phase(), &Phase::Failed(UpdateError::NotSelfUpdating));
        }
    }

    #[test]
    fn appimage_sem_arquivo_na_release_avisa() {
        let mut updates = state(Install::AppImage("/tmp/x.AppImage".into()));
        updates.update(Message::Checked(Ok(Some(release(false)))));
        updates.update(Message::Install);
        assert_eq!(updates.phase(), &Phase::Failed(UpdateError::NoAsset));
        assert!(matches!(updates.notice(), Some(Notice::Failed(_, UpdateError::NoAsset))), "a faixa diz o erro");
        // O "Tentar de novo" é o mesmo pedido, e é aceito depois da falha (aqui falha igual: a Release não tem o arquivo).
        updates.update(Message::Install);
        assert_eq!(updates.phase(), &Phase::Failed(UpdateError::NoAsset));
    }

    #[test]
    fn o_download_anda_e_termina_pronto() {
        let mut updates = state(Install::AppImage("/tmp/x.AppImage".into()));
        updates.update(Message::Checked(Ok(Some(release(true)))));
        // O download de verdade não roda no teste: as mensagens dele chegam à mão.
        updates.phase = Phase::Downloading(release(true), 0.0);
        updates.update(Message::Progress(0.5));
        assert_eq!(updates.phase(), &Phase::Downloading(release(true), 0.5));
        assert!(matches!(updates.notice(), Some(Notice::Downloading(_, done)) if done == 0.5));
        updates.update(Message::Installed(Ok("/tmp/x.AppImage".into())));
        assert_eq!(updates.phase(), &Phase::Ready(release(true)));
        assert!(matches!(updates.update(Message::Check), Action::None), "pronto: não verifica de novo");
        assert!(matches!(updates.update(Message::Install), Action::None), "pronto: não baixa de novo");
        let mut falhou = state(Install::AppImage("/tmp/x.AppImage".into()));
        falhou.phase = Phase::Downloading(release(true), 0.2);
        falhou.update(Message::Installed(Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)))));
        assert!(matches!(falhou.phase(), Phase::Failed(_)));
        assert!(matches!(falhou.notice(), Some(Notice::Failed(..))), "a versão fica guardada para o Tentar de novo");
    }

    /// A faixa e o selo nunca aparecem juntos, e nenhum dos dois sem versão nova.
    #[test]
    fn a_faixa_e_o_selo_se_revezam() {
        let theme = Theme::for_width(1200.0);
        let dict = Dictionary::new(UiLang::PtBr);
        let shown = |updates: &State| {
            (updates.banner(theme, dict, Pace::STILL).is_some(), updates.seal(theme, dict, Pace::STILL, false).is_some())
        };
        let mut updates = state(Install::Loose);
        assert_eq!(shown(&updates), (false, false));
        updates.update(found("0.7.0"));
        assert_eq!(shown(&updates), (true, false));
        updates.update(Message::Later);
        assert_eq!(shown(&updates), (false, true));
        updates.update(Message::Reopen);
        assert_eq!(shown(&updates), (true, false));
    }

    /// As notas de verdade têm um parágrafo em português e o mesmo em inglês, em itálico: cada idioma lê o seu, sem
    /// os asteriscos.
    #[test]
    fn as_novidades_saem_no_idioma_e_sem_markdown() {
        let notes = "A 0.9.24 traz os **Forgemarks na bancada do Craft** e corrige o\r\n`Ctrl+D` no Windows.\r\n\r\n\
                     *Version 0.9.24 brings **Forgemarks to the Craft bench** and fixes\r\n`Ctrl+D` on Windows.*\r\n\r\n\
                     ## Novidades\r\n\r\n- Uma\r\n- Outra";
        assert_eq!(digest(notes, UiLang::PtBr), "A 0.9.24 traz os Forgemarks na bancada do Craft e corrige o Ctrl+D no Windows.");
        assert_eq!(digest(notes, UiLang::En), "Version 0.9.24 brings Forgemarks to the Craft bench and fixes Ctrl+D on Windows.");
        // Sem parágrafo em itálico, o inglês lê o que há.
        assert_eq!(digest("**Só** isto.", UiLang::En), "Só isto.");
        assert_eq!(digest("", UiLang::PtBr), "");
        assert_eq!(digest("# Título\n\n---\n", UiLang::PtBr), "", "título e régua não são novidade");
    }

    #[test]
    fn as_novidades_limpam_lista_link_e_tamanho() {
        assert_eq!(digest("- Economia nova\n- Atualizador no Linux", UiLang::PtBr), "· Economia nova\n· Atualizador no Linux");
        assert_eq!(digest("Veja [as notas](https://exemplo.test/a) e a [lista].", UiLang::PtBr), "Veja as notas e a [lista].");
        assert_eq!(digest("_Tudo em itálico, com GDE_USER_DATA no meio._", UiLang::En), "Tudo em itálico, com GDE_USER_DATA no meio.");
        let long = "palavra ".repeat(200);
        let cut = digest(&long, UiLang::PtBr);
        assert_eq!(cut.chars().count(), NEWS);
        assert!(cut.ends_with('…'));
    }

    #[test]
    fn os_textos_do_atualizador_existem() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for key in [
                "update.kind.appimage",
                "update.kind.package",
                "update.kind.portable",
                "update.kind.installed",
                "update.kind.dev",
                "update.how.appimage",
                "update.how.package",
                "update.how.portable",
                "update.how.installed",
                "update.how.loose",
                "update.restart",
                "update.ready",
                "update.err.noAsset",
                "update.err.disk",
                "update.err.manual",
                "update.installError",
                "update.available",
                "update.install",
                "update.notes",
                "update.downloading",
                "update.later",
                "update.retry",
                "update.seal",
                "set.upd.version",
            ] {
                assert!(dict.has(key), "{key} em {lang:?}");
            }
            let text = error_text(dict, &UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
            assert!(text.contains("SHA-256"), "{text}");
        }
    }
}
