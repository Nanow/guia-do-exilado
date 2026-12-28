//! Mapas — porte de `pages/maps`, em torno de três perguntas do jogador:
//!
//! - Posso fazer este mapa com a minha build? As caveiras, e o popup do waystone.
//! - Vale a pena para o meu farm? As estrelas e os perfis.
//! - Como acho vários mapas bons no baú? A busca, com dois critérios independentes.
//!
//! | Arquivo | Vista |
//! | --- | --- |
//! | `criteria` | Meus critérios: o que evitar, o que procurar e o catálogo |
//! | `search` | Buscar: a busca de pedras-guia, para o baú e para o site de trade |
//! | `profiles` | Perfis de risco e de farm |
//! | `atlas` | Histórico: tempo e mortes por mapa |
//!
//! Como na aba Regex, cada vista é dona do seu estado e nenhuma grava nem fala com o sistema: devolvem uma
//! [`Action`] e a raiz faz. As regras são do `gde-core` (`maps` e `maps::profiles`).

mod atlas;
mod criteria;
mod profiles;
mod search;

use std::time::{Duration, Instant};

use iced::widget::{button, column, container, row, scrollable, stack, text, Column, Row, Space};
use iced::{Alignment, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::maps::profiles::{self as map_profiles, Kind};
use gde_core::maps::SearchOptions;
use gde_core::{Dictionary, GameView};

use crate::map_log::MapLog;
use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quanto um aviso fica na tela.
const NOTICE: Duration = Duration::from_millis(3_000);
/// Onde o conteúdo começa: à direita da ponta do estandarte.
const LEFT: f32 = 100.0;

/// As vistas de dentro da aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Criteria,
    Search,
    Profiles,
    Atlas,
}

impl View {
    /// As vistas. Os ajustes dos popups do item e do waystone moram nas Configurações › Itens e waystones desde
    /// 09/12/2026: na ponta direita fica o botão "Ajustes", que abre a seção.
    const LEFT: [Self; 4] = [Self::Criteria, Self::Search, Self::Profiles, Self::Atlas];

    fn label_key(self) -> &'static str {
        match self {
            Self::Criteria => "mp.tab.criteria",
            Self::Search => "mp.tab.search",
            Self::Profiles => "mp.tab.profiles",
            Self::Atlas => "mp.tab.atlas",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Show(View),
    /// Trocar de perfil, de qualquer vista.
    Switch(Kind, String),
    Criteria(criteria::Message),
    Search(search::Message),
    Profiles(profiles::Message),
    Atlas(atlas::Message),
    /// O botão "Ajustes": abre as Configurações › Itens e waystones.
    Settings,
}

/// O que a tela pede à raiz.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    None,
    /// A config mudou: grave, e o popup do waystone acompanha.
    Save,
    /// Ponha este texto na área de transferência e conte se deu certo ([`State::copied`]).
    Copy(String),
    /// As opções da busca mudaram.
    Search(SearchOptions),
    /// Jogue fora o histórico de passadas. A tela já perguntou.
    ClearRuns,
    /// Abra no navegador a busca de pedras-guia no site de trade, com os critérios da regex, e conte como foi
    /// ([`State::trade_sent`], [`State::trade_done`]).
    Trade,
    /// Abra as Configurações › Itens e waystones (os popups e a omnikey).
    Settings,
}

/// O que uma vista precisa para tratar uma mensagem.
struct Desk<'a> {
    config: &'a mut AppConfig,
    dict: Dictionary,
    /// As opções da busca de agora.
    search: SearchOptions,
}

/// O que uma vista precisa para se desenhar.
#[derive(Clone, Copy)]
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    /// Os dados do jogo, nos idiomas escolhidos.
    pub view: GameView<'s>,
    pub log: &'s MapLog,
}

#[derive(Debug, Default)]
pub struct State {
    view: View,
    criteria: criteria::State,
    search: search::State,
    profiles: profiles::State,
    atlas: atlas::State,
    /// O aviso à vista, e até quando.
    notice: Option<(String, Instant)>,
}

impl State {
    /// O estado de partida. `GDE_SECTION` abre direto uma vista (`search`, `profiles`, `atlas`, `settings`) ou um
    /// pedaço aberto dela (`catalog`, `picker`, `details` ou `site`, `manage`). Só serve ao modo captura.
    pub fn from_env() -> Self {
        let wanted = std::env::var("GDE_SECTION").unwrap_or_default();
        let mut state = Self::default();
        match wanted.as_str() {
            "search" => state.view = View::Search,
            "details" | "site" => {
                state.view = View::Search;
                state.search.demo();
            }
            "profiles" => state.view = View::Profiles,
            "manage" => {
                state.view = View::Profiles;
                state.profiles.demo();
            }
            "atlas" => state.view = View::Atlas,
            "catalog" => state.criteria.demo(false),
            "picker" => state.criteria.demo(true),
            _ => {}
        }
        state
    }

    /// O relógio da raiz: o que é passageiro some.
    pub fn tick(&mut self, now: Instant) {
        self.notice.take_if(|(_, until)| now >= *until);
        self.search.tick(now);
    }

    /// A raiz mandou a busca ao site de trade: o botão espera a resposta.
    pub fn trade_sent(&mut self) {
        self.search.trade = search::Trade::Opening;
    }

    /// A busca abriu no navegador (`Ok`) ou não: a frase do erro e, quando o site disse, em quantos segundos dá para
    /// tentar de novo.
    pub fn trade_done(&mut self, outcome: Result<(), (String, Option<u64>)>, now: Instant) {
        self.search.trade = match outcome {
            Ok(()) => search::Trade::Opened(now + NOTICE),
            Err((text, wait)) => {
                search::Trade::Failed { text, wait: wait.map(|seconds| now + Duration::from_secs(seconds)) }
            }
        };
    }

    fn say(&mut self, text: String, now: Instant) {
        self.notice = Some((text, now + NOTICE));
    }

    /// A raiz tentou copiar o que a tela pediu.
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        let key = match (done, self.view) {
            (false, _) => "regex.copyFail",
            (true, View::Profiles) => "map.profile.exported",
            (true, _) => "regex.copied",
        };
        self.say(dict.t(key), now);
    }

    pub fn update(
        &mut self,
        message: Message,
        config: &mut AppConfig,
        dict: Dictionary,
        search: SearchOptions,
    ) -> Action {
        // Uma pergunta em aberto ("apagar mesmo?") não sobrevive a outra coisa que o jogador faça.
        if !matches!(message, Message::Profiles(_)) {
            self.profiles.disarm();
        }
        if !matches!(message, Message::Atlas(_)) {
            self.atlas.disarm();
        }
        let mut desk = Desk { config, dict, search };
        match message {
            Message::Show(view) => {
                self.view = view;
                Action::None
            }
            Message::Switch(kind, name) => {
                if map_profiles::switch(&mut desk.config.map_info, kind, &name) { Action::Save } else { Action::None }
            }
            Message::Criteria(message) => self.criteria.update(message, &mut desk),
            Message::Search(message) => {
                let (action, notice) = self.search.update(message, &mut desk);
                if let Some(notice) = notice {
                    self.say(notice, Instant::now());
                }
                action
            }
            Message::Profiles(message) => {
                let (action, notice) = self.profiles.update(message, &mut desk);
                if let Some(notice) = notice {
                    self.say(notice, Instant::now());
                }
                action
            }
            Message::Atlas(message) => self.atlas.update(message),
            Message::Settings => Action::Settings,
        }
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let theme = scene.theme;
        let body: Element<'a, Message> = match self.view {
            View::Criteria => self.criteria.view(scene),
            View::Search => self.search.view(scene),
            View::Profiles => self.profiles.view(scene).map(Message::Profiles),
            View::Atlas => self.atlas.view(scene).map(Message::Atlas),
        };
        let tabs = container(self.tabs(scene)).padding(Padding {
            left: theme.px(LEFT),
            right: theme.px(34.0),
            ..Padding::ZERO
        });
        let page =
            column![tabs, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), container(body).height(Length::Fill)];
        match &self.notice {
            Some((text, _)) => stack![page, widgets::notice(theme, text.clone())].into(),
            None => page.into(),
        }
    }

    fn tabs<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = scene;
        let views = View::LEFT.iter().map(|view| (dict.t(view.label_key()), Message::Show(*view))).collect();
        let selected = View::LEFT.iter().position(|view| *view == self.view);
        row![
            widgets::subtabs(theme, pace, views, selected),
            Space::new().width(Length::Fill),
            widgets::settings_link(theme, dict.t("set.gear"), Message::Settings),
        ]
        .height(Length::Fixed(theme.px(widgets::SUBTABS_HEIGHT)))
        .align_y(Alignment::Center)
        .into()
    }
}

// ───────────────────────── pedaços comuns ─────────────────────────

/// Um texto da tela.
fn say<'a>(theme: Theme, content: String, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Uma vista que rola, até esta largura em pixels do desenho.
fn page<'a, M: 'a>(theme: Theme, body: Column<'a, M>, width: f32) -> Element<'a, M> {
    let inner = container(body.max_width(theme.px(width))).width(Length::Fill).padding(Padding {
        top: theme.px(30.0),
        right: theme.px(34.0),
        bottom: theme.px(34.0),
        left: theme.px(LEFT),
    });
    scrollable(inner).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail).into()
}

/// Duas colunas lado a lado, ou uma embaixo da outra quando falta lugar.
fn two<'a, M: 'a>(theme: Theme, left: Element<'a, M>, right: Element<'a, M>) -> Element<'a, M> {
    if theme.room() < 0.8 {
        return column![left, right].spacing(theme.px(34.0)).into();
    }
    row![container(left).width(Length::FillPortion(1)), container(right).width(Length::FillPortion(1))]
        .spacing(theme.px(40.0))
        .into()
}

/// O símbolo de cada lado: a caveira do perigo e a estrela do interesse.
fn kind_icon(kind: Kind) -> (Icon, Color) {
    match kind {
        Kind::Risk => (Icon::Skull, tk::DANGER),
        Kind::Farm => (Icon::StarFull, tk::EDGE),
    }
}

/// O título de um lado, com o símbolo.
fn kind_head<'a, M: 'a>(theme: Theme, kind: Kind, title: String, action: Element<'a, M>) -> Element<'a, M> {
    let (icon, tint) = kind_icon(kind);
    row![
        widgets::glyph(theme, icon, theme.px(22.0), tint),
        text(title).font(tk::title_font()).size(theme.fs(Fs::Lg)).color(tk::TITLE).width(Length::Fill),
        action,
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center)
    .into()
}

/// As três caveiras ou as três estrelas de um modificador. Clicar na que já está marcada zera.
fn rate<'a, M: Clone + 'a>(theme: Theme, kind: Kind, value: i64, on_click: impl Fn(i64) -> M) -> Element<'a, M> {
    let (icon, lit) = kind_icon(kind);
    let side = theme.px(30.0);
    (1..=3)
        .fold(Row::new(), |marks, level| {
            let on = value >= level;
            // Apagada, a estrela é só o contorno: a cheia em cinza parece marcada.
            let icon = if on || kind == Kind::Risk { icon } else { Icon::Star };
            let tint = if on { lit } else { tk::LINE_2 };
            marks.push(widgets::ghost_btn(
                theme,
                icon,
                theme.px(18.0),
                iced::Size::new(side, side),
                tint,
                Some(on_click(level)),
            ))
        })
        .into()
}

/// Um perfil na lista de escolha: a chave e como ele se chama na tela.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Named {
    key: String,
    label: String,
}

impl std::fmt::Display for Named {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// O perfil de risco de fábrica se chama "Padrão" por dentro (é a chave); na tela ele segue o idioma.
fn profile_label(dict: Dictionary, kind: Kind, key: &str) -> String {
    if kind == Kind::Risk && key == kind.fallback() { dict.t("map.profile.default") } else { key.to_owned() }
}

/// A lista de escolha do perfil ativo.
fn profile_select<'a>(scene: Scene<'_>, kind: Kind) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let options: Vec<Named> = map_profiles::names(&config.map_info, kind)
        .into_iter()
        .map(|key| Named { label: profile_label(dict, kind, &key), key })
        .collect();
    let active = map_profiles::active(&config.map_info, kind);
    let selected = options.iter().find(|option| option.key == active).cloned();
    let label = dict.t(match kind {
        Kind::Risk => "mp.build",
        Kind::Farm => "mp.farm",
    });
    row![
        widgets::eyebrow(theme, &label),
        widgets::select(theme, options, selected, move |option: Named| Message::Switch(kind, option.key)),
    ]
    .spacing(theme.px(12.0))
    .align_y(Alignment::Center)
    .into()
}

/// Um botão com uma seta que abre e fecha um pedaço da tela.
fn fold_btn<'a, M: Clone + 'a>(theme: Theme, icon: Icon, label: String, open: bool, message: M) -> Element<'a, M> {
    let arrow = if open { Icon::ChevronUp } else { Icon::ChevronDown };
    let face = row![
        widgets::glyph(theme, icon, theme.px(17.0), tk::COPPER_2),
        text(label).font(tk::body_font()).size(theme.fs(Fs::Md)),
        widgets::glyph(theme, arrow, theme.px(15.0), tk::MUTED),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    button(face)
        .padding(Padding::from([theme.px(6.0), 0.0]))
        .on_press(message)
        .style(|_, status| button::Style {
            background: None,
            text_color: if Touch::of(status).lit() { tk::EMBER } else { tk::TEXT_2 },
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::GameNames;
    use gde_core::{GameData, UiLang};
    use gde_platform::JsonStore;

    pub(super) struct Mesa {
        dir: std::path::PathBuf,
        data: GameData,
        pub config: AppConfig,
        pub log: MapLog,
    }

    impl Mesa {
        pub fn nova(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("gde-tela-mapas-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self {
                data: crate::game_data_once().clone(),
                config: gde_core::config::prepare(None, UiLang::PtBr).config,
                log: MapLog::open(JsonStore::new(&dir, "mapas")),
                dir,
            }
        }

        pub fn cena(&self, lang: UiLang, largura: f32) -> Scene<'_> {
            Scene {
                theme: Theme::for_width(largura),
                dict: Dictionary::new(lang),
                pace: Pace::STILL,
                config: &self.config,
                view: self.data.view(lang, if lang == UiLang::PtBr { GameNames::Pt } else { GameNames::En }),
                log: &self.log,
            }
        }

        pub fn manda(&mut self, tela: &mut State, message: Message) -> Action {
            let action = tela.update(message, &mut self.config, Dictionary::new(UiLang::PtBr), self.log.search());
            if let Action::Search(options) = &action {
                self.log.set_search(*options);
            }
            action
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    const TODAS: [View; 4] = [View::Criteria, View::Search, View::Profiles, View::Atlas];

    #[test]
    fn a_tela_monta_em_toda_vista() {
        let mesa = Mesa::nova("monta");
        for lang in UiLang::ALL {
            for view in TODAS {
                for largura in [800.0, 1200.0, 2400.0] {
                    let mut tela = State { view, ..State::default() };
                    tela.criteria.demo(true);
                    tela.search.demo();
                    tela.profiles.demo();
                    tela.say("aviso".into(), Instant::now());
                    let _ = tela.view(mesa.cena(lang, largura));
                }
            }
        }
    }

    /// Os rótulos que estão nos dois dicionários.
    const CHAVES: &[&str] = &[
        "mp.build", "mp.farm", "mp.crit.sub", "mp.crit.danger", "mp.crit.want", "mp.crit.none.danger",
        "mp.crit.none.want", "mp.crit.neutral", "mp.crit.catalog", "mp.add", "mp.remove", "mp.minpct",
        "mp.pick.search", "mp.pick.none", "mp.q.avoid", "mp.q.avoid.d", "mp.q.from", "mp.q.find", "mp.q.find.d",
        "mp.q.min", "mp.q.any", "mp.q.all", "mp.q.none.avoid", "mp.q.none.want", "mp.q.result", "mp.q.r.none",
        "mp.q.r.avoid", "mp.q.r.any", "mp.q.r.all", "mp.q.copy", "map.regex.nothing", "mp.q.chest", "mp.q.chest.d",
        "mp.q.lang.pt", "mp.q.lang.en", "mp.q.cut", "mp.q.short", "mp.q.short.d", "mp.q.save", "mp.q.saveFav",
        "mp.q.saveName", "mp.q.saveCategory", "mp.q.saved", "mp.q.savedFav", "mp.q.savedAlready", "mp.site.title",
        "mp.site.d", "mp.site.to", "mp.site.priceMax", "mp.site.priceMin", "mp.site.priceOrder", "mp.site.more",
        "mp.site.more.n", "mp.site.rarity", "mp.site.rarity.any", "mp.site.rarity.normal", "mp.site.rarity.magic",
        "mp.site.rarity.rare", "mp.site.corrupted", "mp.site.delirious", "mp.site.sanctified", "mp.site.flag.any",
        "mp.site.flag.yes", "mp.site.flag.no", "mp.site.nothing", "mp.site.opens", "mp.site.g.filters",
        "price.tierShort", "pob.trade.unit.exalted", "pob.trade.unit.chaos", "pob.trade.unit.divine",
        "mp.trade.open", "mp.trade.opening", "mp.trade.retry", "mp.trade.wait", "mp.trade.sending", "mp.trade.opened",
        "mp.trade.detail", "mp.trade.meta", "mp.trade.and", "map.type.abyss",
        "map.regex.skipped", "map.regex.hint", "map.filter", "map.legacy", "map.legacyHint", "map.all",
        "map.type.props", "map.type.player", "map.type.monsters", "map.type.bosses", "map.type.area",
        "map.noMatch", "map.hiddenMod", "map.shownMod", "map.profile.builds", "map.profile.farms",
        "map.profile.buildHint", "map.profile.farmHint", "map.profile.new", "map.profile.namePh",
        "map.profile.importPh", "map.profile.import", "map.profile.export", "map.profile.manage",
        "map.profile.rename", "map.profile.delete", "map.profile.active", "map.profile.deleteConfirm",
        "map.profile.imported", "map.profile.importBad", "map.profile.exported", "map.profile.default",
        "map.preset.currency", "map.preset.sustain", "map.preset.rares", "map.preset.custom", "map.preset.copy",
        "map.overlay", "map.enabled", "map.compact", "map.compact.d", "map.hideNeutral", "map.reset",
        "map.reset.d", "map.reset.btn", "map.resetConfirm", "settings.itemInfo", "settings.itemInfoEnabled",
        "fs.itemInfo.d", "settings.omnikeyEnabled", "fs.omnikey.d", "fs.omnikey.note", "settings.hk.omnikey",
        "atlas.search", "atlas.follow", "atlas.here", "atlas.none", "atlas.map", "atlas.noBoss", "atlas.yours",
        "atlas.minLevel", "atlas.all", "atlas.runs", "atlas.avg", "atlas.best", "atlas.deathRate",
        "atlas.areaLevel", "atlas.noRuns", "atlas.note", "atlas.clear", "atlas.clearConfirm", "common.ok",
        "tools.cancel", "regex.copied", "regex.copyFail", "set.ovKeys.d",
    ];

    #[test]
    fn todo_texto_da_tela_existe_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in CHAVES.iter().copied().chain(TODAS.map(View::label_key)) {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    #[test]
    fn o_aviso_da_copia_diz_o_que_aconteceu_e_some() {
        let dict = Dictionary::new(UiLang::PtBr);
        let agora = Instant::now();
        for (view, done, chave) in [
            (View::Search, true, "regex.copied"),
            (View::Profiles, true, "map.profile.exported"),
            (View::Profiles, false, "regex.copyFail"),
        ] {
            let mut tela = State { view, ..State::default() };
            tela.copied(done, dict, agora);
            assert_eq!(tela.notice.as_ref().unwrap().0, dict.t(chave));
            tela.tick(agora + NOTICE);
            assert!(tela.notice.is_none());
        }
    }

    #[test]
    fn trocar_de_perfil_grava_e_o_mesmo_perfil_nao() {
        let mut mesa = Mesa::nova("perfil");
        let mut tela = State::default();
        map_profiles::create(&mut mesa.config.map_info, Kind::Risk, "B", "");
        assert_eq!(mesa.manda(&mut tela, Message::Switch(Kind::Risk, "Padrão".into())), Action::Save);
        assert_eq!(mesa.manda(&mut tela, Message::Switch(Kind::Risk, "Padrão".into())), Action::None);
    }

    /// O perfil de fábrica é uma chave em português no arquivo, mas na tela segue o idioma.
    #[test]
    fn o_perfil_de_fabrica_aparece_no_idioma_da_interface() {
        let dict = Dictionary::new(UiLang::En);
        assert_eq!(profile_label(dict, Kind::Risk, "Padrão"), dict.t("map.profile.default"));
        assert_ne!(dict.t("map.profile.default"), "Padrão");
        assert_eq!(profile_label(dict, Kind::Risk, "Minha"), "Minha");
        assert_eq!(profile_label(dict, Kind::Farm, "Padrão"), "Padrão", "no de farm é um nome como outro");
    }
}
