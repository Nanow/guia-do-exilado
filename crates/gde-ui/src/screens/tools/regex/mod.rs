//! Regex — porte de `pages/regex`, um item das Ferramentas desde 10/12/2026 (até ali, aba própria do cabeçalho).
//!
//! Monta buscas para o campo do vendedor (`Ctrl+F` no jogo), com uma biblioteca de prontas e a coleção do
//! jogador. **A tela só copia**: quem cola no jogo é o jogador, ou o menu rápido ([`crate::overlays::quick`]).
//!
//! | Arquivo | Vista |
//! | --- | --- |
//! | `create` | Criar Regex: equipamentos, modificadores e o resumo |
//! | `tablets` | Criar Regex › Tábuas: o tipo, os modificadores e o resumo, com a busca no site de trade |
//! | `library` | Biblioteca de buscas prontas |
//! | `saved` | Meus RegEx: o acesso rápido e as demais |
//!
//! Cada vista é dona do seu estado e das suas mensagens, e nenhuma grava nem fala com o sistema: devolvem uma
//! [`Action`] e a raiz faz. As regras estão no `gde-core` (`regex_tools`, com o `regex_tools::library` e o `regex_tools::saved`).

mod create;
mod library;
mod saved;
mod tablets;

use std::hash::{BuildHasher, Hasher};
use std::time::{Duration, Instant};

use iced::widget::{column, container, row, stack, text, Space};
use iced::{Alignment, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameNames;
use gde_core::Dictionary;

use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Quanto um aviso fica na tela.
const NOTICE: Duration = Duration::from_millis(2200);

/// As vistas de dentro da aba.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Create,
    Library,
    Saved,
}

impl View {
    /// As três vistas. Os ajustes do menu rápido moram nas Configurações › Regex desde 09/12/2026: o "Ajustes" do menu
    /// das Ferramentas, com a Regex aberta, leva à seção.
    const LEFT: [Self; 3] = [Self::Create, Self::Library, Self::Saved];

    fn label_key(self) -> &'static str {
        match self {
            Self::Create => "regex.tab.create",
            Self::Library => "regex.tab.library",
            Self::Saved => "regex.tab.saved",
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Show(View),
    Create(create::Message),
    Library(library::Message),
    Saved(saved::Message),
}

/// O que a tela pede à raiz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// A config mudou: grave.
    Save,
    /// Ponha este texto na área de transferência, e conte se deu certo ([`State::copied`]).
    Copy(String),
    /// Mande esta busca de tábuas ao site de trade e abra o resultado no navegador ([`State::trade`] guarda como foi).
    Trade(serde_json::Value),
    /// Abra as Configurações › Regex (o menu rápido e a tecla). Quem pede é o "Ajustes" do menu das Ferramentas.
    Settings,
}

/// O que uma vista precisa para tratar uma mensagem.
struct Desk<'a> {
    config: &'a mut AppConfig,
    dict: Dictionary,
    now: Instant,
}

/// O que uma vista precisa para se desenhar.
#[derive(Clone, Copy)]
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
}

impl Scene<'_> {
    fn names(&self) -> GameNames {
        self.config.ui.game_names
    }
}

#[derive(Debug, Default)]
pub struct State {
    view: View,
    create: create::State,
    library: library::State,
    saved: saved::State,
    /// O aviso à vista, e até quando.
    notice: Option<(String, Instant)>,
}

/// Um id que nenhuma outra busca tem, na forma que o app em Electron usa (`crypto.randomUUID`).
pub(crate) fn new_id() -> String {
    let random = || {
        // O sorteio da biblioteca padrão, semeado pelo sistema a cada chamada.
        std::collections::hash_map::RandomState::new().build_hasher().finish()
    };
    let (a, b) = (random(), random());
    format!(
        "{:08x}-{:04x}-4{:03x}-{:04x}-{:012x}",
        a >> 32,
        (a >> 16) & 0xffff,
        a & 0x0fff,
        0x8000 | ((b >> 48) & 0x3fff),
        b & 0xffff_ffff_ffff
    )
}

impl State {
    /// O estado de partida. `GDE_SECTION` abre direto uma vista (`library`, `saved`), o editor
    /// (`edit`) ou uma seleção de exemplo (`demo`, e `tablets` para as tábuas). Só serve ao modo captura.
    pub fn from_env(config: &AppConfig) -> Self {
        let wanted = std::env::var("GDE_SECTION").unwrap_or_default();
        let view = match wanted.as_str() {
            "library" => View::Library,
            "saved" | "edit" => View::Saved,
            _ => View::Create,
        };
        let mut state = Self { view, ..Self::default() };
        state.library.opened(config);
        match wanted.as_str() {
            "edit" => state.saved.demo(config),
            "demo" => state.create.demo(),
            "tablets" => state.create.demo_tablets(),
            _ => {}
        }
        state
    }

    /// O pedido da busca de tábuas ao site de trade: a raiz avisa que mandou e, depois, como foi.
    pub fn trade(&mut self) -> &mut crate::screens::site::Trade {
        self.create.trade()
    }

    /// O vendedor da Campanha e a dica do HUD trazem para as buscas guardadas.
    pub fn show_saved(&mut self) {
        self.view = View::Saved;
    }

    /// O relógio da raiz: o que é passageiro some.
    pub fn tick(&mut self, now: Instant) {
        self.notice.take_if(|(_, until)| now >= *until);
        self.create.tick(now);
    }

    fn say(&mut self, text: String, now: Instant) {
        self.notice = Some((text, now + NOTICE));
    }

    /// A raiz tentou copiar o que a tela pediu.
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        if done && self.view == View::Create {
            // Ali o próprio botão responde.
            return self.create.copied(now);
        }
        self.say(dict.t(if done { "regex.copied" } else { "regex.copyFail" }), now);
    }

    pub fn update(&mut self, message: Message, config: &mut AppConfig, dict: Dictionary) -> Action {
        let now = Instant::now();
        let mut desk = Desk { config, dict, now };
        let (action, notice) = match message {
            Message::Show(view) => {
                self.view = view;
                if view == View::Library {
                    self.library.opened(desk.config);
                }
                (Action::None, None)
            }
            Message::Create(message) => (self.create.update(message, &mut desk), None),
            Message::Library(message) => match self.library.update(message, &mut desk) {
                library::Outcome::Action(action) => (action, None),
                library::Outcome::Starred => (Action::Save, Some(dict.t("regex.lib.savedOk"))),
                // "Personalizar": o gerador abre com os critérios da busca.
                library::Outcome::Customize(selection) => {
                    self.create.load(selection);
                    self.view = View::Create;
                    (Action::None, None)
                }
            },
            Message::Saved(message) => self.saved.update(message, &mut desk),
        };
        if let Some(notice) = notice {
            self.say(notice, now);
        }
        action
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let theme = scene.theme;
        let body: Element<'a, Message> = match self.view {
            View::Create => self.create.view(scene).map(Message::Create),
            View::Library => self.library.view(scene).map(Message::Library),
            View::Saved => self.saved.view(scene).map(Message::Saved),
        };
        // O estandarte pende sobre o menu das Ferramentas: as vistas começam na margem do conteúdo.
        let tabs = container(self.tabs(scene)).padding(Padding { left: gutter(theme), right: gutter(theme), ..Padding::ZERO });
        let page = column![tabs, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), container(body).height(Length::Fill)];
        match &self.notice {
            Some((text, _)) => stack![page, widgets::notice(theme, text.clone())].into(),
            None => page.into(),
        }
    }

    fn tabs<'a>(&self, scene: Scene<'_>) -> Element<'a, Message> {
        let Scene { theme, dict, pace, .. } = scene;
        let views = View::LEFT.iter().map(|view| (dict.t(view.label_key()), Message::Show(*view))).collect();
        let selected = View::LEFT.iter().position(|view| *view == self.view);
        row![widgets::subtabs(theme, pace, views, selected), Space::new().width(Length::Fill)]
            .height(Length::Fixed(theme.px(widgets::SUBTABS_HEIGHT)))
            .align_y(Alignment::Center)
            .into()
    }
}

// ───────────────────────── pedaços comuns ─────────────────────────

/// Quanto o conteúdo se afasta da borda da janela (e, nas Ferramentas, do fio do menu).
fn gutter(theme: Theme) -> f32 {
    theme.px(34.0)
}

/// Rótulo curto em versal dentro de um painel.
fn label<'a, M: 'a>(theme: Theme, content: &str) -> Element<'a, M> {
    widgets::eyebrow(theme, content)
}

/// Um texto da tela.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: iced::Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Quantos caracteres a busca tem, dos que cabem no campo do jogo.
pub(crate) fn count<'a>(theme: Theme, len: usize) -> text::Text<'a> {
    let limit = gde_core::regex_tools::SEARCH_LIMIT;
    let color = if len > limit { tk::DANGER } else { tk::MUTED };
    say(theme, format!("{len}/{limit}"), Fs::Sm, color)
}

/// O ícone de uma busca, num quadrado.
fn badge<'a, M: 'a>(theme: Theme, icon: Icon, side: f32) -> Element<'a, M> {
    let side = theme.px(side);
    container(widgets::glyph(theme, icon, side * 0.52, tk::COPPER_2))
        .width(Length::Fixed(side))
        .height(Length::Fixed(side))
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::PANEL_2)),
            border: iced::Border { color: tk::LINE_2, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

/// A estrela de favorita: cheia e dourada, ou só o contorno.
fn star<'a, M: Clone + 'a>(theme: Theme, on: bool, label: String, message: M) -> Element<'a, M> {
    let (icon, tint) = if on { (Icon::StarFull, tk::EDGE) } else { (Icon::Star, tk::MUTED) };
    widgets::tool(theme, icon, tint, label, Some(message))
}

/// O painel da direita, um tom acima do fundo.
fn side_panel<'a, M: 'a>(theme: Theme, width: f32, content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .width(Length::Fixed(theme.px(width)))
        .height(Length::Fill)
        .padding(Padding::from([theme.px(22.0), theme.px(24.0)]))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::BG_2)),
            ..Default::default()
        })
        .into()
}

/// Fio vertical de 1 ponto, separando as colunas.
fn upright<'a, M: 'a>() -> Element<'a, M> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style {
            background: Some(iced::Background::Color(tk::with_alpha(tk::LINE, 0.7))),
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::UiLang;

    pub(super) fn config() -> AppConfig {
        gde_core::config::prepare(None, UiLang::PtBr).config
    }

    pub(super) fn dict() -> Dictionary {
        Dictionary::new(UiLang::PtBr)
    }

    /// Os rótulos que estão nos dois dicionários, vindos do app em Electron ou escritos para o porte.
    const CHAVES: &[&str] = &[
        "regex.copied", "regex.copyFail", "regex.lib.savedOk", "regex.tab.create", "regex.tab.library",
        "regex.tab.saved", "regex.sec.equip", "regex.sec.mods", "regex.vendor.any",
        "regex.vendor.all", "regex.mode.before", "regex.mode.after", "regex.search.mods", "regex.all", "regex.none", "regex.move.min",
        "regex.any", "regex.vendor.minIlvl", "regex.vendor.maxReq", "regex.summary", "regex.clear",
        "regex.s.equip", "regex.s.props", "regex.anyEquip", "regex.s.modsAll", "regex.s.modsAny", "regex.s.noMods",
        "regex.explain.move", "regex.explain.ilvl", "regex.explain.req", "regex.genRegex",
        "regex.rxPlaceholder", "regex.tooLong", "regex.copiedBtn", "regex.saved.name", "regex.savedBtn", "regex.saveFav", "regex.vendor.category",
        "regex.englishOnly", "regex.noMatch", "regex.libf.favs", "regex.libf.all", "regex.libf.essentials",
        "regex.libf.class", "regex.lib.filter", "regex.lib.count", "regex.lib.save", "regex.copy",
        "regex.lib.equip", "regex.lib.mods", "regex.lib.moveAny", "regex.lib.customize", "regex.lib.f6",
        "regex.lib.f6off", "regex.saved.filterLong", "regex.allCats", "map.profile.export",
        "map.profile.import", "regex.saved.new", "regex.saved.importPh", "regex.saved.cancel",
        "regex.saved.category", "regex.saved.variants", "regex.saved.save", "regex.quick.title",
        "regex.items", "regex.quick.sub", "regex.quick.variants", "regex.quick.up", "regex.quick.down",
        "regex.showRx", "regex.saved.fav", "regex.saved.edit", "regex.quick.empty", "regex.others.title",
        "regex.delete", "regex.saved.empty", "regex.saved.exported", "regex.saved.imported",
        "regex.saved.importBad", "settings.quick", "fs.quick.d", "settings.quickFavs", "fs.quickFavs.d",
        "settings.quickClose", "settings.quickRemember", "fs.quickPaste", "fs.quickPaste.d", "fs.quickKey",
        // As tábuas, dentro da Criar Regex.
        "regex.kind.gear", "regex.kind.tablets", "regex.tb.type", "regex.tb.anyType", "regex.tb.rarity",
        "regex.tb.uses", "regex.tb.atLeast2", "regex.tb.atLeast2.d", "regex.tb.legend.want",
        "regex.tb.legend.avoid", "regex.tb.everywhere", "regex.tb.pickType", "regex.tb.avoided", "regex.tb.upTo",
        "regex.tb.min", "regex.tb.orMore", "regex.tb.avoid.on", "regex.tb.avoid.off", "regex.tb.s.uses",
        "regex.tb.s.atLeast2", "regex.tb.s.avoid", "regex.tb.noFilter", "map.regex.skipped", "mp.q.lang.pt",
        "mp.q.lang.en", "mp.site.rarity.any", "mp.site.rarity.normal", "mp.site.rarity.magic", "mp.site.rarity.rare",
        "mp.trade.open", "mp.trade.opening", "mp.trade.retry", "mp.trade.wait", "mp.trade.sending", "mp.trade.opened",
        "mp.trade.meta",
    ];

    #[test]
    fn todo_texto_da_tela_existe_nos_dois_idiomas() {
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for chave in CHAVES {
                assert!(dict.has(chave), "falta {chave} em {}", lang.tag());
            }
        }
    }

    #[test]
    fn o_id_novo_tem_a_forma_do_app_atual_e_nao_se_repete() {
        let ids: std::collections::HashSet<String> = (0..500).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 500);
        for id in ids {
            let tamanhos: Vec<_> = id.split('-').map(str::len).collect();
            assert_eq!(tamanhos, [8, 4, 4, 4, 12], "{id}");
            assert!(id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'), "{id}");
            assert_eq!(id.as_bytes()[14], b'4', "{id}");
        }
    }

    #[test]
    fn o_aviso_some_sozinho() {
        let mut tela = State::default();
        let agora = Instant::now();
        tela.view = View::Saved;
        tela.copied(true, dict(), agora);
        tela.tick(agora + NOTICE - Duration::from_millis(1));
        assert!(tela.notice.is_some());
        tela.tick(agora + NOTICE);
        assert!(tela.notice.is_none());
    }

    /// Não deu para copiar: o jogador tem de saber, ou colaria outra coisa no jogo.
    #[test]
    fn a_copia_que_falhou_avisa_em_qualquer_vista() {
        for view in [View::Create, View::Library, View::Saved] {
            let mut tela = State { view, ..State::default() };
            tela.copied(false, dict(), Instant::now());
            assert_eq!(tela.notice.unwrap().0, dict().t("regex.copyFail"), "{view:?}");
        }
    }

    /// "Personalizar" leva a busca da biblioteca para o gerador, e o texto que sai dele é outro de propósito.
    #[test]
    fn personalizar_abre_o_gerador_com_os_criterios() {
        let mut tela = State::default();
        let mut cfg = config();
        tela.update(Message::Show(View::Library), &mut cfg, dict());
        let acao = tela.update(Message::Library(library::Message::Customize("lib-bow")), &mut cfg, dict());
        assert_eq!(acao, Action::None);
        assert_eq!(tela.view, View::Create);
        assert!(tela.create.selection().has_class("bows"));
    }

    /// A tela monta em toda vista, nos dois idiomas, em janela larga e apertada.
    #[test]
    fn a_tela_monta_em_toda_vista() {
        let mut cfg = config();
        for lang in UiLang::ALL {
            let dict = Dictionary::new(lang);
            for (view, largura) in [View::Create, View::Library, View::Saved]
                .into_iter()
                .flat_map(|view| [(view, 1200.0), (view, 800.0), (view, 2400.0)])
            {
                let mut tela = State::default();
                tela.update(Message::Show(view), &mut cfg, dict);
                tela.say("aviso".into(), Instant::now());
                let cena = Scene { theme: Theme::for_width(largura), dict, pace: Pace::STILL, config: &cfg };
                let _ = tela.view(cena);
            }
        }
    }
}
