//! A aba "Minha build" — porte da página `follow-page` do `upstream` (MIT), com o design system do Guia.
//!
//! Com uma build seguida: o cabeçalho (a arte da ascendência, a classe, o nome, o seu nível, a etapa atual, a próxima e de
//! onde a build veio, com Atualizar, Trocar de build e Parar de seguir, e o card do jogo numa linha), os blocos das etapas
//! (todos da mesma altura: o nível de início, que o jogador pode trocar, o resumo em contadores, o Pular e o "você"), e a
//! etapa escolhida, com o nome uma vez só, em duas colunas: as gemas (cada grupo abre e fecha; "Abrir todos") e as notas
//! dela; o equipamento (a figura de cada item; clique para ver o que ele tem) e os pontos de passiva. No fim, o "Como
//! seguir uma build" numa faixa. O desenho é o do canvas "Minha build — layout arrumado" (10/12/2026). Sem build: o
//! convite, o campo grande, as builds do PoB2 e as guardadas, e o caminho para a aba Builds (só com ela no cabeçalho:
//! [`Scene::catalog`]).
//!
//! **Diferenças do `upstream`, de propósito:** a árvore desenhada fica para depois (pedido do mantenedor, 10/12/2026); no
//! lugar dela, os pontos de passiva da etapa. As builds do Mobalytics e o personagem do poe.ninja ficam de fora
//! (`docs/PLANO_FUNCOES_UPSTREAM.md`). A lista das builds do PoB2 e as guardadas ficam no "Trocar de build".
//!
//! A tela não grava, não lê disco nem chama a rede: devolve [`Action`] e a raiz faz (e entrega o resultado em
//! [`State::done`]).

mod parts;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{button, column, container, image, row, scrollable, text, Column, Row};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::follow::import::{classify_input, Input};
use gde_core::follow::maxroll::GemNames;
use gde_core::follow::{page, FollowBuild, SourceKind};
use gde_core::Dictionary;
use gde_platform::pob_paths::BuildFile;

use crate::follow_desk::FollowDesk;
use crate::motion::Pace;
use crate::screens::guides::art::Picture;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// Quantas builds da pasta do PoB2 a lista mostra de uma vez (o filtro acha as outras).
const PICK_SHOWN: usize = 8;
/// Onde o conteúdo começa: à direita da ponta do estandarte (o mesmo das outras abas).
const LEFT: f32 = 100.0;
/// A largura da coluna do lado ("Como seguir uma build", só sem build seguida).
const SIDE: f32 = 300.0;
/// O espaço entre um "Atualizar" e o próximo: o site guarda o planner, não precisa pedir de novo a cada clique.
const REFRESH_GAP: Duration = Duration::from_secs(10);

/// O que a tela recebe da raiz para se desenhar.
#[derive(Clone, Copy)]
pub struct Scene<'s> {
    pub theme: Theme,
    pub dict: Dictionary,
    pub pace: Pace,
    pub config: &'s AppConfig,
    pub desk: &'s FollowDesk,
    /// As builds salvas no PoB2 (a lista da aba PoB2).
    pub pob_builds: &'s [BuildFile],
    /// O nível do personagem, pelo `Client.txt`.
    pub level: Option<u32>,
    /// A arte da ascendência da build seguida (a imagem de uma build do catálogo da mesma ascendência).
    pub art: Option<&'s Picture>,
    /// Os dados do jogo: as figuras dos itens do equipamento.
    pub data: &'s GameData,
    /// A aba Builds está no cabeçalho? Oculta (desde 18/12/2026), o convite não tem o "Escolher na aba Builds" e o "Como
    /// seguir" não a cita: tudo volta sozinho quando ela voltar.
    pub catalog: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// O campo do código, XML ou link.
    Draft(String),
    /// "Seguir" (ou Enter no campo).
    Import,
    /// "Colar": importa o que está na área de transferência.
    Paste,
    Pasted(Option<String>),
    /// A resposta do site de código: de onde veio e o texto (ou o erro).
    Fetched(SourceKind, String, Result<String, gde_net::NetError>),
    /// A resposta do Maxroll: o link guardado na build, se é um "Atualizar" e o JSON do planner com os nomes das gemas
    /// do PoB2 (ou a chave do erro).
    Planner(String, bool, Result<(String, GemNames), String>),
    /// Abre e fecha o "Trocar de build".
    Choose,
    Filter(String),
    /// Uma build da pasta do PoB2.
    PickFile(PathBuf),
    Follow(String),
    /// "Parar de seguir": o primeiro clique pede o segundo.
    Unfollow,
    Remove(String),
    /// Escolhe a etapa que as colunas mostram (o id dela).
    Pick(String),
    LevelDraft(String, String),
    /// Enter no nível de uma etapa: grava (vazio volta ao nível da build).
    LevelSave(String),
    Skip(String, bool),
    /// Um item do equipamento: mostra o que ele tem (de novo, esconde).
    Slot(String),
    /// Abre ou fecha um grupo de gemas (a etapa e a posição do grupo).
    Group(String, usize),
    /// "Abrir todos" / "Fechar todos" os grupos da etapa (a etapa e quantos grupos ela tem).
    Groups(String, usize),
    /// "Mostrar o card" / "Esconder o card": o mesmo que o atalho, sem precisar do jogo em foco.
    ShowCard,
    /// O link "Ajustes" (o Alt+B e o aviso).
    Settings,
    /// Abre a página de onde a build veio.
    Source(String),
    /// "Escolher na aba Builds".
    Library,
    /// Busca de novo a build do Maxroll.
    Refresh,
    /// Fecha a faixa do resultado.
    Dismiss,
}

/// O que a tela não resolve sozinha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    None,
    /// Importe este texto (código, XML ou link) e siga a build.
    Import(String),
    /// Leia a área de transferência e devolva em [`Message::Pasted`].
    Paste,
    /// O texto que um site de código devolveu: importe e siga.
    Fetched(SourceKind, String, Result<String, gde_net::NetError>),
    /// O planner que o Maxroll devolveu: importe (ou atualize, com `true`) e siga.
    Planner(String, bool, Result<(String, GemNames), String>),
    /// Importe este arquivo do PoB2 e siga.
    ImportFile(PathBuf),
    /// Siga esta build (vazio: nenhuma).
    Follow(String),
    Remove(String),
    /// O nível de início de uma etapa da build seguida (`None`: o da build).
    Level(String, Option<u32>),
    Skip(String, bool),
    /// Abra ou feche o card por cima do jogo (o mesmo que o atalho).
    ShowCard,
    Settings,
    Open(String),
    /// Vá para a aba Builds.
    Library,
    /// Busque de novo a build seguida no Maxroll.
    Refresh,
}

/// A cor da faixa do resultado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tone {
    Wait,
    Ok,
    Bad,
}

#[derive(Debug, Default)]
pub struct State {
    draft: String,
    /// Esperando o site (a importação ou o "Atualizar").
    busy: bool,
    /// A faixa do resultado: a chave do texto e o tom.
    status: Option<(String, Tone)>,
    /// O "Trocar de build" aberto.
    choosing: bool,
    filter: String,
    /// A etapa escolhida (o id). `None`: a do nível do personagem.
    picked: Option<String>,
    /// O nível que está sendo digitado em cada etapa.
    levels: HashMap<String, String>,
    /// O item do equipamento aberto.
    slot: Option<String>,
    /// O "Parar de seguir" já foi clicado uma vez.
    stop_sure: bool,
    /// Quando foi o último "Atualizar".
    refreshed: Option<Instant>,
    /// Os grupos de gemas abertos: a etapa e a posição do grupo. Fechados por padrão; vale só enquanto o app está
    /// aberto (não vai para a config).
    groups: HashSet<(String, usize)>,
}

impl State {
    pub fn update(&mut self, message: Message) -> Action {
        // O "clique de novo para parar" só vale para o clique seguinte.
        if !matches!(message, Message::Unfollow) {
            self.stop_sure = false;
        }
        match message {
            Message::Draft(text) => self.draft = text,
            Message::Import => {
                let text = self.draft.trim().to_owned();
                if !text.is_empty() && !self.busy {
                    self.status = None;
                    return Action::Import(text);
                }
            }
            Message::Paste => return Action::Paste,
            Message::Pasted(text) => match text.map(|text| text.trim().to_owned()).filter(|text| !text.is_empty()) {
                Some(text) if !self.busy => {
                    self.status = None;
                    return Action::Import(text);
                }
                Some(_) => {}
                None => self.status = Some(("follow.err.clipboard".into(), Tone::Bad)),
            },
            Message::Fetched(kind, url, result) => {
                self.busy = false;
                return Action::Fetched(kind, url, result);
            }
            Message::Planner(url, refresh, result) => {
                self.busy = false;
                return Action::Planner(url, refresh, result);
            }
            Message::Choose => self.choosing = !self.choosing,
            Message::Filter(text) => self.filter = text,
            Message::PickFile(path) => {
                self.status = None;
                return Action::ImportFile(path);
            }
            Message::Follow(id) => return Action::Follow(id),
            Message::Unfollow => {
                if self.stop_sure {
                    self.stop_sure = false;
                    return Action::Follow(String::new());
                }
                self.stop_sure = true;
            }
            Message::Remove(id) => return Action::Remove(id),
            Message::Pick(id) => {
                self.picked = Some(id);
                self.slot = None;
            }
            Message::LevelDraft(id, text) => {
                let digits: String = text.chars().filter(char::is_ascii_digit).take(3).collect();
                self.levels.insert(id, digits);
            }
            Message::LevelSave(id) => {
                let Some(text) = self.levels.remove(&id) else { return Action::None };
                let level = text.parse::<u32>().ok().filter(|level| (1..=gde_core::follow::MAX_LEVEL).contains(level));
                return Action::Level(id, level);
            }
            Message::Skip(id, skipped) => return Action::Skip(id, skipped),
            Message::Slot(slot) => self.slot = if self.slot.as_ref() == Some(&slot) { None } else { Some(slot) },
            Message::Group(stage, index) => {
                let key = (stage, index);
                if !self.groups.remove(&key) {
                    self.groups.insert(key);
                }
            }
            Message::Groups(stage, total) => {
                let all_open = (0..total).all(|index| self.groups.contains(&(stage.clone(), index)));
                if all_open {
                    self.groups.retain(|(id, _)| *id != stage);
                } else {
                    self.groups.extend((0..total).map(|index| (stage.clone(), index)));
                }
            }
            Message::ShowCard => return Action::ShowCard,
            Message::Settings => return Action::Settings,
            Message::Source(url) => return Action::Open(url),
            Message::Library => return Action::Library,
            Message::Refresh => {
                if self.busy {
                    return Action::None;
                }
                if self.refreshed.is_some_and(|at| at.elapsed() < REFRESH_GAP) {
                    self.status = Some(("follow.err.wait".into(), Tone::Bad));
                    return Action::None;
                }
                self.refreshed = Some(Instant::now());
                return Action::Refresh;
            }
            Message::Dismiss => self.status = None,
        }
        Action::None
    }

    /// Esperando o site.
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// A raiz foi buscar a build no site (`refresh`: o "Atualizar").
    pub fn waiting(&mut self, refresh: bool) {
        self.busy = true;
        self.status = Some((if refresh { "follow.refresh.wait" } else { "follow.fetching" }.into(), Tone::Wait));
    }

    /// Como a importação (ou o "Atualizar") terminou: a chave do texto e se deu certo. Uma build nova esvazia o campo,
    /// fecha o "Trocar" e volta à etapa do nível.
    pub fn done(&mut self, key: &str, ok: bool) {
        self.busy = false;
        self.status = Some((key.to_owned(), if ok { Tone::Ok } else { Tone::Bad }));
        if ok {
            self.draft.clear();
            self.choosing = false;
            self.picked = None;
            self.slot = None;
            self.levels.clear();
            self.groups.clear();
        }
    }

    /// A etapa que as colunas mostram: a escolhida, ou a do nível.
    fn shown(&self, scene: Scene<'_>, build: &FollowBuild) -> Option<usize> {
        let picked = self.picked.as_ref().and_then(|id| build.stages.iter().position(|stage| &stage.id == id));
        picked.or_else(|| page::opening_stage(build, scene.level, scene.desk.acts()))
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, config, desk, catalog, .. } = scene;
        let mut body = Column::new().spacing(theme.px(20.0));
        if let Some(banner) = self.banner(theme, dict) {
            body = body.push(banner);
        }
        match desk.active(config) {
            Some(build) => {
                // Com a build seguida, a página usa a largura toda: o card do jogo fica no cabeçalho e o "Como seguir"
                // numa faixa no fim (o canvas "Minha build — layout arrumado", 10/12/2026).
                body = body.push(self.header(scene, build));
                if self.choosing {
                    body = body.push(self.change(scene));
                }
                body = body.push(self.main(scene, build)).push(parts::howto_strip(theme, dict, config, catalog));
            }
            None => {
                let side = parts::howto(theme, dict, config, catalog);
                body = body.push(layout(theme, self.hero(scene), side));
            }
        }
        let title = text(dict.t("nav.myBuild")).font(tk::title_font()).size(theme.fs(Fs::Xl)).color(tk::TITLE);
        let head = container(row![title].align_y(Alignment::Center))
            .padding(Padding { top: theme.px(18.0), bottom: theme.px(14.0), left: theme.px(LEFT), right: theme.px(34.0) });
        column![head, widgets::hairline(tk::with_alpha(tk::LINE, 0.7)), page(theme, body)].into()
    }

    // ───────────────────────── a faixa do resultado ─────────────────────────

    fn banner<'a>(&'a self, theme: Theme, dict: Dictionary) -> Option<Element<'a, Message>> {
        let (key, tone) = self.status.as_ref()?;
        let (icon, color) = match tone {
            Tone::Wait => (Icon::Timer, tk::TEXT_2),
            Tone::Ok => (Icon::Check, tk::OK),
            Tone::Bad => (Icon::Info, tk::DANGER),
        };
        let mut line = row![widgets::glyph(theme, icon, theme.px(16.0), color), say(theme, dict.t(key), Fs::Md, color).width(Length::Fill)]
            .spacing(theme.px(10.0))
            .align_y(Alignment::Center);
        if *tone != Tone::Wait {
            line = line.push(widgets::ghost_btn(
                theme,
                Icon::Hide,
                theme.px(13.0),
                iced::Size::new(theme.px(28.0), theme.px(28.0)),
                tk::MUTED,
                Some(Message::Dismiss),
            ));
        }
        let edge = tk::with_alpha(color, 0.45);
        Some(
            container(line)
                .width(Length::Fill)
                .padding(Padding::from([theme.px(8.0), theme.px(14.0)]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(tk::with_alpha(color, 0.07))),
                    border: Border { color: edge, width: 1.0, radius: tk::RADIUS_SM.into() },
                    ..Default::default()
                })
                .into(),
        )
    }

    // ───────────────────────── o cabeçalho da build ─────────────────────────

    fn header<'a>(&'a self, scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
        let Scene { theme, dict, config, desk, level, art, .. } = scene;
        let (side, tall) = (theme.px(176.0), theme.px(116.0));
        // A arte inteira dentro da moldura (`Contain`): com `Cover` ela vaza da caixa por cima do texto (o iced não
        // recorta a imagem), o mesmo cuidado do `guides::picture`.
        let face: Element<'a, Message> = match art {
            Some(art) => image(art.full.clone()).width(Length::Fill).height(Length::Fill).content_fit(iced::ContentFit::Contain).into(),
            None => widgets::emblem(theme, Icon::Route, theme.px(40.0), tk::COPPER_DIM),
        };
        let picture: Element<'a, Message> = container(face)
            .width(Length::Fixed(side))
            .height(Length::Fixed(tall))
            .clip(true)
            .align_x(iced::alignment::Horizontal::Center)
            .align_y(iced::alignment::Vertical::Center)
            .style(|_| container::Style {
                background: Some(Background::Color(tk::BG_2)),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
                ..Default::default()
            })
            .into();
        let class = [build.class_name.as_str(), build.ascendancy.as_str()]
            .iter()
            .filter(|part| !part.is_empty())
            .copied()
            .collect::<Vec<_>>()
            .join(" · ");
        let mut info = Column::new().spacing(theme.px(6.0)).width(Length::Fill);
        if !class.is_empty() {
            info = info.push(
                text(tk::spaced(&class.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::COPPER_2),
            );
        }
        let name = if build.name.trim().is_empty() { dict.t("follow.head.noName") } else { build.name.clone() };
        info = info.push(text(name).font(tk::title_font()).size(theme.fs(Fs::Xl)).line_height(1.2).color(tk::TITLE));
        // O seu nível e as etapas numa linha; de onde a build veio, na outra.
        let head = page::head(build, level, desk.acts());
        let fact = |label: String, value: String| -> Element<'a, Message> {
            row![say(theme, label, Fs::Md, tk::MUTED), say(theme, value, Fs::Md, tk::COPPER_2)].spacing(theme.px(5.0)).into()
        };
        let mut facts = Row::new().spacing(theme.px(18.0));
        if let Some(level) = level {
            facts = facts.push(fact(dict.t("follow.head.level"), level.to_string()));
        }
        if !head.current.is_empty() {
            facts = facts.push(fact(dict.t("follow.head.current"), widgets::ellipsis(&head.current, 28)));
        }
        if let Some(next) = head.next_level {
            facts = facts.push(fact(dict.t("follow.head.next"), next.to_string()));
        }
        if level.is_some() || !head.current.is_empty() || head.next_level.is_some() {
            info = info.push(facts.wrap().vertical_spacing(theme.px(2.0)));
        }
        let date = gde_platform::local_time::local(build.imported_at as i64).short(config.ui.lang);
        let from = dict.tp("follow.head.imported", &[("src", &dict.t(source_key(build))), ("date", &date)]);
        let mut origin = Row::new().spacing(theme.px(18.0)).align_y(Alignment::Center).push(say(theme, from, Fs::Md, tk::MUTED));
        if build.source.url.starts_with("https://") {
            origin = origin.push(widgets::accent_link(theme, dict.t("follow.openSource"), Message::Source(build.source.url.clone())));
        }
        info = info.push(origin.wrap().vertical_spacing(theme.px(2.0)));

        let mut buttons = Row::new().spacing(theme.px(8.0)).align_y(Alignment::Center);
        if can_refresh(build) {
            buttons = buttons.push(widgets::small_btn_maybe(
                theme,
                dict.t("follow.head.refresh"),
                (!self.busy).then_some(Message::Refresh),
                false,
            ));
        }
        buttons = buttons.push(widgets::small_btn(theme, dict.t("follow.change"), Message::Choose, true));
        let stop = if self.stop_sure { dict.t("follow.head.stopSure") } else { dict.t("follow.unfollow") };
        let sure = self.stop_sure;
        buttons = buttons.push(
            button(text(stop).font(tk::body_font()).size(theme.fs(Fs::Md)))
                .padding(Padding::from([theme.px(6.0), theme.px(16.0)]))
                .on_press(Message::Unfollow)
                .style(move |_, status| {
                    let touch = Touch::of(status);
                    let ink = if sure || touch.lit() { tk::DANGER } else { tk::TEXT_2 };
                    button::Style {
                        background: Some(Background::Color(if sure { tk::with_alpha(tk::DANGER, 0.1) } else { Color::TRANSPARENT })),
                        text_color: ink,
                        border: Border {
                            color: if sure { tk::with_alpha(tk::DANGER, 0.6) } else { tk::LINE_2 },
                            width: 1.0,
                            radius: tk::RADIUS_SM.into(),
                        },
                        ..Default::default()
                    }
                }),
        );
        let acts = column![buttons, parts::card_inline(scene)].spacing(theme.px(12.0)).align_x(Alignment::End);
        let top: Element<'a, Message> = if theme.room() < 0.8 {
            column![row![picture, info].spacing(theme.px(18.0)).align_y(Alignment::Center), acts].spacing(theme.px(14.0)).into()
        } else {
            row![picture, info, acts].spacing(theme.px(20.0)).align_y(Alignment::Center).into()
        };
        container(top)
            .width(Length::Fill)
            .padding(theme.px(18.0))
            .style(|_| container::Style {
                background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
                ..Default::default()
            })
            .into()
    }

    // ───────────────────────── o meio: etapas e a escolhida ─────────────────────────

    fn main<'a>(&'a self, scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
        let Scene { theme, dict, desk, .. } = scene;
        let mut main = Column::new().spacing(theme.px(24.0));
        let shown = self.shown(scene, build);
        if build.stages.len() > 1 {
            main = main.push(parts::stages(scene, build, shown, &self.levels));
        }
        let detail = shown.and_then(|index| page::detail(build, index, &|name| desk.look(name)).map(|d| (index, d)));
        match detail {
            Some((_, detail)) if detail.is_empty() => main = main.push(say(theme, dict.t("follow.stageEmpty"), Fs::Md, tk::MUTED)),
            Some((index, detail)) => {
                let stage = &build.stages[index];
                let title = if stage.title.is_empty() { dict.tp("follow.stageN", &[("n", &(index + 1).to_string())]) } else { stage.title.clone() };
                let has_left = !detail.groups.is_empty() || !detail.notes.trim().is_empty();
                let has_right = !detail.items.is_empty() || detail.points.is_some();
                let beside = parts::side_by_side(theme) && has_left && has_right;
                let mut left = Column::new().spacing(theme.px(16.0));
                if !detail.groups.is_empty() {
                    left = left.push(parts::gems(theme, dict, &stage.id, &detail, &self.groups, parts::gems_width(theme, beside)));
                }
                if !detail.notes.trim().is_empty() {
                    left = left.push(parts::notes(theme, dict.t("follow.notes.stage"), detail.notes.clone()));
                }
                let mut right = Column::new().spacing(theme.px(16.0));
                if !detail.items.is_empty() {
                    right = right.push(parts::doll(scene, &detail, self.slot.as_deref()));
                }
                if let Some(points) = detail.points {
                    right = right.push(parts::points(theme, dict, points));
                }
                // Lado a lado: as gemas no que sobra, o equipamento com largura fixa. Uma embaixo da outra na janela
                // estreita, com o boneco sem esticar (as figuras ficariam pequenas numa casa larga demais).
                let cols: Element<'a, Message> = if beside {
                    row![left.width(Length::Fill), right.width(Length::Fixed(parts::kit_width(theme)))].spacing(theme.px(16.0)).into()
                } else {
                    column![left, right.max_width(parts::kit_width(theme) * 1.3)].spacing(theme.px(16.0)).into()
                };
                main = main.push(column![parts::picked_head(theme, dict, &title, &detail), cols].spacing(theme.px(14.0)));
            }
            None => main = main.push(say(theme, dict.t("follow.noStages"), Fs::Md, tk::MUTED)),
        }
        if !build.notes.trim().is_empty() {
            main = main.push(parts::notes(theme, dict.t("follow.notes.build"), build.notes.clone()));
        }
        main.into()
    }

    // ───────────────────────── importar ─────────────────────────

    /// O campo de seguir uma build, com os sites aceitos.
    fn importer<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let can = !self.busy && !self.draft.trim().is_empty();
        let mut field = widgets::field(theme, &dict.t("follow.paste.ph"), &self.draft, Message::Draft).width(Length::Fill);
        if can {
            field = field.on_submit(Message::Import);
        }
        let label = if self.busy { dict.t("follow.import.busy") } else { dict.t("follow.follow") };
        let go = widgets::small_btn_maybe(theme, label, can.then_some(Message::Import), true);
        let paste = widgets::small_btn_maybe(theme, dict.t("follow.paste"), (!self.busy).then_some(Message::Paste), false);
        let mut column = Column::new().spacing(theme.px(8.0)).push(say(theme, dict.t("follow.import.label"), Fs::Md, tk::TEXT_2));
        column = column.push(row![field, go, paste].spacing(theme.px(8.0)).align_y(Alignment::Center));
        let mut sites = Row::new()
            .spacing(theme.px(6.0))
            .align_y(Alignment::Center)
            .push(say(theme, dict.t("follow.import.sites"), Fs::Sm, tk::MUTED));
        for site in ["Path of Building", "pobb.in", "poe.ninja", "poe2db", "pastebin", "rentry", "Maxroll"] {
            sites = sites.push(widgets::chip(theme, site.to_owned()));
        }
        column = column.push(sites.wrap().vertical_spacing(theme.px(6.0)));
        column.push(say(theme, dict.t("follow.paste.hint"), Fs::Sm, tk::MUTED)).into()
    }

    /// O "Trocar de build": o campo, as builds do PoB2 e as guardadas.
    fn change<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, .. } = scene;
        let mut column = Column::new().spacing(theme.px(16.0)).push(self.importer(scene)).push(widgets::hairline(tk::LINE)).push(self.pick(scene));
        if let Some(saved) = saved(scene) {
            column = column.push(widgets::hairline(tk::LINE)).push(saved);
        }
        widgets::panel(column).padding(theme.px(18.0)).width(Length::Fill).into()
    }

    /// O convite, sem build seguida.
    fn hero<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, .. } = scene;
        let invite = column![
            text(tk::spaced(&dict.t("nav.myBuild").to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER_2),
            text(dict.t("follow.empty.title")).font(tk::title_font()).size(theme.fs(Fs::X2l)).line_height(1.15).color(tk::TITLE),
            say(theme, dict.t("follow.empty.text"), Fs::Lg, tk::TEXT_2),
        ]
        .spacing(theme.px(8.0));
        let mut column = Column::new().spacing(theme.px(20.0)).push(invite).push(self.importer(scene));
        if scene.catalog {
            let library = row![
                say(theme, dict.t("follow.empty.or"), Fs::Md, tk::MUTED),
                widgets::small_action_btn(theme, Icon::Library, dict.t("follow.empty.library"), Message::Library),
            ]
            .spacing(theme.px(12.0))
            .align_y(Alignment::Center);
            column = column.push(library);
        }
        column = column.push(widgets::hairline(tk::LINE)).push(self.pick(scene));
        if let Some(saved) = saved(scene) {
            column = column.push(widgets::hairline(tk::LINE)).push(saved);
        }
        container(column)
            .width(Length::Fill)
            .padding(theme.px(22.0))
            .style(|_| container::Style {
                background: Some(tk::vertical(tk::PANEL_2, tk::PANEL)),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS.into() },
                ..Default::default()
            })
            .into()
    }

    /// As builds salvas no PoB2, com o filtro.
    fn pick<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, dict, pob_builds, .. } = scene;
        let mut column = Column::new().spacing(theme.px(8.0)).push(widgets::eyebrow(theme, &dict.t("follow.pick.title")));
        if pob_builds.is_empty() {
            return column
                .push(say(theme, dict.t("follow.pick.none"), Fs::Sm, tk::MUTED))
                .push(widgets::accent_link(theme, dict.t("follow.pick.settings"), Message::Settings))
                .into();
        }
        let wanted = gde_core::maps::profiles::fold(self.filter.trim());
        let found: Vec<&BuildFile> = pob_builds
            .iter()
            .filter(|build| wanted.is_empty() || gde_core::maps::profiles::fold(&build.name).contains(&wanted))
            .collect();
        if pob_builds.len() > PICK_SHOWN {
            column = column.push(widgets::field(theme, &dict.t("follow.pick.filter"), &self.filter, Message::Filter));
        }
        let mut list = Column::new().spacing(theme.px(4.0));
        for build in found.iter().take(PICK_SHOWN) {
            let label = if build.folder.is_empty() { build.name.clone() } else { format!("{} / {}", build.folder, build.name) };
            let face = row![widgets::glyph(theme, Icon::Folder, theme.px(14.0), tk::MUTED), say(theme, label, Fs::Md, tk::TEXT)]
                .spacing(theme.px(10.0))
                .align_y(Alignment::Center);
            list = list.push(
                button(face)
                    .width(Length::Fill)
                    .padding(Padding::from([theme.px(6.0), theme.px(10.0)]))
                    .on_press_maybe((!self.busy).then(|| Message::PickFile(build.path.clone())))
                    .style(|_, status| line_skin(Touch::of(status))),
            );
        }
        if found.is_empty() {
            list = list.push(say(theme, dict.t("follow.pick.empty"), Fs::Sm, tk::MUTED));
        } else if found.len() > PICK_SHOWN {
            let more = dict.tp("follow.pick.more", &[("n", &(found.len() - PICK_SHOWN).to_string())]);
            list = list.push(say(theme, more, Fs::Sm, tk::MUTED));
        }
        column.push(list).push(say(theme, dict.t("follow.pick.hint"), Fs::Sm, tk::MUTED)).into()
    }
}

/// A build do Maxroll (planner ou guia) pode ser buscada de novo; as outras não mudam (o código é o mesmo para sempre, e
/// a do PoB2 acompanha o arquivo sozinha).
pub fn can_refresh(build: &FollowBuild) -> bool {
    build.source.kind == SourceKind::Maxroll && matches!(classify_input(&build.source.url), Ok(Input::Planner(_)))
}

/// O texto de onde a build veio.
fn source_key(build: &FollowBuild) -> &'static str {
    match (build.source.kind, build.pob.is_some()) {
        (_, true) => "follow.src.file",
        (SourceKind::Pob, false) => "follow.src.xml",
        (SourceKind::Pobbin, _) => "follow.src.pobbin",
        (SourceKind::Ninja, _) => "follow.src.ninja",
        (SourceKind::Maxroll, _) => "follow.src.maxroll",
        (SourceKind::Mobalytics, _) => "follow.src.mobalytics",
        (SourceKind::Paste, _) if build.source.url.is_empty() => "follow.src.code",
        (SourceKind::Paste, _) => "follow.src.site",
    }
}

/// As builds guardadas além da seguida, com o "Seguir" e o "Apagar". `None` sem nenhuma.
fn saved<'a>(scene: Scene<'a>) -> Option<Element<'a, Message>> {
    let Scene { theme, dict, config, desk, .. } = scene;
    let others: Vec<&FollowBuild> = desk.saved.iter().filter(|build| build.id != config.follow.active_id).collect();
    if others.is_empty() {
        return None;
    }
    let mut list = Column::new().spacing(theme.px(6.0)).push(widgets::eyebrow(theme, &dict.t("follow.saved")));
    for build in others {
        let class = if build.ascendancy.is_empty() { build.class_name.clone() } else { build.ascendancy.clone() };
        let facts = [class, dict.t(source_key(build))].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let line = row![
            column![
                text(build.name.clone()).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TITLE),
                say(theme, facts, Fs::Sm, tk::MUTED),
            ]
            .spacing(theme.px(2.0))
            .width(Length::Fill),
            widgets::small_btn(theme, dict.t("follow.follow"), Message::Follow(build.id.clone()), true),
            widgets::link(theme, dict.t("follow.remove"), Message::Remove(build.id.clone())),
        ]
        .spacing(theme.px(12.0))
        .align_y(Alignment::Center);
        list = list.push(
            container(line).padding(Padding::from([theme.px(10.0), theme.px(16.0)])).width(Length::Fill).style(|_| container::Style {
                background: Some(Background::Color(tk::BG_2)),
                border: Border { color: tk::LINE, width: 1.0, radius: tk::RADIUS_SM.into() },
                ..Default::default()
            }),
        );
    }
    list = list.push(say(theme, dict.tp("follow.kept", &[("n", &gde_core::follow::store::BUILDS_KEPT.to_string())]), Fs::Sm, tk::MUTED));
    Some(list.into())
}

/// O meio e a coluna do lado; uma embaixo da outra quando a janela é estreita.
fn layout<'a>(theme: Theme, main: Element<'a, Message>, side: Element<'a, Message>) -> Element<'a, Message> {
    if parts::wide(theme) {
        row![container(main).width(Length::Fill), container(side).width(Length::Fixed(theme.px(SIDE)))]
            .spacing(theme.px(20.0))
            .into()
    } else {
        column![main, side].spacing(theme.px(20.0)).into()
    }
}

fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

fn line_skin(touch: Touch) -> button::Style {
    button::Style {
        background: touch.lit().then_some(Background::Color(tk::PANEL_2)),
        border: Border { color: if touch.lit() { tk::LINE_2 } else { Color::TRANSPARENT }, width: 1.0, radius: tk::RADIUS.into() },
        text_color: tk::TEXT,
        ..Default::default()
    }
}

/// Uma vista que rola (a mesma régua da aba Builds).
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
mod testes;
