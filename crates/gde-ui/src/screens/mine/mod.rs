//! A aba "Minha build": tudo o que se faz com a build que o jogador segue. Nasceu como porte da página `follow-page` do
//! `upstream` (MIT), e desde 18/12/2026 tem o PoB2 dentro (o canvas "Minha build com o PoB2 dentro").
//!
//! Três subabas com a mesma faixa da build em cima ([`frame`]): as **Etapas** (aqui e em [`parts`]), o **Comparar** e a
//! **Buscar upgrade** ([`crate::screens::pob`]). O "Trocar de build" vale para as três e para o card no jogo.
//!
//! Nas Etapas: a barra da etapa numa linha (qual é, a lista, o que muda, o "Pular" e o card do jogo) e a bancada em dois
//! painéis, as gemas com as notas do autor e o equipamento, de onde cada item leva à busca ou ao Comparar. Sem build
//! seguida, o convite: as builds do PoB2 primeiro, o código ou o link, e o que cada subaba faz (e o caminho para a aba
//! Builds, só com ela no cabeçalho: [`Scene::catalog`]).
//!
//! **Diferenças do `upstream`, de propósito:** a árvore desenhada fica para depois (pedido do mantenedor, 10/12/2026); no
//! lugar dela, os pontos de passiva da etapa. As builds do Mobalytics e o personagem do poe.ninja ficam de fora
//! (`docs/PLANO_FUNCOES_UPSTREAM.md`).
//!
//! A tela não grava, não lê disco nem chama a rede: devolve [`Action`] e a raiz faz (e entrega o resultado em
//! [`State::done`]).

mod frame;
mod parts;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{column, container, row, scrollable, text, Column};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::config::AppConfig;
use gde_core::data::GameData;
use gde_core::follow::import::{classify_input, Input};
use gde_core::follow::maxroll::GemNames;
use gde_core::follow::{page, slot_pob_name, FollowBuild, SourceKind};
use gde_core::Dictionary;

use crate::follow_desk::FollowDesk;
use crate::motion::Pace;
use crate::screens::guides::art::Picture;
use crate::screens::pob::{self, look};
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon};

/// Os slots do equipamento que entram nas contas do PoB2, como a build os guarda.
const KIT_SLOTS: [&str; 10] = ["weapon", "offhand", "helmet", "body", "gloves", "boots", "amulet", "ring1", "ring2", "belt"];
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
    /// O PoB2: as builds dele, as contas e as duas subabas.
    pub pob: &'s pob::State,
    /// A subaba aberta: `None`, as Etapas.
    pub sub: Option<pob::Sub>,
    /// Quantos minutos faltam para o PoB2 fechar sozinho (`None`: fechado).
    pub closes_in: Option<u64>,
    /// O nível do personagem, pelo `Client.txt`.
    pub level: Option<u32>,
    /// A arte da ascendência da build seguida (a imagem de uma build do catálogo da mesma ascendência).
    pub art: Option<&'s Picture>,
    /// Os dados do jogo: as figuras dos itens do equipamento.
    pub data: &'s GameData,
    /// A aba Builds está no cabeçalho? Oculta (desde 18/12/2026), o convite não tem o "Escolher na aba Builds": ele volta
    /// sozinho quando ela voltar.
    pub catalog: bool,
}

impl<'s> Scene<'s> {
    /// A parte das subabas do PoB2.
    fn pob_scene(self, followed: bool) -> pob::Scene<'s> {
        let Self { theme, dict, pace, config, closes_in, data, .. } = self;
        pob::Scene { theme, dict, pace, config, closes_in, data, followed }
    }
}

/// O que o painel das gemas mostra.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pane {
    #[default]
    Gems,
    /// As notas do autor para a etapa.
    Notes,
    /// De onde a build veio e as notas dela inteira.
    About,
}

#[derive(Debug, Clone)]
pub enum Message {
    /// O que veio das subabas do PoB2: a raiz entrega a elas, e esta tela não vê.
    Pob(pob::Message),
    /// Abre uma subaba (`None`: as Etapas).
    Open(Option<pob::Sub>),
    /// "Buscar upgrade para {slot}" (o nome do PoB2).
    Upgrade(String),
    /// "Testar outro item aqui": o Comparar, com o slot à espera do item (o nome do PoB2).
    TestHere(String),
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
    /// Escolhe a etapa que os painéis mostram (o id dela).
    Pick(String),
    /// "Voltar à minha etapa".
    Here,
    /// Abre ou fecha a lista das etapas.
    Stages,
    Pane(Pane),
    LevelDraft(String, String),
    /// Enter no nível de uma etapa: grava (vazio volta ao nível da build).
    LevelSave(String),
    Skip(String, bool),
    /// Um item do equipamento: mostra o que ele tem.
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
    /// Abra esta subaba (`None`: as Etapas).
    Sub(Option<pob::Sub>),
    /// Abra a Buscar upgrade neste slot (o nome do PoB2).
    Upgrade(String),
    /// Abra o Comparar com este slot à espera do próximo item (o nome do PoB2).
    TestHere(String),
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
    /// A lista das etapas aberta.
    listing: bool,
    pane: Pane,
    /// A etapa escolhida (o id). `None`: a do nível do personagem.
    picked: Option<String>,
    /// O nível que está sendo digitado em cada etapa.
    levels: HashMap<String, String>,
    /// O item do equipamento que o jogador abriu (`None`: o que o painel escolher).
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
            // A raiz a leva ao PoB2 antes de chegar aqui.
            Message::Pob(_) => {}
            Message::Open(sub) => return Action::Sub(sub),
            Message::Upgrade(slot) => return Action::Upgrade(slot),
            Message::TestHere(slot) => return Action::TestHere(slot),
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
            Message::Choose => {
                self.choosing = !self.choosing;
                self.listing = false;
            }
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
                self.listing = false;
            }
            Message::Here => {
                self.picked = None;
                self.slot = None;
            }
            Message::Stages => self.listing = !self.listing,
            Message::Pane(pane) => self.pane = pane,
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
            Message::Slot(slot) => self.slot = Some(slot),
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
            self.close_popovers();
            self.build_changed();
        }
    }

    /// Outra build seguida (ou a mesma, atualizada): a tela volta à etapa do nível, com os grupos fechados.
    pub fn build_changed(&mut self) {
        self.pane = Pane::default();
        self.picked = None;
        self.slot = None;
        self.levels.clear();
        self.groups.clear();
    }

    /// A etapa que os painéis mostram: a escolhida, ou a do nível.
    fn shown(&self, scene: Scene<'_>, build: &FollowBuild) -> Option<usize> {
        let picked = self.picked.as_ref().and_then(|id| build.stages.iter().position(|stage| &stage.id == id));
        picked.or_else(|| page::opening_stage(build, scene.level, scene.desk.acts()))
    }

    /// O que o slot das Etapas mostra quando o Comparar leva a ele (o "Ver {slot} em Etapas"): `slot` é o nome do PoB2.
    pub fn show_slot(&mut self, pob_slot: &str) {
        let (main, _) = gde_core::pob::weapon_set_of(pob_slot);
        self.slot = KIT_SLOTS.iter().find(|slot| slot_pob_name(slot) == main).map(|slot| (*slot).to_owned());
        self.picked = None;
        self.close_popovers();
    }

    /// Fecha o que estiver aberto por cima da tela (ao trocar de subaba).
    pub fn close_popovers(&mut self) {
        self.choosing = false;
        self.listing = false;
    }

    pub fn view<'a>(&'a self, scene: Scene<'a>) -> Element<'a, Message> {
        let Scene { theme, config, desk, sub, pob, .. } = scene;
        let build = desk.active(config);
        // Sem build seguida, só o item que chegou pelo jogo (ou a busca pedida nele) abre as subabas do PoB2.
        let open = build.is_some() || sub.is_some();
        let top = container(frame::tabs(scene, open)).padding(Padding { top: theme.px(frame::TOP), bottom: theme.px(frame::GAP), left: 0.0, right: 0.0 });
        let page: Element<'a, Message> = match (sub, build) {
            (None, None) => column![top, self.entry(scene)].into(),
            (None, Some(build)) => column![top, self.strip(scene, Some(build)), self.stages(scene, build)].into(),
            (Some(_), build) => {
                let compare = &pob.compare;
                let body = match build {
                    Some(build) if !compare.ready() && compare.installed() && !compare.builds().is_empty() => self.calc_panel(scene, build),
                    _ if !compare.ready() => pob.welcome(theme, scene.dict).map(Message::Pob),
                    _ => pob.view(scene.pob_scene(build.is_some())).map(Message::Pob),
                };
                let note = self.note(scene).map(|note| container(note).padding(side_margins(theme, frame::GAP)));
                column![top, self.strip(scene, build)].push(note).push(container(body).height(Length::Fill)).into()
            }
        };
        match self.popover(scene, build) {
            Some(card) => iced::widget::stack![page, card].into(),
            None => iced::widget::stack![page].into(),
        }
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

    // ───────────────────────── as Etapas ─────────────────────────

    /// As Etapas em bancada: a barra da etapa e, embaixo, as gemas com as notas e o equipamento. Na janela estreita, um
    /// painel embaixo do outro, e a página rola.
    fn stages<'a>(&'a self, scene: Scene<'a>, build: &'a FollowBuild) -> Element<'a, Message> {
        let Scene { theme, dict, desk, .. } = scene;
        let shown = self.shown(scene, build);
        let mut page = Column::new().spacing(theme.px(frame::GAP)).push(self.note(scene)).push(parts::bar(scene, build, shown, self.listing));
        let detail = shown.and_then(|index| page::detail(build, index, &|name| desk.look(name)).map(|detail| (index, detail)));
        let Some((index, detail)) = detail else {
            page = page.push(say(theme, dict.t("follow.noStages"), Fs::Md, tk::MUTED));
            return container(page).padding(side_margins(theme, frame::GAP)).into();
        };
        let beside = parts::side_by_side(theme);
        // Sem itens na etapa, as gemas ficam com a largura toda.
        let kit = !detail.items.is_empty();
        let gems = parts::gems_panel(scene, build, index, &detail, self.pane, &self.groups, beside && kit);
        let points = (!kit).then_some(detail.points).flatten().map(|points| parts::point_line(theme, dict, points));
        let body: Element<'a, Message> = match (beside, kit) {
            (true, true) => row![
                container(gems).width(Length::Fill),
                container(parts::kit_panel(scene, &detail, self.slot.as_deref(), true)).width(Length::Fixed(parts::kit_width(theme))),
            ]
            .spacing(theme.px(parts::SPACE))
            .height(Length::Fill)
            .into(),
            _ => {
                let mut list = Column::new().spacing(theme.px(parts::SPACE)).push(gems).push(points);
                if kit {
                    list = list.push(container(parts::kit_panel(scene, &detail, self.slot.as_deref(), false)).max_width(parts::kit_width(theme) * 1.3));
                }
                scrollable(list).direction(widgets::slim_bar()).style(widgets::slim_rail).height(Length::Fill).into()
            }
        };
        container(page.push(body)).height(Length::Fill).padding(side_margins(theme, frame::GAP)).into()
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

/// As margens dos lados da tela, com `top` em cima e o respiro de baixo.
fn side_margins(theme: Theme, top: f32) -> Padding {
    Padding { top: theme.px(top), right: theme.px(look::SIDE), bottom: theme.px(frame::GAP), left: theme.px(look::SIDE) }
}

fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

#[cfg(test)]
mod testes;
