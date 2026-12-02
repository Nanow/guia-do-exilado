//! O atualizador na interface: o estado, as mensagens e um cartão pronto para Configurações → Sobre.
//!
//! O trabalho é do `gde_net::updater`; aqui fica a ordem das coisas (parado → verificando → disponível → baixando →
//! pronto, ou erro) e o desenho. A raiz guarda um [`State`], embrulha as [`Message`] e atende o [`Action`]: rodar a
//! tarefa e, no fim, sair para o AppImage novo abrir no lugar.
//!
//! Como no app em Electron: verifica ao abrir (8 s depois) e a cada 6 horas, quando `updates.autoCheck` está ligado.

use std::sync::Arc;
use std::time::{Duration, Instant};

use iced::widget::{column, container, row, text, Column};
use iced::{Alignment, Element, Length, Padding, Task};

use gde_core::Dictionary;
use gde_net::updater::{Install, Release, UpdateError, Updater};

use crate::net_text;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quanto esperar depois de abrir para a primeira verificação.
pub const FIRST_CHECK: Duration = Duration::from_secs(8);
/// De quanto em quanto tempo verificar de novo.
pub const EVERY: Duration = Duration::from_secs(6 * 60 * 60);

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
    /// O AppImage novo já está no lugar: falta reabrir.
    Ready(Release),
    Failed(UpdateError),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// Verificar agora (botão, a partida e o relógio de 6 h).
    Check,
    Checked(Result<Option<Release>, UpdateError>),
    /// Baixar e trocar o AppImage.
    Install,
    Progress(f32),
    Installed(Result<std::path::PathBuf, UpdateError>),
    /// Fechar e abrir o AppImage novo.
    Restart,
}

/// O que o atualizador não resolve sozinho.
pub enum Action {
    None,
    /// Rodar esta tarefa (o pedido à rede ou o download).
    Run(Task<Message>),
    /// O AppImage novo vai abrir quando este processo acabar: a raiz sai.
    Quit,
}

pub struct State {
    phase: Phase,
    updater: Arc<Updater>,
    /// Onde o AppImage novo ficou, para reabrir.
    installed: Option<std::path::PathBuf>,
    /// Quando chegou o último pedaço de progresso (a tela não precisa de mais que 4 por segundo).
    last_progress: Option<Instant>,
    /// O erro foi ao instalar (e não ao verificar): muda a frase.
    failed_install: bool,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("State").field("phase", &self.phase).finish_non_exhaustive()
    }
}

impl State {
    pub fn new(updater: Updater) -> Self {
        Self { phase: Phase::Idle, updater: Arc::new(updater), installed: None, last_progress: None, failed_install: false }
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }

    pub fn install(&self) -> &Install {
        self.updater.install()
    }

    /// A versão nova, quando há (para o aviso da barra de estado).
    pub fn newer(&self) -> Option<&str> {
        match &self.phase {
            Phase::Available(release) | Phase::Downloading(release, _) | Phase::Ready(release) => Some(&release.version),
            _ => None,
        }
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
                    Ok(Some(release)) => Phase::Available(release),
                    Ok(None) => Phase::UpToDate,
                    Err(err) => Phase::Failed(err),
                };
                Action::None
            }
            Message::Install => {
                let Phase::Available(release) = &self.phase else { return Action::None };
                let release = release.clone();
                // Confere antes de começar: pacote, binário solto, Release sem AppImage ou sem SHA-256.
                if let Err(err) = self.updater.asset(&release) {
                    self.failed_install = true;
                    self.phase = Phase::Failed(err);
                    return Action::None;
                }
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
        }
    }

    /// O cartão do atualizador: versão atual, tipo de instalação, o estado e o botão que cabe agora. Feito para
    /// Configurações → Sobre; quem o põe lá embrulha as mensagens (`.map(...)`).
    pub fn view<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let install = self.updater.install();
        let current = format!(
            "{} {} · {}",
            dict.t("update.current"),
            self.updater.current(),
            dict.t(install.key())
        );
        let hint = dict.t(match install {
            Install::AppImage(_) => "update.linux.appimage",
            Install::Package(_) => "update.linux.package",
            Install::Loose => "update.linux.loose",
        });
        let check = (!self.busy() && !matches!(self.phase, Phase::Ready(_))).then_some(Message::Check);
        let mut card = Column::new().spacing(theme.px(10.0));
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
        let status: Option<Element<'a, Message>> = match &self.phase {
            Phase::Idle => None,
            Phase::Checking => Some(say(theme, dict.t("update.checking"), Fs::Md, tk::TEXT_2).into()),
            Phase::UpToDate => Some(say(theme, dict.t("update.upToDate"), Fs::Md, tk::OK).into()),
            Phase::Available(release) => {
                let mut lines = Column::new().spacing(theme.px(8.0));
                lines = lines.push(say(theme, dict.tp("update.available", &[("v", &release.version)]), Fs::Md, tk::COPPER_2));
                if !release.notes.trim().is_empty() {
                    lines = lines.push(say(theme, dict.t("update.notes"), Fs::Sm, tk::MUTED));
                    lines = lines.push(say(theme, widgets::ellipsis(release.notes.trim(), 600), Fs::Sm, tk::TEXT_2));
                }
                if install.self_updating() {
                    lines = lines.push(widgets::small_btn(theme, dict.t("update.install"), Message::Install, true));
                }
                Some(lines.into())
            }
            Phase::Downloading(_, done) => {
                let percent = format!("{:.0}", done * 100.0);
                Some(say(theme, dict.tp("update.downloading", &[("p", &percent)]), Fs::Md, tk::TEXT_2).into())
            }
            Phase::Ready(release) => Some(
                column![
                    say(theme, dict.tp("update.ready", &[("v", &release.version)]), Fs::Md, tk::OK),
                    widgets::small_btn(theme, dict.t("update.restart"), Message::Restart, true),
                ]
                .spacing(theme.px(8.0))
                .into(),
            ),
            Phase::Failed(err) => {
                let reason = error_text(dict, err);
                let key = if self.failed_install { "update.installError" } else { "update.error" };
                Some(say(theme, dict.tp(key, &[("e", &reason)]), Fs::Md, tk::DANGER).into())
            }
        };
        if let Some(status) = status {
            card = card.push(status);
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

    /// O aviso discreto da barra de estado: "Nova versão 0.7.0". `None` sem versão nova.
    pub fn badge(&self, dict: Dictionary) -> Option<String> {
        self.newer().map(|version| dict.tp("update.available", &[("v", version)]))
    }
}

/// A frase de um erro do atualizador.
pub fn error_text(dict: Dictionary, err: &UpdateError) -> String {
    match err {
        UpdateError::Net(err) => net_text::error_text(dict, err),
        other => dict.t(other.key()),
    }
}

fn lost() -> gde_net::NetError {
    gde_net::NetError::new(gde_net::NetErrorKind::Offline)
}

fn say<'a>(theme: Theme, content: String, size: Fs, color: iced::Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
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
    use gde_core::UiLang;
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

    #[test]
    fn verificar_mostra_a_versao_nova_e_o_aviso() {
        let mut updates = state(Install::Loose);
        assert!(matches!(updates.update(Message::Check), Action::Run(_)));
        assert_eq!(updates.phase(), &Phase::Checking);
        assert!(matches!(updates.update(Message::Check), Action::None), "não verifica duas vezes ao mesmo tempo");
        updates.update(Message::Checked(Ok(Some(release(true)))));
        assert_eq!(updates.newer(), Some("0.7.0"));
        let badge = updates.badge(Dictionary::new(UiLang::PtBr)).unwrap();
        assert!(badge.contains("0.7.0"), "{badge}");
        updates.update(Message::Checked(Ok(None)));
        assert_eq!(updates.phase(), &Phase::UpToDate);
        assert_eq!(updates.badge(Dictionary::new(UiLang::En)), None);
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
    }

    #[test]
    fn o_download_anda_e_termina_pronto() {
        let mut updates = state(Install::AppImage("/tmp/x.AppImage".into()));
        updates.update(Message::Checked(Ok(Some(release(true)))));
        // O download de verdade não roda no teste: as mensagens dele chegam à mão.
        updates.phase = Phase::Downloading(release(true), 0.0);
        updates.update(Message::Progress(0.5));
        assert_eq!(updates.phase(), &Phase::Downloading(release(true), 0.5));
        updates.update(Message::Installed(Ok("/tmp/x.AppImage".into())));
        assert_eq!(updates.phase(), &Phase::Ready(release(true)));
        assert!(matches!(updates.update(Message::Check), Action::None), "pronto: não verifica de novo");
        let mut falhou = state(Install::AppImage("/tmp/x.AppImage".into()));
        falhou.phase = Phase::Downloading(release(true), 0.2);
        falhou.update(Message::Installed(Err(UpdateError::Net(NetError::new(NetErrorKind::Integrity)))));
        assert!(matches!(falhou.phase(), Phase::Failed(_)));
    }

    #[test]
    fn os_textos_do_atualizador_existem() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for key in [
                "update.kind.appimage",
                "update.kind.package",
                "update.kind.dev",
                "update.linux.appimage",
                "update.linux.package",
                "update.linux.loose",
                "update.restart",
                "update.ready",
                "update.err.noAsset",
                "update.err.disk",
                "update.err.manual",
                "update.installError",
            ] {
                assert!(dict.has(key), "{key} em {lang:?}");
            }
            let text = error_text(dict, &UpdateError::Net(NetError::new(NetErrorKind::Integrity)));
            assert!(text.contains("SHA-256"), "{text}");
        }
    }
}
