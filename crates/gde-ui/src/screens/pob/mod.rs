//! A aba PoB2 (Fase C4 de `docs/PLANO_COMPARADOR_POB2.md`; o lugar foi decidido na C3): entre Craft e Economia, com
//! duas subabas, Comparar ([`compare`]) e Buscar upgrade ([`upgrade`], a C5).
//!
//! O PoB2 que o jogador instalou faz as contas; esta aba escolhe a pasta e a build, mostra o resumo, testa um item
//! colado e mostra a última comparação feita no jogo. O motor em si e o card por cima do jogo ficam no
//! [`crate::comparator`].
//!
//! O desenho é o do canvas "PoB2 — interface aprimorada" (09/12/2026): a faixa da build em uso no topo das duas
//! subabas (com o "Trocar build", que abre a lista ali mesmo), o Comparar em duas colunas (o item à esquerda, o
//! resultado à direita, com as figuras dos itens) e o Buscar upgrade com os slots da build em grade. Sem o PoB2 ou sem
//! build salva, a aba mostra o "Antes de começar", com os passos.

pub mod compare;
pub(crate) mod look;
pub mod upgrade;
mod wanted;

use iced::widget::{column, container, mouse_area, row, scrollable, stack, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::Dictionary;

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
    /// O botão "Ajustes" do título: abre as Configurações › PoB2.
    Settings,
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
    /// Leia a área de transferência para o "Testar um item" (o botão Colar).
    Paste,
    /// Abra as Configurações › PoB2 (a pasta do PoB2 e a tecla).
    Settings,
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
    /// Os dados do jogo: as figuras dos itens e das moedas (o `icons.json`) e as bases, para achar a do item mágico.
    pub data: &'a GameData,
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
        let before = (self.compare.build_name(), self.compare.main_skill());
        let action = self.changed(message, config);
        let now = (self.compare.build_name(), self.compare.main_skill());
        if now != before {
            self.upgrade.skill_changed(upgrade::Build::of(&self.compare), now.0 == before.0);
        }
        action
    }

    fn changed(&mut self, message: Message, config: &mut AppConfig) -> Action {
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
                compare::Action::Paste => Action::Paste,
                compare::Action::Settings => Action::Settings,
                compare::Action::Upgrade(slot) => {
                    self.sub = Sub::Upgrade;
                    self.upgrade.pick_slot(&slot);
                    Action::None
                }
            },
            Message::Upgrade(message) => match self.upgrade.update(message, config, upgrade::Build::of(&self.compare)) {
                upgrade::Action::None => Action::None,
                upgrade::Action::PickSkill => {
                    self.compare.open_skills();
                    Action::None
                }
                upgrade::Action::SaveConfig => Action::SaveConfig,
                // "Abrir em Comparar": o anúncio vai para o "Testar um item" e passa pelo motor.
                upgrade::Action::Compare(text) => {
                    self.sub = Sub::Compare;
                    self.compare.load_test(&text);
                    Action::Compare(text)
                }
                other => Action::Upgrade(other),
            },
            Message::Settings => Action::Settings,
        }
    }

    /// A aba. Com o PoB2 e uma build, a bancada (o canvas "PoB2 — nova versão, com o espaço do Upgrader", 10/12/2026):
    /// as subabas e o "Ajustes" numa linha, a faixa da build, as três colunas da subaba aberta, que ocupam a altura toda,
    /// e a faixa de baixo com as resistências e o PoB2; a lista de builds e a das habilidades abrem por cima. Sem o PoB2
    /// ou sem build, o "Antes de começar", numa página que rola.
    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, closes_in, data } = scene;
        if !self.compare.ready() {
            return self.welcome(theme, dict);
        }
        let game = config.ui.game_names;
        let tabs = widgets::subtabs(
            theme,
            pace,
            Sub::ALL.iter().map(|sub| (dict.t(sub.label_key()), Message::Open(*sub))).collect(),
            Sub::ALL.iter().position(|sub| *sub == self.sub),
        );
        let tabs = row![tabs, Space::new().width(Length::Fill), widgets::settings_link(theme, dict.t("set.gear"), Message::Settings)]
            .spacing(theme.px(16.0))
            .height(Length::Fixed(theme.px(widgets::SUBTABS_HEIGHT)))
            .align_y(Alignment::Center);
        let tabs = container(tabs).padding(Padding {
            right: theme.px(look::SIDE),
            left: theme.px(look::LEFT),
            ..Padding::ZERO
        });
        let strip = container(self.compare.strip(theme, dict, game, data).map(Message::Compare)).padding(Padding {
            top: theme.px(10.0),
            right: theme.px(look::SIDE),
            bottom: theme.px(12.0),
            left: theme.px(look::LEFT),
        });
        let key = config.hotkeys.pob_compare.trim();
        let body: Element<'a, Message> = match self.sub {
            Sub::Compare => {
                let view = compare::View { theme, dict, pace, game, key, closes_in, data };
                self.compare.view(view).map(Message::Compare)
            }
            Sub::Upgrade => {
                let scene = upgrade::Scene {
                    theme,
                    dict,
                    pace,
                    config,
                    name: self.compare.build_name(),
                    build: upgrade::Build::of(&self.compare),
                    data,
                };
                self.upgrade.view(scene).map(Message::Upgrade)
            }
        };
        let body = motion::reveal(pace, motion::key(self.sub.label_key()), body).rise(theme.px(12.0)).veil(tk::BG);
        let page = column![
            tabs,
            strip,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            container(body).height(Length::Fill).padding(Padding {
                top: theme.px(14.0),
                right: theme.px(look::SIDE),
                bottom: 0.0,
                left: theme.px(look::SIDE),
            }),
            container(self.compare.foot(theme, dict, closes_in).map(Message::Compare))
                .padding(Padding::from([theme.px(12.0), theme.px(look::SIDE)])),
        ]
        .height(Length::Fill);
        match self.compare.popover(theme, dict, game, data) {
            // O quadro por cima: o clique fora dele (na bancada toda) fecha.
            Some(popover) => {
                let outside = mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill))
                    .on_press(Message::Compare(compare::Message::ClosePopover));
                stack![page, outside, popover.map(Message::Compare)].width(Length::Fill).height(Length::Fill).into()
            }
            None => page.into(),
        }
    }

    /// O "Antes de começar" (sem o PoB2 ou sem build salva nele): o título, os passos e o que a aba faz, numa página
    /// que rola.
    fn welcome<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let title = row![
            column![
                look::heading(theme, dict.t("pob.title"), Fs::X2l),
                look::say(theme, dict.t("pob.intro"), Fs::Md, tk::TEXT_2),
            ]
            .spacing(theme.px(4.0))
            .width(Length::Fill),
            widgets::settings_link(theme, dict.t("set.gear"), Message::Settings),
        ]
        .spacing(theme.px(16.0))
        .align_y(Alignment::Center);
        let page = column![title, self.compare.welcome(theme, dict).map(Message::Compare)].spacing(theme.px(16.0));
        let page = container(page).width(Length::Fill).max_width(theme.px(1240.0)).padding(Padding {
            top: theme.px(28.0),
            right: theme.px(36.0),
            bottom: theme.px(36.0),
            left: theme.px(36.0),
        });
        scrollable(container(page).width(Length::Fill).center_x(Length::Fill))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill)
            .into()
    }
}
