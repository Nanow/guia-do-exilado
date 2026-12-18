//! A moldura da "Minha build", igual nas três subabas (o canvas "Minha build com o PoB2 dentro", 18/12/2026): a linha das
//! subabas (as Etapas e, depois do rótulo PoB2, o Comparar e a Buscar upgrade), a faixa da build seguida com o "Trocar de
//! build", o quadro dele, e o painel que pede uma build do PoB2 quando a seguida não serve para as contas.
//!
//! As medidas de altura são fixas porque os quadros (o "Trocar de build", a lista das etapas, a das habilidades) abrem
//! por cima da tela, logo abaixo da linha que os chama.

use iced::widget::{button, column, container, image, mouse_area, row, scrollable, text, Column, Row, Space};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::follow::page;
use gde_core::follow::{FollowBuild, SourceKind};
use gde_platform::pob_paths::BuildFile;

use super::parts;
use super::{can_refresh, say, source_key, Message, Scene, State};
use crate::motion::{self, Look};
use crate::screens::pob::{self, compare, look};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// O que separa a tela do cabeçalho, e as linhas entre si.
pub(super) const TOP: f32 = 14.0;
pub(super) const GAP: f32 = 12.0;
/// A altura da linha das subabas, a da faixa da build e a de uma linha de aviso.
pub(super) const TABS: f32 = 44.0;
const STRIP: f32 = 68.0;
const NOTE: f32 = 40.0;
/// A arte da ascendência na faixa, e a largura de quem é a build.
const ART: (f32, f32) = (96.0, 60.0);
const WHO: f32 = 372.0;
/// O espaço entre as partes da faixa.
const PART: f32 = 22.0;
/// A largura média de uma letra da Cinzel (a dos nomes), em fração da altura.
const TITLE_EM: f32 = 0.66;
/// Quantas builds do PoB2 o "Trocar de build" e o convite mostram de uma vez (o filtro acha as outras).
const SHOWN: usize = 8;

/// A largura da tela em pixels do desenho.
pub(super) fn design_width(theme: Theme) -> f32 {
    theme.room() * 1320.0
}

/// A janela é estreita demais para a faixa numa linha só: a arte sai, e os números vão para a linha de baixo.
fn tight(theme: Theme) -> bool {
    design_width(theme) < 980.0
}

/// A altura da faixa da build.
fn strip_height(theme: Theme) -> f32 {
    if tight(theme) { STRIP * 2.0 } else { STRIP }
}

/// Onde começa o que vem depois da faixa, em pixels do desenho: é de onde os quadros dela descem.
pub(super) fn below_strip(theme: Theme) -> f32 {
    TOP + TABS + GAP + strip_height(theme)
}

/// Onde começa o lado direito da faixa.
fn aside_left(theme: Theme) -> f32 {
    if tight(theme) { look::LEFT } else { look::LEFT + ART.0 + PART + WHO + PART }
}

/// Um botão baixo, sem fundo (30 de altura), para as linhas apertadas.
pub(super) fn low_btn<'a>(theme: Theme, content: impl Into<Element<'a, Message>>, message: Option<Message>) -> Element<'a, Message> {
    button(container(content).height(Length::Fill).center_y(Length::Fill))
        .height(Length::Fixed(theme.px(30.0)))
        .padding(Padding::from([0.0, theme.px(11.0)]))
        .on_press_maybe(message)
        .style(|_, status| {
            let touch = Touch::of(status);
            button::Style {
                background: Some(Background::Color(if touch == Touch::Down { tk::SINK } else { Color::TRANSPARENT })),
                text_color: match touch {
                    Touch::Off => tk::faded(tk::TEXT_2),
                    _ if touch.lit() => tk::TEXT,
                    _ => tk::TEXT_2,
                },
                border: Border { color: if touch.lit() { tk::COPPER_DIM } else { tk::LINE_2 }, width: 1.0, radius: tk::RADIUS_SM.into() },
                ..Default::default()
            }
        })
        .into()
}

/// O texto de um [`low_btn`].
pub(super) fn low_text<'a>(theme: Theme, label: String) -> text::Text<'a> {
    text(label).font(tk::body_font()).size(theme.fs(Fs::Sm)).wrapping(text::Wrapping::None)
}

/// Um quadro aberto por cima da tela: no lugar dele, e o clique fora o fecha.
pub(super) fn over<'a>(theme: Theme, card: Element<'a, Message>, top: f32, left: f32, close: Message) -> Element<'a, Message> {
    // O fundo da página embaixo do quadro não recebe o clique nem a roda do mouse.
    let placed = container(iced::widget::opaque(card)).width(Length::Fill).height(Length::Fill).padding(Padding {
        top: theme.px(top),
        left: theme.px(left),
        right: theme.px(look::SIDE),
        bottom: theme.px(TOP),
    });
    iced::widget::stack![
        mouse_area(container(Space::new()).width(Length::Fill).height(Length::Fill)).on_press(close),
        placed,
    ]
    .into()
}

// ───────────────────────── as subabas ─────────────────────────

/// A linha das subabas: as Etapas, e as duas do PoB2 depois do rótulo dele. Sem build seguida (e sem ter chegado nelas
/// pelo jogo), as do PoB2 ficam apagadas, com o motivo ao lado.
pub(super) fn tabs<'a>(scene: Scene<'a>, open: bool) -> Element<'a, Message> {
    let Scene { theme, dict, pace, pob, sub, .. } = scene;
    let tab = |target: Option<pob::Sub>, label: String, mark: Option<Element<'a, Message>>| {
        let live = open || target.is_none();
        widgets::subtab(theme, label, mark, sub == target, live.then_some(Message::Open(target)))
    };
    // O ponto: chegou item pela tecla do jogo, e o Comparar ainda não foi aberto.
    let news = (pob.compare.has_news() && sub != Some(pob::Sub::Compare)).then(|| look::dot(theme, tk::COPPER_2));
    let rule = container(Space::new().width(1.0).height(theme.px(22.0)))
        .style(|_| container::Style { background: Some(Background::Color(tk::LINE_2)), ..Default::default() });
    let group = container(look::caption(theme, &dict.t("nav.pob"), tk::MUTED)).height(Length::Fixed(theme.px(TABS))).center_y(Length::Fixed(theme.px(TABS)));
    let line = row![
        tab(None, dict.t("follow.stages.title"), None),
        rule,
        group,
        tab(Some(pob::Sub::Compare), dict.t("pob.tab.compare"), news),
        tab(Some(pob::Sub::Upgrade), dict.t("pob.tab.upgrade"), None),
    ]
    .spacing(theme.px(24.0))
    .align_y(Alignment::Center);
    let at = match sub {
        None => 0,
        Some(pob::Sub::Compare) => 3,
        Some(pob::Sub::Upgrade) => 4,
    };
    let mut head = row![motion::marker(pace, Look::Line, Some(at), line)].spacing(theme.px(24.0)).align_y(Alignment::Center);
    if !open {
        head = head.push(say(theme, dict.t("follow.tabs.locked"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None));
    }
    let gear = if sub.is_some() { Message::Pob(pob::Message::Settings) } else { Message::Settings };
    let head = head.push(Space::new().width(Length::Fill)).push(widgets::settings_link(theme, dict.t("set.gear"), gear));
    container(head).height(Length::Fixed(theme.px(TABS))).padding(edges(theme)).into()
}

/// As margens da linha das subabas e da faixa: à direita da ponta do estandarte.
fn edges(theme: Theme) -> Padding {
    Padding { top: 0.0, right: theme.px(look::SIDE), bottom: 0.0, left: theme.px(look::LEFT) }
}

// ───────────────────────── a faixa da build ─────────────────────────

/// O nome com a letra dos títulos, cortado no que cabe.
fn big_name<'a>(theme: Theme, name: &str) -> text::Text<'a> {
    let fits = (theme.px(WHO) / (theme.fs(Fs::Xl) * TITLE_EM)).floor() as usize;
    text(widgets::ellipsis(name, fits)).font(tk::title_font()).size(theme.fs(Fs::Xl)).line_height(1.15).color(tk::TITLE).wrapping(text::Wrapping::None)
}

/// Um número da faixa: o rótulo em cima, o valor embaixo.
fn fact<'a>(theme: Theme, label: String, value: String, color: Color) -> Element<'a, Message> {
    column![
        say(theme, label, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        say(theme, value, Fs::Lg, color).wrapping(text::Wrapping::None),
    ]
    .into()
}

impl State {
    /// A faixa da build seguida, a mesma nas três subabas; o lado direito muda: nas Etapas, o nível e o caminho até a
    /// próxima; nas do PoB2, a habilidade principal e os números dele.
    pub(super) fn strip<'a>(&'a self, scene: Scene<'a>, build: Option<&'a FollowBuild>) -> Element<'a, Message> {
        let Scene { theme, dict, config, pob, sub, data, .. } = scene;
        let free = design_width(theme) - aside_left(theme) - look::SIDE;
        let aside: Element<'a, Message> = match (sub, build) {
            (None, Some(build)) => journey(scene, build, free),
            (Some(_), _) if pob.compare.ready() => pob
                .compare
                .figures(theme, dict, config.ui.game_names, data, free)
                .map(|message| Message::Pob(pob::Message::Compare(message))),
            _ => Space::new().width(Length::Fill).into(),
        };
        let who = match build {
            Some(build) => self.who(scene, build),
            None => self.nobody(scene),
        };
        let line: Element<'a, Message> = if tight(theme) {
            column![container(who).height(Length::Fixed(theme.px(STRIP))), container(aside).height(Length::Fill).center_y(Length::Fill)].into()
        } else {
            row![art(scene), who, container(aside).width(Length::Fill)].spacing(theme.px(PART)).align_y(Alignment::Center).into()
        };
        container(line).width(Length::Fill).height(Length::Fixed(theme.px(strip_height(theme)))).padding(edges(theme)).clip(true).into()
    }

    /// Quem é a build: a classe, o nome, e de onde ela veio com o "Trocar de build".
    fn who<'a>(&'a self, scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let class = [build.class_name.as_str(), build.ascendancy.as_str()].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" · ");
        let name = if build.name.trim().is_empty() { dict.t("follow.head.noName") } else { build.name.trim().to_owned() };
        let mut line = row![say(theme, origin(scene, build), Fs::Sm, tk::MUTED).line_height(1.2).wrapping(text::Wrapping::None)]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center);
        if can_refresh(build) {
            let label = if self.busy { dict.t("follow.import.busy") } else { dict.t("follow.head.refresh") };
            line = line.push(widgets::accent_link(theme, label, Message::Refresh));
        }
        column![eyebrow(theme, &class, tk::COPPER_2), big_name(theme, &name), line.push(self.change_link(scene))]
            .spacing(theme.px(1.0))
            .width(Length::Fixed(theme.px(WHO)))
            .into()
    }

    /// A faixa sem build seguida (o Comparar aberto pelo card do jogo): a build que o PoB2 usou, e o caminho para segui-la.
    fn nobody<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pob, .. } = scene;
        let mut line = Row::new().spacing(theme.px(12.0)).align_y(Alignment::Center);
        if let Some(path) = pob.compare.build_path() {
            line = line.push(widgets::accent_link(theme, dict.t("follow.loose.follow"), Message::PickFile(path.to_path_buf())));
        }
        let name = pob.compare.build_name().unwrap_or_else(|| dict.t("follow.loose.name"));
        column![eyebrow(theme, &dict.t("follow.loose.title"), tk::MUTED), big_name(theme, &name), line.push(self.change_link(scene))]
            .spacing(theme.px(1.0))
            .width(Length::Fixed(theme.px(WHO)))
            .into()
    }

    fn change_link<'a>(&self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let chevron = if self.choosing { Icon::ChevronUp } else { Icon::ChevronDown };
        row![
            widgets::accent_link(theme, dict.t("follow.change"), Message::Choose),
            mouse_area(widgets::glyph(theme, chevron, theme.px(12.0), tk::COPPER_2)).on_press(Message::Choose),
        ]
        .spacing(theme.px(5.0))
        .align_y(Alignment::Center)
        .into()
    }

    /// A linha do resultado de uma importação ou de um "Atualizar", entre a faixa e a tela (com o "Trocar de build"
    /// aberto, ela aparece dentro dele).
    pub(super) fn note<'a>(&'a self, scene: Scene<'a>) -> Option<Element<'a, Message>> {
        if self.choosing {
            return None;
        }
        self.banner(scene.theme, scene.dict)
            .map(|banner| container(banner).height(Length::Fixed(scene.theme.px(NOTE))).clip(true).into())
    }

    /// A altura que a linha do resultado ocupa, com o espaço depois dela.
    pub(super) fn note_height(&self) -> f32 {
        if self.status.is_some() && !self.choosing { NOTE + GAP } else { 0.0 }
    }

    /// O quadro aberto por cima da tela, se houver, já no lugar.
    pub(super) fn popover<'a>(&'a self, scene: Scene<'a>, build: Option<&'a FollowBuild>) -> Option<Element<'a, Message>> {
        let Scene { theme, dict, config, pob, sub, data, .. } = scene;
        let top = below_strip(theme);
        if self.choosing {
            return Some(over(theme, self.change(scene, build), top + 4.0, look::LEFT, Message::Choose));
        }
        if sub.is_some() {
            let (card, from) = pob.compare.popover(theme, dict, config.ui.game_names, data)?;
            let card = card.map(|message| Message::Pob(pob::Message::Compare(message)));
            let close = Message::Pob(pob::Message::Compare(compare::Message::ClosePopover));
            return Some(over(theme, card, top + 4.0, aside_left(theme) + from, close));
        }
        let build = build?;
        self.listing.then(|| over(theme, parts::stage_list(scene, build, self.shown(scene, build), &self.levels), self.bar_bottom(theme) + 6.0, 162.0, Message::Stages))
    }

    /// Onde a barra da etapa termina, em pixels do desenho.
    fn bar_bottom(&self, theme: Theme) -> f32 {
        below_strip(theme) + GAP + self.note_height() + parts::BAR
    }

    // ───────────────────────── trocar de build ─────────────────────────

    /// O "Trocar de build": o campo do código, as builds do PoB2, as guardadas, a pasta e o "Parar de seguir".
    fn change<'a>(&'a self, scene: Scene<'a>, build: Option<&'a FollowBuild>) -> Element<'a, Message> {
        let Scene { theme, dict, pob, catalog, .. } = scene;
        let head = row![
            look::heading(theme, dict.t("follow.change"), Fs::Lg).width(Length::Fill),
            say(theme, dict.t("follow.change.scope"), Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        let mut body = Column::new().spacing(theme.px(14.0)).push(head).push(self.banner(theme, dict));
        body = body.push(self.importer(scene, &dict.t("follow.import.label"), dict.t("follow.import.sites")));
        if catalog {
            body = body.push(widgets::accent_link(theme, format!("{} {}", dict.t("follow.empty.or"), dict.t("follow.empty.library")), Message::Library));
        }
        body = body.push(self.pick(scene, build));
        body = body.push(saved(scene));
        let mut foot = row![match pob.compare.builds_folder() {
            Some(path) => say(theme, dict.tp("follow.change.folder", &[("path", &widgets::ellipsis(&path, 44))]), Fs::Sm, tk::MUTED).width(Length::Fill),
            None => say(theme, "", Fs::Sm, tk::MUTED).width(Length::Fill),
        }]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        foot = foot.push(low_btn(theme, low_text(theme, dict.t("follow.change.other")), Some(Message::Pob(pob::Message::Settings))));
        if build.is_some() {
            foot = foot.push(self.stop(scene));
        }
        let body = body.push(widgets::hairline(tk::LINE)).push(foot);
        let inner = scrollable(container(body).padding(Padding { right: theme.px(14.0), ..Padding::ZERO }))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail);
        look::popover(theme, inner, 660.0)
    }

    /// O "Parar de seguir": o primeiro clique pede o segundo.
    fn stop<'a>(&self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let sure = self.stop_sure;
        let label = if sure { dict.t("follow.head.stopSure") } else { dict.t("follow.unfollow") };
        button(container(low_text(theme, label)).height(Length::Fill).center_y(Length::Fill))
            .height(Length::Fixed(theme.px(30.0)))
            .padding(Padding::from([0.0, theme.px(11.0)]))
            .on_press(Message::Unfollow)
            .style(move |_, status| {
                let touch = Touch::of(status);
                button::Style {
                    background: Some(Background::Color(if sure { tk::with_alpha(tk::DANGER, 0.1) } else { Color::TRANSPARENT })),
                    text_color: if sure || touch.lit() { tk::DANGER } else { tk::MUTED },
                    border: Border { color: if sure { tk::with_alpha(tk::DANGER, 0.6) } else { tk::LINE_2 }, width: 1.0, radius: tk::RADIUS_SM.into() },
                    ..Default::default()
                }
            })
            .into()
    }

    /// O campo de seguir uma build por código ou link.
    pub(super) fn importer<'a>(&'a self, scene: Scene<'a>, title: &str, hint: String) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let can = !self.busy && !self.draft.trim().is_empty();
        let mut field = widgets::field(theme, &dict.t("follow.paste.ph"), &self.draft, Message::Draft).width(Length::Fill);
        if can {
            field = field.on_submit(Message::Import);
        }
        let label = if self.busy { dict.t("follow.import.busy") } else { dict.t("follow.follow") };
        let paste = widgets::small_btn_maybe(theme, dict.t("follow.paste"), (!self.busy).then_some(Message::Paste), false);
        let go = widgets::small_btn_maybe(theme, label, can.then_some(Message::Import), true);
        column![
            look::caption(theme, title, tk::COPPER),
            row![field, paste, go].spacing(theme.px(8.0)).align_y(Alignment::Center),
            say(theme, hint, Fs::Sm, tk::MUTED),
        ]
        .spacing(theme.px(8.0))
        .into()
    }

    /// As builds do PoB2 que passam no filtro.
    fn found<'a>(&self, scene: Scene<'a>) -> Vec<&'a BuildFile> {
        let wanted = gde_core::maps::profiles::fold(self.filter.trim());
        scene.pob.compare.builds().iter().filter(|build| wanted.is_empty() || gde_core::maps::profiles::fold(&build.name).contains(&wanted)).collect()
    }

    /// O título da lista das builds do PoB2, com o filtro à direita quando elas são muitas.
    fn pick_head<'a>(&'a self, scene: Scene<'a>, note: String) -> Element<'a, Message> {
        let Scene { theme, dict, pob, .. } = scene;
        let mut head = row![
            look::caption(theme, &dict.t("follow.pick.title"), tk::COPPER),
            say(theme, note, Fs::Sm, tk::MUTED).width(Length::Fill),
        ]
        .spacing(theme.px(10.0))
        .align_y(Alignment::Center);
        if pob.compare.builds().len() > SHOWN {
            head = head.push(
                widgets::field(theme, &dict.t("follow.pick.filter"), &self.filter, Message::Filter)
                    .size(theme.fs(Fs::Sm))
                    .padding(Padding::from([theme.px(5.0), theme.px(10.0)]))
                    .width(Length::Fixed(theme.px(190.0))),
            );
        }
        head.into()
    }

    /// As que ficaram de fora da lista curta, ou nenhuma com o nome procurado.
    fn pick_rest<'a>(scene: Scene<'a>, found: usize) -> Option<Element<'a, Message>> {
        let Scene { theme, dict, .. } = scene;
        if found == 0 {
            Some(say(theme, dict.t("follow.pick.empty"), Fs::Sm, tk::MUTED).into())
        } else if found > SHOWN {
            Some(say(theme, dict.tp("follow.pick.more", &[("n", &(found - SHOWN).to_string())]), Fs::Sm, tk::MUTED).into())
        } else {
            None
        }
    }

    /// As builds salvas no PoB2, uma por linha, com a seguida marcada.
    fn pick<'a>(&'a self, scene: Scene<'a>, build: Option<&'a FollowBuild>) -> Element<'a, Message> {
        let Scene { theme, dict, pob, .. } = scene;
        let mut list = Column::new().spacing(theme.px(6.0)).push(self.pick_head(scene, dict.t("follow.pick.order")));
        let choice = pob.compare.installs_choice(theme, dict);
        list = list.push(choice.map(|choice| choice.map(|message| Message::Pob(pob::Message::Compare(message)))));
        if pob.compare.builds().is_empty() {
            return list.push(say(theme, dict.t("follow.pick.none"), Fs::Sm, tk::MUTED)).into();
        }
        let following = build.and_then(|build| build.pob.as_ref()).map(|link| std::path::Path::new(&link.xml_path));
        let found = self.found(scene);
        for one in found.iter().take(SHOWN) {
            let on = following == Some(one.path.as_path());
            let mut line = row![
                say(theme, compare::day(one.modified_ms(), dict, dict.lang()), Fs::Sm, tk::MUTED).width(Length::Fixed(theme.px(52.0))),
                container(say(theme, widgets::ellipsis(&one.name, 52), Fs::Md, tk::TEXT).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
            ]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center);
            if !one.folder.is_empty() {
                line = line.push(widgets::chip(theme, widgets::ellipsis(&one.folder, 24)));
            }
            if on {
                line = line.push(widgets::state_pill(theme, dict.t("follow.pick.on"), Fs::Xs, tk::COPPER_2));
            }
            // A que já é seguida só fecha o quadro.
            let message = if on { Message::Choose } else { Message::PickFile(one.path.clone()) };
            list = list.push(look::choice(theme, line, on, message));
        }
        list.push(Self::pick_rest(scene, found.len())).into()
    }

    // ───────────────────────── sem build seguida ─────────────────────────

    /// O convite: as builds do PoB2 primeiro (são as que liberam as três subabas), o código ou o link depois, e ao lado o
    /// que cada subaba faz.
    pub(super) fn entry<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, catalog, .. } = scene;
        let invite = column![
            text(dict.t("follow.empty.title")).font(tk::title_font()).size(theme.fs(Fs::Xl)).line_height(1.2).color(tk::TITLE),
            container(say(theme, dict.t("follow.empty.text"), Fs::Md, tk::TEXT_2)).max_width(theme.px(680.0)),
        ]
        .spacing(theme.px(6.0));
        let mut main = Column::new().spacing(theme.px(20.0)).push(self.banner(theme, dict)).push(invite).push(self.entry_builds(scene));
        main = main.push(self.importer(scene, &dict.t("follow.import.or"), format!("{} {}", dict.t("follow.import.sites"), dict.t("follow.import.calc"))));
        main = main.push(saved(scene));
        if catalog {
            let library = row![
                say(theme, dict.t("follow.empty.or"), Fs::Md, tk::TEXT_2).width(Length::Fill),
                widgets::small_action_btn(theme, Icon::Library, dict.t("follow.empty.library"), Message::Library),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center);
            main = main.push(widgets::hairline(tk::LINE)).push(library);
        }
        let main = parts::panel_box(theme, main);
        let wide = design_width(theme) >= 1000.0;
        let body: Element<'a, Message> = if wide {
            row![container(main).width(Length::Fill), container(subtabs_help(scene)).width(Length::Fixed(theme.px(380.0)))].spacing(theme.px(16.0)).into()
        } else {
            column![main, subtabs_help(scene)].spacing(theme.px(16.0)).into()
        };
        scrollable(container(body).width(Length::Fill).padding(Padding { top: 0.0, right: theme.px(look::SIDE), bottom: theme.px(20.0), left: theme.px(look::SIDE) }))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill)
            .into()
    }

    /// As builds do PoB2 no convite, em duas colunas; sem o PoB2, o que fica de fora e onde achá-lo.
    fn entry_builds<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pob, .. } = scene;
        let compare = &pob.compare;
        if !compare.installed() || compare.builds().is_empty() {
            let (title, body) = if compare.installed() { ("follow.empty.noBuilds", "follow.empty.noBuilds.d") } else { ("follow.empty.noPob", "follow.empty.noPob.d") };
            let words = column![say(theme, dict.t(title), Fs::Md, tk::TITLE), say(theme, dict.t(body), Fs::Sm, tk::MUTED)]
                .spacing(theme.px(2.0))
                .width(Length::Fill);
            let mut line = row![words, low_btn(theme, low_text(theme, dict.t("follow.empty.where")), Some(Message::Pob(pob::Message::Settings)))]
                .spacing(theme.px(12.0))
                .align_y(Alignment::Center);
            if !compare.installed() {
                let get = Message::Pob(pob::Message::Compare(compare::Message::Download));
                line = line.push(low_btn(theme, low_text(theme, format!("{} ↗", dict.t("follow.empty.download"))), Some(get)));
            }
            return column![look::caption(theme, &dict.t("follow.pick.title"), tk::COPPER), look::inset(theme, line)].spacing(theme.px(8.0)).into();
        }
        let found = self.found(scene);
        let mut grid = Column::new().spacing(theme.px(8.0)).push(self.pick_head(scene, dict.t("follow.pick.opens")));
        for pair in found.iter().take(SHOWN).collect::<Vec<_>>().chunks(2) {
            let mut line = Row::new().spacing(theme.px(8.0));
            for one in pair {
                line = line.push(container(self.build_card(scene, one)).width(Length::FillPortion(1)));
            }
            for _ in pair.len()..2 {
                line = line.push(Space::new().width(Length::FillPortion(1)));
            }
            grid = grid.push(line);
        }
        grid.push(Self::pick_rest(scene, found.len())).into()
    }

    fn build_card<'a>(&self, scene: Scene<'a>, one: &'a BuildFile) -> Element<'a, Message> {
        let Scene { theme, dict, pob, .. } = scene;
        let used = pob.compare.build_path() == Some(one.path.as_path());
        let saved_at = dict.tp("follow.pick.saved", &[("when", &compare::day(one.modified_ms(), dict, dict.lang()))]);
        let detail = if used { format!("{saved_at} · {}", dict.t("follow.pick.used")) } else { saved_at };
        let words = column![
            container(say(theme, widgets::ellipsis(&one.name, 40), Fs::Md, tk::TEXT).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
            say(theme, detail, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        ]
        .width(Length::Fill);
        let line = row![words, say(theme, dict.t("follow.follow"), Fs::Sm, tk::COPPER_2)].spacing(theme.px(10.0)).align_y(Alignment::Center);
        look::choice(theme, line, false, Message::PickFile(one.path.clone()))
    }

    // ───────────────────────── as contas pedem uma build do PoB2 ─────────────────────────

    /// O lugar das contas quando a build seguida não serve para o PoB2: por quê, e as builds do PoB2 para escolher uma.
    pub(super) fn calc_panel<'a>(&'a self, scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
        let Scene { theme, dict, pob, desk, .. } = scene;
        let (why, tip) = if desk.pob_file(build).is_some() {
            ("follow.calc.gone", "follow.calc.tip.gone")
        } else if can_refresh(build) {
            ("follow.calc.maxroll", "follow.calc.tip")
        } else {
            ("follow.calc.pasted", "follow.calc.tip.code")
        };
        let body = column![
            look::heading(theme, dict.t("follow.calc.title"), Fs::Xl),
            say(theme, dict.t(why), Fs::Md, tk::TEXT_2),
            look::caption(theme, &dict.t("follow.calc.pick"), tk::COPPER),
            pob.compare.choices(theme, dict).map(|message| Message::Pob(pob::Message::Compare(message))),
            widgets::hairline(tk::LINE),
            row![
                widgets::glyph(theme, Icon::Info, theme.px(18.0), tk::COPPER),
                column![say(theme, dict.t(tip), Fs::Md, tk::TEXT_2), widgets::accent_link(theme, dict.t("follow.change"), Message::Choose)]
                    .spacing(theme.px(6.0))
                    .width(Length::Fill),
            ]
            .spacing(theme.px(12.0)),
        ]
        .spacing(theme.px(14.0));
        let panel = container(look::block(theme, body, false)).max_width(theme.px(780.0));
        let page = scrollable(container(panel).width(Length::Fill).center_x(Length::Fill).padding(Padding::from([theme.px(14.0), theme.px(look::SIDE)])))
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fill);
        let foot = pob.compare.foot(theme, dict, scene.closes_in).map(|message| Message::Pob(pob::Message::Compare(message)));
        column![page, container(foot).padding(Padding::from([theme.px(GAP), theme.px(look::SIDE)]))].into()
    }
}

/// O rótulo miúdo em cima do nome.
fn eyebrow<'a>(theme: Theme, label: &str, color: Color) -> text::Text<'a> {
    text(tk::spaced(&label.to_uppercase()))
        .font(tk::title_font())
        .size(theme.fs(Fs::Xs))
        .line_height(1.15)
        .color(color)
        .wrapping(text::Wrapping::None)
}

/// A arte da ascendência, ou o emblema da aba. Inteira dentro da moldura (`Contain`): com `Cover` ela vaza da caixa por
/// cima do texto (o iced não recorta a imagem), o mesmo cuidado do `guides::picture`.
fn art<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, art, .. } = scene;
    let face: Element<'a, Message> = match art {
        Some(art) => image(art.full.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
        None => widgets::emblem(theme, Icon::Route, theme.px(26.0), tk::COPPER_DIM),
    };
    container(face)
        .width(Length::Fixed(theme.px(ART.0)))
        .height(Length::Fixed(theme.px(ART.1)))
        .clip(true)
        .align_x(iced::alignment::Horizontal::Center)
        .align_y(iced::alignment::Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        })
        .into()
}

/// De onde a build veio, numa linha curta: a do PoB2 com a hora em que foi salva, o planner e o código com a data em que
/// entraram.
pub(super) fn origin(scene: Scene<'_>, build: &FollowBuild) -> String {
    let Scene { dict, config, pob, .. } = scene;
    if build.pob.is_some() {
        return match pob.compare.chosen_saved().filter(|_| pob.compare.own_build()) {
            Some(saved) => dict.tp("follow.origin.pob", &[("when", &compare::when(saved, dict))]),
            None => dict.t("follow.origin.pobBare"),
        };
    }
    let from = if build.source.kind == SourceKind::Maxroll && can_refresh(build) { dict.t("follow.origin.planner") } else { dict.t(source_key(build)) };
    let date = gde_platform::local_time::local(build.imported_at as i64).short(config.ui.lang);
    format!("{from} · {date}")
}

/// O lado direito da faixa nas Etapas: o nível, a etapa e a próxima, e a barra do caminho até ela. Com uma etapa só, o
/// nível da build no PoB2 no lugar do caminho.
fn journey<'a>(scene: Scene<'a>, build: &'a FollowBuild, free: f32) -> Element<'a, Message> {
    let Scene { theme, dict, desk, level, pob, .. } = scene;
    let mut line = Row::new().spacing(theme.px(26.0)).align_y(Alignment::Center);
    if let Some(level) = level {
        line = line.push(fact(theme, dict.t("follow.head.level"), level.to_string(), tk::COPPER_2));
    }
    if build.stages.len() < 2 {
        let saved = pob.compare.summary().filter(|_| pob.compare.own_build()).map(|summary| summary.level).filter(|level| *level > 0);
        return line.push(saved.map(|level| fact(theme, dict.t("follow.head.buildLevel"), level.to_string(), tk::TITLE))).into();
    }
    let head = page::head(build, level, desk.acts());
    if let Some(index) = head.current_index {
        line = line.push(fact(theme, dict.t("follow.head.current"), widgets::ellipsis(&parts::stage_title(dict, build, index), 18), tk::COPPER_2));
    }
    if let Some(next) = head.next_level {
        line = line.push(fact(theme, dict.t("follow.next"), dict.tp("follow.head.at", &[("n", &next.to_string())]), tk::COPPER_2));
    }
    // A barra só quando sobra lugar para ela depois dos três números.
    let way = page::progress(build, level, desk.acts()).filter(|_| free >= 620.0);
    let Some(way) = way else { return line.into() };
    let names = format!(
        "{} → {}",
        widgets::ellipsis(&parts::stage_title(dict, build, way.from), 16),
        widgets::ellipsis(&parts::stage_title(dict, build, way.to), 16)
    );
    let left = if way.left == 1 { dict.t("follow.head.left.one") } else { dict.tp("follow.head.left", &[("n", &way.left.to_string())]) };
    let bar = column![
        row![
            container(say(theme, names, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
            say(theme, left, Fs::Sm, tk::MUTED).wrapping(text::Wrapping::None),
        ]
        .spacing(theme.px(10.0)),
        look::bar(theme, way.done),
    ]
    .spacing(theme.px(6.0));
    line.push(container(container(bar).max_width(theme.px(300.0))).width(Length::Fill).align_x(iced::alignment::Horizontal::Right)).into()
}

/// As builds guardadas além da seguida, com o "Seguir" e o "Apagar". `None` sem nenhuma.
fn saved<'a>(scene: Scene<'a>) -> Option<Element<'a, Message>> {
    let Scene { theme, dict, config, desk, .. } = scene;
    let others: Vec<&FollowBuild> = desk.saved.iter().filter(|build| build.id != config.follow.active_id).collect();
    if others.is_empty() {
        return None;
    }
    let mut list = Column::new().spacing(theme.px(6.0)).push(look::caption(theme, &dict.t("follow.saved"), tk::COPPER));
    for build in others {
        let date = gde_platform::local_time::local(build.imported_at as i64).short(config.ui.lang);
        let name = if build.name.trim().is_empty() { dict.t("follow.head.noName") } else { build.name.trim().to_owned() };
        let line = row![
            column![
                container(say(theme, widgets::ellipsis(&name, 48), Fs::Md, tk::TEXT).wrapping(text::Wrapping::None)).width(Length::Fill).clip(true),
                say(theme, format!("{} · {date}", dict.t(source_key(build))), Fs::Sm, tk::MUTED),
            ]
            .width(Length::Fill),
            low_btn(theme, low_text(theme, dict.t("follow.follow")), Some(Message::Follow(build.id.clone()))),
            widgets::link(theme, dict.t("follow.remove"), Message::Remove(build.id.clone())),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        list = list.push(container(line).padding(Padding::from([theme.px(4.0), theme.px(10.0)])).width(Length::Fill).style(|_| container::Style {
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
            ..Default::default()
        }));
    }
    let kept = dict.tp("follow.kept", &[("n", &gde_core::follow::store::BUILDS_KEPT.to_string())]);
    Some(list.push(say(theme, kept, Fs::Sm, tk::MUTED)).into())
}

/// O que cada subaba faz com a build seguida, ao lado do convite.
fn subtabs_help<'a>(scene: Scene<'a>) -> Element<'a, Message> {
    let Scene { theme, dict, config, .. } = scene;
    let step = |number: &str, title: String, body: String| -> Element<'a, Message> {
        let words = column![say(theme, title, Fs::Md, tk::TEXT), say(theme, body, Fs::Sm, tk::MUTED)].spacing(theme.px(2.0)).width(Length::Fill);
        row![look::ring(theme, number.to_owned(), tk::COPPER_2), words].spacing(theme.px(12.0)).into()
    };
    // O atalho desligado tira a frase dele, não a explicação.
    let with_key = |body: &str, keyed: &str, key: &str| {
        let key = key.trim();
        if key.is_empty() { dict.t(body) } else { format!("{} {}", dict.t(body), dict.tp(keyed, &[("key", key)])) }
    };
    let body = column![
        look::caption(theme, &dict.t("follow.help.title"), tk::COPPER_2),
        step("1", dict.t("follow.stages.title"), with_key("follow.help.stages", "follow.help.stages.key", &config.hotkeys.follow_build)),
        step("2", dict.t("pob.tab.compare"), with_key("follow.help.compare", "follow.help.compare.key", &config.hotkeys.pob_compare)),
        step("3", dict.t("pob.tab.upgrade"), dict.t("follow.help.upgrade")),
        widgets::hairline(tk::LINE),
        say(theme, dict.t("follow.help.file"), Fs::Sm, tk::MUTED),
    ]
    .spacing(theme.px(14.0));
    container(body)
        .width(Length::Fill)
        .padding(theme.px(18.0))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG_2)),
            border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
            ..Default::default()
        })
        .into()
}
