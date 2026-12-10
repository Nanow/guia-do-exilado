//! A aba Builds — porte de `pages/builds` do app em Electron.
//!
//! Uma biblioteca de builds de criadores (busca, favoritas, classe, ascendência, finalidade e idioma) e a página de
//! cada build, com os links do guia dela (Mobalytics, Maxroll, vídeo, Path of Building), que abrem no navegador.
//!
//! **Fora do escopo (decisão de 30/11/2026, `docs/MIGRACAO_RUST.md`):** os links de perfil dos criadores. O nome do
//! criador aparece no cartão e na página, sem link; o guia da build já leva ao perfil dele.
//!
//! As regras estão em `gde_core::builds`. A tela não abre página: devolve [`Action::Open`] e a raiz abre.
//!
//! Desde 10/12/2026, o "Seguir" do `upstream`: a build cujo guia o Guia sabe ler (o Maxroll e os sites de código do
//! PoB2; o Mobalytics não, `docs/PLANO_FUNCOES_UPSTREAM.md`) vira a da aba "Minha build" ([`Action::Follow`]).

use std::collections::{HashMap, HashSet};

use crate::screens::guides::art::{open, Fit, Picture};
use iced::widget::{button, column, container, keyed_column, row, scrollable, stack, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Task};

use gde_core::builds::{self, Build, BuildFilter, Catalog, LinkKind, Purpose};
use gde_core::config::AppConfig;
use gde_core::follow::import::{classify_input, Input};
use gde_core::{Dictionary, UiLang};
use gde_platform::JsonStore;

use crate::motion::Pace;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Onde o conteúdo começa: à direita da ponta do estandarte.
const LEFT: f32 = 100.0;
/// De onde sai a faixa da capa do cartão: perto do alto, onde fica o rosto do personagem.
const TOP: f32 = 0.2;
/// A altura da capa no cartão da biblioteca.
const CARD_ART: f32 = 150.0;
/// A altura da imagem inteira na página da build (a maior em que ela aparece; o cabeçalho da "Minha build" a mostra
/// menor). As imagens têm 1000×1000 (nítidas até o Windows a 200%): abertas no tamanho de uso ([`builds_fit`]), não
/// guardam os pixels que a tela não mostra.
const PAGE_ART: f32 = 280.0;

/// As alturas em que as imagens das builds são abertas, na escala do tema.
fn builds_fit(theme: Theme) -> Fit {
    Fit::of(theme, CARD_ART, PAGE_ART)
}
/// O botão "Seguir" do cartão: largura e altura fixas, para a linha do criador guardar o lugar dele.
const FOLLOW_W: f32 = 104.0;
const FOLLOW_H: f32 = 26.0;

/// As imagens das builds, pelo caminho que o `builds.json` usa.
const PICTURES: &[(&str, &[u8])] = &[
    ("builds/abyssal-lich.webp", include_bytes!("../../../../../assets/builds/abyssal-lich.webp")),
    ("builds/disciple-of-varashta.webp", include_bytes!("../../../../../assets/builds/disciple-of-varashta.webp")),
    ("builds/gemling-legionnaire.webp", include_bytes!("../../../../../assets/builds/gemling-legionnaire.webp")),
    ("builds/lich.webp", include_bytes!("../../../../../assets/builds/lich.webp")),
    ("builds/martial-artist.webp", include_bytes!("../../../../../assets/builds/martial-artist.webp")),
    ("builds/oracle.webp", include_bytes!("../../../../../assets/builds/oracle.webp")),
    ("builds/tactician.webp", include_bytes!("../../../../../assets/builds/tactician.webp")),
];

/// O que a tela recebe da raiz para se desenhar.
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    /// O link de onde veio a build seguida na "Minha build" (vazio: nenhuma, ou uma sem link).
    pub following: &'s str,
}

#[derive(Debug, Clone)]
pub enum Message {
    Query(String),
    Favs,
    Class(Option<String>),
    Ascendancy(String),
    Purpose(Purpose),
    Lang(UiLang),
    Clear,
    Open(String),
    Back,
    Fav(String),
    Link(String),
    /// "Seguir": o link da build que vai para a "Minha build".
    Follow(String),
    /// Uma imagem aberta fora da interface, e em que tamanho.
    Art(&'static str, Fit, Option<Picture>),
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// Abra este endereço no navegador.
    Open(String),
    /// Siga a build deste link na aba "Minha build" (e vá para lá).
    Follow(String),
}

pub struct State {
    catalog: Catalog,
    filter: BuildFilter,
    open: Option<String>,
    favs: Vec<String>,
    /// Onde as favoritas são gravadas. `None` nos testes e nas capturas.
    store: Option<JsonStore>,
    art: HashMap<&'static str, Picture>,
    /// As imagens já pedidas (abertas ou abrindo). A "Minha build" pede só a do cabeçalho dela; a aba, todas.
    asked: HashSet<&'static str>,
    /// Em que tamanho as pedidas foram abertas: a escala da tela crescendo, são pedidas de novo.
    art_fit: Option<Fit>,
}

impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("builds::State").field("open", &self.open).field("favs", &self.favs).finish()
    }
}

impl Default for State {
    fn default() -> Self {
        Self {
            catalog: Catalog::load(),
            filter: BuildFilter::default(),
            open: None,
            favs: Vec::new(),
            store: None,
            art: HashMap::new(),
            asked: HashSet::new(),
            art_fit: None,
        }
    }
}

/// O caminho embutido da imagem de uma build (a chave de [`PICTURES`]), se ela estiver no executável.
fn picture_path(image: &str) -> Option<&'static str> {
    PICTURES.iter().map(|(path, _)| *path).find(|path| !image.is_empty() && *path == image)
}

/// O link pelo qual a build pode ser seguida: o primeiro que a "Minha build" sabe ler (um guia ou planner do Maxroll,
/// ou um site de código do PoB2). O Mobalytics e os vídeos não.
pub fn follow_url(build: &Build) -> Option<&str> {
    build
        .links
        .iter()
        .map(|link| link.url.as_str())
        .find(|url| matches!(classify_input(url), Ok(Input::Planner(_) | Input::Link(_))))
}

impl State {
    /// A tela com as favoritas guardadas. Abre já nas favoritas se o jogador tiver alguma, como no app em Electron.
    pub fn open_store(store: JsonStore) -> Self {
        let favs = store.read().map(|value| builds::favs_from_json(&value)).unwrap_or_default();
        let filter = BuildFilter { only_favs: !favs.is_empty(), ..BuildFilter::default() };
        Self { favs, filter, store: Some(store), ..Self::default() }
    }

    /// As imagens, abertas fora da interface na primeira vez que a aba aparece, no tamanho da escala do `theme`.
    pub fn load_art(&mut self, theme: Theme) -> Task<Message> {
        self.ask(PICTURES.iter().map(|(path, _)| *path), theme)
    }

    /// Só a imagem do cabeçalho da "Minha build" (ver [`State::art_for`]): a aba não precisa das outras seis.
    pub fn load_art_for(&mut self, class: &str, ascendancy: &str, theme: Theme) -> Task<Message> {
        match self.art_build(class, ascendancy).and_then(|build| picture_path(&build.image)) {
            Some(path) => self.ask([path], theme),
            None => Task::none(),
        }
    }

    /// Pede as que ainda não foram pedidas, cada uma numa tarefa. As abertas numa escala menor que a de agora (a janela
    /// foi para outro monitor, a "Escala da interface" cresceu) ficariam esticadas: são soltas e pedidas de novo.
    fn ask(&mut self, paths: impl IntoIterator<Item = &'static str>, theme: Theme) -> Task<Message> {
        let fit = builds_fit(theme);
        if self.art_fit.is_some_and(|had| !had.covers(fit)) {
            self.release_art();
        }
        let fit = *self.art_fit.get_or_insert(fit);
        let fresh: Vec<&'static str> = paths.into_iter().filter(|path| self.asked.insert(*path)).collect();
        Task::batch(fresh.into_iter().filter_map(|path| {
            let bytes = PICTURES.iter().find(|(known, _)| *known == path)?.1;
            Some(Task::perform(async move { open(bytes, TOP, fit) }, move |picture| Message::Art(path, fit, picture)))
        }))
    }

    /// A janela fechou: solta as imagens, que voltam a ser abertas quando a aba aparecer de novo.
    pub fn release_art(&mut self) {
        self.art = HashMap::new();
        self.asked = HashSet::new();
        self.art_fit = None;
    }

    /// Abre as imagens aqui mesmo (capturas e testes), na escala padrão.
    pub fn load_art_now(&mut self) {
        let fit = builds_fit(Theme::default());
        for (path, bytes) in PICTURES {
            if let Some(picture) = open(bytes, TOP, fit) {
                self.art.insert(path, picture);
            }
            self.asked.insert(path);
        }
        self.art_fit = Some(fit);
    }

    fn save(&self) {
        if let Some(store) = &self.store {
            let _ = store.write(&serde_json::json!({ "favs": self.favs }));
        }
    }

    pub fn update(&mut self, message: Message, _config: &mut AppConfig) -> Action {
        match message {
            Message::Query(query) => self.filter.query = query,
            Message::Favs => self.filter.toggle_favs(),
            Message::Class(class) => self.filter.set_class(class.as_deref()),
            Message::Ascendancy(ascendancy) => self.filter.toggle_ascendancy(&ascendancy),
            Message::Purpose(purpose) => self.filter.toggle_purpose(purpose),
            Message::Lang(lang) => self.filter.toggle_lang(lang),
            Message::Clear => self.filter = BuildFilter::default(),
            Message::Open(id) => {
                if self.catalog.builds.iter().any(|build| build.id == id) {
                    self.open = Some(id);
                }
            }
            Message::Back => self.open = None,
            Message::Fav(id) => {
                builds::toggle_fav(&mut self.favs, &id);
                self.save();
            }
            // Só o que o catálogo traz: o endereço já foi conferido na leitura (só `https`).
            Message::Link(url) => {
                let known = self.catalog.builds.iter().flat_map(|build| &build.links).any(|link| link.url == url);
                if known {
                    return Action::Open(url);
                }
            }
            // Idem, e só o link que a "Minha build" sabe ler.
            Message::Follow(url) => {
                if self.catalog.builds.iter().any(|build| follow_url(build) == Some(url.as_str())) {
                    return Action::Follow(url);
                }
            }
            Message::Art(path, fit, picture) => {
                // A que chega depois de a janela fechar (e a arte ser solta), ou aberta numa escala que já mudou, não
                // fica guardada.
                if let Some(picture) = picture.filter(|_| self.asked.contains(path) && self.art_fit == Some(fit)) {
                    self.art.insert(path, picture);
                }
            }
        }
        Action::None
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let builds = self.catalog.in_lang(scene.config.ui.lang);
        match self.open.as_ref().and_then(|id| builds.iter().find(|build| &build.id == id)) {
            Some(build) => self.detail(&scene, build.clone()),
            None => self.library(&scene, &builds),
        }
    }

    /// A imagem de uma build do catálogo da mesma ascendência (senão, da mesma classe): a arte do cabeçalho da "Minha
    /// build". `None` enquanto a imagem não abriu, ou sem build parecida.
    pub fn art_for(&self, class: &str, ascendancy: &str) -> Option<&Picture> {
        self.art.get(self.art_build(class, ascendancy)?.image.as_str())
    }

    /// A build do catálogo cuja imagem vai no cabeçalho da "Minha build": entre as que têm imagem, a primeira da mesma
    /// ascendência, senão a primeira da mesma classe.
    fn art_build(&self, class: &str, ascendancy: &str) -> Option<&Build> {
        let same = |a: &str, b: &str| !a.is_empty() && a.eq_ignore_ascii_case(b);
        let with_image = |build: &&Build| picture_path(&build.image).is_some();
        let builds = &self.catalog.builds;
        builds
            .iter()
            .filter(with_image)
            .find(|build| same(ascendancy, &build.ascendancy))
            .or_else(|| builds.iter().filter(with_image).find(|build| same(class, &build.class)))
    }

    /// O título da aba e a busca.
    fn head<'a>(&self, scene: &Scene<'a>, search: Element<'a, Message>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let line = row![
            text(dict.t("nav.builds")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE),
            container(search).width(Length::Fixed(theme.px(520.0))),
        ]
        .spacing(theme.px(24.0))
        .align_y(Alignment::Center);
        container(line)
            .padding(Padding { top: theme.px(18.0), bottom: theme.px(14.0), left: theme.px(LEFT), right: theme.px(34.0) })
            .into()
    }

    /// O "Seguir" (ou o "Seguindo", que leva à "Minha build") da build, quando o guia dela é um que o Guia sabe ler.
    fn follow_btn<'a>(&self, scene: &Scene<'a>, build: &Build, small: bool) -> Option<Element<'a, Message>> {
        let Scene { theme, dict, following, .. } = *scene;
        let url = follow_url(build)?;
        let on = !following.is_empty() && following == url;
        let label = if on { dict.t("follow.lib.following") } else { dict.t("follow.follow") };
        let tint = if on { tk::OK } else { tk::FORGE_TEXT };
        let face = row![
            widgets::glyph(theme, if on { Icon::Check } else { Icon::Route }, theme.px(if small { 13.0 } else { 15.0 }), tint),
            text(label).font(tk::body_font()).size(theme.fs(if small { Fs::Sm } else { Fs::Md })).wrapping(text::Wrapping::None),
        ]
        .spacing(theme.px(6.0))
        .align_y(Alignment::Center);
        // No cartão o botão tem tamanho fixo e o texto vai ao centro; na página, ele abraça o texto.
        let face: Element<'a, Message> =
            if small { container(face).center_x(Length::Fill).center_y(Length::Fill).into() } else { face.into() };
        let mut button = button(face)
            .padding(Padding::from([theme.px(if small { 2.0 } else { 6.0 }), theme.px(if small { 10.0 } else { 16.0 })]))
            .on_press(Message::Follow(url.to_owned()))
            .style(move |_, status| {
                let touch = Touch::of(status);
                let (background, edge, ink) = if on {
                    (tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM), tk::with_alpha(tk::OK, 0.6), tk::OK)
                } else {
                    (
                        tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM),
                        if touch.lit() { tk::EMBER } else { tk::COPPER },
                        tk::FORGE_TEXT,
                    )
                };
                button::Style {
                    background: Some(background),
                    text_color: ink,
                    border: Border { color: edge, width: 1.0, radius: tk::RADIUS_SM.into() },
                    ..Default::default()
                }
            });
        if small {
            button = button.width(Length::Fixed(theme.px(FOLLOW_W))).height(Length::Fixed(theme.px(FOLLOW_H)));
        }
        Some(button.into())
    }

    fn is_fav(&self, id: &str) -> bool {
        self.favs.iter().any(|item| item == id)
    }

    // ───────────────────────── a biblioteca ─────────────────────────

    fn library<'a>(&'a self, scene: &Scene<'a>, all: &[Build]) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let filter = &self.filter;
        let list = builds::filtered(&self.catalog, all, &self.favs, filter);

        let mut classes = Row::new()
            .spacing(theme.px(8.0))
            .push(pill(
                theme,
                Some(Icon::Star),
                format!("{}  {}", dict.t("builds.favs"), self.favs.len()),
                filter.only_favs,
                Message::Favs,
            ))
            .push(pill(
                theme,
                Some(Icon::Layers),
                dict.t("builds.allClasses"),
                !filter.only_favs && filter.class.is_none(),
                Message::Class(None),
            ));
        for class in self.catalog.classes() {
            let on = !filter.only_favs && filter.class.as_deref() == Some(class);
            classes = classes.push(pill(theme, Some(class_icon(class)), class.to_owned(), on, Message::Class(Some(class.to_owned()))));
        }
        let mut filters = Column::new().spacing(theme.px(10.0)).push(classes.wrap().vertical_spacing(theme.px(8.0)));
        let ascendancies = self.catalog.ascendancies(filter.class.as_deref());
        if !ascendancies.is_empty() {
            let line = ascendancies.into_iter().fold(Row::new().spacing(theme.px(8.0)), |line, asc| {
                line.push(pill(
                    theme,
                    None,
                    asc.to_owned(),
                    filter.ascendancy.as_deref() == Some(asc),
                    Message::Ascendancy(asc.to_owned()),
                ))
            });
            filters = filters.push(line.wrap().vertical_spacing(theme.px(8.0)));
        }
        let mut extra = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
        for purpose in Purpose::ALL {
            extra = extra.push(pill(theme, None, dict.t(purpose.label_key()), filter.purpose == Some(purpose), Message::Purpose(purpose)));
        }
        for lang in UiLang::ALL {
            extra = extra.push(pill(theme, Some(Icon::Globe), dict.t(builds::lang_key(lang)), filter.lang == Some(lang), Message::Lang(lang)));
        }
        if filter.any() {
            extra = extra.push(widgets::link(theme, dict.t("builds.clear"), Message::Clear));
        }
        let count = dict.tp("builds.count", &[("n", &list.len().to_string())]);
        filters = filters.push(
            row![extra.wrap().vertical_spacing(theme.px(8.0)), Space::new().width(Length::Fill), say(theme, count, Fs::Sm, tk::MUTED)]
                .align_y(Alignment::Center),
        );

        let cards: Element<'a, Message> = if list.is_empty() {
            let key = if filter.only_favs && self.favs.is_empty() { "builds.emptyFavs" } else { "builds.empty" };
            say(theme, dict.t(key), Fs::Md, tk::MUTED).into()
        } else {
            let per_row = if theme.room() < 0.8 { 1 } else { 2 };
            let mut grid = Column::new().spacing(theme.px(18.0));
            for pair in list.chunks(per_row) {
                let mut line = Row::new().spacing(theme.px(18.0));
                for build in pair {
                    line = line.push(container(self.card(scene, build)).width(Length::FillPortion(1)));
                }
                for _ in pair.len()..per_row {
                    line = line.push(Space::new().width(Length::FillPortion(1)));
                }
                grid = grid.push(line);
            }
            grid.into()
        };

        let search = widgets::search_field(theme, &dict.t("builds.search"), &filter.query, Message::Query);
        let head = self.head(scene, search);
        let body = column![filters, cards].spacing(theme.px(20.0));
        column![head, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), page(theme, body)].into()
    }

    fn card<'a>(&'a self, scene: &Scene<'a>, build: &Build) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let fav = self.is_fav(&build.id);
        let art = self.picture(theme, build, false, CARD_ART);
        let star = star(theme, dict, fav, build.id.clone());
        let art = stack![art, container(star).width(Length::Fill).align_x(iced::alignment::Horizontal::Right).padding(theme.px(8.0))];
        let creator = self.catalog.creator(&build.creator).map_or_else(|| "—".to_owned(), |creator| creator.name.clone());
        // O "Seguir" fica por cima do cartão (um botão dentro do outro não recebe o clique): a linha do criador guarda
        // o lugar dele, do mesmo tamanho, no canto de baixo.
        let follow = self.follow_btn(scene, build, true);
        let mut by = row![
            widgets::glyph(theme, Icon::Book, theme.px(14.0), tk::MUTED),
            say(theme, creator, Fs::Sm, tk::TEXT_2).width(Length::Fill),
            say(theme, format!("{} →", dict.t("builds.view")), Fs::Sm, tk::COPPER_2),
        ]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center);
        if follow.is_some() {
            by = by.push(Space::new().width(Length::Fixed(theme.px(FOLLOW_W))).height(Length::Fixed(theme.px(FOLLOW_H))));
        }
        let info = column![
            say(theme, class_line(build), Fs::Sm, tk::MUTED),
            text(build.name.clone()).font(tk::title_font()).size(theme.fs(Fs::Lg)).line_height(1.2).color(tk::TITLE),
            say(theme, build.summary.clone(), Fs::Md, tk::TEXT_2),
            tags(theme, dict, build),
            by,
        ]
        .spacing(theme.px(8.0))
        .padding(Padding::from([theme.px(14.0), theme.px(18.0)]));
        let face = button(column![Space::new().height(Length::Fixed(theme.px(150.0))), info])
            .width(Length::Fill)
            .padding(0)
            .on_press(Message::Open(build.id.clone()))
            .style(|_, status| card_skin(Touch::of(status)));
        let mut layers = stack![face, art];
        if let Some(follow) = follow {
            layers = layers.push(
                container(follow)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(iced::alignment::Horizontal::Right)
                    .align_y(iced::alignment::Vertical::Bottom)
                    .padding(Padding::from([theme.px(14.0), theme.px(18.0)])),
            );
        }
        layers.into()
    }

    /// A imagem da build, ou o ícone da classe enquanto ela não abriu (ou quando não há).
    /// No cartão, a faixa recortada do alto da imagem (onde fica o rosto do personagem); na página, a imagem inteira.
    fn picture<'a>(&self, theme: Theme, build: &Build, full: bool, height: f32) -> Element<'a, Message> {
        let tall = theme.px(height);
        let height = Length::Fixed(tall);
        let radius = if full { iced::border::Radius::new(tk::RADIUS) } else { iced::border::Radius::new(tk::RADIUS).bottom(0.0) };
        match self.art.get(build.image.as_str()) {
            Some(art) => crate::screens::guides::picture(if full { &art.full } else { &art.cover }, tall, radius),
            None => container(widgets::emblem(theme, class_icon(&build.class), theme.px(60.0), tk::COPPER_DIM))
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

    // ───────────────────────── a página da build ─────────────────────────

    fn detail<'a>(&'a self, scene: &Scene<'a>, build: Build) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = *scene;
        let fav = self.is_fav(&build.id);
        let follow = self.follow_btn(scene, &build, false);
        let can_follow = follow.is_some();
        let mut line = row![
            widgets::action_btn(theme, Icon::ArrowLeft, Some(dict.t("builds.back")), Some(Message::Back)),
            Space::new().width(Length::Fill),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
        if let Some(follow) = follow {
            line = line.push(follow);
        }
        line = line.push(pill(
            theme,
            Some(if fav { Icon::StarFull } else { Icon::Star }),
            dict.t(if fav { "builds.delFav" } else { "builds.addFav" }),
            fav,
            Message::Fav(build.id.clone()),
        ));
        let head = container(line)
        .padding(Padding { top: theme.px(12.0), bottom: theme.px(12.0), left: theme.px(LEFT), right: theme.px(34.0) });

        let mut about = Column::new()
            .spacing(theme.px(10.0))
            .push(say(theme, class_line(&build), Fs::Sm, tk::MUTED))
            .push(text(build.name.clone()).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.15).color(tk::TITLE))
            .push(tags(theme, dict, &build))
            .push(say(theme, build.summary.clone(), Fs::Lg, tk::TEXT_2));
        match (build.status, &build.league) {
            (None, Some(league)) => {
                about = about.push(status_line(theme, Icon::Info, tk::BLUE, dict.tp("builds.forVersion", &[("v", league)])));
            }
            (Some(status), league) => {
                let mut label = dict.t(status.label_key());
                if let Some(league) = league {
                    label = format!("{label} · {league}");
                }
                let (icon, tone) = match status {
                    builds::Status::Current => (Icon::Check, tk::OK),
                    builds::Status::Waiting => (Icon::Timer, tk::WARN),
                    builds::Status::Old => (Icon::Folder, tk::MUTED),
                };
                about = about.push(status_line(theme, icon, tone, label));
            }
            (None, None) => {}
        }
        // A habilidade é o nome oficial da gema, em inglês: só parte das gemas tem nome em português nos dados
        // (`docs/MIGRACAO_RUST.md`, pendências conhecidas do Linux).
        let skill = (!build.skill.is_empty()).then(|| build.skill.clone());
        let facts: Vec<(&str, &Option<String>, Color)> = vec![
            ("builds.f.skill", &skill, tk::COPPER_2),
            ("builds.f.playstyle", &build.playstyle, tk::TITLE),
            ("builds.f.damage", &build.damage, tk::BLUE),
            ("builds.f.investment", &build.investment, tk::OK),
            ("builds.f.difficulty", &build.difficulty, tk::TITLE),
        ];
        let facts: Vec<Element<'a, Message>> = facts
            .into_iter()
            .filter_map(|(key, value, tone)| {
                let value = value.clone()?;
                Some(
                    container(
                        column![widgets::eyebrow(theme, &dict.t(key)), say(theme, value, Fs::Md, tone)].spacing(theme.px(4.0)),
                    )
                    .width(Length::FillPortion(1))
                    .padding(Padding::from([theme.px(10.0), theme.px(14.0)]))
                    .style(|_| container::Style {
                        background: Some(Background::Color(tk::BG_2)),
                        border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
                        ..Default::default()
                    })
                    .into(),
                )
            })
            .collect();
        if !facts.is_empty() {
            about = about.push(Row::with_children(facts).spacing(theme.px(10.0)));
        }

        let picture = container(self.picture(theme, &build, true, PAGE_ART)).width(Length::FillPortion(2));
        let top: Element<'a, Message> = if theme.room() < 0.8 {
            column![picture, about].spacing(theme.px(18.0)).into()
        } else {
            row![picture, container(about).width(Length::FillPortion(3))].spacing(theme.px(24.0)).into()
        };

        let links: Element<'a, Message> = if build.links.is_empty() {
            say(theme, dict.t("builds.noLinks"), Fs::Md, tk::MUTED).into()
        } else {
            let buttons = build.links.iter().map(|link| {
                let icon = match link.kind {
                    LinkKind::Video => Icon::Play,
                    LinkKind::Pob => Icon::Code,
                    LinkKind::Mobalytics | LinkKind::Maxroll => Icon::Route,
                };
                let mut label = dict.t(link.kind.label_key());
                if !link.label.is_empty() {
                    label = format!("{label} · {}", link.label);
                }
                widgets::action_btn(theme, icon, Some(format!("{label} ↗")), Some(Message::Link(link.url.clone())))
            });
            Row::with_children(buttons).spacing(theme.px(10.0)).wrap().vertical_spacing(theme.px(10.0)).into()
        };

        // O criador: só o nome, sem link de perfil (decisão de 30/11/2026).
        let creator: Element<'a, Message> = match self.catalog.creator(&build.creator) {
            Some(creator) => container(
                column![widgets::eyebrow(theme, &dict.t("builds.by")), say(theme, creator.name.clone(), Fs::Lg, tk::TITLE)]
                    .spacing(theme.px(4.0)),
            )
            .width(Length::Fill)
            .padding(Padding::from([theme.px(14.0), theme.px(18.0)]))
            .style(|_| container::Style {
                background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
                ..Default::default()
            })
            .into(),
            None => Space::new().into(),
        };

        // Como seguir: pelo botão, ou (guia que o Guia não lê, como o do Mobalytics) colando o código do PoB2.
        let how = status_line(
            theme,
            Icon::Route,
            tk::TEXT_2,
            dict.t(if can_follow { "follow.lib.hint" } else { "follow.lib.manual" }),
        );
        let body = column![top, widgets::group_head(theme, &dict.t("builds.links")), links, how, creator].spacing(theme.px(20.0));
        let key = build.id.bytes().fold(7_u64, |hash, byte| hash.wrapping_mul(31).wrapping_add(u64::from(byte)));
        column![
            head,
            widgets::hairline(tk::with_alpha(tk::LINE, 0.7)),
            keyed_column([(key, page(theme, body))]).height(Length::Fill),
        ]
        .into()
    }
}

// ───────────────────────── pedaços ─────────────────────────

fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// "Classe · Ascendência", com os nomes oficiais em inglês, como no jogo e no app em Electron.
fn class_line(build: &Build) -> String {
    if build.ascendancy.is_empty() {
        build.class.clone()
    } else {
        format!("{} · {}", build.class, build.ascendancy)
    }
}

/// Um ícone por classe, só para ajudar a bater o olho (como no app em Electron, aproximado).
fn class_icon(class: &str) -> Icon {
    match class {
        "Ranger" => Icon::Compass,
        "Witch" => Icon::Spark,
        "Sorceress" => Icon::Bolt,
        "Mercenary" => Icon::Shield,
        "Monk" => Icon::Heart,
        "Huntress" => Icon::Eye,
        "Druid" => Icon::Drop,
        _ => Icon::Sword,
    }
}

/// As etiquetas de finalidade e de idioma.
fn tags<'a>(theme: Theme, dict: Dictionary, build: &Build) -> Element<'a, Message> {
    let mut line = Row::new().spacing(theme.px(6.0));
    for purpose in &build.purposes {
        line = line.push(widgets::chip(theme, dict.t(purpose.label_key())));
    }
    for lang in &build.languages {
        line = line.push(widgets::chip(theme, dict.t(builds::lang_key(*lang))));
    }
    line.wrap().vertical_spacing(theme.px(6.0)).into()
}

fn status_line<'a>(theme: Theme, icon: Icon, tone: Color, label: String) -> Element<'a, Message> {
    row![widgets::glyph(theme, icon, theme.px(15.0), tone), say(theme, label, Fs::Sm, tone)]
        .spacing(theme.px(8.0))
        .align_y(Alignment::Center)
        .into()
}

fn star<'a>(theme: Theme, dict: Dictionary, on: bool, id: String) -> Element<'a, Message> {
    let (icon, tint, key) =
        if on { (Icon::StarFull, tk::EDGE, "builds.delFav") } else { (Icon::Star, tk::TEXT_2, "builds.addFav") };
    widgets::tool(theme, icon, tint, dict.t(key), Some(Message::Fav(id)))
}

/// Etiqueta que se clica, com ícone opcional; a quente quando escolhida.
fn pill<'a>(theme: Theme, icon: Option<Icon>, label: String, on: bool, message: Message) -> Element<'a, Message> {
    let tint = if on { tk::FORGE_TEXT } else { tk::TEXT_2 };
    let mut face = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
    if let Some(icon) = icon {
        face = face.push(widgets::glyph(theme, icon, theme.px(15.0), tint));
    }
    face = face.push(text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)));
    button(face)
        .padding(Padding::from([theme.px(6.0), theme.px(14.0)]))
        .on_press(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            let (background, edge, ink) = if on {
                (tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM), tk::COPPER, tk::FORGE_TEXT)
            } else {
                (
                    tk::vertical(tk::BTN_TOP, tk::BTN_BOTTOM),
                    if touch.lit() { tk::COPPER_DIM } else { tk::LINE_2 },
                    if touch.lit() { tk::EMBER } else { tk::TEXT_2 },
                )
            };
            button::Style {
                background: Some(background),
                text_color: ink,
                border: Border { color: edge, width: 1.0, radius: 999.0.into() },
                ..Default::default()
            }
        })
        .into()
}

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

/// Uma vista que rola.
fn page<'a>(theme: Theme, body: Column<'a, Message>) -> Element<'a, Message> {
    let inner = container(body.max_width(theme.px(1240.0))).width(Length::Fill).padding(Padding {
        top: theme.px(20.0),
        right: theme.px(34.0),
        bottom: theme.px(34.0),
        left: theme.px(34.0),
    });
    scrollable(inner).height(Length::Fill).direction(widgets::slim_bar()).style(widgets::slim_rail).into()
}

#[cfg(test)]
mod testes {
    use super::*;

    fn config(lang: UiLang) -> AppConfig {
        gde_core::config::prepare(None, lang).config
    }

    const CHAVES: &[&str] = &[
        "nav.builds", "builds.favs", "builds.search", "builds.allClasses", "builds.p.league-start", "builds.p.endgame",
        "builds.l.pt-BR", "builds.l.en", "builds.clear", "builds.count", "builds.view", "builds.addFav",
        "builds.delFav", "builds.empty", "builds.emptyFavs", "builds.back", "builds.links", "builds.noLinks",
        "builds.t.mobalytics", "builds.t.maxroll", "builds.t.video", "builds.t.pob", "builds.forVersion", "builds.by",
        "builds.s.current", "builds.s.waiting", "builds.s.old", "builds.f.playstyle", "builds.f.damage",
        "builds.f.investment", "builds.f.difficulty", "builds.f.skill",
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

    /// Toda imagem que o catálogo cita está embutida e abre; e toda embutida tem build que a use (cada uma pesa
    /// ~60 a 110 KB no executável).
    #[test]
    fn toda_imagem_das_builds_esta_embutida() {
        let catalogo = Catalog::load();
        for build in &catalogo.builds {
            if !build.image.is_empty() {
                assert!(PICTURES.iter().any(|(path, _)| *path == build.image), "{}", build.image);
            }
        }
        for (path, _) in PICTURES {
            assert!(catalogo.builds.iter().any(|build| build.image == *path), "{path} sem build que a use");
        }
        for (path, bytes) in PICTURES {
            assert!(open(bytes, TOP, builds_fit(Theme::default())).is_some(), "{path}");
        }
    }

    /// O link da build vai para a raiz abrir; endereço que não é do catálogo não sai daqui.
    #[test]
    fn so_abre_link_do_catalogo() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        let url = tela.catalog.builds[0].links[0].url.clone();
        assert_eq!(tela.update(Message::Link(url.clone()), &mut cfg), Action::Open(url));
        assert_eq!(tela.update(Message::Link("https://exemplo.com".into()), &mut cfg), Action::None);
    }

    #[test]
    fn abrir_favoritar_e_voltar() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        tela.update(Message::Open("grim-pillars".into()), &mut cfg);
        assert_eq!(tela.open.as_deref(), Some("grim-pillars"));
        tela.update(Message::Open("nao-existe".into()), &mut cfg);
        assert_eq!(tela.open.as_deref(), Some("grim-pillars"));
        tela.update(Message::Fav("grim-pillars".into()), &mut cfg);
        assert!(tela.is_fav("grim-pillars"));
        tela.update(Message::Back, &mut cfg);
        assert!(tela.open.is_none());
    }

    #[test]
    fn as_favoritas_sao_gravadas_e_a_aba_abre_nelas() {
        let dir = std::env::temp_dir().join(format!("gde-builds-{}", std::process::id()));
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::open_store(JsonStore::new(&dir, "builds-favoritas"));
        assert!(!tela.filter.only_favs, "sem favoritas, abre em todas");
        tela.update(Message::Fav("grim-pillars".into()), &mut cfg);
        let de_novo = State::open_store(JsonStore::new(&dir, "builds-favoritas"));
        assert_eq!(de_novo.favs, ["grim-pillars"]);
        assert!(de_novo.filter.only_favs, "com favoritas, abre nelas");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Nenhum endereço de perfil de criador chega à tela (fora do escopo: docs/MIGRACAO_RUST.md).
    #[test]
    fn o_criador_aparece_sem_link() {
        let tela = State::default();
        for creator in &tela.catalog.creators {
            assert!(!format!("{creator:?}").contains("http"));
        }
    }

    /// O "Seguir" só sai para o link que a "Minha build" sabe ler, e só do catálogo.
    #[test]
    fn so_segue_build_de_guia_que_o_guia_le() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        let seguiveis: Vec<String> = tela.catalog.builds.iter().filter_map(follow_url).map(str::to_owned).collect();
        assert!(!seguiveis.is_empty(), "o catálogo tem ao menos um guia do Maxroll");
        for url in &seguiveis {
            assert!(url.contains("maxroll.gg") || url.contains("pobb.in"), "{url}");
            assert_eq!(tela.update(Message::Follow(url.clone()), &mut cfg), Action::Follow(url.clone()));
        }
        for build in &tela.catalog.builds.clone() {
            for link in &build.links {
                if link.url.contains("mobalytics.gg") || link.url.contains("youtube.com") {
                    assert_eq!(tela.update(Message::Follow(link.url.clone()), &mut cfg), Action::None, "{}", link.url);
                }
            }
        }
        assert_eq!(tela.update(Message::Follow("https://pobb.in/qualquer".into()), &mut cfg), Action::None);
    }

    /// A arte da "Minha build": a imagem de uma build da mesma ascendência, senão da mesma classe.
    #[test]
    fn a_arte_vem_da_mesma_ascendencia_ou_classe() {
        let mut tela = State::default();
        assert!(tela.art_for("Druid", "Oracle").is_none(), "sem as imagens abertas, nada");
        tela.load_art_now();
        let oracle = tela.catalog.builds.iter().find(|build| build.ascendancy == "Oracle").expect("há uma Oracle");
        let image = oracle.image.clone();
        assert!(tela.art_for("", "oracle").is_some_and(|art| std::ptr::eq(art, &tela.art[image.as_str()])));
        assert!(tela.art_for("Druid", "").is_some(), "pela classe");
        assert!(tela.art_for("", "").is_none());
        assert!(tela.art_for("Nenhuma", "Nenhuma").is_none());
    }

    /// A "Minha build" pede só a imagem do cabeçalho dela; a aba pede as outras, cada uma uma vez só. Solta a arte, a
    /// imagem que chega depois não fica.
    #[test]
    fn a_minha_build_pede_so_a_imagem_dela() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        let oracle = tela.catalog.builds.iter().find(|build| build.ascendancy == "Oracle").expect("há uma Oracle");
        let image = oracle.image.clone();
        let theme = Theme::default();
        let _ = tela.load_art_for("", "Oracle", theme);
        assert_eq!(tela.asked.len(), 1);
        assert!(tela.asked.contains(image.as_str()));
        let _ = tela.load_art_for("Druid", "Oracle", theme);
        assert_eq!(tela.asked.len(), 1, "a mesma não é pedida de novo");
        let _ = tela.load_art_for("Nenhuma", "Nenhuma", theme);
        assert_eq!(tela.asked.len(), 1, "sem build parecida, nada");
        let _ = tela.load_art(theme);
        assert_eq!(tela.asked.len(), PICTURES.len());
        tela.release_art();
        assert!(tela.asked.is_empty());
        let (path, bytes) = PICTURES[0];
        let fit = builds_fit(theme);
        tela.update(Message::Art(path, fit, open(bytes, TOP, fit)), &mut cfg);
        assert!(tela.art.is_empty(), "chegou depois de a janela fechar");
    }

    /// A escala da tela cresceu (outro monitor, a "Escala da interface"): as imagens são pedidas de novo, maiores, e a
    /// que chega da escala de antes não fica. Escala menor não pede nada: as abertas servem.
    #[test]
    fn a_escala_maior_pede_as_imagens_de_novo() {
        let mut cfg = config(UiLang::PtBr);
        let mut tela = State::default();
        let normal = Theme::default();
        let dobro = normal.at(normal.pixel() * 2.0);
        let _ = tela.load_art(normal);
        let (path, bytes) = PICTURES[0];
        let antes = builds_fit(normal);
        tela.update(Message::Art(path, antes, open(bytes, TOP, antes)), &mut cfg);
        assert_eq!(tela.art.len(), 1);
        let _ = tela.load_art(dobro);
        assert!(tela.art.is_empty(), "as de antes saem");
        assert_eq!(tela.asked.len(), PICTURES.len(), "e são pedidas de novo");
        tela.update(Message::Art(path, antes, open(bytes, TOP, antes)), &mut cfg);
        assert!(tela.art.is_empty(), "a da escala de antes, chegando atrasada, não fica");
        let agora = builds_fit(dobro);
        tela.update(Message::Art(path, agora, open(bytes, TOP, agora)), &mut cfg);
        assert_eq!(tela.art.len(), 1);
        let _ = tela.load_art(normal);
        assert_eq!(tela.art.len(), 1, "escala menor: as abertas servem");
    }

    /// As imagens de 1000×1000 abrem no tamanho de uso: a inteira e a capa com a altura que a tela chega a mostrar
    /// ([`builds_fit`]).
    #[test]
    fn as_imagens_abrem_no_tamanho_de_uso() {
        let mut tela = State::default();
        tela.load_art_now();
        assert_eq!(tela.art.len(), PICTURES.len());
        let height = |handle: &iced::widget::image::Handle| match handle {
            iced::widget::image::Handle::Rgba { height, .. } => *height,
            other => panic!("esperava uma imagem aberta: {other:?}"),
        };
        let fit = builds_fit(Theme::default());
        for (path, picture) in &tela.art {
            assert_eq!(height(&picture.full), fit.full, "{path}");
            assert!(height(&picture.cover) <= fit.cover, "{path}");
        }
    }

    #[test]
    fn a_tela_monta_em_toda_vista() {
        let mut cfg = config(UiLang::PtBr);
        let mut com_imagens = State::default();
        com_imagens.load_art_now();
        let seguida = com_imagens.catalog.builds.iter().find_map(follow_url).unwrap_or_default().to_owned();
        for lang in UiLang::ALL {
            cfg.ui.lang = lang;
            let dict = Dictionary::new(lang);
            for largura in [1200.0, 800.0] {
                for following in ["", seguida.as_str()] {
                    let scene = || Scene { theme: Theme::for_width(largura), dict, pace: Pace::STILL, config: &cfg, following };
                    let mut tela = State { art: com_imagens.art.clone(), ..State::default() };
                    let _ = tela.view(scene());
                    tela.update(Message::Class(Some("Witch".into())), &mut cfg.clone());
                    let _ = tela.view(scene());
                    for id in tela.catalog.builds.iter().map(|b| b.id.clone()).collect::<Vec<_>>() {
                        tela.update(Message::Open(id), &mut cfg.clone());
                        let _ = tela.view(scene());
                    }
                }
            }
        }
    }
}
