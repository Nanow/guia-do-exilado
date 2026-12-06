//! A aba PoB2 (Fase C4 de `docs/PLANO_COMPARADOR_POB2.md`; o lugar foi decidido na C3): entre Craft e Economia, com
//! duas subabas, Comparar ([`compare`]) e Buscar upgrade ([`upgrade`], a C5).
//!
//! O PoB2 que o jogador instalou faz as contas; esta aba escolhe a pasta e a build, mostra o resumo, testa um item
//! colado e mostra a última comparação feita no jogo. O motor em si e o card por cima do jogo ficam no
//! [`crate::comparator`].

pub mod compare;
pub mod upgrade;

use std::collections::HashMap;

use iced::widget::{column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::Dictionary;

use crate::comparator;
use crate::motion::{self, Pace};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets;

/// As subabas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sub {
    #[default]
    Compare,
    Upgrade,
}

impl Sub {
    pub const ALL: [Self; 2] = [Self::Compare, Self::Upgrade];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Compare => "pob.tab.compare",
            Self::Upgrade => "pob.tab.upgrade",
        }
    }

    /// A subaba pedida por `GDE_POB` (só para o modo captura).
    fn from_env() -> Self {
        match std::env::var("GDE_POB").as_deref() {
            Ok("upgrade") => Self::Upgrade,
            _ => Self::Compare,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Open(Sub),
    Compare(compare::Message),
    Upgrade(upgrade::Message),
}

/// O que a aba não resolve sozinha.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    SaveConfig,
    /// Compare este item colado no motor.
    Compare(String),
    /// Um pedido da busca de upgrades (a C5).
    Upgrade(upgrade::Action),
    /// Abra este endereço no navegador (a página de onde baixar o PoB2).
    Open(String),
}

#[derive(Debug, Default)]
pub struct State {
    sub: Sub,
    pub compare: compare::State,
    pub upgrade: upgrade::State,
    /// Um pedido de fora (o popup da omnikey) quer a janela do Guia à vista.
    reveal: bool,
}

/// O que a aba precisa para se desenhar.
pub struct Scene<'a> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'a AppConfig,
    /// Quantos minutos faltam para o PoB2 fechar sozinho (`None`: fechado).
    pub closes_in: Option<u64>,
    /// Os ícones do jogo (o `icons.json`: nome em inglês, minúsculo → arquivo), para as moedas dos preços.
    pub icons: &'a HashMap<String, String>,
}

impl State {
    pub fn from_env() -> Self {
        Self { sub: Sub::from_env(), ..Self::default() }
    }

    pub fn sub(&self) -> Sub {
        self.sub
    }

    /// A aba abriu: procura de novo o PoB2 e as builds (pega a build que o jogador acabou de salvar).
    pub fn opened(&mut self, config: &AppConfig) {
        self.compare.scan_config(&config.pob);
    }

    /// Procura o PoB2 se ainda não procurou (o card precisa saber onde ele está).
    pub fn ensure_scanned(&mut self, config: &AppConfig) {
        if !self.compare.scanned() {
            self.compare.scan_config(&config.pob);
        }
    }

    /// Abre esta subaba.
    pub fn show(&mut self, sub: Sub) {
        self.sub = sub;
    }

    /// O "Buscar upgrade" do popup: a subaba abre com o item copiado (o slot sai da classe, em inglês), e a janela do
    /// Guia aparece.
    pub fn upgrade_item(&mut self, text: String, class: &str) {
        self.sub = Sub::Upgrade;
        self.upgrade.from_item(text, class);
        self.reveal = true;
    }

    /// A janela do Guia precisa aparecer (uma vez por pedido).
    pub fn take_reveal(&mut self) -> bool {
        std::mem::take(&mut self.reveal)
    }

    pub fn update(&mut self, message: Message, config: &mut AppConfig) -> Action {
        match message {
            Message::Open(sub) => {
                self.sub = sub;
                if sub == Sub::Compare {
                    self.compare.scan_config(&config.pob);
                }
                Action::None
            }
            Message::Compare(message) => match self.compare.update(message, &mut config.pob) {
                compare::Action::None => Action::None,
                compare::Action::SaveConfig => Action::SaveConfig,
                compare::Action::Compare(text) => Action::Compare(text),
                compare::Action::Open(url) => Action::Open(url),
                compare::Action::Upgrade(slot) => {
                    self.sub = Sub::Upgrade;
                    self.upgrade.pick_slot(&slot);
                    Action::None
                }
            },
            Message::Upgrade(message) => match self.upgrade.update(message, config) {
                upgrade::Action::None => Action::None,
                // "Abrir em Comparar": o anúncio vai para o "Testar um item" e passa pelo motor.
                upgrade::Action::Compare(text) => {
                    self.sub = Sub::Compare;
                    self.compare.load_test(&text);
                    Action::Compare(text)
                }
                other => Action::Upgrade(other),
            },
        }
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, closes_in, icons } = scene;
        let mut title = row![
            column![
                text(dict.t("pob.title")).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::TITLE),
                text(dict.t("pob.intro")).font(tk::body_font()).size(theme.fs(Fs::Md)).color(tk::TEXT_2),
            ]
            .spacing(theme.px(6.0))
            .width(Length::Fill),
        ]
        .spacing(theme.px(16.0))
        .align_y(Alignment::Center);
        if let Some(min) = closes_in {
            title = title.push(widgets::state_pill(
                theme,
                dict.tp("pob.status.open", &[("min", &min.max(1).to_string())]),
                Fs::Sm,
                tk::OK,
            ));
        }
        let tabs = widgets::segmented(
            theme,
            pace,
            380.0,
            Sub::ALL.iter().map(|sub| (dict.t(sub.label_key()), Message::Open(*sub))).collect(),
            Sub::ALL.iter().position(|sub| *sub == self.sub),
        );
        let key = config.hotkeys.pob_compare.trim();
        let game = config.ui.game_names;
        let body: Element<'a, Message> = match self.sub {
            Sub::Compare => self.compare.view(theme, dict, pace, game, key).map(Message::Compare),
            Sub::Upgrade => {
                let build = match self.compare.setup() {
                    comparator::Setup::Ready { build, .. } => {
                        build.file_stem().map(|name| name.to_string_lossy().into_owned())
                    }
                    _ => None,
                };
                let scene = upgrade::Scene { theme, dict, pace, config, build, icons };
                self.upgrade.view(scene).map(Message::Upgrade)
            }
        };
        let body = motion::reveal(pace, motion::key(self.sub.label_key()), body).rise(theme.px(12.0)).veil(tk::BG);
        let page = column![title, tabs, Space::new().height(theme.px(2.0)), body].spacing(theme.px(16.0));
        let page = container(page).width(Length::Fill).max_width(theme.px(980.0)).padding(Padding {
            top: theme.px(34.0),
            right: theme.px(30.0),
            bottom: theme.px(30.0),
            left: theme.px(36.0),
        });
        scrollable(container(page).width(Length::Fill).center_x(Length::Fill))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill)
            .into()
    }
}
