//! A janela de checagem de preço e a prévia do anúncio — porte de `price-check.component.html` e de
//! `price-tip.component.ts`.
//!
//! Como os outros overlays, não tem regra nenhuma: recebe o [`PriceFrame`] pronto da janela principal (que é
//! quem guarda o estado e fala com a rede, em `crate::price`) e devolve o que o jogador clicou como
//! [`PriceCommand`]. A única coisa resolvida aqui dentro é a **prévia**: passar o mouse no olho de uma linha
//! mostra o item ao lado da janela, sem ida e volta até o app (o item de cada linha já vem no retrato).
//!
//! **Sem teclado.** A janela nunca pede o teclado ao compositor (o jogo continua com ele), então os números se
//! mudam com a roda do mouse e com os botões − e +, e o botão direito apaga o valor. Fechar é pelo ×, pelo
//! atalho de novo ou, no modo comum, afastando o mouse.

use serde::{Deserialize, Serialize};

use gde_core::config::{GameNames, Listing, Motion};
use gde_core::overlay::{Overlay, Rect};
use gde_core::price::{Corrupted, RarityOption};
use gde_core::price_check::{Confidence, NumKey, Presence};
use gde_core::price_tip::TipItem;
use gde_core::{Dictionary, UiLang};

use crate::overlays::{PopupFrame, Spot};

// ───────────────────────── o que atravessa ─────────────────────────

/// O número que a roda ou os botões mudam.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    /// O mínimo do filtro de modificador (posição na lista inteira do plano).
    StatMin(usize),
    StatMax(usize),
    NumMin(NumKey),
    NumMax(NumKey),
    /// A qualidade simulada.
    Quality,
}

/// As listas que abrem por cima (uma por vez).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Dropdown {
    Listed,
    Currency,
    Listing,
}

/// O que o jogador clicou na janela de preço.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PriceCommand {
    Close,
    Search,
    /// Abrir a mesma busca no site de trade.
    OpenSite,
    /// Abrir a moeda no poe.ninja.
    OpenNinja,
    ToggleStat(usize),
    /// Volta o mínimo e o máximo do filtro para a faixa padrão.
    ResetRange(usize),
    ToggleNum(NumKey),
    /// Soma `delta` ao número (a roda dá ±1).
    Nudge(Target, i32),
    /// Apaga o número (botão direito).
    Clear(Target),
    /// Volta a qualidade simulada para a do item.
    ResetQuality,
    /// Alterna entre a categoria e a base do item.
    ByBase,
    Corrupted,
    Rarity,
    NoMirrored,
    NoSanctified,
    /// Abre ou fecha uma das listas.
    Drop(Dropdown),
    Listed(String),
    Currency(String),
    Listing(Listing),
    ShowHidden,
    Collapse,
    /// Escolhe um dos únicos possíveis do item não identificado.
    PickUnique(String),
    /// Abre ou fecha o editor de runas.
    AugToggle,
    /// Runas, núcleos d'alma ou ídolos (`rune`, `soulcore`, `idol`).
    AugKind(String),
    /// Encaixa (ou tira) a runa desta linha do editor.
    AugPick(usize),
}

/// O editor de runas: simula encaixar uma runa nos soquetes vazios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AugView {
    pub empty: u32,
    pub open: bool,
    pub kind: String,
    /// A runa encaixada (vazio = nenhuma).
    pub picked: String,
    /// Nome e efeito de cada uma, já com os números.
    pub rows: Vec<(String, String)>,
}

/// Um filtro de modificador, como aparece.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatView {
    /// A posição na lista inteira do plano (é o que volta nos comandos).
    pub index: usize,
    pub text: String,
    /// O grupo do site, já traduzido (`implícito`); vazio para propriedade.
    pub tag: String,
    pub tier: Option<u32>,
    pub enabled: bool,
    /// Tem número para editar.
    pub editable: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub pseudo: bool,
    pub hidden: bool,
}

/// Um chip numérico (nível do item, qualidade…).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChipView {
    pub key: NumKey,
    pub enabled: bool,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub show_min: bool,
    pub show_max: bool,
}

/// A referência do poe.ninja, com os preços já escritos.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RefView {
    pub value: String,
    /// "Pilha de 20: 3 div", quando o item copiado é uma pilha.
    pub stack: Option<String>,
    pub change: Option<f64>,
    pub change_text: String,
    /// Os pontos do mini-gráfico numa caixa de 60×18.
    pub spark: Vec<(f32, f32)>,
    /// Nome, valor e o caminho do ícone embutido (quando o app tem o dele).
    pub related: Vec<(String, String, Option<String>)>,
    pub has_url: bool,
}

/// Uma linha da lista de anúncios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RowView {
    pub price: String,
    pub currency: String,
    /// O caminho do ícone da moeda (`icons/ninja/…`), quando o app tem o dela.
    pub icon: Option<String>,
    pub presence: Presence,
    pub instant: bool,
    pub count: u32,
    pub level: Option<u32>,
    pub quality: Option<u32>,
    pub dps: Option<String>,
    pub ilvl: Option<u32>,
    pub corrupted: bool,
    /// O personagem (ou a conta), só com o ajuste "mostrar vendedor".
    pub seller: Option<String>,
    pub ago: String,
    pub tip: Option<TipItem>,
}

/// Uma oferta do câmbio.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BulkView {
    pub rate: String,
    pub currency: String,
    /// O caminho do ícone da moeda, quando o app tem o dela.
    pub icon: Option<String>,
    /// O mesmo preço em Divine ou na moeda núcleo.
    pub norm: Option<String>,
    pub stock: String,
    pub presence: Presence,
    pub ago: String,
}

/// A estimativa dos raros, já escrita.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstimateView {
    pub mid: String,
    pub low: String,
    pub high: String,
    pub level: Confidence,
}

/// Busca de itens ou câmbio.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Search,
    Bulk,
}

/// O item e os filtros.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanView {
    pub title: String,
    /// A base, ou "Nível 20" nas gemas.
    pub subtitle: String,
    /// A raridade como vem no texto do item (`Rare`), para a cor do nome.
    pub rarity: String,
    pub mode: Mode,
    /// No câmbio, o caminho do ícone do item, quando o app tem o dele.
    pub icon: Option<String>,
    /// Aviso do plano, já traduzido (item não identificado…).
    pub reason: Option<String>,
    /// O texto da faixa da categoria (`Categoria: Anel` ou a base).
    pub category: String,
    pub can_toggle_base: bool,
    pub corrupted: Corrupted,
    /// Raridade, espelhado e santificado aparecem.
    pub flags: bool,
    /// `None` = raridade desligada.
    pub rarity_filter: Option<RarityOption>,
    pub no_mirrored: bool,
    pub no_sanctified: bool,
    pub chips: Vec<ChipView>,
    pub enabled_count: usize,
    pub total_count: usize,
    /// Os únicos possíveis: o nome em inglês (o que volta no comando e vai para o site) e o que aparece.
    pub candidates: Vec<(String, String)>,
    /// A qualidade simulada (ou a do item) e a do item, quando há defesa ou dano físico para recalcular.
    pub quality: Option<(f64, Option<f64>)>,
    pub stats: Vec<StatView>,
    pub hidden_count: usize,
    pub show_hidden: bool,
    pub collapsed: bool,
    pub unmatched: usize,
    pub listed: String,
    pub currency: String,
    pub listing: Listing,
    pub dropdown: Option<Dropdown>,
    pub reference: Option<RefView>,
    /// O editor de runas, quando o equipamento tem soquete vazio.
    pub aug: Option<AugView>,
}

/// O resultado da busca.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultView {
    pub total: u64,
    pub busy: bool,
    /// O jogador mexeu num filtro depois da última busca: o botão chama.
    pub dirty: bool,
    pub error: Option<String>,
    pub can_open_site: bool,
    pub estimate: Option<EstimateView>,
    /// O menor e a mediana, já escritos.
    pub summary: Option<(String, String)>,
    pub rows: Vec<RowView>,
    pub gem_cols: bool,
    pub dps_col: bool,
    pub ilvl_col: bool,
    pub seller_col: bool,
    pub bulk: Vec<BulkView>,
    /// A busca terminou sem nada.
    pub empty: bool,
}

/// Tudo o que a janela mostra.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceView {
    pub league: String,
    /// Uma nota no topo (carregando, ou o problema), já traduzida.
    pub note: Option<String>,
    pub bad: bool,
    pub plan: Option<PlanView>,
    pub result: ResultView,
}

/// O retrato da janela de preço.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PriceFrame {
    pub serial: u64,
    pub lang: UiLang,
    #[serde(default)]
    pub names: GameNames,
    pub motion: Motion,
    pub spot: Spot,
    /// O jogo está num modo em que o clique não chega aqui.
    pub clicks_blocked: bool,
    /// Aberta pelo atalho "sem fechar sozinho".
    pub locked: bool,
    pub view: PriceView,
}

impl PriceFrame {
    pub fn dict(&self) -> Dictionary {
        Dictionary::new(self.lang).with_game(self.names)
    }
}

impl PopupFrame for PriceFrame {
    fn kind(&self) -> Overlay {
        Overlay::Price
    }

    fn serial(&self) -> u64 {
        self.serial
    }

    fn spot(&self) -> &Spot {
        &self.spot
    }
}

/// Onde a prévia do anúncio fica: ao lado da janela de preço (do lado com mais espaço), alinhada à linha. Porte
/// do `placePriceTip()`.
pub fn tip_rect(price: Rect, screen: gde_core::overlay::Screen, width: i32, height: i32, row_top: i32) -> Rect {
    let height = height.min(screen.height - 12).max(1);
    let left = price.x - screen.x >= width + 8;
    let x = if left { price.x - width - 4 } else { price.right() + 4 };
    let x = x.max(screen.x).min(screen.right() - width);
    let y = (price.y + row_top - 8).min(screen.bottom() - height - 6).max(screen.y + 6);
    Rect { x, y, width, height }
}

/// A largura da prévia antes do zoom (380 no app atual).
pub const TIP_WIDTH: f64 = 380.0;

// ───────────────────────── o desenho ─────────────────────────

use iced::border::Radius;
use iced::widget::{button, column, container, image, mouse_area, row, text, Column, Row, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};

use gde_core::price_check::NumKey as Key;
use gde_core::price_tip::{TipKind, TipLine, TipRarity};

use crate::motion::{self, Pace};
use crate::ornaments;
use crate::overlays::measure;
use crate::theme::{self as tk, Fs, Theme};
use crate::widgets::{self, Icon, Touch};

/// O que sai do desenho: um comando para o app, ou a prévia (que fica aqui dentro).
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Command(PriceCommand),
    /// O mouse entrou (ou saiu) do olho desta linha.
    Tip(Option<usize>),
}

fn go(command: PriceCommand) -> Message {
    Message::Command(command)
}

/// Um texto da janela.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// A cor do nome do item pela raridade (as do jogo, nos tokens do design system).
fn rarity_color(rarity: &str) -> Color {
    match rarity {
        "Magic" => tk::BLUE,
        "Rare" => tk::EDGE,
        "Unique" => tk::COPPER_2,
        "Gem" => tk::OK,
        "Currency" => tk::MUTED,
        _ => tk::TEXT,
    }
}

const fn presence_color(presence: Presence) -> Color {
    match presence {
        Presence::Online => tk::OK,
        Presence::Afk => tk::WARN,
        Presence::Offline => tk::MUTED,
    }
}

/// O ponto do vendedor (online, ausente, fora).
fn dot<'a>(presence: Presence) -> Element<'a, Message> {
    let color = presence_color(presence);
    container(Space::new().width(7).height(7))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O ícone de uma moeda ou do item do câmbio, embutido no executável. Nada quando o app não tem o dele: o nome
/// escrito ao lado já basta.
fn game_icon<'a>(theme: Theme, path: Option<&str>, side: f32) -> Option<Element<'a, Message>> {
    let handle = crate::game_icons::by_path(path?)?;
    let side = theme.px(side);
    Some(image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).into())
}

/// Um botão pequeno de texto, aceso quando `on`.
fn tag_btn<'a>(theme: Theme, label: String, on: bool, message: Option<Message>) -> Element<'a, Message> {
    let color = if on { tk::COPPER_2 } else { tk::TEXT_2 };
    button(say(theme, label, Fs::Sm, color))
        .padding(Padding::from([3, 9]))
        .on_press_maybe(message)
        .style(move |_, status| {
            let touch = Touch::of(status);
            let edge = if on { tk::COPPER } else if touch.lit() { tk::COPPER_DIM } else { tk::LINE_2 };
            button::Style {
                background: Some(Background::Color(match touch {
                    Touch::Hover => tk::with_alpha(tk::COPPER, 0.14),
                    Touch::Down => tk::SINK,
                    _ if on => tk::with_alpha(tk::COPPER, 0.10),
                    _ => tk::with_alpha(Color::WHITE, 0.02),
                })),
                border: Border { color: edge, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                text_color: color,
                ..Default::default()
            }
        })
        .into()
}

/// Um botão quadradinho (−, +, ×).
fn tiny<'a>(theme: Theme, icon: Icon, message: Message) -> Element<'a, Message> {
    widgets::ghost_btn(theme, icon, 12.0, iced::Size::new(20.0, 22.0), tk::MUTED, Some(message))
}

/// Um número editável sem teclado: a roda muda de um em um, − e + também, e o botão direito apaga.
fn num<'a>(theme: Theme, dict: Dictionary, value: Option<f64>, target: Target, hint: &str) -> Element<'a, Message> {
    let shown = match value {
        Some(v) => say(theme, gde_core::price_check::num(v, dict.lang()), Fs::Sm, tk::TEXT),
        None => say(theme, dict.t(hint), Fs::Sm, tk::MUTED),
    };
    let cell = container(shown.width(Length::Fill).align_x(iced::alignment::Horizontal::Right))
        .width(36)
        .padding(Padding::from([1, 3]))
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::BG, 0.6))),
            border: Border { color: tk::LINE, width: 1.0, radius: Radius::new(4.0) },
            ..Default::default()
        });
    let wheel = mouse_area(cell)
        .on_scroll(move |delta| {
            let y = match delta {
                mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
            };
            go(PriceCommand::Nudge(target, if y > 0.0 { 1 } else { -1 }))
        })
        .on_right_press(go(PriceCommand::Clear(target)))
        .interaction(mouse::Interaction::ResizingVertically);
    row![
        tiny(theme, Icon::Minus, go(PriceCommand::Nudge(target, -1))),
        wheel,
        tiny(theme, Icon::Plus, go(PriceCommand::Nudge(target, 1))),
    ]
    .spacing(1)
    .align_y(Alignment::Center)
    .into()
}

/// A janela de preço. A altura é a do conteúdo, e ela inteira recebe clique.
pub fn view<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a PriceFrame) -> Element<'a, Message> {
    let v = &frame.view;
    let mut body = Column::new().spacing(8).push(topbar(theme, dict, frame));
    if let Some(note) = &v.note {
        body = body.push(say(theme, note.as_str(), Fs::Sm, if v.bad { tk::DANGER } else { tk::MUTED }));
    }
    if let Some(plan) = &v.plan {
        body = body.push(head(theme, plan));
        body = match plan.mode {
            Mode::Bulk => body.push(bulk_head(theme, dict, plan)),
            Mode::Search => body.push(filters(theme, dict, plan)),
        };
        body = body.push(matched(theme, dict, plan, &v.result));
        body = body.push(results(theme, dict, plan, &v.result, frame.clicks_blocked));
    }
    if frame.clicks_blocked {
        body = body.push(
            row![
                widgets::glyph(theme, Icon::Info, 16.0, tk::MUTED),
                say(theme, dict.t("item.noClicks"), Fs::Xs, tk::TEXT_2).width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    // Muito conteúdo (20 anúncios, todos os filtros abertos) não passa da tela: o corpo rola por dentro, com a
    // roda. A janela nunca é mais alta que a tela menos a folga da janela de preço.
    let room = (f64::from(frame.spot.screen.height - 12) / frame.zoom()) as f32 - 8.0;
    let body = iced::widget::scrollable(
        container(body).padding(Padding { top: 8.0, right: 12.0, bottom: 10.0, left: 12.0 }),
    )
    .direction(widgets::slim_bar())
    .style(widgets::slim_rail);
    let card = column![
        ornaments::sweep(pace, motion::key(frame.serial), 2.0),
        container(body).max_height(room.max(80.0)),
    ];
    let card = container(card).clip(true).width(Length::Fill).style(|_| container::Style {
        background: Some(tk::ramp(
            180.0,
            &[(0.0, tk::with_alpha(tk::PANEL, 0.98)), (1.0, tk::with_alpha(tk::BG_2, 0.98))],
        )),
        border: Border { color: tk::LINE_2, width: 1.5, radius: Radius::new(tk::RADIUS) },
        ..Default::default()
    });
    measure::hit(card)
}

fn topbar<'a>(theme: Theme, dict: Dictionary, frame: &'a PriceFrame) -> Element<'a, Message> {
    let league = if frame.view.league.is_empty() { dict.t("price.title") } else { frame.view.league.clone() };
    let mut line = Row::new().spacing(8).align_y(Alignment::Center);
    line = line.push(widgets::glyph(theme, Icon::Coins, 16.0, tk::COPPER));
    line = line.push(text(league).font(tk::title_font()).size(theme.fs(Fs::Sm)).color(tk::TEXT_2).width(Length::Fill));
    if frame.locked {
        line = line.push(widgets::glyph(theme, Icon::Pin, 14.0, tk::MUTED));
    }
    line.push(widgets::ghost_btn(
        theme,
        Icon::Hide,
        14.0,
        iced::Size::new(26.0, 24.0),
        tk::TEXT_2,
        Some(go(PriceCommand::Close)),
    ))
    .into()
}

fn head<'a>(theme: Theme, plan: &'a PlanView) -> Element<'a, Message> {
    let mut head = Column::new().align_x(Alignment::Center).width(Length::Fill).push(
        text(plan.title.as_str())
            .font(tk::title_font())
            .size(theme.fs(Fs::Lg))
            .color(rarity_color(&plan.rarity))
            .align_x(iced::alignment::Horizontal::Center),
    );
    if !plan.subtitle.is_empty() {
        head = head.push(say(theme, plan.subtitle.as_str(), Fs::Sm, tk::MUTED));
    }
    head.into()
}

// ── o câmbio ──

fn bulk_head<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let mut hint = Row::new().spacing(8).align_y(Alignment::Center);
    if let Some(icon) = game_icon(theme, plan.icon.as_deref(), 28.0) {
        hint = hint.push(icon);
    }
    let mut col = Column::new().spacing(6).push(hint.push(say(theme, dict.t("price.bulkHint"), Fs::Sm, tk::MUTED)));
    let Some(reference) = &plan.reference else { return col.into() };
    let mut line = Row::new().spacing(10).align_y(Alignment::Center);
    line = line.push(say(theme, "poe.ninja", Fs::Xs, tk::MUTED));
    line = line.push(text(reference.value.as_str()).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TEXT));
    if let Some(stack) = &reference.stack {
        line = line.push(say(theme, stack.as_str(), Fs::Sm, tk::TEXT_2));
    }
    let color = match reference.change {
        Some(c) if c > 0.0 => tk::OK,
        Some(c) if c < 0.0 => tk::DANGER,
        _ => tk::MUTED,
    };
    if !reference.spark.is_empty() {
        line = line.push(spark(&reference.spark, color));
    }
    if !reference.change_text.is_empty() {
        line = line.push(say(theme, reference.change_text.as_str(), Fs::Sm, color));
    }
    let face = container(line).padding(Padding::from([4, 10])).width(Length::Fill);
    let ninja = button(face)
        .padding(0)
        .on_press_maybe(reference.has_url.then(|| go(PriceCommand::OpenNinja)))
        .style(|_, status| button::Style {
            background: Some(Background::Color(widgets::veil(Touch::of(status), 0.05))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        });
    col = col.push(ninja);
    if !reference.related.is_empty() {
        let mut rel = Row::new().spacing(10).push(say(theme, dict.t("price.related"), Fs::Xs, tk::MUTED));
        for (name, value, icon) in &reference.related {
            let mut item = Row::new().spacing(4).align_y(Alignment::Center);
            if let Some(icon) = game_icon(theme, icon.as_deref(), 18.0) {
                item = item.push(icon);
            }
            rel = rel.push(
                item.push(say(theme, name.as_str(), Fs::Xs, tk::TEXT_2)).push(say(theme, value.as_str(), Fs::Xs, tk::TEXT)),
            );
        }
        col = col.push(rel.wrap());
    }
    col.into()
}

/// O mini-gráfico dos 7 dias do poe.ninja: os pontos já vêm na caixa de 60×18 do app atual.
struct Spark<'a> {
    points: &'a [(f32, f32)],
    color: Color,
}

impl<M> iced::widget::canvas::Program<M> for Spark<'_> {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &iced::Renderer,
        _theme: &iced::Theme,
        bounds: iced::Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<iced::widget::canvas::Geometry> {
        use iced::widget::canvas::{Frame, Path, Stroke};
        let mut frame = Frame::with_bounds(renderer, iced::Rectangle::with_size(bounds.size()));
        let (sx, sy) = (bounds.width / 60.0, bounds.height / 18.0);
        let line = Path::new(|path| {
            for (i, (x, y)) in self.points.iter().enumerate() {
                let at = iced::Point::new(x * sx, y * sy);
                if i == 0 {
                    path.move_to(at);
                } else {
                    path.line_to(at);
                }
            }
        });
        frame.stroke(&line, Stroke::default().with_color(self.color).with_width(1.2));
        vec![frame.into_geometry()]
    }
}

fn spark<'a>(points: &'a [(f32, f32)], color: Color) -> Element<'a, Message> {
    iced::widget::canvas(Spark { points, color }).width(60).height(18).into()
}

// ── os filtros ──

fn corrupted_label(dict: Dictionary, c: Corrupted) -> String {
    dict.t(match c {
        Corrupted::Yes => "price.corrupted",
        Corrupted::No => "price.notCorrupted",
        Corrupted::Any => "price.corruptedAny",
    })
}

fn filters<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let mut col = Column::new().spacing(6);
    if let Some(reason) = &plan.reason {
        col = col.push(say(theme, reason.as_str(), Fs::Sm, tk::MUTED));
    }
    // A categoria (ou a base) e o corrompido.
    let category: Element<'a, Message> = if plan.can_toggle_base {
        tag_btn(theme, plan.category.clone(), true, Some(go(PriceCommand::ByBase)))
    } else {
        say(theme, plan.category.as_str(), Fs::Sm, tk::TEXT_2).into()
    };
    let corrupted = tag_btn(
        theme,
        corrupted_label(dict, plan.corrupted),
        plan.corrupted != Corrupted::Any,
        Some(go(PriceCommand::Corrupted)),
    );
    col = col.push(row![category, Space::new().width(Length::Fill), corrupted].spacing(6).align_y(Alignment::Center));

    // Raridade e os chips numéricos.
    let mut chips = Row::new().spacing(10).align_y(Alignment::Center);
    if plan.flags {
        let label = match plan.rarity_filter {
            Some(option) => dict.t(gde_core::price_check::rarity_key(option)),
            None => dict.t("price.rarityAnyShort"),
        };
        chips = chips.push(
            row![
                say(theme, dict.t("price.rarity"), Fs::Xs, tk::MUTED),
                tag_btn(theme, label, plan.rarity_filter.is_some(), Some(go(PriceCommand::Rarity))),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        );
    }
    for chip in &plan.chips {
        chips = chips.push(chip_view(theme, dict, chip));
    }
    col = col.push(chips.wrap().vertical_spacing(4));

    // Espelhado, santificado e a contagem.
    let mut checks = Row::new().spacing(10).align_y(Alignment::Center);
    if plan.flags {
        checks = checks.push(check_box(theme, dict.t("price.noMirrored"), plan.no_mirrored, PriceCommand::NoMirrored));
        checks = checks.push(check_box(theme, dict.t("price.noSanctified"), plan.no_sanctified, PriceCommand::NoSanctified));
    }
    checks = checks.push(Space::new().width(Length::Fill));
    if plan.total_count > 0 {
        let count = dict.tp(
            "price.countOf",
            &[("n", &plan.enabled_count.to_string()), ("m", &plan.total_count.to_string())],
        );
        checks = checks.push(say(theme, count, Fs::Xs, tk::MUTED));
    }
    col = col.push(checks);

    if !plan.candidates.is_empty() {
        let mut list = Row::new().spacing(6).push(say(theme, dict.t("price.candidates"), Fs::Xs, tk::MUTED));
        for (name, label) in &plan.candidates {
            list = list.push(tag_btn(theme, label.clone(), false, Some(go(PriceCommand::PickUnique(name.clone())))));
        }
        col = col.push(list.wrap().vertical_spacing(4));
    }
    if let Some((value, original)) = plan.quality {
        let mut line = Row::new()
            .spacing(6)
            .align_y(Alignment::Center)
            .push(say(theme, dict.t("price.simQuality"), Fs::Xs, tk::MUTED))
            .push(num(theme, dict, Some(value), Target::Quality, "price.min"))
            .push(say(theme, "%", Fs::Sm, tk::MUTED));
        if let Some(q) = original {
            let label = dict.tp("price.simReset", &[("q", &gde_core::price_check::num(q, dict.lang()))]);
            line = line.push(tag_btn(theme, label, true, Some(go(PriceCommand::ResetQuality))));
        }
        col = col.push(line);
    }
    if let Some(aug) = &plan.aug {
        col = col.push(aug_view(theme, dict, aug));
    }
    if !plan.stats.is_empty() && !plan.collapsed {
        col = col.push(
            row![
                say(theme, dict.t("price.modifiers"), Fs::Xs, tk::MUTED).width(Length::Fill),
                say(theme, dict.t("price.min"), Fs::Xs, tk::MUTED).width(78),
                say(theme, dict.t("price.max"), Fs::Xs, tk::MUTED).width(78),
            ]
            .spacing(4),
        );
        for stat in &plan.stats {
            col = col.push(stat_row(theme, dict, stat));
        }
    }
    if plan.total_count > 0 {
        let mut toggles = Row::new().spacing(6);
        let fold = if plan.collapsed { "price.expand" } else { "price.collapse" };
        toggles = toggles.push(tag_btn(theme, dict.t(fold), plan.collapsed, Some(go(PriceCommand::Collapse))));
        if plan.hidden_count > 0 {
            let label = format!("{} ({})", dict.t("price.hidden"), plan.hidden_count);
            toggles = toggles.push(tag_btn(theme, label, plan.show_hidden, Some(go(PriceCommand::ShowHidden))));
        }
        col = col.push(toggles);
    }
    if plan.unmatched > 0 {
        let note = dict.tp("price.unmatched", &[("n", &plan.unmatched.to_string())]);
        col = col.push(say(theme, note, Fs::Xs, tk::MUTED));
    }
    col = col.push(options(theme, dict, plan));
    col.into()
}

/// O editor de runas: as três famílias e a lista do que vale para este equipamento. Sem busca por texto (a janela
/// não tem teclado); a lista rola com a roda.
fn aug_view<'a>(theme: Theme, dict: Dictionary, aug: &'a AugView) -> Element<'a, Message> {
    let n = aug.empty.to_string();
    let mut label = dict.tp("pcheck.aug", &[("n", &n)]);
    if !aug.picked.is_empty() {
        label = format!("{label}: {}", aug.picked);
    }
    let on = aug.open || !aug.picked.is_empty();
    let mut col = Column::new().spacing(4).push(tag_btn(theme, label, on, Some(go(PriceCommand::AugToggle))));
    if !aug.open {
        return col.into();
    }
    let kinds = [("rune", "pcheck.augKind.rune"), ("soulcore", "price.augKind.soulcore"), ("idol", "price.augKind.idol")];
    let bar = kinds.into_iter().fold(Row::new().spacing(4), |bar, (kind, key)| {
        bar.push(tag_btn(theme, dict.t(key), aug.kind == kind, Some(go(PriceCommand::AugKind(kind.to_owned())))))
    });
    col = col.push(bar);
    if aug.rows.is_empty() {
        return col.push(say(theme, dict.t("price.augNone"), Fs::Xs, tk::MUTED)).into();
    }
    let list = aug.rows.iter().enumerate().fold(Column::new().spacing(1), |list, (i, (name, effect))| {
        let picked = *name == aug.picked;
        let face = row![
            say(theme, name.as_str(), Fs::Xs, if picked { tk::COPPER_2 } else { tk::TEXT }).width(130),
            say(theme, effect.as_str(), Fs::Xs, tk::BLUE).width(Length::Fill),
        ]
        .spacing(6);
        list.push(
            button(face)
                .width(Length::Fill)
                .padding(Padding::from([2, 4]))
                .on_press(go(PriceCommand::AugPick(i)))
                .style(move |_, status| button::Style {
                    background: Some(Background::Color(if picked {
                        tk::with_alpha(tk::COPPER, 0.12)
                    } else {
                        widgets::veil(Touch::of(status), 0.05)
                    })),
                    border: Border { radius: Radius::new(4.0), ..Default::default() },
                    ..Default::default()
                }),
        )
    });
    col.push(
        iced::widget::scrollable(list)
            .direction(widgets::slim_bar())
            .style(widgets::slim_rail)
            .height(Length::Fixed(170.0)),
    )
    .into()
}

fn chip_view<'a>(theme: Theme, dict: Dictionary, chip: &ChipView) -> Element<'a, Message> {
    let color = if chip.enabled { tk::TEXT_2 } else { tk::faded(tk::TEXT_2) };
    let suffix = if chip.show_min { "" } else { " ≤" };
    let name = button(say(theme, format!("{}{suffix}", dict.t(chip.key.label())), Fs::Xs, color))
        .padding(0)
        .on_press(go(PriceCommand::ToggleNum(chip.key)))
        .style(|_, _| button::Style::default());
    let mut line = Row::new().spacing(4).align_y(Alignment::Center).push(name);
    if chip.show_min {
        line = line.push(num(theme, dict, chip.min, Target::NumMin(chip.key), "price.min"));
    }
    if chip.show_max {
        line = line.push(num(theme, dict, chip.max, Target::NumMax(chip.key), "price.max"));
    }
    line.into()
}

/// Uma caixinha de marcar com o nome.
fn check_box<'a>(theme: Theme, label: String, on: bool, command: PriceCommand) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if on {
        widgets::glyph(theme, Icon::Check, 12.0, tk::COPPER_2)
    } else {
        Space::new().width(12).height(12).into()
    };
    let bx = container(mark).padding(1).style(move |_| container::Style {
        border: Border { color: if on { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(3.0) },
        ..Default::default()
    });
    button(row![bx, say(theme, label, Fs::Xs, if on { tk::TEXT } else { tk::TEXT_2 })].spacing(5).align_y(Alignment::Center))
        .padding(0)
        .on_press(go(command))
        .style(|_, _| button::Style::default())
        .into()
}

fn stat_row<'a>(theme: Theme, dict: Dictionary, stat: &'a StatView) -> Element<'a, Message> {
    let i = stat.index;
    let strong = if stat.enabled { tk::TEXT } else { tk::faded(tk::TEXT) };
    let text_color = if stat.pseudo { tk::BLUE } else { strong };
    let mut main = Column::new().push(say(theme, stat.text.as_str(), Fs::Sm, text_color));
    if !stat.tag.is_empty() {
        let mut sub = Row::new().spacing(6).push(say(theme, stat.tag.as_str(), Fs::Xs, tk::MUTED));
        if let Some(tier) = stat.tier {
            let color = match tier {
                1 => tk::OK,
                2 => tk::EDGE,
                3 => tk::WARN,
                _ => tk::MUTED,
            };
            sub = sub.push(say(theme, format!("{} {tier}", dict.t("price.tierShort")), Fs::Xs, color));
        }
        main = main.push(sub);
    }
    let pick = button(
        row![check_mark(theme, stat.enabled), main.width(Length::Fill)].spacing(6).align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([2, 2]))
    .on_press(go(PriceCommand::ToggleStat(i)))
    .style(|_, status| button::Style {
        background: Some(Background::Color(widgets::veil(Touch::of(status), 0.04))),
        border: Border { radius: Radius::new(4.0), ..Default::default() },
        ..Default::default()
    });
    let mut line = Row::new().spacing(4).align_y(Alignment::Center).push(pick);
    if stat.editable {
        line = line
            .push(num(theme, dict, stat.min, Target::StatMin(i), "price.min"))
            .push(num(theme, dict, stat.max, Target::StatMax(i), "price.max"));
    } else {
        line = line.push(Space::new().width(160));
    }
    let row_box = container(line).style(move |_| container::Style {
        background: stat.hidden.then(|| Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
        ..Default::default()
    });
    row_box.into()
}

fn check_mark<'a>(theme: Theme, on: bool) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if on {
        widgets::glyph(theme, Icon::Check, 12.0, tk::COPPER_2)
    } else {
        Space::new().width(12).height(12).into()
    };
    container(mark)
        .padding(1)
        .style(move |_| container::Style {
            border: Border { color: if on { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(3.0) },
            ..Default::default()
        })
        .into()
}

/// As três listas: anunciado há quanto tempo, moeda e tipo de anúncio.
fn options<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let listed = crate::price::listed_key(&plan.listed);
    let currency = crate::price::currency_key(&plan.currency);
    let buttons = row![
        tag_btn(theme, format!("{} ▾", dict.t(&listed)), plan.dropdown == Some(Dropdown::Listed), Some(go(PriceCommand::Drop(Dropdown::Listed)))),
        tag_btn(theme, format!("{} ▾", dict.t(&currency)), plan.dropdown == Some(Dropdown::Currency), Some(go(PriceCommand::Drop(Dropdown::Currency)))),
        tag_btn(
            theme,
            format!("{} ▾", dict.t(crate::price::listing_key(plan.listing))),
            plan.dropdown == Some(Dropdown::Listing),
            Some(go(PriceCommand::Drop(Dropdown::Listing))),
        ),
    ]
    .spacing(6);
    let mut col = Column::new().spacing(4).push(buttons);
    if let Some(open) = plan.dropdown {
        col = col.push(dropdown(theme, dict, plan, open));
    }
    col.into()
}

fn dropdown<'a>(theme: Theme, dict: Dictionary, plan: &PlanView, open: Dropdown) -> Element<'a, Message> {
    let items: Vec<(String, bool, PriceCommand)> = match open {
        Dropdown::Listed => gde_core::price::LISTED_OPTIONS
            .iter()
            .map(|o| (dict.t(&crate::price::listed_key(o)), *o == plan.listed, PriceCommand::Listed((*o).to_owned())))
            .collect(),
        Dropdown::Currency => gde_core::price::CURRENCY_OPTIONS
            .iter()
            .map(|o| (dict.t(&crate::price::currency_key(o)), *o == plan.currency, PriceCommand::Currency((*o).to_owned())))
            .collect(),
        Dropdown::Listing => [Listing::Securable, Listing::Available, Listing::Online, Listing::Any]
            .into_iter()
            .map(|l| (dict.t(crate::price::listing_key(l)), l == plan.listing, PriceCommand::Listing(l)))
            .collect(),
    };
    items
        .into_iter()
        .fold(Row::new().spacing(4), |list, (label, on, command)| list.push(tag_btn(theme, label, on, Some(go(command)))))
        .wrap()
        .vertical_spacing(4)
        .into()
}

// ── o resultado ──

fn matched<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView, result: &'a ResultView) -> Element<'a, Message> {
    let left: Element<'a, Message> = match plan.mode {
        Mode::Search => row![
            say(theme, format!("{}:", dict.t("price.matched")), Fs::Sm, tk::MUTED),
            say(theme, result.total.to_string(), Fs::Sm, tk::TEXT),
        ]
        .spacing(4)
        .into(),
        Mode::Bulk => row![
            say(theme, dict.t("price.cheapest"), Fs::Sm, tk::MUTED),
            tag_btn(
                theme,
                format!("{} ▾", dict.t(crate::price::listing_key(plan.listing))),
                plan.dropdown == Some(Dropdown::Listing),
                Some(go(PriceCommand::Drop(Dropdown::Listing))),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into(),
    };
    let mut line = Row::new().spacing(6).align_y(Alignment::Center).push(left).push(Space::new().width(Length::Fill));
    if result.can_open_site {
        line = line.push(tag_btn(theme, format!("{} ↗", dict.t("price.openSite")), false, Some(go(PriceCommand::OpenSite))));
    }
    let label = dict.t(if result.busy { "price.searching" } else { "price.search" });
    line = line.push(widgets::small_btn_maybe(theme, label, (!result.busy).then(|| go(PriceCommand::Search)), result.dirty));
    let mut col = Column::new().spacing(4).push(line);
    if plan.mode == Mode::Bulk && plan.dropdown == Some(Dropdown::Listing) {
        col = col.push(dropdown(theme, dict, plan, Dropdown::Listing));
    }
    col.into()
}

fn results<'a>(
    theme: Theme,
    dict: Dictionary,
    plan: &'a PlanView,
    result: &'a ResultView,
    _blocked: bool,
) -> Element<'a, Message> {
    let mut col = Column::new().spacing(6);
    if let Some(e) = &result.estimate {
        let color = match e.level {
            Confidence::High => tk::OK,
            Confidence::Mid => tk::EDGE,
            Confidence::Low => tk::WARN,
        };
        col = col.push(
            row![
                say(theme, dict.t("price.estimate"), Fs::Xs, tk::MUTED),
                text(e.mid.as_str()).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TEXT),
                say(theme, format!("({} – {})", e.low, e.high), Fs::Sm, tk::TEXT_2),
                say(theme, dict.t(e.level.key()), Fs::Xs, color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    if let Some((low, median)) = &result.summary {
        col = col.push(
            row![
                say(theme, dict.t("price.low"), Fs::Xs, tk::MUTED),
                say(theme, low.as_str(), Fs::Sm, tk::TEXT),
                say(theme, dict.t("price.median"), Fs::Xs, tk::MUTED),
                say(theme, median.as_str(), Fs::Sm, tk::TEXT),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }
    if let Some(error) = &result.error {
        col = col.push(say(theme, error.as_str(), Fs::Sm, tk::DANGER));
    }
    match plan.mode {
        Mode::Bulk if !result.bulk.is_empty() => {
            col = col.push(
                row![
                    say(theme, dict.t("price.th.price"), Fs::Xs, tk::MUTED).width(Length::Fill),
                    say(theme, dict.t("price.stock"), Fs::Xs, tk::MUTED).width(70),
                    say(theme, dict.t("price.th.listed"), Fs::Xs, tk::MUTED).width(90),
                ]
                .spacing(6),
            );
            for b in &result.bulk {
                let mut price = Row::new().spacing(5).align_y(Alignment::Center).push(dot(b.presence));
                price = price.push(say(theme, b.rate.as_str(), Fs::Sm, tk::TEXT));
                if let Some(icon) = game_icon(theme, b.icon.as_deref(), 18.0) {
                    price = price.push(icon);
                }
                price = price.push(say(theme, b.currency.as_str(), Fs::Xs, tk::TEXT_2));
                if let Some(norm) = &b.norm {
                    price = price.push(say(theme, format!("({norm})"), Fs::Xs, tk::MUTED));
                }
                col = col.push(
                    row![
                        price.width(Length::Fill),
                        say(theme, b.stock.as_str(), Fs::Sm, tk::TEXT_2).width(70),
                        say(theme, b.ago.as_str(), Fs::Xs, tk::MUTED).width(90),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
        }
        Mode::Search if !result.rows.is_empty() => {
            col = col.push(listing_head(theme, dict, result));
            for (i, r) in result.rows.iter().enumerate() {
                col = col.push(listing_row(theme, i, r, result));
            }
        }
        _ if result.empty => col = col.push(say(theme, dict.t("price.noResults"), Fs::Sm, tk::MUTED)),
        _ => {}
    }
    col.into()
}

fn listing_head<'a>(theme: Theme, dict: Dictionary, result: &ResultView) -> Element<'a, Message> {
    let th = |label: String, width: Length| say(theme, label, Fs::Xs, tk::MUTED).width(width);
    let mut line = Row::new().spacing(6).push(Space::new().width(22)).push(th(dict.t("price.th.price"), Length::Fill));
    if result.gem_cols {
        line = line.push(th(dict.t("price.lvl"), Length::Fixed(34.0))).push(th("Q".into(), Length::Fixed(30.0)));
    }
    if result.dps_col {
        line = line.push(th("DPS".into(), Length::Fixed(50.0)));
    }
    if result.ilvl_col {
        line = line.push(th("iLvl".into(), Length::Fixed(40.0)));
    }
    if result.seller_col {
        line = line.push(th(dict.t("price.th.seller"), Length::Fixed(100.0)));
    }
    line.push(th(dict.t("price.th.listed"), Length::Fixed(84.0))).into()
}

fn listing_row<'a>(theme: Theme, i: usize, r: &'a RowView, result: &ResultView) -> Element<'a, Message> {
    let td = |content: String, width: f32, color: Color| say(theme, content, Fs::Xs, color).width(Length::Fixed(width));
    let eye = mouse_area(
        container(widgets::glyph(theme, Icon::Eye, 14.0, if r.tip.is_some() { tk::TEXT_2 } else { tk::faded(tk::MUTED) }))
            .width(22)
            .center_x(22),
    )
    .on_enter(Message::Tip(r.tip.is_some().then_some(i)))
    .on_exit(Message::Tip(None));
    let mut price = Row::new().spacing(5).align_y(Alignment::Center).push(dot(r.presence));
    price = price.push(say(theme, r.price.as_str(), Fs::Sm, tk::TEXT));
    if let Some(icon) = game_icon(theme, r.icon.as_deref(), 18.0) {
        price = price.push(icon);
    }
    price = price.push(say(theme, r.currency.as_str(), Fs::Xs, tk::TEXT_2));
    if r.instant {
        price = price.push(widgets::glyph(theme, Icon::Bolt, 11.0, tk::EDGE));
    }
    if r.count > 1 {
        price = price.push(say(theme, format!("×{}", r.count), Fs::Xs, tk::MUTED));
    }
    let opt = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    let mut line = Row::new().spacing(6).align_y(Alignment::Center).push(eye).push(price.width(Length::Fill));
    if result.gem_cols {
        line = line.push(td(opt(r.level), 34.0, tk::TEXT_2)).push(td(opt(r.quality), 30.0, tk::TEXT_2));
    }
    if result.dps_col {
        line = line.push(td(r.dps.clone().unwrap_or_default(), 50.0, tk::TEXT_2));
    }
    if result.ilvl_col {
        let ilvl = format!("{}{}", opt(r.ilvl), if r.corrupted { "*" } else { "" });
        line = line.push(td(ilvl, 40.0, if r.corrupted { tk::DANGER } else { tk::TEXT_2 }));
    }
    if result.seller_col {
        line = line.push(td(widgets::ellipsis(r.seller.as_deref().unwrap_or_default(), 14), 100.0, tk::TEXT_2));
    }
    line.push(td(r.ago.clone(), 84.0, tk::MUTED)).into()
}

// ───────────────────────── a prévia do anúncio ─────────────────────────

const fn tip_rarity_color(rarity: TipRarity) -> Color {
    match rarity {
        TipRarity::Normal => tk::TEXT,
        TipRarity::Magic => tk::BLUE,
        TipRarity::Rare => tk::EDGE,
        TipRarity::Unique => tk::COPPER_2,
        TipRarity::Gem => tk::OK,
        TipRarity::Currency => tk::MUTED,
    }
}

const fn kind_color(kind: TipKind) -> Color {
    match kind {
        TipKind::Implicit | TipKind::Explicit | TipKind::Crafted | TipKind::Enchant => tk::BLUE,
        TipKind::Fractured => tk::EDGE,
        TipKind::Desecrated => tk::OK,
        TipKind::Desc | TipKind::Flavour => tk::COPPER,
        TipKind::Req => tk::MUTED,
        TipKind::State => tk::DANGER,
        TipKind::Prop | TipKind::Socket | TipKind::Rune => tk::TEXT_2,
    }
}

/// A cor que o site deu ao valor: 1 aumentado, 4 fogo, 5 frio, 6 raio, 7 caos, 9 corrompido.
const fn tone_color(tone: i64) -> Option<Color> {
    match tone {
        1 => Some(tk::BLUE),
        4 | 9 => Some(tk::DANGER),
        5 => Some(tk::BLUE_2),
        6 => Some(tk::EDGE),
        7 => Some(tk::ROSE),
        _ => None,
    }
}

fn tip_line<'a, M: 'a>(theme: Theme, line: &'a TipLine) -> Element<'a, M> {
    let value = line.tone.and_then(tone_color).unwrap_or_else(|| kind_color(line.kind));
    let mut parts = Row::new().spacing(0);
    if let Some(label) = &line.label {
        if label.starts_with(' ') {
            parts = parts.push(say(theme, line.text.as_str(), Fs::Sm, value)).push(say(theme, label.as_str(), Fs::Sm, tk::MUTED));
        } else {
            parts = parts.push(say(theme, label.as_str(), Fs::Sm, tk::MUTED)).push(say(theme, line.text.as_str(), Fs::Sm, value));
        }
    } else {
        parts = parts.push(say(theme, line.text.as_str(), Fs::Sm, value));
    }
    if let Some(tier) = &line.tier {
        let color = if tier.starts_with('S') { tk::BLUE_2 } else { tk::ROSE };
        parts = parts.push(Space::new().width(6)).push(say(theme, tier.as_str(), Fs::Xs, color));
    }
    container(parts.wrap()).center_x(Length::Fill).into()
}

/// A prévia do item do anúncio, como o jogo mostra: nome, propriedades, modificadores e estados. Não recebe
/// clique.
pub fn tip<'a, M: 'a>(theme: Theme, item: &'a TipItem) -> Element<'a, M> {
    let color = tip_rarity_color(item.rarity);
    let title = item.title.iter().fold(Column::new().align_x(Alignment::Center).width(Length::Fill), |col, line| {
        col.push(text(line.as_str()).font(tk::title_font()).size(theme.fs(Fs::Md)).color(color))
    });
    let head = container(title).padding(Padding::from([6, 10])).width(Length::Fill).style(|_| container::Style {
        background: Some(tk::vertical(tk::FORGE_TOP, tk::BG_2)),
        ..Default::default()
    });
    let mut body = Column::new().spacing(5).padding(Padding::from([6, 8]));
    for (i, section) in item.sections.iter().enumerate() {
        if i > 0 {
            body = body.push(widgets::hairline(tk::LINE_2));
        }
        body = body.push(section.iter().fold(Column::new().spacing(1), |col, line| col.push(tip_line(theme, line))));
    }
    container(column![head, body])
        .clip(true)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::with_alpha(tk::BG, 0.98))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

/// A chave de cada chip, para quem monta texto fora do desenho.
pub const fn chip_label(key: Key) -> &'static str {
    key.label()
}

// ───────────────────────── a janela da prévia (no processo dos overlays) ─────────────────────────

/// A superfície da prévia do anúncio, ao lado da janela de preço. Como o [`super::popup::Popup`], devolve
/// passos e se testa sem Wayland.
///
/// **A superfície fica de pé enquanto a janela de preço estiver à vista**: passar o mouse de um olho para o
/// outro só troca o conteúdo e o lugar. Destruir e criar uma superfície a cada linha faria a placa de vídeo
/// esperar (o mesmo motivo do `Popup`). Sem linha sob o mouse, ela fica vazia e transparente, e nunca recebe
/// clique (nenhuma região é marcada).
#[cfg(target_os = "linux")]
pub(super) mod window {
    use iced::window;

    use gde_core::overlay::{Rect, Screen};

    use super::super::measure::Report;
    use super::super::stage::{size_of, Margins, Step};
    use super::{tip_rect, TIP_WIDTH};

    #[derive(Debug)]
    pub struct TipShown {
        pub id: window::Id,
        /// A linha cujo item está à vista. `None` = vazia.
        pub row: Option<usize>,
        /// De que retrato da janela de preço é a linha.
        pub serial: u64,
        pub rect: Rect,
        /// O topo da linha, em pixels a partir do topo da janela de preço.
        row_top: i32,
        pub settled: bool,
    }

    impl TipShown {
        fn margins(&self, screen: Screen) -> Margins {
            Margins { bottom: screen.bottom() - self.rect.bottom(), left: self.rect.x - screen.x }
        }

        /// A chave da medida: muda a cada linha, para a medida de outra não contar.
        pub fn key(&self) -> u64 {
            (self.serial << 16) | self.row.map_or(0, |row| row as u64 + 1)
        }
    }

    #[derive(Debug, Default)]
    pub struct TipWindow {
        pub shown: Option<TipShown>,
    }

    /// A largura da prévia nesta tela.
    pub fn width(zoom: f64) -> i32 {
        (TIP_WIDTH * zoom).round() as i32
    }

    impl TipWindow {
        pub fn at(&self, id: window::Id) -> Option<&TipShown> {
            self.shown.as_ref().filter(|shown| shown.id == id)
        }

        pub fn settling(&self) -> bool {
            self.shown.as_ref().is_some_and(|shown| shown.row.is_some() && !shown.settled)
        }

        /// O mouse entrou no olho de uma linha (`Some`) ou saiu (`None`).
        #[allow(clippy::too_many_arguments)]
        pub fn point(
            &mut self,
            row: Option<usize>,
            serial: u64,
            price: Rect,
            screen: Screen,
            zoom: f64,
            row_top: i32,
            monitor: &str,
        ) -> Vec<Step> {
            match (&mut self.shown, row) {
                (Some(shown), _) if shown.row == row && shown.serial == serial => Vec::new(),
                (Some(shown), _) => {
                    shown.row = row;
                    shown.serial = serial;
                    shown.row_top = row_top;
                    shown.settled = false;
                    Vec::new()
                }
                (None, None) => Vec::new(),
                (None, Some(_)) => {
                    let width = width(zoom);
                    let height = (200.0 * zoom).round() as i32;
                    let rect = tip_rect(price, screen, width, height, row_top);
                    let shown =
                        TipShown { id: window::Id::unique(), row, serial, rect, row_top, settled: false };
                    let step = Step::Open {
                        id: shown.id,
                        size: size_of(rect),
                        margins: shown.margins(screen),
                        monitor: monitor.to_owned(),
                        keyboard: false,
                    };
                    self.shown = Some(shown);
                    vec![step]
                }
            }
        }

        /// O conteúdo foi medido: a altura e o lugar seguem.
        pub fn measured(&mut self, id: window::Id, report: &Report, price: Rect, screen: Screen, zoom: f64) -> Vec<Step> {
            let Some(shown) = self.shown.as_mut().filter(|shown| shown.id == id) else { return Vec::new() };
            if report.key != shown.key() || shown.row.is_none() {
                return Vec::new();
            }
            let before = (shown.rect, shown.margins(screen));
            shown.rect = tip_rect(price, screen, width(zoom), report.pixels(zoom), shown.row_top);
            let mut steps = Vec::new();
            if before.1 != shown.margins(screen) {
                steps.push(Step::Move(shown.id, shown.margins(screen)));
            }
            if size_of(before.0) != size_of(shown.rect) {
                steps.push(Step::Size(shown.id, size_of(shown.rect)));
            }
            let window = (f64::from(report.window) * zoom).round() as i32;
            if (window - shown.rect.height).abs() <= 1 {
                shown.settled = true;
            }
            steps
        }

        pub fn give_up_settling(&mut self) {
            if let Some(shown) = &mut self.shown {
                shown.settled = true;
            }
        }

        pub fn hide(&mut self) -> Vec<Step> {
            self.shown.take().map(|shown| Step::Close(shown.id)).into_iter().collect()
        }

        pub fn closed(&mut self, id: window::Id) -> bool {
            let lost = self.at(id).is_some();
            if lost {
                self.shown = None;
            }
            lost
        }
    }

    #[cfg(test)]
    mod testes {
        use super::*;

        const TELA: Screen = Screen::new(1920, 1080);
        const JANELA: Rect = Rect { x: 1200, y: 6, width: 518, height: 900 };

        fn medida(key: u64, height: f32, window: f32) -> Report {
            Report { height, window, key, hits: Vec::new() }
        }

        /// Uma superfície só, do primeiro olho até a janela de preço fechar: trocar de linha não cria outra.
        #[test]
        fn a_previa_abre_uma_vez_e_troca_de_linha_na_mesma_superficie() {
            let mut tip = TipWindow::default();
            let passos = tip.point(Some(2), 3, JANELA, TELA, 0.9, 300, "DP-1");
            let [Step::Open { size, keyboard, monitor, .. }] = passos.as_slice() else { panic!("{passos:?}") };
            assert_eq!((size.0, *keyboard, monitor.as_str()), (342, false, "DP-1"));
            let id = tip.shown.as_ref().unwrap().id;
            assert!(tip.settling(), "escondida até medir");
            assert!(tip.point(Some(2), 3, JANELA, TELA, 0.9, 300, "DP-1").is_empty(), "a mesma linha");
            assert!(tip.point(None, 3, JANELA, TELA, 0.9, 300, "DP-1").is_empty(), "saiu: fica vazia");
            assert!(!tip.settling());
            assert!(tip.point(Some(5), 3, JANELA, TELA, 0.9, 500, "DP-1").is_empty(), "outra linha: nada novo");
            assert_eq!(tip.shown.as_ref().unwrap().id, id);

            // A medida de outra linha não conta; a desta acerta altura e lugar.
            assert!(tip.measured(id, &medida(1, 250.0, 222.0), JANELA, TELA, 0.9).is_empty());
            let key = tip.shown.as_ref().unwrap().key();
            let passos = tip.measured(id, &medida(key, 250.0, 222.0), JANELA, TELA, 0.9);
            assert!(passos.contains(&Step::Size(id, (342, 225))), "{passos:?}");
            assert!(tip.settling());
            assert!(tip.measured(id, &medida(key, 250.0, 250.0), JANELA, TELA, 0.9).is_empty());
            assert!(!tip.settling());
            let rect = tip.shown.as_ref().unwrap().rect;
            assert_eq!((rect.right(), rect.y), (1200 - 4, 6 + 500 - 8), "à esquerda da janela, na altura da linha");

            assert_eq!(tip.hide(), vec![Step::Close(id)]);
            assert!(!tip.closed(id), "o fechamento pedido não é perda");
        }

        #[test]
        fn sem_linha_nao_abre_nada() {
            let mut tip = TipWindow::default();
            assert!(tip.point(None, 1, JANELA, TELA, 1.0, 10, "").is_empty());
            assert!(tip.shown.is_none());
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    use gde_core::overlay::{Point, Screen};

    use crate::overlays::headless;

    const TELA: Screen = Screen::new(1920, 1080);

    /// Ao lado da janela de preço, do lado com espaço, alinhada à linha e dentro da tela.
    #[test]
    fn a_previa_fica_ao_lado_da_janela_e_dentro_da_tela() {
        // Janela à direita: a prévia vai à esquerda dela.
        let janela = Rect { x: 1200, y: 6, width: 518, height: 900 };
        let r = tip_rect(janela, TELA, 342, 300, 400);
        assert_eq!((r.x, r.y), (1200 - 342 - 4, 6 + 400 - 8));
        // Janela encostada na esquerda: a prévia vai à direita.
        let janela = Rect { x: 0, y: 6, width: 518, height: 900 };
        let r = tip_rect(janela, TELA, 342, 300, 400);
        assert_eq!(r.x, 518 + 4);
        // Linha lá embaixo: a prévia sobe para caber.
        let r = tip_rect(janela, TELA, 342, 300, 1000);
        assert_eq!(r.bottom(), 1080 - 6);
        // Mais alta que a tela: cortada.
        let r = tip_rect(janela, TELA, 342, 5000, 10);
        assert!(r.height <= 1080 - 12 && r.y >= 6);
    }

    fn quadro() -> PriceFrame {
        PriceFrame {
            serial: 3,
            lang: UiLang::PtBr,
            names: GameNames::Pt,
            motion: Motion::Off,
            spot: Spot { monitor: "DP-1".into(), screen: TELA, scale: 1.0, cursor: Point { x: 1500, y: 500 } },
            clicks_blocked: false,
            locked: false,
            view: PriceView {
                league: "Standard".into(),
                note: None,
                bad: false,
                plan: Some(PlanView {
                    title: "Pain Guardian".into(),
                    subtitle: "Sacramental Robe".into(),
                    rarity: "Rare".into(),
                    mode: Mode::Search,
                    icon: None,
                    reason: None,
                    category: "Categoria: Body Armour".into(),
                    can_toggle_base: true,
                    corrupted: Corrupted::Any,
                    flags: true,
                    rarity_filter: None,
                    no_mirrored: false,
                    no_sanctified: false,
                    chips: Vec::new(),
                    enabled_count: 1,
                    total_count: 1,
                    candidates: Vec::new(),
                    quality: None,
                    stats: vec![StatView {
                        index: 0,
                        text: "+46 to maximum Life".into(),
                        tag: "explícito".into(),
                        tier: Some(1),
                        enabled: true,
                        editable: true,
                        min: Some(41.0),
                        max: None,
                        pseudo: false,
                        hidden: false,
                    }],
                    hidden_count: 0,
                    show_hidden: false,
                    collapsed: false,
                    unmatched: 0,
                    listed: String::new(),
                    currency: String::new(),
                    listing: Listing::Securable,
                    dropdown: None,
                    reference: None,
                    aug: None,
                }),
                result: ResultView { total: 3, can_open_site: true, ilvl_col: true, ..Default::default() },
            },
        }
    }

    fn medida(frame: &PriceFrame) -> (f32, f32) {
        let zoom = frame.zoom() as f32;
        let width = Overlay::Price.width(frame.spot.screen, frame.spot.scale) as f32 / zoom;
        let theme = Theme::for_width(width).at(zoom);
        let report = headless::measured(view(theme, frame.dict(), Pace::STILL, frame), width);
        (width, report.height)
    }

    /// A janela inteira recebe clique: é para mexer nela.
    #[test]
    fn a_janela_inteira_recebe_clique() {
        let frame = quadro();
        let zoom = frame.zoom() as f32;
        let width = Overlay::Price.width(frame.spot.screen, frame.spot.scale) as f32 / zoom;
        let theme = Theme::for_width(width).at(zoom);
        let report = headless::measured(view(theme, frame.dict(), Pace::STILL, &frame), width);
        assert_eq!(report.hits.len(), 1, "{:?}", report.hits);
        let hit = report.hits[0];
        assert!((hit.width - width).abs() < 1.0 && (hit.height - report.height).abs() < 1.0, "{hit:?} × {report:?}");
    }

    /// Clicar em "Pesquisar" e no × manda o comando ao app.
    #[test]
    fn os_botoes_mandam_o_comando() {
        let frame = quadro();
        let (width, height) = medida(&frame);
        let zoom = frame.zoom() as f32;
        let theme = Theme::for_width(width).at(zoom);
        let mut achados = Vec::new();
        // Varre a janela inteira: cada botão responde com o seu comando.
        let mut y = 2.0;
        while y < height {
            let mut x = 2.0;
            while x < width {
                for message in headless::click(view(theme, frame.dict(), Pace::STILL, &frame), width, height, iced::Point::new(x, y)) {
                    if let Message::Command(command) = message {
                        if !achados.contains(&command) {
                            achados.push(command);
                        }
                    }
                }
                x += 12.0;
            }
            y += 7.0;
        }
        for esperado in [
            PriceCommand::Close,
            PriceCommand::Search,
            PriceCommand::OpenSite,
            PriceCommand::ByBase,
            PriceCommand::Corrupted,
            PriceCommand::Rarity,
            PriceCommand::NoMirrored,
            PriceCommand::ToggleStat(0),
            PriceCommand::Nudge(Target::StatMin(0), 1),
            PriceCommand::Nudge(Target::StatMin(0), -1),
            PriceCommand::Drop(Dropdown::Listing),
        ] {
            assert!(achados.contains(&esperado), "{esperado:?} não respondeu: {achados:?}");
        }
    }

    /// Muito conteúdo (20 anúncios, tudo aberto) não passa da tela: o corpo rola por dentro.
    #[test]
    fn nunca_passa_da_altura_da_tela() {
        let mut frame = quadro();
        let linha = RowView {
            price: "40".into(),
            currency: "Exalted Orb".into(),
            icon: Some("icons/ninja/currency-exalted.webp".into()),
            presence: Presence::Online,
            instant: true,
            count: 1,
            level: None,
            quality: None,
            dps: None,
            ilvl: Some(80),
            corrupted: false,
            seller: Some("Exilado".into()),
            ago: "há 2 h".into(),
            tip: None,
        };
        frame.view.result.rows = vec![linha; 20];
        frame.view.result.seller_col = true;
        if let Some(plan) = &mut frame.view.plan {
            plan.stats = (0..30).map(|i| StatView { index: i, ..plan.stats[0].clone() }).collect();
        }
        for screen in [TELA, Screen::new(2560, 1440), Screen::new(1280, 720)] {
            frame.spot.screen = screen;
            let (_, height) = medida(&frame);
            let pixels = f64::from(height) * frame.zoom();
            assert!(pixels <= f64::from(screen.height - 12) + 1.0, "{}p: {pixels}", screen.height);
        }
    }
}
