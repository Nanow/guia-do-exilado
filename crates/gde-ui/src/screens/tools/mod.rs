//! A aba Ferramentas — porte de `pages/tools` do app em Electron.
//!
//! Um menu lateral, como o das Configurações, com seis itens na ordem de lá: Macros, Craft (BETA), Profit
//! ("em breve", como lá), Alarmes, Notas e Trocas. Cada item é uma subtela com o próprio `Message` e o
//! próprio estado, num arquivo seu; este só escolhe qual aparece e repassa.
//!
//! Os alarmes, as notas e as trocas são da janela principal (o [`Desk`]), e não da tela: os alarmes tocam e
//! aparecem no HUD e nos widgets com a aba fechada.

pub mod alarms;
pub mod craft;
pub mod macros;
pub mod notes;
pub mod trades;

use std::time::Instant;

use iced::border::Radius;
use iced::widget::{column, container, row, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::{Dictionary, GameView};

use crate::motion::{self, Pace};
use crate::screens::coming_soon;
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon};

/// Os itens do menu lateral, na ordem do app atual.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Macros,
    Craft,
    Profit,
    Alarm,
    Notes,
    Trades,
}

impl Tab {
    pub const ALL: [Self; 6] = [Self::Macros, Self::Craft, Self::Profit, Self::Alarm, Self::Notes, Self::Trades];

    /// Chave do nome no dicionário (as mesmas do app atual).
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Macros => "tools.tab.macros",
            Self::Craft => "tools.tab.craft",
            Self::Profit => "tools.tab.profit",
            Self::Alarm => "tools.tab.alarm",
            Self::Notes => "tools.tab.notes",
            Self::Trades => "tools.tab.trades",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Macros => Icon::Chat,
            Self::Craft => Icon::Hammer,
            Self::Profit => Icon::Spark,
            Self::Alarm => Icon::Timer,
            Self::Notes => Icon::Book,
            Self::Trades => Icon::Coins,
        }
    }

    /// `GDE_TOOLS=alarm` abre direto nesse item — só serve ao modo captura, como a `GDE_TAB`.
    fn from_env() -> Self {
        let wanted = std::env::var("GDE_TOOLS").unwrap_or_default();
        Self::ALL
            .into_iter()
            .find(|tab| !wanted.is_empty() && tab.label_key().ends_with(wanted.as_str()))
            .unwrap_or_default()
    }
}

/// O desenho dos alarmes salvos e das notas, pelo nome gravado (o do `app-icon` do app atual). Os que o
/// porte não tem desenhado caem no mais parecido.
pub fn tool_icon(name: &str) -> Icon {
    match name {
        "bag" => Icon::Bag,
        "swords" | "sword" => Icon::Sword,
        "moon" => Icon::Moon,
        "flame" => Icon::Flame,
        "timer" => Icon::Timer,
        "gem" => Icon::Gem,
        "heart" => Icon::Heart,
        "star" => Icon::Star,
        "map" => Icon::Map,
        "shield" => Icon::Shield,
        "hammer" => Icon::Hammer,
        "skull" => Icon::Skull,
        "book" => Icon::Book,
        "target" => Icon::Compass,
        // A xícara do app atual: o desenho de bebida que o porte tem.
        "coffee" => Icon::Drop,
        _ => Icon::Edit,
    }
}

/// O que a tela recebe da raiz para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    /// Os nomes do jogo, no idioma do jogo.
    pub view: GameView<'s>,
    /// Os alarmes, as notas e as trocas.
    pub desk: &'s Desk,
    /// Agora, em milissegundos desde 1970: o tempo que falta de cada alarme.
    pub now: f64,
}

/// O que a tela pode mexer ao tratar uma mensagem.
pub struct Ctx<'c> {
    pub config: &'c mut AppConfig,
    /// Os alarmes, as notas e as trocas. Quem muda grava (`Desk::change`).
    pub desk: &'c mut Desk,
    pub view: GameView<'c>,
    pub now: f64,
    pub instant: Instant,
}

/// As teclas da aba, que a janela principal repassa quando nenhum campo as usou.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// Esc: fecha a revelação do profanado, ou solta o material (Craft).
    Escape,
    /// Ctrl+Z: desfaz o último passo (Craft).
    Undo,
}

#[derive(Debug, Clone)]
pub enum Message {
    Open(Tab),
    Key(Key),
    Macros(macros::Message),
    Craft(craft::Message),
    Alarms(alarms::Message),
    Notes(notes::Message),
    Trades(trades::Message),
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// A config mudou (as macros): grave.
    SaveConfig,
    /// Pôr este texto na área de transferência.
    Copy(String),
    /// Pedir ao poe.ninja as cotações do gasto da bancada (a resposta volta em `craft::Message::Prices`).
    LoadCraftPrices,
}

#[derive(Debug, Default)]
pub struct State {
    tab: Tab,
    macros: macros::State,
    craft: craft::State,
    alarms: alarms::State,
    notes: notes::State,
    trades: trades::State,
}

impl State {
    /// O estado de partida, com o item de `GDE_TOOLS` aberto.
    pub fn from_env() -> Self {
        Self { tab: Tab::from_env(), ..Self::default() }
    }

    /// O item aberto.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// O texto no editor das Notas, para os testes.
    #[cfg(test)]
    pub(crate) fn notes_text(&self) -> String {
        self.notes.text()
    }

    pub fn update(&mut self, message: Message, ctx: Ctx<'_>) -> Action {
        match message {
            Message::Open(tab) => {
                self.tab = tab;
                if tab == Tab::Notes {
                    self.notes.sync(&ctx.desk.tools);
                }
                // Como o `loadPrices()` do Craft de lá: na primeira vez que a bancada abre.
                if tab == Tab::Craft && self.craft.wants_prices() {
                    return Action::LoadCraftPrices;
                }
                Action::None
            }
            // Como o `@HostListener('window:keydown')` do Craft: as teclas só valem com ele aberto.
            Message::Key(key) => {
                if self.tab != Tab::Craft {
                    return Action::None;
                }
                let messages: &[craft::Message] = match key {
                    // Abrir a revelação já solta o material: fechar e soltar juntos é o mesmo que o app atual faz.
                    Key::Escape => &[craft::Message::CloseReveal, craft::Message::Cancel],
                    Key::Undo => &[craft::Message::Undo],
                };
                for message in messages {
                    let _ = self.craft.update(message.clone(), ctx.view, ctx.instant);
                }
                Action::None
            }
            Message::Macros(message) => {
                let dict = Dictionary::new(ctx.config.ui.lang).with_game(ctx.config.ui.game_names);
                let (desk, now) = (ctx.desk, ctx.now);
                match self.macros.update(message, ctx.config, dict, || desk.id(now)) {
                    macros::Outcome::None => Action::None,
                    macros::Outcome::Save => Action::SaveConfig,
                }
            }
            Message::Craft(message) => match self.craft.update(message, ctx.view, ctx.instant) {
                craft::Action::None => Action::None,
                craft::Action::Copy(text) => Action::Copy(text),
            },
            Message::Alarms(message) => {
                self.alarms.update(message, ctx);
                Action::None
            }
            Message::Notes(message) => {
                self.notes.update(message, ctx);
                Action::None
            }
            Message::Trades(message) => {
                self.trades.update(message, ctx);
                Action::None
            }
        }
    }

    /// O pulso de 250 ms: os avisos que somem sozinhos.
    pub fn tick(&mut self, now: Instant) {
        self.craft.tick(now);
    }

    /// A área de transferência respondeu a um [`Action::Copy`].
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        if self.tab == Tab::Craft {
            self.craft.copied(done, dict, now);
        }
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, view, desk, now } = scene;
        let menu = Tab::ALL.iter().fold(Column::new().spacing(theme.px(4.0)).width(Length::Fill), |menu, tab| {
            menu.push(widgets::side_item(theme, tab.icon(), dict.t(tab.label_key()), Message::Open(*tab), *tab == self.tab))
        });
        // A mesma coluna das Configurações: a folga de cima é onde a ponta do estandarte pende.
        let side_width = motion::lerp(210.0, 260.0, ((theme.room() - 0.75) / 0.2).clamp(0.0, 1.0));
        let side = container(menu).width(Length::Fixed(theme.px(side_width))).padding(Padding {
            top: theme.px(64.0),
            right: theme.px(14.0),
            bottom: theme.px(20.0),
            left: theme.px(26.0),
        });

        let body: Element<'a, Message> = match self.tab {
            Tab::Macros => self.macros.view(theme, dict, config).map(Message::Macros),
            Tab::Craft => {
                let scene = craft::Scene { theme, dict, pace, view };
                return frame(side, self.craft.view(scene).map(Message::Craft), self.tab, theme, pace, false);
            }
            // "Em breve", como no app atual: o selo da aba que ainda não chegou, dentro do menu.
            Tab::Profit => {
                let soon = coming_soon::view(
                    theme,
                    dict,
                    pace,
                    coming_soon::Coming {
                        icon: Icon::Spark,
                        title: dict.t("soon.profit.title"),
                        about: dict.t("soon.profit.desc"),
                        phase: dict.t("tools.tab.soon"),
                    },
                );
                return frame(side, soon, self.tab, theme, pace, false);
            }
            Tab::Alarm => self.alarms.view(theme, dict, pace, config.ui.lang, desk, now).map(Message::Alarms),
            Tab::Notes => self.notes.view(theme, dict, desk).map(Message::Notes),
            Tab::Trades => self.trades.view(theme, dict, view, config.ui.lang, desk).map(Message::Trades),
        };
        frame(side, body, self.tab, theme, pace, true)
    }
}

/// O menu, o fio e o conteúdo. `scroll`: a subtela rola inteira (o Craft cuida da própria rolagem).
fn frame<'a>(
    side: impl Into<Element<'a, Message>>,
    body: Element<'a, Message>,
    tab: Tab,
    theme: Theme,
    pace: Pace,
    scroll: bool,
) -> Element<'a, Message> {
    let page = container(body).width(Length::Fill).padding(Padding {
        top: theme.px(34.0),
        right: theme.px(30.0),
        bottom: theme.px(30.0),
        left: theme.px(36.0),
    });
    // Trocar de item: o conteúdo sobe de trás de um véu da cor do fundo, como nas Configurações.
    let page = motion::reveal(pace, motion::key(tab.label_key()), page).rise(theme.px(12.0)).veil(tk::BG);
    let content: Element<'a, Message> = if scroll {
        scrollable(page).direction(widgets::slim_bar()).style(widgets::slim_rail).height(Length::Fill).into()
    } else {
        container(page).height(Length::Fill).into()
    };
    row![side.into(), vertical_line(), container(content).width(Length::Fill)].height(Length::Fill).into()
}

/// O fio que separa o menu do conteúdo.
fn vertical_line<'a>() -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::with_alpha(tk::LINE, 0.7))),
            ..Default::default()
        })
        .into()
}

// ── pedaços comuns às subtelas ──

/// O cartão de uma parte da subtela (`.card` do app atual).
pub(crate) fn card<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    widgets::panel(content).padding(Padding::from([theme.px(14.0), theme.px(18.0)])).width(Length::Fill).into()
}

/// A cabeça de um cartão: ícone, título e, à direita, o que ela tiver.
pub(crate) fn card_head<'a, M: 'a>(
    theme: Theme,
    icon: Icon,
    title: String,
    right: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let mut line = Row::new()
        .spacing(theme.px(10.0))
        .align_y(iced::Alignment::Center)
        .push(widgets::glyph(theme, icon, theme.px(20.0), tk::COPPER_2))
        .push(container(text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE)).width(Length::Fill));
    if let Some(right) = right {
        line = line.push(right);
    }
    line.into()
}

/// Uma barra de progresso de 0 a 100.
pub(crate) fn bar<'a, M: 'a>(theme: Theme, pct: u32, color: Color) -> Element<'a, M> {
    let pct = pct.min(100) as u16;
    let radius = theme.px(3.0);
    let mut line = Row::new();
    if pct > 0 {
        line = line.push(container(Space::new().width(Length::Fill).height(Length::Fill)).width(Length::FillPortion(pct)).style(
            move |_| container::Style {
                background: Some(Background::Color(color)),
                border: Border { radius: Radius::new(radius), ..Default::default() },
                ..Default::default()
            },
        ));
    }
    if pct < 100 {
        line = line.push(Space::new().width(Length::FillPortion(100 - pct)));
    }
    container(line)
        .height(Length::Fixed(theme.px(6.0)))
        .width(Length::Fill)
        .style(move |_| container::Style {
            background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.06))),
            border: Border { radius: Radius::new(radius), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O fundo de uma linha dentro de um cartão (um alarme, um alarme salvo, uma troca).
pub(crate) fn tile_style(_: &iced::Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
        border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

/// Um rótulo pequeno em cima de um campo.
pub(crate) fn labeled<'a, M: 'a>(theme: Theme, label: String, input: impl Into<Element<'a, M>>) -> Element<'a, M> {
    column![text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED), input.into()]
        .spacing(theme.px(4.0))
        .into()
}

#[cfg(test)]
pub(crate) mod testes {
    use super::*;

    use std::sync::OnceLock;

    use gde_core::{GameData, UiLang};

    /// Uma pasta de teste que some no fim.
    pub(crate) struct Mesa(pub std::path::PathBuf);

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A config de fábrica e um [`Desk`] numa pasta própria.
    pub(crate) fn bancada(name: &str) -> (AppConfig, Desk, Mesa) {
        let dir = std::env::temp_dir().join(format!("gde-tela-ferramentas-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let config = gde_core::config::prepare(None, UiLang::PtBr).config;
        (config, Desk::open(&dir), Mesa(dir))
    }

    pub(crate) fn dados() -> &'static GameData {
        static DATA: OnceLock<GameData> = OnceLock::new();
        DATA.get_or_init(|| GameData::load().unwrap())
    }

    pub(crate) fn ctx<'c>(config: &'c mut AppConfig, desk: &'c mut Desk, now: f64) -> Ctx<'c> {
        let view = GameView { data: dados(), lang: config.ui.lang, names: config.ui.game_names };
        Ctx { config, desk, view, now, instant: Instant::now() }
    }

    #[test]
    fn o_menu_tem_os_seis_itens_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for tab in Tab::ALL {
                assert!(dict.has(tab.label_key()), "{lang:?}: {}", tab.label_key());
            }
        }
        let (mut config, mut desk, _mesa) = bancada("menu");
        let mut state = State::default();
        assert_eq!(state.tab(), Tab::Macros, "abre nas Macros, como o app atual");
        assert_eq!(state.update(Message::Open(Tab::Trades), ctx(&mut config, &mut desk, 0.0)), Action::None);
        assert_eq!(state.tab(), Tab::Trades);
    }

    #[test]
    fn mexer_numa_macro_pede_para_gravar_a_config() {
        let (mut config, mut desk, _mesa) = bancada("macros");
        let mut state = State::default();
        let action = state.update(Message::Macros(macros::Message::Move(0, false)), ctx(&mut config, &mut desk, 0.0));
        assert_eq!(action, Action::SaveConfig);
        assert_eq!(config.macros.items[1].id, "m-hideout");
    }

    #[test]
    fn as_teclas_so_valem_com_o_craft_aberto() {
        let (mut config, mut desk, _mesa) = bancada("teclas");
        let mut state = State::default();
        for key in [Key::Escape, Key::Undo] {
            assert_eq!(state.update(Message::Key(key), ctx(&mut config, &mut desk, 0.0)), Action::None);
        }
        // Abrir a bancada a primeira vez pede as cotações do gasto ao poe.ninja; a segunda, não.
        assert_eq!(state.update(Message::Open(Tab::Craft), ctx(&mut config, &mut desk, 0.0)), Action::LoadCraftPrices);
        assert_eq!(state.update(Message::Open(Tab::Craft), ctx(&mut config, &mut desk, 0.0)), Action::None);
        for key in [Key::Escape, Key::Undo, Key::Escape] {
            assert_eq!(state.update(Message::Key(key), ctx(&mut config, &mut desk, 0.0)), Action::None);
        }
        assert_eq!(state.tab(), Tab::Craft);
    }

    #[test]
    fn todo_desenho_gravado_tem_um_desenho_no_porte() {
        for name in gde_core::tools::PRESET_ICONS.iter().chain(gde_core::tools::NOTE_ICONS.iter()) {
            // Nenhum cai no padrão sem querer, menos o próprio `edit`.
            assert!(*name == "edit" || tool_icon(name) != Icon::Edit, "{name}");
        }
    }

    /// Cada item desenha nos dois idiomas, com alarmes, notas e trocas de verdade, sem cair.
    #[test]
    fn todo_item_desenha_com_dados() {
        let (mut config, mut desk, _mesa) = bancada("desenho");
        let id = desk.id(1.0);
        desk.change(|t| t.add_alarm(60_000.0, "chá", 1.0, id));
        let mut n = 0;
        let mut ids = move || {
            n += 1;
            gde_core::tools::uid(n)
        };
        desk.change(|t| t.add_note("map", "Farm", "texto", &["um".to_owned()], 1.0, &mut ids));
        desk.change_trades(|t| {
            t.push(gde_core::tools::Trade { qty: 1.0, currency: "Divine".into(), ..Default::default() });
        });
        for lang in UiLang::ALL {
            config.ui.lang = lang;
            let view = GameView { data: dados(), lang, names: config.ui.game_names };
            for tab in Tab::ALL {
                let state = State { tab, ..State::default() };
                let scene = Scene {
                    theme: Theme::default(),
                    dict: Dictionary::new(lang),
                    pace: Pace::POSED,
                    config: &config,
                    view,
                    desk: &desk,
                    now: 2.0,
                };
                let _ = state.view(scene);
            }
        }
    }
}
