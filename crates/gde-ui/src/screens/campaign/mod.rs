//! Campanha — porte de `pages/campaign`, no desenho aprovado em 01/12/2026.
//!
//! Aqui mora a **Progressão**: a rota do ato, o objetivo de agora, o que se ganha nele e a faixa de
//! progresso com o cronômetro. As outras vistas têm cada uma o seu arquivo:
//!
//! | Arquivo | Vista |
//! | --- | --- |
//! | `bonuses` | Recompensas: os bônus permanentes |
//! | `perf` | Desempenho: os tempos por ato e a planilha |
//! | `options` | Ajustes do guia, do cronômetro e do HUD |
//!
//! A tela não anda com o guia: ela **pede** ([`Action`]) e a raiz faz, pelo [`Progress`], que é quem
//! grava. O estado dela ([`State`]) é só o que é dela — que ato o jogador está espiando, onde a lista
//! está rolada, se a confirmação de recomeçar está aberta.
//!
//! **A lista de etapas só rola sozinha para trazer a etapa de agora à vista**, e só quando ela não está:
//! qualquer outro motivo faria o jogador perder o lugar (regra do design system).

mod bonuses;
mod perf;

pub mod options;

use std::time::{Duration, Instant};

use iced::widget::{
    button, column, container, image, keyed_column, row, scrollable, stack, text, Column, Row, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::{FlatStep, GuideStep, StepKind};
use gde_core::guide_engine::Pages;
use gde_core::level::LevelState;
use gde_core::rewards::{self, RewardItem};
use gde_core::timer::{format_seconds, TimerEnv, TimerStatus};
use gde_core::{Dictionary, GameView};
use gde_platform::LogState;

use crate::art;
use crate::motion::{self, Look, Pace};
use crate::ornaments::{self, Link};
use crate::progress::Progress;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Altura de uma linha da rota, em pixels do desenho. A corrente conta com ela: os elos se encostam.
const STEP_ROW: f32 = 56.0;
/// Largura da coluna da rota.
const ROUTE: f32 = 384.0;
/// Quanto um aviso fica na tela. O do CSV traz o caminho do arquivo, e caminho se lê devagar.
const NOTICE: Duration = Duration::from_millis(4_500);
/// Altura da faixa de baixo.
const STRIP: f32 = 60.0;

/// O nome da lista da rota, para a raiz conseguir rolá-la.
pub fn list_id() -> iced::widget::Id {
    iced::widget::Id::new("campanha-rota")
}

/// As vistas de dentro da Campanha.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Progress,
    Rewards,
    Performance,
    Settings,
}

impl View {
    /// As três da esquerda; os Ajustes ficam na ponta direita, como no app em Electron.
    const LEFT: [Self; 3] = [Self::Progress, Self::Rewards, Self::Performance];

    fn label_key(self) -> &'static str {
        match self {
            Self::Progress => "camp.view.progress",
            Self::Rewards => "camp.view.rewards",
            Self::Performance => "camp.view.perf",
            Self::Settings => "camp.view.settings",
        }
    }

}

#[derive(Debug, Clone)]
pub enum Message {
    Show(View),
    Next,
    Prev,
    Go(String),
    /// Espia a rota de um ato, sem sair de onde está.
    Peek(u32),
    Legend,
    AskRestart,
    CancelRestart,
    Restart,
    Timer,
    OpenRegex,
    /// Vai para uma etapa e mostra a Progressão.
    Open(String),
    AskTimerReset,
    CancelTimerReset,
    TimerReset,
    /// Grava a planilha das campanhas.
    Export,
    /// Abre a pasta da planilha.
    OpenFolder,
    Setting(options::Message),
    /// A lista da rota foi rolada: onde está e quanto dela aparece.
    Scrolled { offset: f32, height: f32 },
    /// A ilustração pedida chegou (ou não deu para abrir).
    Art(u8, Option<image::Handle>),
}

/// O que a tela pede à raiz.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    Next,
    Prev,
    Go(String),
    Restart,
    Timer,
    /// Abrir as buscas do vendedor.
    OpenRegex,
    /// Zerar o cronômetro. A tela já perguntou.
    TimerReset,
    /// Gravar a planilha das campanhas, e contar como foi ([`State::exported`]).
    Export,
    OpenFolder,
    /// Um ajuste: quem mexe na config e grava é a raiz ([`options::update`]).
    Setting(options::Message),
}

/// O que fazer depois que o guia andou, seja por clique ou pelo log.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Follow {
    /// Rolar a lista da rota para esta altura.
    pub scroll: Option<f32>,
    /// Abrir esta ilustração.
    pub art: Option<u8>,
}

/// Onde a lista está rolada e quanto dela aparece.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Window {
    offset: f32,
    height: f32,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    view: View,
    peek: Option<u32>,
    legend: bool,
    confirming: bool,
    /// A pergunta de zerar o cronômetro está aberta.
    resetting: bool,
    /// O aviso à vista, e até quando.
    notice: Option<(String, Instant)>,
    /// A etapa que a lista já trouxe à vista.
    followed: Option<String>,
    window: Window,
    art: Option<(u8, image::Handle)>,
    asked: Option<u8>,
}

/// Tudo o que a tela precisa ver para se desenhar.
#[derive(Clone, Copy)]
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    pub progress: &'s Progress,
    pub game: &'s LogState,
    pub env: &'s TimerEnv,
}

impl State {
    /// O estado de partida. `GDE_SECTION` abre direto uma vista (`rewards`, `perf`, `settings`), a
    /// legenda (`legend`) ou a pergunta de recomeçar (`confirm`). Só serve ao modo captura.
    pub fn from_env() -> Self {
        let wanted = std::env::var("GDE_SECTION").unwrap_or_default();
        let view = [View::Rewards, View::Performance, View::Settings]
            .into_iter()
            .find(|view| {
                let name = wanted.trim_end_matches("-reset");
                !name.is_empty() && view.label_key().ends_with(name)
            });
        Self {
            view: view.unwrap_or_default(),
            legend: wanted == "legend",
            confirming: wanted == "confirm",
            resetting: wanted == "perf-reset",
            ..Self::default()
        }
    }

    /// Trata uma mensagem. O que mexe no guia ou no cronômetro volta como pedido.
    pub fn update(&mut self, message: Message) -> Action {
        // Qualquer coisa que não seja o "sim" fecha a pergunta que estiver aberta.
        if !matches!(message, Message::Scrolled { .. } | Message::Art(..) | Message::Timer) {
            self.confirming = false;
            self.resetting = false;
        }
        match message {
            Message::Show(view) => {
                self.view = view;
                // Voltando à Progressão, a lista nasce no topo: a etapa de agora volta a ser procurada.
                self.followed = None;
                self.window.offset = 0.0;
            }
            Message::Peek(act) => {
                self.peek = Some(act);
                self.followed = None;
            }
            Message::Legend => self.legend = !self.legend,
            Message::AskRestart => self.confirming = true,
            Message::CancelRestart => {}
            Message::Scrolled { offset, height } => self.window = Window { offset, height },
            Message::Art(scene, handle) => {
                // Uma que chegou tarde, de um ato que já passou, não entra no lugar da certa.
                if self.asked == Some(scene) {
                    self.art = handle.map(|handle| (scene, handle));
                }
            }
            Message::Next => return Action::Next,
            Message::Prev => return Action::Prev,
            Message::Go(id) => return Action::Go(id),
            Message::Restart => return Action::Restart,
            Message::Timer => return Action::Timer,
            Message::OpenRegex => return Action::OpenRegex,
            Message::Open(id) => {
                self.update(Message::Show(View::Progress));
                return Action::Go(id);
            }
            Message::AskTimerReset => self.resetting = true,
            Message::CancelTimerReset => {}
            Message::TimerReset => return Action::TimerReset,
            Message::Export => return Action::Export,
            Message::OpenFolder => return Action::OpenFolder,
            Message::Setting(message) => return Action::Setting(message),
        }
        Action::None
    }

    /// A raiz tentou gravar a planilha que o jogador pediu.
    pub fn exported(&mut self, done: Result<String, String>, dict: Dictionary, now: Instant) {
        let text = match done {
            Ok(file) => dict.tp("timer.saved", &[("file", &file)]),
            Err(error) => dict.tp("timer.saveFail", &[("error", &error)]),
        };
        self.notice = Some((text, now + NOTICE));
    }

    /// O relógio da raiz: o que é passageiro some.
    pub fn tick(&mut self, now: Instant) {
        self.notice.take_if(|(_, until)| now >= *until);
    }

    /// A tela voltou a aparecer. A lista nasce no topo e sem altura conhecida, então a etapa de agora
    /// volta a ser procurada.
    pub fn reopened(&mut self) {
        self.followed = None;
        self.window = Window::default();
    }

    /// A janela fechou: solta a ilustração, que são 6 MB. Ela é aberta de novo quando a tela voltar.
    pub fn release_art(&mut self) {
        self.art = None;
        self.asked = None;
    }

    /// O ato cuja rota está à vista: o que o jogador espia, ou o da etapa de agora.
    fn shown_act(&self, pages: &Pages<'_>) -> u32 {
        self.peek.unwrap_or_else(|| pages.current_act())
    }

    /// O guia pode ter andado: traz a etapa à vista e pede a ilustração do ato, se for preciso.
    pub fn follow(&mut self, theme: Theme, pages: &Pages<'_>) -> Follow {
        let Some(current) = pages.current() else { return Follow::default() };
        let mut follow = Follow::default();

        let moved = self.followed.as_deref() != Some(current.step.id.as_str());
        if moved {
            // Espiando outro ato, só volta quando a etapa muda de verdade.
            let peeking = self.followed.is_none() && self.peek.is_some_and(|act| act != current.act);
            if peeking {
                // Outro ato é outra lista: começa do começo.
                follow.scroll = Some(0.0);
            } else {
                self.peek = None;
                follow.scroll = self.scroll_to(theme, pages, current);
            }
            self.followed = Some(current.step.id.clone());
        }

        let scene = art::scene(current.act);
        if self.asked != Some(scene) {
            self.asked = Some(scene);
            follow.art = Some(scene);
        }
        follow
    }

    /// Para onde rolar a lista, se a etapa de agora não estiver inteira à vista.
    fn scroll_to(&self, theme: Theme, pages: &Pages<'_>, current: FlatStep<'_>) -> Option<f32> {
        let steps = pages.steps_of_act(current.act);
        let index = steps.iter().position(|step| step.step.id == current.step.id)?;
        let row = theme.px(STEP_ROW);
        // Antes da primeira rolagem a lista não disse que altura tem: a do desenho serve de palpite.
        let height = if self.window.height > 0.0 { self.window.height } else { theme.px(560.0) };
        let top = row * index as f32;
        let visible = top >= self.window.offset && top + row <= self.window.offset + height;
        if visible {
            return None;
        }
        // No meio da lista: sobra rota para os dois lados.
        let limit = (row * steps.len() as f32 - height).max(0.0);
        Some((top - (height - row) / 2.0).clamp(0.0, limit))
    }

    pub fn view<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let pages = scene.progress.pages(scene.config);
        let tabs = self.tabs(scene);
        if self.view != View::Progress {
            let theme = scene.theme;
            let body: Element<'a, Message> = match self.view {
                View::Performance => perf::view(scene, &pages, self.resetting),
                View::Settings => options::view(scene).map(Message::Setting),
                View::Rewards | View::Progress => bonuses::view(scene, &pages),
            };
            // O estandarte pende da borda até aqui: as vistas começam à direita dele.
            let bar = container(tabs).padding(Padding {
                left: theme.px(LEFT),
                right: theme.px(34.0),
                ..Padding::ZERO
            });
            let page = column![bar, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), container(body).height(Length::Fill)];
            return match &self.notice {
                Some((text, _)) => stack![page, widgets::notice(theme, text.clone())].into(),
                None => page.into(),
            };
        }

        let body = row![
            self.route(scene, &pages),
            upright(tk::with_alpha(tk::LINE, 0.7)),
            self.detail(scene, &pages, tabs),
        ]
        .height(Length::Fill);

        let page = column![body, widgets::hairline(tk::LINE), self.strip(scene, &pages)];
        stack![self.backdrop(scene), page].width(Length::Fill).height(Length::Fill).into()
    }

    // ───────────────── fundo ─────────────────

    /// A ilustração do ato, sob os degradês que deixam o texto legível, a luz de tocha e as brasas.
    fn backdrop<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, pace, .. } = scene;
        let fill = || Space::new().width(Length::Fill).height(Length::Fill);
        let picture: Element<'a, Message> = match &self.art {
            Some((id, handle)) => {
                let picture = image(handle.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(iced::ContentFit::Cover)
                    // As ilustrações têm o assunto à direita e o escuro à esquerda: cortar a esquerda
                    // é o que mantém o assunto inteiro quando a janela é mais estreita que a arte.
                    .crop(iced::Rectangle { x: 200, y: 0, width: 1400, height: 940 })
                    .opacity(0.95_f32);
                motion::reveal(pace, u64::from(*id), picture).veil(tk::BG).into()
            }
            None => fill().into(),
        };
        let shade = |background: Background| {
            container(fill())
                .style(move |_| container::Style { background: Some(background), ..Default::default() })
        };
        let left = shade(tk::horizontal(&[
            (0.0, tk::BG),
            (0.22, tk::with_alpha(tk::BG, 0.9)),
            (0.52, tk::with_alpha(tk::BG, 0.45)),
            (0.8, tk::with_alpha(tk::BG, 0.0)),
        ]));
        let ends = shade(tk::ramp(
            180.0,
            &[
                (0.0, tk::with_alpha(tk::BG, 0.7)),
                (0.2, tk::with_alpha(tk::BG, 0.1)),
                (0.46, tk::with_alpha(tk::BG, 0.0)),
                (1.0, tk::with_alpha(tk::BG, 0.82)),
            ],
        ));
        let layers = stack![
            picture,
            ornaments::torch(pace),
            left,
            ends,
            ornaments::embers(theme, pace, 22, 0.06, 460.0),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        container(layers)
            .clip(true)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding { left: theme.px(300.0), bottom: theme.px(STRIP), ..Padding::ZERO })
            .into()
    }

    // ───────────────── vistas e personagem ─────────────────

    fn tabs<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = scene;
        let tab = |view: View| {
            let active = self.view == view;
            button(
                text(dict.t(view.label_key()))
                    .font(tk::body_font())
                    .size(theme.fs(Fs::Md))
                    .height(Length::Fill)
                    .align_y(iced::alignment::Vertical::Center),
            )
            .height(Length::Fixed(theme.px(44.0)))
            .padding(0)
            .on_press(Message::Show(view))
            .style(move |_, status| button::Style {
                background: None,
                text_color: if active {
                    tk::TITLE
                } else if Touch::of(status).lit() {
                    tk::EMBER
                } else {
                    tk::TEXT_2
                },
                ..Default::default()
            })
        };
        let left = View::LEFT
            .into_iter()
            .fold(Row::new().spacing(theme.px(28.0)), |items, view| items.push(tab(view)));
        let selected = View::LEFT.iter().position(|view| *view == self.view);
        let in_settings = (self.view == View::Settings).then_some(0);
        row![
            motion::marker(pace, Look::Line, selected, left),
            Space::new().width(Length::Fill),
            character(scene),
            motion::marker(pace, Look::Line, in_settings, row![tab(View::Settings)]),
        ]
        .spacing(theme.px(28.0))
        .height(Length::Fixed(theme.px(60.0)))
        .align_y(Alignment::Center)
        .into()
    }

    // ───────────────── a rota ─────────────────

    fn route<'a>(&self, scene: Scene<'_>, pages: &Pages<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, progress, .. } = scene;
        let view = progress.view(config);
        let act = self.shown_act(pages);
        let current = pages.index.unwrap_or(0);

        let steps: Vec<(usize, FlatStep<'_>)> =
            pages.visible.iter().copied().enumerate().filter(|(_, step)| step.act == act).collect();
        let count = steps.len();
        let rows = steps.into_iter().enumerate().map(|(place, (index, step))| {
            let link = match index.cmp(&current) {
                std::cmp::Ordering::Less => Link::Done,
                std::cmp::Ordering::Equal => Link::Here,
                std::cmp::Ordering::Greater => Link::Ahead,
            };
            (index, step_row(theme, dict, pace, view, step.step, link, place == 0, place + 1 == count))
        });
        // A chave é a etapa, não a linha: sem ela, trocar de ato faria cada elo achar que mudou de
        // estado, e a lista inteira soltaria faísca.
        let list = scrollable(keyed_column(rows).width(Length::Fill))
            .id(list_id())
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .on_scroll(|view| Message::Scrolled {
                offset: view.absolute_offset().y,
                height: view.bounds().height,
            });

        let mut side = Column::new().push(self.act_head(scene, pages, act, count));
        if self.legend {
            side = side.push(legend(theme, dict));
        }
        let side = side.push(container(list).padding(Padding {
            left: theme.px(26.0),
            right: theme.px(10.0),
            bottom: theme.px(8.0),
            ..Padding::ZERO
        }));

        container(side)
            .width(Length::Fixed(theme.px(route_width(theme))))
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(tk::with_alpha(tk::BG, 0.55))),
                ..Default::default()
            })
            .into()
    }

    /// `Ato 1`, as setas e o lugar nele. Começa à direita da ponta do estandarte.
    fn act_head<'a>(
        &self,
        scene: Scene<'_>,
        pages: &Pages<'_>,
        act: u32,
        count: usize,
    ) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let acts = pages.acts();
        let place = acts.iter().position(|a| *a == act);
        let beside = |step: isize| {
            place
                .and_then(|place| place.checked_add_signed(step))
                .and_then(|place| acts.get(place))
                .map(|act| Message::Peek(*act))
        };
        let side = theme.px(36.0);
        let arrow = |icon: Icon, message: Option<Message>| {
            let size = iced::Size::new(side, theme.px(40.0));
            widgets::ghost_btn(theme, icon, theme.px(18.0), size, tk::TEXT_2, message)
        };
        // "Interlúdio 1" não cabe no tamanho de "Ato 1".
        let label = dict.act_label(act as u8, false);
        let size = if label.chars().count() > 7 { Fs::Xl } else { Fs::X2l };

        let first = pages.visible.iter().position(|step| step.act == act).unwrap_or(0);
        let current = pages.index.unwrap_or(0);
        let total = count.to_string();
        let sub = if pages.current_act() == act {
            let n = (current + 1).saturating_sub(first).to_string();
            dict.tp("camp.stepInAct", &[("n", &n), ("total", &total)])
        } else {
            let done = current.saturating_sub(first).min(count).to_string();
            dict.tp("acts.steps", &[("done", &done), ("total", &total)])
        };
        let info = iced::Size::new(theme.px(28.0), theme.px(28.0));
        let info_tint = if self.legend { tk::COPPER_2 } else { tk::MUTED };
        let head = column![
            row![
                text(label).font(tk::title_font()).size(theme.fs(size)).color(tk::TITLE).width(Length::Fill),
                arrow(Icon::ChevronLeft, beside(-1)),
                arrow(Icon::ChevronRight, beside(1)),
            ]
            .height(Length::Fixed(theme.px(44.0)))
            .align_y(Alignment::Center),
            row![
                text(sub).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED).width(Length::Fill),
                widgets::ghost_btn(theme, Icon::Info, theme.px(16.0), info, info_tint, Some(Message::Legend)),
            ]
            .align_y(Alignment::Center),
        ];
        container(head)
            .padding(Padding {
                top: theme.px(10.0),
                right: theme.px(12.0),
                bottom: theme.px(10.0),
                left: theme.px(100.0),
            })
            .into()
    }

    // ───────────────── o objetivo ─────────────────

    fn detail<'a>(
        &self,
        scene: Scene<'_>,
        pages: &Pages<'_>,
        tabs: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let theme = scene.theme;
        let Some(step) = pages.current() else {
            return container(tabs).width(Length::Fill).into();
        };
        // Sem altura para os dois, os cartões vão para dentro da rolagem, depois do objetivo: o que
        // fazer agora é a única coisa da tela que não pode ser espremida.
        let mut cards = cards(scene, step.step);
        let mut words = Column::new().spacing(theme.px(22.0)).push(objective(scene, step.step));
        if tight(theme) {
            if let Some(cards) = cards.take() {
                words = words.push(cards);
            }
        }
        let goal = scrollable(words)
            .width(Length::Fill)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail);
        let goal = container(goal)
            .height(Length::Fill)
            .max_width(theme.px(640.0))
            .align_y(iced::alignment::Vertical::Center);

        let mut page = Column::new().push(tabs).push(goal);
        if let Some(cards) = cards {
            page = page.push(cards).push(Space::new().height(theme.px(18.0)));
        }
        page = page.push(widgets::hairline(tk::with_alpha(tk::LINE, 0.9))).push(self.dock(scene, pages, step.step));

        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding { left: theme.px(48.0), right: theme.px(34.0), ..Padding::ZERO })
            .into()
    }

    /// Voltar, recomeçar, para onde a etapa leva e a ação principal.
    fn dock<'a>(&self, scene: Scene<'_>, pages: &Pages<'_>, step: &GuideStep) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, progress, .. } = scene;
        let line = Row::new().spacing(theme.px(12.0)).align_y(Alignment::Center);
        let line = if self.confirming {
            line.push(
                text(dict.t("campaign.resetConfirm"))
                    .font(tk::body_font())
                    .size(theme.fs(Fs::Md))
                    .color(tk::TEXT)
                    .width(Length::Fill),
            )
            .push(widgets::btn(theme, dict.t("tools.cancel"), Message::CancelRestart, false))
            .push(widgets::btn(theme, dict.t("camp.resetYes"), Message::Restart, true))
        } else {
            let back = pages.has_prev().then_some(Message::Prev);
            let next = pages.has_next().then_some(Message::Next);
            let label = if next.is_some() { "campaign.next" } else { "campaign.end" };
            let mut line = line
                .push(widgets::action_btn(theme, Icon::ArrowLeft, Some(dict.t("campaign.back")), back))
                .push(widgets::action_btn(theme, Icon::Reset, None, Some(Message::AskRestart)))
                .push(Space::new().width(Length::Fill));
            if let Some(target) = step.target.as_deref() {
                let name = progress.view(config).area_name(target);
                let shown = motion::key((&step.id, &name));
                line = line.push(
                    column![
                        text(dict.t("campaign.nextDestination"))
                            .font(tk::body_font())
                            .size(theme.fs(Fs::Xs))
                            .color(tk::MUTED),
                        motion::reveal(
                            pace,
                            shown,
                            text(widgets::ellipsis(&name, 28))
                                .font(tk::body_font())
                                .size(theme.fs(Fs::Lg))
                                .line_height(1.2),
                        )
                        .cool(tk::COPPER_2)
                        .waits(),
                    ]
                    .align_x(Alignment::End),
                );
            }
            line.push(Space::new().width(theme.px(4.0)))
                .push(widgets::forge_btn(theme, pace, dict.t(label), Icon::ArrowRight, next))
        };
        container(line.height(Length::Fixed(theme.px(52.0))))
            .padding(Padding { top: theme.px(14.0), bottom: theme.px(18.0), ..Padding::ZERO })
            .into()
    }

    // ───────────────── a faixa de baixo ─────────────────

    /// Quanto de cada ato já foi, e o cronômetro.
    fn strip<'a>(&self, scene: Scene<'_>, pages: &Pages<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = scene;
        let here = pages.current_act();
        let shown = self.shown_act(pages);
        let acts = pages.acts().into_iter().fold(
            Row::new().spacing(theme.px(10.0)).width(Length::Fill),
            |acts, act| {
                let label = text(short_act(dict, act))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::Xs))
                    .width(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Center);
                let face = column![label, ornaments::ingot(theme, pace, act_done(pages, act), act == here)]
                    .spacing(theme.px(3.0));
                acts.push(
                    button(face)
                        .width(Length::FillPortion(1))
                        .padding(0)
                        .on_press(Message::Peek(act))
                        .style(move |_, status| button::Style {
                            background: None,
                            text_color: if act == here {
                                tk::TITLE
                            } else if Touch::of(status).lit() {
                                tk::EMBER
                            } else if act == shown {
                                tk::TEXT
                            } else {
                                tk::MUTED
                            },
                            ..Default::default()
                        }),
                )
            },
        );
        let line = row![acts, clock(scene, pages)]
            .spacing(theme.px(28.0))
            .height(Length::Fill)
            .align_y(Alignment::Center);
        container(line)
            .width(Length::Fill)
            .height(Length::Fixed(theme.px(STRIP)))
            .padding(Padding::from([0.0, theme.px(34.0)]))
            .style(|_| container::Style {
                background: Some(Background::Color(tk::BG_2)),
                ..Default::default()
            })
            .into()
    }
}

// ───────────────────────── pedaços ─────────────────────────

/// Onde o conteúdo começa: à direita da ponta do estandarte.
const LEFT: f32 = 100.0;

/// Um texto da tela.
fn say<'a>(theme: Theme, content: String, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Uma vista de uma coluna só, que rola. `width` é até onde ela se estende, em pixels do desenho.
fn page<'a, M: 'a>(theme: Theme, body: Column<'a, M>, width: f32) -> Element<'a, M> {
    let inner = container(body.max_width(theme.px(width))).width(Length::Fill).padding(Padding {
        top: theme.px(34.0),
        right: theme.px(34.0),
        bottom: theme.px(34.0),
        left: theme.px(LEFT),
    });
    scrollable(inner).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail).into()
}

/// Falta lugar para a tela como foi desenhada (a escala da interface em 130% ou mais).
fn tight(theme: Theme) -> bool {
    theme.room() < 0.88
}

/// Largura da coluna da rota, em pixels do desenho. Com pouco lugar ela estreita: o detalhe é que não
/// pode apertar.
fn route_width(theme: Theme) -> f32 {
    motion::lerp(300.0, ROUTE, ((theme.room() - 0.75) / 0.2).clamp(0.0, 1.0))
}

/// Fio vertical de 1 ponto.
fn upright<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            ..Default::default()
        })
        .into()
}

/// Nome curto do ato na faixa: I, II, III, IV, Int. I, Int. II, Int. III.
fn short_act(dict: Dictionary, act: u32) -> String {
    const ROMAN: [&str; 4] = ["I", "II", "III", "IV"];
    let roman = |n: u32| ROMAN.get((n as usize).wrapping_sub(1)).copied().unwrap_or("?");
    match act {
        1..=4 => roman(act).to_owned(),
        5..=7 => dict.tp("act.interludeShort", &[("n", roman(act - 4))]),
        _ => dict.act_label(act as u8, true),
    }
}

/// Quanto de um ato já ficou para trás, de 0 a 1.
fn act_done(pages: &Pages<'_>, act: u32) -> f32 {
    let current = pages.index.unwrap_or(0);
    let of_act = || pages.visible.iter().enumerate().filter(|(_, step)| step.act == act);
    let total = of_act().count();
    let done = of_act().filter(|(index, _)| *index < current).count();
    if total == 0 { 0.0 } else { done as f32 / total as f32 }
}

/// A etapa acontece na cidade, onde há vendedor?
fn in_town(step: &GuideStep) -> bool {
    step.kind == StepKind::Town || step.area.to_lowercase().contains("town")
}

/// O ícone do tipo de etapa, dentro do losango da rota.
fn step_icon(step: &GuideStep) -> Icon {
    match step.kind {
        StepKind::Boss => Icon::Skull,
        StepKind::Travel => Icon::Route,
        StepKind::Optional => Icon::Plus,
        StepKind::Town => Icon::Bag,
        StepKind::Quest if in_town(step) => Icon::Bag,
        StepKind::Quest => Icon::Chat,
    }
}

/// As recompensas que importam numa etapa, já no idioma certo.
fn step_rewards(view: GameView<'_>, dict: &Dictionary, step: &GuideStep) -> Vec<rewards::RewardGroup> {
    step.rewards
        .iter()
        .map(|reward| rewards::for_reward(view, dict, reward))
        .filter(|group| !group.items.is_empty())
        .collect()
}

fn item_names(items: &[RewardItem]) -> String {
    items.iter().map(|item| item.label.as_str()).collect::<Vec<_>>().join(", ")
}

/// Personagem, nível e a diferença para a área, na cor do perigo.
fn character<'a>(scene: Scene<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, progress, game, .. } = scene;
    let level = progress.level(game);
    let color = match level.state() {
        LevelState::Danger => tk::DANGER,
        LevelState::Warn => tk::WARN,
        LevelState::Edge => tk::EDGE,
        LevelState::Ok => tk::OK,
        LevelState::None => tk::TEXT_2,
    };
    let label = match level.char_level {
        None => dict.t("level.none"),
        Some(n) => {
            let mut label = format!("{} {n}", dict.t("level.char"));
            if !game.class_name.is_empty() {
                label = format!("{} · {label}", game.class_name);
            }
            let diff = level.diff_label();
            if !diff.is_empty() {
                label = format!("{label} ({diff})");
            }
            label
        }
    };
    text(label).font(tk::body_font()).size(theme.fs(Fs::Md)).color(color).into()
}

/// Uma etapa na rota: o elo da corrente, a área e **o que fazer nela** — é o que distingue as cinco
/// passagens pela mesma cidade.
#[expect(clippy::too_many_arguments, reason = "cada argumento é uma parte da linha da etapa")]
fn step_row<'a>(
    theme: Theme,
    dict: Dictionary,
    pace: Pace,
    view: GameView<'_>,
    step: &GuideStep,
    link: Link,
    first: bool,
    last: bool,
) -> Element<'a, Message> {
    let (icon, ink) = match link {
        Link::Done => (Icon::Check, tk::OK),
        Link::Here => (step_icon(step), tk::FORGE_TEXT),
        Link::Ahead => (step_icon(step), tk::MUTED),
    };
    let mark = container(widgets::glyph(theme, icon, theme.px(14.0), ink))
        .width(Length::Fixed(theme.px(34.0)))
        .height(Length::Fixed(theme.px(STEP_ROW)))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center);
    let color = match link {
        Link::Done => tk::MUTED,
        Link::Here => tk::TITLE,
        Link::Ahead => tk::TEXT_2,
    };
    let line = |content: String, size: Fs, color: Color| {
        text(content)
            .font(tk::body_font())
            .size(theme.fs(size))
            .line_height(1.22)
            .wrapping(text::Wrapping::None)
            .color(color)
    };
    // O que sobra da linha para o texto, e quantas letras cabem nele em cada tamanho (a largura média
    // de uma letra da EB Garamond, medida na captura).
    let room = route_width(theme) - 142.0;
    let fits = |letter: f32| (room / letter) as usize;
    let words = column![
        line(widgets::ellipsis(&view.area_name(&step.area), fits(8.0)), Fs::Md, color),
        line(widgets::ellipsis(&view.localize(&step.title), fits(6.3)), Fs::Xs, tk::MUTED),
    ];
    let mut face = row![
        stack![ornaments::chain(theme, pace, link, first, last), mark],
        container(words).width(Length::Fill).clip(true),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center);
    if !step_rewards(view, &dict, step).is_empty() {
        let tint = if link == Link::Done { tk::COPPER_DIM } else { tk::COPPER_2 };
        face = face.push(widgets::glyph(theme, Icon::Gift, theme.px(16.0), tint));
    }
    button(face)
        .width(Length::Fill)
        .height(Length::Fixed(theme.px(STEP_ROW)))
        .padding(Padding { left: theme.px(8.0), right: theme.px(12.0), ..Padding::ZERO })
        .on_press(Message::Go(step.id.clone()))
        .style(move |_, status| {
            let lit = Touch::of(status).lit();
            let background = if link == Link::Here {
                Some(tk::here())
            } else if lit {
                Some(tk::horizontal(&[
                    (0.0, tk::with_alpha(tk::COPPER_DIM, 0.28)),
                    (1.0, tk::with_alpha(tk::COPPER_DIM, 0.0)),
                ]))
            } else {
                None
            };
            button::Style {
                background,
                border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

/// O que cada ícone da rota quer dizer.
fn legend<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    let entries = [
        (Icon::Skull, "camp.leg.boss", tk::COPPER_2),
        (Icon::Plus, "camp.leg.optional", tk::COPPER_2),
        (Icon::Gift, "camp.leg.reward", tk::COPPER_2),
        (Icon::Bag, "camp.leg.town", tk::COPPER_2),
        (Icon::Route, "camp.leg.waypoint", tk::COPPER_2),
        (Icon::Chat, "camp.leg.npc", tk::COPPER_2),
        (Icon::Check, "camp.leg.done", tk::OK),
    ];
    let lines = entries.into_iter().fold(
        Column::new().spacing(theme.px(6.0)),
        |lines, (icon, key, tint)| {
            lines.push(
                row![
                    widgets::glyph(theme, icon, theme.px(16.0), tint),
                    text(dict.t(key)).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
                ]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center),
            )
        },
    );
    let card = container(lines)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(12.0), theme.px(16.0)]))
        .style(card_style);
    container(card)
        .padding(Padding {
            left: theme.px(26.0),
            right: theme.px(16.0),
            bottom: theme.px(10.0),
            ..Padding::ZERO
        })
        .into()
}

/// O painel por cima da ilustração: escuro o bastante para ler, sem esconder a cena.
fn card_style(_: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(tk::with_alpha(tk::PANEL, 0.9))),
        border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
        ..Default::default()
    }
}

/// O objetivo de agora: onde, o que fazer e como.
fn objective<'a>(scene: Scene<'_>, step: &GuideStep) -> Element<'a, Message> {
    let Scene { theme, dict, pace, config, progress, game, .. } = scene;
    let view = progress.view(config);
    let key = motion::key(&step.id);
    let rise = theme.px(16.0);

    let mut head = Row::new()
        .spacing(theme.px(16.0))
        .align_y(Alignment::Center)
        .push(widgets::eyebrow(theme, &dict.t("camp.currentGoal")));
    if game.area_id.as_deref().is_some_and(|area| area.eq_ignore_ascii_case(&step.area)) {
        head = head.push(here_chip(theme, dict));
    }

    let mut words = Column::new()
        .spacing(theme.px(8.0))
        .push(head)
        .push(
            motion::reveal(
                pace,
                key,
                text(view.area_name(&step.area))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::X3l))
                    .line_height(1.18),
            )
            .delay(40)
            .rise(rise)
            .cool(tk::TITLE),
        )
        .push(ornaments::wire(theme, pace, key, 260.0))
        .push(
            motion::reveal(
                pace,
                key,
                text(view.localize(&step.title))
                    .font(tk::title_font())
                    .size(theme.fs(Fs::Xl))
                    .line_height(1.3),
            )
            .delay(100)
            .rise(rise)
            .fade(tk::TITLE),
        );
    for note in &step.notes {
        words = words.push(
            motion::reveal(
                pace,
                key,
                text(view.localize(note)).font(tk::body_font()).size(theme.fs(Fs::Lg)).line_height(1.36),
            )
            .delay(160)
            .rise(rise)
            .fade(tk::TEXT_2),
        );
    }
    words.into()
}

/// `Você está aqui`.
fn here_chip<'a>(theme: Theme, dict: Dictionary) -> Element<'a, Message> {
    container(
        row![
            widgets::glyph(theme, Icon::Pin, theme.px(13.0), tk::COPPER_2),
            text(dict.t("campaign.youAreHere"))
                .font(tk::body_font())
                .size(theme.fs(Fs::Xs))
                .color(tk::COPPER_2),
        ]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([theme.px(2.0), theme.px(12.0)]))
    .style(|_| container::Style {
        background: Some(Background::Color(tk::with_alpha(tk::BG, 0.6))),
        border: Border { color: tk::LINE_2, width: 1.0, radius: 999.0.into() },
        ..Default::default()
    })
    .into()
}

/// O que a etapa dá, o que há de opcional e a dica do vendedor. `None` quando não há nada a mostrar:
/// aí a ilustração respira.
fn cards<'a>(scene: Scene<'_>, step: &GuideStep) -> Option<Element<'a, Message>> {
    let Scene { theme, dict, pace, config, progress, .. } = scene;
    let view = progress.view(config);
    let key = motion::key(&step.id);
    let say = |content: String, size: Fs, color: Color| {
        text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
    };
    let card = |title: &str, body: Column<'a, Message>, max: f32, portion: u16, delay: u64| {
        let face = container(
            column![widgets::eyebrow(theme, title), body].spacing(theme.px(6.0)).width(Length::Fill),
        )
        .padding(Padding::from([theme.px(14.0), theme.px(22.0)]))
        .style(card_style);
        // O limite vai na caixa de dentro: a de fora é uma fração da fila, e fração ignora limite.
        let face = motion::reveal(pace, key, face).delay(delay).rise(theme.px(16.0));
        container(container(face).max_width(theme.px(max))).width(Length::FillPortion(portion))
    };
    let mut items: Vec<container::Container<'a, Message>> = Vec::new();

    let groups = step_rewards(view, &dict, step);
    if !groups.is_empty() {
        let body = groups.iter().fold(Column::new().spacing(theme.px(4.0)), |body, group| {
            let mut line = Column::new().push(say(item_names(&group.items), Fs::Md, tk::BLUE));
            if let Some(from) = &group.from {
                line = line.push(say(from.clone(), Fs::Xs, tk::MUTED));
            }
            body.push(line)
        });
        items.push(card(&dict.t("camp.rewardHere"), body, 360.0, 2, 200));
    }

    if config.guide.show_optionals && !step.optionals.is_empty() {
        let body = step.optionals.iter().fold(Column::new().spacing(theme.px(4.0)), |body, optional| {
            let optional = rewards::optional(view, &dict, optional);
            body.push(
                row![
                    say(optional.text, Fs::Md, tk::TEXT).width(Length::FillPortion(3)),
                    say(item_names(&optional.reward), Fs::Sm, tk::BLUE)
                        .width(Length::FillPortion(2))
                        .align_x(iced::alignment::Horizontal::Right),
                ]
                .spacing(theme.px(16.0)),
            )
        });
        items.push(card(&dict.t("camp.optionals"), body, 540.0, 3, 260));
    }

    if in_town(step) {
        let favorites =
            config.regex.saved.iter().filter(|s| s.fav == Some(true) && !s.variants.is_empty()).count();
        let hotkey = match config.hotkeys.regex_menu.as_str() {
            "" => "F6",
            key => key,
        };
        let open = button(
            text(dict.tp("camp.openWith", &[("key", hotkey)]))
                .font(tk::body_font())
                .size(theme.fs(Fs::Sm)),
        )
        .padding(0)
        .on_press(Message::OpenRegex)
        .style(|_, status| button::Style {
            background: None,
            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::COPPER_2 },
            ..Default::default()
        });
        let body = column![
            say(dict.tp("camp.vendorFavs", &[("n", &favorites.to_string())]), Fs::Md, tk::TEXT),
            open,
        ];
        items.push(card(&dict.t("camp.vendor"), body, 360.0, 2, 260));
    }

    if items.is_empty() {
        return None;
    }
    let gap = theme.px(16.0);
    // Apertado, um embaixo do outro: três colunas estreitas quebram uma palavra por linha.
    Some(if tight(theme) && items.len() > 1 {
        items.into_iter().fold(Column::new().spacing(gap), Column::push).into()
    } else {
        items.into_iter().fold(Row::new().spacing(gap), Row::push).into()
    })
}

/// O cronômetro: começar/pausar, o total, o ato e o lugar no guia.
fn clock<'a>(scene: Scene<'_>, pages: &Pages<'_>) -> Element<'a, Message> {
    let Scene { theme, dict, progress, config, env, .. } = scene;
    let timer = progress.timer();
    let running = progress.timer_status(config, env) == TimerStatus::Running;
    let place = format!(
        "{} {} · {} / {} {}",
        dict.t("camp.actShort"),
        format_seconds(timer.act_seconds()),
        pages.index.map_or(0, |index| index + 1),
        pages.visible.len(),
        dict.t("camp.stepsWord"),
    );
    let total = text(format_seconds(timer.total_seconds()))
        .font(tk::body_font())
        .size(theme.fs(Fs::Xl))
        .line_height(1.1)
        .color(if running { tk::TITLE } else { tk::MUTED });
    row![
        widgets::icon_btn(theme, if running { Icon::Pause } else { Icon::Play }, Message::Timer),
        column![total, text(place).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::MUTED)]
            .align_x(Alignment::End),
    ]
    .spacing(theme.px(14.0))
    .align_y(Alignment::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    use gde_core::{GameData, UiLang};
    use gde_platform::JsonStore;

    struct Mesa {
        dir: std::path::PathBuf,
        config: AppConfig,
        progress: Progress,
        game: LogState,
        env: TimerEnv,
    }

    impl Mesa {
        fn nova(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-campanha-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self {
                config: gde_core::config::prepare(None, UiLang::PtBr).config,
                progress: Progress::open(GameData::load().unwrap(), JsonStore::new(&dir, "state")),
                game: LogState::new(),
                env: TimerEnv::default(),
                dir,
            }
        }

        fn cena(&self, pace: Pace, lang: UiLang) -> Scene<'_> {
            Scene {
                theme: Theme::default(),
                dict: Dictionary::new(lang),
                pace,
                config: &self.config,
                progress: &self.progress,
                game: &self.game,
                env: &self.env,
            }
        }

        fn segue(&self, state: &mut State) -> Follow {
            state.follow(Theme::default(), &self.progress.pages(&self.config))
        }

        fn vai(&mut self, id: &str) {
            assert!(self.progress.go_to(id, &self.config, 0), "não há a etapa {id}");
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn ids(mesa: &Mesa) -> Vec<String> {
        mesa.progress.pages(&mesa.config).visible.iter().map(|p| p.step.id.clone()).collect()
    }

    #[test]
    fn o_que_mexe_no_guia_volta_como_pedido() {
        let mut tela = State::default();
        assert_eq!(tela.update(Message::Next), Action::Next);
        assert_eq!(tela.update(Message::Prev), Action::Prev);
        assert_eq!(tela.update(Message::Go("a1-07".into())), Action::Go("a1-07".into()));
        assert_eq!(tela.update(Message::Timer), Action::Timer);
        assert_eq!(tela.update(Message::OpenRegex), Action::OpenRegex);
        assert_eq!(tela.update(Message::Legend), Action::None, "o que é só da tela fica nela");
        assert!(tela.legend);
    }

    /// Recomeçar apaga o lugar do jogador: só com o "sim", e qualquer outra coisa desarma a pergunta.
    #[test]
    fn recomecar_pede_confirmacao() {
        let mut tela = State::default();
        assert_eq!(tela.update(Message::AskRestart), Action::None);
        assert!(tela.confirming);
        assert_eq!(tela.update(Message::Timer), Action::Timer);
        assert!(tela.confirming, "o cronômetro não tem nada a ver com a pergunta");
        assert_eq!(tela.update(Message::CancelRestart), Action::None);
        assert!(!tela.confirming);
        tela.update(Message::AskRestart);
        tela.update(Message::Next);
        assert!(!tela.confirming, "andar no guia desarma a pergunta");
        tela.update(Message::AskRestart);
        assert_eq!(tela.update(Message::Restart), Action::Restart);
        assert!(!tela.confirming);
    }

    #[test]
    fn espiar_um_ato_nao_sai_do_lugar_e_andar_volta() {
        let mut mesa = Mesa::nova("espiar");
        let mut tela = State::default();
        mesa.segue(&mut tela);
        tela.update(Message::Peek(3));
        mesa.segue(&mut tela);
        let pages = mesa.progress.pages(&mesa.config);
        assert_eq!(tela.shown_act(&pages), 3);
        assert_eq!(pages.current_act(), 1, "espiar não muda a etapa");
        drop(pages);
        mesa.vai("a1-05");
        mesa.segue(&mut tela);
        assert_eq!(tela.shown_act(&mesa.progress.pages(&mesa.config)), 1, "andou: volta ao ato da etapa");
    }

    /// "Nunca mova a lista por outro motivo": só rola quando a etapa de agora não está à vista.
    #[test]
    fn a_lista_so_rola_quando_a_etapa_some_da_vista() {
        let mut mesa = Mesa::nova("rolar");
        let theme = Theme::default();
        let linha = theme.px(STEP_ROW);
        let mut tela = State::default();
        let ids = ids(&mesa);
        assert_eq!(mesa.segue(&mut tela).scroll, None, "a primeira já está à vista");

        tela.update(Message::Scrolled { offset: 0.0, height: linha * 10.0 });
        mesa.vai(&ids[8]);
        assert_eq!(mesa.segue(&mut tela).scroll, None, "a nona cabe nas dez linhas");
        mesa.vai(&ids[14]);
        let alvo = mesa.segue(&mut tela).scroll.expect("a décima quinta não está à vista");
        let topo = linha * 14.0;
        assert!(alvo <= topo && topo + linha <= alvo + linha * 10.0, "ficou à vista");

        // O jogador rolou para longe e nada mudou no guia: a lista fica onde ele deixou.
        tela.update(Message::Scrolled { offset: 0.0, height: linha * 10.0 });
        assert_eq!(mesa.segue(&mut tela).scroll, None);
    }

    #[test]
    fn a_lista_nao_rola_alem_do_fim() {
        let mut mesa = Mesa::nova("fim");
        let linha = Theme::default().px(STEP_ROW);
        let mut tela = State::default();
        tela.update(Message::Scrolled { offset: 0.0, height: linha * 10.0 });
        let ultima = mesa.progress.pages(&mesa.config).steps_of_act(1).last().unwrap().step.id.clone();
        mesa.vai(&ultima);
        let alvo = mesa.segue(&mut tela).scroll.unwrap();
        assert!((alvo - linha * 11.0).abs() < 0.5, "21 etapas, 10 à vista: {alvo}");
    }

    #[test]
    fn a_ilustracao_e_pedida_uma_vez_por_cena() {
        let mut mesa = Mesa::nova("arte");
        let mut tela = State::default();
        assert_eq!(mesa.segue(&mut tela).art, Some(1));
        assert_eq!(mesa.segue(&mut tela).art, None, "já foi pedida");
        let ato2 = mesa.progress.pages(&mesa.config).steps_of_act(2)[0].step.id.clone();
        mesa.vai(&ato2);
        assert_eq!(mesa.segue(&mut tela).art, Some(2));
        // A do Ato 1 chegou atrasada: não entra no lugar da do Ato 2.
        tela.update(Message::Art(1, art::decode(1)));
        assert!(tela.art.is_none());
        tela.update(Message::Art(2, art::decode(2)));
        assert_eq!(tela.art.as_ref().unwrap().0, 2);
    }

    /// Zerar o cronômetro também só com o "sim", e qualquer outra coisa desarma a pergunta.
    #[test]
    fn zerar_o_cronometro_pede_confirmacao() {
        let mut tela = State::default();
        tela.update(Message::AskTimerReset);
        assert!(tela.resetting);
        assert_eq!(tela.update(Message::CancelTimerReset), Action::None);
        assert!(!tela.resetting);
        tela.update(Message::AskTimerReset);
        tela.update(Message::Show(View::Rewards));
        assert!(!tela.resetting, "mudar de vista desarma");
        tela.update(Message::AskTimerReset);
        tela.update(Message::Art(1, None));
        assert!(tela.resetting, "uma ilustração que chega não é o jogador");
        assert_eq!(tela.update(Message::TimerReset), Action::TimerReset);
        assert!(!tela.resetting);
    }

    /// Da lista de recompensas e da tabela dos atos se vai direto para a etapa.
    #[test]
    fn ir_para_a_etapa_volta_para_a_progressao() {
        let mut tela = State::default();
        tela.update(Message::Show(View::Rewards));
        assert_eq!(tela.update(Message::Open("a1-07".into())), Action::Go("a1-07".into()));
        assert_eq!(tela.view, View::Progress);
    }

    #[test]
    fn o_aviso_da_planilha_conta_como_foi_e_some_sozinho() {
        let mut tela = State::default();
        let dict = Dictionary::new(UiLang::PtBr);
        let agora = Instant::now();
        tela.exported(Ok("/casa/campanhas.csv".into()), dict, agora);
        assert!(tela.notice.as_ref().unwrap().0.contains("/casa/campanhas.csv"));
        tela.exported(Err("disco cheio".into()), dict, agora);
        assert!(tela.notice.as_ref().unwrap().0.contains("disco cheio"));
        tela.tick(agora + NOTICE - Duration::from_millis(1));
        assert!(tela.notice.is_some());
        tela.tick(agora + NOTICE);
        assert!(tela.notice.is_none());
    }

    /// A janela fechou: a ilustração é solta, e a que ainda estava abrindo não volta a ocupar memória.
    #[test]
    fn solta_a_ilustracao_nao_volta_sozinha() {
        let mesa = Mesa::nova("solta");
        let mut tela = State::default();
        assert_eq!(mesa.segue(&mut tela).art, Some(1));
        tela.update(Message::Art(1, art::decode(1)));
        assert!(tela.art.is_some());
        tela.release_art();
        assert!(tela.art.is_none());
        tela.update(Message::Art(1, art::decode(1)));
        assert!(tela.art.is_none(), "a que chegou atrasada é descartada");
        assert_eq!(mesa.segue(&mut tela).art, Some(1), "a janela que volta pede de novo");
    }

    #[test]
    fn os_atos_tem_nome_curto_e_o_progresso_bate() {
        let mesa = Mesa::nova("atos");
        let dict = Dictionary::new(UiLang::PtBr);
        let nomes: Vec<_> = (1..=7).map(|act| short_act(dict, act)).collect();
        assert_eq!(nomes, ["I", "II", "III", "IV", "Int. I", "Int. II", "Int. III"]);
        let mut mesa = mesa;
        assert_eq!(act_done(&mesa.progress.pages(&mesa.config), 1), 0.0);
        let ids = ids(&mesa);
        mesa.vai(&ids[7]);
        let feito = act_done(&mesa.progress.pages(&mesa.config), 1);
        assert!((feito - 7.0 / 21.0).abs() < 1e-6, "{feito}");
        assert_eq!(act_done(&mesa.progress.pages(&mesa.config), 2), 0.0);
        let ato2 = mesa.progress.pages(&mesa.config).steps_of_act(2)[0].step.id.clone();
        mesa.vai(&ato2);
        assert_eq!(act_done(&mesa.progress.pages(&mesa.config), 1), 1.0);
    }

    #[test]
    fn toda_etapa_tem_icone_e_cidade_vira_bolsa() {
        let data = GameData::load().unwrap();
        for step in data.view(UiLang::PtBr, Default::default()).all_steps() {
            let icon = step_icon(step.step);
            if step.step.kind == StepKind::Quest {
                let esperado = if in_town(step.step) { Icon::Bag } else { Icon::Chat };
                assert_eq!(icon, esperado, "{}", step.step.id);
            }
        }
    }

    /// A tela monta em todas as etapas, nos dois idiomas, com e sem movimento, e em todas as vistas.
    #[test]
    fn a_tela_monta_em_todas_as_etapas() {
        let mut mesa = Mesa::nova("monta");
        let tela = State::default();
        for id in ids(&mesa) {
            mesa.vai(&id);
            for lang in UiLang::ALL {
                let _ = tela.view(mesa.cena(Pace::STILL, lang));
            }
        }
        for view in [View::Progress, View::Rewards, View::Performance, View::Settings] {
            for largura in [800.0, 1200.0, 2400.0] {
                let mut tela = State::default();
                tela.update(Message::Show(view));
                tela.update(Message::Legend);
                tela.update(Message::AskRestart);
                tela.update(Message::AskTimerReset);
                tela.exported(Ok("/tmp/x.csv".into()), Dictionary::new(UiLang::En), Instant::now());
                let cena = Scene { theme: Theme::for_width(largura), ..mesa.cena(Pace::POSED, UiLang::PtBr) };
                let _ = tela.view(cena);
            }
        }
    }

    #[test]
    fn os_textos_da_tela_existem_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            let vistas = [View::Progress, View::Rewards, View::Performance, View::Settings];
            let das_vistas = vistas.into_iter().map(View::label_key);
            let categorias = gde_core::campaign::CATEGORIES.map(gde_core::campaign::category_id);
            for categoria in categorias {
                for chave in [format!("camp.cat.{categoria}"), format!("camp.cat.{categoria}Sub")] {
                    assert!(dict.has(&chave), "falta {chave} em {}", lang.tag());
                }
            }
            for chave in das_vistas.chain([
                "camp.sum.passive", "camp.collected", "campaign.goTo", "camp.totalTime", "camp.actTime",
                "camp.bestRun", "camp.progress", "camp.compare", "camp.col.act", "camp.col.progress",
                "camp.col.current", "camp.col.record", "camp.col.diff", "camp.chart", "camp.perf.empty",
                "timer.idle", "timer.running", "timer.paused", "timer.finished", "timer.start", "timer.pause",
                "timer.resume", "timer.reset", "timer.resetConfirm", "timer.exportCsv", "timer.openFolder",
                "timer.saved", "timer.saveFail", "timer.reason.manual", "timer.reason.focus", "timer.reason.afk",
                "timer.reason.hideout", "timer.reason.login", "timer.reason.endgame", "settings.guide", "settings.leagueStart",
                "settings.showOptionals", "settings.autoAdvance", "settings.timer", "settings.timerEnabled",
                "settings.autoStart", "settings.pauseFocus", "settings.focusUnavailable", "settings.pauseAfk",
                "settings.afkSeconds", "settings.pauseHideout", "settings.hud", "settings.hudEnabled",
                "settings.hudOnlyGame", "settings.hudCampaignOnly", "settings.hudTimers", "settings.hudOpacity",
                "fs.leagueStart.d", "fs.showOptionals.d", "fs.autoAdvance.d", "fs.autoStart.d", "fs.hud.d",
                "fs.hudCampaignOnly.d", "fs.hudPos", "fs.hudPos.d", "fs.hudPos.btn", "set.group.ovKeys",
                "set.ovKeys.d", "settings.hk.prev", "settings.hk.next", "settings.hk.pause", "settings.hk.toggleHud",
                "camp.currentGoal", "camp.rewardHere", "camp.optionals", "camp.vendor", "camp.vendorFavs",
                "camp.openWith", "camp.stepInAct", "acts.steps", "camp.resetYes", "tools.cancel",
                "campaign.resetConfirm", "campaign.back", "campaign.next", "campaign.end",
                "campaign.nextDestination", "campaign.youAreHere", "camp.actShort", "camp.stepsWord",
                "level.none", "level.char", "act.interludeShort", "camp.leg.boss", "camp.leg.optional",
                "camp.leg.reward", "camp.leg.town", "camp.leg.waypoint", "camp.leg.npc", "camp.leg.done",
            ]) {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }
}
