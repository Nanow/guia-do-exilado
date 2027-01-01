//! A janela de checagem de preço e a prévia do anúncio — porte de `price-check.component.html` e de
//! `price-tip.component.ts`.
//!
//! Como os outros overlays, não tem regra nenhuma: recebe o [`PriceFrame`] pronto da janela principal (que é
//! quem guarda o estado e fala com a rede, em `crate::price`) e devolve o que o jogador clicou como
//! [`PriceCommand`]. A única coisa resolvida aqui dentro é a **prévia**: passar o mouse no olho de uma linha
//! mostra o item ao lado da janela, sem ida e volta até o app (o item de cada linha já vem no retrato).
//!
//! **O teclado é do jogo.** Os números se mudam com a roda do mouse e com os botões − e +, e o botão direito apaga o
//! valor. Na janela "sem fechar sozinha" (`Ctrl+Alt+D`) um clique no número abre o campo para digitar, e **só
//! enquanto ele está aberto** as teclas de um número vêm para cá: no Wayland a superfície pede o teclado ao compositor
//! ([`Step::Keyboard`](super::stage::Step)); no Windows a janela continua sem foco, e as teclas chegam ao app como
//! atalhos (`Platform::set_typing_keys`). Quem guarda o que foi digitado é o app. Fechar é pelo ×, pelo atalho de novo
//! ou, no modo comum, afastando o mouse.

use serde::{Deserialize, Serialize};

use gde_core::config::{GameNames, Listing, Motion};
use gde_core::overlay::{Overlay, Rect};
use gde_core::price::{Corrupted, RarityOption};
use gde_core::price::check::{Confidence, NumKey, Presence};
use gde_core::price::tip::TipItem;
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

/// Uma tecla do campo de número. **Só estas são olhadas**, e só com o campo aberto.
///
/// Chegam de dois jeitos: pela janela de preço, que pega o teclado enquanto o campo está aberto (Wayland), ou do app,
/// como atalho, onde o jogo fica na frente (Windows: [`gde_platform::TypingKey`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypeKey {
    /// 0 a 9.
    Digit(u8),
    /// A vírgula ou o ponto.
    Decimal,
    Minus,
    Backspace,
    Enter,
    Escape,
}

impl From<gde_platform::TypingKey> for TypeKey {
    fn from(key: gde_platform::TypingKey) -> Self {
        use gde_platform::TypingKey;
        match key {
            TypingKey::Digit(digit) => Self::Digit(digit),
            TypingKey::Decimal => Self::Decimal,
            TypingKey::Minus => Self::Minus,
            TypingKey::Backspace => Self::Backspace,
            TypingKey::Enter => Self::Enter,
            TypingKey::Escape => Self::Escape,
        }
    }
}

impl TypeKey {
    /// A tecla, se for uma das do campo. O número sai da tecla **física** (num teclado francês a fileira de cima
    /// escreve `&é"'` sem o Shift); a vírgula, o ponto e o menos, do caractere, que muda de lugar de um teclado para
    /// outro.
    pub fn of(
        key: &iced::keyboard::Key,
        physical: iced::keyboard::key::Physical,
        modifiers: iced::keyboard::Modifiers,
    ) -> Option<Self> {
        use iced::keyboard::key::{Code, Named, Physical};
        use iced::keyboard::Key;
        // Com Ctrl, Alt ou Super é outro atalho, e não um número.
        if modifiers.control() || modifiers.alt() || modifiers.logo() {
            return None;
        }
        match key {
            Key::Named(Named::Escape) => return Some(Self::Escape),
            Key::Named(Named::Enter) => return Some(Self::Enter),
            Key::Named(Named::Backspace) => return Some(Self::Backspace),
            _ => {}
        }
        if let Physical::Code(code) = physical {
            let digit = match code {
                Code::Digit0 | Code::Numpad0 => Some(0),
                Code::Digit1 | Code::Numpad1 => Some(1),
                Code::Digit2 | Code::Numpad2 => Some(2),
                Code::Digit3 | Code::Numpad3 => Some(3),
                Code::Digit4 | Code::Numpad4 => Some(4),
                Code::Digit5 | Code::Numpad5 => Some(5),
                Code::Digit6 | Code::Numpad6 => Some(6),
                Code::Digit7 | Code::Numpad7 => Some(7),
                Code::Digit8 | Code::Numpad8 => Some(8),
                Code::Digit9 | Code::Numpad9 => Some(9),
                Code::NumpadDecimal | Code::NumpadComma => return Some(Self::Decimal),
                Code::NumpadSubtract => return Some(Self::Minus),
                _ => None,
            };
            // Com ou sem o Shift: no teclado francês é com ele que a fileira de cima escreve os números.
            if let Some(digit) = digit {
                return Some(Self::Digit(digit));
            }
        }
        match key {
            Key::Character(c) if c.as_str() == "," || c.as_str() == "." => Some(Self::Decimal),
            Key::Character(c) if c.as_str() == "-" => Some(Self::Minus),
            _ => None,
        }
    }

    /// Segurar esta tecla repete? Só o Backspace.
    pub const fn repeats(self) -> bool {
        matches!(self, Self::Backspace)
    }
}

/// O campo de número aberto para digitar: qual é e o que já foi digitado, pronto para aparecer (com a vírgula do idioma
/// da interface).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypingView {
    pub target: Target,
    pub text: String,
    /// Recém-aberto: o texto é o valor de antes, e a primeira tecla o substitui.
    pub fresh: bool,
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
    /// Abre o campo deste número para digitar (clique esquerdo, só na janela "sem fechar sozinha").
    Edit(Target),
    /// Uma tecla do campo aberto.
    Type(TypeKey),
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
    /// Um clique no card do PoB2, que mora nesta janela.
    Pob(crate::overlays::pob_card::PobCommand),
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
    /// Esta linha abre um grupo (Prefixos, Sufixos, Implícitos…): o título vai antes dela.
    pub head: Option<GroupHead>,
    /// Mesma linha de modificador que a de cima (um híbrido): sem o fio entre as duas.
    pub joined: bool,
}

/// O título de um grupo de modificadores, com a contagem quando o grupo tem limite ("3 de 3").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupHead {
    pub title: String,
    pub count: String,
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
    /// O valor na moeda que se lê melhor, com o nome e o ícone dela (só nos únicos, para o cartão em destaque).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub money: Option<MoneyView>,
    /// "~22 à venda": quantos anúncios o poe.ninja viu (só nos únicos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub listings: Option<String>,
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
    /// O número da coluna do nível: o nível do item ou, na tábua, as utilizações que restam.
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

/// Um valor já escrito na moeda que se lê melhor: a quantia, o nome oficial da moeda (no idioma do jogo) e o ícone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MoneyView {
    pub amount: String,
    pub currency: String,
    /// O caminho do ícone embutido, quando o app tem o dela.
    pub icon: Option<String>,
}

/// A estimativa dos raros, já escrita.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EstimateView {
    pub mid: MoneyView,
    pub low: MoneyView,
    pub high: MoneyView,
    /// Onde o meio fica entre o menor e o maior, de 0 a 1: o ponto do traço da faixa.
    pub at: f32,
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
    /// O caminho da figura do item, quando o app tem a dele: no câmbio, a do item; na busca, a do único, da gema ou
    /// da base.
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
    /// Os únicos possíveis: o nome em inglês (o que volta no comando e vai para o site) e o que aparece (com o preço
    /// do poe.ninja, quando ele tem).
    pub candidates: Vec<(String, String)>,
    /// O Ctrl+Alt+D num único: só o preço do poe.ninja, sem os filtros nem os anúncios (o "Pesquisar" busca no site).
    #[serde(default)]
    pub quick: bool,
    /// O preço do poe.ninja está a caminho.
    #[serde(default)]
    pub ninja_wait: bool,
    /// Um aviso sobre o preço do poe.ninja (não tinha o único, não respondeu, o item é corrompido), já traduzido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ninja_note: Option<String>,
    /// A janela desligou filtros ao abrir, para a busca caber no limite do site para quem busca sem login: quantos, já
    /// traduzido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fit_note: Option<String>,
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
    /// O campo de número aberto para digitar.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub typing: Option<TypingView>,
}

/// O resultado da busca.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ResultView {
    pub total: u64,
    pub busy: bool,
    /// O jogador mexeu num filtro depois da última busca: o botão chama.
    pub dirty: bool,
    pub error: Option<String>,
    /// Os filtros marcados passam do limite do site para quem busca sem login, e a busca não sai: o aviso curto (ao
    /// lado do botão) e a frase inteira, já traduzidos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<(String, String)>,
    pub can_open_site: bool,
    pub estimate: Option<EstimateView>,
    /// O menor e a mediana, já escritos.
    pub summary: Option<(String, String)>,
    pub rows: Vec<RowView>,
    pub gem_cols: bool,
    pub dps_col: bool,
    pub ilvl_col: bool,
    /// A coluna do nível mostra as utilizações (a busca é de tábua): muda o título dela.
    pub uses_col: bool,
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
    /// O card do comparador com o PoB2: com ele, a janela mostra o card e não a checagem de preço (os dois nunca
    /// aparecem juntos).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pob: Option<Box<crate::overlays::pob_card::CardView>>,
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

/// A largura da prévia antes do zoom (380 no app em Electron).
pub const TIP_WIDTH: f64 = 380.0;

// ───────────────────────── o desenho ─────────────────────────

use iced::alignment::{Horizontal, Vertical};
use iced::border::Radius;
use iced::widget::text::Span;
use iced::widget::{button, column, container, image, mouse_area, rich_text, row, span, text, Column, Row, Space};
use iced::{mouse, Alignment, Background, Border, Color, Element, Font, Length, Padding, Shadow, Vector};

use gde_core::price::check::NumKey as Key;
use gde_core::price::tip::{TipKind, TipLine, TipRarity};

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

/// A barra de baixo (a contagem, o Trade e o Pesquisar) tem altura fixa: é ela que a conta da altura do corpo
/// desconta, para a barra ficar sempre à vista.
const FOOT: f32 = 54.0;

/// A altura das caixas de número.
const FIELD: f32 = 26.0;

/// A largura das caixas de número dos modificadores (e dos rótulos `mín`/`máx` em cima delas).
const STAT_FIELD: f32 = 64.0;

/// As colunas da tabela que levam o nome do site por extenso ("Nível do Item", "Qualidade"): a largura do nome.
const LEVEL_COL: f32 = 44.0;
const QUALITY_COL: f32 = 66.0;
const ILVL_COL: f32 = 92.0;

/// A largura do número do preço nos anúncios: a de 4 caracteres ("1,25"), crescendo com o preço mais longo da lista
/// ("12.500"), igual em todas as linhas para a coluna continuar alinhada. Sem isto, o número longo passava por cima
/// do ponto de presença (o `upstream` corrigiu o mesmo na versão dele).
const PRICE_COL: f32 = 40.0;
const PRICE_CHAR: f32 = 7.5;

fn price_col(result: &ResultView) -> f32 {
    let longest = result.rows.iter().map(|r| r.price.chars().count()).max().unwrap_or(0);
    PRICE_COL.max(longest as f32 * PRICE_CHAR)
}

/// Um texto da janela.
fn say<'a>(theme: Theme, content: impl text::IntoFragment<'a>, size: Fs, color: Color) -> text::Text<'a> {
    text(content).font(tk::body_font()).size(theme.fs(size)).color(color)
}

/// A mesma cor, apagada: o que é de antes da última mudança de filtro.
fn dim(color: Color, stale: bool) -> Color {
    if stale { tk::with_alpha(color, color.a * 0.45) } else { color }
}

/// Um rótulo de seção: versal espaçada, na cor da marca.
fn caption<'a>(theme: Theme, label: &str) -> Element<'a, Message> {
    text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::COPPER).into()
}

/// A cor do nome do item pela raridade (as do jogo, nos tokens do design system).
pub(crate) fn rarity_color(rarity: &str) -> Color {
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

/// Uma bolinha de cor: a do vendedor (online, ausente, fora), a da confiança e as da legenda.
fn dot<'a>(color: Color) -> Element<'a, Message> {
    container(Space::new().width(7).height(7))
        .style(move |_| container::Style {
            background: Some(Background::Color(color)),
            border: Border { radius: Radius::new(999.0), ..Default::default() },
            ..Default::default()
        })
        .into()
}

/// O ícone de uma moeda, ou a figura do item (do câmbio ou da busca), embutido no executável. Nada quando o app não
/// tem o dele: o nome escrito ao lado já basta.
fn game_icon<'a>(theme: Theme, path: Option<&str>, side: f32) -> Option<Element<'a, Message>> {
    coin(theme, path, side, false)
}

/// O mesmo ícone, apagado quando o valor é de antes da última mudança de filtro.
fn coin<'a>(theme: Theme, path: Option<&str>, side: f32, stale: bool) -> Option<Element<'a, Message>> {
    let handle = crate::game_icons::by_path(path?)?;
    let side = theme.px(side);
    let opacity: f32 = if stale { 0.45 } else { 1.0 };
    Some(image(handle).width(Length::Fixed(side)).height(Length::Fixed(side)).opacity(opacity).into())
}

/// A pele das pílulas (filtros e listas): acesa em cobre quando `on`.
fn pill_skin(on: bool, status: button::Status) -> button::Style {
    let touch = Touch::of(status);
    let edge = if on {
        tk::COPPER
    } else if touch.lit() {
        tk::COPPER_DIM
    } else {
        tk::LINE_2
    };
    button::Style {
        background: Some(Background::Color(match touch {
            Touch::Hover => tk::with_alpha(tk::COPPER, 0.14),
            Touch::Down => tk::SINK,
            _ if on => tk::with_alpha(tk::COPPER, 0.10),
            _ => tk::with_alpha(Color::WHITE, 0.02),
        })),
        border: Border { color: edge, width: 1.0, radius: Radius::new(999.0) },
        text_color: if on { tk::COPPER_2 } else { tk::TEXT_2 },
        ..Default::default()
    }
}

/// Um botão pequeno de texto, em pílula, aceso quando `on`.
fn tag_btn<'a>(theme: Theme, label: String, on: bool, message: Option<Message>) -> Element<'a, Message> {
    let color = if on { tk::COPPER_2 } else { tk::TEXT_2 };
    button(say(theme, label, Fs::Sm, color))
        .padding(Padding::from([4, 11]))
        .on_press_maybe(message)
        .style(move |_, status| pill_skin(on, status))
        .into()
}

/// A pílula que abre uma das listas, com a seta.
fn drop_btn<'a>(theme: Theme, label: String, open: bool, which: Dropdown) -> Element<'a, Message> {
    let color = if open { tk::COPPER_2 } else { tk::TEXT_2 };
    let arrow = if open { Icon::ChevronUp } else { Icon::ChevronDown };
    let face = row![say(theme, label, Fs::Sm, color), widgets::glyph(theme, arrow, 11.0, color)]
        .spacing(4)
        .align_y(Alignment::Center);
    button(face)
        .padding(Padding::from([4, 10]))
        .on_press(go(PriceCommand::Drop(which)))
        .style(move |_, status| pill_skin(open, status))
        .into()
}

/// Um botão quadradinho (−, +), dentro da caixa do número.
fn tiny<'a>(theme: Theme, icon: Icon, message: Message) -> Element<'a, Message> {
    widgets::ghost_btn(theme, icon, 10.0, iced::Size::new(18.0, 24.0), tk::COPPER_2, Some(message))
}

/// Como um número aparece: na caixa (filtro ligado) ou solto (filtro desligado; a roda continua mexendo nele).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Face {
    Boxed,
    Loose,
}

/// O campo de número da janela: se um clique o abre para digitar (só na janela "sem fechar sozinha", e onde o teclado
/// chega a ela) e qual está aberto.
#[derive(Debug, Clone, Copy)]
struct Keys<'a> {
    can: bool,
    open: Option<&'a TypingView>,
}

impl Keys<'_> {
    /// O campo deste número, se for ele o aberto.
    fn at(&self, target: Target) -> Option<&TypingView> {
        self.open.filter(|typing| typing.target == target)
    }
}

/// A altura do cursor do campo aberto, em fração da caixa.
const CARET: f32 = 0.55;

/// O campo aberto: o que foi digitado e o cursor, na caixa acesa em cobre. Recém-aberto, o valor de antes aparece
/// marcado: a primeira tecla o substitui. Sem piscar: por cima do jogo, só acontecimento.
fn typing_cell<'a>(theme: Theme, typing: &TypingView, width: f32) -> Element<'a, Message> {
    let caret = container(Space::new().width(Length::Fixed(1.0)).height(Length::Fixed(FIELD * CARET))).style(|_| {
        container::Style { background: Some(Background::Color(tk::COPPER_2)), ..Default::default() }
    });
    let mut line = Row::new().spacing(1).align_y(Alignment::Center);
    if !typing.text.is_empty() {
        let shown = say(theme, typing.text.clone(), Fs::Sm, tk::TEXT);
        line = line.push(if typing.fresh {
            container(shown).padding(Padding::from([0, 2])).style(|_| container::Style {
                background: Some(Background::Color(tk::with_alpha(tk::COPPER, 0.35))),
                border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                ..Default::default()
            })
        } else {
            container(shown)
        });
    }
    let cell = container(line.push(caret))
        .width(Length::Fixed(width))
        .height(Length::Fixed(FIELD))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::BG)),
            border: Border { color: tk::COPPER_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        });
    cell.into()
}

/// Um número editável: a roda muda de um em um e o botão direito apaga. Na caixa, o − e o + só aparecem com o mouse em
/// cima: parada, a janela mostra só o valor. Onde dá ([`Keys::can`]), o clique abre o campo para digitar.
#[expect(clippy::too_many_arguments, reason = "o valor, o vazio, a largura e a aparência mudam de um número para outro")]
fn num<'a>(
    theme: Theme,
    dict: Dictionary,
    value: Option<f64>,
    target: Target,
    empty: String,
    width: f32,
    face: Face,
    keys: Keys<'_>,
) -> Element<'a, Message> {
    let wheel = |cell: Element<'a, Message>| {
        let area = mouse_area(cell)
            .on_scroll(move |delta| {
                let y = match delta {
                    mouse::ScrollDelta::Lines { y, .. } | mouse::ScrollDelta::Pixels { y, .. } => y,
                };
                go(PriceCommand::Nudge(target, if y > 0.0 { 1 } else { -1 }))
            })
            .on_right_press(go(PriceCommand::Clear(target)));
        if keys.can {
            area.on_press(go(PriceCommand::Edit(target))).interaction(mouse::Interaction::Text)
        } else {
            area.interaction(mouse::Interaction::ResizingVertically)
        }
    };
    if let Some(typing) = keys.at(target) {
        return wheel(typing_cell(theme, typing, width)).into();
    }
    let boxed = face == Face::Boxed;
    let shown = match value {
        Some(v) => {
            let ink = if boxed { tk::TEXT } else { tk::MUTED };
            say(theme, gde_core::price::check::num(v, dict.lang()), Fs::Sm, ink)
        }
        None => say(theme, empty, Fs::Sm, tk::MUTED),
    };
    let cell = container(shown)
        .width(Length::Fixed(width))
        .height(Length::Fixed(FIELD))
        .align_x(Horizontal::Center)
        .align_y(Vertical::Center)
        .style(move |_| container::Style {
            background: boxed.then_some(Background::Color(tk::BG)),
            border: Border {
                color: if boxed { tk::LINE_2 } else { Color::TRANSPARENT },
                width: 1.0,
                radius: Radius::new(tk::RADIUS_SM),
            },
            ..Default::default()
        });
    let wheel = wheel(cell.into());
    if !boxed {
        return wheel.into();
    }
    let steps = container(
        row![
            tiny(theme, Icon::Minus, go(PriceCommand::Nudge(target, -1))),
            Space::new().width(Length::Fill),
            tiny(theme, Icon::Plus, go(PriceCommand::Nudge(target, 1))),
        ]
        .align_y(Alignment::Center),
    )
    .width(Length::Fixed(width))
    .height(Length::Fixed(FIELD))
    .align_y(Vertical::Center)
    .style(|_| container::Style {
        border: Border { color: tk::COPPER, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
        ..Default::default()
    });
    iced::widget::hover(wheel, steps)
}

/// A janela de preço. A altura é a do conteúdo, e ela inteira recebe clique. `keys`: o teclado chega a esta janela
/// enquanto um campo de número está aberto (no Wayland, pela própria superfície; no Windows, como atalhos). Onde não
/// chega (o X11), o clique no número não abre campo nenhum.
pub fn view<'a>(theme: Theme, dict: Dictionary, pace: Pace, frame: &'a PriceFrame, keys: bool) -> Element<'a, Message> {
    if let Some(card) = &frame.pob {
        return crate::overlays::pob_card::view(theme, pace, frame, card);
    }
    let v = &frame.view;
    let mut body = Column::new().spacing(14).push(head(theme, dict, frame));
    if let Some(note) = &v.note {
        body = body.push(say(theme, note.as_str(), Fs::Sm, if v.bad { tk::DANGER } else { tk::MUTED }));
    }
    if let Some(plan) = &v.plan {
        if let Some(card) = answer(theme, dict, &v.result) {
            body = body.push(card);
        }
        let keys = Keys { can: keys && frame.locked && !frame.clicks_blocked, open: plan.typing.as_ref() };
        body = match plan.mode {
            Mode::Bulk => body.push(bulk_head(theme, dict, plan)),
            Mode::Search if plan.quick => body.push(quick(theme, dict, plan)),
            Mode::Search => body.push(filters(theme, dict, plan, keys)),
        };
        if !plan.quick {
            body = body.push(results(theme, dict, plan, &v.result));
        }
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
    // roda, e a barra de baixo fica presa, sempre à vista. A janela nunca é mais alta que a tela menos a folga.
    let room = (f64::from(frame.spot.screen.height - 12) / frame.zoom()) as f32 - 8.0;
    let foot = v.plan.as_ref().map(|plan| footer(theme, dict, plan, &v.result));
    let reserved = if foot.is_some() { FOOT + 1.0 } else { 0.0 };
    let body = iced::widget::scrollable(
        container(body).padding(Padding { top: 8.0, right: 16.0, bottom: 14.0, left: 16.0 }),
    )
    .direction(widgets::slim_bar())
    .style(widgets::slim_rail);
    let mut card = column![
        ornaments::sweep(pace, motion::key(frame.serial), 2.0),
        container(body).max_height((room - reserved).max(80.0)),
    ];
    if let Some(foot) = foot {
        card = card.push(foot);
    }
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

/// A figura do item (na busca; no câmbio ela vai ao lado da dica), a liga, o nome do item na cor da raridade e a
/// base; o alfinete (aberta sem fechar sozinha) e o ×.
fn head<'a>(theme: Theme, dict: Dictionary, frame: &'a PriceFrame) -> Element<'a, Message> {
    let league = if frame.view.league.is_empty() { dict.t("price.title") } else { frame.view.league.clone() };
    let mut info = Column::new().spacing(1).width(Length::Fill).push(
        row![widgets::glyph(theme, Icon::Coins, 14.0, tk::COPPER), widgets::eyebrow(theme, &league)]
            .spacing(6)
            .align_y(Alignment::Center),
    );
    if let Some(plan) = &frame.view.plan {
        info = info.push(
            text(plan.title.as_str())
                .font(tk::title_font())
                .size(theme.fs(Fs::Xl))
                .color(rarity_color(&plan.rarity)),
        );
        if !plan.subtitle.is_empty() {
            info = info.push(say(theme, plan.subtitle.as_str(), Fs::Md, tk::MUTED));
        }
    }
    let figure = frame
        .view
        .plan
        .as_ref()
        .filter(|plan| plan.mode == Mode::Search)
        .and_then(|plan| game_icon(theme, plan.icon.as_deref(), 52.0));
    let mut item = Row::new().spacing(10).align_y(Alignment::Center).width(Length::Fill);
    if let Some(figure) = figure {
        item = item.push(figure);
    }
    let mut line = Row::new().spacing(6).align_y(Alignment::Start).push(item.push(info));
    if frame.locked {
        line = line.push(container(widgets::glyph(theme, Icon::Pin, 14.0, tk::MUTED)).padding([8, 0]));
    }
    line.push(widgets::ghost_btn(
        theme,
        Icon::Hide,
        15.0,
        iced::Size::new(30.0, 30.0),
        tk::TEXT_2,
        Some(go(PriceCommand::Close)),
    ))
    .into()
}

// ── a resposta: a estimativa (ou o menor e a mediana) ──

/// O cartão de cima: o preço grande, a faixa e a confiança. Depois de mexer num filtro, ele apaga e avisa até a
/// próxima busca.
fn answer<'a>(theme: Theme, dict: Dictionary, result: &'a ResultView) -> Option<Element<'a, Message>> {
    let stale = result.dirty;
    let content: Element<'a, Message> = if let Some(e) = &result.estimate {
        let tone = match e.level {
            Confidence::High => tk::OK,
            Confidence::Mid => tk::EDGE,
            Confidence::Low => tk::WARN,
        };
        let mut top = Row::new()
            .spacing(8)
            .align_y(Alignment::Center)
            .push(caption(theme, &dict.t("price.estimate")))
            .push(Space::new().width(Length::Fill));
        top = if stale {
            top.push(say(theme, dict.t("price.stale"), Fs::Sm, tk::WARN))
        } else {
            top.push(dot(tone)).push(say(theme, dict.t(e.level.key()), Fs::Sm, tone))
        };
        let mut price = Row::new().spacing(10).align_y(Alignment::Center).push(
            text(e.mid.amount.as_str()).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(dim(tk::TITLE, stale)),
        );
        if let Some(icon) = coin(theme, e.mid.icon.as_deref(), 26.0, stale) {
            price = price.push(icon);
        }
        price = price
            .push(say(theme, e.mid.currency.as_str(), Fs::Md, dim(tk::TEXT_2, stale)))
            .push(Space::new().width(Length::Fill))
            .push(range(theme, e, stale));
        column![top, price].spacing(4).into()
    } else if let Some((low, median)) = &result.summary {
        row![
            caption(theme, &dict.t("price.low")),
            say(theme, low.as_str(), Fs::Lg, dim(tk::TEXT, stale)),
            Space::new().width(16),
            caption(theme, &dict.t("price.median")),
            say(theme, median.as_str(), Fs::Lg, dim(tk::TEXT, stale)),
        ]
        .spacing(8)
        .align_y(Alignment::Center)
        .into()
    } else {
        return None;
    };
    let card = container(content).width(Length::Fill).padding(Padding::from([10, 14])).style(move |_| container::Style {
        background: Some(Background::Color(tk::PANEL_2)),
        border: Border {
            color: if stale { tk::COPPER_DIM } else { tk::LINE_2 },
            width: 1.0,
            radius: Radius::new(tk::RADIUS),
        },
        ..Default::default()
    });
    Some(card.into())
}

/// A faixa dos anúncios: o menor, um traço com o ponto da estimativa, e o maior.
fn range<'a>(theme: Theme, e: &'a EstimateView, stale: bool) -> Element<'a, Message> {
    let ink = dim(tk::TEXT_2, stale);
    let end = |money: &'a MoneyView| -> Element<'a, Message> {
        let mut part = Row::new().spacing(4).align_y(Alignment::Center).push(say(theme, money.amount.as_str(), Fs::Sm, ink));
        part = match coin(theme, money.icon.as_deref(), 18.0, stale) {
            Some(icon) => part.push(icon),
            None => part.push(say(theme, money.currency.as_str(), Fs::Xs, ink)),
        };
        part.into()
    };
    row![
        end(&e.low),
        iced::widget::canvas(Track { at: e.at, stale }).width(Length::Fixed(90.0)).height(Length::Fixed(11.0)),
        end(&e.high),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

/// O traço da faixa: a parte até a estimativa em cobre apagado, e o ponto nela.
struct Track {
    at: f32,
    stale: bool,
}

impl<M> iced::widget::canvas::Program<M> for Track {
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
        let (w, h) = (bounds.width, bounds.height);
        let r = (h / 2.0).min(5.5);
        let y = h / 2.0;
        let x = r + (w - 2.0 * r) * self.at.clamp(0.0, 1.0);
        let line = iced::Size::new(w - 2.0 * r, 3.0);
        frame.fill_rectangle(iced::Point::new(r, y - 1.5), line, dim(tk::LINE_2, self.stale));
        frame.fill_rectangle(iced::Point::new(r, y - 1.5), iced::Size::new(x - r, 3.0), dim(tk::COPPER_DIM, self.stale));
        let point = Path::circle(iced::Point::new(x, y), r - 1.0);
        frame.fill(&point, dim(tk::COPPER_2, self.stale));
        frame.stroke(&point, Stroke::default().with_color(tk::PANEL_2).with_width(2.0));
        vec![frame.into_geometry()]
    }
}

// ── o câmbio ──

fn bulk_head<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let mut hint = Row::new().spacing(8).align_y(Alignment::Center);
    if let Some(icon) = game_icon(theme, plan.icon.as_deref(), 28.0) {
        hint = hint.push(icon);
    }
    let mut col = Column::new().spacing(6).push(hint.push(say(theme, dict.t("price.bulkHint"), Fs::Sm, tk::MUTED)));
    let Some(reference) = &plan.reference else { return col.into() };
    col = col.push(ninja_line(theme, reference));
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

/// A cor da variação dos 7 dias: subiu, desceu ou ficou.
fn change_color(change: Option<f64>) -> Color {
    match change {
        Some(c) if c > 0.0 => tk::OK,
        Some(c) if c < 0.0 => tk::DANGER,
        _ => tk::MUTED,
    }
}

/// A linha do poe.ninja: o valor, a pilha, quantos à venda, o mini-gráfico e a variação. Com a página conhecida, o
/// clique a abre. No câmbio e, nos únicos, em cima dos filtros do Ctrl+D.
fn ninja_line<'a>(theme: Theme, reference: &'a RefView) -> Element<'a, Message> {
    let mut line = Row::new().spacing(10).align_y(Alignment::Center);
    line = line.push(say(theme, "poe.ninja", Fs::Xs, tk::MUTED));
    line = line.push(text(reference.value.as_str()).font(tk::title_font()).size(theme.fs(Fs::Md)).color(tk::TEXT));
    if let Some(stack) = &reference.stack {
        line = line.push(say(theme, stack.as_str(), Fs::Sm, tk::TEXT_2));
    }
    if let Some(listings) = &reference.listings {
        line = line.push(say(theme, listings.as_str(), Fs::Sm, tk::TEXT_2));
    }
    let color = change_color(reference.change);
    if !reference.spark.is_empty() {
        line = line.push(spark(&reference.spark, color));
    }
    if !reference.change_text.is_empty() {
        line = line.push(say(theme, reference.change_text.as_str(), Fs::Sm, color));
    }
    let face = container(line).padding(Padding::from([4, 10])).width(Length::Fill);
    button(face)
        .padding(0)
        .on_press_maybe(reference.has_url.then(|| go(PriceCommand::OpenNinja)))
        .style(|_, status| button::Style {
            background: Some(Background::Color(widgets::veil(Touch::of(status), 0.05))),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
            ..Default::default()
        })
        .into()
}

// ── o único pelo poe.ninja (Ctrl+Alt+D) ──

/// O Ctrl+Alt+D num único: o preço do poe.ninja em destaque, sem os filtros nem os anúncios. No não identificado, os
/// únicos possíveis, cada um com o preço dele; escolher um mostra o cartão dele.
fn quick<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let mut col = Column::new().spacing(10);
    if let Some(reason) = &plan.reason {
        col = col.push(say(theme, reason.as_str(), Fs::Sm, tk::MUTED));
    }
    if !plan.candidates.is_empty() {
        col = col.push(candidates(theme, dict, plan));
    }
    if let Some(reference) = &plan.reference {
        col = col.push(ninja_card(theme, reference));
    } else if plan.ninja_wait {
        col = col.push(say(theme, dict.t("price.ninjaLoading"), Fs::Sm, tk::MUTED));
    }
    if let Some(note) = &plan.ninja_note {
        col = col.push(say(theme, note.as_str(), Fs::Xs, tk::WARN));
    }
    col.push(say(theme, dict.t("price.ninjaHint"), Fs::Xs, tk::MUTED)).into()
}

/// O preço do poe.ninja no lugar da estimativa: a quantia grande com a moeda, quantos à venda, o mini-gráfico e a
/// variação dos 7 dias. Com a página conhecida, o clique a abre.
fn ninja_card<'a>(theme: Theme, reference: &'a RefView) -> Element<'a, Message> {
    let mut top = Row::new()
        .spacing(8)
        .align_y(Alignment::Center)
        .push(caption(theme, "poe.ninja"))
        .push(Space::new().width(Length::Fill));
    if let Some(listings) = &reference.listings {
        top = top.push(say(theme, listings.as_str(), Fs::Sm, tk::TEXT_2));
    }
    let amount = reference.money.as_ref().map_or(reference.value.as_str(), |money| money.amount.as_str());
    let mut price = Row::new()
        .spacing(10)
        .align_y(Alignment::Center)
        .push(text(amount).font(tk::title_font()).size(theme.fs(Fs::X2l)).color(tk::TITLE));
    if let Some(money) = &reference.money {
        if let Some(icon) = coin(theme, money.icon.as_deref(), 26.0, false) {
            price = price.push(icon);
        }
        price = price.push(say(theme, money.currency.as_str(), Fs::Md, tk::TEXT_2));
    }
    price = price.push(Space::new().width(Length::Fill));
    let color = change_color(reference.change);
    if !reference.spark.is_empty() {
        price = price.push(spark(&reference.spark, color));
    }
    if !reference.change_text.is_empty() {
        price = price.push(say(theme, reference.change_text.as_str(), Fs::Sm, color));
    }
    let face = container(column![top, price].spacing(4)).width(Length::Fill).padding(Padding::from([10, 14]));
    let face = button(face)
        .padding(0)
        .on_press_maybe(reference.has_url.then(|| go(PriceCommand::OpenNinja)))
        .style(|_, status| button::Style {
            background: Some(Background::Color(widgets::veil(Touch::of(status), 0.04))),
            border: Border { radius: Radius::new(tk::RADIUS), ..Default::default() },
            ..Default::default()
        });
    container(face)
        .width(Length::Fill)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

/// "Qual único?" e os únicos possíveis do item não identificado, cada um um botão.
fn candidates<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView) -> Element<'a, Message> {
    let mut list = Row::new()
        .spacing(6)
        .align_y(Alignment::Center)
        .push(say(theme, dict.t("price.candidates"), Fs::Xs, tk::MUTED));
    for (name, label) in &plan.candidates {
        list = list.push(tag_btn(theme, label.clone(), false, Some(go(PriceCommand::PickUnique(name.clone())))));
    }
    list.wrap().vertical_spacing(4).into()
}

/// O mini-gráfico dos 7 dias do poe.ninja: os pontos já vêm na caixa de 60×18 do app em Electron.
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
        Corrupted::Yes => "price.corruptedYes",
        Corrupted::No => "price.notCorrupted",
        Corrupted::Any => "price.corruptedAny",
    })
}

/// O item inteiro: as pílulas (categoria, corrompido, espelhado, santificado), a grade dos números do item, o
/// editor de runas e os modificadores.
fn filters<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView, keys: Keys<'_>) -> Element<'a, Message> {
    let mut col = Column::new().spacing(10);
    // O único: o preço do poe.ninja em cima, como referência, e o aviso dele (buscou no site porque o poe.ninja não
    // tinha o único, ou o item é corrompido).
    if let Some(reference) = &plan.reference {
        col = col.push(ninja_line(theme, reference));
    }
    if let Some(note) = &plan.ninja_note {
        col = col.push(say(theme, note.as_str(), Fs::Xs, tk::WARN));
    }
    if let Some(reason) = &plan.reason {
        col = col.push(say(theme, reason.as_str(), Fs::Sm, tk::MUTED));
    }
    // A janela desligou filtros para a busca caber no limite do site: quantos.
    if let Some(note) = &plan.fit_note {
        col = col.push(say(theme, note.as_str(), Fs::Xs, tk::WARN));
    }
    if !plan.candidates.is_empty() {
        col = col.push(candidates(theme, dict, plan));
    }

    let mut pills = Row::new().spacing(8).align_y(Alignment::Center);
    pills = pills.push(if plan.can_toggle_base {
        tag_btn(theme, plan.category.clone(), true, Some(go(PriceCommand::ByBase)))
    } else {
        say(theme, plan.category.as_str(), Fs::Sm, tk::TEXT_2).into()
    });
    pills = pills.push(tag_btn(
        theme,
        corrupted_label(dict, plan.corrupted),
        plan.corrupted != Corrupted::Any,
        Some(go(PriceCommand::Corrupted)),
    ));
    // Espelhado e santificado como o site escreve: "Espelhado: Não" aceso, "Espelhado: Qualquer" apagado.
    if plan.flags {
        let mirrored = dict.t(if plan.no_mirrored { "price.noMirrored" } else { "price.mirroredAny" });
        let sanctified = dict.t(if plan.no_sanctified { "price.noSanctified" } else { "price.sanctifiedAny" });
        pills = pills
            .push(tag_btn(theme, mirrored, plan.no_mirrored, Some(go(PriceCommand::NoMirrored))))
            .push(tag_btn(theme, sanctified, plan.no_sanctified, Some(go(PriceCommand::NoSanctified))));
    }
    col = col.push(pills.wrap().vertical_spacing(6));

    // A grade dos números do item: duas colunas alinhadas. A qualidade simulada com o "voltar" ocupa a linha toda.
    let mut cells: Vec<(Element<'a, Message>, bool)> = Vec::new();
    if plan.flags {
        cells.push((rarity_cell(theme, dict, plan), false));
    }
    let (affixes, chips): (Vec<&ChipView>, Vec<&ChipView>) =
        plan.chips.iter().partition(|chip| matches!(chip.key, NumKey::Prefixes | NumKey::Suffixes));
    for chip in chips {
        cells.push((chip_cell(theme, dict, chip, keys), false));
    }
    if let Some((value, original)) = plan.quality {
        cells.push((quality_cell(theme, dict, value, original, keys), original.is_some()));
    }
    // A quantidade de prefixos e de sufixos fecha a grade, logo acima dos modificadores: os dois lado a lado, numa
    // linha só deles.
    match affixes.as_slice() {
        [prefixes, suffixes] => {
            let pair = row![chip_cell(theme, dict, prefixes, keys), chip_cell(theme, dict, suffixes, keys)].spacing(6);
            cells.push((pair.into(), true));
        }
        alone => cells.extend(alone.iter().map(|chip| (chip_cell(theme, dict, chip, keys), false))),
    }
    if !cells.is_empty() {
        col = col.push(grid(cells));
    }

    if let Some(aug) = &plan.aug {
        col = col.push(aug_view(theme, dict, aug));
    }
    if plan.total_count > 0 {
        col = col.push(modifiers(theme, dict, plan, keys));
    } else if plan.unmatched > 0 {
        col = col.push(say(theme, dict.tp("price.unmatched", &[("n", &plan.unmatched.to_string())]), Fs::Xs, tk::MUTED));
    }
    col.into()
}

/// Duas colunas: cada célula ocupa metade da linha, e a larga ocupa a linha toda.
fn grid<'a>(cells: Vec<(Element<'a, Message>, bool)>) -> Element<'a, Message> {
    let half = || -> Element<'a, Message> { Space::new().width(Length::Fill).into() };
    let mut rows = Column::new().spacing(6);
    let mut pending: Option<Element<'a, Message>> = None;
    for (cell, wide) in cells {
        if wide {
            if let Some(left) = pending.take() {
                rows = rows.push(row![left, half()].spacing(6));
            }
            rows = rows.push(cell);
        } else if let Some(left) = pending.take() {
            rows = rows.push(row![left, cell].spacing(6));
        } else {
            pending = Some(cell);
        }
    }
    if let Some(left) = pending {
        rows = rows.push(row![left, half()].spacing(6));
    }
    rows.into()
}

/// A moldura de uma célula da grade: borda em cobre quando o filtro está ligado.
fn cell<'a>(content: impl Into<Element<'a, Message>>, on: bool) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .height(Length::Fixed(36.0))
        .padding(Padding { top: 0.0, right: 5.0, bottom: 0.0, left: 10.0 })
        .align_y(Vertical::Center)
        .style(move |_| container::Style {
            background: on.then_some(Background::Color(tk::with_alpha(tk::COPPER, 0.05))),
            border: Border {
                color: if on { tk::COPPER_DIM } else { tk::LINE },
                width: 1.0,
                radius: Radius::new(tk::RADIUS_SM),
            },
            ..Default::default()
        })
        .into()
}

fn rarity_cell<'a>(theme: Theme, dict: Dictionary, plan: &PlanView) -> Element<'a, Message> {
    let label = match plan.rarity_filter {
        Some(option) => dict.t(gde_core::price::check::rarity_key(option)),
        None => dict.t("price.rarityAnyShort"),
    };
    let on = plan.rarity_filter.is_some();
    cell(
        row![
            say(theme, dict.t("price.rarity"), Fs::Sm, tk::TEXT_2),
            Space::new().width(Length::Fill),
            tag_btn(theme, label, on, Some(go(PriceCommand::Rarity))),
        ]
        .align_y(Alignment::Center),
        on,
    )
}

/// Um número do item (nível, qualidade, encaixes…): ligado, o número fica na caixa; desligado, solto e apagado.
fn chip_cell<'a>(theme: Theme, dict: Dictionary, chip: &ChipView, keys: Keys<'_>) -> Element<'a, Message> {
    let suffix = if chip.show_min { "" } else { " ≤" };
    let label = format!("{}{suffix}", dict.t(chip.key.label()));
    let face = if chip.enabled { Face::Boxed } else { Face::Loose };
    let mut values = Row::new().spacing(4).align_y(Alignment::Center);
    if chip.show_min {
        let min = Target::NumMin(chip.key);
        values = values.push(num(theme, dict, chip.min, min, dict.t("price.min"), 50.0, face, keys));
    }
    if chip.show_min && chip.show_max {
        values = values.push(say(theme, "–", Fs::Sm, tk::MUTED));
    }
    if chip.show_max {
        let max = Target::NumMax(chip.key);
        values = values.push(num(theme, dict, chip.max, max, dict.t("price.max"), 50.0, face, keys));
    }
    cell(
        row![
            check_box(theme, label, chip.enabled, tk::MUTED, PriceCommand::ToggleNum(chip.key)),
            Space::new().width(Length::Fill),
            values,
        ]
        .align_y(Alignment::Center),
        chip.enabled,
    )
}

fn quality_cell<'a>(
    theme: Theme,
    dict: Dictionary,
    value: f64,
    original: Option<f64>,
    keys: Keys<'_>,
) -> Element<'a, Message> {
    let mut line = Row::new()
        .spacing(6)
        .align_y(Alignment::Center)
        .push(say(theme, dict.t("price.simQuality"), Fs::Sm, tk::TEXT_2))
        .push(Space::new().width(Length::Fill))
        .push(num(theme, dict, Some(value), Target::Quality, "—".into(), 44.0, Face::Boxed, keys))
        .push(say(theme, "%", Fs::Sm, tk::MUTED));
    if let Some(q) = original {
        let label = dict.tp("price.simReset", &[("q", &gde_core::price::check::num(q, dict.lang()))]);
        line = line.push(tag_btn(theme, label, true, Some(go(PriceCommand::ResetQuality))));
    }
    cell(line, false)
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

/// A caixinha de marcar.
fn check_mark<'a>(theme: Theme, on: bool) -> Element<'a, Message> {
    let mark: Element<'a, Message> = if on {
        widgets::glyph(theme, Icon::Check, 12.0, tk::COPPER_2)
    } else {
        Space::new().width(12).height(12).into()
    };
    container(mark)
        .padding(1)
        .style(move |_| container::Style {
            background: on.then_some(Background::Color(tk::with_alpha(tk::COPPER, 0.12))),
            border: Border { color: if on { tk::COPPER } else { tk::LINE_2 }, width: 1.0, radius: Radius::new(3.0) },
            ..Default::default()
        })
        .into()
}

/// Uma caixinha de marcar com o nome. Marcada, o nome fica claro; desmarcada, na cor `off`.
fn check_box<'a>(theme: Theme, label: String, on: bool, off: Color, command: PriceCommand) -> Element<'a, Message> {
    button(
        row![check_mark(theme, on), say(theme, label, Fs::Sm, if on { tk::TEXT } else { off })]
            .spacing(7)
            .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 2]))
    .on_press(go(command))
    .style(|_, _| button::Style::default())
    .into()
}

/// Os modificadores: o cabeçalho com a contagem e as colunas, uma linha por filtro e, embaixo, recolher, ocultos e
/// as linhas que o site não reconheceu.
fn modifiers<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView, keys: Keys<'_>) -> Element<'a, Message> {
    let count =
        dict.tp("price.countOf", &[("n", &plan.enabled_count.to_string()), ("m", &plan.total_count.to_string())]);
    let open = !plan.collapsed && !plan.stats.is_empty();
    let title = row![caption(theme, &dict.t("price.modifiers")), say(theme, count, Fs::Sm, tk::MUTED)]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);
    let mut head = Row::new().spacing(8).align_y(Alignment::Center).push(title);
    if open {
        let column_name = |key: &str| say(theme, dict.t(key), Fs::Xs, tk::MUTED).width(STAT_FIELD).align_x(Horizontal::Center);
        head = head.push(column_name("price.min")).push(column_name("price.max"));
    }
    let mut col = Column::new().push(container(head).padding(Padding { top: 0.0, right: 4.0, bottom: 6.0, left: 4.0 }));
    if open {
        for stat in &plan.stats {
            if let Some(group) = &stat.head {
                col = col.push(widgets::hairline(tk::LINE)).push(group_head(theme, group));
            }
            if !stat.joined {
                col = col.push(widgets::hairline(tk::LINE));
            }
            col = col.push(stat_row(theme, dict, stat, keys));
        }
        col = col.push(widgets::hairline(tk::LINE));
    }
    let fold = if plan.collapsed { "price.expand" } else { "price.collapse" };
    let arrow = if plan.collapsed { Icon::ChevronDown } else { Icon::ChevronUp };
    let collapsed = plan.collapsed;
    let fold_color = if collapsed { tk::COPPER_2 } else { tk::TEXT_2 };
    let mut bottom = Row::new().spacing(8).align_y(Alignment::Center).push(
        button(
            row![say(theme, dict.t(fold), Fs::Sm, fold_color), widgets::glyph(theme, arrow, 11.0, fold_color)]
                .spacing(4)
                .align_y(Alignment::Center),
        )
        .padding(Padding::from([4, 11]))
        .on_press(go(PriceCommand::Collapse))
        .style(move |_, status| pill_skin(collapsed, status)),
    );
    if plan.hidden_count > 0 {
        let label = format!("{} ({})", dict.t("price.hidden"), plan.hidden_count);
        bottom = bottom.push(tag_btn(theme, label, plan.show_hidden, Some(go(PriceCommand::ShowHidden))));
    }
    if plan.unmatched > 0 {
        let note = dict.tp("price.unmatched", &[("n", &plan.unmatched.to_string())]);
        bottom = bottom.push(say(theme, note, Fs::Xs, tk::MUTED));
    }
    col.push(container(bottom.wrap().vertical_spacing(4)).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 0.0 }))
        .into()
}

/// O título de um grupo: versal espaçada, mais clara que as linhas e sem a cor da marca, que fica com o título da
/// seção; a contagem ao lado.
fn group_head<'a>(theme: Theme, group: &GroupHead) -> Element<'a, Message> {
    let title = text(tk::spaced(&group.title.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(tk::TEXT_2);
    let mut line = Row::new().spacing(8).align_y(Alignment::Center).push(title);
    if !group.count.is_empty() {
        line = line.push(say(theme, group.count.clone(), Fs::Xs, tk::MUTED));
    }
    container(line).padding(Padding { top: 10.0, right: 4.0, bottom: 6.0, left: 4.0 }).into()
}

/// Uma linha de modificador: a caixinha, o texto com o tipo e o tier na mesma linha, e o mínimo e o máximo.
fn stat_row<'a>(theme: Theme, dict: Dictionary, stat: &'a StatView, keys: Keys<'_>) -> Element<'a, Message> {
    let i = stat.index;
    let ink = match (stat.pseudo, stat.enabled) {
        (true, true) => tk::BLUE,
        (true, false) => tk::BLUE_2,
        (false, true) => tk::TEXT,
        (false, false) => tk::MUTED,
    };
    let small = theme.fs(Fs::Xs);
    let mut spans: Vec<Span<'a, (), Font>> =
        vec![span(stat.text.as_str()).size(theme.fs(Fs::Sm)).font(tk::body_font()).color(ink)];
    if !stat.tag.is_empty() {
        spans.push(span(format!("   {}", stat.tag)).size(small).font(tk::body_font()).color(tk::MUTED));
    }
    if let Some(tier) = stat.tier {
        let tone = match tier {
            1 => tk::OK,
            2 => tk::EDGE,
            3 => tk::WARN,
            _ => tk::MUTED,
        };
        let lead = if stat.tag.is_empty() { "   " } else { " · " };
        spans.push(span(lead).size(small).font(tk::body_font()).color(tk::MUTED));
        spans.push(span(format!("{} {tier}", dict.t("price.tierShort"))).size(small).font(tk::body_font()).color(tone));
    }
    let pick = button(
        row![check_mark(theme, stat.enabled), rich_text(spans).width(Length::Fill)]
            .spacing(10)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([5, 4]))
    .on_press(go(PriceCommand::ToggleStat(i)))
    .style(|_, status| button::Style {
        background: Some(Background::Color(widgets::veil(Touch::of(status), 0.04))),
        border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
        ..Default::default()
    });
    let mut line = Row::new().spacing(8).align_y(Alignment::Center).push(pick);
    if stat.editable {
        let face = if stat.enabled { Face::Boxed } else { Face::Loose };
        line = line
            .push(num(theme, dict, stat.min, Target::StatMin(i), "—".into(), STAT_FIELD, face, keys))
            .push(num(theme, dict, stat.max, Target::StatMax(i), "—".into(), STAT_FIELD, face, keys));
    } else {
        line = line.push(Space::new().width(STAT_FIELD * 2.0 + 8.0));
    }
    container(line)
        .padding(Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 0.0 })
        .style(move |_| container::Style {
            background: stat.hidden.then(|| Background::Color(tk::with_alpha(Color::WHITE, 0.02))),
            ..Default::default()
        })
        .into()
}

// ── o resultado ──

/// Os anúncios: o rótulo, as listas (data, moeda, tipo de anúncio), a tabela e a legenda. Depois de mexer num
/// filtro, os anúncios da busca anterior continuam à vista, apagados.
fn results<'a>(theme: Theme, dict: Dictionary, plan: &'a PlanView, result: &'a ResultView) -> Element<'a, Message> {
    let mut col = Column::new().spacing(8);
    let open = |which: Dropdown| plan.dropdown == Some(which);
    let listing = || {
        drop_btn(theme, dict.t(crate::price::listing_key(plan.listing)), open(Dropdown::Listing), Dropdown::Listing)
    };
    // O rótulo numa linha e as listas na de baixo: os nomes do site ("Comprar imediatamente e pessoalmente") são
    // compridos, e a linha das listas quebra quando eles não cabem.
    let (title, lists) = match plan.mode {
        Mode::Search => (
            "price.results",
            Row::new()
                .push(drop_btn(
                    theme,
                    dict.t(&crate::price::listed_key(&plan.listed)),
                    open(Dropdown::Listed),
                    Dropdown::Listed,
                ))
                .push(drop_btn(
                    theme,
                    dict.t(&crate::price::currency_key(&plan.currency)),
                    open(Dropdown::Currency),
                    Dropdown::Currency,
                ))
                .push(listing()),
        ),
        Mode::Bulk => ("price.cheapest", Row::new().push(listing())),
    };
    col = col
        .push(container(caption(theme, &dict.t(title))).padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 4.0 }))
        .push(lists.spacing(6).align_y(Alignment::Center).wrap().vertical_spacing(6));
    if let Some(which) = plan.dropdown {
        if plan.mode == Mode::Search || which == Dropdown::Listing {
            col = col.push(container(menu(theme, dict, plan, which)).width(Length::Fill).align_x(Horizontal::Right));
        }
    }
    if let Some(error) = &result.error {
        col = col.push(say(theme, error.as_str(), Fs::Sm, tk::DANGER));
    }
    // Filtros demais para o site: a busca espera o jogador desmarcar.
    if let Some((_, over)) = &result.over {
        col = col.push(say(theme, over.as_str(), Fs::Sm, tk::DANGER));
    }
    let stale = result.dirty;
    match plan.mode {
        Mode::Bulk if !result.bulk.is_empty() => {
            let th = |label: String, width: f32| say(theme, label, Fs::Xs, tk::MUTED).width(width).align_x(Horizontal::Right);
            let mut table = Column::new().push(
                row![
                    say(theme, dict.t("price.th.price"), Fs::Xs, tk::MUTED).width(Length::Fill),
                    th(dict.t("price.stock"), 70.0),
                    th(dict.t("price.th.listed"), 84.0),
                ]
                .spacing(6)
                .padding(Padding::from([0, 4])),
            );
            for b in &result.bulk {
                table = table.push(widgets::hairline(tk::LINE)).push(bulk_row(theme, b, stale));
            }
            col = col.push(table);
        }
        Mode::Search if !result.rows.is_empty() => {
            let mut table = Column::new().push(listing_head(theme, dict, result));
            for (i, r) in result.rows.iter().enumerate() {
                table = table.push(widgets::hairline(tk::LINE)).push(listing_row(theme, dict, i, r, result, stale));
            }
            col = col.push(table).push(legend(theme, dict, result));
        }
        _ if result.empty => col = col.push(say(theme, dict.t("price.noResults"), Fs::Sm, tk::MUTED)),
        _ => {}
    }
    col.into()
}

/// Uma lista aberta (data, moeda ou tipo de anúncio): um cartão com o nome dela e as opções, a escolhida em cobre.
fn menu<'a>(theme: Theme, dict: Dictionary, plan: &PlanView, open: Dropdown) -> Element<'a, Message> {
    let (title, items): (&str, Vec<(String, bool, PriceCommand)>) = match open {
        Dropdown::Listed => (
            "price.listedLabel",
            gde_core::price::LISTED_OPTIONS
                .iter()
                .map(|o| (dict.t(&crate::price::listed_key(o)), *o == plan.listed, PriceCommand::Listed((*o).to_owned())))
                .collect(),
        ),
        Dropdown::Currency => (
            "price.currencyLabel",
            gde_core::price::CURRENCY_OPTIONS
                .iter()
                .map(|o| {
                    (dict.t(&crate::price::currency_key(o)), *o == plan.currency, PriceCommand::Currency((*o).to_owned()))
                })
                .collect(),
        ),
        Dropdown::Listing => (
            "price.listing",
            [Listing::Securable, Listing::Available, Listing::Online, Listing::Any]
                .into_iter()
                .map(|l| (dict.t(crate::price::listing_key(l)), l == plan.listing, PriceCommand::Listing(l)))
                .collect(),
        ),
    };
    let mut list =
        Column::new().spacing(1).push(container(widgets::eyebrow(theme, &dict.t(title))).padding(Padding::from([4, 10])));
    for (label, on, command) in items {
        let ink = if on { tk::COPPER_2 } else { tk::TEXT };
        let mut face = Row::new().spacing(8).align_y(Alignment::Center).push(say(theme, label, Fs::Md, ink).width(Length::Fill));
        if on {
            face = face.push(widgets::glyph(theme, Icon::Check, 12.0, tk::COPPER_2));
        }
        list = list.push(
            button(face).width(Length::Fill).padding(Padding::from([5, 10])).on_press(go(command)).style(
                move |_, status| button::Style {
                    background: Some(Background::Color(match Touch::of(status) {
                        Touch::Hover => tk::with_alpha(tk::COPPER, 0.14),
                        Touch::Down => tk::SINK,
                        _ if on => tk::with_alpha(tk::COPPER, 0.10),
                        _ => Color::TRANSPARENT,
                    })),
                    border: Border { radius: Radius::new(tk::RADIUS_SM), ..Default::default() },
                    ..Default::default()
                },
            ),
        );
    }
    container(list)
        .width(Length::Fixed(230.0))
        .padding(4)
        .style(|_| container::Style {
            background: Some(Background::Color(tk::PANEL_2)),
            border: Border { color: tk::LINE_2, width: 1.0, radius: Radius::new(tk::RADIUS) },
            ..Default::default()
        })
        .into()
}

fn listing_head<'a>(theme: Theme, dict: Dictionary, result: &ResultView) -> Element<'a, Message> {
    let th = |label: String, width: f32| {
        say(theme, label, Fs::Xs, tk::MUTED).width(Length::Fixed(width)).align_x(Horizontal::Right)
    };
    let mut line = Row::new()
        .spacing(6)
        .push(Space::new().width(24))
        .push(container(say(theme, dict.t("price.th.price"), Fs::Xs, tk::MUTED)).padding([0, 13]).width(Length::Fill));
    if result.gem_cols {
        line = line.push(th(dict.t("price.th.level"), LEVEL_COL)).push(th(dict.t("price.th.quality"), QUALITY_COL));
    }
    if result.dps_col {
        line = line.push(th("DPS".into(), 50.0));
    }
    if result.ilvl_col {
        line = line.push(th(dict.t(if result.uses_col { "price.th.uses" } else { "price.ilvl" }), ILVL_COL));
    }
    if result.seller_col {
        line = line.push(say(theme, dict.t("price.th.seller"), Fs::Xs, tk::MUTED).width(Length::Fixed(100.0)));
    }
    container(line.push(th(dict.t("price.th.listed"), 72.0))).padding(Padding::from([0, 4])).into()
}

/// O olho da prévia da linha `i`: quando o mouse entra nele, o palco pergunta onde ele está
/// ([`measure::visible_bounds`]) para pôr a prévia na altura da linha.
pub(super) fn eye_id(i: usize) -> iced::widget::Id {
    iced::widget::Id::from(format!("gde.price.eye.{i}"))
}

fn listing_row<'a>(
    theme: Theme,
    dict: Dictionary,
    i: usize,
    r: &'a RowView,
    result: &ResultView,
    stale: bool,
) -> Element<'a, Message> {
    let td = |content: String, width: f32, color: Color| {
        say(theme, content, Fs::Sm, dim(color, stale)).width(Length::Fixed(width)).align_x(Horizontal::Right)
    };
    let eye = mouse_area(
        container(widgets::glyph(theme, Icon::Eye, 15.0, if r.tip.is_some() { tk::TEXT_2 } else { tk::faded(tk::MUTED) }))
            .width(24)
            .center_x(24)
            .id(eye_id(i)),
    )
    .on_enter(Message::Tip(r.tip.is_some().then_some(i)))
    .on_exit(Message::Tip(None));
    let mut price = Row::new().spacing(6).align_y(Alignment::Center).push(dot(dim(presence_color(r.presence), stale)));
    price = price.push(
        say(theme, r.price.as_str(), Fs::Md, dim(tk::TEXT, stale)).width(Length::Fixed(price_col(result))).align_x(Horizontal::Right),
    );
    if let Some(icon) = coin(theme, r.icon.as_deref(), 20.0, stale) {
        price = price.push(icon);
    }
    price = price.push(say(theme, r.currency.as_str(), Fs::Sm, dim(tk::TEXT_2, stale)));
    if r.instant {
        price = price.push(widgets::glyph(theme, Icon::Bolt, 11.0, dim(tk::EDGE, stale)));
    }
    if r.count > 1 {
        price = price.push(say(theme, format!("×{}", r.count), Fs::Xs, dim(tk::MUTED, stale)));
    }
    let opt = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    let mut line = Row::new().spacing(6).align_y(Alignment::Center).push(eye).push(price.width(Length::Fill));
    if result.gem_cols {
        line = line.push(td(opt(r.level), LEVEL_COL, tk::TEXT_2)).push(td(opt(r.quality), QUALITY_COL, tk::TEXT_2));
    }
    if result.dps_col {
        line = line.push(td(r.dps.clone().unwrap_or_default(), 50.0, tk::TEXT_2));
    }
    if result.ilvl_col {
        let number = opt(r.ilvl);
        let level: Element<'a, Message> = if r.corrupted {
            let red = dim(tk::DANGER, stale);
            container(
                row![say(theme, number, Fs::Sm, red), say(theme, dict.t("price.corruptedShort"), Fs::Xs, red)]
                    .spacing(4)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fixed(ILVL_COL))
            .align_x(Horizontal::Right)
            .into()
        } else {
            td(number, ILVL_COL, tk::TEXT_2).into()
        };
        line = line.push(level);
    }
    if result.seller_col {
        let seller = widgets::ellipsis(r.seller.as_deref().unwrap_or_default(), 14);
        line = line.push(say(theme, seller, Fs::Sm, dim(tk::TEXT_2, stale)).width(Length::Fixed(100.0)));
    }
    container(line.push(td(r.ago.clone(), 72.0, tk::MUTED)).height(Length::Fixed(30.0)))
        .padding(Padding::from([0, 4]))
        .into()
}

/// O que as bolinhas, o raio e o "corr." querem dizer. O raio e o "corr." só entram quando aparecem na lista.
fn legend<'a>(theme: Theme, dict: Dictionary, result: &ResultView) -> Element<'a, Message> {
    let item = |mark: Element<'a, Message>, label: String| -> Element<'a, Message> {
        row![mark, say(theme, label, Fs::Xs, tk::MUTED)].spacing(5).align_y(Alignment::Center).into()
    };
    let mut line = Row::new()
        .spacing(12)
        .align_y(Alignment::Center)
        .push(item(dot(tk::OK), dict.t("price.status.online")))
        .push(item(dot(tk::WARN), dict.t("price.status.afk")))
        .push(item(dot(tk::MUTED), dict.t("price.status.offline")));
    if result.rows.iter().any(|r| r.instant) {
        line = line.push(item(widgets::glyph(theme, Icon::Bolt, 10.0, tk::EDGE), dict.t("price.instant")));
    }
    if result.ilvl_col && result.rows.iter().any(|r| r.corrupted) {
        let mark: Element<'a, Message> = say(theme, dict.t("price.corruptedShort"), Fs::Xs, tk::DANGER).into();
        line = line.push(item(mark, dict.t("price.corrupted")));
    }
    container(line.wrap().vertical_spacing(4)).padding(Padding { top: 2.0, right: 4.0, bottom: 0.0, left: 4.0 }).into()
}

fn bulk_row<'a>(theme: Theme, b: &'a BulkView, stale: bool) -> Element<'a, Message> {
    let mut price = Row::new().spacing(5).align_y(Alignment::Center).push(dot(dim(presence_color(b.presence), stale)));
    price = price.push(say(theme, b.rate.as_str(), Fs::Sm, dim(tk::TEXT, stale)));
    if let Some(icon) = coin(theme, b.icon.as_deref(), 18.0, stale) {
        price = price.push(icon);
    }
    price = price.push(say(theme, b.currency.as_str(), Fs::Xs, dim(tk::TEXT_2, stale)));
    if let Some(norm) = &b.norm {
        price = price.push(say(theme, format!("({norm})"), Fs::Xs, dim(tk::MUTED, stale)));
    }
    container(
        row![
            price.width(Length::Fill),
            say(theme, b.stock.as_str(), Fs::Sm, dim(tk::TEXT_2, stale)).width(70).align_x(Horizontal::Right),
            say(theme, b.ago.as_str(), Fs::Xs, dim(tk::MUTED, stale)).width(84).align_x(Horizontal::Right),
        ]
        .spacing(6)
        .height(Length::Fixed(30.0))
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([0, 4]))
    .into()
}

// ── a barra de baixo ──

/// Presa embaixo, sempre à vista: quantos anúncios a busca achou, o Trade e o Pesquisar.
fn footer<'a>(theme: Theme, dict: Dictionary, plan: &PlanView, result: &ResultView) -> Element<'a, Message> {
    let mut line = Row::new().spacing(10).align_y(Alignment::Center).height(Length::Fill);
    if plan.mode == Mode::Search && (result.total > 0 || result.empty) {
        line = line.push(
            row![
                say(theme, format!("{}:", dict.t("price.matched")), Fs::Md, tk::MUTED),
                say(theme, result.total.to_string(), Fs::Md, dim(tk::TEXT, result.dirty)),
            ]
            .spacing(4),
        );
    }
    // Filtros demais para o site: o aviso fica ao lado do botão, que espera.
    if let Some((short, _)) = &result.over {
        line = line.push(say(theme, short.clone(), Fs::Sm, tk::DANGER));
    }
    line = line.push(Space::new().width(Length::Fill));
    if result.can_open_site {
        line = line.push(
            button(say(theme, format!("{} ↗", dict.t("price.openSite")), Fs::Md, tk::TEXT_2))
                .height(Length::Fixed(34.0))
                .padding(Padding::from([5, 14]))
                .on_press(go(PriceCommand::OpenSite))
                .style(|_, status| {
                    let touch = Touch::of(status);
                    button::Style {
                        background: Some(Background::Color(match touch {
                            Touch::Hover => tk::with_alpha(tk::COPPER, 0.10),
                            Touch::Down => tk::SINK,
                            _ => tk::with_alpha(Color::WHITE, 0.02),
                        })),
                        border: Border {
                            color: if touch.lit() { tk::COPPER_DIM } else { tk::LINE_2 },
                            width: 1.0,
                            radius: Radius::new(tk::RADIUS_SM),
                        },
                        text_color: tk::TEXT_2,
                        ..Default::default()
                    }
                }),
        );
    }
    line = line.push(search_btn(theme, dict, result));
    column![
        widgets::hairline(tk::LINE),
        container(line)
            .height(Length::Fixed(FOOT))
            .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 16.0 })
            .style(|_| container::Style {
                background: Some(Background::Color(tk::with_alpha(tk::BG_2, 0.98))),
                ..Default::default()
            }),
    ]
    .into()
}

/// O botão principal, na pele de forja. Com um filtro mudado depois da última busca, ele acende em brasa: a
/// janela está mostrando a busca de antes. Com filtros demais para o site, ele espera, apagado.
fn search_btn<'a>(theme: Theme, dict: Dictionary, result: &ResultView) -> Element<'a, Message> {
    let label = dict.t(if result.busy { "price.searching" } else { "price.search" });
    let ready = !result.busy && result.over.is_none();
    let hot = result.dirty && result.over.is_none();
    let ink = if ready { tk::FORGE_TEXT } else { tk::faded(tk::FORGE_TEXT) };
    let face = row![
        widgets::glyph(theme, Icon::Search, 14.0, ink),
        text(tk::spaced(&label.to_uppercase())).font(tk::title_font()).size(theme.fs(Fs::Xs)).color(ink),
    ]
    .spacing(8)
    .height(Length::Fill)
    .align_y(Alignment::Center);
    button(face)
        .height(Length::Fixed(34.0))
        .padding(Padding::from([0, 18]))
        .on_press_maybe(ready.then(|| go(PriceCommand::Search)))
        .style(move |_, status| {
            let touch = Touch::of(status);
            let glow = |alpha: f32, blur_radius: f32| Shadow {
                color: tk::with_alpha(tk::COPPER_GLOW, alpha),
                offset: Vector::ZERO,
                blur_radius,
            };
            let forge = tk::vertical(tk::FORGE_TOP, tk::FORGE_BOTTOM);
            let (background, border, shadow) = match touch {
                Touch::Off => (tk::vertical(tk::faded(tk::FORGE_TOP), tk::faded(tk::FORGE_BOTTOM)), tk::faded(tk::COPPER), Shadow::default()),
                Touch::Down => (Background::Color(tk::FORGE_BOTTOM), tk::COPPER, Shadow::default()),
                Touch::Hover => (forge, tk::EMBER, glow(0.42, 34.0)),
                Touch::Rest if hot => (forge, tk::EMBER, glow(0.5, 26.0)),
                Touch::Rest => (forge, tk::COPPER, glow(0.18, 18.0)),
            };
            button::Style {
                background: Some(background),
                text_color: tk::FORGE_TEXT,
                border: Border { color: border, width: 1.0, radius: Radius::new(tk::RADIUS_SM) },
                shadow,
                ..Default::default()
            }
        })
        .into()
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
            Margins::of(screen, self.rect)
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
        #[expect(clippy::too_many_arguments, reason = "pôr a prévia ao lado da linha pede a janela, a tela, o zoom e o monitor")]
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
            Report { height, window, key, hits: Vec::new(), hidden: false }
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
pub(crate) mod testes {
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

    pub(crate) fn quadro() -> PriceFrame {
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
                    quick: false,
                    ninja_wait: false,
                    ninja_note: None,
                    fit_note: None,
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
                        head: Some(GroupHead { title: "Prefixos".into(), count: "1 de 3".into() }),
                        joined: false,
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
                    typing: None,
                }),
                result: ResultView { total: 3, can_open_site: true, ilvl_col: true, ..Default::default() },
            },
            pob: None,
        }
    }

    fn medida(frame: &PriceFrame) -> (f32, f32) {
        let zoom = frame.zoom() as f32;
        let width = Overlay::Price.width(frame.spot.screen, frame.spot.scale) as f32 / zoom;
        let theme = Theme::for_width(width).at(zoom);
        let report = headless::measured(view(theme, frame.dict(), Pace::STILL, frame, true), width);
        (width, report.height)
    }

    /// A janela inteira recebe clique: é para mexer nela.
    #[test]
    fn a_janela_inteira_recebe_clique() {
        let frame = quadro();
        let zoom = frame.zoom() as f32;
        let width = Overlay::Price.width(frame.spot.screen, frame.spot.scale) as f32 / zoom;
        let theme = Theme::for_width(width).at(zoom);
        let report = headless::measured(view(theme, frame.dict(), Pace::STILL, &frame, true), width);
        assert_eq!(report.hits.len(), 1, "{:?}", report.hits);
        let hit = report.hits[0];
        assert!((hit.width - width).abs() < 1.0 && (hit.height - report.height).abs() < 1.0, "{hit:?} × {report:?}");
    }

    /// O campo aberto para digitar tem a mesma altura da caixa: abrir e fechar não faz a janela pular.
    #[test]
    fn o_campo_aberto_nao_muda_a_altura_da_janela() {
        let mut frame = quadro();
        frame.locked = true;
        let (_, antes) = medida(&frame);
        for (text, fresh) in [("41", true), ("4", false), ("", false)] {
            if let Some(plan) = &mut frame.view.plan {
                plan.typing = Some(TypingView { target: Target::StatMin(0), text: text.into(), fresh });
            }
            let (_, depois) = medida(&frame);
            assert!((depois - antes).abs() < 0.5, "{text:?}: {antes} → {depois}");
        }
    }

    /// As teclas do campo, pela tecla física (os números) ou pelo caractere (a vírgula, o ponto e o menos).
    #[test]
    fn as_teclas_do_campo_de_numero() {
        use iced::keyboard::key::{Code, Named, Physical};
        use iced::keyboard::{Key, Modifiers};
        let tecla = |key: Key, code: Code, mods: Modifiers| TypeKey::of(&key, Physical::Code(code), mods);
        let nada = Modifiers::empty();
        let letra = |c: &str| Key::Character(c.into());
        assert_eq!(tecla(letra("&"), Code::Digit1, nada), Some(TypeKey::Digit(1)), "teclado francês: a tecla física");
        assert_eq!(tecla(letra("0"), Code::Numpad0, nada), Some(TypeKey::Digit(0)));
        assert_eq!(tecla(letra(","), Code::Comma, nada), Some(TypeKey::Decimal));
        assert_eq!(tecla(letra("."), Code::Period, nada), Some(TypeKey::Decimal));
        assert_eq!(tecla(letra(","), Code::NumpadDecimal, nada), Some(TypeKey::Decimal));
        assert_eq!(tecla(letra("-"), Code::Minus, nada), Some(TypeKey::Minus));
        assert_eq!(tecla(Key::Named(Named::Backspace), Code::Backspace, nada), Some(TypeKey::Backspace));
        assert_eq!(tecla(Key::Named(Named::Enter), Code::NumpadEnter, nada), Some(TypeKey::Enter));
        assert_eq!(tecla(Key::Named(Named::Escape), Code::Escape, nada), Some(TypeKey::Escape));
        assert_eq!(tecla(letra("a"), Code::KeyA, nada), None, "letra não é número");
        assert_eq!(tecla(letra("1"), Code::Digit1, Modifiers::CTRL), None, "com Ctrl é outro atalho");
        assert_eq!(tecla(letra("d"), Code::KeyD, Modifiers::CTRL | Modifiers::ALT), None);
        assert!(TypeKey::Backspace.repeats() && !TypeKey::Digit(1).repeats());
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
