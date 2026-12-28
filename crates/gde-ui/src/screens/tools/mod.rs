//! A aba Ferramentas — porte de `pages/tools` do app em Electron.
//!
//! Um menu lateral, como o das Configurações, com seis itens: Macros, Regex, Profit ("em breve", como no app em
//! Electron), Alarmes, Notas e Trocas (o PoB2, que nasceu aqui, virou a aba própria `screens::pob` na C4). Cada item é
//! uma subtela com o próprio `Message` e o próprio estado, num arquivo (ou pasta) seu; este só escolhe qual aparece e
//! repassa. O Craft, que morava aqui como "Craft (BETA)", virou aba própria do cabeçalho em 02/12/2026
//! ([`crate::screens::craft`]); a Regex fez o caminho contrário em 10/12/2026: era aba do cabeçalho e virou item daqui
//! ([`regex`]), com as três vistas dela (Criar, Biblioteca, Meus RegEx) no lugar do conteúdo.
//!
//! Os alarmes, as notas e as trocas são da janela principal (o [`Desk`]), e não da tela: os alarmes tocam e
//! aparecem no HUD e nos widgets com a aba fechada.

pub mod alarms;
pub mod macros;
pub mod notes;
pub mod regex;
pub mod trades;

use std::time::Instant;

use iced::border::Radius;
use iced::widget::{button, column, container, row, scrollable, text, Column, Row, Space};
use iced::{Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::{Dictionary, GameView};

use crate::motion::{self, Pace};
use crate::screens::coming_soon;
use crate::theme::{self as tk, Fs, Theme};
use crate::tools_desk::Desk;
use crate::widgets::{self, Icon, Touch};

/// Os itens do menu lateral, na ordem do app em Electron, com a Regex (que lá era aba do cabeçalho) logo depois das
/// Macros: as duas mandam texto para o jogo, e cada uma tem o seu menu rápido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Macros,
    Regex,
    Profit,
    Alarm,
    Notes,
    Trades,
}

impl Tab {
    pub const ALL: [Self; 6] = [Self::Macros, Self::Regex, Self::Profit, Self::Alarm, Self::Notes, Self::Trades];

    /// Chave do nome no dicionário (as mesmas do app em Electron; a da Regex é nova).
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Macros => "tools.tab.macros",
            Self::Regex => "tools.tab.regex",
            Self::Profit => "tools.tab.profit",
            Self::Alarm => "tools.tab.alarm",
            Self::Notes => "tools.tab.notes",
            Self::Trades => "tools.tab.trades",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Macros => Icon::Chat,
            // O mesmo da seção Regex nas Configurações.
            Self::Regex => Icon::Search,
            Self::Profit => Icon::Spark,
            Self::Alarm => Icon::Timer,
            Self::Notes => Icon::Book,
            Self::Trades => Icon::Coins,
        }
    }

    /// `GDE_TOOLS=alarm` abre direto nesse item — só serve ao modo captura, como a `GDE_TAB`. Com `GDE_TOOLS=regex`, o
    /// `GDE_SECTION` escolhe a vista da Regex ([`regex::State::from_env`]).
    fn from_env() -> Self {
        let wanted = std::env::var("GDE_TOOLS").unwrap_or_default();
        Self::ALL
            .into_iter()
            .find(|tab| !wanted.is_empty() && tab.label_key().ends_with(wanted.as_str()))
            .unwrap_or_default()
    }
}

/// O desenho dos alarmes salvos e das notas, pelo nome gravado (o do `app-icon` do app em Electron). Os que o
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
        // A xícara do app em Electron: o desenho de bebida que o porte tem.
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

#[derive(Debug, Clone)]
pub enum Message {
    Open(Tab),
    Macros(macros::Message),
    Regex(regex::Message),
    Alarms(alarms::Message),
    Notes(notes::Message),
    Trades(trades::Message),
    /// O "Ajustes" do menu: abre as Configurações › Ferramentas, ou as › Regex com a Regex aberta.
    Settings,
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// A config mudou (as macros): grave.
    SaveConfig,
    /// Abra as Configurações › Ferramentas (o som e o widget dos alarmes, as teclas).
    Settings,
    /// O que a Regex pede: gravar (as favoritas vão à dica do HUD), copiar, abrir as Configurações › Regex. Nunca
    /// [`regex::Action::None`].
    Regex(regex::Action),
}

#[derive(Debug, Default)]
pub struct State {
    tab: Tab,
    macros: macros::State,
    regex: regex::State,
    alarms: alarms::State,
    notes: notes::State,
    trades: trades::State,
}

impl State {
    /// O estado de partida, com o item de `GDE_TOOLS` aberto (e a vista da Regex de `GDE_SECTION`).
    pub fn from_env(config: &AppConfig) -> Self {
        Self { tab: Tab::from_env(), regex: regex::State::from_env(config), ..Self::default() }
    }

    /// O item aberto.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// Abre a Regex nas buscas guardadas: o "Abrir Regex" do vendedor da Campanha.
    pub fn show_regex_saved(&mut self) {
        self.tab = Tab::Regex;
        self.regex.show_saved();
    }

    /// Abre este item sem mais nada: o "‹ Voltar para Regex" das Configurações.
    pub fn show(&mut self, tab: Tab) {
        self.tab = tab;
    }

    /// O relógio da raiz: o aviso da Regex e o "Copiado" do gerador somem.
    pub fn tick(&mut self, now: Instant) {
        self.regex.tick(now);
    }

    /// O pedido da busca de tábuas ao site de trade: a raiz avisa que mandou e, depois, como foi.
    pub fn regex_trade(&mut self) -> &mut crate::screens::site::Trade {
        self.regex.trade()
    }

    /// A raiz tentou copiar o que a Regex pediu: ela conta ao jogador se deu certo.
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        self.regex.copied(done, dict, now);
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
            Message::Regex(message) => {
                let dict = Dictionary::new(ctx.config.ui.lang).with_game(ctx.config.ui.game_names);
                match self.regex.update(message, ctx.config, dict) {
                    regex::Action::None => Action::None,
                    action => Action::Regex(action),
                }
            }
            // Com a Regex aberta, o "Ajustes" leva à seção dela (o menu rápido e a tecla), como o botão que ela tinha
            // quando era aba.
            Message::Settings if self.tab == Tab::Regex => Action::Regex(regex::Action::Settings),
            Message::Alarms(alarms::Message::Settings) | Message::Settings => Action::Settings,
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

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, config, view, desk, now } = scene;
        let menu = Tab::ALL.iter().fold(Column::new().spacing(theme.px(4.0)).width(Length::Fill), |menu, tab| {
            menu.push(widgets::side_item(theme, tab.icon(), dict.t(tab.label_key()), Message::Open(*tab), *tab == self.tab))
        });
        // Os ajustes da aba (o som e o widget dos alarmes, as teclas) moram nas Configurações › Ferramentas.
        let menu = menu.push(Space::new().height(theme.px(10.0))).push(widgets::hairline(tk::with_alpha(tk::LINE, 0.7))).push(
            Space::new().height(theme.px(10.0)),
        );
        let menu = menu.push(widgets::side_item(theme, Icon::Gear, dict.t("set.gear"), Message::Settings, false));
        // A mesma coluna das Configurações: a folga de cima é onde a ponta do estandarte pende.
        let side_width = theme.px(motion::lerp(210.0, 260.0, ((theme.room() - 0.75) / 0.2).clamp(0.0, 1.0)));
        let side = container(menu).width(Length::Fixed(side_width)).padding(Padding {
            top: theme.px(64.0),
            right: theme.px(14.0),
            bottom: theme.px(20.0),
            left: theme.px(26.0),
        });

        let body: Element<'a, Message> = match self.tab {
            Tab::Macros => self.macros.view(theme, dict, config).map(Message::Macros),
            // A Regex ocupa o conteúdo inteiro, com as vistas em cima e as colunas que rolam cada uma por si: nem a
            // margem nem a rolagem das outras subtelas. As colunas dela se medem pelo lugar ao lado do menu (e do fio).
            Tab::Regex => {
                let theme = theme.without(side_width + 1.0);
                let regex = self.regex.view(regex::Scene { theme, dict, pace, config }).map(Message::Regex);
                return frame(side, regex, self.tab, theme, pace, Fit::Bare);
            }
            // "Em breve", como no app em Electron: o selo da aba que ainda não chegou, dentro do menu.
            Tab::Profit => {
                let soon = coming_soon::view(
                    theme,
                    dict,
                    pace,
                    coming_soon::Coming {
                        icon: Icon::Spark,
                        title: dict.t("soon.profit.title"),
                        about: dict.t("soon.profit.desc"),
                        when: dict.t("tools.tab.soon"),
                    },
                );
                return frame(side, soon, self.tab, theme, pace, Fit::Still);
            }
            Tab::Alarm => self.alarms.view(theme, dict, config.ui.lang, desk, now).map(Message::Alarms),
            Tab::Notes => self.notes.view(theme, dict, view, desk).map(Message::Notes),
            Tab::Trades => self.trades.view(theme, dict, view, config.ui.lang, desk, now).map(Message::Trades),
        };
        frame(side, body, self.tab, theme, pace, Fit::Scroll)
    }
}

/// Como a subtela se acomoda ao lado do menu.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    /// Com margem, rolando inteira (Macros, Alarmes, Notas, Trocas).
    Scroll,
    /// Com margem, parada (o "em breve" do Profit).
    Still,
    /// Sem margem nem rolagem: a subtela cuida das duas (a Regex).
    Bare,
}

/// O menu, o fio e o conteúdo.
fn frame<'a>(
    side: impl Into<Element<'a, Message>>,
    body: Element<'a, Message>,
    tab: Tab,
    theme: Theme,
    pace: Pace,
    fit: Fit,
) -> Element<'a, Message> {
    let page = container(body).width(Length::Fill);
    let page = match fit {
        Fit::Bare => page,
        Fit::Scroll | Fit::Still => page.padding(Padding {
            top: theme.px(34.0),
            right: theme.px(30.0),
            bottom: theme.px(30.0),
            left: theme.px(36.0),
        }),
    };
    // Trocar de item: o conteúdo sobe de trás de um véu da cor do fundo, como nas Configurações.
    let page = motion::reveal(pace, motion::key(tab.label_key()), page).rise(theme.px(12.0)).veil(tk::BG);
    let content: Element<'a, Message> = if fit == Fit::Scroll {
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

/// A cabeça de um cartão: ícone, título e, à direita, o que ela tiver (a busca de upgrade da aba PoB2 usa).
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

/// O cartão de uma parte da subtela (`.card` do app em Electron), com o respiro do redesenho de 11/12/2026 (Alarmes,
/// Notas e Trocas, canvas "Alarmes, notas e trocas").
pub(crate) fn sheet<'a, M: 'a>(theme: Theme, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    widgets::panel(content).padding(Padding::from([theme.px(20.0), theme.px(22.0)])).width(Length::Fill).into()
}

/// O alto de uma subtela: o nome dela em título, a frase do que ela faz e, à direita, o que ela tiver (o estado do som
/// e do alarme no jogo, o "salvo sozinho"). Toma o lugar do cartão de rodapé que só dizia onde moravam os ajustes.
pub(crate) fn page_head<'a, M: 'a>(
    theme: Theme,
    title: String,
    about: String,
    right: Option<Element<'a, M>>,
) -> Element<'a, M> {
    let words = column![
        text(title).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::TITLE),
        text(about).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::MUTED),
    ]
    .spacing(theme.px(4.0));
    let mut line = Row::new()
        .spacing(theme.px(16.0))
        .align_y(iced::Alignment::End)
        .push(container(words).width(Length::Fill));
    if let Some(right) = right {
        line = line.push(right);
    }
    line.into()
}

/// O rótulo de um cartão: versal espaçada em cobre (o "rótulo" do design system), sem ícone.
pub(crate) fn card_label<'a, M: 'a>(theme: Theme, label: &str) -> Element<'a, M> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER).into()
}

/// A bolinha de um estado: verde ligado, apagada desligado.
pub(crate) fn dot<'a, M: 'a>(theme: Theme, color: Color) -> Element<'a, M> {
    let side = theme.px(8.0);
    container(Space::new().width(side).height(side))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(tk::RADIUS_PILL), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// Um estado em pílula, só para ler (o som, o alarme por cima do jogo): a bolinha e o nome.
pub(crate) fn status_pill<'a, M: 'a>(theme: Theme, on: bool, label: String) -> Element<'a, M> {
    container(
        row![
            dot(theme, if on { tk::OK } else { tk::MUTED }),
            text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([theme.px(4.0), theme.px(12.0)]))
    .style(|_| container::Style {
        border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_PILL) },
        ..Default::default()
    })
    .into()
}

/// Um link com ícone na frente, em cobre claro (o "Guardar este tempo em Meus alarmes"). `None` apaga.
pub(crate) fn icon_link<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, message: Option<M>) -> Element<'a, M> {
    let on = message.is_some();
    let tint = if on { tk::COPPER_2 } else { tk::faded(tk::MUTED) };
    button(
        row![widgets::glyph(theme, icon, theme.px(15.0), tint), text(label).font(tk::body_font()).size(theme.fs(Fs::Sm))]
            .spacing(theme.px(8.0))
            .align_y(iced::Alignment::Center),
    )
    .padding(Padding::from([theme.px(4.0), 0.0]))
    .on_press_maybe(message)
    .style(move |_, status| button::Style {
        background: None,
        text_color: if !on {
            tk::faded(tk::MUTED)
        } else if Touch::of(status).lit() {
            tk::EMBER
        } else {
            tk::COPPER_2
        },
        ..Default::default()
    })
    .into()
}

/// Uma grade de `columns` colunas iguais, linha a linha; a última completa com vazio para não esticar o que sobrou.
pub(crate) fn grid<'a, M: 'a>(theme: Theme, columns: usize, items: Vec<Element<'a, M>>) -> Element<'a, M> {
    let gap = theme.px(10.0);
    let columns = columns.max(1);
    let mut out = Column::new().spacing(gap);
    let mut line = Row::new().spacing(gap);
    let mut filled = 0;
    for item in items {
        line = line.push(container(item).width(Length::FillPortion(1)));
        filled += 1;
        if filled == columns {
            out = out.push(line);
            line = Row::new().spacing(gap);
            filled = 0;
        }
    }
    if filled > 0 {
        for _ in filled..columns {
            line = line.push(Space::new().width(Length::FillPortion(1)));
        }
        out = out.push(line);
    }
    out.into()
}

/// Um botão de ícone num quadrado de painel (o ícone da nota, que abre a escolha de outro).
pub(crate) fn badge<'a, M: 'a>(theme: Theme, icon: Icon, side: f32, drawn: f32) -> Element<'a, M> {
    container(widgets::glyph(theme, icon, theme.px(drawn), tk::COPPER_2))
        .width(Length::Fixed(theme.px(side)))
        .height(Length::Fixed(theme.px(side)))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// O fundo de uma peça que acende com o mouse em cima (um alarme salvo, um modelo de nota).
pub(crate) fn lit_tile(lit: bool) -> container::Style {
    container::Style {
        background: Some(Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
        border: Border { color: if lit { tk::COPPER_DIM } else { tk::LINE }, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    }
}

/// O botão sem moldura que cobre uma peça inteira: o véu do mouse e o texto que acende em brasa.
pub(crate) fn bare_skin(status: button::Status) -> button::Style {
    let touch = Touch::of(status);
    button::Style {
        background: Some(Background::Color(widgets::veil(touch, 0.03))),
        text_color: if touch.lit() { tk::EMBER } else { tk::TEXT },
        border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    }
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
        assert_eq!(state.tab(), Tab::Macros, "abre nas Macros, como o app em Electron");
        assert_eq!(state.update(Message::Open(Tab::Trades), ctx(&mut config, &mut desk, 0.0)), Action::None);
        assert_eq!(state.tab(), Tab::Trades);
    }

    /// A Regex virou item daqui em 10/12/2026: logo depois das Macros, com o "Ajustes" do menu levando à seção dela.
    #[test]
    fn a_regex_mora_aqui_e_o_ajustes_segue_o_item() {
        assert_eq!(Tab::ALL[..2], [Tab::Macros, Tab::Regex]);
        let (mut config, mut desk, _mesa) = bancada("regex");
        let mut state = State::default();
        assert_eq!(state.update(Message::Settings, ctx(&mut config, &mut desk, 0.0)), Action::Settings);
        let _ = state.update(Message::Open(Tab::Regex), ctx(&mut config, &mut desk, 0.0));
        assert_eq!(
            state.update(Message::Settings, ctx(&mut config, &mut desk, 0.0)),
            Action::Regex(regex::Action::Settings),
            "com a Regex aberta, o Ajustes vai às Configurações › Regex"
        );
        // Trocar de vista é com ela: a raiz não fica sabendo.
        let trocar = Message::Regex(regex::Message::Show(regex::View::Library));
        assert_eq!(state.update(trocar, ctx(&mut config, &mut desk, 0.0)), Action::None);

        // O "Abrir Regex" do vendedor da Campanha abre o item, de onde quer que a tela esteja.
        let mut outra = State::default();
        outra.show_regex_saved();
        assert_eq!(outra.tab(), Tab::Regex);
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
