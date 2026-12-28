//! Config do jogador, no **mesmo formato do app em Electron** (`config.json`).
//!
//! Os nomes dos campos são os de hoje (`leagueStart`, `showOptionals`…): `rename_all = "camelCase"`
//! faz a ponte, então o arquivo gravado aqui é lido pelo app em Electron e vice-versa — os dois
//! convivem (quem joga no Windows continua no app em Electron).
//!
//! O que não está descrito aqui (seções de versões futuras, e a seção `obs` que saiu do escopo)
//! fica guardado em `extra` e volta para o arquivo intacto, para o app em Electron não perder ajustes.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub use crate::i18n::UiLang;

/// Versão do formato da config; sobe quando um padrão muda e precisa de migração.
pub const CONFIG_VERSION: u32 = 8;

// ─────────────────────────────── seções ───────────────────────────────

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Log {
    pub file: Option<String>,
    pub character: String,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Guide {
    pub league_start: bool,
    pub show_optionals: bool,
    pub auto_advance: bool,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Guide {
    fn default() -> Self {
        Self { league_start: true, show_optionals: true, auto_advance: true, extra: Map::new() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Timer {
    pub enabled: bool,
    pub auto_start: bool,
    pub pause_on_focus_loss: bool,
    pub pause_afk: bool,
    pub afk_seconds: u32,
    pub pause_in_hideout: bool,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Timer {
    fn default() -> Self {
        Self {
            enabled: true,
            auto_start: true,
            pause_on_focus_loss: true,
            pause_afk: true,
            afk_seconds: 10,
            pause_in_hideout: true,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Position {
    #[serde(deserialize_with = "tolerant::number")]
    pub x: i32,
    #[serde(deserialize_with = "tolerant::number")]
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hud {
    pub enabled: bool,
    pub locked: bool,
    pub only_with_game: bool,
    pub opacity: f64,
    pub show_timers: bool,
    pub hide_outside_campaign: bool,
    /// Ajuste do tamanho dos overlays (1 = automático pela resolução).
    pub scale: f64,
    /// Onde o jogador deixou o HUD. **A chave é `pos`**, a mesma que o app em Electron grava
    /// (`main.cjs` → `saveHudPosition`): os dois apps dividem o `config.json`, então o nome do
    /// campo não é escolha nossa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<Position>,
    /// Altura do HUD quando a posição foi guardada. Se a altura mudou desde então (outra
    /// resolução, outro tamanho), a borda **de baixo** fica onde estava.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "tolerant::optional_number")]
    pub pos_h: Option<i32>,
    /// Versão do formato da posição. Só `3` é aproveitada; posição guardada com o HUD antigo é
    /// descartada, como no app em Electron.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "tolerant::optional_number")]
    pub pos_v: Option<u32>,
    /// Chaves desta seção que este app não conhece — voltam para o arquivo como estavam.
    ///
    /// O `AppConfig` já fazia isso com as seções inteiras, mas **dentro** de uma seção as chaves
    /// desconhecidas eram apagadas em silêncio: `hud.pos`, `hud.posH` e `hud.posV`, que o app em
    /// Electron grava, sumiam na primeira vez que a versão em Rust regravasse o arquivo. Desde
    /// 02/12/2026 toda seção da config tem o seu `extra`; só `hud.pos` segue fechado (`x`, `y`).
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Hud {
    fn default() -> Self {
        Self {
            enabled: true,
            locked: true,
            only_with_game: true,
            // O mínimo da faixa: o fundo bem transparente, a pedido do autor (03/12/2026; era 0,94). Só vale para a
            // config nova e para o "voltar ao padrão": quem já tem o arquivo fica com o número que está nele.
            opacity: 0.4,
            show_timers: true,
            hide_outside_campaign: true,
            scale: 1.0,
            pos: None,
            pos_h: None,
            pos_v: None,
            extra: Map::new(),
        }
    }
}

impl Hud {
    /// A faixa da opacidade do fundo do HUD (o texto fica sempre inteiro). É a mesma nas duas telas que a mudam:
    /// Campanha → Ajustes e Configurações → Overlays.
    pub const OPACITY: std::ops::RangeInclusive<f64> = 0.4..=1.0;

    /// Grava a opacidade de dois em dois pontos e dentro da faixa. Número que não é número fica como estava.
    pub fn set_opacity(&mut self, value: f64) {
        if value.is_finite() {
            let rounded = (value * 50.0).round() / 50.0;
            self.opacity = rounded.clamp(*Self::OPACITY.start(), *Self::OPACITY.end());
        }
    }

    /// A opacidade que a tela mostra: valor estranho no arquivo desenha opaco, como o HUD faz.
    pub fn shown_opacity(&self) -> f64 {
        if self.opacity > 0.0 { self.opacity.min(1.0) } else { 1.0 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    pub prev: String,
    pub next: String,
    pub pause: String,
    pub toggle_hud: String,
    pub omnikey: String,
    pub hideout: String,
    pub macro_menu: String,
    pub regex_menu: String,
    pub price_check: String,
    pub price_locked: String,
    /// Comparar o item debaixo do mouse com a build no PoB2 (o card). A chave da PR do `upstream`; nasce sem tecla e só
    /// vai para o arquivo quando o jogador escolhe uma.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pob_compare: String,
    /// Abre e fecha o card da "Minha build" por cima do jogo. A chave e a tecla (Alt+B) do `upstream`: só vai para o
    /// arquivo quando o jogador troca a tecla, e lá a chave ausente também vale Alt+B (os dois apps concordam).
    #[serde(skip_serializing_if = "Hotkeys::follow_build_is_default")]
    pub follow_build: String,
    /// Como o porte recebe os atalhos no Linux (Configurações → Atalhos). Chave só do porte: ausente vale o
    /// atalho do sistema, e só vai para o arquivo quando o jogador escolhe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub linux_mode: Option<LinuxHotkeys>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Hotkeys {
    /// A tecla de fábrica do card da "Minha build".
    pub const FOLLOW_BUILD: &str = "Alt+B";

    fn follow_build_is_default(key: &str) -> bool {
        key == Self::FOLLOW_BUILD
    }
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            prev: String::new(),
            next: String::new(),
            pause: String::new(),
            toggle_hud: String::new(),
            omnikey: "Capslock".into(),
            hideout: "F5".into(),
            macro_menu: "F3".into(),
            regex_menu: "F6".into(),
            price_check: "Ctrl+Alt+D".into(),
            price_locked: "Ctrl+D".into(),
            pob_compare: String::new(),
            follow_build: Self::FOLLOW_BUILD.into(),
            linux_mode: None,
            extra: Map::new(),
        }
    }
}

/// Como os atalhos chegam ao porte no Linux, onde o Wayland não deixa um app registrar atalho global
/// (docs/SEGURANCA.md).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LinuxHotkeys {
    /// O jogador registra o atalho no próprio sistema (COSMIC), que chama `guia-do-exilado --acao <id>`. O Guia
    /// não lê o teclado. É o padrão: ler o teclado inteiro é escolha do jogador, nunca de fábrica.
    #[default]
    Compositor,
    /// O Guia lê `/dev/input` (evdev), com o filtro da regra de privacidade: só as combinações configuradas, só com o
    /// jogo em foco.
    Evdev,
}

lenient_enum!(LinuxHotkeys, [("compositor", LinuxHotkeys::Compositor), ("evdev", LinuxHotkeys::Evdev)]);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Listing {
    #[default]
    Securable,
    Available,
    Online,
    Any,
}

lenient_enum!(Listing, [
    ("securable", Listing::Securable),
    ("available", Listing::Available),
    ("online", Listing::Online),
    ("any", Listing::Any),
]);

impl Listing {
    /// Como o site de trade chama a opção (campo `status` da busca).
    pub const fn option(self) -> &'static str {
        match self {
            Self::Securable => "securable",
            Self::Available => "available",
            Self::Online => "online",
            Self::Any => "any",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum CoreCurrency {
    #[default]
    Exalted,
    Chaos,
}

lenient_enum!(CoreCurrency, [("exalted", CoreCurrency::Exalted), ("chaos", CoreCurrency::Chaos)]);

/// Checagem de preço (modelo do Exiled Exchange 2).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Price {
    pub enabled: bool,
    pub league: String,
    pub stat_range: u32,
    pub listing: Listing,
    pub core_currency: CoreCurrency,
    pub show_seller: bool,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Price {
    fn default() -> Self {
        Self {
            enabled: true,
            league: String::new(),
            stat_range: 10,
            listing: Listing::Securable,
            core_currency: CoreCurrency::Exalted,
            show_seller: false,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatMacro {
    pub id: String,
    pub label: String,
    pub command: String,
    /// Descrição curta (aparece na lista da aba Macros).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    /// Ícone escolhido; sem ele, o app adivinha pelo comando.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl ChatMacro {
    fn new(id: &str, label: &str, command: &str) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            command: command.into(),
            desc: None,
            icon: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Macros {
    pub items: Vec<ChatMacro>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Macros {
    fn default() -> Self {
        Self {
            items: vec![
                ChatMacro::new("m-hideout", "Hideout", "/hideout"),
                ChatMacro::new("m-exit", "Sair para a seleção", "/exit"),
                ChatMacro::new("m-dnd", "Não perturbe", "/dnd"),
                ChatMacro::new("m-afk", "AFK", "/afk"),
                ChatMacro::new("m-played", "Tempo jogado", "/played"),
                ChatMacro::new("m-deaths", "Mortes", "/deaths"),
            ],
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Updates {
    pub auto_check: bool,
    /// A versão cujo aviso o jogador deixou para depois ("Depois", na faixa da versão nova): a faixa só abre sozinha
    /// de novo quando sair outra. Vazio = nenhuma, e aí a chave nem vai para o arquivo. É só deste app: a 0.6.0 não
    /// a conhece.
    #[serde(skip_serializing_if = "String::is_empty", deserialize_with = "tolerant::text")]
    pub dismissed_version: String,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Updates {
    fn default() -> Self {
        Self { auto_check: true, dismissed_version: String::new(), extra: Map::new() }
    }
}

/// Idioma dos nomes do jogo (itens, mods): como no cliente do jogador.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GameNames {
    #[default]
    En,
    Pt,
}

lenient_enum!(GameNames, [("en", GameNames::En), ("pt", GameNames::Pt)]);

/// Quanto a interface se mexe (Configurações → Aparência). Chave só do porte: o app em Electron não
/// a lê, e o `merge` dele devolve a chave intacta ao regravar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Motion {
    /// Tudo: o movimento contínuo da janela e o que responde a um acontecimento.
    #[default]
    Full,
    /// Só o que responde a um acontecimento (troca de aba, etapa nova, alarme).
    Subtle,
    /// Nada se mexe.
    Off,
}

lenient_enum!(Motion, [("full", Motion::Full), ("subtle", Motion::Subtle), ("off", Motion::Off)]);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Ui {
    pub lang: UiLang,
    pub game_names: GameNames,
    /// O jogador escolheu o idioma do jogo à mão: a detecção automática não mexe mais.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_names_manual: Option<bool>,
    /// Tamanho do texto do app principal (1 = original; padrão 1,1).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_scale: Option<f64>,
    /// Quanto a interface se mexe. Ausente = completo; só vai para o arquivo quando o jogador escolhe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motion: Option<Motion>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            lang: UiLang::PtBr,
            game_names: GameNames::En,
            game_names_manual: None,
            app_scale: Some(1.1),
            motion: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Window {
    pub esc_menu: bool,
    pub start_minimized: bool,
    /// Só o app em Electron usa: aqui o desenho é sempre da placa de vídeo. Fica para voltar ao
    /// arquivo como estava, porque os dois apps o dividem.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disable_gpu: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_title: Option<String>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            esc_menu: true,
            start_minimized: true,
            disable_gpu: Some(false),
            game_title: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemInfo {
    pub enabled: bool,
    pub omnikey: bool,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for ItemInfo {
    fn default() -> Self {
        Self { enabled: true, omnikey: true, extra: Map::new() }
    }
}

/// Notas por build: um perfil guarda as notas e o que está escondido.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MapProfile {
    #[serde(deserialize_with = "tolerant::number_map")]
    pub ranks: BTreeMap<String, i64>,
    #[serde(deserialize_with = "tolerant::flag_map")]
    pub hidden: BTreeMap<String, bool>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Perfil de farm: interesse por propriedade e os mínimos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct FarmProfile {
    #[serde(deserialize_with = "tolerant::number_map")]
    pub interest: BTreeMap<String, i64>,
    #[serde(deserialize_with = "tolerant::number_map")]
    pub mins: BTreeMap<String, i64>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MapInfo {
    pub enabled: bool,
    #[serde(deserialize_with = "tolerant::number_map")]
    pub ranks: BTreeMap<String, i64>,
    #[serde(deserialize_with = "tolerant::flag_map")]
    pub hidden: BTreeMap<String, bool>,
    /// Overlay começa só com o resumo (o resto em "Ver outros").
    pub compact: bool,
    /// Esconde os modificadores neutros (nota 0) na lista completa.
    pub hide_neutral: bool,
    /// "Busca mais curta": os mínimos das propriedades valem pela dezena de baixo (45 vira 40), na busca e no card.
    /// Chave só do porte: o app em Electron não a lê, e o `merge` dele devolve a chave intacta ao regravar. Só vai para
    /// o arquivo quando o jogador liga.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub round_mins: bool,
    pub profile: String,
    pub profiles: BTreeMap<String, MapProfile>,
    /// Interesse para o farm: 1 a 3 estrelas (ausente = sem interesse).
    #[serde(deserialize_with = "tolerant::number_map")]
    pub interest: BTreeMap<String, i64>,
    /// Valores mínimos das propriedades do waystone. 0/ausente = sem mínimo.
    #[serde(deserialize_with = "tolerant::number_map")]
    pub mins: BTreeMap<String, i64>,
    pub farm_profile: String,
    pub farm_profiles: BTreeMap<String, FarmProfile>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for MapInfo {
    fn default() -> Self {
        Self {
            enabled: true,
            ranks: BTreeMap::new(),
            hidden: BTreeMap::new(),
            compact: true,
            hide_neutral: false,
            round_mins: false,
            profile: "Padrão".into(),
            profiles: BTreeMap::new(),
            interest: BTreeMap::from([
                // As estrelas de fábrica da 0.6.0, que junta o que está gravado com este padrão: mudá-las aqui
                // mexeria no perfil de quem já usa o app. A "Item Quantity" saiu das pedras-guia e não entra mais na
                // busca; o modelo "Currency" de hoje está em `maps::FARM_PRESETS`.
                ("p-quantity".to_owned(), 3),
                ("p-rarity".to_owned(), 2),
                ("p-monsterRarity".to_owned(), 2),
            ]),
            mins: BTreeMap::new(),
            farm_profile: "Currency".into(),
            farm_profiles: BTreeMap::new(),
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GemList {
    pub id: String,
    pub name: String,
    pub gems: Vec<String>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SavedString {
    pub id: String,
    pub name: String,
    pub category: String,
    pub variants: Vec<String>,
    /// Favorita: aparece primeiro e na sugestão do vendedor na Campanha.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fav: Option<bool>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Seleção rápida (tecla no jogo): escolhe a busca sem abrir o app.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuickRegex {
    pub only_favorites: bool,
    pub close_after: bool,
    pub remember: bool,
    pub auto_paste: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_id: Option<String>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for QuickRegex {
    fn default() -> Self {
        Self {
            only_favorites: true,
            close_after: true,
            remember: true,
            auto_paste: true,
            last_id: None,
            extra: Map::new(),
        }
    }
}

/// O comparador com o Path of Building 2 (Ferramentas → PoB2). Mesma seção e mesma chave da PR do `upstream`
/// (`pob.pobPath`, `docs/PLANO_COMPARADOR_POB2.md`, seção 1.12), para os dois apps concordarem se ela entrar lá; as outras
/// chaves da PR (`enabled`, `profiles`...) voltam intactas pelo `extra`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Pob {
    /// A pasta do PoB2 escolhida à mão (a da `Launch.lua`). Vazia: o Guia procura sozinho.
    pub pob_path: String,
    /// A build escolhida na aba PoB2 (o `.xml`), a que o card compara. Chave só deste app (a PR guardava perfis); vazia:
    /// a build salva mais recente.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub build_path: String,
    /// A habilidade principal escolhida no Guia, por build (o caminho do `.xml` → o número do grupo de gemas no PoB2, a
    /// partir de 1). Chave só deste app; a build sem entrada usa a que o PoB2 gravou. A build no PoB2 não muda.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "tolerant::number_map")]
    pub main_skills: BTreeMap<String, i64>,
    /// O que o item da busca de upgrades precisa ter em cada slot (`Boots` → velocidade de movimento...), valendo para
    /// todas as builds. Chave só deste app.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "tolerant::wanted_map")]
    pub wanted: BTreeMap<String, SlotWanted>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// O que o jogador exige e proíbe no item de um slot, na ordem em que escolheu.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SlotWanted {
    #[serde(deserialize_with = "tolerant::wanted_mods")]
    pub mods: Vec<WantedMod>,
    /// Quantos bastam ("pelo menos 2 dos 3"); ausente pede todos.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "tolerant::optional_number")]
    pub at_least: Option<u32>,
    /// Os modificadores que o item não pode ter, pela chave ([`crate::pob::wanted::SlotMod::key`]).
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "tolerant::keys")]
    pub blocked: Vec<String>,
    /// Quantos encaixes de runa vazios; ausente, tanto faz.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "tolerant::optional_number")]
    pub sockets: Option<u32>,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SlotWanted {
    fn is_empty(&self) -> bool {
        self.mods.is_empty() && self.blocked.is_empty() && self.sockets.is_none() && self.extra.is_empty()
    }
}

/// Um modificador exigido: a chave ([`crate::pob::wanted::SlotMod::key`]) e o mínimo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WantedMod {
    pub key: String,
    pub min: f64,
}

/// O grupo de gemas escolhido para a build num mapa como o `mainSkills` da config (`None`: o que o PoB2 gravou; zero,
/// negativo ou ausente também).
pub fn main_skill_in(map: &BTreeMap<String, i64>, build: &str) -> Option<u32> {
    map.get(build).and_then(|group| u32::try_from(*group).ok()).filter(|group| *group > 0)
}

impl Pob {
    /// Nenhuma pasta escolhida e nenhuma chave da PR guardada.
    pub fn is_unset(&self) -> bool {
        self.pob_path.is_empty()
            && self.build_path.is_empty()
            && self.main_skills.is_empty()
            && self.wanted.is_empty()
            && self.extra.is_empty()
    }

    /// Muda o que o item deste slot precisa ter; o slot que fica sem nada sai do arquivo.
    pub fn edit_wanted(&mut self, slot: &str, edit: impl FnOnce(&mut SlotWanted)) {
        let entry = self.wanted.entry(slot.to_owned()).or_default();
        edit(entry);
        // "Pelo menos 3" não sobrevive a uma lista de 3: volta a ser todos.
        entry.at_least = entry.at_least.filter(|n| (1..entry.mods.len()).contains(&(*n as usize)));
        entry.sockets = entry.sockets.filter(|n| *n > 0);
        if entry.is_empty() {
            self.wanted.remove(slot);
        }
    }

    /// O grupo de gemas escolhido no Guia para esta build (`None`: o que o PoB2 gravou).
    pub fn main_skill(&self, build: &str) -> Option<u32> {
        main_skill_in(&self.main_skills, build)
    }

    /// Escolhe o grupo principal desta build; `None` volta ao do PoB2. `true` se mudou.
    pub fn set_main_skill(&mut self, build: &str, group: Option<u32>) -> bool {
        let before = self.main_skills.get(build).copied();
        match group.filter(|group| *group > 0) {
            Some(group) => {
                self.main_skills.insert(build.to_owned(), i64::from(group));
            }
            None => {
                self.main_skills.remove(build);
            }
        }
        before != self.main_skills.get(build).copied()
    }
}

/// A "Minha build" (aba Builds e o card do Alt+B). Mesma seção e mesmas chaves do `upstream` (`follow.enabled`,
/// `follow.activeId`, `follow.notify`), para os dois apps concordarem sobre qual build é seguida; as outras chaves dele
/// (`pos`, `pinned`) voltam intactas pelo `extra` (aqui o lugar do card fica no `widgets.json`, como o dos outros
/// widgets).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Follow {
    /// O card do Alt+B e o aviso de etapa nova estão ligados.
    pub enabled: bool,
    /// A build seguida: o arquivo `follow/<id>.json` na pasta de dados. Vazio: nenhuma.
    pub active_id: String,
    /// Avisar por cima do jogo quando o personagem sobe de nível e entra numa etapa nova.
    pub notify: bool,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for Follow {
    fn default() -> Self {
        Self { enabled: true, active_id: String::new(), notify: true, extra: Map::new() }
    }
}

impl Follow {
    /// Tudo no padrão e nada guardado: a seção não vai para o arquivo.
    pub fn is_unset(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Regex {
    pub gem_lists: Vec<GemList>,
    pub saved: Vec<SavedString>,
    pub exact_gem_names: bool,
    pub seeded: bool,
    pub quick: QuickRegex,
    /// Chaves que este app não conhece: voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

// ─────────────────────────────── config ───────────────────────────────

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    pub version: u32,
    pub log: Log,
    pub guide: Guide,
    pub timer: Timer,
    pub hud: Hud,
    pub hotkeys: Hotkeys,
    pub price: Price,
    pub macros: Macros,
    pub updates: Updates,
    pub ui: Ui,
    pub window: Window,
    pub item_info: ItemInfo,
    pub map_info: MapInfo,
    pub regex: Regex,
    /// Só vai para o arquivo quando tem algo: o config de quem nunca abriu o PoB2 fica igual ao da 0.6.0.
    #[serde(skip_serializing_if = "Pob::is_unset")]
    pub pob: Pob,
    /// Só vai para o arquivo quando sai do padrão (uma build seguida, o aviso desligado).
    #[serde(skip_serializing_if = "Follow::is_unset")]
    pub follow: Follow,
    /// Chaves que este app não conhece (seções de versões futuras, `obs` do app em Electron).
    /// Voltam para o arquivo como estavam.
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            // Igual ao app em Electron: config sem `version` é tratada como a versão atual, porque o
            // `merge` sobre os padrões já traz este número. Não é a 1ª versão.
            version: CONFIG_VERSION,
            log: Log::default(),
            guide: Guide::default(),
            timer: Timer::default(),
            hud: Hud::default(),
            hotkeys: Hotkeys::default(),
            price: Price::default(),
            macros: Macros::default(),
            updates: Updates::default(),
            ui: Ui::default(),
            window: Window::default(),
            item_info: ItemInfo::default(),
            map_info: MapInfo::default(),
            regex: Regex { exact_gem_names: true, ..Regex::default() },
            pob: Pob::default(),
            follow: Follow::default(),
            extra: Map::new(),
        }
    }
}

impl AppConfig {
    /// Idioma da interface.
    pub fn lang(&self) -> UiLang {
        self.ui.lang
    }

    /// Quanto a interface se mexe. Ausente vira completo.
    pub fn motion(&self) -> Motion {
        self.ui.motion.unwrap_or_default()
    }

    /// Tamanho do texto do app. Porte do `appZoom()` do app em Electron: ausente ou 0 vira 1,1.
    pub fn app_scale(&self) -> f64 {
        self.ui
            .app_scale
            .filter(|value| value.is_finite() && *value != 0.0)
            .unwrap_or(1.1)
            .clamp(0.8, 1.6)
    }
}

// ───────────────────────── nomes que o app cria ─────────────────────────

/// Nomes dos itens que o app cria sozinho. Ficam gravados na config do jogador, então ao trocar o
/// idioma só os que ainda estão com o nome original são traduzidos (o que o jogador renomeou fica).
struct Pair {
    pt: &'static str,
    en: &'static str,
}

impl Pair {
    const fn get(&self, lang: UiLang) -> &'static str {
        match lang {
            UiLang::PtBr => self.pt,
            UiLang::En => self.en,
        }
    }
}

const MACRO_NAMES: &[(&str, Pair)] = &[
    ("m-exit", Pair { pt: "Sair para a seleção", en: "Exit to character select" }),
    ("m-dnd", Pair { pt: "Não perturbe", en: "Do not disturb" }),
    ("m-played", Pair { pt: "Tempo jogado", en: "Time played" }),
    ("m-deaths", Pair { pt: "Mortes", en: "Deaths" }),
];

const SEED_NAMES: &[(&str, Pair)] = &[
    ("seed-ms", Pair { pt: "Botas com velocidade de movimento", en: "Boots with movement speed" }),
    ("seed-res", Pair { pt: "Resistências elementais", en: "Elemental resistances" }),
    ("seed-life", Pair { pt: "Vida máxima", en: "Maximum life" }),
    ("seed-lvl", Pair { pt: "+ nível de gemas", en: "+ level of gems" }),
];

const VENDOR_CATEGORY: Pair = Pair { pt: "Vendedor", en: "Vendor" };

const ALARM_PRESETS: &[(&str, Pair)] = &[
    ("p1", Pair { pt: "Pausa rápida", en: "Quick break" }),
    ("p2", Pair { pt: "Verificar trade", en: "Check trade" }),
    ("p3", Pair { pt: "Sessão de farm", en: "Farm session" }),
    ("p4", Pair { pt: "Hora de descansar", en: "Time to rest" }),
];

fn pair_of(table: &'static [(&'static str, Pair)], id: &str) -> Option<&'static Pair> {
    table.iter().find(|(k, _)| *k == id).map(|(_, p)| p)
}

/// Nome de um alarme pronto no idioma pedido (usado pela aba Ferramentas).
pub fn alarm_preset_name(id: &str, lang: UiLang) -> Option<&'static str> {
    pair_of(ALARM_PRESETS, id).map(|p| p.get(lang))
}

/// Traduz o texto se ele ainda é o nome original (em qualquer idioma) do item pronto.
fn swap_name(text: &str, pair: Option<&Pair>, to: UiLang) -> String {
    match pair {
        Some(p) if text == p.pt || text == p.en => p.get(to).to_owned(),
        _ => text.to_owned(),
    }
}

/// Deixa os nomes prontos (macros, buscas iniciais) no idioma `to`.
pub fn translate_defaults(config: &mut AppConfig, to: UiLang) {
    for item in &mut config.macros.items {
        item.label = swap_name(&item.label, pair_of(MACRO_NAMES, &item.id), to);
    }
    for saved in &mut config.regex.saved {
        if let Some(pair) = pair_of(SEED_NAMES, &saved.id) {
            saved.name = swap_name(&saved.name, Some(pair), to);
            saved.category = swap_name(&saved.category, Some(&VENDOR_CATEGORY), to);
        }
    }
}

/// Buscas iniciais do vendedor, no idioma pedido.
fn seed_strings(lang: UiLang) -> Vec<SavedString> {
    let variants: &[(&str, &[&str])] = &[
        ("seed-ms", &[r#""movement speed""#]),
        ("seed-res", &[r#""to (fire|cold|lightning) res""#, r#""all elemental res""#]),
        ("seed-life", &[r#""to maximum life""#]),
        ("seed-lvl", &[r#""level of all""#]),
    ];
    variants
        .iter()
        .map(|(id, vars)| SavedString {
            id: (*id).to_owned(),
            name: pair_of(SEED_NAMES, id).map(|p| p.get(lang)).unwrap_or(id).to_owned(),
            category: VENDOR_CATEGORY.get(lang).to_owned(),
            variants: vars.iter().map(|v| (*v).to_owned()).collect(),
            ..SavedString::default()
        })
        .collect()
}

// ─────────────────────────────── migrações ───────────────────────────────

/// Resultado de abrir a config: o que usar e se o arquivo precisa ser regravado.
#[derive(Debug, Clone, PartialEq)]
pub struct Prepared {
    pub config: AppConfig,
    pub save: bool,
    /// O arquivo tinha valor que não dava para ler e foi trocado pelo padrão: quem regrava guarda o original antes.
    pub repaired: bool,
    /// Migrações e ajustes aplicados, em ordem — vão para o `debug.log`.
    pub applied: Vec<String>,
}

/// Abre a config gravada (ou `None` na 1ª vez), aplica os padrões, o idioma e as migrações.
///
/// Porte de `ConfigService.load()` do app em Electron, na mesma ordem: idioma → v2…v8 → buscas iniciais.
pub fn prepare(stored: Option<&Value>, system_lang: UiLang) -> Prepared {
    let mut applied = Vec::new();
    let empty = Map::new();
    let stored_obj = stored.and_then(Value::as_object);

    // Padrões + o que estava gravado, campo por campo: porte literal do `merge()` do app em Electron.
    // Seção ausente no arquivo mantém o padrão inteiro — e é disso que as migrações dependem.
    let mut defaults = serde_json::to_value(AppConfig::default()).expect("padrões viram JSON");
    // A seção `pob` vazia não é gravada, mas o conserto de valor estranho (`fit`) precisa do modelo dela.
    defaults["pob"] = serde_json::to_value(Pob::default()).expect("padrões viram JSON");
    // A `follow` também (só vai para o arquivo fora do padrão).
    defaults["follow"] = serde_json::to_value(Follow::default()).expect("padrões viram JSON");
    let (mut config, repaired) = match stored {
        Some(value) => read_stored(&defaults, value, &mut applied),
        None => (AppConfig::default(), false),
    };

    let stored_lang = stored_obj
        .unwrap_or(&empty)
        .get("ui")
        .and_then(Value::as_object)
        .and_then(|ui| ui.get("lang"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());

    if stored_lang.is_none() {
        // 1ª abertura (ou config antiga sem idioma): segue o idioma do sistema; quem já usava o app
        // em português continua em português.
        let first = stored_obj.map(Map::is_empty).unwrap_or(true);
        let lang = if first { system_lang } else { UiLang::PtBr };
        config.ui.lang = lang;
        translate_defaults(&mut config, lang);
        applied.push(format!(
            "idioma definido: {} ({})",
            lang.tag(),
            if first { "1ª abertura" } else { "config sem idioma" }
        ));
    }

    if config.version < 2 {
        // v2: omnikey passa a vir ligada, no CapsLock (padrão do Exile-UI).
        config.version = 2;
        if config.hotkeys.omnikey.is_empty() {
            config.hotkeys.omnikey = "Capslock".into();
        }
        config.item_info.omnikey = true;
        applied.push("v2: omnikey ligada no CapsLock".into());
    }

    if config.version < 3 {
        // v3: a opção "inglês + português" saiu; vira só inglês (como no cliente do jogo).
        config.version = 3;
        if config.ui.game_names != GameNames::Pt {
            config.ui.game_names = GameNames::En;
        }
        applied.push("v3: nomes do jogo em en ou pt".into());
    }

    if config.version < 4 {
        // v4: atalhos padrão F5 (hideout) e F3 (menu de macros), sem apagar o que o jogador escolheu.
        config.version = 4;
        if config.hotkeys.hideout.is_empty() {
            config.hotkeys.hideout = "F5".into();
        }
        if config.hotkeys.macro_menu.is_empty() {
            config.hotkeys.macro_menu = "F3".into();
        }
        applied.push("v4: atalhos F5 e F3".into());
    }

    if config.version < 5 {
        // v5: interesse de farm por mod; começa com o modelo "Currency".
        config.version = 5;
        config.map_info.interest = BTreeMap::from([
            ("001".to_owned(), 2),
            ("002".to_owned(), 2),
            ("005".to_owned(), 2),
        ]);
        config.map_info.farm_profile = "Currency".into();
        applied.push("v5: perfil de farm Currency".into());
    }

    if config.version < 6 {
        // v6: raridade, quantidade, pack size e waystones são propriedades do waystone, não mods.
        // As estrelas dos mods antigos passam para as propriedades; mínimo sem estrela ganha 1.
        config.version = 6;
        config.map_info.interest = move_to_properties(&config.map_info.interest, &config.map_info.mins);
        for profile in config.map_info.farm_profiles.values_mut() {
            profile.interest = move_to_properties(&profile.interest, &profile.mins);
        }
        applied.push("v6: estrelas dos mods viram propriedades do waystone".into());
    }

    if config.version < 7 {
        // v7: interesse passa a ter 3 estrelas (antes: 1 = desejável, 2 = prioritário) → 2 e 3.
        config.version = 7;
        config.map_info.interest = bump_stars(&config.map_info.interest);
        for profile in config.map_info.farm_profiles.values_mut() {
            profile.interest = bump_stars(&profile.interest);
        }
        applied.push("v7: escala de interesse vai a 3 estrelas".into());
    }

    if config.version < 8 {
        // v8: o tamanho dos overlays 100% passa a ser o que era 80% (o visual continua igual).
        //
        // O 0,8 aqui é histórico: converte o que as versões antigas do app em Electron
        // gravaram, quando 100% valia 0,8. Ele **não** acompanha o `overlay::BASE_SCALE` da
        // migração (0,90); mexer aqui mudaria o número guardado no `config.json`, que é o
        // mesmo arquivo do app publicado.
        config.version = 8;
        config.hud.scale = ((config.hud.scale / 0.8) * 20.0).round() / 20.0;
        config.hud.scale = config.hud.scale.clamp(0.6, 1.6);
        applied.push(format!("v8: tamanho dos overlays recalculado para {}", config.hud.scale));
    }

    if !config.regex.seeded {
        let mut seeds = seed_strings(config.ui.lang);
        seeds.append(&mut config.regex.saved);
        config.regex.saved = seeds;
        config.regex.seeded = true;
        applied.push("buscas iniciais do vendedor adicionadas".into());
    }

    // Grava os padrões novos (ex.: macros) para o resto do app enxergá-los.
    let save = match stored {
        Some(value) => serde_json::to_value(&config).ok().as_ref() != Some(value),
        None => true,
    };

    Prepared { config, save, repaired, applied }
}

/// Lê a config gravada sobre os padrões **sem nunca perder tudo por um valor só**.
///
/// A 0.6.0 grava o que o JavaScript der (um decimal onde aqui o campo é inteiro, um `null`, um texto), e antes um valor
/// desses fazia a leitura inteira falhar: tudo voltava ao padrão, e o app regravava por cima. Agora, em ordem: (1) cada
/// campo que os padrões conhecem volta ao tipo do padrão (decimal arredondado; tipo errado, o padrão do campo); (2) o que
/// nem assim lê leva só a sua seção ao padrão. O `true` diz que algo foi trocado: quem grava guarda o original antes.
fn read_stored(defaults: &Value, stored: &Value, applied: &mut Vec<String>) -> (AppConfig, bool) {
    let mut merged = merge(defaults, stored);
    let err = match AppConfig::deserialize(&merged) {
        Ok(config) => return (config, false),
        Err(err) => err,
    };
    applied.push(format!("config com valor ilegível ({err}): o campo volta ao padrão"));
    fit(&mut merged, defaults);
    if let Ok(config) = AppConfig::deserialize(&merged) {
        return (config, true);
    }
    if let (Some(fields), Some(sections)) = (merged.as_object_mut(), defaults.as_object()) {
        for (key, default) in sections {
            let Some(section) = fields.get(key) else { continue };
            let mut probe = defaults.clone();
            probe[key] = section.clone();
            if AppConfig::deserialize(&probe).is_err() {
                applied.push(format!("seção {key} ilegível, usando os padrões dela"));
                fields.insert(key.clone(), default.clone());
            }
        }
    }
    let config = AppConfig::deserialize(&merged).unwrap_or_else(|err| {
        applied.push(format!("config ilegível, usando os padrões ({err})"));
        AppConfig::default()
    });
    (config, true)
}

/// Devolve a `value` o tipo de `model` (o padrão do mesmo campo), descendo nos objetos que o padrão conhece. Campo
/// inteiro aceita qualquer número, arredondado; valor do tipo errado vira o padrão. O que o padrão não descreve
/// (chaves desconhecidas, mapas, opcionais ausentes) fica como está.
fn fit(value: &mut Value, model: &Value) {
    match (model, &*value) {
        (Value::Object(model), Value::Object(_)) => {
            for (key, inner) in model {
                if let Some(slot) = value.get_mut(key) {
                    fit(slot, inner);
                }
            }
        }
        (Value::Number(n), _) if !n.is_f64() => {
            *value = tolerant::int::<i64>(value).map_or_else(|| model.clone(), Value::from);
        }
        (Value::Null, _)
        | (Value::Number(_), Value::Number(_))
        | (Value::Bool(_), Value::Bool(_))
        | (Value::String(_), Value::String(_))
        | (Value::Array(_), Value::Array(_)) => {}
        _ => *value = model.clone(),
    }
}

/// Leitura tolerante dos números e marcas que a 0.6.0 grava: o JavaScript só conhece `Number`, então um campo que
/// aqui é inteiro pode chegar com decimal. Nada daqui derruba a leitura da config.
mod tolerant {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer};
    use serde_json::Value;

    use super::{SlotWanted, WantedMod};

    /// Um número qualquer como inteiro do tipo pedido: decimal arredondado. Não-número ou fora da faixa: `None`.
    pub(super) fn int<T: TryFrom<i64>>(value: &Value) -> Option<T> {
        let whole = match value.as_i64() {
            Some(whole) => whole,
            None => {
                let real = value.as_f64().filter(|real| real.is_finite() && real.abs() < 9.0e15)?;
                real.round() as i64
            }
        };
        T::try_from(whole).ok()
    }

    /// Campo inteiro: o que não for número cai no padrão do tipo (o mesmo do `Default` da estrutura).
    pub(super) fn number<'de, D, T>(from: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: TryFrom<i64> + Default,
    {
        Ok(int(&Value::deserialize(from)?).unwrap_or_default())
    }

    /// Campo de texto: o que não for texto cai no vazio (o padrão de quem o usa).
    pub(super) fn text<'de, D: Deserializer<'de>>(from: D) -> Result<String, D::Error> {
        Ok(match Value::deserialize(from)? {
            Value::String(text) => text,
            _ => String::new(),
        })
    }

    /// Campo inteiro opcional: o que não for número fica ausente.
    pub(super) fn optional_number<'de, D, T>(from: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: TryFrom<i64>,
    {
        Ok(int(&Value::deserialize(from)?))
    }

    /// Mapa de números (notas, interesse, mínimos): ausente quer dizer "sem valor", então a entrada estranha sai.
    pub(super) fn number_map<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, i64>, D::Error> {
        let Value::Object(fields) = Value::deserialize(from)? else { return Ok(BTreeMap::new()) };
        Ok(fields.iter().filter_map(|(key, value)| Some((key.clone(), int(value)?))).collect())
    }

    /// O que cada slot exige (`pob.wanted`): o slot que não for um objeto sai.
    pub(super) fn wanted_map<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, SlotWanted>, D::Error> {
        let Value::Object(fields) = Value::deserialize(from)? else { return Ok(BTreeMap::new()) };
        Ok(fields.into_iter().filter_map(|(slot, value)| Some((slot, SlotWanted::deserialize(value).ok()?))).collect())
    }

    /// Os modificadores de um slot: a entrada sem chave ou sem mínimo válido sai, e a repetida também.
    pub(super) fn wanted_mods<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<WantedMod>, D::Error> {
        let Value::Array(list) = Value::deserialize(from)? else { return Ok(Vec::new()) };
        let mut out: Vec<WantedMod> = Vec::new();
        for entry in list {
            let Ok(entry) = WantedMod::deserialize(entry) else { continue };
            if !entry.key.is_empty() && entry.min.is_finite() && !out.iter().any(|known| known.key == entry.key) {
                out.push(entry);
            }
        }
        Ok(out)
    }

    /// Uma lista de chaves: o que não for texto sai, e o vazio e o repetido também.
    pub(super) fn keys<'de, D: Deserializer<'de>>(from: D) -> Result<Vec<String>, D::Error> {
        let Value::Array(list) = Value::deserialize(from)? else { return Ok(Vec::new()) };
        let mut out: Vec<String> = Vec::new();
        for entry in list {
            match entry {
                Value::String(key) if !key.is_empty() && !out.contains(&key) => out.push(key),
                _ => {}
            }
        }
        Ok(out)
    }

    /// Mapa de marcas (escondidos): a entrada que não for `true`/`false` sai.
    pub(super) fn flag_map<'de, D: Deserializer<'de>>(from: D) -> Result<BTreeMap<String, bool>, D::Error> {
        let Value::Object(fields) = Value::deserialize(from)? else { return Ok(BTreeMap::new()) };
        Ok(fields.iter().filter_map(|(key, value)| Some((key.clone(), value.as_bool()?))).collect())
    }
}

/// Funde `over` sobre `base`, descendo nos objetos — porte do `merge()` do `config.service.ts`.
///
/// Objeto desce; lista e valor simples substituem; `null` não apaga o padrão.
fn merge(base: &Value, over: &Value) -> Value {
    match over {
        Value::Null => base.clone(),
        Value::Object(fields) => {
            let Some(base_fields) = base.as_object() else {
                return over.clone();
            };
            let mut out = base_fields.clone();
            for (key, value) in fields {
                let merged = match out.get(key) {
                    Some(current) if current.is_object() => merge(current, value),
                    _ => value.clone(),
                };
                out.insert(key.clone(), merged);
            }
            Value::Object(out)
        }
        _ => over.clone(),
    }
}

/// v6: move a estrela do mod antigo para a propriedade do waystone; mínimo sem estrela ganha 1.
fn move_to_properties(
    interest: &BTreeMap<String, i64>,
    mins: &BTreeMap<String, i64>,
) -> BTreeMap<String, i64> {
    const MOVE: &[(&str, &str)] = &[
        ("002", "p-rarity"),
        ("001", "p-quantity"),
        ("005", "p-pack"),
        ("202", "p-waystones"),
    ];
    let mut out = interest.clone();
    for (from, to) in MOVE {
        let value = out.get(*from).copied().unwrap_or(0);
        if value != 0 && out.get(*to).copied().unwrap_or(0) == 0 {
            out.insert((*to).to_owned(), value);
        }
    }
    for (key, value) in mins {
        let property = format!("p-{key}");
        if *value > 0 && out.get(&property).copied().unwrap_or(0) == 0 {
            out.insert(property, 1);
        }
    }
    out
}

/// v7: 1 estrela vira 2, 2 vira 3; o resto fica.
fn bump_stars(interest: &BTreeMap<String, i64>) -> BTreeMap<String, i64> {
    interest
        .iter()
        .map(|(k, v)| (k.clone(), if *v > 0 { (*v + 1).min(3) } else { *v }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn primeira_abertura_segue_o_idioma_do_sistema() {
        let em_ingles = prepare(None, UiLang::En);
        assert_eq!(em_ingles.config.ui.lang, UiLang::En);
        assert!(em_ingles.save, "a 1ª abertura precisa gravar o arquivo");
        // Os nomes prontos vêm traduzidos; o que não é nome pronto (Hideout, AFK) fica.
        let labels: Vec<_> = em_ingles.config.macros.items.iter().map(|m| m.label.as_str()).collect();
        assert!(labels.contains(&"Exit to character select"), "{labels:?}");
        assert!(labels.contains(&"Hideout"), "{labels:?}");
        let seeds: Vec<_> = em_ingles.config.regex.saved.iter().map(|s| s.name.as_str()).collect();
        assert!(seeds.contains(&"Boots with movement speed"), "{seeds:?}");
        assert!(em_ingles.config.regex.saved.iter().all(|s| s.category == "Vendor"));

        let em_portugues = prepare(None, UiLang::PtBr);
        assert_eq!(em_portugues.config.ui.lang, UiLang::PtBr);
        assert_eq!(em_portugues.config.regex.saved[0].name, "Botas com velocidade de movimento");
    }

    #[test]
    fn config_antiga_sem_idioma_fica_em_portugues() {
        let stored = json!({ "hud": { "scale": 0.8 } });
        let out = prepare(Some(&stored), UiLang::En);
        assert_eq!(out.config.ui.lang, UiLang::PtBr, "quem já usava o app continua em português");
    }

    #[test]
    fn nome_renomeado_pelo_jogador_nao_e_traduzido() {
        let stored = json!({ "macros": { "items": [{ "id": "m-exit", "label": "Voltar", "command": "/exit" }] } });
        let out = prepare(Some(&stored), UiLang::En);
        assert_eq!(out.config.macros.items[0].label, "Voltar");
    }

    #[test]
    fn migra_v1_ate_v8() {
        let stored = json!({
            "version": 1,
            "ui": { "lang": "pt-BR", "gameNames": "ptBR" },
            "hotkeys": { "omnikey": "", "hideout": "", "macroMenu": "" },
            "hud": { "scale": 0.8 },
            "mapInfo": { "mins": { "rarity": 50 } },
        });
        let out = prepare(Some(&stored), UiLang::PtBr);
        let c = &out.config;
        assert_eq!(c.version, CONFIG_VERSION);
        // v2
        assert_eq!(c.hotkeys.omnikey, "Capslock");
        assert!(c.item_info.omnikey);
        // v3: `ptBR` não é `pt`, então vira `en`
        assert_eq!(c.ui.game_names, GameNames::En);
        // v4
        assert_eq!(c.hotkeys.hideout, "F5");
        assert_eq!(c.hotkeys.macro_menu, "F3");
        // v5 põe 001/002/005 = 2; v6 move para as propriedades; v7 soma 1 → 3
        assert_eq!(c.map_info.interest.get("p-quantity"), Some(&3));
        assert_eq!(c.map_info.interest.get("p-rarity"), Some(&3));
        assert_eq!(c.map_info.interest.get("p-pack"), Some(&3));
        assert_eq!(c.map_info.farm_profile, "Currency");
        // v8: 0,8 ÷ 0,8 = 1
        assert!((c.hud.scale - 1.0).abs() < 1e-9, "scale = {}", c.hud.scale);
        assert!(out.applied.len() >= 7, "migrações aplicadas: {:?}", out.applied);
    }

    #[test]
    fn v8_arredonda_de_vinte_em_vinte_e_respeita_os_limites() {
        for (antes, depois) in [(0.8, 1.0), (1.0, 1.25), (0.4, 0.6), (1.6, 1.6), (0.6, 0.75)] {
            let stored = json!({ "version": 7, "ui": { "lang": "en" }, "hud": { "scale": antes } });
            let out = prepare(Some(&stored), UiLang::PtBr);
            assert!(
                (out.config.hud.scale - depois).abs() < 1e-9,
                "{antes} deveria virar {depois}, virou {}",
                out.config.hud.scale
            );
        }
    }

    #[test]
    fn v6_move_estrela_do_mod_sem_pisar_na_propriedade_existente() {
        let stored = json!({
            "version": 5,
            "ui": { "lang": "en" },
            "mapInfo": { "interest": { "002": 1, "p-rarity": 2 }, "mins": { "pack": 10 } },
        });
        let out = prepare(Some(&stored), UiLang::PtBr);
        let interest = &out.config.map_info.interest;
        // p-rarity já valia 2 e não é sobrescrito; v7 sobe para 3.
        assert_eq!(interest.get("p-rarity"), Some(&3));
        // mínimo de pack sem estrela ganha 1 na v6 e vira 2 na v7.
        assert_eq!(interest.get("p-pack"), Some(&2));
    }

    #[test]
    fn config_sem_version_nao_migra() {
        // Mesmo comportamento do app em Electron: o `merge` sobre os padrões já traz a versão atual.
        let stored = json!({ "ui": { "lang": "en" }, "hud": { "scale": 0.8 }, "regex": { "seeded": true } });
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.version, CONFIG_VERSION);
        assert!((out.config.hud.scale - 0.8).abs() < 1e-9, "scale não deve ser recalculado");
        assert!(out.applied.is_empty(), "nada a aplicar: {:?}", out.applied);
    }

    /// O app em Electron grava a posição do HUD em `hud.pos`, com `posH` e `posV` ao lado
    /// (`main.cjs` → `saveHudPosition`). Antes de a seção `hud` ganhar o `extra`, as três sumiam
    /// na primeira vez que a versão em Rust regravasse o arquivo — e o jogador perdia a posição.
    #[test]
    fn a_posicao_do_hud_sobrevive_a_regravacao() {
        let primeira = prepare(None, UiLang::PtBr);
        let mut stored = serde_json::to_value(&primeira.config).unwrap();
        stored["hud"]["pos"] = json!({ "x": 100, "y": 900 });
        stored["hud"]["posH"] = json!(134);
        stored["hud"]["posV"] = json!(3);

        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.hud.pos, Some(Position { x: 100, y: 900 }));
        assert_eq!(out.config.hud.pos_h, Some(134));
        assert_eq!(out.config.hud.pos_v, Some(3));

        let gravado = serde_json::to_value(&out.config).unwrap();
        assert_eq!(gravado["hud"]["pos"], json!({ "x": 100, "y": 900 }));
        assert_eq!(gravado["hud"]["posH"], json!(134));
        assert_eq!(gravado["hud"]["posV"], json!(3));
    }

    /// Chave que nenhum dos dois apps conhece, **dentro** de `hud`: também volta intacta.
    #[test]
    fn chave_desconhecida_dentro_do_hud_volta_intacta() {
        let primeira = prepare(None, UiLang::PtBr);
        let mut stored = serde_json::to_value(&primeira.config).unwrap();
        stored["hud"]["algoDoFuturo"] = json!({ "a": 1 });
        let out = prepare(Some(&stored), UiLang::PtBr);
        let gravado = serde_json::to_value(&out.config).unwrap();
        assert_eq!(gravado["hud"]["algoDoFuturo"], json!({ "a": 1 }));
    }

    #[test]
    fn secoes_desconhecidas_voltam_intactas() {
        // `obs` saiu do escopo da migração, mas o app em Electron ainda lê essa chave.
        let primeira = prepare(None, UiLang::PtBr);
        let mut stored = serde_json::to_value(&primeira.config).unwrap();
        let obj = stored.as_object_mut().unwrap();
        obj.insert("obs".into(), json!({ "enabled": true, "port": 47631, "key": "abc" }));
        obj.insert("secaoDoFuturo".into(), json!({ "x": 1 }));

        let out = prepare(Some(&stored), UiLang::PtBr);
        let gravado = serde_json::to_value(&out.config).unwrap();
        assert_eq!(gravado.get("obs"), stored.get("obs"));
        assert_eq!(gravado.get("secaoDoFuturo"), stored.get("secaoDoFuturo"));
        assert!(!out.save, "nada mudou: não precisa regravar");
        assert!(out.applied.is_empty(), "nada a aplicar: {:?}", out.applied);
    }

    /// A seção do comparador com o PoB2, com o formato da PR do `upstream`: a pasta é lida, o resto volta intacto, e
    /// valor do tipo errado cai no padrão (vazio: o Guia procura sozinho).
    #[test]
    fn a_secao_pob_le_a_pasta_e_devolve_o_resto_da_pr() {
        let stored = json!({
            "version": 8, "ui": { "lang": "pt-BR" },
            "pob": { "enabled": true, "pobPath": "/opt/pob2", "activeProfileId": "pob-1", "profiles": [{ "id": "pob-1" }],
                     "overlayPosition": "cursor" }
        });
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.pob.pob_path, "/opt/pob2");
        let gravado = serde_json::to_value(&out.config).unwrap();
        assert_eq!(gravado["pob"], stored["pob"], "as chaves da PR que o Guia não usa voltam como estavam");
        let estranho = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "pob": { "pobPath": 42, "enabled": false } });
        let out = prepare(Some(&estranho), UiLang::PtBr);
        assert_eq!(out.config.pob.pob_path, "", "número no lugar da pasta vira vazio");
        assert_eq!(out.config.pob.extra.get("enabled"), Some(&json!(false)));
        let secao_estranha = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "pob": "texto" });
        assert!(prepare(Some(&secao_estranha), UiLang::PtBr).config.pob.is_unset(), "a seção inteira estranha vira o padrão");
        assert_eq!(prepare(None, UiLang::PtBr).config.pob.pob_path, "", "de fábrica, procura sozinho");
    }

    /// A habilidade principal escolhida no Guia, por build: volta como foi gravada, e o que não é número sai.
    #[test]
    fn a_habilidade_principal_fica_por_build() {
        let stored = json!({
            "version": 8, "ui": { "lang": "pt-BR" },
            "pob": { "pobPath": "", "mainSkills": { "/b/oracle.xml": 3, "/b/x.xml": "dois", "/b/y.xml": 0 } }
        });
        let mut pob = prepare(Some(&stored), UiLang::PtBr).config.pob;
        assert_eq!(pob.main_skill("/b/oracle.xml"), Some(3));
        assert_eq!(pob.main_skill("/b/x.xml"), None, "texto no lugar do número sai");
        assert_eq!(pob.main_skill("/b/y.xml"), None, "zero é o do PoB2");
        assert!(pob.set_main_skill("/b/nova.xml", Some(2)));
        assert!(!pob.set_main_skill("/b/nova.xml", Some(2)), "a mesma escolha não muda nada");
        assert!(pob.set_main_skill("/b/oracle.xml", None), "voltar ao do PoB2 apaga a entrada");
        assert_eq!(serde_json::to_value(&pob).unwrap()["mainSkills"], json!({ "/b/nova.xml": 2, "/b/y.xml": 0 }));
        assert!(serde_json::to_value(Pob::default()).unwrap().get("mainSkills").is_none(), "vazio não vai para o arquivo");
    }

    #[test]
    fn o_que_o_item_precisa_ter_fica_por_slot() {
        let guardado = json!({
            "Boots": { "mods": [{ "key": "a", "min": 30 }, { "key": "b", "min": 2.1 }, { "key": "c", "min": 5 }], "atLeast": 2, "nova": true },
            "Ring 1": { "mods": [{ "key": "a", "min": "muito" }, 5, { "key": "", "min": 1 }, { "key": "b", "min": 4 }, { "key": "b", "min": 9 }], "atLeast": "x" },
            "Belt": 7
        });
        let stored = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "pob": { "pobPath": "", "wanted": guardado } });
        let mut pob = prepare(Some(&stored), UiLang::PtBr).config.pob;
        let chaves = |pob: &Pob, slot: &str| pob.wanted[slot].mods.iter().map(|m| (m.key.clone(), m.min)).collect::<Vec<_>>();
        assert_eq!(chaves(&pob, "Boots"), [("a".into(), 30.0), ("b".into(), 2.1), ("c".into(), 5.0)]);
        assert_eq!(pob.wanted["Boots"].at_least, Some(2));
        assert_eq!(chaves(&pob, "Ring 1"), [("b".into(), 4.0)], "o estranho e o repetido saem, sem derrubar o resto");
        assert!(!pob.wanted.contains_key("Belt"));
        assert!(!pob.is_unset());

        // A regra "pelo menos 2" some quando sobram dois; a chave que o app não conhece fica.
        pob.edit_wanted("Boots", |slot| slot.mods.retain(|m| m.key != "c"));
        assert_eq!(pob.wanted["Boots"].at_least, None);
        pob.edit_wanted("Boots", |slot| slot.mods.clear());
        assert_eq!(serde_json::to_value(&pob.wanted["Boots"]).unwrap(), json!({ "mods": [], "nova": true }));
        // Sem nada guardado, o slot sai, e a seção vazia não vai para o arquivo.
        pob.edit_wanted("Ring 1", |slot| slot.mods.clear());
        assert!(!pob.wanted.contains_key("Ring 1"));
        pob.edit_wanted("Helmet", |slot| slot.mods.push(WantedMod { key: "a".into(), min: 1.0 }));
        assert_eq!(serde_json::to_value(&pob).unwrap()["wanted"]["Helmet"], json!({ "mods": [{ "key": "a", "min": 1.0 }] }));
    }

    #[test]
    fn o_que_o_item_nao_pode_ter_e_os_encaixes_ficam_por_slot() {
        let guardado = json!({
            "Boots": { "mods": [], "blocked": ["a", 5, "", "b", "a"], "sockets": 1 },
            "Gloves": { "mods": [], "blocked": "a", "sockets": "dois" }
        });
        let stored = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "pob": { "pobPath": "", "wanted": guardado } });
        let mut pob = prepare(Some(&stored), UiLang::PtBr).config.pob;
        assert_eq!((pob.wanted["Boots"].blocked.join(","), pob.wanted["Boots"].sockets), ("a,b".into(), Some(1)));
        assert_eq!((pob.wanted["Gloves"].blocked.len(), pob.wanted["Gloves"].sockets), (0, None), "o estranho cai no padrão");
        assert_eq!(
            serde_json::to_value(&pob.wanted["Boots"]).unwrap(),
            json!({ "mods": [], "blocked": ["a", "b"], "sockets": 1 })
        );
        pob.edit_wanted("Boots", |slot| slot.blocked.clear());
        assert_eq!(pob.wanted["Boots"].sockets, Some(1), "só com os encaixes, o slot continua");
        pob.edit_wanted("Boots", |slot| slot.sockets = Some(0));
        assert!(!pob.wanted.contains_key("Boots"), "zero encaixes é não pedir nada");
    }

    #[test]
    fn abrir_duas_vezes_nao_muda_mais_nada() {
        let primeira = prepare(None, UiLang::En);
        let gravado = serde_json::to_value(&primeira.config).unwrap();
        let segunda = prepare(Some(&gravado), UiLang::En);
        assert_eq!(segunda.config, primeira.config);
        assert!(!segunda.save, "a 2ª abertura não deve regravar");
        assert_eq!(
            segunda.config.regex.saved.len(),
            4,
            "as buscas iniciais não podem ser adicionadas duas vezes"
        );
    }

    /// As duas telas que mexem na opacidade do HUD gravam o mesmo número, dentro da faixa.
    #[test]
    fn a_opacidade_do_hud_fica_na_faixa() {
        let mut hud = Hud::default();
        for (pedido, fica) in [(0.0, 0.4), (0.94, 0.94), (0.731, 0.74), (2.0, 1.0), (f64::NAN, 1.0)] {
            hud.set_opacity(pedido);
            assert!((hud.opacity - fica).abs() < 1e-9, "{pedido} virou {}", hud.opacity);
        }
        for (no_arquivo, mostra) in [(0.6, 0.6), (0.0, 1.0), (-3.0, 1.0), (7.0, 1.0), (f64::NAN, 1.0)] {
            hud.opacity = no_arquivo;
            assert!((hud.shown_opacity() - mostra).abs() < 1e-9, "{no_arquivo} mostrou {}", hud.shown_opacity());
        }
    }

    #[test]
    fn numero_nao_perde_precisao_na_ida_e_volta() {
        // 0,4 e 1,1 em f32 viram 0,4000000060 e 1,1000000238 no arquivo; por isso a config usa f64.
        let padrao = AppConfig::default();
        let texto = serde_json::to_string_pretty(&padrao).unwrap();
        assert!(texto.contains("\"opacity\": 0.4,"), "{texto}");
        assert!(texto.contains("\"appScale\": 1.1"), "{texto}");
        let volta: AppConfig = serde_json::from_str(&texto).unwrap();
        assert_eq!(volta, padrao);
    }

    #[test]
    fn padroes_batem_com_o_app_atual() {
        let c = AppConfig::default();
        assert_eq!(c.version, 8);
        assert_eq!(c.price.stat_range, 10);
        assert_eq!(c.price.listing, Listing::Securable);
        assert_eq!(c.price.core_currency, CoreCurrency::Exalted);
        assert_eq!(c.timer.afk_seconds, 10);
        assert_eq!(c.hotkeys.regex_menu, "F6");
        assert_eq!(c.hotkeys.price_check, "Ctrl+Alt+D");
        assert_eq!(c.hotkeys.price_locked, "Ctrl+D");
        assert_eq!(c.map_info.profile, "Padrão");
        assert_eq!(c.map_info.interest.get("p-quantity"), Some(&3));
        assert_eq!(c.macros.items.len(), 6);
        assert!(c.regex.exact_gem_names);
        assert!(!c.regex.seeded);
        assert_eq!(c.window.disable_gpu, Some(false));
        assert_eq!(c.ui.app_scale, Some(1.1));
        assert!((c.app_scale() - 1.1).abs() < 1e-9);
        let mut sem = c.clone();
        sem.ui.app_scale = None;
        assert!((sem.app_scale() - 1.1).abs() < 1e-9, "sem valor, vale 1,1");
        sem.ui.app_scale = Some(9.0);
        assert!((sem.app_scale() - 1.6).abs() < 1e-9, "acima do limite, prende em 1,6");
    }

    #[test]
    fn valor_estranho_em_campo_fechado_cai_no_padrao() {
        let stored = json!({
            "version": 8,
            "ui": { "lang": "klingon" },
            "regex": { "seeded": true },
            "price": { "listing": "qualquer-coisa", "coreCurrency": 42, "league": "Rise of the Abyssal" },
        });
        let out = prepare(Some(&stored), UiLang::En);
        assert_eq!(out.config.ui.lang, UiLang::PtBr);
        assert_eq!(out.config.price.listing, Listing::Securable);
        assert_eq!(out.config.price.core_currency, CoreCurrency::Exalted);
        // O resto do arquivo tem de sobreviver: um campo estranho não pode zerar a config inteira.
        assert_eq!(out.config.price.league, "Rise of the Abyssal");
        assert!(
            !out.applied.iter().any(|passo| passo.contains("ilegível")),
            "nada de recusar o arquivo: {:?}",
            out.applied
        );
    }

    /// O ajuste de animações é chave só do porte: sem escolha ele não aparece no arquivo que os dois
    /// apps dividem, valor estranho cai no padrão e a escolha do jogador volta igual.
    #[test]
    fn as_animacoes_so_vao_para_o_arquivo_quando_o_jogador_escolhe() {
        let limpa = AppConfig::default();
        assert_eq!(limpa.motion(), Motion::Full);
        let gravada = serde_json::to_value(&limpa).unwrap();
        assert!(gravada["ui"].get("motion").is_none(), "sem escolha, nada de chave nova");

        let com = |valor: serde_json::Value| {
            let stored = json!({
                "version": 8, "ui": { "lang": "pt-BR", "motion": valor }, "regex": { "seeded": true },
            });
            prepare(Some(&stored), UiLang::PtBr).config
        };
        assert_eq!(com(json!("subtle")).motion(), Motion::Subtle);
        assert_eq!(com(json!("off")).motion(), Motion::Off);
        assert_eq!(com(json!("turbo")).motion(), Motion::Full, "valor estranho cai no padrão");
        assert_eq!(com(json!(7)).motion(), Motion::Full);
        assert_eq!(com(json!(null)).motion(), Motion::Full);
        let volta = serde_json::to_value(com(json!("off"))).unwrap();
        assert_eq!(volta["ui"]["motion"], json!("off"));
    }

    #[test]
    fn secao_pela_metade_mantem_o_resto_do_padrao() {
        // É disso que as migrações dependem: `mapInfo` só com `mins` não apaga o `interest` padrão.
        let stored = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "regex": { "seeded": true }, "mapInfo": { "mins": { "rarity": 50 } } });
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.map_info.interest.get("p-quantity"), Some(&3));
        assert_eq!(out.config.map_info.mins.get("rarity"), Some(&50));
        assert_eq!(out.config.map_info.profile, "Padrão");
    }

    #[test]
    fn null_no_arquivo_nao_apaga_o_padrao() {
        let stored = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "regex": { "seeded": true }, "hotkeys": null });
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.hotkeys.omnikey, "Capslock");
    }

    #[test]
    fn lista_no_arquivo_substitui_a_lista_padrao() {
        let stored = json!({
            "version": 8,
            "ui": { "lang": "pt-BR" },
            "regex": { "seeded": true },
            "macros": { "items": [{ "id": "meu", "label": "Meu", "command": "/x" }] },
        });
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.macros.items.len(), 1, "lista é substituída, não misturada");
    }

    #[test]
    fn alarmes_prontos_traduzem() {
        assert_eq!(alarm_preset_name("p1", UiLang::PtBr), Some("Pausa rápida"));
        assert_eq!(alarm_preset_name("p1", UiLang::En), Some("Quick break"));
        assert_eq!(alarm_preset_name("inexistente", UiLang::En), None);
    }

    #[test]
    fn trocar_idioma_traduz_os_nomes_prontos_nos_dois_sentidos() {
        let mut c = AppConfig::default();
        c.regex.saved = seed_strings(UiLang::PtBr);
        translate_defaults(&mut c, UiLang::En);
        assert_eq!(c.regex.saved[0].name, "Boots with movement speed");
        translate_defaults(&mut c, UiLang::PtBr);
        assert_eq!(c.regex.saved[0].name, "Botas com velocidade de movimento");
    }

    /// Os Ajustes da Campanha e a aba Mapas regravam estas seções: o mesmo cuidado (risco 9).
    #[test]
    fn chave_desconhecida_nas_secoes_da_campanha_e_dos_mapas_volta_intacta() {
        let stored = json!({
            "version": 8, "ui": { "lang": "pt-BR" },
            "guide": { "leagueStart": false, "futuro": 1 },
            "timer": { "afkSeconds": 30, "futuro": 2 },
            "itemInfo": { "enabled": true, "futuro": 3 },
            "mapInfo": {
                "futuro": 4,
                "profiles": { "B": { "ranks": { "010": 2 }, "futuro": 5 } },
                "farmProfiles": { "F": { "interest": {}, "futuro": 6 } },
            }
        });
        let gravado = serde_json::to_value(prepare(Some(&stored), UiLang::PtBr).config).unwrap();
        assert_eq!(gravado["guide"]["futuro"], 1);
        assert_eq!(gravado["timer"]["futuro"], 2);
        assert_eq!(gravado["itemInfo"]["futuro"], 3);
        assert_eq!(gravado["mapInfo"]["futuro"], 4);
        assert_eq!(gravado["mapInfo"]["profiles"]["B"]["futuro"], 5);
        assert_eq!(gravado["mapInfo"]["farmProfiles"]["F"]["futuro"], 6);
        // E o que o app conhece continua lido.
        assert_eq!((&gravado["guide"]["leagueStart"], &gravado["timer"]["afkSeconds"]), (&json!(false), &json!(30)));
    }

    /// A tela Regex regrava esta seção a cada clique: o que este app não conhece **dentro** dela não pode
    /// sumir do arquivo que o app em Electron também lê (risco 9 do plano, fechado nesta seção).
    #[test]
    fn chave_desconhecida_dentro_de_regex_volta_intacta() {
        let stored = json!({
            "version": 8, "ui": { "lang": "pt-BR" },
            "regex": {
                "seeded": true, "futuro": [1, 2],
                "quick": { "style": "radial", "lastId": "a" },
                "saved": [{ "id": "a", "name": "n", "category": "c", "variants": ["v"], "cor": "azul" }],
                "gemLists": [{ "id": "g", "name": "n", "gems": ["x"], "nota": 1 }],
            }
        });
        let gravado = serde_json::to_value(prepare(Some(&stored), UiLang::PtBr).config).unwrap();
        let regex = &gravado["regex"];
        assert_eq!(regex["futuro"], json!([1, 2]));
        assert_eq!(regex["quick"]["style"], "radial");
        assert_eq!(regex["quick"]["lastId"], "a");
        assert_eq!(regex["saved"][0]["cor"], "azul");
        assert_eq!(regex["gemLists"][0]["nota"], 1);
        assert!(regex["saved"][0].get("fav").is_none(), "o que não estava não aparece");
    }

    /// O modo dos atalhos no Linux é chave só do porte: sem escolha não vai para o arquivo, valor estranho cai no
    /// atalho do sistema (que não lê o teclado) e a escolha do jogador volta igual.
    #[test]
    fn o_modo_dos_atalhos_so_vai_para_o_arquivo_quando_o_jogador_escolhe() {
        let limpa = AppConfig::default();
        assert_eq!(limpa.hotkeys.linux_mode, None);
        assert!(serde_json::to_value(&limpa).unwrap()["hotkeys"].get("linuxMode").is_none());
        let com = |valor: serde_json::Value| {
            let stored = json!({ "version": 8, "ui": { "lang": "en" }, "regex": { "seeded": true }, "hotkeys": { "linuxMode": valor } });
            prepare(Some(&stored), UiLang::En).config.hotkeys.linux_mode.unwrap_or_default()
        };
        assert_eq!(com(json!("evdev")), LinuxHotkeys::Evdev);
        assert_eq!(com(json!("compositor")), LinuxHotkeys::Compositor);
        assert_eq!(com(json!("keylogger")), LinuxHotkeys::Compositor, "na dúvida, não lê o teclado");
        let mut escolhida = AppConfig::default();
        escolhida.hotkeys.linux_mode = Some(LinuxHotkeys::Evdev);
        assert_eq!(serde_json::to_value(&escolhida).unwrap()["hotkeys"]["linuxMode"], "evdev");
    }

    /// A versão que o jogador deixou para depois (o "Depois" da faixa de aviso) só vai para o arquivo quando existe: até
    /// ele clicar, o `config.json` sai igual ao de antes. Valor estranho cai no vazio, sem levar o resto da seção.
    #[test]
    fn a_versao_deixada_para_depois_so_vai_para_o_arquivo_quando_existe() {
        let limpa = AppConfig::default();
        assert!(serde_json::to_value(&limpa).unwrap()["updates"].get("dismissedVersion").is_none());
        let com = |valor: serde_json::Value| {
            let stored = json!({
                "version": 8, "ui": { "lang": "en" }, "regex": { "seeded": true },
                "updates": { "autoCheck": false, "dismissedVersion": valor },
            });
            prepare(Some(&stored), UiLang::En).config.updates
        };
        assert_eq!(com(json!("0.9.26")).dismissed_version, "0.9.26");
        assert_eq!(com(json!(7)).dismissed_version, "", "valor estranho cai no vazio");
        assert!(!com(json!(7)).auto_check, "e o resto da seção fica como estava");
        let mut guardada = AppConfig::default();
        guardada.updates.dismissed_version = "0.9.26".into();
        assert_eq!(serde_json::to_value(&guardada).unwrap()["updates"]["dismissedVersion"], "0.9.26");
    }

    /// Risco 9 do plano, fechado nas sete seções que faltavam: o que este app não conhece **dentro** de `log`,
    /// `hotkeys`, `price`, `macros` (e de cada macro), `updates`, `ui` e `window` volta para o arquivo intacto.
    #[test]
    fn chave_desconhecida_nas_outras_secoes_volta_intacta() {
        let stored = json!({
            "version": 8, "ui": { "lang": "en", "futuro": "u" }, "regex": { "seeded": true },
            "log": { "character": "Zé", "futuro": "l" },
            "hotkeys": { "omnikey": "F8", "futuro": { "tecla": "F12" } },
            "price": { "league": "Standard", "futuro": [1, 2] },
            "macros": { "futuro": true, "items": [{ "id": "a", "label": "A", "command": "/a", "cor": "azul" }] },
            "updates": { "autoCheck": false, "futuro": 7 },
            "window": { "escMenu": false, "futuro": null },
        });
        let out = prepare(Some(&stored), UiLang::PtBr);
        let gravado = serde_json::to_value(&out.config).unwrap();
        assert_eq!(gravado["ui"]["futuro"], "u");
        assert_eq!(gravado["log"]["futuro"], "l");
        assert_eq!(gravado["hotkeys"]["futuro"], json!({ "tecla": "F12" }));
        assert_eq!(gravado["price"]["futuro"], json!([1, 2]));
        assert_eq!(gravado["macros"]["futuro"], true);
        assert_eq!(gravado["macros"]["items"][0]["cor"], "azul");
        assert_eq!(gravado["updates"]["futuro"], 7);
        // `null` também é valor: o app em Electron o leria como estava.
        assert!(gravado["window"].as_object().unwrap().contains_key("futuro"));
        // E o que o app conhece continua lido.
        assert_eq!(out.config.ui.lang, UiLang::En);
        assert_eq!(out.config.log.character, "Zé");
        assert_eq!(out.config.hotkeys.omnikey, "F8");
        assert_eq!(out.config.price.league, "Standard");
        assert!(!out.config.updates.auto_check);
        assert!(!out.config.window.esc_menu);
        // Abrir de novo o que foi gravado não muda mais nada.
        let de_novo = prepare(Some(&gravado), UiLang::PtBr);
        assert!(!de_novo.save, "a segunda abertura não regrava");
    }

    /// Um `config.json` como o app em Electron 0.6.0 grava (`DEFAULT_CONFIG` de `config.service.ts`, já com o
    /// jogador mexendo em quase tudo, mais o que o `main.cjs` acrescenta: `hud.pos`, `hud.posH`, `hud.posV` e a
    /// seção `obs`, que saiu do escopo). Os dois apps dividem o arquivo: regravado pela versão em Rust, ele tem de
    /// voltar **inteiro**.
    fn config_do_electron_0_6_0() -> serde_json::Value {
        json!({
            "version": 8,
            "log": { "file": "/home/jogador/Steam/steamapps/common/Path of Exile 2/logs/Client.txt", "character": "Exilada" },
            "guide": { "leagueStart": false, "showOptionals": true, "autoAdvance": true },
            "timer": {
                "enabled": true, "autoStart": false, "pauseOnFocusLoss": true, "pauseAfk": true,
                "afkSeconds": 25, "pauseInHideout": false
            },
            "hud": {
                "enabled": true, "locked": false, "onlyWithGame": true, "opacity": 0.86, "showTimers": true,
                "hideOutsideCampaign": false, "scale": 1.15, "pos": { "x": 40, "y": 812 }, "posH": 134, "posV": 3
            },
            "hotkeys": {
                "prev": "Ctrl+Left", "next": "Ctrl+Right", "pause": "", "toggleHud": "F10", "omnikey": "Capslock",
                "hideout": "F5", "macroMenu": "F3", "regexMenu": "F6", "priceCheck": "Ctrl+D", "priceLocked": "Ctrl+Alt+D"
            },
            "price": {
                "enabled": true, "league": "Rise of the Abyssal", "statRange": 15, "listing": "online",
                "coreCurrency": "chaos", "showSeller": true
            },
            "macros": {
                "items": [
                    { "id": "m-hideout", "label": "Hideout", "command": "/hideout" },
                    { "id": "m-exit", "label": "Sair para a seleção", "command": "/exit" },
                    { "id": "m-dnd", "label": "Não perturbe", "command": "/dnd" },
                    { "id": "m-afk", "label": "AFK", "command": "/afk" },
                    { "id": "m-played", "label": "Tempo jogado", "command": "/played" },
                    { "id": "m-deaths", "label": "Mortes", "command": "/deaths" },
                    { "id": "m-123", "label": "Obrigado", "command": "@last ty!", "desc": "agradece", "icon": "heart" }
                ]
            },
            "itemInfo": { "enabled": true, "omnikey": true },
            "updates": { "autoCheck": false },
            "ui": { "lang": "pt-BR", "gameNames": "pt", "gameNamesManual": true, "appScale": 1.25 },
            "window": { "escMenu": true, "startMinimized": false, "disableGpu": true, "gameTitle": "Path of Exile 2" },
            "obs": { "enabled": false, "port": 47631, "key": "abc123" },
            "mapInfo": {
                "enabled": true, "ranks": { "010": 2, "123": -1 }, "hidden": { "045": true }, "compact": false,
                "hideNeutral": true, "profile": "Minha build",
                "profiles": { "Minha build": { "ranks": { "010": 2 }, "hidden": {} } },
                "interest": { "p-quantity": 3, "p-rarity": 2, "p-monsterRarity": 2 }, "mins": { "rarity": 40 },
                "farmProfile": "Currency",
                "farmProfiles": { "Currency": { "interest": { "p-quantity": 3 }, "mins": {} } }
            },
            "regex": {
                "gemLists": [{ "id": "g1", "name": "Minhas gemas", "gems": ["Spark", "Arc"] }],
                "saved": [
                    { "id": "seed-ms", "name": "Botas com velocidade de movimento", "category": "Vendedor", "variants": ["\"movement speed\""] },
                    { "id": "s-1", "name": "Anel", "category": "Minhas", "variants": ["\"ring\""], "fav": true }
                ],
                "exactGemNames": true, "seeded": true,
                "quick": { "onlyFavorites": false, "closeAfter": true, "remember": true, "autoPaste": true, "lastId": "s-1" }
            }
        })
    }

    /// Igualdade de JSON em que número vale pelo valor: o JavaScript grava `1` onde o Rust grava `1.0`, e os dois
    /// apps leem o mesmo número.
    fn mesmo_json(a: &serde_json::Value, b: &serde_json::Value, caminho: &str) -> Result<(), String> {
        use serde_json::Value as V;
        match (a, b) {
            (V::Number(x), V::Number(y)) => {
                let (x, y) = (x.as_f64().unwrap_or(f64::NAN), y.as_f64().unwrap_or(f64::NAN));
                if (x - y).abs() < 1e-12 { Ok(()) } else { Err(format!("{caminho}: {x} × {y}")) }
            }
            (V::Object(x), V::Object(y)) => {
                let mut chaves: Vec<_> = x.keys().chain(y.keys()).collect();
                chaves.sort();
                chaves.dedup();
                for chave in chaves {
                    match (x.get(chave), y.get(chave)) {
                        (Some(vx), Some(vy)) => mesmo_json(vx, vy, &format!("{caminho}.{chave}"))?,
                        (vx, vy) => return Err(format!("{caminho}.{chave}: {vx:?} × {vy:?}")),
                    }
                }
                Ok(())
            }
            (V::Array(x), V::Array(y)) if x.len() == y.len() => {
                x.iter().zip(y).enumerate().try_for_each(|(i, (vx, vy))| mesmo_json(vx, vy, &format!("{caminho}[{i}]")))
            }
            _ if a == b => Ok(()),
            _ => Err(format!("{caminho}: {a} × {b}")),
        }
    }

    #[test]
    fn o_config_do_electron_0_6_0_sobrevive_inteiro_a_uma_regravacao() {
        let original = config_do_electron_0_6_0();
        let out = prepare(Some(&original), UiLang::En);
        assert!(out.applied.is_empty(), "nada a migrar: {:?}", out.applied);
        let gravado = serde_json::to_value(&out.config).unwrap();
        if let Err(diferenca) = mesmo_json(&original, &gravado, "config") {
            panic!("o arquivo mudou ao ser regravado: {diferenca}");
        }
        // O que o app lê, ele lê certo (amostra de cada seção).
        let c = &out.config;
        assert_eq!(c.hud.pos, Some(Position { x: 40, y: 812 }));
        assert_eq!(c.hotkeys.toggle_hud, "F10");
        assert_eq!((c.price.listing, c.price.core_currency, c.price.stat_range), (Listing::Online, CoreCurrency::Chaos, 15));
        assert_eq!(c.macros.items[6].icon.as_deref(), Some("heart"));
        assert_eq!((c.ui.game_names, c.ui.game_names_manual), (GameNames::Pt, Some(true)));
        assert_eq!(c.window.disable_gpu, Some(true), "chave só do Electron, intacta");
        assert_eq!(c.window.game_title.as_deref(), Some("Path of Exile 2"));
        assert_eq!(c.extra["obs"]["key"], "abc123");

        // E uma segunda volta (o que a versão em Rust gravou, aberto de novo) não mexe em mais nada.
        let de_novo = prepare(Some(&gravado), UiLang::En);
        assert!(!de_novo.save, "a segunda abertura não regrava");
        assert_eq!(de_novo.config, out.config);
    }

    /// O mesmo arquivo, com uma chave estranha em **cada** seção e em cada item de lista que o app conhece: todas
    /// voltam. Cobre de uma vez as 14 seções, para a próxima seção nova não esquecer o `extra`.
    #[test]
    fn uma_chave_estranha_em_cada_secao_volta_intacta() {
        let mut original = config_do_electron_0_6_0();
        let secoes: Vec<String> = original.as_object().unwrap().keys().cloned().collect();
        for secao in &secoes {
            if let Some(campos) = original[secao].as_object_mut() {
                campos.insert("chaveDoFuturo".into(), json!({ "de": secao }));
            }
        }
        original["macros"]["items"][0]["chaveDoFuturo"] = json!(1);
        original["regex"]["saved"][0]["chaveDoFuturo"] = json!(2);
        original["regex"]["gemLists"][0]["chaveDoFuturo"] = json!(3);
        original["regex"]["quick"]["chaveDoFuturo"] = json!(4);
        original["mapInfo"]["profiles"]["Minha build"]["chaveDoFuturo"] = json!(5);
        original["mapInfo"]["farmProfiles"]["Currency"]["chaveDoFuturo"] = json!(6);
        original["hud"]["pos"]["chaveDoFuturo"] = json!(7);

        let gravado = serde_json::to_value(prepare(Some(&original), UiLang::En).config).unwrap();
        // `hud.pos` é a única estrutura fechada (x e y, gravada só pelo `main.cjs`): ali a chave estranha não volta.
        original["hud"]["pos"].as_object_mut().unwrap().remove("chaveDoFuturo");
        if let Err(diferenca) = mesmo_json(&original, &gravado, "config") {
            panic!("chave estranha perdida: {diferenca}");
        }
    }

    /// Config já na versão atual, só com o que o teste quer mexer.
    fn atual(secoes: Value) -> Value {
        let mut stored = json!({ "version": 8, "ui": { "lang": "pt-BR" }, "regex": { "seeded": true } });
        merge_into(&mut stored, secoes);
        stored
    }

    fn merge_into(base: &mut Value, over: Value) {
        *base = merge(base, &over);
    }

    /// A 0.6.0 grava o que o `Number()` do JavaScript der: um decimal num campo inteiro fazia a leitura da config
    /// **inteira** falhar, tudo voltava ao padrão e o app regravava por cima.
    #[test]
    fn decimal_num_mapa_nao_apaga_a_config() {
        let stored = atual(json!({
            "timer": { "afkSeconds": 30 },
            "hud": { "opacity": 0.9 },
            "mapInfo": { "mins": { "rarity": 7.5 }, "ranks": { "010": 2 } },
        }));
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.timer.afk_seconds, 30, "o resto da config fica");
        assert_eq!(out.config.hud.opacity, 0.9);
        assert_eq!(out.config.map_info.ranks.get("010"), Some(&2));
        assert_eq!(out.config.map_info.mins.get("rarity"), Some(&8), "o decimal é arredondado");
    }

    /// Nos mapas (notas, interesse, mínimos, escondidos), ausente quer dizer "sem valor": a entrada estranha sai
    /// sozinha, e as vizinhas ficam.
    #[test]
    fn entrada_estranha_num_mapa_sai_sozinha() {
        let stored = atual(json!({
            "mapInfo": {
                "ranks": { "010": null, "011": 2 },
                "hidden": { "012": "sim", "013": true },
                "farmProfiles": { "Currency": { "interest": { "p-pack": "3", "p-rarity": 3 } } },
            },
        }));
        let out = prepare(Some(&stored), UiLang::PtBr);
        let mapas = &out.config.map_info;
        assert_eq!(mapas.ranks, BTreeMap::from([("011".to_owned(), 2)]));
        assert_eq!(mapas.hidden, BTreeMap::from([("013".to_owned(), true)]));
        assert_eq!(mapas.farm_profiles["Currency"].interest, BTreeMap::from([("p-rarity".to_owned(), 3)]));
    }

    /// Valor do tipo errado num campo cai no padrão **daquele campo**; o vizinho certo fica.
    #[test]
    fn valor_do_tipo_errado_cai_no_padrao_do_campo() {
        let stored = atual(json!({
            "timer": { "enabled": false, "afkSeconds": "10x" },
            "hud": { "locked": "sim", "opacity": null, "pos": { "x": 10.6, "y": -3.2 }, "posH": "alto", "posV": 3.0 },
        }));
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert!(!out.config.timer.enabled, "o vizinho certo fica");
        assert_eq!(out.config.timer.afk_seconds, Timer::default().afk_seconds);
        assert_eq!(out.config.hud.locked, Hud::default().locked);
        assert_eq!(out.config.hud.opacity, Hud::default().opacity);
        assert_eq!(out.config.hud.pos, Some(Position { x: 11, y: -3 }));
        assert_eq!(out.config.hud.pos_h, None);
        assert_eq!(out.config.hud.pos_v, Some(3));
    }

    /// Só o arquivo que teve valor trocado pelo padrão pede que o original seja guardado antes de regravar.
    #[test]
    fn so_o_arquivo_consertado_pede_copia() {
        let limpo = atual(json!({ "hud": { "opacity": 0.9 } }));
        assert!(!prepare(Some(&limpo), UiLang::PtBr).repaired);
        assert!(!prepare(None, UiLang::PtBr).repaired, "a 1ª abertura não tem o que guardar");
        let estranho = atual(json!({ "timer": { "afkSeconds": "10x" } }));
        assert!(prepare(Some(&estranho), UiLang::PtBr).repaired);
    }

    /// O que nem assim dá para ler leva só a sua seção ao padrão, não a config inteira.
    #[test]
    fn secao_ilegivel_volta_ao_padrao_sozinha() {
        let stored = atual(json!({
            "hud": { "opacity": 0.9 },
            "regex": { "gemLists": [{ "id": "g1", "name": "Minha", "gems": "isto devia ser uma lista" }] },
        }));
        let out = prepare(Some(&stored), UiLang::PtBr);
        assert_eq!(out.config.hud.opacity, 0.9, "as outras seções ficam");
        assert!(out.config.regex.gem_lists.is_empty(), "a seção ilegível volta ao padrão");
        assert!(out.applied.iter().any(|linha| linha.contains("regex")), "{:?}", out.applied);
    }
}
