//! A aba Guias — porte de `pages/guides` do app em Electron.
//!
//! Duas vistas: a **biblioteca** (busca, assunto, dificuldade, favoritos, ler mais tarde e histórico) e o **leitor**
//! (capítulos, voltar e avançar, e os blocos de cada capítulo, inclusive a árvore de decisão e a oficina).
//!
//! | Arquivo | O quê |
//! | --- | --- |
//! | `blocks` | O desenho de cada tipo de bloco de um capítulo |
//! | `workshop` | A oficina (simulador de craft) |
//! | `art` | As capas e os ícones das moedas, embutidos |
//!
//! As regras e o conteúdo estão no `gde-core` (`guides`). A tela não abre página nem copia: devolve uma [`Action`] e a
//! raiz faz. O que ela grava é só dela: a estante do leitor, em `guias.json` ([`State::open_store`]).

pub(crate) mod art;
mod blocks;
mod workshop;

use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::widget::{button, column, container, image, keyed_column, row, scrollable, stack, text, Column, Row, Space};
use iced::widget::image::Handle;
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Task};

use gde_core::config::AppConfig;
use gde_core::guides::{self, Category, Filter, Guide, Level, Mark, Shelf, ShelfView};
use gde_core::{Dictionary, GameView};
use gde_platform::JsonStore;

use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quanto o "Copiado" fica no botão, como no app atual.
const COPIED: Duration = Duration::from_millis(1600);
/// Quanto um aviso fica na tela.
const NOTICE: Duration = Duration::from_millis(2200);
/// Onde o conteúdo começa: à direita da ponta do estandarte.
const LEFT: f32 = 100.0;

/// O que a tela recebe da raiz para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    /// Os dados do jogo no idioma da interface e no do jogo: nomes, termos e ícones.
    pub view: GameView<'s>,
}

#[derive(Debug, Clone)]
pub enum Message {
    Query(String),
    Category(Option<Category>),
    Level(Level),
    Shelf(ShelfView),
    Clear,
    Open(&'static str),
    Back,
    Chapter(usize),
    Toggle(Mark, &'static str),
    Copy(String),
    Link(String),
    Workshop(workshop::Message),
    /// Uma capa aberta fora da interface.
    Art(&'static str, Option<art::Picture>),
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// Ponha este texto na área de transferência e conte se deu certo ([`State::copied`]).
    Copy(String),
    /// Abra este endereço no navegador.
    Open(String),
}

#[derive(Default)]
pub struct State {
    filter: Filter,
    /// Guia aberto (`None` = biblioteca) e o capítulo.
    open: Option<&'static str>,
    chapter: usize,
    shelf: Shelf,
    /// Onde a estante é gravada. `None` nos testes e nas capturas: aí nada vai para o disco.
    store: Option<JsonStore>,
    /// A busca copiada há pouco, e quando.
    copied: Option<(String, Instant)>,
    notice: Option<(String, Instant)>,
    workshop: workshop::State,
    /// As capas já abertas.
    art: HashMap<&'static str, art::Picture>,
    /// As capas já pedidas, para não pedir de novo.
    art_asked: bool,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("guides::State").field("open", &self.open).field("chapter", &self.chapter).finish()
    }
}

impl State {
    /// A tela com a estante guardada em `guias.json`, na pasta de dados.
    pub fn open_store(store: JsonStore) -> Self {
        let shelf = store.read().map(|value| Shelf::from_json(&value)).unwrap_or_default();
        let mut state = Self { shelf, store: Some(store), ..Self::default() };
        // Modo captura: `GDE_SECTION=<id>` abre direto um guia.
        if let Ok(id) = std::env::var("GDE_SECTION") {
            state.show(&id, gde_core::UiLang::PtBr);
        }
        state
    }

    /// As capas, abertas fora da interface na primeira vez que a aba aparece.
    pub fn load_art(&mut self) -> Task<Message> {
        if self.art_asked {
            return Task::none();
        }
        self.art_asked = true;
        Task::batch(art::pictures().map(|path| {
            Task::perform(async move { art::decode(path) }, move |handle| Message::Art(path, handle))
        }))
    }

    /// A janela fechou: solta as capas, que voltam a ser abertas quando a aba aparecer de novo.
    pub fn release_art(&mut self) {
        self.art = HashMap::new();
        self.art_asked = false;
    }

    /// Abre as capas aqui mesmo (capturas e testes).
    pub fn load_art_now(&mut self) {
        for path in art::pictures() {
            if let Some(picture) = art::decode(path) {
                self.art.insert(path, picture);
            }
        }
        self.art_asked = true;
    }

    /// Capturas: algumas moedas já usadas na oficina.
    pub fn demo_workshop(&mut self) {
        for orb in [workshop::DEMO[0], workshop::DEMO[1], workshop::DEMO[2]] {
            self.workshop.update(workshop::Message::Use(orb));
        }
    }

    /// O relógio da raiz: o que é passageiro some.
    pub fn tick(&mut self, now: Instant) {
        self.copied.take_if(|(_, at)| now >= *at + COPIED);
        self.notice.take_if(|(_, until)| now >= *until);
    }

    /// A raiz tentou copiar o que a tela pediu.
    pub fn copied(&mut self, done: bool, dict: Dictionary, now: Instant) {
        if !done {
            self.copied = None;
            self.notice = Some((dict.t("regex.copyFail"), now + NOTICE));
        }
    }

    fn save(&self) {
        if let Some(store) = &self.store {
            // Sem disco a estante continua valendo nesta sessão; não há o que avisar.
            let _ = store.write(&self.shelf);
        }
    }

    /// Abre um guia (no capítulo em que o jogador parou).
    fn show(&mut self, id: &str, lang: gde_core::UiLang) {
        let Some(guide) = guides::guide(lang, id) else { return };
        // O id que fica é o do arquivo embutido, que vive o programa inteiro.
        let Some(id) = guides::library(lang).iter().find(|g| g.id == id).map(|g| g.id.as_str()) else { return };
        self.open = Some(id);
        self.chapter = self.shelf.open(guide);
        self.save();
    }

    pub fn update(&mut self, message: Message, config: &mut AppConfig) -> Action {
        let lang = config.ui.lang;
        match message {
            Message::Query(query) => self.filter.query = query,
            Message::Category(category) => self.filter.category = category,
            Message::Level(level) => self.filter.toggle_level(level),
            Message::Shelf(view) => self.filter.toggle_view(view),
            Message::Clear => self.filter = Filter::default(),
            Message::Open(id) => self.show(id, lang),
            Message::Back => self.open = None,
            Message::Chapter(chapter) => {
                let Some(guide) = self.open.and_then(|id| guides::guide(lang, id)) else { return Action::None };
                if chapter < guide.chapters.len() {
                    self.chapter = chapter;
                    self.shelf.go(guide, chapter);
                    self.save();
                }
            }
            Message::Toggle(mark, id) => {
                self.shelf.toggle(mark, id);
                self.save();
            }
            Message::Copy(pattern) => {
                self.copied = Some((pattern.clone(), Instant::now()));
                return Action::Copy(pattern);
            }
            // Só o que um guia traz: o endereço é dos dados embutidos, conferidos por teste (só `https`).
            Message::Link(url) => {
                let known = guides::library(lang)
                    .iter()
                    .flat_map(|guide| guide.chapters.iter().flat_map(|chapter| &chapter.blocks))
                    .any(|block| matches!(block, guides::Block::Links { items } if items.iter().any(|l| l.url == url)));
                if known {
                    return Action::Open(url);
                }
            }
            Message::Workshop(message) => self.workshop.update(message),
            Message::Art(path, picture) => {
                // A que chega depois de a janela fechar (e a arte ser solta) não fica guardada.
                if let Some(picture) = picture.filter(|_| self.art_asked) {
                    self.art.insert(path, picture);
                }
            }
        }
        Action::None
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let lang = scene.config.ui.lang;
        let page = match self.open.and_then(|id| guides::guide(lang, id)) {
            Some(guide) => self.reader(&scene, guide),
            None => self.library(&scene),
        };
        match &self.notice {
            Some((text, _)) => stack![page, widgets::notice(scene.theme, text.clone())].into(),
            None => page,
        }
    }

    // ───────────────────────── a biblioteca ─────────────────────────

    fn library<'a>(&'a self, scene: &Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, view, config, .. } = *scene;
        let all = guides::library(config.ui.lang);
        // O texto pesquisável só é montado enquanto há busca: sem ela, ninguém olha.
        let index: Vec<String> = if self.filter.query.trim().is_empty() {
            Vec::new()
        } else {
            all.iter().map(|guide| guides::search_text(guide, &view)).collect()
        };
        let list = guides::filtered(all, &index, &self.shelf, &self.filter);

        let search = widgets::search_field(theme, &dict.t("guides.search"), &self.filter.query, Message::Query);

        let mut cats = Row::new().spacing(theme.px(8.0)).push(widgets::pick(
            theme,
            dict.t("guides.cat.all"),
            self.filter.category.is_none(),
            false,
            Message::Category(None),
        ));
        for category in Category::ALL {
            cats = cats.push(widgets::pick(
                theme,
                dict.t(category.label_key()),
                self.filter.category == Some(category),
                false,
                Message::Category(Some(category)),
            ));
        }
        let levels = Level::ALL.into_iter().fold(Row::new().spacing(theme.px(8.0)), |levels, level| {
            levels.push(level_button(theme, dict, level, self.filter.level == Some(level)))
        });
        let filters = row![cats.wrap().vertical_spacing(theme.px(8.0)), Space::new().width(Length::Fill), levels]
            .spacing(theme.px(16.0))
            .align_y(Alignment::Center);

        let mut mine = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
        for shelf in ShelfView::MINE {
            let icon = match shelf {
                ShelfView::Fav => Icon::Star,
                ShelfView::Later => Icon::Bookmark,
                _ => Icon::Timer,
            };
            let label = format!("{}  {}", dict.t(shelf.label_key()), self.shelf.count(shelf));
            mine = mine.push(chip_button(theme, icon, label, self.filter.view == shelf, Message::Shelf(shelf)));
        }
        if self.filter.any() {
            mine = mine.push(widgets::link(theme, dict.t("guides.clear"), Message::Clear));
        }

        let cards: Element<'a, Message> = if list.is_empty() {
            say(theme, dict.t("guides.empty"), Fs::Md, tk::MUTED).into()
        } else {
            let per_row = if theme.room() < 0.8 { 1 } else { 2 };
            let mut grid = Column::new().spacing(theme.px(18.0));
            for pair in list.chunks(per_row) {
                let mut line = Row::new().spacing(theme.px(18.0));
                for guide in pair {
                    line = line.push(container(self.card(scene, guide)).width(Length::FillPortion(1)));
                }
                for _ in pair.len()..per_row {
                    line = line.push(Space::new().width(Length::FillPortion(1)));
                }
                grid = grid.push(line);
            }
            grid.into()
        };

        let count = dict.tp("guides.count", &[("n", &list.len().to_string())]);
        let body = column![
            filters,
            mine,
            cards,
            say(theme, count, Fs::Sm, tk::MUTED),
            say(theme, dict.t("guides.more"), Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(18.0));
        let head = container(
            row![
                text(dict.t("guides.library")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE),
                container(search).width(Length::Fixed(theme.px(460.0))),
            ]
            .spacing(theme.px(24.0))
            .align_y(Alignment::Center),
        )
        .padding(Padding { top: theme.px(18.0), bottom: theme.px(14.0), left: theme.px(LEFT), right: theme.px(34.0) });
        column![head, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), page(theme, body, 1240.0)].into()
    }

    /// O cartão de um guia na biblioteca.
    fn card<'a>(&'a self, scene: &Scene<'a>, guide: &'static Guide) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let id = guide.id.as_str();
        let cover = self.cover(theme, guide.cover.as_deref(), 150.0);
        let actions = row![
            widgets::tool(
                theme,
                Icon::Bookmark,
                if self.shelf.has(Mark::Later, id) { tk::EMBER } else { tk::TEXT_2 },
                dict.t(if self.shelf.has(Mark::Later, id) { "guides.delLater" } else { "guides.addLater" }),
                Some(Message::Toggle(Mark::Later, id)),
            ),
            star(theme, dict, self.shelf.has(Mark::Fav, id), id),
        ]
        .spacing(theme.px(4.0));
        let art = stack![
            cover,
            container(actions)
                .width(Length::Fill)
                .align_x(iced::alignment::Horizontal::Right)
                .padding(theme.px(8.0)),
        ];
        let state = if self.shelf.is_done(id) {
            format!("{} ✓", dict.t("guides.done"))
        } else if self.shelf.started(id) {
            format!("{} →", dict.t("guides.continue"))
        } else {
            format!("{} →", dict.t("guides.read"))
        };
        let foot = row![
            widgets::glyph(theme, Icon::Timer, theme.px(14.0), tk::MUTED),
            say(theme, format!("{} min", guide.read_min), Fs::Sm, tk::MUTED).width(Length::Fill),
            say(theme, state, Fs::Sm, tk::COPPER_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
        let info = column![
            meta_line(theme, dict, guide),
            text(guide.title.clone()).font(tk::title_font()).size(theme.fs(Fs::Lg)).line_height(1.2).color(tk::TITLE),
            say(theme, guide.desc.clone(), Fs::Md, tk::TEXT_2),
            foot,
        ]
        .spacing(theme.px(8.0))
        .padding(Padding::from([theme.px(14.0), theme.px(18.0)]));
        // O cartão inteiro abre o guia; os botões de cima respondem antes, por estarem por cima.
        let face = button(column![Space::new().height(Length::Fixed(theme.px(150.0))), info])
            .width(Length::Fill)
            .padding(0)
            .on_press(Message::Open(id))
            .style(|_, status| card_skin(Touch::of(status)));
        stack![face, art].into()
    }

    /// Uma capa, na altura pedida. Sem ela (ainda não aberta), o fundo com o martelo.
    fn cover<'a>(&self, theme: Theme, path: Option<&str>, height: f32) -> Element<'a, Message> {
        let radius = iced::border::Radius::new(tk::RADIUS).bottom(0.0);
        let tall = theme.px(height);
        let height = Length::Fixed(tall);
        match path.and_then(|path| self.art.get(path)) {
            Some(art) => picture(&art.cover, tall, radius),
            None => container(widgets::emblem(theme, Icon::Hammer, theme.px(56.0), tk::COPPER_DIM))
                .width(Length::Fill)
                .height(height)
                .align_x(iced::alignment::Horizontal::Center)
                .align_y(iced::alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(tk::BG_2)),
                    border: Border { radius, ..Default::default() },
                    ..Default::default()
                })
                .into(),
        }
    }

    // ───────────────────────── o leitor ─────────────────────────

    fn reader<'a>(&'a self, scene: &Scene<'a>, guide: &'static Guide) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let id = guide.id.as_str();
        let chapter = self.chapter.min(guide.chapters.len().saturating_sub(1));
        let total = guide.chapters.len();

        let back = widgets::action_btn(theme, Icon::ArrowLeft, Some(dict.t("guides.back")), Some(Message::Back));
        let crumb = say(theme, format!("{} / {}", dict.t(guide.category.label_key()), guide.title), Fs::Sm, tk::MUTED);
        let head = container(row![back, crumb].spacing(theme.px(18.0)).align_y(Alignment::Center)).padding(Padding {
            top: theme.px(12.0),
            bottom: theme.px(12.0),
            left: theme.px(LEFT),
            right: theme.px(34.0),
        });

        // O sumário, à esquerda.
        let mut toc = Column::new().spacing(theme.px(4.0)).push(widgets::eyebrow(theme, &dict.t("guides.inGuide")));
        for (i, item) in guide.chapters.iter().enumerate() {
            toc = toc.push(toc_item(theme, i, &item.title, i == chapter));
        }
        let toc = container(
            scrollable(container(toc).padding(Padding { right: theme.px(10.0), ..Padding::ZERO }))
                .direction(widgets::slim_bar())
                .style(widgets::slim_rail),
        )
        .width(Length::Fixed(theme.px(if theme.room() < 0.8 { 220.0 } else { 270.0 })))
        .height(Length::Fill)
        .padding(Padding { top: theme.px(22.0), left: theme.px(34.0), right: theme.px(12.0), bottom: theme.px(16.0) });

        // O capítulo, à direita.
        let current = &guide.chapters[chapter];
        let later = self.shelf.has(Mark::Later, id);
        let fav = self.shelf.has(Mark::Fav, id);
        let meta = row![
            container(meta_line(theme, dict, guide)).width(Length::Fill),
            chip_button(
                theme,
                Icon::Bookmark,
                dict.t(if later { "guides.delLater" } else { "guides.addLater" }),
                later,
                Message::Toggle(Mark::Later, id),
            ),
            chip_button(
                theme,
                if fav { Icon::StarFull } else { Icon::Star },
                dict.t(if fav { "guides.delFav" } else { "guides.addFav" }),
                fav,
                Message::Toggle(Mark::Fav, id),
            ),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
        let minutes = format!(
            "{} {} · {}",
            guide.read_min,
            dict.t("guides.readMin"),
            dict.tp("guides.chap", &[("n", &(chapter + 1).to_string()), ("total", &total.to_string())])
        );
        let mut article = Column::new()
            .spacing(theme.px(16.0))
            .push(self.cover(theme, guide.cover.as_deref(), 160.0))
            .push(meta)
            .push(text(guide.title.clone()).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.15).color(tk::TITLE))
            .push(say(theme, minutes, Fs::Sm, tk::MUTED))
            .push(widgets::group_head(theme, &current.title));
        if let Some(intro) = &current.intro {
            article = article.push(say(theme, blocks::prepare(scene, intro), Fs::Lg, tk::TEXT_2));
        }
        let ctx = blocks::Ctx {
            scene,
            copied: self.copied.as_ref().map(|(text, _)| text.as_str()),
            workshop: &self.workshop,
            art: &self.art,
        };
        for block in &current.blocks {
            article = article.push(blocks::view(&ctx, block));
        }
        let prev = (chapter > 0).then(|| Message::Chapter(chapter - 1));
        let next = (chapter + 1 < total).then(|| Message::Chapter(chapter + 1));
        article = article.push(
            row![
                widgets::action_btn(theme, Icon::ArrowLeft, Some(dict.t("guides.prev")), prev),
                Space::new().width(Length::Fill),
                widgets::action_btn(theme, Icon::ArrowRight, Some(dict.t("guides.next")), next),
            ]
            .align_y(Alignment::Center),
        );
        let inner = container(article.max_width(theme.px(900.0))).width(Length::Fill).padding(Padding {
            top: theme.px(22.0),
            right: theme.px(34.0),
            bottom: theme.px(34.0),
            left: theme.px(12.0),
        });
        // Um capítulo novo é outra lista: a rolagem começa do topo, como no app atual.
        let key = guide_key(id, chapter);
        let main = keyed_column([(
            key,
            scrollable(inner).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail).into(),
        )])
        .width(Length::Fill)
        .height(Length::Fill);

        column![
            head,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            row![toc, upright(), main].height(Length::Fill),
        ]
        .into()
    }
}

/// Uma imagem já recortada ([`art::open`]), na altura pedida e centrada na largura. Com `Contain` ela nunca passa
/// da caixa: numa janela mais larga que a proporção sobra fundo dos lados, em vez de a imagem vazar sobre o texto.
pub(crate) fn picture<'a, M: 'a>(handle: &Handle, height: f32, radius: iced::border::Radius) -> Element<'a, M> {
    container(
        image(handle.clone())
            .height(Length::Fixed(height))
            .content_fit(iced::ContentFit::Contain)
            .border_radius(radius)
            .opacity(0.9_f32),
    )
    .width(Length::Fill)
    .height(Length::Fixed(height))
    .align_x(iced::alignment::Horizontal::Center)
    .style(|_| container::Style { background: Some(Background::Color(tk::BG_2)), ..Default::default() })
    .into()
}

/// Um número que muda com o guia e com o capítulo.
fn guide_key(id: &str, chapter: usize) -> u64 {
    id.bytes().fold(chapter as u64, |hash, byte| hash.wrapping_mul(31).wrapping_add(u64::from(byte)))
}

// ───────────────────────── pedaços ─────────────────────────

/// Um texto da tela.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// Assunto · dificuldade.
fn meta_line<'a>(theme: Theme, dict: Dictionary, guide: &Guide) -> Element<'a, Message> {
    row![
        say(theme, dict.t(guide.category.label_key()), Fs::Sm, tk::MUTED),
        say(theme, "·", Fs::Sm, tk::MUTED),
        say(theme, dict.t(guide.level.label_key()), Fs::Sm, level_color(guide.level)),
    ]
    .spacing(theme.px(6.0))
    .into()
}

fn level_color(level: Level) -> Color {
    match level {
        Level::Iniciante => tk::OK,
        Level::Intermediario => tk::WARN,
        Level::Avancado => tk::DANGER,
    }
}

/// A estrela de favorito, cheia e dourada, ou só o contorno.
fn star<'a>(theme: Theme, dict: Dictionary, on: bool, id: &'static str) -> Element<'a, Message> {
    let (icon, tint, key) =
        if on { (Icon::StarFull, tk::EDGE, "guides.delFav") } else { (Icon::Star, tk::TEXT_2, "guides.addFav") };
    widgets::tool(theme, icon, tint, dict.t(key), Some(Message::Toggle(Mark::Fav, id)))
}

/// O botão de uma dificuldade: os três tracinhos, acesos até o nível dele, e o nome.
fn level_button<'a>(theme: Theme, dict: Dictionary, level: Level, on: bool) -> Element<'a, Message> {
    let color = level_color(level);
    let bars = (0..3).fold(Row::new().spacing(theme.px(2.0)).align_y(Alignment::End), |bars, i| {
        let lit = i < level.bars();
        bars.push(
            container(Space::new().width(Length::Fixed(theme.px(4.0))).height(Length::Fixed(theme.px(6.0 + 3.0 * i as f32))))
                .style(move |_| container::Style {
                    background: Some(Background::Color(if lit { color } else { tk::LINE_2 })),
                    border: Border { radius: 1.0.into(), ..Default::default() },
                    ..Default::default()
                }),
        )
    });
    let face = row![bars, text(dict.t(level.label_key())).font(tk::body_font()).size(theme.fs(Fs::Sm))]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
    let face = button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(12.0)]))
        .on_press(Message::Level(level))
        .style(move |_, status| pill_skin(Touch::of(status), on));
    hint(theme, face.into(), dict.t(level.about_key()))
}

/// O nome de um controle, ao passar o mouse.
fn hint<'a>(theme: Theme, face: Element<'a, Message>, label: String) -> Element<'a, Message> {
    let name = container(text(label).font(tk::body_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT))
        .padding(Padding::from([theme.px(4.0), theme.px(10.0)]))
        .max_width(theme.px(280.0))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        });
    iced::widget::tooltip(face, name, iced::widget::tooltip::Position::Bottom)
        .gap(theme.px(4.0))
        .delay(Duration::from_millis(350))
        .into()
}

/// Botão em forma de etiqueta, com ícone: as partes da estante e as marcas do guia aberto.
fn chip_button<'a>(theme: Theme, icon: Icon, label: String, on: bool, message: Message) -> Element<'a, Message> {
    let tint = if on { tk::FORGE_TEXT } else { tk::TEXT_2 };
    let face = row![widgets::glyph(theme, icon, theme.px(15.0), tint), text(label).font(tk::body_font()).size(theme.fs(Fs::Sm))]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
    button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(14.0)]))
        .on_press(message)
        .style(move |_, status| pill_skin(Touch::of(status), on))
        .into()
}

/// A pele das etiquetas que se clicam: a quente quando escolhida.
fn pill_skin(touch: Touch, on: bool) -> button::Style {
    let (background, edge, ink) = if on {
        (tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT)
    } else {
        let lit = touch.lit();
        (
            tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM),
            if lit { tk::COPPER_DIM } else { tk::LINE_2 },
            if lit { tk::EMBER } else { tk::TEXT_2 },
        )
    };
    button::Style {
        background: Some(background),
        text_color: ink,
        border: Border { color: edge, width: 1.0, radius: 999.0.into() },
        ..Default::default()
    }
}

/// A pele do cartão de guia: o painel, com a borda de cobre quando o mouse passa.
fn card_skin(touch: Touch) -> button::Style {
    button::Style {
        background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
        text_color: tk::TEXT,
        border: Border {
            color: if touch.lit() { tk::COPPER_DIM } else { tk::LINE },
            width: 1.0,
            radius: tk::RADIUS.into(),
        },
        ..Default::default()
    }
}

/// Um capítulo no sumário: o número e o nome.
fn toc_item<'a>(theme: Theme, i: usize, title: &str, active: bool) -> Element<'a, Message> {
    let face = row![
        say(theme, format!("{:02}", i + 1), Fs::Sm, if active { tk::COPPER_2 } else { tk::MUTED }),
        text(title.to_owned()).font(tk::body_font()).size(theme.fs(Fs::Md)).line_height(1.2),
    ]
    .spacing(theme.px(10.0))
    .align_y(Alignment::Center);
    button(face)
        .width(Length::Fill)
        .padding(Padding::from([theme.px(8.0), theme.px(10.0)]))
        .on_press(Message::Chapter(i))
        .style(move |_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(if active { tk::here() } else { Background::Color(widgets::veil(touch, 0.03)) }),
                text_color: if active {
                    tk::TITLE
                } else if touch.lit() {
                    tk::TEXT
                } else {
                    tk::TEXT_2
                },
                border: Border { radius: tk::RADIUS_SM.into(), ..Default::default() },
                ..Default::default()
            }
        })
        .into()
}

/// Uma vista que rola, até esta largura em pixels do desenho.
fn page<'a>(theme: Theme, body: Column<'a, Message>, width: f32) -> Element<'a, Message> {
    let inner = container(body.max_width(theme.px(width))).width(Length::Fill).padding(Padding {
        top: theme.px(20.0),
        right: theme.px(34.0),
        bottom: theme.px(34.0),
        left: theme.px(34.0),
    });
    scrollable(inner).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail).into()
}

/// Fio vertical de 1 ponto, separando as colunas.
fn upright<'a>() -> Element<'a, Message> {
    container(Space::new().width(1).height(Length::Fill))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::LINE, 0.7))),
            ..Default::default()
        })
        .into()
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::config::GameNames;
    use gde_core::{GameData, UiLang};

    fn config(lang: UiLang) -> AppConfig {
        gde_core::config::prepare(None, lang).config
    }

    /// As chaves que a tela usa, vindas do app atual ou escritas para o porte.
    const CHAVES: &[&str] = &[
        "guides.search", "guides.cat.all", "guides.cat.campanha", "guides.cat.endgame", "guides.cat.farm",
        "guides.cat.crafting", "guides.cat.economia", "guides.lvl.iniciante", "guides.lvl.intermediario",
        "guides.lvl.avancado", "guides.lvl.iniciante.d", "guides.lvl.intermediario.d", "guides.lvl.avancado.d",
        "guides.view.fav", "guides.view.later", "guides.view.recent", "guides.count", "guides.empty", "guides.clear",
        "guides.addFav", "guides.delFav", "guides.addLater", "guides.delLater", "guides.back", "guides.inGuide",
        "guides.copy", "guides.copied", "guides.continue", "guides.done", "guides.chap", "guides.readMin",
        "guides.read", "guides.more", "guides.library", "guides.prev", "guides.next", "regex.copyFail",
        "guides.ws.title", "guides.ws.new", "guides.ws.mods", "guides.ws.none", "guides.ws.prefixes",
        "guides.ws.suffixes", "guides.ws.currencies", "guides.ws.hint", "guides.ws.used", "guides.bars.level",
        "ws.why.normal", "ws.why.magic", "ws.why.magicFull", "ws.why.normalOrMagic",
        "ws.why.rare", "ws.why.rareFull", "ws.why.noMods", "ws.msg.transmute", "ws.msg.augment", "ws.msg.regal",
        "ws.msg.alchemy", "ws.msg.exalt", "ws.msg.chaos", "ws.msg.annul", "ws.msg.divine", "dt.aria",
        "dt.normal", "dt.magic", "dt.rare", "dt.mods0", "dt.mods1", "dt.mods2", "dt.mods3", "dt.mods4", "dt.ask",
        "dt.yes", "dt.no", "dt.regal", "dt.keeps", "dt.alchemy", "dt.foot",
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

    /// Toda capa e ilustração que os guias citam está embutida.
    #[test]
    fn toda_imagem_dos_guias_esta_embutida() {
        let embutidas: Vec<&str> = art::pictures().collect();
        for lang in UiLang::ALL {
            for guide in guides::library(lang) {
                if let Some(cover) = &guide.cover {
                    assert!(embutidas.contains(&cover.as_str()), "{cover}");
                }
                for block in guide.chapters.iter().flat_map(|c| &c.blocks) {
                    if let guides::Block::Image { src, .. } = block {
                        assert!(embutidas.contains(&src.as_str()), "{src}");
                    }
                }
            }
        }
    }

    #[test]
    fn abrir_ler_e_voltar() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        assert_eq!(tela.update(Message::Open("craft-basico"), &mut cfg), Action::None);
        assert_eq!((tela.open, tela.chapter), (Some("craft-basico"), 0));
        tela.update(Message::Chapter(3), &mut cfg);
        assert_eq!(tela.chapter, 3);
        tela.update(Message::Chapter(99), &mut cfg);
        assert_eq!(tela.chapter, 3, "capítulo que não existe não muda nada");
        tela.update(Message::Back, &mut cfg);
        assert!(tela.open.is_none());
        tela.update(Message::Open("craft-basico"), &mut cfg);
        assert_eq!(tela.chapter, 3, "volta onde parou");
        assert_eq!(tela.shelf.recent, ["craft-basico"]);
        tela.update(Message::Open("nao-existe"), &mut cfg);
        assert_eq!(tela.open, Some("craft-basico"));
    }

    #[test]
    fn copiar_e_abrir_link_sao_pedidos() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        let agora = Instant::now();
        assert_eq!(tela.update(Message::Copy("\"m life\"".into()), &mut cfg), Action::Copy("\"m life\"".into()));
        assert!(tela.copied.is_some());
        tela.tick(Instant::now() + COPIED);
        assert!(tela.copied.is_none(), "o \"Copiado\" some sozinho");
        tela.copied(false, Dictionary::new(UiLang::PtBr), agora);
        assert!(tela.notice.is_some(), "a cópia que falhou avisa");
        let url = "https://poe2db.tw/us/Crafting".to_owned();
        assert_eq!(tela.update(Message::Link(url.clone()), &mut cfg), Action::Open(url));
        assert_eq!(tela.update(Message::Link("https://exemplo.com".into()), &mut cfg), Action::None, "só link de guia");
    }

    /// A estante vai para o arquivo e volta dele.
    #[test]
    fn a_estante_e_gravada_e_lida() {
        let dir = std::env::temp_dir().join(format!("gde-guias-{}", std::process::id()));
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::open_store(JsonStore::new(&dir, "guias"));
        tela.update(Message::Toggle(Mark::Fav, "regex-no-poe2"), &mut cfg);
        tela.update(Message::Open("craft-basico"), &mut cfg);
        tela.update(Message::Chapter(2), &mut cfg);
        let de_novo = State::open_store(JsonStore::new(&dir, "guias"));
        assert_eq!(de_novo.shelf, tela.shelf);
        assert_eq!(de_novo.shelf.progress.get("craft-basico"), Some(&2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A tela monta em toda vista e em todo capítulo, nos dois idiomas da interface e do jogo, larga e apertada.
    ///
    /// Sem otimização, desenhar é caro: todo capítulo em uma combinação, e o primeiro de cada guia nas outras.
    #[test]
    fn a_tela_monta_em_todo_capitulo() {
        let dados = GameData::load().unwrap();
        let mut com_capas = State::default();
        com_capas.load_art_now();
        for lang in UiLang::ALL {
            for names in [GameNames::Pt, GameNames::En] {
                let mut cfg = config(lang);
                cfg.ui.game_names = names;
                let dict = Dictionary::new(lang).with_game(names);
                for largura in [1200.0, 800.0] {
                    let completo = largura > 1000.0 && (lang == UiLang::PtBr) == (names == GameNames::Pt);
                    let mut tela = State { art: com_capas.art.clone(), ..State::default() };
                    tela.update(Message::Query("orb".into()), &mut cfg);
                    let theme = Theme::for_width(largura);
                    let _ = tela.view(Scene { theme, dict, pace: Pace::STILL, config: &cfg, view: dados.view(lang, names) });
                    for guide in guides::library(lang) {
                        tela.update(Message::Open(guide.id.as_str()), &mut cfg);
                        let capitulos = if completo { guide.chapters.len() } else { 1 };
                        for i in 0..capitulos {
                            tela.update(Message::Chapter(i), &mut cfg);
                            let cena =
                                Scene { theme, dict, pace: Pace::STILL, config: &cfg, view: dados.view(lang, names) };
                            let _ = tela.view(cena);
                        }
                    }
                }
            }
        }
    }
}
