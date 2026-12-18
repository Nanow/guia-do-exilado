//! O PoB2 dentro da Minha build: as subabas Comparar ([`compare`]) e Buscar upgrade ([`upgrade`]). Foi aba própria, entre
//! Craft e Economia, até 18/12/2026 (o canvas "Minha build com o PoB2 dentro"): duas abas para a mesma build.
//!
//! O PoB2 que o jogador instalou faz as contas; aqui ficam o item testado, a última comparação feita no jogo e a busca
//! de upgrades. A linha das subabas, a faixa da build e o "Trocar de build" são da [`crate::screens::mine`], que desenha
//! estas telas por dentro; a build das contas é a seguida ([`compare::Basis`]). O motor em si e o card por cima do jogo
//! ficam no [`crate::comparator`]. Sem o PoB2 ou sem build salva, o "Antes de começar", com os passos.

pub mod compare;
pub(crate) mod look;
pub mod upgrade;
mod wanted;

use iced::widget::{column, container, scrollable};
use iced::{Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::Dictionary;

use crate::motion::{self, Pace};
use crate::theme::{self as tk, Theme};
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

    pub const fn label_key(self) -> &'static str {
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
    /// Mostre o item deste slot (o nome do PoB2) nas Etapas.
    Stage(String),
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
    /// Há build seguida: o Comparar leva ao slot dela nas Etapas.
    pub followed: bool,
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

    /// De que build são as contas daqui em diante ([`compare::Basis`]). Outra build: a busca larga o que era da anterior.
    pub fn set_basis(&mut self, basis: compare::Basis, config: &AppConfig) {
        let before = self.compare.build_path().map(std::path::Path::to_path_buf);
        self.compare.set_basis(basis, &config.pob);
        if self.compare.build_path() != before.as_deref() {
            self.upgrade.skill_changed(upgrade::Build::of(&self.compare), false);
        }
    }

    /// Abre esta subaba. Entrando ou saindo do Comparar, o item que chegou do jogo já foi visto.
    pub fn show(&mut self, sub: Sub) {
        if sub == Sub::Compare || self.sub == Sub::Compare {
            self.compare.seen();
        }
        self.sub = sub;
    }

    /// O "Buscar upgrade" de um item das Etapas: a subaba abre no slot dele (o nome do PoB2).
    pub fn upgrade_slot(&mut self, slot: &str) {
        self.show(Sub::Upgrade);
        self.upgrade.pick_slot(slot);
    }

    /// O "Testar outro item aqui" das Etapas: o Comparar abre, e o próximo item testado já mostra o slot.
    pub fn test_slot(&mut self, slot: &str) {
        self.show(Sub::Compare);
        self.compare.aim_at(slot);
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
                self.show(sub);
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
                    self.upgrade_slot(&slot);
                    Action::None
                }
                compare::Action::Stage(slot) => Action::Stage(slot),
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

    /// A bancada da subaba aberta: as três colunas, que ocupam a altura toda, e a faixa de baixo, com as resistências e o
    /// PoB2. As subabas, a faixa da build e os quadros que abrem por cima são da Minha build.
    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, closes_in, data, followed } = scene;
        let body: Element<'a, Message> = match self.sub {
            Sub::Compare => {
                let view = compare::View {
                    theme,
                    dict,
                    pace,
                    game: config.ui.game_names,
                    key: config.hotkeys.pob_compare.trim(),
                    closes_in,
                    data,
                    followed,
                };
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
        column![
            container(body).height(Length::Fill).padding(Padding {
                top: theme.px(14.0),
                right: theme.px(look::SIDE),
                bottom: 0.0,
                left: theme.px(look::SIDE),
            }),
            container(self.compare.foot(theme, dict, closes_in).map(Message::Compare))
                .padding(Padding::from([theme.px(12.0), theme.px(look::SIDE)])),
        ]
        .height(Length::Fill)
        .into()
    }

    /// O "Antes de começar" (sem o PoB2 ou sem build salva nele): os passos e o que as subabas fazem, numa página que
    /// rola.
    pub fn welcome<'a>(&'a self, theme: Theme, dict: Dictionary) -> Element<'a, Message> {
        let page = container(self.compare.welcome(theme, dict).map(Message::Compare))
            .width(Length::Fill)
            .max_width(theme.px(1240.0))
            .padding(Padding::from([theme.px(22.0), theme.px(look::SIDE)]));
        scrollable(container(page).width(Length::Fill).center_x(Length::Fill))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill)
            .into()
    }
}
